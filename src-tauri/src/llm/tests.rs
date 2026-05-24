use super::{
    key_loader::extract_api_key, mock::MockLlmProvider, openai_compatible::sanitize_provider_error,
    ChatRequest, LlmEvent, LlmProvider,
};

#[tokio::test]
async fn mock_provider_streams_delta_and_done() {
    let provider = MockLlmProvider;
    let mut stream = provider.stream_chat(ChatRequest::default()).await.unwrap();
    let mut events = stream.events().unwrap();
    let mut saw_delta = false;
    let mut saw_done = false;

    while let Some(event) = events.recv().await {
        match event {
            LlmEvent::Delta { .. } => saw_delta = true,
            LlmEvent::Done { .. } => {
                saw_done = true;
                break;
            }
            LlmEvent::Started { .. } => {}
            LlmEvent::Cancelled { .. } => {}
            LlmEvent::Error { .. } => {}
        }
    }

    assert!(saw_delta);
    assert!(saw_done);
}

#[tokio::test]
async fn llm_event_receiver_can_only_be_taken_once() {
    let provider = MockLlmProvider;
    let mut stream = provider.stream_chat(ChatRequest::default()).await.unwrap();

    assert!(stream.events().is_ok());
    assert!(stream.events().is_err());
}

#[test]
fn extracts_deepseek_key_from_text() {
    let sample_key = ["sk", "test-redacted-value"].join("-");
    let content = format!("name\n{sample_key}");
    let key = extract_api_key(&content).unwrap();

    assert_eq!(key, sample_key);
}

#[test]
fn sanitizes_provider_error_text() {
    let sample_error = format!("bad {}", ["sk", "secret"].join("-"));

    assert!(!sanitize_provider_error(&sample_error).contains("sk-"));
}

#[tokio::test]
#[ignore = "requires a real DeepSeek API Key and network access"]
async fn deepseek_stream_smoke() {
    let api_key = super::load_deepseek_api_key().unwrap();
    let provider = super::DeepSeekProvider::new(api_key);
    let mut request = ChatRequest::default();
    request.model = "deepseek-chat".to_string();
    request.messages = vec![super::Message {
        role: super::MessageRole::User,
        content: "请用一句中文回答：Redis 是什么？".to_string(),
    }];
    let mut stream = provider.stream_chat(request).await.unwrap();
    let mut events = stream.events().unwrap();
    let mut saw_delta = false;

    while let Some(event) = events.recv().await {
        match event {
            LlmEvent::Started { .. } => {}
            LlmEvent::Delta { .. } => saw_delta = true,
            LlmEvent::Done { .. } => break,
            LlmEvent::Cancelled { reason } => panic!("{reason}"),
            LlmEvent::Error { message } => panic!("{message}"),
        }
    }

    assert!(saw_delta);
}
