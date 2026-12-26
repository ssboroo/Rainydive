use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream};
use rainydive_core::intent::strip_wake_word;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const WAVEFORM_BARS: usize = 24;
/// 400ms pre-roll ring buffer @ 16 kHz mono so initial syllables before VAD triggers are preserved.
pub const PRE_ROLL_SAMPLES: usize = 6_400;

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("Микрофон олдсонгүй — аудио төхөөрөмжөө шалгана уу")]
    NoInputDevice,
    #[error("Микрофоны тохиргоог уншиж чадсангүй: {0}")]
    Config(String),
    #[error("Аудио урсгал эхлүүлж чадсангүй: {0}")]
    Stream(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioLevel {
    pub rms: f32,
    pub db: f32,
    pub speech_detected: bool,
    pub bars: Vec<f32>,
}

impl Default for AudioLevel {
    fn default() -> Self {
        Self {
            rms: 0.0,
            db: -96.0,
            speech_detected: false,
            bars: vec![0.0; WAVEFORM_BARS],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VadConfig {
    pub speech_threshold_rms: f32,
    pub silence_hangover_ms: u64,
}

impl Default for VadConfig {
    fn default() -> Self {
        Self {
            // Laptop WASAPI mics typically sit around 0.008..0.025 RMS during normal speech.
            speech_threshold_rms: 0.012,
            // 950ms hangover prevents splitting natural pauses inside Mongolian sentences.
            silence_hangover_ms: 950,
        }
    }
}

/// Enumerate available microphone input devices without panicking on headless systems.
pub fn list_input_devices() -> Vec<AudioDeviceInfo> {
    let host = cpal::default_host();
    let default_name = host
        .default_input_device()
        .and_then(|d| d.name().ok());

    let Ok(devices) = host.input_devices() else {
        return Vec::new();
    };

    let mut result = Vec::new();
    for dev in devices {
        if let Ok(name) = dev.name() {
            let is_default = default_name.as_deref() == Some(name.as_str());
            result.push(AudioDeviceInfo { name, is_default });
        }
    }
    result
}

/// Downmix interleaved multi-channel PCM into 16kHz mono f32.
/// Uses box-averaged anti-aliasing when downsampling (e.g. 48kHz/44.1kHz -> 16kHz)
/// so high-frequency aliasing does not degrade Whisper mel spectrograms.
pub fn to_16khz_mono(samples: &[f32], channels: usize, sample_rate: u32) -> Vec<f32> {
    if samples.is_empty() || channels == 0 || sample_rate == 0 {
        return Vec::new();
    }
    let frames = samples.len() / channels;
    let mut mono = Vec::with_capacity(frames);
    for f in 0..frames {
        let mut sum = 0.0f32;
        for c in 0..channels {
            sum += samples[f * channels + c];
        }
        mono.push(sum / channels as f32);
    }
    if sample_rate == 16_000 {
        return mono;
    }
    let ratio = sample_rate as f64 / 16_000.0;
    let out_len = ((mono.len() as f64) / ratio).max(1.0) as usize;
    let mut resampled = Vec::with_capacity(out_len);
    if sample_rate > 16_000 {
        for i in 0..out_len {
            let start = ((i as f64) * ratio).floor() as usize;
            let end = ((((i + 1) as f64) * ratio).ceil() as usize)
                .max(start + 1)
                .min(mono.len());
            if start >= mono.len() {
                resampled.push(*mono.last().unwrap_or(&0.0));
            } else {
                let slice = &mono[start..end];
                let avg = slice.iter().copied().sum::<f32>() / slice.len() as f32;
                resampled.push(avg);
            }
        }
    } else {
        for i in 0..out_len {
            let src_idx = (i as f64) * ratio;
            let idx0 = (src_idx.floor() as usize).min(mono.len() - 1);
            let idx1 = (idx0 + 1).min(mono.len() - 1);
            let frac = (src_idx - idx0 as f64) as f32;
            resampled.push(mono[idx0] * (1.0 - frac) + mono[idx1] * frac);
        }
    }
    resampled
}

/// Remove DC offset and gently normalize quiet laptop microphone recordings toward 0.85 peak
/// (capped at 12x max gain so pure background noise is never over-amplified).
pub fn normalize_speech_pcm(samples: &mut [f32]) {
    if samples.is_empty() {
        return;
    }
    let mean = samples.iter().copied().sum::<f32>() / samples.len() as f32;
    let mut peak = 0.0f32;
    for s in samples.iter_mut() {
        *s -= mean;
        let a = s.abs();
        if a > peak {
            peak = a;
        }
    }
    if (0.004..0.85).contains(&peak) {
        let gain = (0.85 / peak).min(12.0);
        for s in samples.iter_mut() {
            *s = (*s * gain).clamp(-1.0, 1.0);
        }
    }
}

/// Compute 24 normalized bar amplitudes (0.0..=1.0) + RMS/dBFS from mono PCM samples.
pub fn analyze_pcm_frame(samples: &[f32], vad: &VadConfig) -> AudioLevel {
    if samples.is_empty() {
        return AudioLevel::default();
    }
    let sum_sq: f32 = samples.iter().map(|s| s * s).sum();
    let rms = (sum_sq / samples.len() as f32).sqrt().clamp(0.0, 1.0);
    let db = if rms <= 1e-5 {
        -96.0
    } else {
        (20.0 * rms.log10()).clamp(-96.0, 0.0)
    };

    let chunk_size = (samples.len() / WAVEFORM_BARS).max(1);
    let mut bars = Vec::with_capacity(WAVEFORM_BARS);
    for i in 0..WAVEFORM_BARS {
        let start = (i * chunk_size).min(samples.len());
        let end = ((i + 1) * chunk_size).min(samples.len());
        if start >= end {
            bars.push(0.0);
        } else {
            let slice = &samples[start..end];
            let local_rms = (slice.iter().map(|s| s * s).sum::<f32>() / slice.len() as f32).sqrt();
            // Boost quiet speech gently so UI waveform looks lively and responsive
            bars.push((local_rms * 5.5).clamp(0.0, 1.0));
        }
    }

    AudioLevel {
        rms,
        db,
        speech_detected: rms >= vad.speech_threshold_rms,
        bars,
    }
}

/// Filter transcript locally for the «Рэйни» wake word BEFORE any cloud call can occur.
pub fn filter_local_wake_word(transcript: &str, require_wake_word: bool) -> Option<String> {
    let (has_wake, rest) = strip_wake_word(transcript);
    if !require_wake_word {
        return if rest.is_empty() { None } else { Some(rest) };
    }
    if has_wake && !rest.is_empty() {
        Some(rest)
    } else {
        None
    }
}

/// Robust levels from a short phrase with a quiet pause on either side.
/// Only the threshold is retained. This is not speaker identification.
pub fn calibration_threshold(mut levels: Vec<f32>) -> Result<f32, String> {
    levels.retain(|x| x.is_finite() && *x >= 0.0);
    if levels.len() < 18 {
        return Err("Микрофоны дохио хүрэлцэхгүй байна.".into());
    }
    levels.sort_by(f32::total_cmp);
    let floor = levels[levels.len() / 6];
    let voice = levels[levels.len() * 4 / 5];
    if voice < 0.006 || voice < floor * 2.5 || voice > 0.9 {
        return Err("Чимээгүй орчинд түр завсарлаад тод хэлж дахин оролдоно уу.".into());
    }
    Ok((floor * 2.0).max(voice * 0.24).clamp(0.003, 0.06))
}

#[derive(Default)]
struct SpeechGate {
    noise: f32,
    voiced: usize,
}

impl SpeechGate {
    fn detect(&mut self, rms: f32, len: usize, base: f32, speaking: bool) -> bool {
        let threshold = base.max(self.noise * 2.4);
        let detected = rms >= threshold * if speaking { 0.72 } else { 1.0 };
        if detected {
            self.voiced += len;
        } else if !speaking {
            let alpha = 1.0 - (-(len as f32) / 8000.0).exp();
            self.noise += (rms - self.noise) * alpha;
        }
        detected
    }

    fn finish(&mut self) -> bool {
        // Ignore short clicks even when surrounded by long pre-roll and silence.
        std::mem::take(&mut self.voiced) >= 1920
    }
}

struct CaptureState {
    gate: SpeechGate,
    last_emit: Instant,
    in_speech: bool,
    last_speech_at: Option<Instant>,
    pre_roll: VecDeque<f32>,
    segment_16k: Vec<f32>,
}

/// Live cpal microphone capture handle. Dropping the handle cleanly stops recording.
pub struct AudioCaptureHandle {
    _stream: Stream,
    active: Arc<AtomicBool>,
    pub device_name: String,
}

// SAFETY: cpal::Stream is kept alive only until Drop; we guard it behind Mutex in app state.
unsafe impl Send for AudioCaptureHandle {}

impl AudioCaptureHandle {
    pub fn start<FL, FS>(
        preferred_device: Option<&str>,
        vad: VadConfig,
        on_level: FL,
        on_speech_segment: FS,
    ) -> Result<Self, AudioError>
    where
        FL: Fn(AudioLevel) + Send + Sync + 'static,
        FS: Fn(Vec<f32>) + Send + Sync + 'static,
    {
        let host = cpal::default_host();
        let device = if let Some(wanted) = preferred_device.filter(|s| !s.trim().is_empty()) {
            host.input_devices()
                .ok()
                .and_then(|mut it| it.find(|d| d.name().ok().as_deref() == Some(wanted)))
                .or_else(|| host.default_input_device())
        } else {
            host.default_input_device()
        }
        .ok_or(AudioError::NoInputDevice)?;

        let device_name = device.name().unwrap_or_else(|_| "Микрофон".to_string());
        let supported = device
            .default_input_config()
            .map_err(|e| AudioError::Config(e.to_string()))?;

        let sample_format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();
        let channels = config.channels as usize;
        let sample_rate = config.sample_rate.0;

        let active = Arc::new(AtomicBool::new(true));
        let active_cb = Arc::clone(&active);
        let on_level = Arc::new(on_level);
        let on_segment = Arc::new(on_speech_segment);
        let state = Arc::new(Mutex::new(CaptureState {
            gate: SpeechGate::default(),
            last_emit: Instant::now() - Duration::from_millis(100),
            in_speech: false,
            last_speech_at: None,
            pre_roll: VecDeque::with_capacity(PRE_ROLL_SAMPLES + 1024),
            segment_16k: Vec::new(),
        }));

        let process_f32 = {
            let active_cb = Arc::clone(&active_cb);
            let on_level = Arc::clone(&on_level);
            let on_segment = Arc::clone(&on_segment);
            let state = Arc::clone(&state);
            move |mono_or_interleaved: &[f32]| {
                if !active_cb.load(Ordering::Relaxed) {
                    return;
                }
                let mono_16k = to_16khz_mono(mono_or_interleaved, channels, sample_rate);
                let mut level = analyze_pcm_frame(&mono_16k, &vad);
                let Ok(mut st) = state.lock() else { return };
                let speaking = st.in_speech;
                level.speech_detected = st.gate.detect(
                    level.rms, mono_16k.len(), vad.speech_threshold_rms, speaking,
                );
                let now = Instant::now();
                let emit = now.duration_since(st.last_emit) >= Duration::from_millis(50);
                if emit {
                    st.last_emit = now;
                }
                if level.speech_detected {
                    if !speaking {
                        st.in_speech = true;
                        st.segment_16k = st.pre_roll.drain(..).collect();
                    }
                    st.last_speech_at = Some(now);
                }
                let mut completed = None;
                if st.in_speech {
                    st.segment_16k.extend_from_slice(&mono_16k);
                    let quiet = st.last_speech_at.is_some_and(|last|
                        now.duration_since(last) >= Duration::from_millis(vad.silence_hangover_ms));
                    if quiet || st.segment_16k.len() >= 240_000 {
                        st.in_speech = false;
                        let segment = std::mem::take(&mut st.segment_16k);
                        if st.gate.finish() {
                            completed = Some(segment);
                        }
                    }
                } else {
                    st.pre_roll.extend(mono_16k);
                    let excess = st.pre_roll.len().saturating_sub(PRE_ROLL_SAMPLES);
                    st.pre_roll.drain(..excess);
                }
                drop(st);
                if emit {
                    on_level(level);
                }
                if let Some(mut segment) = completed {
                    normalize_speech_pcm(&mut segment);
                    on_segment(segment);
                }
            }
        };

        let err_fn = |err| {
            let _ = err;
        };

        let stream = match sample_format {
            SampleFormat::F32 => {
                let proc = process_f32;
                device
                    .build_input_stream(&config, move |data: &[f32], _| proc(data), err_fn, None)
                    .map_err(|e| AudioError::Stream(e.to_string()))?
            }
            SampleFormat::I16 => {
                let proc = process_f32;
                device
                    .build_input_stream(
                        &config,
                        move |data: &[i16], _| {
                            let converted: Vec<f32> =
                                data.iter().map(|&s| s as f32 / i16::MAX as f32).collect();
                            proc(&converted);
                        },
                        err_fn,
                        None,
                    )
                    .map_err(|e| AudioError::Stream(e.to_string()))?
            }
            SampleFormat::U16 => {
                let proc = process_f32;
                device
                    .build_input_stream(
                        &config,
                        move |data: &[u16], _| {
                            let converted: Vec<f32> = data
                                .iter()
                                .map(|&s| (s as f32 / u16::MAX as f32) * 2.0 - 1.0)
                                .collect();
                            proc(&converted);
                        },
                        err_fn,
                        None,
                    )
                    .map_err(|e| AudioError::Stream(e.to_string()))?
            }
            other => {
                return Err(AudioError::Config(format!(
                    "Дэмжигдээгүй аудио формат: {:?}",
                    other
                )));
            }
        };

        stream
            .play()
            .map_err(|e| AudioError::Stream(e.to_string()))?;

        Ok(Self {
            _stream: stream,
            active,
            device_name,
        })
    }
}

impl Drop for AudioCaptureHandle {
    fn drop(&mut self) {
        self.active.store(false, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_speech_generates_24_bars_and_resamples_to_16k() {
        let vad = VadConfig::default();
        assert!((vad.speech_threshold_rms - 0.012).abs() < 1e-6);
        assert_eq!(vad.silence_hangover_ms, 950);

        let silent = analyze_pcm_frame(&[0.0; 240], &vad);
        assert!(!silent.speech_detected);
        assert_eq!(silent.bars.len(), WAVEFORM_BARS);

        // Quiet laptop mic speech (0.018 RMS) must trigger VAD
        let quiet_speech = analyze_pcm_frame(&[0.018; 240], &vad);
        assert!(quiet_speech.speech_detected);

        let loud = analyze_pcm_frame(&[0.25; 240], &vad);
        assert!(loud.speech_detected);
        assert!(loud.db > -20.0);
        assert!(loud.bars.iter().all(|&b| b > 0.5));

        let stereo_48k = vec![0.5f32; 480 * 2];
        let mono_16k = to_16khz_mono(&stereo_48k, 2, 48_000);
        assert_eq!(mono_16k.len(), 160);
        assert!((mono_16k[0] - 0.5).abs() < 1e-5);

        assert_eq!(
            filter_local_wake_word("Рэйни, тооны машин нээ", true),
            Some("тооны машин нээ".into())
        );
        assert_eq!(filter_local_wake_word("тооны машин нээ", true), None);
    }

    #[test]
    fn normalizes_quiet_speech_and_removes_dc_offset() {
        // Quiet 0.04 amplitude speech riding on +0.05 DC offset
        let mut pcm = vec![0.09f32, 0.01f32, 0.09f32, 0.01f32];
        normalize_speech_pcm(&mut pcm);
        let mean = pcm.iter().sum::<f32>() / pcm.len() as f32;
        assert!(mean.abs() < 1e-5);
        let peak = pcm.iter().map(|s| s.abs()).fold(0.0f32, f32::max);
        // 0.04 * 12.0 (capped) = 0.48
        assert!((peak - 0.48).abs() < 0.02);

        // Near-silence must NOT be amplified
        let mut noise = vec![0.001f32, -0.001f32, 0.001f32, -0.001f32];
        normalize_speech_pcm(&mut noise);
        assert!(noise[0].abs() < 0.002);
    }
}

#[cfg(test)]
mod adaptation_tests {
    use super::*;

    #[test]
    fn rejects_empty_silent_and_constant_noise_samples() {
        for sample in [vec![], vec![0.0; 40], vec![0.03; 40]] {
            assert!(calibration_threshold(sample).is_err());
        }
        let levels = [vec![0.001; 20], vec![0.018; 20]].concat();
        assert!(calibration_threshold(levels).unwrap() < 0.012);
    }

    #[test]
    fn clicks_do_not_count_as_words() {
        let mut gate = SpeechGate::default();
        assert!(gate.detect(0.3, 160, 0.012, false));
        assert!(!gate.finish());
        assert!(gate.detect(0.02, 1600, 0.012, false));
        assert!(gate.detect(0.01, 640, 0.012, true));
        assert!(gate.finish());
        assert!(!gate.finish());
    }
}
