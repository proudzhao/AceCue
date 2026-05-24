use super::markdown::{render_history_markdown, sanitize_filename_segment};
use super::models::AnswerArchiveInput;
use super::repository::{
    create_history_session_in_connection, delete_history_session_in_connection,
    finish_history_session_in_connection, get_history_detail_from_connection,
    get_history_session_from_connection, list_history_sessions_from_connection,
    rename_history_session_in_connection,
};
use crate::config::InterviewConfig;

fn history_test_connection() -> rusqlite::Connection {
    let connection = rusqlite::Connection::open_in_memory().unwrap();
    connection
        .execute_batch(
            "CREATE TABLE history_sessions (
                    id TEXT PRIMARY KEY,
                    started_at INTEGER NOT NULL,
                    ended_at INTEGER,
                    job_title TEXT,
                    mode TEXT NOT NULL,
                    config_snapshot_json TEXT NOT NULL
                );

                CREATE TABLE transcripts (
                    id TEXT PRIMARY KEY,
                    history_session_id TEXT NOT NULL REFERENCES history_sessions(id),
                    timestamp_ms INTEGER NOT NULL,
                    speaker TEXT NOT NULL,
                    text TEXT NOT NULL,
                    is_final INTEGER NOT NULL,
                    confidence REAL
                );

                CREATE TABLE answers (
                    id TEXT PRIMARY KEY,
                    history_session_id TEXT NOT NULL REFERENCES history_sessions(id),
                    trigger_timestamp_ms INTEGER NOT NULL,
                    context_snapshot TEXT NOT NULL,
                    answer_text TEXT NOT NULL,
                    llm_provider TEXT NOT NULL,
                    llm_model TEXT NOT NULL,
                    usage_input_tokens INTEGER,
                    usage_output_tokens INTEGER,
                    user_edited INTEGER DEFAULT 0
                );",
        )
        .unwrap();
    connection
}

#[test]
fn create_history_session_persists_config_snapshot() {
    let connection = history_test_connection();
    let config = InterviewConfig {
        role_title: "M3 Persistence Engineer".to_string(),
        interview_type: "system-design".to_string(),
        job_description: "Encrypted local history".to_string(),
        candidate_background: "Rust and Tauri".to_string(),
        answer_style: "natural".to_string(),
        llm_model: "deepseek-chat".to_string(),
        temperature: 0.2,
    };

    create_history_session_in_connection(&connection, "session-1", 10, &config).unwrap();
    let session = get_history_session_from_connection(&connection, "session-1")
        .unwrap()
        .unwrap();

    assert_eq!(session.id, "session-1");
    assert_eq!(session.started_at, 10);
    assert_eq!(session.ended_at, None);
    assert_eq!(session.duration_seconds, None);
    assert_eq!(session.transcript_count, 0);
    assert_eq!(session.answer_count, 0);
    assert_eq!(
        session.job_title.as_deref(),
        Some("M3 Persistence Engineer")
    );
    assert_eq!(session.mode, "system-design");
    assert!(session
        .config_snapshot_json
        .contains("\"role_title\":\"M3 Persistence Engineer\""));
}

#[test]
fn finish_history_session_sets_ended_at_once() {
    let connection = history_test_connection();
    let config = InterviewConfig::default();

    create_history_session_in_connection(&connection, "session-1", 10, &config).unwrap();
    finish_history_session_in_connection(&connection, "session-1", 20).unwrap();
    finish_history_session_in_connection(&connection, "session-1", 30).unwrap();

    let session = get_history_session_from_connection(&connection, "session-1")
        .unwrap()
        .unwrap();
    assert_eq!(session.ended_at, Some(20));
}

#[test]
fn rename_history_session_updates_job_title() {
    let connection = history_test_connection();
    let config = InterviewConfig::default();

    create_history_session_in_connection(&connection, "session-1", 10, &config).unwrap();
    rename_history_session_in_connection(&connection, "session-1", "Backend interview").unwrap();

    let session = get_history_session_from_connection(&connection, "session-1")
        .unwrap()
        .unwrap();
    assert_eq!(session.job_title.as_deref(), Some("Backend interview"));
}

#[test]
fn delete_history_session_removes_children_and_session() {
    let mut connection = history_test_connection();
    let config = InterviewConfig::default();
    create_history_session_in_connection(&connection, "session-1", 10, &config).unwrap();
    super::repository::insert_or_merge_transcript_in_connection(
        &connection,
        super::repository::TranscriptInput {
            history_session_id: "session-1".to_string(),
            timestamp_ms: 1_000,
            speaker: "interviewer".to_string(),
            text: "first question".to_string(),
            is_final: true,
            confidence: None,
        },
    )
    .unwrap();
    super::repository::insert_answer_in_connection(
        &connection,
        AnswerArchiveInput {
            history_session_id: "session-1".to_string(),
            trigger_timestamp_ms: 1_000,
            context_snapshot: "first question".to_string(),
            answer_text: "answer".to_string(),
            llm_provider: "deepseek".to_string(),
            llm_model: "deepseek-chat".to_string(),
            usage: None,
        },
    )
    .unwrap();

    delete_history_session_in_connection(&mut connection, "session-1").unwrap();

    assert!(
        get_history_session_from_connection(&connection, "session-1")
            .unwrap()
            .is_none()
    );
    assert!(
        super::repository::list_transcripts_from_connection(&connection, "session-1")
            .unwrap()
            .is_empty()
    );
    assert!(
        super::repository::list_answers_from_connection(&connection, "session-1")
            .unwrap()
            .is_empty()
    );
}

#[test]
fn list_history_sessions_limits_and_orders_latest_first() {
    let connection = history_test_connection();
    let config = InterviewConfig::default();

    create_history_session_in_connection(&connection, "older", 10, &config).unwrap();
    create_history_session_in_connection(&connection, "newer", 20, &config).unwrap();

    let sessions = list_history_sessions_from_connection(&connection, 1).unwrap();

    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].id, "newer");
}

#[test]
fn history_summary_includes_duration_and_counts() {
    let connection = history_test_connection();
    let config = InterviewConfig::default();

    create_history_session_in_connection(&connection, "session-1", 10, &config).unwrap();
    finish_history_session_in_connection(&connection, "session-1", 25).unwrap();
    super::repository::insert_or_merge_transcript_in_connection(
        &connection,
        super::repository::TranscriptInput {
            history_session_id: "session-1".to_string(),
            timestamp_ms: 1_000,
            speaker: "interviewer".to_string(),
            text: "first question".to_string(),
            is_final: true,
            confidence: None,
        },
    )
    .unwrap();
    super::repository::insert_answer_in_connection(
        &connection,
        AnswerArchiveInput {
            history_session_id: "session-1".to_string(),
            trigger_timestamp_ms: 1_000,
            context_snapshot: "first question".to_string(),
            answer_text: "answer".to_string(),
            llm_provider: "deepseek".to_string(),
            llm_model: "deepseek-chat".to_string(),
            usage: None,
        },
    )
    .unwrap();

    let session = get_history_session_from_connection(&connection, "session-1")
        .unwrap()
        .unwrap();

    assert_eq!(session.duration_seconds, Some(15));
    assert_eq!(session.transcript_count, 1);
    assert_eq!(session.answer_count, 1);
}

#[test]
fn history_detail_includes_session_transcripts_and_answers() {
    let connection = history_test_connection();
    let config = InterviewConfig::default();

    create_history_session_in_connection(&connection, "session-1", 10, &config).unwrap();
    super::repository::insert_or_merge_transcript_in_connection(
        &connection,
        super::repository::TranscriptInput {
            history_session_id: "session-1".to_string(),
            timestamp_ms: 1_000,
            speaker: "interviewer".to_string(),
            text: "first question".to_string(),
            is_final: true,
            confidence: None,
        },
    )
    .unwrap();
    super::repository::insert_answer_in_connection(
        &connection,
        AnswerArchiveInput {
            history_session_id: "session-1".to_string(),
            trigger_timestamp_ms: 1_000,
            context_snapshot: "first question".to_string(),
            answer_text: "first answer".to_string(),
            llm_provider: "deepseek".to_string(),
            llm_model: "deepseek-chat".to_string(),
            usage: None,
        },
    )
    .unwrap();

    let detail = get_history_detail_from_connection(&connection, "session-1")
        .unwrap()
        .unwrap();

    assert_eq!(detail.session.id, "session-1");
    assert_eq!(detail.transcripts.len(), 1);
    assert_eq!(detail.answers.len(), 1);
}

#[test]
fn history_markdown_contains_core_sections_without_key_material() {
    let connection = history_test_connection();
    let config = InterviewConfig {
        role_title: "Rust Engineer".to_string(),
        interview_type: "technical".to_string(),
        job_description: "Build secure storage.".to_string(),
        candidate_background: "Tauri".to_string(),
        ..Default::default()
    };

    create_history_session_in_connection(&connection, "session-1", 10, &config).unwrap();
    super::repository::insert_or_merge_transcript_in_connection(
        &connection,
        super::repository::TranscriptInput {
            history_session_id: "session-1".to_string(),
            timestamp_ms: 1_000,
            speaker: "interviewer".to_string(),
            text: "Explain SQLCipher".to_string(),
            is_final: true,
            confidence: None,
        },
    )
    .unwrap();
    super::repository::insert_answer_in_connection(
        &connection,
        AnswerArchiveInput {
            history_session_id: "session-1".to_string(),
            trigger_timestamp_ms: 1_000,
            context_snapshot: "Explain SQLCipher".to_string(),
            answer_text: "SQLCipher encrypts SQLite pages.".to_string(),
            llm_provider: "deepseek".to_string(),
            llm_model: "deepseek-chat".to_string(),
            usage: Some(crate::llm::Usage {
                input_tokens: 3,
                output_tokens: 4,
            }),
        },
    )
    .unwrap();

    let detail = get_history_detail_from_connection(&connection, "session-1")
        .unwrap()
        .unwrap();
    let markdown = render_history_markdown(&detail);

    assert!(markdown.contains("# AceCue 面试复盘"));
    assert!(markdown.contains("## Transcript"));
    assert!(markdown.contains("Explain SQLCipher"));
    assert!(markdown.contains("SQLCipher encrypts SQLite pages."));
    assert!(!markdown.to_lowercase().contains("api key"));
    assert!(!markdown.contains("sk-"));
}

#[test]
fn export_filename_segment_is_safe_and_bounded() {
    let sanitized = sanitize_filename_segment("Senior Rust / Tauri Engineer: M3?");

    assert!(sanitized.starts_with("Senior-Rust"));
    assert!(!sanitized.contains('/'));
    assert!(sanitized.len() <= 48);
}

#[test]
fn archives_sentence_end_transcript() {
    let connection = history_test_connection();
    let config = InterviewConfig::default();
    create_history_session_in_connection(&connection, "session-1", 10, &config).unwrap();

    super::repository::insert_or_merge_transcript_in_connection(
        &connection,
        super::repository::TranscriptInput {
            history_session_id: "session-1".to_string(),
            timestamp_ms: 1_000,
            speaker: "interviewer".to_string(),
            text: "请介绍一下你自己".to_string(),
            is_final: true,
            confidence: None,
        },
    )
    .unwrap();

    let transcripts =
        super::repository::list_transcripts_from_connection(&connection, "session-1").unwrap();
    assert_eq!(transcripts.len(), 1);
    assert_eq!(transcripts[0].text, "请介绍一下你自己");
    assert_eq!(transcripts[0].speaker, "interviewer");
    assert!(transcripts[0].is_final);
    assert_eq!(transcripts[0].confidence, None);
}

#[test]
fn transcript_archive_skips_partial_events() {
    let event = crate::asr::AsrEvent::Partial {
        text: "partial".to_string(),
        timestamp_ms: 1_000,
        speaker: crate::asr::Speaker::Interviewer,
    };

    assert!(super::repository::transcript_input_from_asr_event("session-1", &event).is_none());
}

#[test]
fn transcript_archive_merges_sentence_end_and_final_duplicates() {
    let connection = history_test_connection();
    let config = InterviewConfig::default();
    create_history_session_in_connection(&connection, "session-1", 10, &config).unwrap();

    super::repository::insert_or_merge_transcript_in_connection(
        &connection,
        super::repository::TranscriptInput {
            history_session_id: "session-1".to_string(),
            timestamp_ms: 1_000,
            speaker: "interviewer".to_string(),
            text: "What is Rust ownership?".to_string(),
            is_final: true,
            confidence: None,
        },
    )
    .unwrap();
    super::repository::insert_or_merge_transcript_in_connection(
        &connection,
        super::repository::TranscriptInput {
            history_session_id: "session-1".to_string(),
            timestamp_ms: 1_200,
            speaker: "interviewer".to_string(),
            text: "What is Rust ownership?".to_string(),
            is_final: true,
            confidence: Some(0.92),
        },
    )
    .unwrap();

    let transcripts =
        super::repository::list_transcripts_from_connection(&connection, "session-1").unwrap();
    assert_eq!(transcripts.len(), 1);
    assert_eq!(transcripts[0].confidence, Some(0.92));
}

#[test]
fn list_transcripts_orders_by_timestamp() {
    let connection = history_test_connection();
    let config = InterviewConfig::default();
    create_history_session_in_connection(&connection, "session-1", 10, &config).unwrap();

    for (timestamp_ms, text) in [(2_000, "second"), (1_000, "first")] {
        super::repository::insert_or_merge_transcript_in_connection(
            &connection,
            super::repository::TranscriptInput {
                history_session_id: "session-1".to_string(),
                timestamp_ms,
                speaker: "interviewer".to_string(),
                text: text.to_string(),
                is_final: true,
                confidence: None,
            },
        )
        .unwrap();
    }

    let transcripts =
        super::repository::list_transcripts_from_connection(&connection, "session-1").unwrap();
    assert_eq!(transcripts[0].text, "first");
    assert_eq!(transcripts[1].text, "second");
}

#[test]
fn archives_completed_answer_with_context_and_usage() {
    let connection = history_test_connection();
    let config = InterviewConfig::default();
    create_history_session_in_connection(&connection, "session-1", 10, &config).unwrap();

    super::repository::insert_answer_in_connection(
        &connection,
        AnswerArchiveInput {
            history_session_id: "session-1".to_string(),
            trigger_timestamp_ms: 2_000,
            context_snapshot: "Tell me about ownership.".to_string(),
            answer_text: "Ownership controls memory without GC.".to_string(),
            llm_provider: "deepseek".to_string(),
            llm_model: "deepseek-chat".to_string(),
            usage: Some(crate::llm::Usage {
                input_tokens: 12,
                output_tokens: 8,
            }),
        },
    )
    .unwrap();

    let answers =
        super::repository::list_answers_from_connection(&connection, "session-1").unwrap();
    assert_eq!(answers.len(), 1);
    assert_eq!(answers[0].context_snapshot, "Tell me about ownership.");
    assert_eq!(
        answers[0].answer_text,
        "Ownership controls memory without GC."
    );
    assert_eq!(answers[0].llm_provider, "deepseek");
    assert_eq!(answers[0].llm_model, "deepseek-chat");
    assert_eq!(answers[0].usage_input_tokens, Some(12));
    assert_eq!(answers[0].usage_output_tokens, Some(8));
    assert!(!answers[0].user_edited);
}

#[test]
fn answer_archive_skips_empty_answer_text() {
    let connection = history_test_connection();
    let config = InterviewConfig::default();
    create_history_session_in_connection(&connection, "session-1", 10, &config).unwrap();

    super::repository::insert_answer_in_connection(
        &connection,
        AnswerArchiveInput {
            history_session_id: "session-1".to_string(),
            trigger_timestamp_ms: 2_000,
            context_snapshot: "context".to_string(),
            answer_text: "   ".to_string(),
            llm_provider: "deepseek".to_string(),
            llm_model: "deepseek-chat".to_string(),
            usage: None,
        },
    )
    .unwrap();

    let answers =
        super::repository::list_answers_from_connection(&connection, "session-1").unwrap();
    assert!(answers.is_empty());
}

#[test]
fn list_answers_orders_by_trigger_timestamp() {
    let connection = history_test_connection();
    let config = InterviewConfig::default();
    create_history_session_in_connection(&connection, "session-1", 10, &config).unwrap();

    for (trigger_timestamp_ms, answer_text) in [(2_000, "second"), (1_000, "first")] {
        super::repository::insert_answer_in_connection(
            &connection,
            AnswerArchiveInput {
                history_session_id: "session-1".to_string(),
                trigger_timestamp_ms,
                context_snapshot: "context".to_string(),
                answer_text: answer_text.to_string(),
                llm_provider: "deepseek".to_string(),
                llm_model: "deepseek-chat".to_string(),
                usage: None,
            },
        )
        .unwrap();
    }

    let answers =
        super::repository::list_answers_from_connection(&connection, "session-1").unwrap();
    assert_eq!(answers[0].answer_text, "first");
    assert_eq!(answers[1].answer_text, "second");
}
