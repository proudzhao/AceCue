use serde::Serialize;

use crate::llm::Usage;

#[derive(Debug, Clone, Serialize)]
pub struct HistorySessionSummary {
    pub id: String,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub job_title: Option<String>,
    pub mode: String,
    pub config_snapshot_json: String,
    pub duration_seconds: Option<i64>,
    pub transcript_count: i64,
    pub answer_count: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct TranscriptRecord {
    pub id: String,
    pub history_session_id: String,
    pub timestamp_ms: u64,
    pub speaker: String,
    pub text: String,
    pub is_final: bool,
    pub confidence: Option<f32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AnswerRecord {
    pub id: String,
    pub history_session_id: String,
    pub trigger_timestamp_ms: u64,
    pub context_snapshot: String,
    pub answer_text: String,
    pub llm_provider: String,
    pub llm_model: String,
    pub usage_input_tokens: Option<u32>,
    pub usage_output_tokens: Option<u32>,
    pub user_edited: bool,
}

#[derive(Debug, Clone)]
pub struct AnswerArchiveInput {
    pub history_session_id: String,
    pub trigger_timestamp_ms: u64,
    pub context_snapshot: String,
    pub answer_text: String,
    pub llm_provider: String,
    pub llm_model: String,
    pub usage: Option<Usage>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HistorySessionDetail {
    pub session: HistorySessionSummary,
    pub transcripts: Vec<TranscriptRecord>,
    pub answers: Vec<AnswerRecord>,
}
