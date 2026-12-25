//! Mongolian voice feedback (TTS).
//!
//! On Windows the utterance is spoken by the built-in SAPI5 engine through a hidden
//! PowerShell process (System.Speech.Synthesis.SpeechSynthesizer). The text is passed
//! ONLY through the RAINYDIVE_TTS_TEXT environment variable and is never interpolated
//! into the script string, so recognized speech can never become PowerShell code.
//! On other platforms a deterministic stub records the last spoken utterance for tests.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

use rainydive_core::CancelToken;
use serde::{Deserialize, Serialize};

/// Maximum number of characters handed to the speech engine.
pub const TTS_MAX_CHARS: usize = 240;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TtsConfig {
    pub enabled: bool,
    /// Speaking rate, clamped to -10..=10.
    pub rate: i8,
    /// Volume, clamped to 0..=100. 0 behaves as muted.
    pub volume: u8,
}

impl Default for TtsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            rate: 0,
            volume: 90,
        }
    }
}

impl TtsConfig {
    /// Clamp rate and volume into their supported ranges.
    pub fn clamped(mut self) -> Self {
        self.rate = self.rate.clamp(-10, 10);
        self.volume = self.volume.min(100);
        self
    }

    /// True when nothing should be spoken.
    pub fn is_muted(&self) -> bool {
        !self.enabled || self.volume == 0
    }
}

/// Strip control characters, collapse whitespace and cap length at 240 characters.
pub fn sanitize_tts_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len().min(TTS_MAX_CHARS * 3));
    let mut pending_space = false;
    for ch in raw.chars() {
        if ch.is_whitespace() || ch.is_control() {
            pending_space = !out.is_empty();
            continue;
        }
        if pending_space {
            out.push(' ');
            pending_space = false;
        }
        out.push(ch);
    }
    if out.chars().count() > TTS_MAX_CHARS {
        out = out
            .chars()
            .take(TTS_MAX_CHARS)
            .collect::<String>()
            .trim_end()
            .to_string();
    }
    out
}

struct SpeakJob {
    text: String,
    config: TtsConfig,
    cancel: CancelToken,
    force: bool,
}

#[derive(Default)]
struct SpeakerMemory {
    last: Option<String>,
    spoken_count: usize,
}

/// Thread-safe, non-blocking speaker. Utterances are queued onto one background
/// worker so callers (audio callback, Tauri commands) never block on speech.
#[derive(Clone)]
pub struct TtsSpeaker {
    config: Arc<Mutex<TtsConfig>>,
    tx: Sender<SpeakJob>,
    memory: Arc<Mutex<SpeakerMemory>>,
}

impl Default for TtsSpeaker {
    fn default() -> Self {
        Self::new(TtsConfig::default())
    }
}

impl TtsSpeaker {
    pub fn new(config: TtsConfig) -> Self {
        let (tx, rx) = mpsc::channel::<SpeakJob>();
        let memory = Arc::new(Mutex::new(SpeakerMemory::default()));
        let worker_memory = Arc::clone(&memory);
        let _ = thread::Builder::new()
            .name("rainydive-tts".into())
            .spawn(move || worker_loop(rx, worker_memory));
        Self {
            config: Arc::new(Mutex::new(config.clamped())),
            tx,
            memory,
        }
    }

    pub fn config(&self) -> TtsConfig {
        self.config.lock().map(|c| c.clone()).unwrap_or_default()
    }

    pub fn set_config(&self, config: TtsConfig) {
        if let Ok(mut guard) = self.config.lock() {
            *guard = config.clamped();
        }
    }

    /// Queue an utterance. Returns false when muted, empty, or already cancelled.
    pub fn speak(&self, text: &str, cancel: &CancelToken) -> bool {
        self.enqueue(text, cancel, false)
    }

    /// Queue an utterance even when TTS is disabled (used by the «Турших» button).
    pub fn speak_preview(&self, text: &str, cancel: &CancelToken) -> bool {
        self.enqueue(text, cancel, true)
    }

    fn enqueue(&self, text: &str, cancel: &CancelToken, force: bool) -> bool {
        let clean = sanitize_tts_text(text);
        if clean.is_empty() || cancel.is_cancelled() {
            return false;
        }
        let config = self.config();
        if config.volume == 0 || (!force && !config.enabled) {
            return false;
        }
        self.tx
            .send(SpeakJob {
                text: clean,
                config,
                cancel: cancel.clone(),
                force,
            })
            .is_ok()
    }

    /// Last utterance that was actually spoken (after sanitization).
    pub fn last_spoken(&self) -> Option<String> {
        self.memory.lock().ok().and_then(|m| m.last.clone())
    }

    pub fn spoken_count(&self) -> usize {
        self.memory.lock().map(|m| m.spoken_count).unwrap_or(0)
    }
}

fn worker_loop(rx: Receiver<SpeakJob>, memory: Arc<Mutex<SpeakerMemory>>) {
    while let Ok(job) = rx.recv() {
        if job.cancel.is_cancelled() {
            continue;
        }
        if job.config.volume == 0 || (!job.force && !job.config.enabled) {
            continue;
        }
        if speak_now(&job) {
            if let Ok(mut mem) = memory.lock() {
                mem.last = Some(job.text.clone());
                mem.spoken_count += 1;
            }
        }
    }
}

#[cfg(not(windows))]
fn speak_now(job: &SpeakJob) -> bool {
    // Deterministic stub: nothing is played, but cancellation is still honoured.
    !job.cancel.is_cancelled()
}

#[cfg(windows)]
fn speak_now(job: &SpeakJob) -> bool {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const SPEAK_TIMEOUT: Duration = Duration::from_secs(30);
    const TTS_SCRIPT: &str = "Add-Type -AssemblyName System.Speech; \
$s = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
$r = 0; [void][int]::TryParse($env:RAINYDIVE_TTS_RATE, [ref]$r); \
$v = 100; [void][int]::TryParse($env:RAINYDIVE_TTS_VOLUME, [ref]$v); \
$s.Rate = [Math]::Max(-10, [Math]::Min(10, $r)); \
$s.Volume = [Math]::Max(0, [Math]::Min(100, $v)); \
$s.Speak([string]$env:RAINYDIVE_TTS_TEXT); \
$s.Dispose()";

    // Unit tests must stay deterministic and silent on CI runners without audio devices.
    if cfg!(test) || std::env::var_os("RAINYDIVE_TTS_DRY").is_some() {
        return !job.cancel.is_cancelled();
    }

    let child = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            TTS_SCRIPT,
        ])
        .env("RAINYDIVE_TTS_TEXT", &job.text)
        .env("RAINYDIVE_TTS_RATE", job.config.rate.to_string())
        .env("RAINYDIVE_TTS_VOLUME", job.config.volume.to_string())
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(_) => return false,
    };

    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) => {
                if job.cancel.is_cancelled() || started.elapsed() > SPEAK_TIMEOUT {
                    let _ = child.kill();
                    let _ = child.wait();
                    return false;
                }
                thread::sleep(Duration::from_millis(30));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rainydive_core::EmergencyStop;
    use std::time::Duration;

    fn settle(speaker: &TtsSpeaker, expected: usize) {
        for _ in 0..300 {
            if speaker.spoken_count() >= expected {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn sanitizes_control_chars_whitespace_and_length() {
        let raw = format!("  Сайн{} байна\n\tуу,   би{} Рэйни байна.  ", '\0', '\u{7}');
        assert_eq!(sanitize_tts_text(&raw), "Сайн байна уу, би Рэйни байна.");
        let long = "үг ".repeat(300);
        let clean = sanitize_tts_text(&long);
        assert!(clean.chars().count() <= TTS_MAX_CHARS);
        assert!(!clean.ends_with(' '));
        let only_controls: String = ['\u{1}', '\u{2}', ' ', '\n'].into_iter().collect();
        assert_eq!(sanitize_tts_text(&only_controls), "");
    }

    #[test]
    fn clamps_rate_and_volume() {
        let cfg = TtsConfig {
            enabled: true,
            rate: 42,
            volume: 250,
        }
        .clamped();
        assert_eq!(cfg.rate, 10);
        assert_eq!(cfg.volume, 100);
        let cfg = TtsConfig {
            enabled: true,
            rate: -99,
            volume: 0,
        }
        .clamped();
        assert_eq!(cfg.rate, -10);
        assert!(cfg.is_muted());
    }

    #[test]
    fn muted_speaker_records_nothing() {
        let stop = EmergencyStop::new();
        let speaker = TtsSpeaker::new(TtsConfig {
            enabled: false,
            rate: 0,
            volume: 90,
        });
        assert!(!speaker.speak("Сайн байна уу", &stop.token()));
        speaker.set_config(TtsConfig {
            enabled: true,
            rate: 0,
            volume: 0,
        });
        assert!(!speaker.speak("Сайн байна уу", &stop.token()));
        assert!(!speaker.speak_preview("Сайн байна уу", &stop.token()));
        thread::sleep(Duration::from_millis(40));
        assert_eq!(speaker.last_spoken(), None);
        assert_eq!(speaker.spoken_count(), 0);
    }

    #[test]
    fn speaks_sanitized_text_when_enabled() {
        let stop = EmergencyStop::new();
        let speaker = TtsSpeaker::new(TtsConfig::default());
        assert!(speaker.speak("  Дууг   суллалаа ", &stop.token()));
        settle(&speaker, 1);
        assert_eq!(speaker.last_spoken().as_deref(), Some("Дууг суллалаа"));
    }

    #[test]
    fn cancelled_token_never_speaks() {
        let stop = EmergencyStop::new();
        let token = stop.token();
        stop.trigger();
        let speaker = TtsSpeaker::new(TtsConfig::default());
        assert!(!speaker.speak("Сайн байна уу, би Рэйни байна.", &token));
        thread::sleep(Duration::from_millis(40));
        assert_eq!(speaker.last_spoken(), None);
        assert_eq!(speaker.spoken_count(), 0);
    }
}
