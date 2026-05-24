use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use super::types::{AudioFrame, AudioSourceKind, TARGET_SAMPLE_RATE};

pub fn build_target_audio_frame(
    mono_samples: &[f32],
    input_sample_rate: u32,
    source: AudioSourceKind,
    timestamp_ms: u64,
) -> AudioFrame {
    let resampled = resample_linear(mono_samples, input_sample_rate, TARGET_SAMPLE_RATE);
    let samples = resampled.iter().map(|sample| f32_to_i16(*sample)).collect();
    AudioFrame::new_target_mono(samples, source, timestamp_ms)
}

pub(super) fn append_mono_samples<T>(data: &[T], channels: u16, captured: &Arc<Mutex<Vec<f32>>>)
where
    T: ToF32Sample + Copy,
{
    if channels == 0 {
        return;
    }

    let mut guard = match captured.lock() {
        Ok(guard) => guard,
        Err(_) => return,
    };

    guard.extend(collect_mono_samples(data, channels));
}

pub(super) fn collect_mono_samples<T>(data: &[T], channels: u16) -> Vec<f32>
where
    T: ToF32Sample + Copy,
{
    if channels == 0 {
        return Vec::new();
    }

    data.chunks(channels as usize)
        .map(|frame| {
            let sum: f32 = frame.iter().map(|sample| sample.to_f32_sample()).sum();
            sum / frame.len() as f32
        })
        .collect()
}

pub(super) trait ToF32Sample {
    fn to_f32_sample(self) -> f32;
}

impl ToF32Sample for f32 {
    fn to_f32_sample(self) -> f32 {
        self.clamp(-1.0, 1.0)
    }
}

impl ToF32Sample for i16 {
    fn to_f32_sample(self) -> f32 {
        self as f32 / i16::MAX as f32
    }
}

impl ToF32Sample for u16 {
    fn to_f32_sample(self) -> f32 {
        (self as f32 / u16::MAX as f32) * 2.0 - 1.0
    }
}

pub(super) fn resample_linear(samples: &[f32], input_rate: u32, output_rate: u32) -> Vec<f32> {
    if samples.is_empty() || input_rate == 0 || output_rate == 0 {
        return Vec::new();
    }

    if input_rate == output_rate {
        return samples.to_vec();
    }

    let output_len = (samples.len() as u64 * output_rate as u64 / input_rate as u64) as usize;
    let mut output = Vec::with_capacity(output_len);
    let ratio = input_rate as f64 / output_rate as f64;

    for index in 0..output_len {
        let source_position = index as f64 * ratio;
        let left = source_position.floor() as usize;
        let right = (left + 1).min(samples.len() - 1);
        let fraction = (source_position - left as f64) as f32;
        let sample = samples[left] + (samples[right] - samples[left]) * fraction;
        output.push(sample);
    }

    output
}

pub(super) fn f32_to_i16(sample: f32) -> i16 {
    let clamped = sample.clamp(-1.0, 1.0);
    (clamped * i16::MAX as f32) as i16
}

pub(super) fn debug_audio_path() -> Result<PathBuf, String> {
    let dir = std::env::current_dir()
        .map_err(|error| format!("failed to resolve current directory: {error}"))?
        .join("debug-audio");
    fs::create_dir_all(&dir)
        .map_err(|error| format!("failed to create debug audio directory: {error}"))?;
    Ok(dir.join("mic-debug-16khz-mono.wav"))
}

pub(super) fn write_wav(path: &PathBuf, samples: &[i16]) -> Result<(), String> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: TARGET_SAMPLE_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec)
        .map_err(|error| format!("failed to create WAV file: {error}"))?;

    for sample in samples {
        writer
            .write_sample(*sample)
            .map_err(|error| format!("failed to write WAV sample: {error}"))?;
    }

    writer
        .finalize()
        .map_err(|error| format!("failed to finalize WAV file: {error}"))
}

pub(super) fn calculate_levels(samples: &[f32]) -> (f32, f32) {
    if samples.is_empty() {
        return (0.0, 0.0);
    }

    let mut peak = 0.0_f32;
    let mut sum_squares = 0.0_f32;

    for sample in samples {
        let abs = sample.abs();
        peak = peak.max(abs);
        sum_squares += sample * sample;
    }

    let rms = (sum_squares / samples.len() as f32).sqrt();
    (peak, rms)
}

pub(super) fn calculate_i16_levels(samples: &[i16]) -> (f32, f32) {
    let normalized: Vec<f32> = samples
        .iter()
        .map(|sample| *sample as f32 / i16::MAX as f32)
        .collect();
    calculate_levels(&normalized)
}
