use std::{
    sync::{
        atomic::{AtomicBool, AtomicU64},
        Arc, Mutex as StdMutex,
    },
    thread,
};

use serde::Serialize;
use tokio::sync::Mutex;

use super::{llm_task::ActiveLlmTask, transcript_buffer::TranscriptBuffer};

#[derive(Clone, Debug, Serialize)]
pub struct TriggerState {
    pub paused: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum SessionState {
    Idle,
    Listening {
        provider: String,
        audio_source: String,
        history_session_id: String,
    },
    Stopping {
        history_session_id: Option<String>,
    },
    Error {
        message: String,
        history_session_id: Option<String>,
    },
}

#[derive(Clone)]
pub struct SessionManager {
    pub(super) inner: Arc<Mutex<SessionInner>>,
    pub(super) active_session_id: Arc<AtomicU64>,
}

#[derive(Default)]
pub(super) struct SessionInner {
    pub(super) state: Option<SessionState>,
    pub(super) active: Option<ActiveSession>,
    pub(super) next_id: u64,
}

pub(super) struct ActiveSession {
    pub(super) id: u64,
    pub(super) provider: String,
    pub(super) history_session_id: String,
    pub(super) stop_requested: Arc<AtomicBool>,
    pub(super) trigger_paused: Arc<AtomicBool>,
    pub(super) transcript_buffer: Arc<StdMutex<TranscriptBuffer>>,
    pub(super) llm_generation: Arc<AtomicU64>,
    pub(super) llm_task: Arc<StdMutex<Option<ActiveLlmTask>>>,
    pub(super) worker: thread::JoinHandle<()>,
}

impl Default for SessionManager {
    fn default() -> Self {
        Self {
            inner: Arc::new(Mutex::new(SessionInner::default())),
            active_session_id: Arc::new(AtomicU64::new(0)),
        }
    }
}
