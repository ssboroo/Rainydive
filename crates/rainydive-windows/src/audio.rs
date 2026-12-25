use rainydive_core::intent::strip_wake_word;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioLevel {
    pub rms: f32,
    pub db: f32,
    pub speech_detected: bool,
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

/// Compute RMS and dBFS audio meter metrics from PCM f32 samples (-1.0..=1.0).
pub fn analyze_pcm_frame(samples: &[f32], vad: &VadConfig) -> AudioLevel {
    if samples.is_empty() {
        return AudioLevel {
            rms: 0.0,
            db: -96.0,
            speech_detected: false,
        };
    }
    let sum_sq: f32 = samples.iter().map(|s| s * s).sum();
    let rms = (sum_sq / samples.len() as f32).sqrt().clamp(0.0, 1.0);
    let db = if rms <= 1e-5 {
        -96.0
    } else {
        (20.0 * rms.log10()).clamp(-96.0, 0.0)
    };
    AudioLevel {
        rms,
        db,
        speech_detected: rms >= vad.speech_threshold_rms,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_speech_and_filters_wake_word_locally() {
        let vad = VadConfig::default();
        let silent = analyze_pcm_frame(&[0.0; 160], &vad);
        assert!(!silent.speech_detected);

        let loud = analyze_pcm_frame(&[0.25; 160], &vad);
        assert!(loud.speech_detected);
        assert!(loud.db > -20.0);

        assert_eq!(
            filter_local_wake_word("Рэйни, тооны машин нээ", true),
            Some("тооны машин нээ".into())
        );
        assert_eq!(filter_local_wake_word("тооны машин нээ", true), None);
    }
}
