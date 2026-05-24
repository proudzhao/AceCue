use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::mpsc;

use super::types::{ChatRequest, LlmError, LlmEvent, LlmProvider, LlmStream, MessageRole, Usage};

pub struct MockLlmProvider;

#[async_trait]
impl LlmProvider for MockLlmProvider {
    fn name(&self) -> &'static str {
        "mock"
    }

    async fn stream_chat(&self, request: ChatRequest) -> Result<Box<dyn LlmStream>, LlmError> {
        let (sender, receiver) = mpsc::channel(16);
        tauri::async_runtime::spawn(async move {
            emit_mock_answer(request, sender).await;
        });

        Ok(Box::new(MockLlmStream {
            receiver: Some(receiver),
        }))
    }
}

pub struct MockLlmStream {
    receiver: Option<mpsc::Receiver<LlmEvent>>,
}

impl LlmStream for MockLlmStream {
    fn events(&mut self) -> Result<mpsc::Receiver<LlmEvent>, LlmError> {
        self.receiver
            .take()
            .ok_or_else(|| LlmError::new("LLM event receiver has already been taken"))
    }
}

async fn emit_mock_answer(request: ChatRequest, sender: mpsc::Sender<LlmEvent>) {
    let prompt_hint = request
        .messages
        .iter()
        .rev()
        .find(|message| matches!(message.role, MessageRole::User))
        .map(|message| message.content.as_str())
        .unwrap_or("最近的问题");
    let chunks = [
        "可以先用一句话概括核心思路：我会先澄清目标和约束，再给出可落地方案。\n\n",
        "1. 先说明背景和关键指标，避免直接跳到实现细节。\n",
        "2. 再讲技术取舍：为什么这么设计，以及替代方案的代价。\n",
        "3. 最后补充结果和复盘，突出你在项目里的判断力。",
    ];

    for chunk in chunks {
        if sender
            .send(LlmEvent::Delta {
                text: chunk.to_string(),
            })
            .await
            .is_err()
        {
            return;
        }
        tokio::time::sleep(Duration::from_millis(180)).await;
    }

    let _ = sender
        .send(LlmEvent::Done {
            usage: Usage {
                input_tokens: estimate_tokens(prompt_hint),
                output_tokens: 96,
            },
        })
        .await;
}

pub(super) fn estimate_tokens(text: &str) -> u32 {
    (text.chars().count() as u32 / 2).max(1)
}
