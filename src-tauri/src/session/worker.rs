use std::{
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex as StdMutex,
    },
    time::{Duration, Instant},
};

use tauri::{AppHandle, Emitter};

use crate::{
    asr::{AsrConfig, AsrEvent, AsrProvider, AsrStream, FunAsrProvider},
    audio::{
        AudioSource, AudioSourceKind, MicrophoneAudioSource, SystemAudioSource, TARGET_SAMPLE_RATE,
    },
    config::InterviewConfig,
    prompt,
};

use super::{
    llm_task::{spawn_llm_answer, ActiveLlmTask, AnswerArchiveContext, LlmGenerationGuard},
    transcript_buffer::TranscriptBuffer,
    ASR_EVENT, LLM_TRIGGER_DEBOUNCE,
};

pub(super) async fn run_fun_asr_session(
    app: &AppHandle,
    session_id: u64,
    history_session_id: String,
    api_key: String,
    deepseek_api_key: String,
    audio_source_kind: AudioSourceKind,
    config: InterviewConfig,
    stop_requested: Arc<AtomicBool>,
    trigger_paused: Arc<AtomicBool>,
    transcript_buffer: Arc<StdMutex<TranscriptBuffer>>,
    llm_generation: Arc<AtomicU64>,
    llm_task: Arc<StdMutex<Option<ActiveLlmTask>>>,
    active_session_id: Arc<AtomicU64>,
) -> Result<(), String> {
    let (mut audio_source, mut audio_frames) = match audio_source_kind {
        AudioSourceKind::Microphone => {
            let mut source = MicrophoneAudioSource::default();
            let frames = source
                .start()
                .map_err(|error| format!("failed to start microphone source: {error}"))?;
            (Box::new(source) as Box<dyn AudioSource>, frames)
        }
        AudioSourceKind::System => {
            let mut source = SystemAudioSource::default();
            let frames = source
                .start()
                .map_err(|error| format!("failed to start system audio source: {error}"))?;
            (Box::new(source) as Box<dyn AudioSource>, frames)
        }
        AudioSourceKind::Mixed => {
            return Err("mixed audio source is not yet implemented".to_string());
        }
    };

    let provider = FunAsrProvider::new(api_key);
    let mut stream = provider
        .start_stream(AsrConfig {
            provider: "fun-asr".to_string(),
            sample_rate: TARGET_SAMPLE_RATE,
            language_hints: vec!["zh".to_string(), "en".to_string()],
        })
        .await
        .map_err(|error| error.to_string())?;
    let mut events = stream.events().map_err(|error| error.to_string())?;
    let mut stream = Some(stream);
    let mut last_llm_trigger: Option<Instant> = None;
    let mut terminal_error: Option<String> = None;

    loop {
        if stop_requested.load(Ordering::SeqCst) {
            break;
        }

        tokio::select! {
            maybe_frame = audio_frames.recv() => {
                let Some(frame) = maybe_frame else {
                    break;
                };
                if let Some(stream) = stream.as_mut() {
                    stream
                        .push_audio(&frame.samples)
                        .await
                        .map_err(|error| error.to_string())?;
                }
            }
            maybe_event = events.recv() => {
                let Some(event) = maybe_event else {
                    break;
                };
                if let Err(error) =
                    crate::history::archive_asr_transcript_event(app, &history_session_id, &event)
                {
                    eprintln!(
                        "failed to archive ASR transcript for history session {history_session_id}: {error}"
                    );
                }
                let sentence_end = match &event {
                    AsrEvent::SentenceEnd {
                        text,
                        timestamp_ms,
                        ..
                    } if !text.trim().is_empty() => Some((*timestamp_ms, text.trim().to_string())),
                    _ => None,
                };
                let asr_error = match &event {
                    AsrEvent::Error { message } => Some(message.clone()),
                    _ => None,
                };
                if let Err(error) = app.emit(ASR_EVENT, event) {
                    eprintln!("failed to emit ASR event for session {session_id}: {error}");
                }
                if let Some(message) = asr_error {
                    terminal_error = Some(message);
                    break;
                }
                if let Some((timestamp_ms, text)) = sentence_end {
                    {
                        let mut transcript_buffer = transcript_buffer
                            .lock()
                            .map_err(|_| "transcript buffer lock poisoned".to_string())?;
                        transcript_buffer.push_sentence(timestamp_ms, text);
                    }

                    if trigger_paused.load(Ordering::SeqCst) {
                        continue;
                    }

                    let should_trigger = last_llm_trigger
                        .map(|last_trigger| last_trigger.elapsed() >= LLM_TRIGGER_DEBOUNCE)
                        .unwrap_or(true);

                    if should_trigger {
                        last_llm_trigger = Some(Instant::now());
                        let recent_context = {
                            let mut transcript_buffer = transcript_buffer
                                .lock()
                                .map_err(|_| "transcript buffer lock poisoned".to_string())?;
                            transcript_buffer.recent_context(timestamp_ms)
                        };
                        let request = prompt::build_chat_request(
                            &config,
                            &recent_context,
                        );
                        let archive = AnswerArchiveContext {
                            history_session_id: history_session_id.clone(),
                            trigger_timestamp_ms: timestamp_ms,
                            context_snapshot: recent_context,
                            llm_provider: "deepseek".to_string(),
                            llm_model: request.model.clone(),
                        };
                        let generation = llm_generation.fetch_add(1, Ordering::SeqCst) + 1;
                        let guard = LlmGenerationGuard {
                            session_id,
                            history_session_id: history_session_id.clone(),
                            trigger_timestamp_ms: timestamp_ms,
                            active_session_id: Arc::clone(&active_session_id),
                            generation,
                            current_generation: Arc::clone(&llm_generation),
                            cancel_requested: Arc::new(AtomicBool::new(false)),
                        };
                        spawn_llm_answer(
                            app.clone(),
                            deepseek_api_key.clone(),
                            request,
                            guard,
                            Arc::clone(&llm_task),
                            archive,
                        );
                    }
                }
            }
            _ = tokio::time::sleep(Duration::from_millis(20)) => {}
        }
    }

    audio_source
        .stop()
        .map_err(|error| format!("failed to stop audio source: {error}"))?;

    if let Some(stream) = stream.take() {
        close_asr_stream(stream).await?;
    }

    if let Some(message) = terminal_error {
        return Err(message);
    }

    Ok(())
}

async fn close_asr_stream(stream: Box<dyn AsrStream>) -> Result<(), String> {
    stream.close().await.map_err(|error| error.to_string())
}
