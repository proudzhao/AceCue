use std::{
    io::Read,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

use tokio::sync::mpsc;

use super::types::{
    AudioError, AudioFrame, AudioSource, AudioSourceKind, SYSTEM_AUDIO_CHANNEL_CAPACITY,
};

#[allow(dead_code)]
pub struct SystemAudioSource {
    child: Option<Child>,
    reader_handle: Option<thread::JoinHandle<()>>,
    stop_flag: Option<Arc<AtomicBool>>,
    started_at: Option<Instant>,
}

impl Default for SystemAudioSource {
    fn default() -> Self {
        Self {
            child: None,
            reader_handle: None,
            stop_flag: None,
            started_at: None,
        }
    }
}

impl SystemAudioSource {
    fn resolve_helper_path() -> Result<PathBuf, AudioError> {
        if let Ok(path) = std::env::var("ACECUE_SYSTEM_AUDIO_HELPER") {
            let candidate = PathBuf::from(&path);
            if candidate.exists() {
                return Ok(candidate);
            }
        }

        let candidates = [
            PathBuf::from("/private/tmp/acecue-system-audio/SystemAudioCapture"),
            std::env::current_exe()
                .unwrap_or_default()
                .parent()
                .map(|parent| parent.join("SystemAudioCapture"))
                .unwrap_or_default(),
        ];

        for candidate in &candidates {
            if candidate.exists() {
                return Ok(candidate.clone());
            }
        }

        Err(AudioError::new(
            "SystemAudioCapture helper not found. \
             Set ACECUE_SYSTEM_AUDIO_HELPER env var, \
             or compile src-tauri/native/SystemAudioCapture.swift to \
             /private/tmp/acecue-system-audio/SystemAudioCapture.",
        ))
    }
}

impl AudioSource for SystemAudioSource {
    fn kind(&self) -> AudioSourceKind {
        AudioSourceKind::System
    }

    fn start(&mut self) -> Result<mpsc::Receiver<AudioFrame>, AudioError> {
        if self.child.is_some() {
            return Err(AudioError::new("system audio source is already running"));
        }

        let helper_path = Self::resolve_helper_path()?;

        // Helper starts capturing immediately on launch — no stdin protocol needed.
        let mut child = Command::new(&helper_path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| {
                AudioError::new(format!(
                    "failed to start system audio helper at {}: {error}",
                    helper_path.display()
                ))
            })?;

        let mut stdout = child
            .stdout
            .take()
            .ok_or_else(|| AudioError::new("failed to take system audio helper stdout"))?;

        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| AudioError::new("failed to take system audio helper stderr"))?;

        // Spawn stderr reader — forwards to Rust stderr, detects capture start
        let capture_confirmed = Arc::new(AtomicBool::new(false));
        let capture_failed = Arc::new(AtomicBool::new(false));
        let capture_error_msg = Arc::new(Mutex::new(String::new()));

        let cf = Arc::clone(&capture_confirmed);
        let cfail = Arc::clone(&capture_failed);
        let cmsg = Arc::clone(&capture_error_msg);

        thread::Builder::new()
            .name("acecue-system-audio-stderr".to_string())
            .spawn(move || {
                use std::io::BufRead;
                let reader = std::io::BufReader::new(stderr);
                for line in reader.lines() {
                    match line {
                        Ok(text) => {
                            let trimmed = text.trim().to_string();
                            if !trimmed.is_empty() {
                                eprintln!("[system-audio] {trimmed}");
                                if trimmed.contains("capturing") {
                                    cf.store(true, Ordering::SeqCst);
                                } else if trimmed.contains("\"error\"") {
                                    cfail.store(true, Ordering::SeqCst);
                                    if let Ok(mut msg) = cmsg.lock() {
                                        *msg = trimmed;
                                    }
                                }
                            }
                        }
                        Err(_) => break,
                    }
                }
            })
            .map_err(|error| {
                AudioError::new(format!("failed to spawn stderr reader thread: {error}"))
            })?;

        // Wait for helper to confirm capture started
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if capture_confirmed.load(Ordering::SeqCst) {
                break;
            }
            if capture_failed.load(Ordering::SeqCst) {
                let _ = child.kill();
                let msg = capture_error_msg
                    .lock()
                    .map(|m| m.clone())
                    .unwrap_or_else(|_| "unknown error".to_string());
                return Err(AudioError::new(format!(
                    "system audio helper reported error: {msg}"
                )));
            }
            if Instant::now() > deadline {
                let _ = child.kill();
                return Err(AudioError::new(
                    "system audio helper did not confirm capture started within 10 seconds. \
                     Check terminal for [system-audio] logs. \
                     The helper may need Screen Recording permission in \
                     System Settings > Privacy & Security > Screen Recording.",
                ));
            }
            match child.try_wait() {
                Ok(Some(status)) => {
                    return Err(AudioError::new(format!(
                        "system audio helper exited unexpectedly with status {status}"
                    )));
                }
                Ok(None) => {}
                Err(_) => {}
            }
            thread::sleep(Duration::from_millis(200));
        }

        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_flag_for_reader = Arc::clone(&stop_flag);
        let (sender, receiver) = mpsc::channel(SYSTEM_AUDIO_CHANNEL_CAPACITY);
        let started_at = Instant::now();

        let reader_handle = thread::Builder::new()
            .name("acecue-system-audio-reader".to_string())
            .spawn(move || {
                let mut buf = vec![0u8; 6400]; // ~200ms of 16kHz mono i16
                let mut pending_byte: Option<u8> = None;
                loop {
                    if stop_flag_for_reader.load(Ordering::SeqCst) {
                        break;
                    }
                    match stdout.read(&mut buf) {
                        Ok(0) => break, // EOF — helper exited
                        Ok(n) => {
                            let mut bytes = Vec::with_capacity(n + pending_byte.is_some() as usize);
                            if let Some(byte) = pending_byte.take() {
                                bytes.push(byte);
                            }
                            bytes.extend_from_slice(&buf[..n]);

                            if bytes.len() % 2 == 1 {
                                pending_byte = bytes.pop();
                            }

                            let sample_count = bytes.len() / 2;
                            let mut samples = Vec::with_capacity(sample_count);
                            for chunk in bytes.chunks_exact(2) {
                                samples.push(i16::from_le_bytes([chunk[0], chunk[1]]));
                            }
                            if !samples.is_empty() {
                                let timestamp_ms = started_at.elapsed().as_millis() as u64;
                                let frame = AudioFrame::new_target_mono(
                                    samples,
                                    AudioSourceKind::System,
                                    timestamp_ms,
                                );
                                let _ = sender.try_send(frame);
                            }
                        }
                        Err(ref error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(5));
                        }
                        Err(error) => {
                            eprintln!("[system-audio] stdout read error: {error}");
                            break;
                        }
                    }
                }
            })
            .map_err(|error| {
                AudioError::new(format!(
                    "failed to spawn system audio reader thread: {error}"
                ))
            })?;

        self.child = Some(child);
        self.reader_handle = Some(reader_handle);
        self.stop_flag = Some(stop_flag);
        self.started_at = Some(started_at);

        Ok(receiver)
    }

    fn stop(&mut self) -> Result<(), AudioError> {
        // Signal stop to reader thread
        if let Some(flag) = self.stop_flag.take() {
            flag.store(true, Ordering::SeqCst);
        }

        // Kill the helper process
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }

        // Join reader thread
        if let Some(handle) = self.reader_handle.take() {
            let _ = handle.join();
        }

        self.stop_flag = None;
        self.started_at = None;

        Ok(())
    }
}
