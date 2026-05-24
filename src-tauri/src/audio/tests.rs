use super::{
    types::{AudioSourceKind, TARGET_CHANNELS, TARGET_SAMPLE_RATE},
    utils::{
        build_target_audio_frame, calculate_i16_levels, collect_mono_samples, f32_to_i16,
        resample_linear,
    },
};

#[test]
fn resamples_48khz_to_16khz() {
    let input = vec![0.5; 48_000];
    let output = resample_linear(&input, 48_000, TARGET_SAMPLE_RATE);

    assert_eq!(output.len(), 16_000);
    assert!(output.iter().all(|sample| (*sample - 0.5).abs() < 0.001));
}

#[test]
fn converts_f32_to_i16_with_clamping() {
    assert_eq!(f32_to_i16(2.0), i16::MAX);
    assert_eq!(f32_to_i16(-2.0), -i16::MAX);
    assert_eq!(f32_to_i16(0.0), 0);
}

#[test]
fn builds_target_microphone_frame() {
    let input = vec![0.25; 48_000];
    let frame = build_target_audio_frame(&input, 48_000, AudioSourceKind::Microphone, 42);

    assert_eq!(frame.sample_rate, TARGET_SAMPLE_RATE);
    assert_eq!(frame.channels, TARGET_CHANNELS);
    assert_eq!(frame.source, AudioSourceKind::Microphone);
    assert_eq!(frame.timestamp_ms, 42);
    assert_eq!(frame.samples.len(), 16_000);
}

#[test]
fn collects_interleaved_stereo_as_mono() {
    let input = vec![0.25_f32, 0.75_f32, -0.5_f32, 0.5_f32];
    let output = collect_mono_samples(&input, 2);

    assert_eq!(output, vec![0.5, 0.0]);
}

#[test]
fn calculates_i16_levels() {
    let (peak, rms) = calculate_i16_levels(&[i16::MAX, 0, -i16::MAX]);

    assert!((peak - 1.0).abs() < 0.001);
    assert!((rms - 0.816).abs() < 0.01);
}
