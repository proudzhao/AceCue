use std::time::Instant;

use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    SampleFormat, SizedSample, StreamConfig,
};
use tokio::sync::mpsc;

use super::{
    types::{
        AudioError, AudioFrame, AudioSource, AudioSourceKind, MICROPHONE_STREAM_CHANNEL_CAPACITY,
    },
    utils::{build_target_audio_frame, collect_mono_samples, ToF32Sample},
};

pub struct MicrophoneAudioSource {
    stream: Option<cpal::Stream>,
    channel_capacity: usize,
}

impl Default for MicrophoneAudioSource {
    fn default() -> Self {
        Self {
            stream: None,
            channel_capacity: MICROPHONE_STREAM_CHANNEL_CAPACITY,
        }
    }
}

impl AudioSource for MicrophoneAudioSource {
    fn kind(&self) -> AudioSourceKind {
        AudioSourceKind::Microphone
    }

    fn start(&mut self) -> Result<mpsc::Receiver<AudioFrame>, AudioError> {
        if self.stream.is_some() {
            return Err(AudioError::new(
                "microphone audio source is already running",
            ));
        }

        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or_else(|| AudioError::new("no default input device is available"))?;
        let supported_config = device.default_input_config().map_err(|error| {
            AudioError::new(format!("failed to get default input config: {error}"))
        })?;
        let sample_format = supported_config.sample_format();
        let stream_config: StreamConfig = supported_config.into();
        let input_sample_rate = stream_config.sample_rate.0;
        let input_channels = stream_config.channels;
        let (sender, receiver) = mpsc::channel(self.channel_capacity);
        let started_at = Instant::now();

        let stream = match sample_format {
            SampleFormat::F32 => build_microphone_input_stream::<f32>(
                &device,
                &stream_config,
                input_sample_rate,
                input_channels,
                sender,
                started_at,
            ),
            SampleFormat::I16 => build_microphone_input_stream::<i16>(
                &device,
                &stream_config,
                input_sample_rate,
                input_channels,
                sender,
                started_at,
            ),
            SampleFormat::U16 => build_microphone_input_stream::<u16>(
                &device,
                &stream_config,
                input_sample_rate,
                input_channels,
                sender,
                started_at,
            ),
            _ => Err(AudioError::new(format!(
                "unsupported input sample format: {sample_format:?}"
            ))),
        }?;

        stream
            .play()
            .map_err(|error| AudioError::new(format!("failed to start input stream: {error}")))?;
        self.stream = Some(stream);

        Ok(receiver)
    }

    fn stop(&mut self) -> Result<(), AudioError> {
        self.stream.take();
        Ok(())
    }
}

fn build_microphone_input_stream<T>(
    device: &cpal::Device,
    stream_config: &StreamConfig,
    input_sample_rate: u32,
    input_channels: u16,
    sender: mpsc::Sender<AudioFrame>,
    started_at: Instant,
) -> Result<cpal::Stream, AudioError>
where
    T: ToF32Sample + SizedSample + Send + 'static,
{
    let error_callback = |error| eprintln!("audio input stream error: {error}");

    device
        .build_input_stream(
            stream_config,
            move |data: &[T], _| {
                let mono_samples = collect_mono_samples(data, input_channels);
                if mono_samples.is_empty() {
                    return;
                }

                let timestamp_ms = started_at.elapsed().as_millis() as u64;
                let frame = build_target_audio_frame(
                    &mono_samples,
                    input_sample_rate,
                    AudioSourceKind::Microphone,
                    timestamp_ms,
                );
                let _ = sender.try_send(frame);
            },
            error_callback,
            None,
        )
        .map_err(|error| AudioError::new(format!("failed to build input stream: {error}")))
}
