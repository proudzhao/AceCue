//! Prompt builder — independent boundary that assembles the LLM system
//! prompt and ChatRequest from InterviewConfig and transcript context.
//!
//! Session and provider code should only consume `ChatRequest`; all
//! prompt assembly logic lives here.

use crate::config::InterviewConfig;
use crate::llm::{ChatRequest, Message, MessageRole};

const MAX_SYSTEM_PROMPT_CHARS: usize = 2_000;
const MAX_USER_MESSAGE_CHARS: usize = 1_500;
const DEFAULT_MAX_TOKENS: u32 = 700;
const ANSWER_FORMAT_INSTRUCTION: &str = r#"请严格按以下格式输出，不要使用 Markdown 标题，不要输出额外解释：
HEADLINE: 一句话直接回答问题，说明核心结论，约 30-60 个中文字符
POINTS:
- 每条要点用 2-4 句说明原因、机制、做法或权衡，约 80-200 个中文字符
- 根据问题复杂度自行决定要点数量，不要固定条数，也不要为了凑数重复表达
DETAILS:
- 可选补充，可给一个落地例子、项目经验或注意事项，约 80-160 个中文字符

约束：
- 如果一个 POINT 与 HEADLINE 含义相同，不要输出该 POINT。
- POINT 不要只写关键词或短语，要包含可直接口述的解释。
- 技术题优先说明“是什么 / 为什么 / 怎么做 / 注意点”中的 2-3 个。
- POINTS 数量由问题复杂度决定；简单问题可以少写，复杂问题应补充足够要点。
- DETAILS 最多 2 条。
- 没有 DETAILS 时仍保留 DETAILS: 标题，但可以不写条目。
- 不要输出 #、##、``` 或 JSON。"#;

/// Build a fully-formed ChatRequest from config and recent transcript.
pub fn build_chat_request(config: &InterviewConfig, recent_transcript: &str) -> ChatRequest {
    let system_prompt = build_system_prompt(config);
    let user_message = build_user_message(recent_transcript);

    ChatRequest {
        model: config.llm_model.clone(),
        temperature: config.temperature,
        max_tokens: Some(DEFAULT_MAX_TOKENS),
        stream: true,
        messages: vec![
            Message {
                role: MessageRole::System,
                content: system_prompt,
            },
            Message {
                role: MessageRole::User,
                content: user_message,
            },
        ],
    }
}

/// Build the system prompt from interview config fields.
/// Empty config produces a sensible generic prompt.
pub fn build_system_prompt(config: &InterviewConfig) -> String {
    let mut parts: Vec<String> = Vec::new();

    // ── Base role (always included) ──────────────────────────────
    parts.push(
        "你是一名实时面试辅助助手。请根据最近的面试转写，输出简短、自然、可直接口述的中文答题提示。\
         优先回答面试官的问题，不要编造不存在的经历。"
            .to_string(),
    );

    // ── Config-driven context ─────────────────────────────────────
    if !config.role_title.is_empty() {
        parts.push(format!("面试职位：{}。", truncate(&config.role_title, 200)));
    }
    if !config.interview_type.is_empty() && config.interview_type != "technical" {
        parts.push(format!(
            "面试类型：{}。",
            truncate(&config.interview_type, 100)
        ));
    }
    if !config.job_description.is_empty() {
        let jd = truncate(&config.job_description, 600);
        parts.push(format!("职位描述：{jd}"));
    }
    if !config.candidate_background.is_empty() {
        let bg = truncate(&config.candidate_background, 400);
        parts.push(format!("候选人背景：{bg}"));
    }

    // ── Answer style ──────────────────────────────────────────────
    if !config.answer_style.is_empty() {
        let hint = style_hint(&config.answer_style);
        parts.push(hint.to_string());
    }
    parts.push(ANSWER_FORMAT_INSTRUCTION.to_string());

    // ── Assemble and enforce length cap ───────────────────────────
    let mut prompt = parts.join("\n");
    if prompt.chars().count() > MAX_SYSTEM_PROMPT_CHARS {
        prompt = truncate(&prompt, MAX_SYSTEM_PROMPT_CHARS);
    }
    prompt
}

/// Build the user message that wraps the recent transcript.
pub fn build_user_message(recent_transcript: &str) -> String {
    let transcript = truncate(recent_transcript, MAX_USER_MESSAGE_CHARS);
    format!("最近 30 秒的转写如下：\n\n{transcript}\n\n请只根据当前面试官问题生成一个回答，并严格遵守 system message 中的输出格式。")
}

// ── helpers ──────────────────────────────────────────────────────

fn style_hint(style: &str) -> &'static str {
    match style {
        "star_method" => "请使用 STAR 法则（情境-任务-行动-结果）组织回答。",
        "natural" => "请以自然对话风格输出，避免生硬的列表格式。",
        _ => "请以简洁要点形式输出（每点一行），便于快速扫读。",
    }
}

fn truncate(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let truncated: String = text.chars().take(max_chars.saturating_sub(3)).collect();
    format!("{truncated}...")
}

/// Rough token estimate (≈ chars / 2 for mixed zh/en). Used for
/// tests and guard-rails only.
#[allow(dead_code)]
pub fn estimate_tokens(text: &str) -> u32 {
    (text.chars().count() as u32 / 2).max(1)
}

// ── tests ────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    // ── build_system_prompt ──────────────────────────────────────

    #[test]
    fn default_config_has_base_role() {
        let prompt = build_system_prompt(&InterviewConfig::default());
        assert!(prompt.contains("面试辅助助手"));
        assert!(prompt.contains("简洁要点"));
        assert!(prompt.contains("HEADLINE:"));
        assert!(prompt.contains("POINTS:"));
        assert!(prompt.contains("DETAILS:"));
        // Should NOT contain non-technical type hint
        assert!(!prompt.contains("面试类型"));
    }

    #[test]
    fn includes_role_title() {
        let config = InterviewConfig {
            role_title: "Staff Engineer".to_string(),
            ..Default::default()
        };
        let prompt = build_system_prompt(&config);
        assert!(prompt.contains("Staff Engineer"));
    }

    #[test]
    fn includes_non_technical_type() {
        let config = InterviewConfig {
            interview_type: "behavioural".to_string(),
            ..Default::default()
        };
        let prompt = build_system_prompt(&config);
        assert!(prompt.contains("behavioural"));
    }

    #[test]
    fn technical_type_is_omitted() {
        let config = InterviewConfig {
            interview_type: "technical".to_string(),
            ..Default::default()
        };
        let prompt = build_system_prompt(&config);
        assert!(!prompt.contains("technical"));
    }

    #[test]
    fn includes_job_description() {
        let config = InterviewConfig {
            job_description: "Build and maintain design system components.".to_string(),
            ..Default::default()
        };
        let prompt = build_system_prompt(&config);
        assert!(prompt.contains("design system"));
    }

    #[test]
    fn includes_candidate_background() {
        let config = InterviewConfig {
            candidate_background: "5 years frontend, React, TypeScript".to_string(),
            ..Default::default()
        };
        let prompt = build_system_prompt(&config);
        assert!(prompt.contains("React"));
    }

    #[test]
    fn star_method_style() {
        let config = InterviewConfig {
            answer_style: "star_method".to_string(),
            ..Default::default()
        };
        let prompt = build_system_prompt(&config);
        assert!(prompt.contains("STAR"));
    }

    #[test]
    fn natural_style() {
        let config = InterviewConfig {
            answer_style: "natural".to_string(),
            ..Default::default()
        };
        let prompt = build_system_prompt(&config);
        assert!(prompt.contains("自然对话"));
    }

    #[test]
    fn long_fields_are_truncated() {
        let config = InterviewConfig {
            role_title: "X".repeat(300),
            ..Default::default()
        };
        let prompt = build_system_prompt(&config);
        // Individual field truncated to 200 chars
        assert!(prompt.contains(&"X".repeat(197)));
        assert!(!prompt.contains(&"X".repeat(250)));
    }

    #[test]
    fn overall_prompt_never_exceeds_cap() {
        let config = InterviewConfig {
            role_title: "Rust Engineer".to_string(),
            job_description: "X".repeat(3_000),
            candidate_background: "Y".repeat(2_000),
            ..Default::default()
        };
        let prompt = build_system_prompt(&config);
        assert!(
            prompt.chars().count() <= MAX_SYSTEM_PROMPT_CHARS,
            "prompt length {} exceeds cap {}",
            prompt.chars().count(),
            MAX_SYSTEM_PROMPT_CHARS
        );
    }

    #[test]
    fn all_empty_fields_still_produces_valid_prompt() {
        let config = InterviewConfig {
            role_title: String::new(),
            interview_type: String::new(),
            job_description: String::new(),
            candidate_background: String::new(),
            answer_style: String::new(),
            ..Default::default()
        };
        let prompt = build_system_prompt(&config);
        assert!(!prompt.is_empty());
        assert!(prompt.contains("面试辅助助手"));
    }

    // ── build_chat_request ───────────────────────────────────────

    #[test]
    fn chat_request_uses_config_model_and_temperature() {
        let config = InterviewConfig {
            llm_model: "deepseek-chat".to_string(),
            temperature: 0.7,
            ..Default::default()
        };
        let request = build_chat_request(&config, "介绍一下你的项目");
        assert_eq!(request.model, "deepseek-chat");
        assert!((request.temperature - 0.7).abs() < 0.001);
        assert!(request.stream);
        assert_eq!(request.max_tokens, Some(DEFAULT_MAX_TOKENS));
    }

    #[test]
    fn chat_request_contains_transcript() {
        let request = build_chat_request(&InterviewConfig::default(), "请介绍一下你的项目经验。");
        assert!(request
            .messages
            .iter()
            .any(|m| m.content.contains("项目经验")));
    }

    #[test]
    fn chat_request_has_system_and_user_messages() {
        let request = build_chat_request(&InterviewConfig::default(), "test transcript");
        assert_eq!(request.messages.len(), 2);
        assert!(matches!(request.messages[0].role, MessageRole::System));
        assert!(matches!(request.messages[1].role, MessageRole::User));
    }

    // ── build_user_message ───────────────────────────────────────

    #[test]
    fn user_message_wraps_transcript() {
        let msg = build_user_message("面试官问了 React hooks 的问题");
        assert!(msg.contains("React hooks"));
        assert!(msg.contains("严格遵守"));
    }

    #[test]
    fn user_message_truncates_long_transcript() {
        let long = "X".repeat(2_000);
        let msg = build_user_message(&long);
        assert!(msg.chars().count() <= MAX_USER_MESSAGE_CHARS + 100);
    }

    #[test]
    fn chinese_output_is_preserved() {
        let config = InterviewConfig {
            role_title: "高级前端工程师".to_string(),
            ..Default::default()
        };
        let prompt = build_system_prompt(&config);
        assert!(prompt.contains("高级前端工程师"));
        assert!(prompt.contains("中文"));
    }

    // ── estimate_tokens ──────────────────────────────────────────

    #[test]
    fn token_estimate_returns_at_least_one() {
        assert_eq!(estimate_tokens(""), 1);
        assert_eq!(estimate_tokens("a"), 1);
        assert_eq!(estimate_tokens("ab"), 1);
    }

    #[test]
    fn token_estimate_scales_with_length() {
        let short = estimate_tokens("hello");
        let long = estimate_tokens("hello world this is a longer sentence");
        assert!(long > short);
    }
}
