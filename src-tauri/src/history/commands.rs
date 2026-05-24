use std::{
    fs,
    time::{SystemTime, UNIX_EPOCH},
};

use tauri::AppHandle;
use uuid::Uuid;

use crate::{asr::AsrEvent, config::InterviewConfig, storage};

use super::{
    markdown::{history_export_path, render_history_markdown},
    models::{
        AnswerArchiveInput, AnswerRecord, HistorySessionDetail, HistorySessionSummary,
        TranscriptRecord,
    },
    repository::{
        create_history_session_in_connection, delete_history_session_in_connection,
        finish_history_session_in_connection, get_history_detail_from_connection,
        get_history_session_from_connection, insert_answer_in_connection,
        insert_or_merge_transcript_in_connection, list_answers_from_connection,
        list_history_sessions_from_connection, list_transcripts_from_connection,
        rename_history_session_in_connection, transcript_input_from_asr_event,
    },
};

#[tauri::command]
pub fn list_history_sessions(
    app: AppHandle,
    limit: Option<u32>,
) -> Result<Vec<HistorySessionSummary>, String> {
    let connection = storage::open_app_database(&app)?;
    list_history_sessions_from_connection(&connection, limit.unwrap_or(20).clamp(1, 200))
}

#[tauri::command]
pub fn get_history_session(
    app: AppHandle,
    history_session_id: String,
) -> Result<Option<HistorySessionSummary>, String> {
    let connection = storage::open_app_database(&app)?;
    get_history_session_from_connection(&connection, &history_session_id)
}

#[tauri::command]
pub fn list_transcripts(
    app: AppHandle,
    history_session_id: String,
) -> Result<Vec<TranscriptRecord>, String> {
    let connection = storage::open_app_database(&app)?;
    list_transcripts_from_connection(&connection, &history_session_id)
}

#[tauri::command]
pub fn list_answers(
    app: AppHandle,
    history_session_id: String,
) -> Result<Vec<AnswerRecord>, String> {
    let connection = storage::open_app_database(&app)?;
    list_answers_from_connection(&connection, &history_session_id)
}

#[tauri::command]
pub fn get_history_detail(
    app: AppHandle,
    history_session_id: String,
) -> Result<Option<HistorySessionDetail>, String> {
    let connection = storage::open_app_database(&app)?;
    get_history_detail_from_connection(&connection, &history_session_id)
}

#[tauri::command]
pub fn export_history_markdown(
    app: AppHandle,
    history_session_id: String,
) -> Result<String, String> {
    let connection = storage::open_app_database(&app)?;
    let detail = get_history_detail_from_connection(&connection, &history_session_id)?
        .ok_or_else(|| format!("history session not found: {history_session_id}"))?;
    let markdown = render_history_markdown(&detail);
    let path = history_export_path(&app, &detail.session)?;
    fs::write(&path, markdown).map_err(|error| {
        format!(
            "failed to write markdown export {}: {error}",
            path.display()
        )
    })?;
    Ok(path.display().to_string())
}

#[tauri::command]
pub fn rename_history_session(
    app: AppHandle,
    history_session_id: String,
    title: String,
) -> Result<(), String> {
    let connection = storage::open_app_database(&app)?;
    rename_history_session_in_connection(&connection, &history_session_id, &title)
}

#[tauri::command]
pub fn delete_history_session(app: AppHandle, history_session_id: String) -> Result<(), String> {
    let mut connection = storage::open_app_database(&app)?;
    delete_history_session_in_connection(&mut connection, &history_session_id)
}

pub fn create_history_session(app: &AppHandle, config: &InterviewConfig) -> Result<String, String> {
    let connection = storage::open_app_database(app)?;
    let id = Uuid::new_v4().to_string();
    create_history_session_in_connection(&connection, &id, now_seconds(), config)?;
    Ok(id)
}

pub fn finish_history_session(app: &AppHandle, history_session_id: &str) -> Result<(), String> {
    let connection = storage::open_app_database(app)?;
    finish_history_session_in_connection(&connection, history_session_id, now_seconds())
}

pub fn archive_asr_transcript_event(
    app: &AppHandle,
    history_session_id: &str,
    event: &AsrEvent,
) -> Result<(), String> {
    let Some(input) = transcript_input_from_asr_event(history_session_id, event) else {
        return Ok(());
    };

    let connection = storage::open_app_database(app)?;
    insert_or_merge_transcript_in_connection(&connection, input)
}

pub fn archive_llm_answer(app: &AppHandle, input: AnswerArchiveInput) -> Result<(), String> {
    let answer_text = input.answer_text.trim();
    if answer_text.is_empty() {
        return Ok(());
    }

    let connection = storage::open_app_database(app)?;
    insert_answer_in_connection(&connection, input)
}

fn now_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}
