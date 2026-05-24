use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::mpsc;

use super::types::{
    AsrConfig, AsrError, AsrEvent, AsrProvider, AsrStream, ConnectionState, Speaker,
};

pub struct MockAsrProvider;

#[async_trait]
impl AsrProvider for MockAsrProvider {
    fn name(&self) -> &'static str {
        "mock"
    }

    async fn start_stream(&self, _config: AsrConfig) -> Result<Box<dyn AsrStream>, AsrError> {
        let (sender, receiver) = mpsc::channel(16);

        tauri::async_runtime::spawn(async move {
            emit_mock_events(sender).await;
        });

        Ok(Box::new(MockAsrStream {
            receiver: Some(receiver),
        }))
    }
}

pub struct MockAsrStream {
    receiver: Option<mpsc::Receiver<AsrEvent>>,
}

#[async_trait]
impl AsrStream for MockAsrStream {
    async fn push_audio(&mut self, _pcm: &[i16]) -> Result<(), AsrError> {
        Ok(())
    }

    fn events(&mut self) -> Result<mpsc::Receiver<AsrEvent>, AsrError> {
        self.receiver
            .take()
            .ok_or_else(|| AsrError::new("ASR event receiver has already been taken"))
    }

    async fn close(self: Box<Self>) -> Result<(), AsrError> {
        Ok(())
    }
}

async fn emit_mock_events(sender: mpsc::Sender<AsrEvent>) {
    let script = [
        AsrEvent::ConnectionState {
            state: ConnectionState::Connecting,
        },
        AsrEvent::ConnectionState {
            state: ConnectionState::Connected,
        },
        AsrEvent::Partial {
            text: "讲讲你最熟悉的项目".to_string(),
            timestamp_ms: 400,
            speaker: Speaker::Interviewer,
        },
        AsrEvent::Partial {
            text: "讲讲你最熟悉的项目，以及你在里面做了什么取舍".to_string(),
            timestamp_ms: 1_100,
            speaker: Speaker::Interviewer,
        },
        AsrEvent::Final {
            text: "讲讲你最熟悉的项目，以及你在里面做了什么取舍。".to_string(),
            timestamp_ms: 1_800,
            confidence: 0.96,
            speaker: Speaker::Interviewer,
        },
        AsrEvent::SentenceEnd {
            text: "讲讲你最熟悉的项目，以及你在里面做了什么取舍。".to_string(),
            timestamp_ms: 1_850,
            speaker: Speaker::Interviewer,
        },
        AsrEvent::ConnectionState {
            state: ConnectionState::Disconnected,
        },
    ];

    for event in script {
        if sender.send(event).await.is_err() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(450)).await;
    }
}
