use std::{error::Error, fmt};

use serde::Serialize;
use tokio::sync::mpsc;

pub const TARGET_SAMPLE_RATE: u32 = 16_000;
pub const TARGET_CHANNELS: u16 = 1;
pub(super) const MAX_DEBUG_SECONDS: u64 = 10;
pub(super) const MICROPHONE_STREAM_CHANNEL_CAPACITY: usize = 32;
pub(super) const SYSTEM_AUDIO_CHANNEL_CAPACITY: usize = 64;

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioSourceKind {
    Microphone,
    System,
    Mixed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AudioFrame {
    pub samples: Vec<i16>,
    pub sample_rate: u32,
    pub channels: u16,
    pub source: AudioSourceKind,
    pub timestamp_ms: u64,
}

impl AudioFrame {
    pub fn new_target_mono(samples: Vec<i16>, source: AudioSourceKind, timestamp_ms: u64) -> Self {
        Self {
            samples,
            sample_rate: TARGET_SAMPLE_RATE,
            channels: TARGET_CHANNELS,
            source,
            timestamp_ms,
        }
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct AudioError {
    message: String,
}

#[allow(dead_code)]
impl AudioError {
    pub(super) fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for AudioError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl Error for AudioError {}

#[allow(dead_code)]
pub trait AudioSource {
    fn kind(&self) -> AudioSourceKind;

    fn start(&mut self) -> Result<mpsc::Receiver<AudioFrame>, AudioError>;

    fn stop(&mut self) -> Result<(), AudioError>;
}
