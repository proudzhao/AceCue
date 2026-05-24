use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, Mutex as StdMutex,
};

use tauri::{AppHandle, Emitter};
use tokio::task::JoinHandle;

use crate::{
    history::AnswerArchiveInput,
    llm::{ChatRequest, DeepSeekProvider, LlmEvent, LlmProvider, LLM_EVENT},
};

pub(super) struct ActiveLlmTask {
    pub(super) cancel_requested: Arc<AtomicBool>,
    pub(super) handle: JoinHandle<()>,
}

pub(super) fn spawn_llm_answer(
    app: AppHandle,
    api_key: String,
    request: ChatRequest,
    guard: LlmGenerationGuard,
    llm_task: Arc<StdMutex<Option<ActiveLlmTask>>>,
    archive: AnswerArchiveContext,
) {
    cancel_current_llm(&llm_task);

    if let Err(error) = app.emit(
        LLM_EVENT,
        LlmEvent::Started {
            trigger_timestamp_ms: guard.trigger_timestamp_ms,
        },
    ) {
        eprintln!("failed to emit LLM start event from session trigger: {error}");
    }

    let cancel_requested = Arc::clone(&guard.cancel_requested);
    let handle = tokio::spawn(async move {
        if let Err(message) =
            stream_llm_answer(app.clone(), api_key, request, &guard, archive).await
        {
            if guard.is_current() {
                let _ = app.emit(LLM_EVENT, LlmEvent::Error { message });
            }
        }
    });

    if let Ok(mut slot) = llm_task.lock() {
        *slot = Some(ActiveLlmTask {
            cancel_requested,
            handle,
        });
    } else {
        handle.abort();
    }
}

pub(super) fn cancel_current_llm(llm_task: &Arc<StdMutex<Option<ActiveLlmTask>>>) {
    let Ok(mut slot) = llm_task.lock() else {
        return;
    };

    if let Some(task) = slot.take() {
        task.cancel_requested.store(true, Ordering::SeqCst);
        task.handle.abort();
    }
}

async fn stream_llm_answer(
    app: AppHandle,
    api_key: String,
    request: ChatRequest,
    guard: &LlmGenerationGuard,
    archive: AnswerArchiveContext,
) -> Result<(), String> {
    if !guard.is_current() {
        return Ok(());
    }

    let provider = DeepSeekProvider::new(api_key);
    let mut stream = provider
        .stream_chat(request)
        .await
        .map_err(|error| error.to_string())?;
    let mut events = stream.events().map_err(|error| error.to_string())?;
    let mut answer_text = String::new();
    let mut answer_archived = false;

    while let Some(event) = events.recv().await {
        if !guard.is_current() {
            break;
        }

        match &event {
            LlmEvent::Delta { text } => {
                answer_text.push_str(text);
            }
            LlmEvent::Done { usage } => {
                if guard.is_current() && !answer_archived {
                    let input = AnswerArchiveInput {
                        history_session_id: archive.history_session_id.clone(),
                        trigger_timestamp_ms: archive.trigger_timestamp_ms,
                        context_snapshot: archive.context_snapshot.clone(),
                        answer_text: answer_text.clone(),
                        llm_provider: archive.llm_provider.clone(),
                        llm_model: archive.llm_model.clone(),
                        usage: Some(usage.clone()),
                    };
                    if let Err(error) = crate::history::archive_llm_answer(&app, input) {
                        eprintln!(
                            "failed to archive LLM answer for history session {}: {error}",
                            archive.history_session_id
                        );
                    }
                    answer_archived = true;
                }
            }
            LlmEvent::Started { .. } | LlmEvent::Cancelled { .. } | LlmEvent::Error { .. } => {}
        }

        if let Err(error) = app.emit(LLM_EVENT, event) {
            eprintln!("failed to emit LLM event from session trigger: {error}");
        }
    }

    Ok(())
}

#[derive(Clone)]
pub(super) struct LlmGenerationGuard {
    pub(super) session_id: u64,
    pub(super) history_session_id: String,
    pub(super) trigger_timestamp_ms: u64,
    pub(super) active_session_id: Arc<AtomicU64>,
    pub(super) generation: u64,
    pub(super) current_generation: Arc<AtomicU64>,
    pub(super) cancel_requested: Arc<AtomicBool>,
}

#[derive(Clone)]
pub(super) struct AnswerArchiveContext {
    pub(super) history_session_id: String,
    pub(super) trigger_timestamp_ms: u64,
    pub(super) context_snapshot: String,
    pub(super) llm_provider: String,
    pub(super) llm_model: String,
}

impl LlmGenerationGuard {
    pub(super) fn is_current(&self) -> bool {
        self.active_session_id.load(Ordering::SeqCst) == self.session_id
            && self.current_generation.load(Ordering::SeqCst) == self.generation
            && !self.cancel_requested.load(Ordering::SeqCst)
    }
}
