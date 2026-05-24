use rusqlite::params;
use uuid::Uuid;

use crate::{
    asr::{AsrEvent, Speaker},
    config::InterviewConfig,
};

use super::models::{
    AnswerArchiveInput, AnswerRecord, HistorySessionDetail, HistorySessionSummary, TranscriptRecord,
};

const TRANSCRIPT_DEDUP_WINDOW_MS: u64 = 1_000;

pub(super) fn create_history_session_in_connection(
    connection: &rusqlite::Connection,
    id: &str,
    started_at: i64,
    config: &InterviewConfig,
) -> Result<(), String> {
    let config_snapshot_json = serde_json::to_string(config)
        .map_err(|error| format!("failed to serialize interview config snapshot: {error}"))?;

    connection
        .execute(
            "INSERT INTO history_sessions (
                id,
                started_at,
                ended_at,
                job_title,
                mode,
                config_snapshot_json
            )
            VALUES (?1, ?2, NULL, ?3, ?4, ?5);",
            params![
                id,
                started_at,
                config.role_title,
                config.interview_type,
                config_snapshot_json
            ],
        )
        .map(|_| ())
        .map_err(|error| format!("failed to create history session: {error}"))
}

pub(super) fn finish_history_session_in_connection(
    connection: &rusqlite::Connection,
    id: &str,
    ended_at: i64,
) -> Result<(), String> {
    let updated = connection
        .execute(
            "UPDATE history_sessions
             SET ended_at = COALESCE(ended_at, ?2)
             WHERE id = ?1;",
            params![id, ended_at],
        )
        .map_err(|error| format!("failed to finish history session: {error}"))?;

    if updated == 0 {
        return Err(format!("history session not found: {id}"));
    }

    Ok(())
}

pub(super) fn rename_history_session_in_connection(
    connection: &rusqlite::Connection,
    id: &str,
    title: &str,
) -> Result<(), String> {
    let title = title.trim();
    let updated = connection
        .execute(
            "UPDATE history_sessions
             SET job_title = ?2
             WHERE id = ?1;",
            params![id, if title.is_empty() { None } else { Some(title) }],
        )
        .map_err(|error| format!("failed to rename history session: {error}"))?;

    if updated == 0 {
        return Err(format!("history session not found: {id}"));
    }

    Ok(())
}

pub(super) fn delete_history_session_in_connection(
    connection: &mut rusqlite::Connection,
    id: &str,
) -> Result<(), String> {
    let transaction = connection
        .transaction()
        .map_err(|error| format!("failed to begin history delete transaction: {error}"))?;
    transaction
        .execute("DELETE FROM answers WHERE history_session_id = ?1;", [id])
        .map_err(|error| format!("failed to delete history answers: {error}"))?;
    transaction
        .execute(
            "DELETE FROM transcripts WHERE history_session_id = ?1;",
            [id],
        )
        .map_err(|error| format!("failed to delete history transcripts: {error}"))?;
    let deleted = transaction
        .execute("DELETE FROM history_sessions WHERE id = ?1;", [id])
        .map_err(|error| format!("failed to delete history session: {error}"))?;

    if deleted == 0 {
        return Err(format!("history session not found: {id}"));
    }

    transaction
        .commit()
        .map_err(|error| format!("failed to commit history delete transaction: {error}"))
}

pub(super) fn list_history_sessions_from_connection(
    connection: &rusqlite::Connection,
    limit: u32,
) -> Result<Vec<HistorySessionSummary>, String> {
    let mut statement = connection
        .prepare(
            "SELECT h.id,
                    h.started_at,
                    h.ended_at,
                    h.job_title,
                    h.mode,
                    h.config_snapshot_json,
                    CASE
                        WHEN h.ended_at IS NULL THEN NULL
                        ELSE MAX(h.ended_at - h.started_at, 0)
                    END AS duration_seconds,
                    COUNT(DISTINCT t.id) AS transcript_count,
                    COUNT(DISTINCT a.id) AS answer_count
             FROM history_sessions h
             LEFT JOIN transcripts t ON t.history_session_id = h.id
             LEFT JOIN answers a ON a.history_session_id = h.id
             GROUP BY h.id
             ORDER BY h.started_at DESC, h.id DESC
             LIMIT ?1;",
        )
        .map_err(|error| format!("failed to prepare history session query: {error}"))?;
    let rows = statement
        .query_map([limit], |row| {
            Ok(HistorySessionSummary {
                id: row.get(0)?,
                started_at: row.get(1)?,
                ended_at: row.get(2)?,
                job_title: row.get(3)?,
                mode: row.get(4)?,
                config_snapshot_json: row.get(5)?,
                duration_seconds: row.get(6)?,
                transcript_count: row.get(7)?,
                answer_count: row.get(8)?,
            })
        })
        .map_err(|error| format!("failed to query history sessions: {error}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read history sessions: {error}"))
}

pub(super) struct TranscriptInput {
    pub(super) history_session_id: String,
    pub(super) timestamp_ms: u64,
    pub(super) speaker: String,
    pub(super) text: String,
    pub(super) is_final: bool,
    pub(super) confidence: Option<f32>,
}

pub(super) fn transcript_input_from_asr_event(
    history_session_id: &str,
    event: &AsrEvent,
) -> Option<TranscriptInput> {
    match event {
        AsrEvent::Final {
            text,
            timestamp_ms,
            confidence,
            speaker,
        } => transcript_input(
            history_session_id,
            *timestamp_ms,
            *speaker,
            text,
            true,
            Some(*confidence),
        ),
        AsrEvent::SentenceEnd {
            text,
            timestamp_ms,
            speaker,
        } => transcript_input(
            history_session_id,
            *timestamp_ms,
            *speaker,
            text,
            true,
            None,
        ),
        AsrEvent::Partial { .. } | AsrEvent::ConnectionState { .. } | AsrEvent::Error { .. } => {
            None
        }
    }
}

fn transcript_input(
    history_session_id: &str,
    timestamp_ms: u64,
    speaker: Speaker,
    text: &str,
    is_final: bool,
    confidence: Option<f32>,
) -> Option<TranscriptInput> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }

    Some(TranscriptInput {
        history_session_id: history_session_id.to_string(),
        timestamp_ms,
        speaker: speaker_label(speaker).to_string(),
        text: text.to_string(),
        is_final,
        confidence,
    })
}

pub(super) fn insert_or_merge_transcript_in_connection(
    connection: &rusqlite::Connection,
    input: TranscriptInput,
) -> Result<(), String> {
    if let Some(existing_id) = find_duplicate_transcript_id(connection, &input)? {
        connection
            .execute(
                "UPDATE transcripts
                 SET is_final = CASE WHEN ?2 = 1 THEN 1 ELSE is_final END,
                     confidence = COALESCE(?3, confidence)
                 WHERE id = ?1;",
                params![
                    existing_id,
                    if input.is_final { 1 } else { 0 },
                    input.confidence
                ],
            )
            .map(|_| ())
            .map_err(|error| format!("failed to merge transcript: {error}"))?;
        return Ok(());
    }

    connection
        .execute(
            "INSERT INTO transcripts (
                id,
                history_session_id,
                timestamp_ms,
                speaker,
                text,
                is_final,
                confidence
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7);",
            params![
                Uuid::new_v4().to_string(),
                input.history_session_id,
                input.timestamp_ms as i64,
                input.speaker,
                input.text,
                if input.is_final { 1 } else { 0 },
                input.confidence
            ],
        )
        .map(|_| ())
        .map_err(|error| format!("failed to insert transcript: {error}"))
}

fn find_duplicate_transcript_id(
    connection: &rusqlite::Connection,
    input: &TranscriptInput,
) -> Result<Option<String>, String> {
    use rusqlite::OptionalExtension;

    let min_timestamp = input
        .timestamp_ms
        .saturating_sub(TRANSCRIPT_DEDUP_WINDOW_MS) as i64;
    let max_timestamp = input
        .timestamp_ms
        .saturating_add(TRANSCRIPT_DEDUP_WINDOW_MS) as i64;

    connection
        .query_row(
            "SELECT id
             FROM transcripts
             WHERE history_session_id = ?1
               AND speaker = ?2
               AND text = ?3
               AND timestamp_ms BETWEEN ?4 AND ?5
             ORDER BY is_final DESC, timestamp_ms DESC
             LIMIT 1;",
            params![
                input.history_session_id,
                input.speaker,
                input.text,
                min_timestamp,
                max_timestamp
            ],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| format!("failed to check duplicate transcript: {error}"))
}

pub(super) fn list_transcripts_from_connection(
    connection: &rusqlite::Connection,
    history_session_id: &str,
) -> Result<Vec<TranscriptRecord>, String> {
    let mut statement = connection
        .prepare(
            "SELECT id, history_session_id, timestamp_ms, speaker, text, is_final, confidence
             FROM transcripts
             WHERE history_session_id = ?1
             ORDER BY timestamp_ms ASC, id ASC;",
        )
        .map_err(|error| format!("failed to prepare transcript query: {error}"))?;
    let rows = statement
        .query_map([history_session_id], |row| {
            let timestamp_ms: i64 = row.get(2)?;
            let is_final: i64 = row.get(5)?;
            Ok(TranscriptRecord {
                id: row.get(0)?,
                history_session_id: row.get(1)?,
                timestamp_ms: timestamp_ms.max(0) as u64,
                speaker: row.get(3)?,
                text: row.get(4)?,
                is_final: is_final != 0,
                confidence: row.get(6)?,
            })
        })
        .map_err(|error| format!("failed to query transcripts: {error}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read transcripts: {error}"))
}

pub(super) fn insert_answer_in_connection(
    connection: &rusqlite::Connection,
    input: AnswerArchiveInput,
) -> Result<(), String> {
    let answer_text = input.answer_text.trim();
    if answer_text.is_empty() {
        return Ok(());
    }

    let usage_input_tokens = input.usage.as_ref().map(|usage| usage.input_tokens as i64);
    let usage_output_tokens = input.usage.as_ref().map(|usage| usage.output_tokens as i64);

    connection
        .execute(
            "INSERT INTO answers (
                id,
                history_session_id,
                trigger_timestamp_ms,
                context_snapshot,
                answer_text,
                llm_provider,
                llm_model,
                usage_input_tokens,
                usage_output_tokens,
                user_edited
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 0);",
            params![
                Uuid::new_v4().to_string(),
                input.history_session_id,
                input.trigger_timestamp_ms as i64,
                input.context_snapshot,
                answer_text,
                input.llm_provider,
                input.llm_model,
                usage_input_tokens,
                usage_output_tokens
            ],
        )
        .map(|_| ())
        .map_err(|error| format!("failed to insert answer: {error}"))
}

pub(super) fn list_answers_from_connection(
    connection: &rusqlite::Connection,
    history_session_id: &str,
) -> Result<Vec<AnswerRecord>, String> {
    let mut statement = connection
        .prepare(
            "SELECT id,
                    history_session_id,
                    trigger_timestamp_ms,
                    context_snapshot,
                    answer_text,
                    llm_provider,
                    llm_model,
                    usage_input_tokens,
                    usage_output_tokens,
                    user_edited
             FROM answers
             WHERE history_session_id = ?1
             ORDER BY trigger_timestamp_ms ASC, id ASC;",
        )
        .map_err(|error| format!("failed to prepare answer query: {error}"))?;
    let rows = statement
        .query_map([history_session_id], |row| {
            let trigger_timestamp_ms: i64 = row.get(2)?;
            let usage_input_tokens: Option<i64> = row.get(7)?;
            let usage_output_tokens: Option<i64> = row.get(8)?;
            let user_edited: i64 = row.get(9)?;
            Ok(AnswerRecord {
                id: row.get(0)?,
                history_session_id: row.get(1)?,
                trigger_timestamp_ms: trigger_timestamp_ms.max(0) as u64,
                context_snapshot: row.get(3)?,
                answer_text: row.get(4)?,
                llm_provider: row.get(5)?,
                llm_model: row.get(6)?,
                usage_input_tokens: usage_input_tokens.map(|value| value.max(0) as u32),
                usage_output_tokens: usage_output_tokens.map(|value| value.max(0) as u32),
                user_edited: user_edited != 0,
            })
        })
        .map_err(|error| format!("failed to query answers: {error}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read answers: {error}"))
}

pub(super) fn get_history_detail_from_connection(
    connection: &rusqlite::Connection,
    history_session_id: &str,
) -> Result<Option<HistorySessionDetail>, String> {
    let Some(session) = get_history_session_from_connection(connection, history_session_id)? else {
        return Ok(None);
    };
    let transcripts = list_transcripts_from_connection(connection, history_session_id)?;
    let answers = list_answers_from_connection(connection, history_session_id)?;

    Ok(Some(HistorySessionDetail {
        session,
        transcripts,
        answers,
    }))
}

fn speaker_label(speaker: Speaker) -> &'static str {
    match speaker {
        Speaker::Interviewer => "interviewer",
        Speaker::Me => "me",
    }
}

pub(super) fn get_history_session_from_connection(
    connection: &rusqlite::Connection,
    id: &str,
) -> Result<Option<HistorySessionSummary>, String> {
    use rusqlite::OptionalExtension;

    connection
        .query_row(
            "SELECT h.id,
                    h.started_at,
                    h.ended_at,
                    h.job_title,
                    h.mode,
                    h.config_snapshot_json,
                    CASE
                        WHEN h.ended_at IS NULL THEN NULL
                        ELSE MAX(h.ended_at - h.started_at, 0)
                    END AS duration_seconds,
                    COUNT(DISTINCT t.id) AS transcript_count,
                    COUNT(DISTINCT a.id) AS answer_count
             FROM history_sessions h
             LEFT JOIN transcripts t ON t.history_session_id = h.id
             LEFT JOIN answers a ON a.history_session_id = h.id
             WHERE h.id = ?1
             GROUP BY h.id;",
            [id],
            |row| {
                Ok(HistorySessionSummary {
                    id: row.get(0)?,
                    started_at: row.get(1)?,
                    ended_at: row.get(2)?,
                    job_title: row.get(3)?,
                    mode: row.get(4)?,
                    config_snapshot_json: row.get(5)?,
                    duration_seconds: row.get(6)?,
                    transcript_count: row.get(7)?,
                    answer_count: row.get(8)?,
                })
            },
        )
        .optional()
        .map_err(|error| format!("failed to load history session: {error}"))
}
