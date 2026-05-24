use std::time::Duration;

pub(crate) mod commands;
mod events;
mod llm_task;
mod manager;
mod state;
mod transcript_buffer;
mod worker;

pub use commands::{
    pause_trigger_from_shortcut, rerun_answer_from_shortcut, toggle_trigger_from_shortcut,
};
pub use state::SessionManager;

const SESSION_STATE_EVENT: &str = "acecue://session-state";
const TRIGGER_STATE_EVENT: &str = "acecue://trigger-state";
const ASR_EVENT: &str = "acecue://asr-event";
const LLM_TRIGGER_DEBOUNCE: Duration = Duration::from_secs(3);
const TRANSCRIPT_WINDOW_MS: u64 = 30_000;

#[cfg(test)]
mod tests;
