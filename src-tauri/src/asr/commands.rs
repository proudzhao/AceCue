use std::time::Duration;

use tauri::{AppHandle, Emitter};

use super::{
    fun_asr::{debug_wav_path, read_debug_wav_samples, FunAsrProvider},
    key_loader::load_dashscope_api_key,
    mock::MockAsrProvider,
    types::{AsrConfig, AsrProvider},
};

#[tauri::command]
pub async fn start_mock_asr_stream(app: AppHandle) -> Result<(), String> {
    let provider = MockAsrProvider;
    let mut stream = provider
        .start_stream(AsrConfig::default())
        .await
        .map_err(|error| error.to_string())?;
    let mut events = stream.events().map_err(|error| error.to_string())?;

    tauri::async_runtime::spawn(async move {
        while let Some(event) = events.recv().await {
            if let Err(error) = app.emit("acecue://asr-event", event) {
                eprintln!("failed to emit ASR event: {error}");
            }
        }
    });

    Ok(())
}

#[tauri::command]
pub async fn start_fun_asr_debug_file(app: AppHandle) -> Result<(), String> {
    let api_key = load_dashscope_api_key()?;
    let provider = FunAsrProvider::new(api_key);
    let mut stream = provider
        .start_stream(AsrConfig {
            provider: "fun-asr".to_string(),
            sample_rate: 16_000,
            language_hints: vec!["zh".to_string()],
        })
        .await
        .map_err(|error| error.to_string())?;
    let mut events = stream.events().map_err(|error| error.to_string())?;

    tauri::async_runtime::spawn(async move {
        while let Some(event) = events.recv().await {
            if let Err(error) = app.emit("acecue://asr-event", event) {
                eprintln!("failed to emit ASR event: {error}");
            }
        }
    });

    let samples = read_debug_wav_samples(&debug_wav_path()?)?;

    tokio::time::sleep(Duration::from_millis(800)).await;
    for chunk in samples.chunks(1_600) {
        stream
            .push_audio(chunk)
            .await
            .map_err(|error| error.to_string())?;
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    stream.close().await.map_err(|error| error.to_string())
}
