use super::{
    fun_asr::{debug_wav_path, read_debug_wav_samples, FunAsrProvider},
    key_loader::{
        is_dashscope_key_file_candidate, is_preferred_dashscope_key_file, load_dashscope_api_key,
    },
    mock::MockAsrProvider,
    types::{AsrConfig, AsrEvent, AsrProvider},
};
use std::time::Duration;

#[tokio::test]
async fn mock_provider_emits_sentence_end() {
    let provider = MockAsrProvider;
    let mut stream = provider.start_stream(AsrConfig::default()).await.unwrap();
    let mut events = stream.events().unwrap();
    let mut saw_sentence_end = false;

    while let Some(event) = events.recv().await {
        if matches!(event, AsrEvent::SentenceEnd { .. }) {
            saw_sentence_end = true;
            break;
        }
    }

    assert!(saw_sentence_end);
}

#[tokio::test]
async fn event_receiver_can_only_be_taken_once() {
    let provider = MockAsrProvider;
    let mut stream = provider.start_stream(AsrConfig::default()).await.unwrap();

    assert!(stream.events().is_ok());
    assert!(stream.events().is_err());
}

#[test]
fn dashscope_key_loader_skips_llm_key_files() {
    assert!(!is_dashscope_key_file_candidate("DeepSeek- apiKey.txt"));
    assert!(!is_dashscope_key_file_candidate("openai-key.txt"));
    assert!(is_dashscope_key_file_candidate(
        "默认业务空间-apiKey-5211804.csv"
    ));
}

#[test]
fn dashscope_key_loader_prefers_aliyun_key_files() {
    assert!(is_preferred_dashscope_key_file(
        "默认业务空间-apiKey-5211804.csv"
    ));
    assert!(is_preferred_dashscope_key_file("aliyun-dashscope.csv"));
    assert!(!is_preferred_dashscope_key_file("local-apiKey.txt"));
}

#[tokio::test]
#[ignore = "requires a real DashScope API Key and debug WAV"]
async fn fun_asr_debug_wav_smoke() {
    let api_key = load_dashscope_api_key().unwrap();
    let samples = read_debug_wav_samples(&debug_wav_path().unwrap()).unwrap();
    let provider = FunAsrProvider::new(api_key);
    let mut stream = provider
        .start_stream(AsrConfig {
            provider: "fun-asr".to_string(),
            sample_rate: 16_000,
            language_hints: vec!["zh".to_string()],
        })
        .await
        .unwrap();
    let mut events = stream.events().unwrap();

    tokio::time::sleep(Duration::from_millis(800)).await;
    for chunk in samples.chunks(1_600) {
        stream.push_audio(chunk).await.unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    Box::new(stream).close().await.unwrap();

    let mut saw_text = false;
    let deadline = tokio::time::sleep(Duration::from_secs(20));
    tokio::pin!(deadline);

    loop {
        tokio::select! {
            event = events.recv() => {
                match event {
                    Some(AsrEvent::Partial { text, .. })
                    | Some(AsrEvent::Final { text, .. })
                    | Some(AsrEvent::SentenceEnd { text, .. }) => {
                        eprintln!("Fun-ASR smoke text event: {text}");
                        if !text.trim().is_empty() {
                            saw_text = true;
                            break;
                        }
                    }
                    Some(AsrEvent::Error { message }) => panic!("{message}"),
                    Some(event) => eprintln!("Fun-ASR smoke event: {event:?}"),
                    None => break,
                }
            }
            _ = &mut deadline => break,
        }
    }

    assert!(saw_text);
}
