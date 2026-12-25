use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::agent::CancelToken;
use crate::intent::strip_wake_word;

#[derive(Debug, Error)]
pub enum SpeechError {
    #[error("Загвар татах ажиллагаа цуцлагдлаа")]
    Cancelled,
    #[error("Файлын IO алдаа: {0}")]
    Io(#[from] std::io::Error),
    #[error("Татах хүсэлт амжилтгүй: {0}")]
    Download(String),
    #[error("SHA-256 баталгаажуулалт таарсангүй (хүлээгдсэн: {expected}, олдсон: {actual})")]
    HashMismatch { expected: String, actual: String },
    #[error("Офлайн яриа танигч (rainydive-speech) олдсонгүй")]
    SidecarMissing,
    #[error("Яриа таних процесс амжилтгүй: {0}")]
    ProcessFailed(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelInfo {
    pub id: String,
    pub name_mn: String,
    pub filename: String,
    pub installed: bool,
    pub size_bytes: u64,
    pub expected_sha256: String,
    pub download_url: String,
    pub experimental: bool,
    pub note_mn: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgress {
    pub model_id: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub percent: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeechTranscript {
    pub raw_text: String,
    pub wake_word_matched: bool,
    pub command_text: Option<String>,
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{:02x}", b));
    }
    s
}

/// Compute lowercase hex SHA-256 digest of a file on disk.
pub fn compute_sha256(path: &Path) -> Result<String, SpeechError> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex_encode(&hasher.finalize()))
}

/// Verify a file matches an expected hex SHA-256 hash (case-insensitive).
pub fn verify_sha256(path: &Path, expected_sha256: &str) -> Result<bool, SpeechError> {
    let expected = expected_sha256.trim().to_lowercase();
    if expected.is_empty() {
        return Ok(true);
    }
    let actual = compute_sha256(path)?;
    Ok(actual == expected)
}

/// Manages offline Mongolian ASR models (Whisper MN default, Moonshine MN experimental).
#[derive(Debug, Clone)]
pub struct ModelManager {
    models_dir: PathBuf,
}

impl ModelManager {
    pub fn new(models_dir: impl Into<PathBuf>) -> Self {
        Self {
            models_dir: models_dir.into(),
        }
    }

    pub fn default_dir() -> PathBuf {
        #[cfg(windows)]
        {
            std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."))
                .join("RainyStudio")
                .join("Rainydive")
                .join("models")
        }
        #[cfg(not(windows))]
        {
            std::env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
                .unwrap_or_else(std::env::temp_dir)
                .join("rainydive")
                .join("models")
        }
    }

    pub fn models_dir(&self) -> &Path {
        &self.models_dir
    }

    pub fn list_models(&self) -> Vec<ModelInfo> {
        let defs = [
            (
                "whisper_mn",
                "Whisper MN (Үндсэн офлайн)",
                "rainy-mn.bin",
                "",
                "https://github.com/ssboroo/Rainydive/releases/latest/download/rainy-mn.bin",
                false,
                "Офлайн монгол яриаг тогтвортой танина · Шууд горим дэмжинэ",
            ),
            (
                "moonshine_mn",
                "Moonshine MN (Туршилтын)",
                "moonshine-mn.onnx",
                "",
                "https://github.com/ssboroo/Rainydive/releases/latest/download/moonshine-mn.onnx",
                true,
                "Туршилтын хөнгөн загвар — шууд урсгал түр унтарна",
            ),
        ];

        defs.into_iter()
            .map(
                |(id, name_mn, filename, expected_sha256, download_url, experimental, note_mn)| {
                    let path = self.models_dir.join(filename);
                    let meta = fs::metadata(&path).ok();
                    ModelInfo {
                        id: id.to_string(),
                        name_mn: name_mn.to_string(),
                        filename: filename.to_string(),
                        installed: meta.as_ref().map(|m| m.is_file() && m.len() > 0).unwrap_or(false),
                        size_bytes: meta.map(|m| m.len()).unwrap_or(0),
                        expected_sha256: expected_sha256.to_string(),
                        download_url: download_url.to_string(),
                        experimental,
                        note_mn: note_mn.to_string(),
                        path: path.display().to_string(),
                    }
                },
            )
            .collect()
    }

    /// Atomically install a model from a local byte stream or HTTP URL:
    /// downloads into <target>.part, checks CancelToken on every chunk, verifies SHA-256,
    /// atomically renames on match, and cleans up .part on any failure or cancellation.
    #[allow(clippy::too_many_arguments)]
    pub fn install_model_from_reader<R, F>(
        &self,
        model_id: &str,
        filename: &str,
        mut reader: R,
        total_bytes: Option<u64>,
        expected_sha256: &str,
        cancel: &CancelToken,
        mut on_progress: F,
    ) -> Result<PathBuf, SpeechError>
    where
        R: Read,
        F: FnMut(DownloadProgress),
    {
        fs::create_dir_all(&self.models_dir)?;
        let final_path = self.models_dir.join(filename);
        let part_path = self.models_dir.join(format!("{}.part", filename));

        let result = (|| -> Result<(), SpeechError> {
            let mut out = File::create(&part_path)?;
            let mut hasher = Sha256::new();
            let mut buf = [0u8; 32 * 1024];
            let mut downloaded: u64 = 0;

            loop {
                if cancel.is_cancelled() {
                    return Err(SpeechError::Cancelled);
                }
                let n = reader.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                out.write_all(&buf[..n])?;
                hasher.update(&buf[..n]);
                downloaded += n as u64;

                let percent = total_bytes
                    .filter(|&t| t > 0)
                    .map(|t| ((downloaded.saturating_mul(100)) / t).min(100) as u8)
                    .unwrap_or(0);
                on_progress(DownloadProgress {
                    model_id: model_id.to_string(),
                    downloaded_bytes: downloaded,
                    total_bytes,
                    percent,
                });
            }
            out.flush()?;
            drop(out);

            let expected = expected_sha256.trim().to_lowercase();
            if !expected.is_empty() {
                let actual = hex_encode(&hasher.finalize());
                if actual != expected {
                    return Err(SpeechError::HashMismatch { expected, actual });
                }
            }

            fs::rename(&part_path, &final_path)?;
            Ok(())
        })();

        if let Err(err) = result {
            let _ = fs::remove_file(&part_path);
            return Err(err);
        }

        Ok(final_path)
    }

    pub fn install_model_from_url<F>(
        &self,
        model_id: &str,
        filename: &str,
        url: &str,
        expected_sha256: &str,
        cancel: &CancelToken,
        on_progress: F,
    ) -> Result<PathBuf, SpeechError>
    where
        F: FnMut(DownloadProgress),
    {
        if cancel.is_cancelled() {
            return Err(SpeechError::Cancelled);
        }
        let resp = ureq::get(url)
            .call()
            .map_err(|e| SpeechError::Download(e.to_string()))?;
        let total = resp
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok());
        let reader = resp.into_body().into_reader();
        self.install_model_from_reader(
            model_id,
            filename,
            reader,
            total,
            expected_sha256,
            cancel,
            on_progress,
        )
    }
}

/// Runs the local rainydive-speech sidecar executable with CancelToken support
/// and applies local «Рэйни» wake-word pre-gating before any command or cloud call.
#[derive(Debug, Clone)]
pub struct OfflineSpeechRunner {
    sidecar_path: Option<PathBuf>,
    models_dir: PathBuf,
}

impl OfflineSpeechRunner {
    pub fn discover(models_dir: impl Into<PathBuf>) -> Self {
        let models_dir = models_dir.into();
        let exe_name = if cfg!(windows) {
            "rainydive-speech.exe"
        } else {
            "rainydive-speech"
        };

        let candidates = [
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.join(exe_name))),
            Some(models_dir.join(exe_name)),
        ];

        let sidecar_path = candidates
            .into_iter()
            .flatten()
            .find(|p| p.is_file());

        Self {
            sidecar_path,
            models_dir,
        }
    }

    pub fn sidecar_available(&self) -> bool {
        self.sidecar_path.as_ref().map(|p| p.is_file()).unwrap_or(false)
    }

    /// Apply local wake-word filtering BEFORE any command execution or cloud escalation.
    pub fn gate_transcript(raw_text: &str, require_wake_word: bool) -> SpeechTranscript {
        let (matched, rest) = strip_wake_word(raw_text);
        let command_text = if require_wake_word {
            if matched && !rest.is_empty() {
                Some(rest)
            } else {
                None
            }
        } else if !rest.is_empty() {
            Some(rest)
        } else {
            None
        };

        SpeechTranscript {
            raw_text: raw_text.trim().to_string(),
            wake_word_matched: matched,
            command_text,
        }
    }

    /// Invoke local sidecar to transcribe a 16kHz WAV file offline.
    pub fn transcribe_wav(
        &self,
        wav_path: &Path,
        model_filename: &str,
        require_wake_word: bool,
        cancel: &CancelToken,
    ) -> Result<SpeechTranscript, SpeechError> {
        if cancel.is_cancelled() {
            return Err(SpeechError::Cancelled);
        }
        let sidecar = self
            .sidecar_path
            .as_ref()
            .ok_or(SpeechError::SidecarMissing)?;
        let model_path = self.models_dir.join(model_filename);

        let output = Command::new(sidecar)
            .arg("--model")
            .arg(&model_path)
            .arg("--wav")
            .arg(wav_path)
            .output()
            .map_err(|e| SpeechError::ProcessFailed(e.to_string()))?;

        if cancel.is_cancelled() {
            return Err(SpeechError::Cancelled);
        }
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr).to_string();
            return Err(SpeechError::ProcessFailed(err));
        }

        let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Ok(Self::gate_transcript(&text, require_wake_word))
    }
}


/// Encode 16 kHz mono f32 PCM (-1.0..=1.0) as a 16-bit PCM WAV byte buffer.
pub fn encode_wav_16k_mono(samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&16_000u32.to_le_bytes());
    out.extend_from_slice(&(16_000u32 * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        let v = (s.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::EmergencyStop;
    use tempfile::tempdir;

    #[test]
    fn verifies_sha256_and_cleans_up_part_on_mismatch() {
        let dir = tempdir().unwrap();
        let mgr = ModelManager::new(dir.path());
        let stop = EmergencyStop::new();
        let token = stop.token();

        let payload = b"rainydive-mn-whisper-weights-v2";
        let mut hasher = Sha256::new();
        hasher.update(payload);
        let good_hash = hex_encode(&hasher.finalize());

        // Valid install
        let installed = mgr
            .install_model_from_reader(
                "whisper_mn",
                "rainy-mn.bin",
                &payload[..],
                Some(payload.len() as u64),
                &good_hash,
                &token,
                |_| {},
            )
            .unwrap();
        assert!(installed.exists());
        assert!(verify_sha256(&installed, &good_hash).unwrap());

        let models = mgr.list_models();
        let whisper = models.iter().find(|m| m.id == "whisper_mn").unwrap();
        assert!(whisper.installed);
        assert_eq!(whisper.size_bytes, payload.len() as u64);

        // Hash mismatch must fail AND remove .part file
        let err = mgr
            .install_model_from_reader(
                "moonshine_mn",
                "moonshine-mn.onnx",
                &payload[..],
                Some(payload.len() as u64),
                "0000000000000000000000000000000000000000000000000000000000000000",
                &token,
                |_| {},
            )
            .unwrap_err();
        assert!(matches!(err, SpeechError::HashMismatch { .. }));
        assert!(!dir.path().join("moonshine-mn.onnx.part").exists());
        assert!(!dir.path().join("moonshine-mn.onnx").exists());
    }

    #[test]
    fn gates_wake_word_locally_before_dispatch() {
        let gated = OfflineSpeechRunner::gate_transcript("Рэйни, Excel нэгтгэ", true);
        assert!(gated.wake_word_matched);
        assert_eq!(gated.command_text.as_deref(), Some("excel нэгтгэ"));

        let ignored = OfflineSpeechRunner::gate_transcript("Excel нэгтгэ", true);
        assert!(!ignored.wake_word_matched);
        assert_eq!(ignored.command_text, None);
    }

    #[test]
    fn encodes_16k_mono_wav_header() {
        let wav = encode_wav_16k_mono(&[0.0, 0.5, -1.0, 2.0]);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(wav.len(), 44 + 8);
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 16_000);
        assert_eq!(i16::from_le_bytes(wav[48..50].try_into().unwrap()), -i16::MAX);
        assert_eq!(i16::from_le_bytes(wav[50..52].try_into().unwrap()), i16::MAX);
    }
}
