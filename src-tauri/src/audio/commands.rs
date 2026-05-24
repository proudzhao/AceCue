use std::{
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    SampleFormat, StreamConfig,
};
use serde::Serialize;

use super::{
    microphone::MicrophoneAudioSource,
    system::SystemAudioSource,
    types::{AudioSource, AudioSourceKind, MAX_DEBUG_SECONDS, TARGET_CHANNELS, TARGET_SAMPLE_RATE},
    utils::{
        append_mono_samples, build_target_audio_frame, calculate_i16_levels, calculate_levels,
        debug_audio_path, write_wav,
    },
};

#[derive(Debug, Serialize)]
pub struct AudioDeviceInfo {
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Serialize)]
pub struct AudioCaptureReport {
    pub output_path: String,
    pub duration_seconds: u64,
    pub input_sample_rate: u32,
    pub input_channels: u16,
    pub output_sample_rate: u32,
    pub output_channels: u16,
    pub output_samples: usize,
    pub peak: f32,
    pub rms: f32,
}

#[derive(Debug, Serialize)]
pub struct MicrophoneStreamReport {
    pub duration_seconds: u64,
    pub frames: usize,
    pub samples: usize,
    pub sample_rate: u32,
    pub channels: u16,
    pub peak: f32,
    pub rms: f32,
}

#[tauri::command]
pub fn list_audio_input_devices() -> Result<Vec<AudioDeviceInfo>, String> {
    let host = cpal::default_host();
    let default_name = host
        .default_input_device()
        .and_then(|device| device.name().ok());

    let devices = host
        .input_devices()
        .map_err(|error| format!("failed to list input devices: {error}"))?;

    devices
        .map(|device| {
            let name = device
                .name()
                .map_err(|error| format!("failed to read input device name: {error}"))?;
            Ok(AudioDeviceInfo {
                is_default: default_name.as_deref() == Some(name.as_str()),
                name,
            })
        })
        .collect()
}

#[tauri::command]
pub fn test_microphone_stream(seconds: Option<u64>) -> Result<MicrophoneStreamReport, String> {
    let duration_seconds = seconds.unwrap_or(3).clamp(1, MAX_DEBUG_SECONDS);
    let mut source = MicrophoneAudioSource::default();
    let mut receiver = source.start().map_err(|error| error.to_string())?;
    let started_at = Instant::now();
    let target_duration = Duration::from_secs(duration_seconds);
    let mut frames = 0_usize;
    let mut samples = 0_usize;
    let mut collected = Vec::<i16>::new();

    while started_at.elapsed() < target_duration {
        while let Ok(frame) = receiver.try_recv() {
            frames += 1;
            samples += frame.samples.len();
            collected.extend(frame.samples);
        }

        thread::sleep(Duration::from_millis(10));
    }

    while let Ok(frame) = receiver.try_recv() {
        frames += 1;
        samples += frame.samples.len();
        collected.extend(frame.samples);
    }

    source.stop().map_err(|error| error.to_string())?;
    let (peak, rms) = calculate_i16_levels(&collected);

    Ok(MicrophoneStreamReport {
        duration_seconds,
        frames,
        samples,
        sample_rate: TARGET_SAMPLE_RATE,
        channels: TARGET_CHANNELS,
        peak,
        rms,
    })
}

#[tauri::command]
pub fn test_system_audio_stream(seconds: Option<u64>) -> Result<MicrophoneStreamReport, String> {
    let duration_seconds = seconds.unwrap_or(3).clamp(1, MAX_DEBUG_SECONDS);
    let mut source = SystemAudioSource::default();
    let mut receiver = source.start().map_err(|error| error.to_string())?;
    let target_duration = Duration::from_secs(duration_seconds);
    let started_at = Instant::now();
    let mut frames = 0_usize;
    let mut samples = 0_usize;
    let mut collected = Vec::<i16>::new();

    while started_at.elapsed() < target_duration {
        while let Ok(frame) = receiver.try_recv() {
            frames += 1;
            samples += frame.samples.len();
            collected.extend(frame.samples);
        }
        thread::sleep(Duration::from_millis(10));
    }

    while let Ok(frame) = receiver.try_recv() {
        frames += 1;
        samples += frame.samples.len();
        collected.extend(frame.samples);
    }

    source.stop().map_err(|error| error.to_string())?;
    let (peak, rms) = calculate_i16_levels(&collected);

    Ok(MicrophoneStreamReport {
        duration_seconds,
        frames,
        samples,
        sample_rate: TARGET_SAMPLE_RATE,
        channels: TARGET_CHANNELS,
        peak,
        rms,
    })
}

#[tauri::command]
pub fn record_microphone_debug(seconds: Option<u64>) -> Result<AudioCaptureReport, String> {
    let duration_seconds = seconds.unwrap_or(3).clamp(1, MAX_DEBUG_SECONDS);
    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or_else(|| "no default input device is available".to_string())?;
    let supported_config = device
        .default_input_config()
        .map_err(|error| format!("failed to get default input config: {error}"))?;
    let sample_format = supported_config.sample_format();
    let stream_config: StreamConfig = supported_config.clone().into();
    let input_sample_rate = stream_config.sample_rate.0;
    let input_channels = stream_config.channels;
    let captured = Arc::new(Mutex::new(Vec::<f32>::new()));
    let capture_buffer = Arc::clone(&captured);
    let error_callback = |error| eprintln!("audio input stream error: {error}");

    let stream = match sample_format {
        SampleFormat::F32 => device.build_input_stream(
            &stream_config,
            move |data: &[f32], _| append_mono_samples(data, input_channels, &capture_buffer),
            error_callback,
            None,
        ),
        SampleFormat::I16 => device.build_input_stream(
            &stream_config,
            move |data: &[i16], _| append_mono_samples(data, input_channels, &capture_buffer),
            error_callback,
            None,
        ),
        SampleFormat::U16 => device.build_input_stream(
            &stream_config,
            move |data: &[u16], _| append_mono_samples(data, input_channels, &capture_buffer),
            error_callback,
            None,
        ),
        _ => {
            return Err(format!(
                "unsupported input sample format: {sample_format:?}"
            ))
        }
    }
    .map_err(|error| format!("failed to build input stream: {error}"))?;

    stream
        .play()
        .map_err(|error| format!("failed to start input stream: {error}"))?;
    thread::sleep(Duration::from_secs(duration_seconds));
    drop(stream);

    let mono_samples = captured
        .lock()
        .map_err(|_| "captured audio buffer lock was poisoned".to_string())?
        .clone();

    if mono_samples.is_empty() {
        return Err("microphone capture produced no samples".to_string());
    }

    let frame = build_target_audio_frame(
        &mono_samples,
        input_sample_rate,
        AudioSourceKind::Microphone,
        0,
    );
    let output_path = debug_audio_path()?;
    write_wav(&output_path, &frame.samples)?;
    let resampled: Vec<f32> = frame
        .samples
        .iter()
        .map(|sample| *sample as f32 / i16::MAX as f32)
        .collect();
    let (peak, rms) = calculate_levels(&resampled);

    Ok(AudioCaptureReport {
        output_path: output_path.to_string_lossy().into_owned(),
        duration_seconds,
        input_sample_rate,
        input_channels,
        output_sample_rate: TARGET_SAMPLE_RATE,
        output_channels: frame.channels,
        output_samples: frame.samples.len(),
        peak,
        rms,
    })
}
