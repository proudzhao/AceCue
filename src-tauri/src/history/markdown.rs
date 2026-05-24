use std::{fs, path::PathBuf};

use tauri::{AppHandle, Manager};

use super::models::{HistorySessionDetail, HistorySessionSummary};

pub(super) fn render_history_markdown(detail: &HistorySessionDetail) -> String {
    let config_snapshot: serde_json::Value =
        serde_json::from_str(&detail.session.config_snapshot_json)
            .unwrap_or(serde_json::Value::Null);
    let role_title = config_snapshot
        .get("role_title")
        .and_then(|value| value.as_str())
        .or(detail.session.job_title.as_deref())
        .unwrap_or("未命名面试");
    let interview_type = config_snapshot
        .get("interview_type")
        .and_then(|value| value.as_str())
        .unwrap_or(detail.session.mode.as_str());
    let job_description = config_snapshot
        .get("job_description")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let candidate_background = config_snapshot
        .get("candidate_background")
        .and_then(|value| value.as_str())
        .unwrap_or("");

    let mut markdown = String::new();
    markdown.push_str("# AceCue 面试复盘\n\n");
    markdown.push_str("## Session\n\n");
    markdown.push_str(&format!("- ID: `{}`\n", detail.session.id));
    markdown.push_str(&format!("- 职位: {}\n", role_title));
    markdown.push_str(&format!("- 类型: {}\n", interview_type));
    markdown.push_str(&format!("- 开始时间: {}\n", detail.session.started_at));
    markdown.push_str(&format!(
        "- 结束时间: {}\n",
        detail
            .session
            .ended_at
            .map(|value| value.to_string())
            .unwrap_or_else(|| "未结束".to_string())
    ));
    markdown.push_str(&format!(
        "- 时长: {}\n",
        detail
            .session
            .duration_seconds
            .map(|value| format!("{value}s"))
            .unwrap_or_else(|| "running".to_string())
    ));
    markdown.push_str(&format!(
        "- Transcript 数量: {}\n",
        detail.session.transcript_count
    ));
    markdown.push_str(&format!(
        "- Answer 数量: {}\n\n",
        detail.session.answer_count
    ));

    markdown.push_str("## Config Snapshot\n\n");
    markdown.push_str(&format!("- Role: {}\n", role_title));
    markdown.push_str(&format!("- Mode: {}\n", interview_type));
    if !job_description.trim().is_empty() {
        markdown.push_str(&format!("- JD: {}\n", job_description.trim()));
    }
    if !candidate_background.trim().is_empty() {
        markdown.push_str(&format!(
            "- Candidate Background: {}\n",
            candidate_background.trim()
        ));
    }
    markdown.push('\n');

    markdown.push_str("## Transcript\n\n");
    if detail.transcripts.is_empty() {
        markdown.push_str("_暂无 transcript._\n\n");
    } else {
        for transcript in &detail.transcripts {
            markdown.push_str(&format!(
                "- [{}ms] **{}**: {}\n",
                transcript.timestamp_ms,
                transcript.speaker,
                transcript.text.trim()
            ));
        }
        markdown.push('\n');
    }

    markdown.push_str("## Answers\n\n");
    if detail.answers.is_empty() {
        markdown.push_str("_暂无 answer._\n");
    } else {
        for (index, answer) in detail.answers.iter().enumerate() {
            markdown.push_str(&format!(
                "### Answer {} · {}ms\n\n",
                index + 1,
                answer.trigger_timestamp_ms
            ));
            markdown.push_str("#### Context\n\n");
            markdown.push_str("```text\n");
            markdown.push_str(answer.context_snapshot.trim());
            markdown.push_str("\n```\n\n");
            markdown.push_str("#### Answer\n\n");
            markdown.push_str(answer.answer_text.trim());
            markdown.push_str("\n\n");
            markdown.push_str(&format!(
                "_Provider: {} · Model: {}",
                answer.llm_provider, answer.llm_model
            ));
            if let (Some(input), Some(output)) =
                (answer.usage_input_tokens, answer.usage_output_tokens)
            {
                markdown.push_str(&format!(" · Tokens: {input}/{output}"));
            }
            markdown.push_str("_\n\n");
        }
    }

    markdown
}

pub(super) fn history_export_path(
    app: &AppHandle,
    session: &HistorySessionSummary,
) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("failed to resolve app data directory: {error}"))?
        .join("exports");
    fs::create_dir_all(&dir).map_err(|error| {
        format!(
            "failed to create export directory {}: {error}",
            dir.display()
        )
    })?;

    Ok(dir.join(format!(
        "acecue-history-{}-{}.md",
        sanitize_filename_segment(session.job_title.as_deref().unwrap_or("session")),
        session.started_at
    )))
}

pub(super) fn sanitize_filename_segment(raw: &str) -> String {
    let sanitized = raw
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
                character
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .to_string();

    if sanitized.is_empty() {
        "session".to_string()
    } else {
        sanitized.chars().take(48).collect()
    }
}
