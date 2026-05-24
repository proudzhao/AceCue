use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, Mutex as StdMutex,
};
use std::thread;

use tauri::AppHandle;

use crate::config::InterviewConfig;

use super::{
    llm_task::{ActiveLlmTask, LlmGenerationGuard},
    state::{ActiveSession, SessionManager, SessionState},
    transcript_buffer::TranscriptBuffer,
};

impl SessionManager {
    pub(super) async fn current_state(&self) -> SessionState {
        self.inner
            .lock()
            .await
            .state
            .clone()
            .unwrap_or(SessionState::Idle)
    }

    pub(super) async fn prepare_start(
        &self,
        app: &AppHandle,
        provider: &str,
        audio_source: &str,
        config: &InterviewConfig,
    ) -> Result<(u64, String), String> {
        let mut inner = self.inner.lock().await;

        if matches!(
            inner.state,
            Some(SessionState::Listening { .. }) | Some(SessionState::Stopping { .. })
        ) {
            let provider = inner
                .active
                .as_ref()
                .map(|active| active.provider.as_str())
                .unwrap_or(provider);
            return Err(format!("session is already listening via {provider}"));
        }

        let history_session_id = crate::history::create_history_session(app, config)?;
        inner.next_id += 1;
        let session_id = inner.next_id;
        inner.state = Some(SessionState::Listening {
            provider: provider.to_string(),
            audio_source: audio_source.to_string(),
            history_session_id: history_session_id.clone(),
        });
        self.active_session_id.store(session_id, Ordering::SeqCst);
        Ok((session_id, history_session_id))
    }

    #[cfg(test)]
    pub(super) async fn prepare_start_with_history(
        &self,
        provider: &str,
        audio_source: &str,
        history_session_id: &str,
    ) -> Result<u64, String> {
        let mut inner = self.inner.lock().await;

        if matches!(
            inner.state,
            Some(SessionState::Listening { .. }) | Some(SessionState::Stopping { .. })
        ) {
            let provider = inner
                .active
                .as_ref()
                .map(|active| active.provider.as_str())
                .unwrap_or(provider);
            return Err(format!("session is already listening via {provider}"));
        }

        inner.next_id += 1;
        let session_id = inner.next_id;
        inner.state = Some(SessionState::Listening {
            provider: provider.to_string(),
            audio_source: audio_source.to_string(),
            history_session_id: history_session_id.to_string(),
        });
        self.active_session_id.store(session_id, Ordering::SeqCst);
        Ok(session_id)
    }

    pub(super) async fn attach_worker(
        &self,
        session_id: u64,
        provider: &str,
        history_session_id: String,
        stop_requested: Arc<AtomicBool>,
        trigger_paused: Arc<AtomicBool>,
        transcript_buffer: Arc<StdMutex<TranscriptBuffer>>,
        llm_generation: Arc<AtomicU64>,
        llm_task: Arc<StdMutex<Option<ActiveLlmTask>>>,
        worker: thread::JoinHandle<()>,
    ) -> Result<(), String> {
        let mut inner = self.inner.lock().await;

        if !matches!(inner.state, Some(SessionState::Listening { .. })) {
            stop_requested.store(true, Ordering::SeqCst);
            return Err("session is no longer listening".to_string());
        }

        inner.active = Some(ActiveSession {
            id: session_id,
            provider: provider.to_string(),
            history_session_id,
            stop_requested,
            trigger_paused,
            transcript_buffer,
            llm_generation,
            llm_task,
            worker,
        });

        Ok(())
    }

    pub(super) async fn take_active_for_stop(&self) -> Option<ActiveSession> {
        let mut inner = self.inner.lock().await;
        let history_session_id = inner
            .active
            .as_ref()
            .map(|active| active.history_session_id.clone());
        inner.state = Some(SessionState::Stopping { history_session_id });
        self.active_session_id.store(0, Ordering::SeqCst);
        inner.active.take()
    }

    pub(super) async fn set_idle(&self) {
        let mut inner = self.inner.lock().await;
        inner.state = Some(SessionState::Idle);
        inner.active = None;
        self.active_session_id.store(0, Ordering::SeqCst);
    }

    pub(super) async fn set_trigger_paused(&self, paused: bool) -> bool {
        let inner = self.inner.lock().await;
        if let Some(active) = &inner.active {
            active.trigger_paused.store(paused, Ordering::SeqCst);
            true
        } else {
            false
        }
    }

    pub(super) async fn is_trigger_paused(&self) -> bool {
        let inner = self.inner.lock().await;
        inner
            .active
            .as_ref()
            .map(|a| a.trigger_paused.load(Ordering::SeqCst))
            .unwrap_or(false)
    }

    pub(super) async fn prepare_rerun(
        &self,
    ) -> Result<
        (
            String,
            LlmGenerationGuard,
            Arc<StdMutex<Option<ActiveLlmTask>>>,
        ),
        String,
    > {
        let inner = self.inner.lock().await;
        let active = inner
            .active
            .as_ref()
            .ok_or_else(|| "no active session to rerun".to_string())?;
        let (trigger_timestamp_ms, recent_context) = {
            let mut transcript_buffer = active
                .transcript_buffer
                .lock()
                .map_err(|_| "transcript buffer lock poisoned".to_string())?;
            transcript_buffer
                .recent_context_latest()
                .ok_or_else(|| "no transcript available for rerun".to_string())?
        };
        let generation = active.llm_generation.fetch_add(1, Ordering::SeqCst) + 1;
        let guard = LlmGenerationGuard {
            session_id: active.id,
            history_session_id: active.history_session_id.clone(),
            trigger_timestamp_ms,
            active_session_id: Arc::clone(&self.active_session_id),
            generation,
            current_generation: Arc::clone(&active.llm_generation),
            cancel_requested: Arc::new(AtomicBool::new(false)),
        };

        Ok((recent_context, guard, Arc::clone(&active.llm_task)))
    }
}
