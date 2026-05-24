use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, Mutex as StdMutex,
};
use std::thread;

use tauri::{AppHandle, Emitter, Manager, State};
use tokio::runtime::Builder;

use crate::{
    asr::{load_dashscope_api_key, AsrEvent},
    audio::AudioSourceKind,
    config::InterviewConfigStore,
    llm::{load_deepseek_api_key, LlmEvent, LLM_EVENT},
    prompt,
};

use super::{
    events::{
        emit_asr_disconnected, emit_session_state, emit_trigger_state, finish_session_if_current,
        set_session_error_if_current,
    },
    llm_task::{cancel_current_llm, spawn_llm_answer, AnswerArchiveContext},
    state::{SessionManager, SessionState, TriggerState},
    transcript_buffer::TranscriptBuffer,
    worker::run_fun_asr_session,
    ASR_EVENT,
};

#[tauri::command]
pub async fn get_session_state(manager: State<'_, SessionManager>) -> Result<SessionState, String> {
    Ok(manager.current_state().await)
}

#[tauri::command]
pub async fn start_session(
    app: AppHandle,
    manager: State<'_, SessionManager>,
    config_store: State<'_, InterviewConfigStore>,
    audio_source: Option<String>,
) -> Result<(), String> {
    let audio_source = audio_source.unwrap_or_else(|| "microphone".to_string());
    let audio_source_kind = parse_audio_source(&audio_source)?;
    let config = config_store.get_or_load(&app).await?;

    let api_key = load_dashscope_api_key()?;
    let deepseek_api_key = load_deepseek_api_key()?;
    let (session_id, history_session_id) = manager
        .prepare_start(&app, "fun-asr", &audio_source, &config)
        .await?;
    emit_session_state(&app, &manager.current_state().await)?;

    let stop_requested = Arc::new(AtomicBool::new(false));
    let trigger_paused = Arc::new(AtomicBool::new(false));
    let transcript_buffer = Arc::new(StdMutex::new(TranscriptBuffer::default()));
    let llm_generation = Arc::new(AtomicU64::new(0));
    let llm_task = Arc::new(StdMutex::new(None));
    let stop_for_worker = Arc::clone(&stop_requested);
    let trigger_for_worker = Arc::clone(&trigger_paused);
    let transcript_for_worker = Arc::clone(&transcript_buffer);
    let generation_for_worker = Arc::clone(&llm_generation);
    let llm_task_for_worker = Arc::clone(&llm_task);
    let active_session_id_for_worker = Arc::clone(&manager.active_session_id);
    let history_session_id_for_worker = history_session_id.clone();
    let app_for_worker = app.clone();
    let manager_for_task = manager.inner.clone();
    let worker = match thread::Builder::new()
        .name("acecue-fun-asr-session".to_string())
        .spawn(move || {
            let runtime = match Builder::new_current_thread().enable_all().build() {
                Ok(runtime) => runtime,
                Err(error) => {
                    let message = format!("failed to create session runtime: {error}");
                    let _ = app_for_worker.emit(ASR_EVENT, AsrEvent::Error { message });
                    return;
                }
            };

            runtime.block_on(async move {
                let result = run_fun_asr_session(
                    &app_for_worker,
                    session_id,
                    history_session_id_for_worker,
                    api_key,
                    deepseek_api_key,
                    audio_source_kind,
                    config,
                    stop_for_worker,
                    trigger_for_worker,
                    transcript_for_worker,
                    generation_for_worker,
                    llm_task_for_worker,
                    active_session_id_for_worker.clone(),
                )
                .await;

                match result {
                    Ok(()) => {
                        finish_session_if_current(
                            &app_for_worker,
                            manager_for_task,
                            active_session_id_for_worker,
                            session_id,
                        )
                        .await;
                    }
                    Err(message) => {
                        let _ = app_for_worker.emit(
                            ASR_EVENT,
                            AsrEvent::Error {
                                message: message.clone(),
                            },
                        );
                        set_session_error_if_current(
                            &app_for_worker,
                            manager_for_task,
                            active_session_id_for_worker,
                            session_id,
                            message,
                        )
                        .await;
                    }
                }
            });
        }) {
        Ok(worker) => worker,
        Err(error) => {
            let _ = crate::history::finish_history_session(&app, &history_session_id);
            manager.set_idle().await;
            return Err(format!("failed to spawn session worker: {error}"));
        }
    };

    if let Err(error) = manager
        .attach_worker(
            session_id,
            "fun-asr",
            history_session_id.clone(),
            stop_requested,
            trigger_paused,
            transcript_buffer,
            llm_generation,
            llm_task,
            worker,
        )
        .await
    {
        let _ = crate::history::finish_history_session(&app, &history_session_id);
        manager.set_idle().await;
        return Err(error);
    }

    emit_trigger_state(&app, false)?;

    Ok(())
}

fn parse_audio_source(raw: &str) -> Result<AudioSourceKind, String> {
    match raw {
        "microphone" => Ok(AudioSourceKind::Microphone),
        "system" => Ok(AudioSourceKind::System),
        other => Err(format!(
            "unknown audio source '{other}'. Supported: microphone, system"
        )),
    }
}

#[tauri::command]
pub async fn stop_session(
    app: AppHandle,
    manager: State<'_, SessionManager>,
) -> Result<(), String> {
    let active = manager.take_active_for_stop().await;
    let history_session_id = active
        .as_ref()
        .map(|active| active.history_session_id.clone());
    emit_session_state(
        &app,
        &SessionState::Stopping {
            history_session_id: history_session_id.clone(),
        },
    )?;

    let mut finish_error = None;
    if let Some(active) = active {
        active.stop_requested.store(true, Ordering::SeqCst);
        active.llm_generation.fetch_add(1, Ordering::SeqCst);
        cancel_current_llm(&active.llm_task);
        let _ = app.emit(
            LLM_EVENT,
            LlmEvent::Cancelled {
                reason: "session stopped".to_string(),
            },
        );
        let _ = active.worker.join();
        if let Err(error) = crate::history::finish_history_session(&app, &active.history_session_id)
        {
            finish_error = Some(error);
        }
    }

    manager.set_idle().await;
    emit_asr_disconnected(&app)?;
    emit_session_state(&app, &SessionState::Idle)?;

    if let Some(error) = finish_error {
        return Err(error);
    }

    Ok(())
}

#[tauri::command]
pub async fn pause_trigger(
    app: AppHandle,
    manager: State<'_, SessionManager>,
) -> Result<(), String> {
    if manager.set_trigger_paused(true).await {
        emit_trigger_state(&app, true)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn resume_trigger(
    app: AppHandle,
    manager: State<'_, SessionManager>,
) -> Result<(), String> {
    if manager.set_trigger_paused(false).await {
        emit_trigger_state(&app, false)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn get_trigger_state(manager: State<'_, SessionManager>) -> Result<TriggerState, String> {
    Ok(TriggerState {
        paused: manager.is_trigger_paused().await,
    })
}

#[tauri::command]
pub async fn rerun_answer(
    app: AppHandle,
    manager: State<'_, SessionManager>,
    config_store: State<'_, InterviewConfigStore>,
) -> Result<(), String> {
    rerun_answer_with_stores(app, &manager, &config_store).await
}

pub async fn toggle_trigger_from_shortcut(app: AppHandle) -> Result<(), String> {
    let manager = app.state::<SessionManager>();
    let paused = manager.is_trigger_paused().await;
    if manager.set_trigger_paused(!paused).await {
        emit_trigger_state(&app, !paused)?;
    }
    Ok(())
}

pub async fn pause_trigger_from_shortcut(app: AppHandle) -> Result<(), String> {
    let manager = app.state::<SessionManager>();
    if manager.set_trigger_paused(true).await {
        emit_trigger_state(&app, true)?;
    }
    Ok(())
}

pub async fn rerun_answer_from_shortcut(app: AppHandle) -> Result<(), String> {
    let manager = app.state::<SessionManager>();
    let config_store = app.state::<InterviewConfigStore>();
    rerun_answer_with_stores(app.clone(), &manager, &config_store).await
}

async fn rerun_answer_with_stores(
    app: AppHandle,
    manager: &SessionManager,
    config_store: &InterviewConfigStore,
) -> Result<(), String> {
    let (recent_context, guard, llm_task) = manager.prepare_rerun().await?;
    let config = config_store.get_or_load(&app).await?;
    let deepseek_api_key = load_deepseek_api_key()?;
    let request = prompt::build_chat_request(&config, &recent_context);
    let archive = AnswerArchiveContext {
        history_session_id: guard.history_session_id.clone(),
        trigger_timestamp_ms: guard.trigger_timestamp_ms,
        context_snapshot: recent_context,
        llm_provider: "deepseek".to_string(),
        llm_model: request.model.clone(),
    };

    spawn_llm_answer(app, deepseek_api_key, request, guard, llm_task, archive);
    Ok(())
}
