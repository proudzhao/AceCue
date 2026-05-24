use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};

use tauri::{AppHandle, Emitter};
use tokio::sync::Mutex;

use crate::asr::{AsrEvent, ConnectionState};

use super::{
    llm_task::cancel_current_llm,
    state::{SessionInner, SessionState, TriggerState},
    ASR_EVENT, SESSION_STATE_EVENT, TRIGGER_STATE_EVENT,
};

pub(super) async fn finish_session_if_current(
    app: &AppHandle,
    manager: Arc<Mutex<SessionInner>>,
    active_session_id: Arc<AtomicU64>,
    session_id: u64,
) {
    let (should_emit, history_session_id) = {
        let mut inner = manager.lock().await;
        if inner
            .active
            .as_ref()
            .map(|active| active.id == session_id)
            .unwrap_or_else(|| matches!(inner.state, Some(SessionState::Listening { .. })))
        {
            let history_session_id = inner
                .active
                .as_ref()
                .map(|active| active.history_session_id.clone())
                .or_else(|| history_session_id_from_state(&inner.state));
            if let Some(active) = &inner.active {
                active.llm_generation.fetch_add(1, Ordering::SeqCst);
                cancel_current_llm(&active.llm_task);
            }
            inner.active = None;
            inner.state = Some(SessionState::Idle);
            active_session_id.store(0, Ordering::SeqCst);
            (true, history_session_id)
        } else {
            (false, None)
        }
    };

    if should_emit {
        if let Some(history_session_id) = history_session_id {
            if let Err(error) = crate::history::finish_history_session(app, &history_session_id) {
                eprintln!("failed to finish history session {history_session_id}: {error}");
            }
        }
        let _ = emit_session_state(app, &SessionState::Idle);
    }
}

pub(super) async fn set_session_error_if_current(
    app: &AppHandle,
    manager: Arc<Mutex<SessionInner>>,
    active_session_id: Arc<AtomicU64>,
    session_id: u64,
    message: String,
) {
    let (should_emit, history_session_id) = {
        let mut inner = manager.lock().await;
        if inner
            .active
            .as_ref()
            .map(|active| active.id == session_id)
            .unwrap_or_else(|| matches!(inner.state, Some(SessionState::Listening { .. })))
        {
            let history_session_id = inner
                .active
                .as_ref()
                .map(|active| active.history_session_id.clone())
                .or_else(|| history_session_id_from_state(&inner.state));
            if let Some(active) = &inner.active {
                active.llm_generation.fetch_add(1, Ordering::SeqCst);
                cancel_current_llm(&active.llm_task);
            }
            inner.active = None;
            inner.state = Some(SessionState::Error {
                message: message.clone(),
                history_session_id: history_session_id.clone(),
            });
            active_session_id.store(0, Ordering::SeqCst);
            (true, history_session_id)
        } else {
            (false, None)
        }
    };

    if should_emit {
        if let Some(history_session_id) = history_session_id.clone() {
            if let Err(error) = crate::history::finish_history_session(app, &history_session_id) {
                eprintln!("failed to finish history session {history_session_id}: {error}");
            }
        }
        let _ = emit_session_state(
            app,
            &SessionState::Error {
                message,
                history_session_id,
            },
        );
    }
}

fn history_session_id_from_state(state: &Option<SessionState>) -> Option<String> {
    match state {
        Some(SessionState::Listening {
            history_session_id, ..
        })
        | Some(SessionState::Stopping {
            history_session_id: Some(history_session_id),
        })
        | Some(SessionState::Error {
            history_session_id: Some(history_session_id),
            ..
        }) => Some(history_session_id.clone()),
        _ => None,
    }
}

pub(super) fn emit_session_state(app: &AppHandle, state: &SessionState) -> Result<(), String> {
    app.emit(SESSION_STATE_EVENT, state)
        .map_err(|error| error.to_string())
}

pub(super) fn emit_asr_disconnected(app: &AppHandle) -> Result<(), String> {
    app.emit(
        ASR_EVENT,
        AsrEvent::ConnectionState {
            state: ConnectionState::Disconnected,
        },
    )
    .map_err(|error| error.to_string())
}

pub(super) fn emit_trigger_state(app: &AppHandle, paused: bool) -> Result<(), String> {
    app.emit(TRIGGER_STATE_EVENT, TriggerState { paused })
        .map_err(|error| error.to_string())
}
