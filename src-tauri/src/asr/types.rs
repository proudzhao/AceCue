use std::{error::Error, fmt};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AsrConfig {
    pub provider: String,
    pub sample_rate: u32,
    pub language_hints: Vec<String>,
}

impl Default for AsrConfig {
    fn default() -> Self {
        Self {
            provider: "mock".to_string(),
            sample_rate: 16_000,
            language_hints: vec!["zh".to_string(), "en".to_string()],
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AsrEvent {
    Partial {
        text: String,
        timestamp_ms: u64,
        speaker: Speaker,
    },
    Final {
        text: String,
        timestamp_ms: u64,
        confidence: f32,
        speaker: Speaker,
    },
    SentenceEnd {
        text: String,
        timestamp_ms: u64,
        speaker: Speaker,
    },
    ConnectionState {
        state: ConnectionState,
    },
    #[allow(dead_code)]
    Error {
        message: String,
    },
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Speaker {
    Interviewer,
    #[allow(dead_code)]
    Me,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ConnectionState {
    Connecting,
    Connected,
    #[allow(dead_code)]
    Reconnecting {
        attempt: u32,
    },
    Disconnected,
}

#[derive(Debug, Clone)]
pub struct AsrError {
    message: String,
}

impl AsrError {
    pub(super) fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for AsrError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl Error for AsrError {}

#[async_trait]
pub trait AsrProvider: Send + Sync {
    #[allow(dead_code)]
    fn name(&self) -> &'static str;

    async fn start_stream(&self, config: AsrConfig) -> Result<Box<dyn AsrStream>, AsrError>;
}

#[async_trait]
pub trait AsrStream: Send {
    #[allow(dead_code)]
    async fn push_audio(&mut self, pcm: &[i16]) -> Result<(), AsrError>;

    fn events(&mut self) -> Result<mpsc::Receiver<AsrEvent>, AsrError>;

    #[allow(dead_code)]
    async fn close(self: Box<Self>) -> Result<(), AsrError>;
}
