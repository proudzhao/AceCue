use std::{error::Error, fmt};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

pub const LLM_EVENT: &str = "acecue://llm-event";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatRequest {
    pub messages: Vec<Message>,
    pub model: String,
    pub temperature: f32,
    pub max_tokens: Option<u32>,
    pub stream: bool,
}

impl Default for ChatRequest {
    fn default() -> Self {
        Self {
            messages: vec![
                Message {
                    role: MessageRole::System,
                    content: "你是一名面试辅助助手，输出简短、可念读的答题提示。".to_string(),
                },
                Message {
                    role: MessageRole::User,
                    content: "请根据最近的面试问题，给出一个 3 点以内的回答提纲。".to_string(),
                },
            ],
            model: "mock-llm".to_string(),
            temperature: 0.3,
            max_tokens: Some(300),
            stream: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: MessageRole,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageRole {
    System,
    User,
    Assistant,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LlmEvent {
    Started {
        trigger_timestamp_ms: u64,
    },
    Delta {
        text: String,
    },
    Done {
        usage: Usage,
    },
    Cancelled {
        reason: String,
    },
    #[allow(dead_code)]
    Error {
        message: String,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct Usage {
    pub input_tokens: u32,
    pub output_tokens: u32,
}

#[derive(Debug, Clone)]
pub struct LlmError {
    message: String,
}

impl LlmError {
    pub(super) fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for LlmError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl Error for LlmError {}

#[async_trait]
pub trait LlmProvider: Send + Sync {
    #[allow(dead_code)]
    fn name(&self) -> &'static str;

    async fn stream_chat(&self, request: ChatRequest) -> Result<Box<dyn LlmStream>, LlmError>;
}

pub trait LlmStream: Send {
    fn events(&mut self) -> Result<mpsc::Receiver<LlmEvent>, LlmError>;
}
