use futures_util::StreamExt;
use reqwest::header::{ACCEPT, ACCEPT_ENCODING};
use serde_json::{json, Value};
use tokio::sync::mpsc;

use super::{
    mock::estimate_tokens,
    types::{ChatRequest, LlmError, LlmEvent, Usage},
};

#[derive(Debug, Clone)]
pub struct OpenAICompatibleConfig {
    pub api_key: String,
    pub base_url: String,
    pub model: String,
    pub temperature: f32,
    pub max_tokens: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct OpenAICompatibleClient {
    config: OpenAICompatibleConfig,
    http: reqwest::Client,
}

impl OpenAICompatibleClient {
    pub fn new(config: OpenAICompatibleConfig) -> Self {
        Self {
            config,
            http: reqwest::Client::new(),
        }
    }

    /// Minimal non-streaming request to verify API key validity.
    pub async fn test_connectivity(&self, request: ChatRequest) -> Result<(), LlmError> {
        let endpoint = format!(
            "{}/chat/completions",
            self.config.base_url.trim_end_matches('/')
        );
        let body = serde_json::json!({
            "model": request.model,
            "messages": request.messages,
            "temperature": request.temperature,
            "max_tokens": request.max_tokens.unwrap_or(1),
            "stream": false
        });

        let response = self
            .http
            .post(endpoint)
            .bearer_auth(&self.config.api_key)
            .header(ACCEPT, "text/event-stream")
            .header(ACCEPT_ENCODING, "identity")
            .json(&body)
            .send()
            .await
            .map_err(|error| LlmError::new(format!("request failed: {error}")))?;

        if response.status().is_success() {
            return Ok(());
        }

        let status = response.status();
        let text = response
            .text()
            .await
            .unwrap_or_else(|_| "failed to read error response".to_string());
        Err(LlmError::new(format!(
            "HTTP {status}: {}",
            sanitize_provider_error(&text)
        )))
    }

    pub(super) async fn stream_chat(
        &self,
        request: ChatRequest,
    ) -> Result<mpsc::Receiver<LlmEvent>, LlmError> {
        let (sender, receiver) = mpsc::channel(64);
        let endpoint = format!(
            "{}/chat/completions",
            self.config.base_url.trim_end_matches('/')
        );
        let temperature = if request.temperature.is_finite() {
            request.temperature
        } else {
            self.config.temperature
        };
        let body = json!({
            "model": if request.model.is_empty() {
                self.config.model.as_str()
            } else {
                request.model.as_str()
            },
            "messages": request.messages,
            "temperature": temperature,
            "max_tokens": request.max_tokens.or(self.config.max_tokens),
            "stream": true
        });

        let response = self
            .http
            .post(endpoint)
            .bearer_auth(&self.config.api_key)
            .json(&body)
            .send()
            .await
            .map_err(|error| LlmError::new(format!("LLM request failed: {error}")))?;

        if !response.status().is_success() {
            let status = response.status();
            let text = response
                .text()
                .await
                .unwrap_or_else(|_| "failed to read error response".to_string());
            return Err(LlmError::new(format!(
                "LLM provider returned HTTP {status}: {}",
                sanitize_provider_error(&text)
            )));
        }

        tauri::async_runtime::spawn(async move {
            stream_sse_response(response, sender).await;
        });

        Ok(receiver)
    }
}

async fn stream_sse_response(response: reqwest::Response, sender: mpsc::Sender<LlmEvent>) {
    let mut stream = response.bytes_stream();
    let mut buffer = String::new();
    let mut input_tokens = 0_u32;
    let mut output_tokens = 0_u32;
    let mut received_delta = false;
    let mut done_sent = false;

    while let Some(next) = stream.next().await {
        match next {
            Ok(bytes) => {
                buffer.push_str(&String::from_utf8_lossy(&bytes));
                while let Some(index) = buffer.find("\n\n") {
                    let event = buffer[..index].to_string();
                    buffer = buffer[index + 2..].to_string();
                    if let Err(message) = handle_sse_event(
                        &event,
                        &sender,
                        &mut input_tokens,
                        &mut output_tokens,
                        &mut received_delta,
                        &mut done_sent,
                    )
                    .await
                    {
                        let _ = sender.send(LlmEvent::Error { message }).await;
                        return;
                    }
                }
            }
            Err(error) => {
                if received_delta {
                    if !done_sent {
                        let _ = sender
                            .send(LlmEvent::Done {
                                usage: Usage {
                                    input_tokens,
                                    output_tokens,
                                },
                            })
                            .await;
                    }
                } else {
                    let _ = sender
                        .send(LlmEvent::Error {
                            message: format!("LLM stream read failed: {error}"),
                        })
                        .await;
                }
                return;
            }
        }
    }

    if !done_sent {
        let _ = sender
            .send(LlmEvent::Done {
                usage: Usage {
                    input_tokens,
                    output_tokens,
                },
            })
            .await;
    }
}

async fn handle_sse_event(
    event: &str,
    sender: &mpsc::Sender<LlmEvent>,
    input_tokens: &mut u32,
    output_tokens: &mut u32,
    received_delta: &mut bool,
    done_sent: &mut bool,
) -> Result<(), String> {
    for line in event.lines() {
        let Some(data) = line.strip_prefix("data:") else {
            continue;
        };
        let data = data.trim();
        if data == "[DONE]" {
            if !*done_sent {
                sender
                    .send(LlmEvent::Done {
                        usage: Usage {
                            input_tokens: *input_tokens,
                            output_tokens: *output_tokens,
                        },
                    })
                    .await
                    .map_err(|_| "LLM event channel is closed".to_string())?;
                *done_sent = true;
            }
            continue;
        }

        let value: Value = serde_json::from_str(data)
            .map_err(|error| format!("failed to parse LLM SSE JSON: {error}"))?;

        if let Some(content) = value
            .pointer("/choices/0/delta/content")
            .and_then(Value::as_str)
        {
            if !content.is_empty() {
                *received_delta = true;
                *output_tokens += estimate_tokens(content);
                sender
                    .send(LlmEvent::Delta {
                        text: content.to_string(),
                    })
                    .await
                    .map_err(|_| "LLM event channel is closed".to_string())?;
            }
        }

        if let Some(usage) = value.get("usage") {
            if let Some(prompt_tokens) = usage.get("prompt_tokens").and_then(Value::as_u64) {
                *input_tokens = prompt_tokens as u32;
            }
            if let Some(completion_tokens) = usage.get("completion_tokens").and_then(Value::as_u64)
            {
                *output_tokens = completion_tokens as u32;
            }
        }
    }

    Ok(())
}

pub(super) fn sanitize_provider_error(text: &str) -> String {
    text.replace("sk-", "key-")
}
