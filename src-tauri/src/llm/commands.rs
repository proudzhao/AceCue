use tauri::{AppHandle, Emitter};

use super::{
    deepseek::DeepSeekProvider,
    key_loader::load_deepseek_api_key,
    mock::MockLlmProvider,
    types::{ChatRequest, LlmProvider, Message, MessageRole, LLM_EVENT},
};

#[tauri::command]
pub async fn start_mock_llm_stream(app: AppHandle) -> Result<(), String> {
    let provider = MockLlmProvider;
    let mut stream = provider
        .stream_chat(ChatRequest::default())
        .await
        .map_err(|error| error.to_string())?;
    let mut events = stream.events().map_err(|error| error.to_string())?;

    tauri::async_runtime::spawn(async move {
        while let Some(event) = events.recv().await {
            if let Err(error) = app.emit(LLM_EVENT, event) {
                eprintln!("failed to emit LLM event: {error}");
            }
        }
    });

    Ok(())
}

#[tauri::command]
pub async fn start_deepseek_llm_stream(app: AppHandle) -> Result<(), String> {
    let api_key = load_deepseek_api_key()?;
    let provider = DeepSeekProvider::new(api_key);
    let mut request = ChatRequest::default();
    request.model = "deepseek-chat".to_string();
    request.messages = vec![
        Message {
            role: MessageRole::System,
            content: "你是一名面试辅助助手，输出简短、可念读的中文答题提示。".to_string(),
        },
        Message {
            role: MessageRole::User,
            content: "面试官问：请介绍一个你最熟悉的项目，以及你做过的关键技术取舍。".to_string(),
        },
    ];

    let mut stream = provider
        .stream_chat(request)
        .await
        .map_err(|error| error.to_string())?;
    let mut events = stream.events().map_err(|error| error.to_string())?;

    tauri::async_runtime::spawn(async move {
        while let Some(event) = events.recv().await {
            if let Err(error) = app.emit(LLM_EVENT, event) {
                eprintln!("failed to emit LLM event: {error}");
            }
        }
    });

    Ok(())
}
