use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc,
};

use super::{
    llm_task::LlmGenerationGuard,
    state::{SessionManager, SessionState},
    transcript_buffer::TranscriptBuffer,
};

#[tokio::test]
async fn starts_idle() {
    let manager = SessionManager::default();

    assert!(matches!(manager.current_state().await, SessionState::Idle));
}

#[tokio::test]
async fn prevents_double_start() {
    let manager = SessionManager::default();

    assert!(manager
        .prepare_start_with_history("mock", "microphone", "history-1")
        .await
        .is_ok());
    assert!(manager
        .prepare_start_with_history("mock", "microphone", "history-2")
        .await
        .is_err());
}

#[test]
fn transcript_buffer_keeps_recent_sentences() {
    let mut buffer = TranscriptBuffer::default();

    buffer.push_sentence(1_000, "old question".to_string());
    buffer.push_sentence(32_000, "recent question".to_string());

    assert_eq!(buffer.recent_context(32_000), "recent question");
}

#[test]
fn transcript_buffer_returns_latest_recent_context() {
    let mut buffer = TranscriptBuffer::default();

    buffer.push_sentence(1_000, "old question".to_string());
    buffer.push_sentence(32_000, "recent question".to_string());
    buffer.push_sentence(33_000, "follow up".to_string());

    assert_eq!(
        buffer.recent_context_latest(),
        Some((33_000, "recent question\nfollow up".to_string()))
    );
}

#[test]
fn transcript_buffer_latest_context_is_none_when_empty() {
    let mut buffer = TranscriptBuffer::default();

    assert_eq!(buffer.recent_context_latest(), None);
}

#[test]
fn llm_guard_requires_current_generation_and_session() {
    let active_session_id = Arc::new(AtomicU64::new(7));
    let current_generation = Arc::new(AtomicU64::new(2));
    let cancel_requested = Arc::new(AtomicBool::new(false));
    let guard = LlmGenerationGuard {
        session_id: 7,
        history_session_id: "history-7".to_string(),
        trigger_timestamp_ms: 1_000,
        active_session_id: Arc::clone(&active_session_id),
        generation: 2,
        current_generation: Arc::clone(&current_generation),
        cancel_requested: Arc::clone(&cancel_requested),
    };

    assert!(guard.is_current());

    current_generation.store(3, Ordering::SeqCst);
    assert!(!guard.is_current());

    current_generation.store(2, Ordering::SeqCst);
    active_session_id.store(8, Ordering::SeqCst);
    assert!(!guard.is_current());
}

#[test]
fn llm_guard_obeys_cancellation_flag() {
    let cancel_requested = Arc::new(AtomicBool::new(false));
    let guard = LlmGenerationGuard {
        session_id: 1,
        history_session_id: "history-1".to_string(),
        trigger_timestamp_ms: 1_000,
        active_session_id: Arc::new(AtomicU64::new(1)),
        generation: 1,
        current_generation: Arc::new(AtomicU64::new(1)),
        cancel_requested: Arc::clone(&cancel_requested),
    };

    assert!(guard.is_current());
    cancel_requested.store(true, Ordering::SeqCst);
    assert!(!guard.is_current());
}
