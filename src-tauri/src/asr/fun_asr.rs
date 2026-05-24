use std::{
    net::SocketAddr,
    path::{Path, PathBuf},
    time::Duration,
};

use async_trait::async_trait;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::{net::TcpStream, sync::mpsc};
use tokio_tungstenite::{
    client_async_tls_with_config,
    tungstenite::{
        client::IntoClientRequest,
        handshake::client::{Request, Response},
        Message,
    },
    MaybeTlsStream, WebSocketStream,
};
use uuid::Uuid;

use super::types::{
    AsrConfig, AsrError, AsrEvent, AsrProvider, AsrStream, ConnectionState, Speaker,
};

pub struct FunAsrProvider {
    api_key: String,
    endpoint: String,
    model: String,
}

impl FunAsrProvider {
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            endpoint: "wss://dashscope.aliyuncs.com/api-ws/v1/inference/".to_string(),
            model: "fun-asr-realtime".to_string(),
        }
    }
}

#[async_trait]
impl AsrProvider for FunAsrProvider {
    fn name(&self) -> &'static str {
        "fun-asr"
    }

    async fn start_stream(&self, config: AsrConfig) -> Result<Box<dyn AsrStream>, AsrError> {
        let task_id = Uuid::new_v4().to_string();
        let (event_sender, event_receiver) = mpsc::channel(64);
        let (audio_sender, audio_receiver) = mpsc::channel(64);
        let api_key = self.api_key.clone();
        let endpoint = self.endpoint.clone();
        let model = self.model.clone();

        tauri::async_runtime::spawn(async move {
            run_fun_asr_socket(
                endpoint,
                api_key,
                task_id,
                model,
                config.sample_rate,
                config.language_hints,
                audio_receiver,
                event_sender,
            )
            .await;
        });

        Ok(Box::new(FunAsrStream {
            audio_sender,
            receiver: Some(event_receiver),
        }))
    }
}

enum AudioCommand {
    Data(Vec<i16>),
    Finish,
}

pub struct FunAsrStream {
    audio_sender: mpsc::Sender<AudioCommand>,
    receiver: Option<mpsc::Receiver<AsrEvent>>,
}

#[async_trait]
impl AsrStream for FunAsrStream {
    async fn push_audio(&mut self, pcm: &[i16]) -> Result<(), AsrError> {
        self.audio_sender
            .send(AudioCommand::Data(pcm.to_vec()))
            .await
            .map_err(|_| AsrError::new("Fun-ASR audio channel is closed"))
    }

    fn events(&mut self) -> Result<mpsc::Receiver<AsrEvent>, AsrError> {
        self.receiver
            .take()
            .ok_or_else(|| AsrError::new("ASR event receiver has already been taken"))
    }

    async fn close(self: Box<Self>) -> Result<(), AsrError> {
        self.audio_sender
            .send(AudioCommand::Finish)
            .await
            .map_err(|_| AsrError::new("Fun-ASR audio channel is closed"))
    }
}

async fn run_fun_asr_socket(
    endpoint: String,
    api_key: String,
    task_id: String,
    model: String,
    sample_rate: u32,
    language_hints: Vec<String>,
    mut audio_receiver: mpsc::Receiver<AudioCommand>,
    event_sender: mpsc::Sender<AsrEvent>,
) {
    let _ = event_sender
        .send(AsrEvent::ConnectionState {
            state: ConnectionState::Connecting,
        })
        .await;

    let result = async {
        let mut request = endpoint
            .into_client_request()
            .map_err(|error| AsrError::new(format!("failed to build WebSocket request: {error}")))?;
        request.headers_mut().insert(
            "Authorization",
            format!("Bearer {api_key}")
                .parse()
                .map_err(|error| AsrError::new(format!("failed to build auth header: {error}")))?,
        );
        request
            .headers_mut()
            .insert("user-agent", "AceCue-M0/0.1".parse().unwrap());

        if let Ok(workspace) = std::env::var("ACECUE_DASHSCOPE_WORKSPACE") {
            if !workspace.trim().is_empty() {
                request.headers_mut().insert(
                    "X-DashScope-WorkSpace",
                    workspace.trim().parse().map_err(|error| {
                        AsrError::new(format!("failed to build workspace header: {error}"))
                    })?,
                );
            }
        }

        let (socket, _) = connect_fun_asr_websocket(request).await?;
        let (mut writer, mut reader) = socket.split();
        let run_task = build_run_task(&task_id, &model, sample_rate, language_hints);

        writer
            .send(Message::Text(run_task.to_string().into()))
            .await
            .map_err(|error| AsrError::new(format!("failed to send run-task: {error}")))?;

        wait_for_fun_asr_task_started(&mut reader, &event_sender).await?;

        loop {
            tokio::select! {
                Some(command) = audio_receiver.recv() => {
                    match command {
                        AudioCommand::Data(samples) => {
                            let bytes = pcm_i16_to_le_bytes(&samples);
                            writer
                                .send(Message::Binary(bytes.into()))
                                .await
                                .map_err(|error| AsrError::new(format!("failed to send audio: {error}")))?;
                        }
                        AudioCommand::Finish => {
                            let finish_task = build_finish_task(&task_id);
                            writer
                                .send(Message::Text(finish_task.to_string().into()))
                                .await
                                .map_err(|error| AsrError::new(format!("failed to send finish-task: {error}")))?;
                        }
                    }
                }
                Some(message) = reader.next() => {
                    let message = message
                        .map_err(|error| AsrError::new(format!("Fun-ASR WebSocket read failed: {error}")))?;
                    if let Message::Text(text) = message {
                        let should_close = handle_fun_asr_message(&text, &event_sender).await?;
                        if matches!(should_close, FunAsrServerEvent::Finished) {
                            break;
                        }
                    }
                }
                else => break,
            }
        }

        Ok::<(), AsrError>(())
    }
    .await;

    if let Err(error) = result {
        eprintln!("Fun-ASR socket failed: {error}");
        let _ = event_sender
            .send(AsrEvent::Error {
                message: error.to_string(),
            })
            .await;
    }

    let _ = event_sender
        .send(AsrEvent::ConnectionState {
            state: ConnectionState::Disconnected,
        })
        .await;
}

async fn connect_fun_asr_websocket(
    request: Request,
) -> Result<(WebSocketStream<MaybeTlsStream<TcpStream>>, Response), AsrError> {
    let host = request
        .uri()
        .host()
        .ok_or_else(|| AsrError::new("Fun-ASR endpoint is missing host"))?
        .to_string();
    let port = request
        .uri()
        .port_u16()
        .or_else(|| match request.uri().scheme_str() {
            Some("wss") => Some(443),
            Some("ws") => Some(80),
            _ => None,
        })
        .ok_or_else(|| AsrError::new("Fun-ASR endpoint is missing port"))?;
    let mut addresses = tokio::net::lookup_host((host.as_str(), port))
        .await
        .map_err(|error| AsrError::new(format!("failed to resolve Fun-ASR host: {error}")))?
        .collect::<Vec<_>>();

    addresses.sort_by_key(|address| if address.is_ipv4() { 0 } else { 1 });
    connect_fun_asr_addresses(request, addresses).await
}

async fn connect_fun_asr_addresses(
    request: Request,
    addresses: Vec<SocketAddr>,
) -> Result<(WebSocketStream<MaybeTlsStream<TcpStream>>, Response), AsrError> {
    let mut last_error = None;

    for address in addresses {
        let stream =
            match tokio::time::timeout(Duration::from_secs(5), TcpStream::connect(address)).await {
                Ok(Ok(stream)) => stream,
                Ok(Err(error)) => {
                    last_error = Some(format!("{address}: {error}"));
                    continue;
                }
                Err(_) => {
                    last_error = Some(format!("{address}: timed out"));
                    continue;
                }
            };

        if let Err(error) = stream.set_nodelay(true) {
            last_error = Some(format!("{address}: {error}"));
            continue;
        }

        match tokio::time::timeout(
            Duration::from_secs(10),
            client_async_tls_with_config(request.clone(), stream, None, None),
        )
        .await
        {
            Ok(Ok(result)) => return Ok(result),
            Ok(Err(error)) => {
                last_error = Some(format!("{address}: {error}"));
            }
            Err(_) => {
                last_error = Some(format!("{address}: websocket handshake timed out"));
            }
        }
    }

    Err(AsrError::new(format!(
        "failed to connect Fun-ASR: {}",
        last_error.unwrap_or_else(|| "no resolved address".to_string())
    )))
}

async fn wait_for_fun_asr_task_started<Reader>(
    reader: &mut Reader,
    event_sender: &mpsc::Sender<AsrEvent>,
) -> Result<(), AsrError>
where
    Reader:
        futures_util::Stream<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    let deadline = tokio::time::sleep(Duration::from_secs(10));
    tokio::pin!(deadline);

    loop {
        tokio::select! {
            message = reader.next() => {
                let Some(message) = message else {
                    return Err(AsrError::new("Fun-ASR WebSocket closed before task-started"));
                };
                let message = message
                    .map_err(|error| AsrError::new(format!("Fun-ASR WebSocket read failed: {error}")))?;
                if let Message::Text(text) = message {
                    match handle_fun_asr_message(&text, event_sender).await? {
                        FunAsrServerEvent::Started => return Ok(()),
                        FunAsrServerEvent::Finished => {
                            return Err(AsrError::new("Fun-ASR task finished before task-started"));
                        }
                        FunAsrServerEvent::Continue => {}
                    }
                }
            }
            _ = &mut deadline => {
                return Err(AsrError::new("timed out waiting for Fun-ASR task-started"));
            }
        }
    }
}

fn build_run_task(
    task_id: &str,
    model: &str,
    sample_rate: u32,
    language_hints: Vec<String>,
) -> Value {
    let mut parameters = json!({
        "format": "pcm",
        "sample_rate": sample_rate,
        "semantic_punctuation_enabled": false,
    });

    if !language_hints.is_empty() {
        parameters["language_hints"] = json!(language_hints);
    }

    json!({
        "header": {
            "action": "run-task",
            "task_id": task_id,
            "streaming": "duplex"
        },
        "payload": {
            "task_group": "audio",
            "task": "asr",
            "function": "recognition",
            "model": model,
            "parameters": parameters,
            "input": {}
        }
    })
}

fn build_finish_task(task_id: &str) -> Value {
    json!({
        "header": {
            "action": "finish-task",
            "task_id": task_id,
            "streaming": "duplex"
        },
        "payload": {
            "input": {}
        }
    })
}

async fn handle_fun_asr_message(
    text: &str,
    event_sender: &mpsc::Sender<AsrEvent>,
) -> Result<FunAsrServerEvent, AsrError> {
    let value: Value = serde_json::from_str(text)
        .map_err(|error| AsrError::new(format!("failed to parse Fun-ASR JSON: {error}")))?;
    let event = value
        .pointer("/header/event")
        .and_then(Value::as_str)
        .unwrap_or_default();

    match event {
        "task-started" => {
            event_sender
                .send(AsrEvent::ConnectionState {
                    state: ConnectionState::Connected,
                })
                .await
                .map_err(|_| AsrError::new("ASR event channel is closed"))?;
            return Ok(FunAsrServerEvent::Started);
        }
        "result-generated" => {
            emit_fun_asr_sentence(value, event_sender).await?;
        }
        "task-finished" => return Ok(FunAsrServerEvent::Finished),
        "task-failed" => {
            let code = value
                .pointer("/header/error_code")
                .and_then(Value::as_str)
                .unwrap_or("UNKNOWN");
            let message = value
                .pointer("/header/error_message")
                .and_then(Value::as_str)
                .unwrap_or("Fun-ASR task failed");
            return Err(AsrError::new(format!("{code}: {message}")));
        }
        _ => {}
    }

    Ok(FunAsrServerEvent::Continue)
}

enum FunAsrServerEvent {
    Continue,
    Started,
    Finished,
}

async fn emit_fun_asr_sentence(
    value: Value,
    event_sender: &mpsc::Sender<AsrEvent>,
) -> Result<(), AsrError> {
    let Some(sentence) = value.pointer("/payload/output/sentence") else {
        return Ok(());
    };

    if sentence
        .get("heartbeat")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        return Ok(());
    }

    let text = sentence
        .get("text")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    if text.is_empty() {
        return Ok(());
    }

    let timestamp_ms = sentence
        .get("end_time")
        .and_then(Value::as_u64)
        .unwrap_or_default();
    let sentence_end = sentence
        .get("sentence_end")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    if sentence_end {
        event_sender
            .send(AsrEvent::Final {
                text: text.clone(),
                timestamp_ms,
                confidence: 1.0,
                speaker: Speaker::Interviewer,
            })
            .await
            .map_err(|_| AsrError::new("ASR event channel is closed"))?;
        event_sender
            .send(AsrEvent::SentenceEnd {
                text,
                timestamp_ms,
                speaker: Speaker::Interviewer,
            })
            .await
            .map_err(|_| AsrError::new("ASR event channel is closed"))?;
    } else {
        event_sender
            .send(AsrEvent::Partial {
                text,
                timestamp_ms,
                speaker: Speaker::Interviewer,
            })
            .await
            .map_err(|_| AsrError::new("ASR event channel is closed"))?;
    }

    Ok(())
}

fn pcm_i16_to_le_bytes(samples: &[i16]) -> Vec<u8> {
    samples
        .iter()
        .flat_map(|sample| sample.to_le_bytes())
        .collect()
}

pub(super) fn read_debug_wav_samples(path: &Path) -> Result<Vec<i16>, String> {
    let mut reader = hound::WavReader::open(path)
        .map_err(|error| format!("failed to open debug WAV at {}: {error}", path.display()))?;
    let spec = reader.spec();

    if spec.channels != 1 || spec.sample_rate != 16_000 || spec.bits_per_sample != 16 {
        return Err(format!(
            "debug WAV must be 16kHz mono 16-bit PCM, got {}Hz {} channel(s) {} bits",
            spec.sample_rate, spec.channels, spec.bits_per_sample
        ));
    }

    reader
        .samples::<i16>()
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read debug WAV samples: {error}"))
}

pub(super) fn debug_wav_path() -> Result<PathBuf, String> {
    let cwd = std::env::current_dir()
        .map_err(|error| format!("failed to resolve current directory: {error}"))?;
    let candidates = [
        cwd.join("debug-audio").join("mic-debug-16khz-mono.wav"),
        cwd.join("src-tauri")
            .join("debug-audio")
            .join("mic-debug-16khz-mono.wav"),
    ];

    candidates
        .into_iter()
        .find(|path| path.exists())
        .ok_or_else(|| {
            "debug WAV not found. Please run Record 3s WAV before Start Fun-ASR WAV.".to_string()
        })
}
