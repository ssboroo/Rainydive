use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream};
use rainydive_core::intent::strip_wake_word;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const WAVEFORM_BARS: usize = 24;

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
            speech_threshold_rms: 0.025,
            silence_hangover_ms: 650,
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

/// Downmix interleaved multi-channel PCM into 16kHz mono f32 via linear resampling.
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
    for i in 0..out_len {
        let src_idx = (i as f64) * ratio;
        let idx0 = (src_idx.floor() as usize).min(mono.len() - 1);
        let idx1 = (idx0 + 1).min(mono.len() - 1);
        let frac = (src_idx - idx0 as f64) as f32;
        resampled.push(mono[idx0] * (1.0 - frac) + mono[idx1] * frac);
    }
    resampled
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
            bars.push((local_rms * 4.5).clamp(0.0, 1.0));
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

struct CaptureState {
    last_emit: Instant,
    in_speech: bool,
    last_speech_at: Option<Instant>,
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
            last_emit: Instant::now() - Duration::from_millis(100),
            in_speech: false,
            last_speech_at: None,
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
                let level = analyze_pcm_frame(&mono_16k, &vad);

                if let Ok(mut st) = state.lock() {
                    let now = Instant::now();
                    if now.duration_since(st.last_emit) >= Duration::from_millis(50) {
                        st.last_emit = now;
                        on_level(level.clone());
                    }

                    if level.speech_detected {
                        st.in_speech = true;
                        st.last_speech_at = Some(now);
                        st.segment_16k.extend_from_slice(&mono_16k);
                        // Cap segment at 15 seconds (240,000 samples @ 16kHz)
                        if st.segment_16k.len() > 240_000 {
                            let seg = std::mem::take(&mut st.segment_16k);
                            st.in_speech = false;
                            on_segment(seg);
                        }
                    } else if st.in_speech {
                        st.segment_16k.extend_from_slice(&mono_16k);
                        if let Some(last) = st.last_speech_at {
                            if now.duration_since(last)
                                >= Duration::from_millis(vad.silence_hangover_ms)
                            {
                                let seg = std::mem::take(&mut st.segment_16k);
                                st.in_speech = false;
                                if seg.len() >= 3_200 {
                                    on_segment(seg);
                                }
                            }
                        }
                    }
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
        let silent = analyze_pcm_frame(&[0.0; 240], &vad);
        assert!(!silent.speech_detected);
        assert_eq!(silent.bars.len(), WAVEFORM_BARS);

        let loud = analyze_pcm_frame(&[0.25; 240], &vad);
        assert!(loud.speech_detected);
        assert!(loud.db > -20.0);
        assert!(loud.bars.iter().all(|&b| b > 0.5));

        let stereo_48k = vec![0.5f32; 480 * 2];
        let mono_16k = to_16khz_mono(&stereo_48k, 2, 48_000);
        assert_eq!(mono_16k.len(), 160);

        assert_eq!(
            filter_local_wake_word("Рэйни, тооны машин нээ", true),
            Some("тооны машин нээ".into())
        );
        assert_eq!(filter_local_wake_word("тооны машин нээ", true), None);
    }
}
