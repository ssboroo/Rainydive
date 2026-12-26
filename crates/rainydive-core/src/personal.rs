use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::secret::{protect_bytes, unprotect_bytes, SecretError};

#[derive(Debug, Error)]
pub enum PersonalError {
    #[error("Тохиргоо хадгалах IO алдаа: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON алдаа: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Шифрлэлтийн алдаа: {0}")]
    Secret(#[from] SecretError),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperatingMode {
    Offline,
    CloudAgent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OfflineSpeechModel {
    WhisperMn,
    /// Experimental: Moonshine currently disables streaming live mode until MN weights stabilize.
    MoonshineMnExperimental,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloudSttProvider {
    Groq,
    Gemini,
    OpenAi,
    /// Experimental: requires manual OAuth token refresh.
    Chirp3Experimental,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloudLlmProvider {
    Gemini,
    OpenAi,
    Claude,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub mode: OperatingMode,
    pub wake_word_enabled: bool,
    pub wake_word: String,
    pub dry_run_default: bool,
    pub offline_speech_model: OfflineSpeechModel,
    #[serde(default)]
    pub cloud_stt_enabled: bool,
    pub cloud_stt_provider: CloudSttProvider,
    pub cloud_llm_provider: CloudLlmProvider,
    pub step_budget: usize,
    pub emergency_hotkey: String,
    /// Spoken Mongolian confirmations (SAPI5 on Windows).
    #[serde(default = "default_true")]
    pub tts_enabled: bool,
    #[serde(default = "default_tts_volume")]
    pub tts_volume: u8,
    #[serde(default)]
    pub tts_rate: i8,
    /// Selected RAINY Хоолой ONNX voice id (e.g. "female1_fast", "female1", "male1").
    #[serde(default = "default_tts_voice")]
    pub tts_voice: String,
    /// Enable Telegram Bot remote control worker.
    #[serde(default)]
    pub telegram_enabled: bool,
    /// Owner's paired Telegram chat ID (auto-paired on first /start when None).
    #[serde(default)]
    pub telegram_allowed_chat_id: Option<i64>,
    /// RAINY AI Brain configuration (Cloud AI API + Offline Ollama).
    #[serde(default)]
    pub ai_brain: crate::chat::AiBrainConfig,
    /// Schema version for one-time legacy settings auto-migration.
    #[serde(default)]
    pub settings_version: u32,
}

pub const CURRENT_SETTINGS_VERSION: u32 = 2;

fn default_true() -> bool {
    true
}

fn default_tts_volume() -> u8 {
    90
}

fn default_tts_voice() -> String {
    "female1_fast".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            mode: OperatingMode::Offline,
            wake_word_enabled: false,
            wake_word: "Рэйни".to_string(),
            dry_run_default: false,
            offline_speech_model: OfflineSpeechModel::WhisperMn,
            cloud_stt_enabled: false,
            cloud_stt_provider: CloudSttProvider::Groq,
            cloud_llm_provider: CloudLlmProvider::Gemini,
            step_budget: 12,
            emergency_hotkey: "Ctrl+Alt+Pause".to_string(),
            tts_enabled: true,
            tts_volume: 90,
            tts_rate: 0,
            tts_voice: default_tts_voice(),
            telegram_enabled: false,
            telegram_allowed_chat_id: None,
            ai_brain: crate::chat::AiBrainConfig::default(),
            settings_version: CURRENT_SETTINGS_VERSION,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomPhrase {
    pub id: String,
    pub name: String,
    pub trigger: String,
    pub action_command: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceProfile {
    pub owner_name: String,
    pub samples_count: u32,
    pub calibrated: bool,
    pub embedding_fingerprint: String,
}

impl VoiceProfile {
    // Reuse the encrypted legacy field with a version prefix. Never interpret
    // old timestamp placeholders as real microphone measurements.
    pub fn mic_threshold(&self) -> Option<f32> {
        let value = self.embedding_fingerprint.strip_prefix("mic-v1:")?.parse::<f32>().ok()?;
        (0.003..=0.06).contains(&value).then_some(value)
    }

    pub fn add_mic_threshold(&mut self, sample: f32) {
        let prev = self.mic_threshold();
        let n = if prev.is_some() { self.samples_count.min(2) } else { 0 };
        let avg = (prev.unwrap_or_default() * n as f32 + sample) / (n + 1) as f32;
        self.embedding_fingerprint = format!("mic-v1:{}", avg.clamp(0.003, 0.06));
        self.samples_count = n + 1;
        self.calibrated = self.samples_count >= 3;
    }
}

impl Default for VoiceProfile {
    fn default() -> Self {
        Self {
            owner_name: "Хэрэглэгч".to_string(),
            samples_count: 0,
            calibrated: false,
            embedding_fingerprint: String::new(),
        }
    }
}

/// Manages settings, custom phrases («Миний хэллэг»), and encrypted voice profile («Миний хоолой»).
#[derive(Debug, Clone)]
pub struct PersonalStore {
    root: PathBuf,
}

impl PersonalStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn settings_path(&self) -> PathBuf {
        self.root.join("settings.json")
    }

    fn phrases_path(&self) -> PathBuf {
        self.root.join("phrases.json")
    }

    fn speaker_path(&self) -> PathBuf {
        self.root.join("speaker.json")
    }

    pub fn load_settings(&self) -> AppSettings {
        let Some(raw) = fs::read_to_string(self.settings_path()).ok() else {
            return AppSettings::default();
        };
        let mut settings: AppSettings = serde_json::from_str(&raw).unwrap_or_default();
        if settings.settings_version < CURRENT_SETTINGS_VERSION {
            // Auto-migrate v2.0/v2.1/v2.2.0 installs to bundled Mongolian Whisper & instant Listen mode
            settings.offline_speech_model = OfflineSpeechModel::WhisperMn;
            settings.wake_word_enabled = false;
            settings.settings_version = CURRENT_SETTINGS_VERSION;
            let _ = self.save_settings(&settings);
        }
        settings
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), PersonalError> {
        fs::create_dir_all(&self.root)?;
        let json = serde_json::to_string_pretty(settings)?;
        fs::write(self.settings_path(), json)?;
        Ok(())
    }

    /// Merge a partial settings payload onto the currently saved settings.
    /// Older UI saves omitted nested AI Brain / Telegram fields; without this,
    /// those omitted objects deserialized as defaults and wiped Auto mode config.
    pub fn merge_settings_payload(
        &self,
        incoming: serde_json::Value,
    ) -> Result<AppSettings, PersonalError> {
        let current = self.load_settings();
        let mut merged = serde_json::to_value(&current)?;
        merge_json_objects(&mut merged, incoming);
        let settings: AppSettings = serde_json::from_value(merged)?;
        Ok(settings)
    }

    pub fn load_phrases(&self) -> Vec<CustomPhrase> {
        if let Ok(raw) = fs::read_to_string(self.phrases_path()) {
            if let Ok(list) = serde_json::from_str::<Vec<CustomPhrase>>(&raw) {
                return list;
            }
        }
        default_phrases()
    }

    pub fn save_phrases(&self, phrases: &[CustomPhrase]) -> Result<(), PersonalError> {
        fs::create_dir_all(&self.root)?;
        let json = serde_json::to_string_pretty(phrases)?;
        fs::write(self.phrases_path(), json)?;
        Ok(())
    }

    pub fn upsert_phrase(&self, phrase: CustomPhrase) -> Result<Vec<CustomPhrase>, PersonalError> {
        let mut phrases = self.load_phrases();
        if let Some(existing) = phrases.iter_mut().find(|p| p.id == phrase.id) {
            *existing = phrase;
        } else {
            phrases.push(phrase);
        }
        self.save_phrases(&phrases)?;
        Ok(phrases)
    }

    pub fn delete_phrase(&self, id: &str) -> Result<Vec<CustomPhrase>, PersonalError> {
        let mut phrases = self.load_phrases();
        phrases.retain(|p| p.id != id);
        self.save_phrases(&phrases)?;
        Ok(phrases)
    }

    /// Loads encrypted speaker.json, automatically migrating plaintext files.
    pub fn load_voice_profile(&self) -> Result<VoiceProfile, PersonalError> {
        let path = self.speaker_path();
        if !path.exists() {
            return Ok(VoiceProfile::default());
        }
        let raw = fs::read_to_string(&path)?;
        let (bytes, migrated) = unprotect_bytes(&raw)?;
        let mut profile: VoiceProfile = serde_json::from_slice(&bytes)?;
        if profile.mic_threshold().is_none() {
            profile.samples_count = 0;
            profile.calibrated = false;
        }
        if migrated {
            let _ = self.save_voice_profile(&profile);
        }
        Ok(profile)
    }

    pub fn save_voice_profile(&self, profile: &VoiceProfile) -> Result<(), PersonalError> {
        fs::create_dir_all(&self.root)?;
        let json = serde_json::to_vec(profile)?;
        let protected = protect_bytes(&json)?;
        fs::write(self.speaker_path(), protected)?;
        Ok(())
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
}

fn merge_json_objects(base: &mut serde_json::Value, incoming: serde_json::Value) {
    match (base, incoming) {
        (serde_json::Value::Object(base_map), serde_json::Value::Object(incoming_map)) => {
            for (key, value) in incoming_map {
                if let Some(existing) = base_map.get_mut(&key) {
                    if existing.is_object() && value.is_object() {
                        merge_json_objects(existing, value);
                        continue;
                    }
                }
                base_map.insert(key, value);
            }
        }
        (base, incoming) => *base = incoming,
    }
}

pub fn default_phrases() -> Vec<CustomPhrase> {
    vec![
        CustomPhrase {
            id: "phrase-morning-excel".to_string(),
            name: "Өглөөний тайлан".to_string(),
            trigger: "өглөөний тайлан".to_string(),
            action_command: "Excel файлуудыг нэгтгэ".to_string(),
            enabled: true,
        },
        CustomPhrase {
            id: "phrase-quick-calc".to_string(),
            name: "Тооцоо бодох".to_string(),
            trigger: "тооцоо бодъё".to_string(),
            action_command: "Тооны машин нээ".to_string(),
            enabled: true,
        },
        CustomPhrase {
            id: "phrase-pdf-list".to_string(),
            name: "Гэрээнүүд харах".to_string(),
            trigger: "гэрээнүүдээ харъя".to_string(),
            action_command: "PDF файлуудыг жагсаа".to_string(),
            enabled: true,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn persists_settings_phrases_and_encrypted_voice_profile() {
        let dir = tempdir().unwrap();
        let store = PersonalStore::new(dir.path());

        let mut settings = store.load_settings();
        assert_eq!(settings.mode, OperatingMode::Offline);
        settings.dry_run_default = true;
        store.save_settings(&settings).unwrap();
        assert!(store.load_settings().dry_run_default);

        let updated = store
            .upsert_phrase(CustomPhrase {
                id: "custom-1".into(),
                name: "Тэмдэглэл".into(),
                trigger: "тэмдэглэл авъя".into(),
                action_command: "Notepad нээ".into(),
                enabled: true,
            })
            .unwrap();
        assert!(updated.iter().any(|p| p.id == "custom-1"));

        let profile = VoiceProfile {
            owner_name: "Бороо".into(),
            samples_count: 5,
            calibrated: true,
            embedding_fingerprint: "fp-secret-vector".into(),
        };
        store.save_voice_profile(&profile).unwrap();
        let disk = fs::read_to_string(dir.path().join("speaker.json")).unwrap();
        assert!(!disk.contains("fp-secret-vector"));
        assert_eq!(store.load_voice_profile().unwrap().owner_name, "Бороо");
    }

    #[test]
    fn partial_settings_save_preserves_auto_brain_config() {
        let dir = tempdir().unwrap();
        let store = PersonalStore::new(dir.path());

        let mut settings = store.load_settings();
        settings.ai_brain.mode = crate::chat::AiBrainMode::Auto;
        settings.ai_brain.ollama_model = "llama3.2:latest".into();
        settings.ai_brain.auto_listen = true;
        store.save_settings(&settings).unwrap();

        let merged = store
            .merge_settings_payload(serde_json::json!({
                "mode": "cloud_agent",
                "dry_run_default": true
            }))
            .unwrap();
        assert_eq!(merged.mode, OperatingMode::CloudAgent);
        assert!(merged.dry_run_default);
        assert_eq!(merged.ai_brain.mode, crate::chat::AiBrainMode::Auto);
        assert_eq!(merged.ai_brain.ollama_model, "llama3.2:latest");
        assert!(merged.ai_brain.auto_listen);
    }
}

#[test]
fn calibration_uses_three_real_measurements() {
    let mut profile = VoiceProfile::default();
    profile.add_mic_threshold(0.006);
    profile.add_mic_threshold(0.012);
    assert!(!profile.calibrated);
    profile.add_mic_threshold(0.009);
    assert!(profile.calibrated);
    assert!((profile.mic_threshold().unwrap() - 0.009).abs() < 0.00001);
}
