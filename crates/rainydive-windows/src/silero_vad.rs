//! Silero VAD (16 kHz, 512-sample windows + 64-sample context) with RMS fallback.

use std::path::{Path, PathBuf};

use ort::session::Session;
use ort::value::Tensor;
use rainydive_core::speech::{ModelManager, SILERO_VAD_FILE};

use crate::ort_runtime::{ensure_ort_env, onnxruntime_available};

pub const SILERO_SAMPLE_RATE: i64 = 16_000;
pub const SILERO_WINDOW_SAMPLES: usize = 512;
pub const SILERO_CONTEXT_SAMPLES: usize = 64;
pub const SILERO_STATE_LEN: usize = 2 * 128;
pub const SILERO_SPEECH_THRESHOLD: f32 = 0.5;

/// Streaming speech detector used by microphone capture.
pub struct SpeechDetector {
    inner: DetectorInner,
}

enum DetectorInner {
    Silero(SileroVad),
    Rms { threshold: f32 },
}

impl SpeechDetector {
    /// Prefer Silero VAD when the ONNX model and `onnxruntime` library are present.
    /// Any load failure falls back to the existing RMS threshold so listening never breaks.
    pub fn load_or_rms(rms_threshold: f32) -> Self {
        match try_load_silero() {
            Ok(vad) => Self {
                inner: DetectorInner::Silero(vad),
            },
            Err(_) => Self {
                inner: DetectorInner::Rms {
                    threshold: rms_threshold,
                },
            },
        }
    }

    pub fn rms_only(threshold: f32) -> Self {
        Self {
            inner: DetectorInner::Rms { threshold },
        }
    }

    pub fn using_silero(&self) -> bool {
        matches!(self.inner, DetectorInner::Silero(_))
    }

    pub fn reset(&mut self) {
        if let DetectorInner::Silero(vad) = &mut self.inner {
            vad.reset();
        }
    }

    /// Feed newly captured 16 kHz mono samples. Returns true when the latest window is speech.
    pub fn push_and_detect(&mut self, samples: &[f32], frame_rms: f32) -> bool {
        match &mut self.inner {
            DetectorInner::Rms { threshold } => frame_rms >= *threshold,
            DetectorInner::Silero(vad) => match vad.push(samples) {
                Ok(prob) => prob >= SILERO_SPEECH_THRESHOLD,
                Err(_) => frame_rms >= 0.012,
            },
        }
    }
}

struct SileroVad {
    session: Session,
    state: Vec<f32>,
    context: Vec<f32>,
    pending: Vec<f32>,
    last_prob: f32,
}

impl SileroVad {
    fn reset(&mut self) {
        self.state.fill(0.0);
        self.context.fill(0.0);
        self.pending.clear();
        self.last_prob = 0.0;
    }

    fn push(&mut self, samples: &[f32]) -> Result<f32, String> {
        self.pending.extend_from_slice(samples);
        while self.pending.len() >= SILERO_WINDOW_SAMPLES {
            let window: Vec<f32> = self.pending.drain(..SILERO_WINDOW_SAMPLES).collect();
            self.last_prob = self.infer_window(&window)?;
        }
        Ok(self.last_prob)
    }

    fn infer_window(&mut self, window: &[f32]) -> Result<f32, String> {
        let mut input = Vec::with_capacity(SILERO_CONTEXT_SAMPLES + SILERO_WINDOW_SAMPLES);
        input.extend_from_slice(&self.context);
        input.extend_from_slice(window);
        let input_tensor = Tensor::<f32>::from_array(([1usize, input.len()], input.clone()))
            .map_err(|e| format!("Silero input tensor: {e}"))?;
        let state_tensor = Tensor::<f32>::from_array(([2usize, 1, 128], self.state.clone()))
            .map_err(|e| format!("Silero state tensor: {e}"))?;
        let sr_tensor = Tensor::<i64>::from_array(([1usize], vec![SILERO_SAMPLE_RATE]))
            .map_err(|e| format!("Silero sr tensor: {e}"))?;
        let outputs = self
            .session
            .run(ort::inputs![
                "input" => input_tensor,
                "state" => state_tensor,
                "sr" => sr_tensor,
            ])
            .map_err(|e| format!("Silero inference: {e}"))?;
        let (_prob_shape, prob) = outputs[0]
            .try_extract_tensor::<f32>()
            .map_err(|e| format!("Silero output: {e}"))?;
        let (_state_shape, state) = outputs[1]
            .try_extract_tensor::<f32>()
            .map_err(|e| format!("Silero stateN: {e}"))?;
        if state.len() == self.state.len() {
            self.state.copy_from_slice(state);
        }
        self.context
            .copy_from_slice(&input[input.len() - SILERO_CONTEXT_SAMPLES..]);
        Ok(prob.first().copied().unwrap_or(0.0).clamp(0.0, 1.0))
    }
}

fn silero_search_dirs() -> Vec<PathBuf> {
    let mgr = ModelManager::new(ModelManager::default_dir());
    let mut dirs = vec![mgr.models_dir().to_path_buf()];
    dirs.extend(mgr.bundled_dirs().iter().cloned());
    dirs
}

pub fn resolve_silero_vad_path() -> Option<PathBuf> {
    if let Ok(env_path) = std::env::var("RAINYDIVE_SILERO_VAD_PATH") {
        let p = PathBuf::from(env_path.trim());
        if p.is_file() {
            return Some(p);
        }
    }
    let mgr = ModelManager::new(ModelManager::default_dir());
    if let Some(p) = mgr.resolve_silero_vad_path() {
        return Some(p);
    }
    for dir in silero_search_dirs() {
        let p = dir.join(SILERO_VAD_FILE);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn try_load_silero() -> Result<SileroVad, String> {
    if !onnxruntime_available() {
        return Err("ONNX Runtime олдсонгүй".into());
    }
    let path =
        resolve_silero_vad_path().ok_or_else(|| "Silero VAD загвар олдсонгүй".to_string())?;
    load_silero_from_path(&path)
}

fn load_silero_from_path(path: &Path) -> Result<SileroVad, String> {
    let env = ensure_ort_env()?;
    let session = Session::builder(env)
        .map_err(|e| format!("Silero session builder: {e}"))?
        .with_intra_threads(1)
        .map_err(|e| format!("Silero threads: {e}"))?
        .commit_from_file(path)
        .map_err(|e| format!("Silero VAD ачаалж чадсангүй: {e}"))?;
    Ok(SileroVad {
        session,
        state: vec![0.0; SILERO_STATE_LEN],
        context: vec![0.0; SILERO_CONTEXT_SAMPLES],
        pending: Vec::new(),
        last_prob: 0.0,
    })
}

/// Pure segmentation helper so unit tests can cover onset, hangover, pre-roll, and max length
/// without a microphone or ONNX Runtime.
#[derive(Debug, Clone)]
pub struct SpeechSegmenter {
    pub pre_roll_samples: usize,
    pub hangover_samples: usize,
    pub max_samples: usize,
    pub min_samples: usize,
    in_speech: bool,
    silence_run: usize,
    pre_roll: std::collections::VecDeque<f32>,
    segment: Vec<f32>,
}

impl SpeechSegmenter {
    pub fn new(
        pre_roll_samples: usize,
        hangover_samples: usize,
        max_samples: usize,
        min_samples: usize,
    ) -> Self {
        Self {
            pre_roll_samples,
            hangover_samples,
            max_samples,
            min_samples,
            in_speech: false,
            silence_run: 0,
            pre_roll: std::collections::VecDeque::with_capacity(pre_roll_samples + 8),
            segment: Vec::new(),
        }
    }

    pub fn rainydive_default() -> Self {
        Self::new(6_400, 15_200, 240_000, 3_200)
    }

    pub fn in_speech(&self) -> bool {
        self.in_speech
    }

    /// Push one 16 kHz frame. Returns a completed segment when speech ends or hits the max length.
    pub fn push(&mut self, frame: &[f32], speech: bool) -> Option<Vec<f32>> {
        if frame.is_empty() {
            return None;
        }
        if speech {
            if !self.in_speech {
                self.in_speech = true;
                self.segment.extend(self.pre_roll.drain(..));
            }
            self.silence_run = 0;
            self.segment.extend_from_slice(frame);
            if self.segment.len() > self.max_samples {
                return self.finish(true);
            }
            None
        } else if self.in_speech {
            self.segment.extend_from_slice(frame);
            self.silence_run = self.silence_run.saturating_add(frame.len());
            if self.silence_run >= self.hangover_samples {
                return self.finish(false);
            }
            None
        } else {
            for &s in frame {
                if self.pre_roll.len() >= self.pre_roll_samples {
                    self.pre_roll.pop_front();
                }
                self.pre_roll.push_back(s);
            }
            None
        }
    }

    fn finish(&mut self, force: bool) -> Option<Vec<f32>> {
        let mut seg = std::mem::take(&mut self.segment);
        self.in_speech = false;
        self.silence_run = 0;
        if force || seg.len() >= self.min_samples {
            Some(seg)
        } else {
            seg.clear();
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rms_fallback_detects_loud_frames_and_ignores_silence() {
        let mut detector = SpeechDetector::rms_only(0.012);
        assert!(!detector.using_silero());
        assert!(!detector.push_and_detect(&[0.0; 512], 0.0));
        assert!(detector.push_and_detect(&[0.02; 512], 0.02));
        detector.reset();
        assert!(!detector.push_and_detect(&[0.005; 512], 0.005));
    }

    #[test]
    fn missing_silero_model_falls_back_to_rms_without_panicking() {
        let detector = SpeechDetector::load_or_rms(0.012);
        // CI machines typically lack the VAD model and onnxruntime; listening must still work.
        if resolve_silero_vad_path().is_none() || !crate::ort_runtime::onnxruntime_available() {
            assert!(!detector.using_silero());
        }
        let mut rms = SpeechDetector::rms_only(0.012);
        assert!(rms.push_and_detect(&[0.03; 160], 0.03));
    }

    #[test]
    fn segmenter_keeps_preroll_hangover_and_max_length() {
        let mut seg = SpeechSegmenter::new(4, 3, 10, 4);
        assert!(seg.push(&[0.1, 0.2, 0.3], false).is_none());
        assert!(seg.push(&[0.4, 0.5], false).is_none());
        // Onset prepends the 4-sample pre-roll.
        assert!(seg.push(&[1.0, 1.0], true).is_none());
        assert!(seg.in_speech());
        // Hangover of 3 samples: first two silent samples stay inside the utterance.
        assert!(seg.push(&[0.0, 0.0], false).is_none());
        let finished = seg.push(&[0.0], false).expect("hangover should emit");
        assert_eq!(finished, vec![0.2, 0.3, 0.4, 0.5, 1.0, 1.0, 0.0, 0.0, 0.0]);
        assert!(!seg.in_speech());

        let mut tiny = SpeechSegmenter::new(0, 1, 10, 4);
        assert!(tiny.push(&[1.0], true).is_none());
        assert!(tiny.push(&[0.0], false).is_none());

        let mut capped = SpeechSegmenter::new(0, 8, 5, 2);
        let emitted = capped.push(&[1.0, 1.0, 1.0, 1.0, 1.0, 1.0], true);
        assert_eq!(emitted.unwrap().len(), 6);
        assert!(!capped.in_speech());
    }
}
