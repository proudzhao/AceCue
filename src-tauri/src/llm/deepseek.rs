use async_trait::async_trait;
use tokio::sync::mpsc;

use super::{
    openai_compatible::{OpenAICompatibleClient, OpenAICompatibleConfig},
    types::{ChatRequest, LlmError, LlmEvent, LlmProvider, LlmStream},
};

pub struct DeepSeekProvider {
    client: OpenAICompatibleClient,
}

impl DeepSeekProvider {
    pub fn new(api_key: String) -> Self {
        Self {
            client: OpenAICompatibleClient::new(OpenAICompatibleConfig {
                api_key,
                base_url: "https://api.deepseek.com/v1".to_string(),
                model: "deepseek-chat".to_string(),
                temperature: 0.3,
                max_tokens: Some(400),
            }),
        }
    }
}

#[async_trait]
impl LlmProvider for DeepSeekProvider {
    fn name(&self) -> &'static str {
        "deepseek"
    }

    async fn stream_chat(&self, request: ChatRequest) -> Result<Box<dyn LlmStream>, LlmError> {
        let receiver = self.client.stream_chat(request).await?;

        Ok(Box::new(OpenAICompatibleStream {
            receiver: Some(receiver),
        }))
    }
}

pub struct OpenAICompatibleStream {
    receiver: Option<mpsc::Receiver<LlmEvent>>,
}

impl LlmStream for OpenAICompatibleStream {
    fn events(&mut self) -> Result<mpsc::Receiver<LlmEvent>, LlmError> {
        self.receiver
            .take()
            .ok_or_else(|| LlmError::new("LLM event receiver has already been taken"))
    }
}
