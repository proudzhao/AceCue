//! History session persistence.
//!
//! M3 binds each formal interview session to one encrypted database row.

pub(crate) mod commands;
mod markdown;
mod models;
mod repository;

pub use commands::{
    archive_asr_transcript_event, archive_llm_answer, create_history_session,
    finish_history_session,
};
pub use models::AnswerArchiveInput;

#[cfg(test)]
mod tests;
