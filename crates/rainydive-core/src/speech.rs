use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::agent::CancelToken;
use crate::intent::strip_wake_word;
use crate::moonshine::{
    moonshine_pack_complete, moonshine_pack_size_bytes, resolve_moonshine_pack_dir,
    MOONSHINE_DIR_NAME, MOONSHINE_MODEL_ID, MOONSHINE_TOKENIZER_FILE, MOONSHINE_TOKENIZER_SHA256,
    MOONSHINE_TOKENIZER_URL,
};
use crate::personal::OfflineSpeechModel;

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
    #[error("Яриа таних хугацаа хэтэрлээ ({0} сек)")]
    Timeout(u64),
    #[error("Татах хаяг тохируулагдаагүй байна")]
    NoDownloadUrl,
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

/// Catalog id of the #1 bundled Mongolian fine-tuned Whisper model (Blgn94/whisper-small-mn-v3 Q5_0).
pub const DEFAULT_MODEL_ID: &str = "whisper-mn-finetuned";
/// Catalog id of the optional multilingual Whisper Large-v3 Turbo model (ggml-large-v3-turbo-q5_0.bin).
pub const TURBO_MODEL_ID: &str = "whisper-large-v3-turbo-mn";
/// Catalog id of the medium multilingual Whisper model (ggml-small.bin).
pub const SMALL_MODEL_ID: &str = "whisper-small-mn";
/// Catalog id of the lightweight fallback Whisper model (ggml-tiny.bin).
pub const FAST_MODEL_ID: &str = "whisper-tiny-mn";
/// Catalog id of the optional custom fine-tuned Mongolian model (rainy-mn.bin).
pub const CUSTOM_MODEL_ID: &str = "rainy-mn-custom";
/// Catalog id of the optional Moonshine Mongolian ONNX pack.
pub const MOONSHINE_CATALOG_ID: &str = MOONSHINE_MODEL_ID;
/// Optional env var holding a download URL for the custom rainy-mn.bin model.
pub const CUSTOM_MODEL_URL_ENV: &str = "RAINYDIVE_CUSTOM_MODEL_URL";
/// Env var that overrides the whisper.cpp sidecar binary location.
pub const SPEECH_BIN_ENV: &str = "RAINYDIVE_SPEECH_BIN";
/// Silero VAD ONNX filename (16 kHz mono).
pub const SILERO_VAD_FILE: &str = "silero_vad.onnx";
pub const SILERO_VAD_URL: &str =
    "https://github.com/snakers4/silero-vad/raw/master/src/silero_vad/data/silero_vad.onnx";
pub const SILERO_VAD_SHA256: &str =
    "f6f4407b41e05e277e7f5cfd9b9ae957b1dfe763c6076a934734c0b448e09b31";

struct CatalogDef {
    id: &'static str,
    name_mn: &'static str,
    filename: &'static str,
    expected_sha256: &'static str,
    download_url: &'static str,
    experimental: bool,
    note_mn: &'static str,
}

/// Verified official ggerganov/whisper.cpp GGML models on Hugging Face.
/// SHA-256 values are the LFS object ids reported by the Hugging Face API and were
/// confirmed by downloading each file and hashing it.
fn catalog_defs() -> Vec<CatalogDef> {
    vec![
        CatalogDef {
            id: DEFAULT_MODEL_ID,
            name_mn: "Whisper Монгол · Тусгай сургалттай (Зөвлөмж · Бэлэн)",
            filename: "ggml-whisper-small-mn-q5_0.bin",
            expected_sha256: "",
            download_url: "",
            experimental: false,
            note_mn: "Монгол хэлэнд тусгайлан сургасан Blgn94/whisper-small-mn-v3 (Q5_0) · ~167 MB · суулгагчтай хамт бэлэн орсон",
        },
        CatalogDef {
            id: TURBO_MODEL_ID,
            name_mn: "Whisper Large-v3 Turbo · Олон хэл",
            filename: "ggml-large-v3-turbo-q5_0.bin",
            expected_sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
            download_url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin",
            experimental: false,
            note_mn: "Том олон хэлний Whisper Large-v3 Turbo (Q5_0) · ~574 MB · англи/монгол холимог ярианд тохиромжтой",
        },
        CatalogDef {
            id: SMALL_MODEL_ID,
            name_mn: "Whisper Small · Дунд",
            filename: "ggml-small.bin",
            expected_sha256: "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b",
            download_url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin",
            experimental: false,
            note_mn: "Дунд хэмжээний Whisper Small · ~488 MB · тэнцвэртэй хурд",
        },
        CatalogDef {
            id: FAST_MODEL_ID,
            name_mn: "Whisper Tiny · Хурдан",
            filename: "ggml-tiny.bin",
            expected_sha256: "be07e048e1e599ad46341c8d2a135645097a538221678b7acdd1b1919c6e1b21",
            download_url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.bin",
            experimental: false,
            note_mn: "Хөнгөн хурдан хувилбар · ~78 MB · нарийвчлал бага зэрэг буурна",
        },
        CatalogDef {
            id: CUSTOM_MODEL_ID,
            name_mn: "Rainy MN (Тусгай монгол загвар)",
            filename: "rainy-mn.bin",
            expected_sha256: "",
            download_url: "",
            experimental: true,
            note_mn: "Сонголтоор: models хавтас руу rainy-mn.bin хуулах эсвэл тусгай URL-аас татах",
        },
        CatalogDef {
            id: MOONSHINE_MODEL_ID,
            name_mn: "Moonshine MN · ONNX (Сонголт)",
            filename: "moonshine-mn/enc.int8.onnx",
            expected_sha256: "",
            download_url: MOONSHINE_TOKENIZER_URL,
            experimental: true,
            note_mn: "orgilj/moonshine-mn · 48.7M · int8 ONNX encoder/decoder + mn_bpe.model · Whisper.cpp ашиглахгүй",
        },
    ]
}

/// Which offline engine should run for the current settings + installed files.
#[derive(Debug, Clone)]
pub enum OfflineEngineChoice {
    Whisper { model: ModelInfo },
    Moonshine { pack_dir: PathBuf },
    Unavailable { reason_mn: String },
}

/// Manages offline Mongolian ASR models (Whisper MN default, Moonshine MN experimental).
/// Discover bundled read-only model directories shipped alongside the executable.
pub fn bundled_models_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(env_dir) = std::env::var("RAINYDIVE_BUNDLED_MODELS_DIR") {
        let p = PathBuf::from(env_dir.trim());
        if !p.as_os_str().is_empty() && p.is_dir() {
            dirs.push(p);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            for candidate in [
                exe_dir.join("models"),
                exe_dir.join("resources").join("models"),
                exe_dir.join("..").join("resources").join("models"),
            ] {
                if candidate.is_dir() && !dirs.contains(&candidate) {
                    dirs.push(candidate);
                }
            }
        }
    }
    dirs
}

#[derive(Debug, Clone)]
pub struct ModelManager {
    models_dir: PathBuf,
    bundled_dirs: Vec<PathBuf>,
}

impl ModelManager {
    pub fn new(models_dir: impl Into<PathBuf>) -> Self {
        Self {
            models_dir: models_dir.into(),
            bundled_dirs: bundled_models_dirs(),
        }
    }

    pub fn with_bundled_dirs(models_dir: impl Into<PathBuf>, bundled_dirs: Vec<PathBuf>) -> Self {
        Self {
            models_dir: models_dir.into(),
            bundled_dirs,
        }
    }

    pub fn bundled_dirs(&self) -> &[PathBuf] {
        &self.bundled_dirs
    }

    /// Resolve a model filename across the user's models_dir first, then bundled dirs.
    pub fn resolve_model_path(&self, filename: &str) -> Option<PathBuf> {
        let direct = PathBuf::from(filename);
        if direct.is_absolute() && direct.is_file() {
            return Some(direct);
        }
        let user_path = self.models_dir.join(filename);
        if fs::metadata(&user_path)
            .map(|m| m.is_file() && m.len() > 0)
            .unwrap_or(false)
        {
            return Some(user_path);
        }
        for dir in &self.bundled_dirs {
            let p = dir.join(filename);
            if fs::metadata(&p)
                .map(|m| m.is_file() && m.len() > 0)
                .unwrap_or(false)
            {
                return Some(p);
            }
        }
        None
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
        catalog_defs()
            .into_iter()
            .map(|def| {
                if def.id == MOONSHINE_MODEL_ID {
                    return self.moonshine_model_info(def);
                }
                let resolved = self.resolve_model_path(def.filename);
                let path = resolved.unwrap_or_else(|| self.models_dir.join(def.filename));
                let meta = fs::metadata(&path).ok();
                let download_url = if def.id == CUSTOM_MODEL_ID {
                    std::env::var(CUSTOM_MODEL_URL_ENV)
                        .ok()
                        .map(|u| u.trim().to_string())
                        .filter(|u| u.starts_with("https://") || u.starts_with("http://"))
                        .unwrap_or_default()
                } else {
                    def.download_url.to_string()
                };
                ModelInfo {
                    id: def.id.to_string(),
                    name_mn: def.name_mn.to_string(),
                    filename: def.filename.to_string(),
                    installed: meta
                        .as_ref()
                        .map(|m| m.is_file() && m.len() > 0)
                        .unwrap_or(false),
                    size_bytes: meta.map(|m| m.len()).unwrap_or(0),
                    expected_sha256: def.expected_sha256.to_string(),
                    download_url,
                    experimental: def.experimental,
                    note_mn: def.note_mn.to_string(),
                    path: path.display().to_string(),
                }
            })
            .collect()
    }

    fn moonshine_model_info(&self, def: CatalogDef) -> ModelInfo {
        let pack = resolve_moonshine_pack_dir(&self.models_dir, &self.bundled_dirs);
        let path = pack
            .clone()
            .unwrap_or_else(|| self.models_dir.join(MOONSHINE_DIR_NAME));
        let installed = pack
            .as_ref()
            .map(|p| moonshine_pack_complete(p))
            .unwrap_or(false);
        ModelInfo {
            id: def.id.to_string(),
            name_mn: def.name_mn.to_string(),
            filename: def.filename.to_string(),
            installed,
            size_bytes: pack
                .as_ref()
                .map(|p| moonshine_pack_size_bytes(p))
                .unwrap_or(0),
            expected_sha256: MOONSHINE_TOKENIZER_SHA256.to_string(),
            download_url: def.download_url.to_string(),
            experimental: def.experimental,
            note_mn: def.note_mn.to_string(),
            path: path.display().to_string(),
        }
    }

    pub fn moonshine_pack_dir(&self) -> Option<PathBuf> {
        resolve_moonshine_pack_dir(&self.models_dir, &self.bundled_dirs)
    }

    pub fn resolve_silero_vad_path(&self) -> Option<PathBuf> {
        self.resolve_model_path(SILERO_VAD_FILE)
    }

    /// Pick the GGML model the offline Whisper engine should use.
    ///
    /// Preference: an explicitly requested catalog id (when installed) -> the custom
    /// fine-tuned rainy-mn.bin -> bundled Mongolian Whisper -> other GGML fallbacks.
    /// Moonshine is never returned here because it is not a whisper.cpp GGML file.
    pub fn resolve_active_model(&self, preferred_id: Option<&str>) -> Option<ModelInfo> {
        let models = self.list_models();
        if let Some(id) = preferred_id.map(str::trim).filter(|s| !s.is_empty()) {
            if id != MOONSHINE_MODEL_ID {
                if let Some(m) = models.iter().find(|m| m.id == id && m.installed) {
                    return Some(m.clone());
                }
            }
        }
        for id in [
            CUSTOM_MODEL_ID,
            DEFAULT_MODEL_ID,
            TURBO_MODEL_ID,
            SMALL_MODEL_ID,
            FAST_MODEL_ID,
        ] {
            if let Some(m) = models.iter().find(|m| m.id == id && m.installed) {
                return Some(m.clone());
            }
        }
        None
    }

    /// Download the Moonshine tokenizer from Hugging Face into the user pack dir.
    /// Encoder/decoder ONNX files are produced by `scripts/export-moonshine-mn-onnx.py`
    /// and installed beside the tokenizer (release bundle or manual copy).
    pub fn install_moonshine_tokenizer<F>(
        &self,
        cancel: &CancelToken,
        on_progress: F,
    ) -> Result<PathBuf, SpeechError>
    where
        F: FnMut(DownloadProgress),
    {
        let pack_dir = self.models_dir.join(MOONSHINE_DIR_NAME);
        fs::create_dir_all(&pack_dir)?;
        if cancel.is_cancelled() {
            return Err(SpeechError::Cancelled);
        }
        let resp = ureq::get(MOONSHINE_TOKENIZER_URL)
            .call()
            .map_err(|e| SpeechError::Download(e.to_string()))?;
        let total = resp
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok());
        let reader = resp.into_body().into_reader();
        let nested = ModelManager::with_bundled_dirs(&pack_dir, Vec::new());
        nested.install_model_from_reader(
            MOONSHINE_MODEL_ID,
            MOONSHINE_TOKENIZER_FILE,
            reader,
            total,
            MOONSHINE_TOKENIZER_SHA256,
            cancel,
            on_progress,
        )
    }

    pub fn install_silero_vad<F>(
        &self,
        cancel: &CancelToken,
        on_progress: F,
    ) -> Result<PathBuf, SpeechError>
    where
        F: FnMut(DownloadProgress),
    {
        self.install_model_from_url(
            "silero-vad",
            SILERO_VAD_FILE,
            SILERO_VAD_URL,
            SILERO_VAD_SHA256,
            cancel,
            on_progress,
        )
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
        if url.trim().is_empty() {
            return Err(SpeechError::NoDownloadUrl);
        }
        // ureq follows HTTP redirects by default (Hugging Face resolve URLs redirect
        // to the CDN), and the streamed body is SHA-256 verified before the atomic rename.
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

/// Default hard timeout for one offline transcription.
pub const TRANSCRIBE_TIMEOUT: Duration = Duration::from_secs(45);

/// Where a discovered whisper.cpp binary came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinarySource {
    Env,
    NextToExe,
    BinSubfolder,
    UserBin,
    Path,
}

impl BinarySource {
    pub fn kind(self) -> &'static str {
        match self {
            BinarySource::Env => "env",
            BinarySource::NextToExe => "bundled",
            BinarySource::BinSubfolder => "bundled-bin",
            BinarySource::UserBin => "user-bin",
            BinarySource::Path => "path",
        }
    }
}

#[derive(Debug, Clone)]
pub struct DiscoveredBinary {
    pub path: PathBuf,
    pub source: BinarySource,
}

/// Diagnostics for the offline Whisper engine shown in Settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeechEngineStatus {
    pub ready: bool,
    pub binary_path: Option<String>,
    pub binary_kind: String,
    pub model_ready: bool,
    pub active_model_id: String,
    pub active_model_path: Option<String>,
    pub hint_mn: String,
}

fn binary_names() -> &'static [&'static str] {
    if cfg!(windows) {
        &[
            "rainydive-speech.exe",
            "whisper-cli.exe",
            "rainydive-speech",
            "whisper-cli",
        ]
    } else {
        &[
            "rainydive-speech",
            "whisper-cli",
            "rainydive-speech.exe",
            "whisper-cli.exe",
        ]
    }
}

fn first_existing(dir: &Path, names: &[&str]) -> Option<PathBuf> {
    names.iter().map(|n| dir.join(n)).find(|p| p.is_file())
}

/// Per-user binary folder: %LOCALAPPDATA%\RainyStudio\Rainydive\bin (Windows)
/// or ~/.local/share/rainydive/bin (Linux/macOS).
pub fn user_bin_dir() -> PathBuf {
    #[cfg(windows)]
    {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("RainyStudio")
            .join("Rainydive")
            .join("bin")
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
            .unwrap_or_else(std::env::temp_dir)
            .join("rainydive")
            .join("bin")
    }
}

/// Discover a real whisper.cpp binary in priority order:
/// 1. RAINYDIVE_SPEECH_BIN, 2. next to the current executable, 3. bin/ next to it,
/// 4. the per-user bin folder, 5. the system PATH.
pub fn discover_speech_binary() -> Option<DiscoveredBinary> {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    let env_bin = std::env::var_os(SPEECH_BIN_ENV).map(PathBuf::from);
    let path_var = std::env::var_os("PATH");
    discover_speech_binary_in(
        env_bin.as_deref(),
        exe_dir.as_deref(),
        &user_bin_dir(),
        path_var.as_deref(),
    )
}

/// Testable core of discover_speech_binary.
pub fn discover_speech_binary_in(
    env_bin: Option<&Path>,
    exe_dir: Option<&Path>,
    user_bin: &Path,
    path_var: Option<&std::ffi::OsStr>,
) -> Option<DiscoveredBinary> {
    if let Some(p) = env_bin {
        if p.is_file() {
            return Some(DiscoveredBinary {
                path: p.to_path_buf(),
                source: BinarySource::Env,
            });
        }
    }
    let names = binary_names();
    if let Some(dir) = exe_dir {
        if let Some(p) = first_existing(dir, names) {
            return Some(DiscoveredBinary {
                path: p,
                source: BinarySource::NextToExe,
            });
        }
        if let Some(p) = first_existing(&dir.join("bin"), names) {
            return Some(DiscoveredBinary {
                path: p,
                source: BinarySource::BinSubfolder,
            });
        }
    }
    if let Some(p) = first_existing(user_bin, names) {
        return Some(DiscoveredBinary {
            path: p,
            source: BinarySource::UserBin,
        });
    }
    if let Some(paths) = path_var {
        for dir in std::env::split_paths(paths) {
            if dir.as_os_str().is_empty() {
                continue;
            }
            if let Some(p) = first_existing(&dir, names) {
                return Some(DiscoveredBinary {
                    path: p,
                    source: BinarySource::Path,
                });
            }
        }
    }
    None
}

/// Thread count passed to whisper-cli (-t), clamped to 1..=8.
pub fn default_threads() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(1, 8)
}

/// Build real whisper-cli arguments for Mongolian transcription.
/// Default Mongolian command vocabulary prompt passed to whisper.cpp and Cloud Whisper APIs
/// to boost recognition accuracy for Mongolian Cyrillic and Rainydive commands.
pub const MONGOLIAN_WHISPER_PROMPT: &str = "Рэйни, тооны машин нээ, тэмдэглэл нээ, дуу чангал, дуу багасга, цонх зүүн наа, цонх баруун наа, файл хайх, сайн байна уу";

/// Build real whisper-cli arguments for Mongolian transcription.
/// NOTE: We deliberately do NOT pass Cyrillic `--prompt` via CLI argv because Windows
/// `whisper-cli.exe` uses ANSI `main(int argc, char** argv)`, which corrupts Cyrillic
/// arguments into literal `?????` and poisons Whisper's decoder.
pub fn whisper_cli_args(model_path: &Path, wav_path: &Path, threads: usize) -> Vec<OsString> {
    vec![
        OsString::from("-m"),
        model_path.as_os_str().to_os_string(),
        OsString::from("-f"),
        wav_path.as_os_str().to_os_string(),
        OsString::from("-l"),
        OsString::from("mn"),
        OsString::from("--no-timestamps"),
        OsString::from("-t"),
        OsString::from(threads.clamp(1, 8).to_string()),
    ]
}

/// Build whisper-cli arguments that also write guaranteed UTF-8 output to `<out_prefix>.txt`
/// via `-otxt -of <out_prefix>` (avoids Windows console/CRT ANSI codepage corruption on stdout).
pub fn whisper_cli_args_with_output(
    model_path: &Path,
    wav_path: &Path,
    out_prefix: &Path,
    threads: usize,
) -> Vec<OsString> {
    let mut args = whisper_cli_args(model_path, wav_path, threads);
    args.push(OsString::from("-otxt"));
    args.push(OsString::from("-of"));
    args.push(out_prefix.as_os_str().to_os_string());
    args
}

/// Build a multipart/form-data payload for OpenAI-compatible Whisper transcription endpoints
/// (Groq Whisper Large-v3 Turbo and OpenAI Whisper-1).
pub fn build_whisper_multipart(wav_bytes: &[u8], model: &str, boundary: &str) -> Vec<u8> {
    let mut body = Vec::with_capacity(wav_bytes.len() + 1024);
    let push_field = |buf: &mut Vec<u8>, name: &str, value: &str| {
        buf.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        buf.extend_from_slice(
            format!("Content-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n")
                .as_bytes(),
        );
    };
    push_field(&mut body, "model", model);
    push_field(&mut body, "language", "mn");
    push_field(&mut body, "prompt", MONGOLIAN_WHISPER_PROMPT);
    push_field(&mut body, "response_format", "json");

    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        b"Content-Disposition: form-data; name=\"file\"; filename=\"speech.wav\"\r\nContent-Type: audio/wav\r\n\r\n",
    );
    body.extend_from_slice(wav_bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

/// Transcribe a 16kHz mono WAV recording via Cloud Whisper API (Groq or OpenAI).
pub fn transcribe_wav_cloud(
    wav_bytes: &[u8],
    provider: &str,
    api_key: &str,
) -> Result<String, SpeechError> {
    let key = api_key.trim();
    if key.is_empty() {
        return Err(SpeechError::ProcessFailed(
            "Cloud STT API түлхүүр хоосон байна".into(),
        ));
    }
    let (url, model) = match provider {
        "openai" => (
            "https://api.openai.com/openai/v1/audio/transcriptions",
            "whisper-1",
        ),
        _ => (
            "https://api.groq.com/openai/v1/audio/transcriptions",
            "whisper-large-v3-turbo",
        ),
    };
    // OpenAI endpoint is /v1/audio/transcriptions (no /openai prefix)
    let url = if provider == "openai" {
        "https://api.openai.com/v1/audio/transcriptions"
    } else {
        url
    };
    let boundary = format!("----RainydiveBoundary{}", uuid::Uuid::new_v4().simple());
    let body = build_whisper_multipart(wav_bytes, model, &boundary);
    let content_type = format!("multipart/form-data; boundary={boundary}");

    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .into();

    let mut resp = agent
        .post(url)
        .header("Authorization", &format!("Bearer {key}"))
        .header("Content-Type", &content_type)
        .send(body)
        .map_err(|e| SpeechError::ProcessFailed(format!("Cloud STT хүсэлт амжилтгүй: {e}")))?;

    let json: serde_json::Value = resp
        .body_mut()
        .read_json()
        .map_err(|e| SpeechError::ProcessFailed(format!("Cloud STT хариу уншиж чадсангүй: {e}")))?;

    let text = json
        .get("text")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    Ok(clean_whisper_output(&text))
}

fn is_timestamp_tag(inner: &str) -> bool {
    // e.g. "00:00:00.000 --> 00:00:02.000"
    let Some((a, b)) = inner.split_once("-->") else {
        return false;
    };
    let ok = |t: &str| {
        let t = t.trim();
        !t.is_empty()
            && t.chars()
                .all(|c| c.is_ascii_digit() || c == ':' || c == '.' || c == ',')
    };
    ok(a) && ok(b)
}

const NOISE_MARKERS: &[&str] = &[
    "[blank_audio]",
    "(blank audio)",
    "[blank audio]",
    "[silence]",
    "(silence)",
    "(music)",
    "[music]",
    "[музыка]",
    "(музыка)",
    "[дуу чимээ]",
    "(дуу чимээ)",
    "[чимээ]",
    "[inaudible]",
    "(inaudible)",
    "[somber]",
    "(somber)",
];

/// Clean raw whisper-cli output: strip timestamp prefixes, drop hallucination /
/// silence markers, collapse whitespace and trim. Mongolian Cyrillic is preserved.
pub fn clean_whisper_output(raw: &str) -> String {
    let mut pieces: Vec<String> = Vec::new();
    for line in raw.lines() {
        let mut line = line.trim().to_string();
        // Drop whisper.cpp log lines that occasionally leak to stdout.
        if line.starts_with("whisper_") || line.starts_with("ggml_") || line.starts_with("main:") {
            continue;
        }
        // Strip leading [..] timestamp tags.
        while line.starts_with('[') {
            let Some(close) = line.find(']') else { break };
            if is_timestamp_tag(&line[1..close]) {
                line = line[close + 1..].trim_start().to_string();
            } else {
                break;
            }
        }
        for marker in NOISE_MARKERS {
            line = remove_ci(&line, marker);
        }
        let collapsed = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if !collapsed.is_empty() {
            pieces.push(collapsed);
        }
    }
    pieces
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn remove_ci(text: &str, marker_lower: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    loop {
        let lower = rest.to_lowercase();
        let Some(pos) = lower.find(marker_lower) else {
            out.push_str(rest);
            break;
        };
        // Lowercasing can change byte lengths, so map via character counts.
        let prefix_chars = lower[..pos].chars().count();
        let marker_chars = marker_lower.chars().count();
        let byte_start = rest
            .char_indices()
            .nth(prefix_chars)
            .map(|(i, _)| i)
            .unwrap_or(rest.len());
        let byte_end = rest
            .char_indices()
            .nth(prefix_chars + marker_chars)
            .map(|(i, _)| i)
            .unwrap_or(rest.len());
        out.push_str(&rest[..byte_start]);
        out.push(' ');
        rest = &rest[byte_end..];
    }
    out
}

/// Resolve Whisper vs Moonshine for the selected offline speech model.
pub fn resolve_offline_engine_choice(
    models: &ModelManager,
    selected: &OfflineSpeechModel,
) -> OfflineEngineChoice {
    match selected {
        OfflineSpeechModel::MoonshineMnExperimental => {
            if let Some(pack_dir) = models.moonshine_pack_dir() {
                OfflineEngineChoice::Moonshine { pack_dir }
            } else if let Some(model) = models.resolve_active_model(None) {
                OfflineEngineChoice::Whisper { model }
            } else {
                OfflineEngineChoice::Unavailable {
                    reason_mn: "Moonshine MN загвар (enc.int8.onnx, dec.int8.onnx, mn_bpe.model) олдсонгүй. scripts/export-moonshine-mn-onnx.py ажиллуулж models/moonshine-mn хавтас руу хуулна уу.".to_string(),
                }
            }
        }
        OfflineSpeechModel::WhisperMn => match models.resolve_active_model(None) {
            Some(model) => OfflineEngineChoice::Whisper { model },
            None => OfflineEngineChoice::Unavailable {
                reason_mn: "Офлайн монгол Whisper загвар суугаагүй байна. Тохиргооноос 1 товшилтоор татна уу.".to_string(),
            },
        },
    }
}

/// Diagnose whether the offline Whisper engine and a Mongolian GGML model are ready.
pub fn detect_engine_status(
    models: &ModelManager,
    active_model_id: Option<&str>,
) -> SpeechEngineStatus {
    let binary = discover_speech_binary();
    detect_engine_status_with(models, active_model_id, binary)
}

/// Testable core of detect_engine_status with an explicit binary discovery result.
pub fn detect_engine_status_with(
    models: &ModelManager,
    active_model_id: Option<&str>,
    binary: Option<DiscoveredBinary>,
) -> SpeechEngineStatus {
    let active = models.resolve_active_model(active_model_id);
    let model_ready = active.is_some();
    let (active_model_id, active_model_path) = match &active {
        Some(m) => (m.id.clone(), Some(m.path.clone())),
        None => (
            active_model_id
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(DEFAULT_MODEL_ID)
                .to_string(),
            None,
        ),
    };
    let ready = binary.is_some() && model_ready;
    let hint_mn = match (binary.is_some(), model_ready) {
        (true, true) => {
            let name = active
                .as_ref()
                .map(|m| m.filename.clone())
                .unwrap_or_default();
            format!("Офлайн Whisper бэлэн · {}", name)
        }
        (false, true) => "Whisper хөдөлгүүр (rainydive-speech) олдсонгүй".to_string(),
        (true, false) => "Монгол загвар татагдаагүй байна".to_string(),
        (false, false) => {
            "Whisper хөдөлгүүр (rainydive-speech) олдсонгүй · Монгол загвар татагдаагүй байна"
                .to_string()
        }
    };
    SpeechEngineStatus {
        ready,
        binary_kind: binary
            .as_ref()
            .map(|b| b.source.kind().to_string())
            .unwrap_or_else(|| "missing".to_string()),
        binary_path: binary.map(|b| b.path.display().to_string()),
        model_ready,
        active_model_id,
        active_model_path,
        hint_mn,
    }
}

fn hide_console(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

fn read_pipe<R: std::io::Read + Send + 'static>(
    pipe: Option<R>,
) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut p) = pipe {
            let _ = p.read_to_end(&mut buf);
        }
        buf
    })
}

/// Runs the local whisper.cpp sidecar (rainydive-speech / whisper-cli) with a strict
/// timeout and CancelToken polling that kills the child process immediately, then
/// applies local «Рэйни» wake-word pre-gating before any command or cloud call.
#[derive(Debug, Clone)]
pub struct OfflineSpeechRunner {
    binary: Option<DiscoveredBinary>,
    models_dir: PathBuf,
    timeout: Duration,
}

impl OfflineSpeechRunner {
    pub fn discover(models_dir: impl Into<PathBuf>) -> Self {
        Self {
            binary: discover_speech_binary(),
            models_dir: models_dir.into(),
            timeout: TRANSCRIBE_TIMEOUT,
        }
    }

    pub fn with_binary(models_dir: impl Into<PathBuf>, binary: Option<DiscoveredBinary>) -> Self {
        Self {
            binary,
            models_dir: models_dir.into(),
            timeout: TRANSCRIBE_TIMEOUT,
        }
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn sidecar_available(&self) -> bool {
        self.binary
            .as_ref()
            .map(|b| b.path.is_file())
            .unwrap_or(false)
    }

    pub fn sidecar_path(&self) -> Option<&Path> {
        self.binary.as_ref().map(|b| b.path.as_path())
    }

    pub fn models_dir(&self) -> &Path {
        &self.models_dir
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

    /// Run the binary with --help to confirm it actually starts (DLLs present etc.).
    pub fn probe(&self, cancel: &CancelToken) -> Result<String, SpeechError> {
        let bin = self.binary.as_ref().ok_or(SpeechError::SidecarMissing)?;
        let mut cmd = Command::new(&bin.path);
        cmd.arg("--help");
        let (ok, stdout, stderr) = run_child(cmd, Duration::from_secs(15), cancel)?;
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&stdout),
            String::from_utf8_lossy(&stderr)
        );
        let lower = text.to_lowercase();
        if !ok && !lower.contains("usage") {
            return Err(SpeechError::ProcessFailed(
                text.trim().chars().take(300).collect(),
            ));
        }
        let version = text
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("whisper-cli")
            .chars()
            .take(120)
            .collect::<String>();
        Ok(version)
    }

    /// Invoke whisper-cli to transcribe a 16kHz WAV file offline in Mongolian.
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
        let bin = self.binary.as_ref().ok_or(SpeechError::SidecarMissing)?;
        let mgr = ModelManager::new(&self.models_dir);
        let model_path = mgr.resolve_model_path(model_filename).ok_or_else(|| {
            SpeechError::ProcessFailed(format!("Монгол загвар ({}) олдсонгүй", model_filename))
        })?;

        let out_prefix = std::env::temp_dir().join(format!(
            "rainydive-out-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let out_txt = PathBuf::from(format!("{}.txt", out_prefix.display()));

        let mut cmd = Command::new(&bin.path);
        cmd.args(whisper_cli_args_with_output(
            &model_path,
            wav_path,
            &out_prefix,
            default_threads(),
        ));
        if let Some(dir) = bin.path.parent() {
            cmd.current_dir(dir);
        }
        let (ok, stdout, stderr) = run_child(cmd, self.timeout, cancel)?;
        let file_text = fs::read_to_string(&out_txt).ok();
        let _ = fs::remove_file(&out_txt);

        if !ok {
            let err = String::from_utf8_lossy(&stderr).trim().to_string();
            return Err(SpeechError::ProcessFailed(err.chars().take(300).collect()));
        }

        let raw = file_text.unwrap_or_else(|| String::from_utf8_lossy(&stdout).into_owned());
        let text = clean_whisper_output(&raw);
        Ok(Self::gate_transcript(&text, require_wake_word))
    }
}

/// Spawn a child process, draining stdout/stderr on threads, and poll for exit while
/// honouring the timeout and CancelToken (both kill the child immediately).
fn run_child(
    mut cmd: Command,
    timeout: Duration,
    cancel: &CancelToken,
) -> Result<(bool, Vec<u8>, Vec<u8>), SpeechError> {
    hide_console(&mut cmd);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| SpeechError::ProcessFailed(e.to_string()))?;
    let out_handle = read_pipe(child.stdout.take());
    let err_handle = read_pipe(child.stderr.take());
    let started = Instant::now();

    let status = loop {
        if cancel.is_cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(SpeechError::Cancelled);
        }
        if started.elapsed() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            return Err(SpeechError::Timeout(timeout.as_secs()));
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => std::thread::sleep(Duration::from_millis(40)),
            Err(e) => {
                let _ = child.kill();
                return Err(SpeechError::ProcessFailed(e.to_string()));
            }
        }
    };
    let stdout = out_handle.join().unwrap_or_default();
    let stderr = err_handle.join().unwrap_or_default();
    Ok((status.success(), stdout, stderr))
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
                "rainy-mn-custom",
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
        let whisper = models.iter().find(|m| m.id == "rainy-mn-custom").unwrap();
        assert!(whisper.installed);
        assert_eq!(whisper.size_bytes, payload.len() as u64);

        // Hash mismatch must fail AND remove .part file
        let err = mgr
            .install_model_from_reader(
                "whisper-tiny-mn",
                "ggml-tiny.bin",
                &payload[..],
                Some(payload.len() as u64),
                "0000000000000000000000000000000000000000000000000000000000000000",
                &token,
                |_| {},
            )
            .unwrap_err();
        assert!(matches!(err, SpeechError::HashMismatch { .. }));
        assert!(!dir.path().join("ggml-tiny.bin.part").exists());
        assert!(!dir.path().join("ggml-tiny.bin").exists());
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
        assert_eq!(
            i16::from_le_bytes(wav[48..50].try_into().unwrap()),
            -i16::MAX
        );
        assert_eq!(
            i16::from_le_bytes(wav[50..52].try_into().unwrap()),
            i16::MAX
        );
    }

    #[test]
    fn builds_whisper_cli_arguments_for_mongolian() {
        let args = whisper_cli_args_with_output(
            Path::new("/m/ggml-whisper-small-mn-q5_0.bin"),
            Path::new("/tmp/a.wav"),
            Path::new("/tmp/out_123"),
            4,
        );
        let args: Vec<String> = args
            .iter()
            .map(|a| a.to_string_lossy().to_string())
            .collect();
        assert!(args
            .windows(2)
            .any(|w| w == ["-m", "/m/ggml-whisper-small-mn-q5_0.bin"]));
        assert!(args.windows(2).any(|w| w == ["-f", "/tmp/a.wav"]));
        assert!(args.windows(2).any(|w| w == ["-l", "mn"]));
        assert!(args.contains(&"--no-timestamps".to_string()));
        assert!(args.contains(&"-otxt".to_string()));
        assert!(args.windows(2).any(|w| w == ["-of", "/tmp/out_123"]));
        // Never pass Cyrillic --prompt on CLI (Windows ANSI argv turns it into ?????)
        assert!(!args.contains(&"--prompt".to_string()));
        assert!(args.windows(2).any(|w| w == ["-t", "4"]));
        let joined = args.join(" ");
        assert!(joined.contains("-l mn"));
        assert!(joined.contains("--no-timestamps"));
        let clamped = whisper_cli_args(Path::new("m"), Path::new("w"), 64);
        assert_eq!(clamped.last().unwrap().to_string_lossy(), "8");
    }

    #[test]
    fn cleans_whisper_output_timestamps_and_markers() {
        let raw = "[00:00:00.000 --> 00:00:02.000]   Рэйни, Excel нэгтгэ\n[00:00:02.000 --> 00:00:03.500]  өнөөдөр\n";
        assert_eq!(clean_whisper_output(raw), "Рэйни, Excel нэгтгэ өнөөдөр");

        assert_eq!(clean_whisper_output("[BLANK_AUDIO]"), "");
        assert_eq!(clean_whisper_output(" (blank audio) \n"), "");
        assert_eq!(clean_whisper_output("[SILENCE]"), "");
        assert_eq!(clean_whisper_output("(music)"), "");
        assert_eq!(clean_whisper_output("[музыка]"), "");
        assert_eq!(clean_whisper_output("[дуу чимээ]"), "");
        assert_eq!(
            clean_whisper_output(
                "[00:00:00.000 --> 00:00:01.000] (Музыка) Сайн байна уу [Дуу чимээ]"
            ),
            "Сайн байна уу"
        );
        // Mongolian Cyrillic, punctuation and case are preserved; whitespace collapses.
        assert_eq!(
            clean_whisper_output("   Өнөөдөр    цаг   агаар   ямар   байна?  Үү, Өө!  "),
            "Өнөөдөр цаг агаар ямар байна? Үү, Өө!"
        );
        assert_eq!(
            clean_whisper_output("whisper_init_state: ok\nСайн уу"),
            "Сайн уу"
        );
    }

    #[test]
    fn discovers_binary_in_priority_order() {
        let root = tempdir().unwrap();
        let exe_dir = root.path().join("app");
        let user_bin = root.path().join("user-bin");
        let path_dir = root.path().join("path");
        for d in [&exe_dir, &exe_dir.join("bin"), &user_bin, &path_dir] {
            fs::create_dir_all(d).unwrap();
        }
        let path_var = std::env::join_paths([path_dir.clone()]).unwrap();
        let name = if cfg!(windows) {
            "whisper-cli.exe"
        } else {
            "whisper-cli"
        };

        assert!(
            discover_speech_binary_in(None, Some(&exe_dir), &user_bin, Some(&path_var)).is_none()
        );

        fs::write(path_dir.join(name), b"x").unwrap();
        let found =
            discover_speech_binary_in(None, Some(&exe_dir), &user_bin, Some(&path_var)).unwrap();
        assert_eq!(found.source, BinarySource::Path);

        fs::write(user_bin.join(name), b"x").unwrap();
        let found =
            discover_speech_binary_in(None, Some(&exe_dir), &user_bin, Some(&path_var)).unwrap();
        assert_eq!(found.source, BinarySource::UserBin);

        let bundled = if cfg!(windows) {
            "rainydive-speech.exe"
        } else {
            "rainydive-speech"
        };
        fs::write(exe_dir.join("bin").join(bundled), b"x").unwrap();
        let found =
            discover_speech_binary_in(None, Some(&exe_dir), &user_bin, Some(&path_var)).unwrap();
        assert_eq!(found.source, BinarySource::BinSubfolder);

        fs::write(exe_dir.join(bundled), b"x").unwrap();
        let found =
            discover_speech_binary_in(None, Some(&exe_dir), &user_bin, Some(&path_var)).unwrap();
        assert_eq!(found.source, BinarySource::NextToExe);

        let env_bin = root.path().join("custom-speech");
        fs::write(&env_bin, b"x").unwrap();
        let found =
            discover_speech_binary_in(Some(&env_bin), Some(&exe_dir), &user_bin, Some(&path_var))
                .unwrap();
        assert_eq!(found.source, BinarySource::Env);
        // A missing env override falls through to the next candidate.
        let missing = root.path().join("nope");
        let found =
            discover_speech_binary_in(Some(&missing), Some(&exe_dir), &user_bin, Some(&path_var))
                .unwrap();
        assert_eq!(found.source, BinarySource::NextToExe);
    }

    #[test]
    fn reports_engine_status_for_missing_binary_missing_model_and_ready() {
        let dir = tempdir().unwrap();
        let mgr = ModelManager::new(dir.path());
        let bin = DiscoveredBinary {
            path: dir.path().join("rainydive-speech"),
            source: BinarySource::BinSubfolder,
        };

        let none = detect_engine_status_with(&mgr, None, None);
        assert!(!none.ready);
        assert_eq!(none.binary_kind, "missing");
        assert_eq!(none.active_model_id, "whisper-mn-finetuned");
        assert!(none.hint_mn.contains("олдсонгүй"));

        let missing_binary = detect_engine_status_with(&mgr, None, None);
        assert!(!missing_binary.model_ready);

        fs::write(dir.path().join("ggml-small.bin"), b"ggml").unwrap();
        let no_engine = detect_engine_status_with(&mgr, None, None);
        assert!(!no_engine.ready);
        assert!(no_engine.model_ready);
        assert_eq!(
            no_engine.hint_mn,
            "Whisper хөдөлгүүр (rainydive-speech) олдсонгүй"
        );

        let empty_dir = tempdir().unwrap();
        let empty_mgr = ModelManager::new(empty_dir.path());
        let no_model = detect_engine_status_with(&empty_mgr, None, Some(bin.clone()));
        assert!(!no_model.ready);
        assert!(!no_model.model_ready);
        assert_eq!(no_model.hint_mn, "Монгол загвар татагдаагүй байна");

        let ready = detect_engine_status_with(&mgr, None, Some(bin.clone()));
        assert!(ready.ready);
        assert_eq!(ready.binary_kind, "bundled-bin");
        assert_eq!(ready.active_model_id, "whisper-small-mn");
        assert!(ready.hint_mn.starts_with("Офлайн Whisper бэлэн"));

        // Custom fine-tune takes priority when present.
        fs::write(dir.path().join("rainy-mn.bin"), b"ggml").unwrap();
        let custom = detect_engine_status_with(&mgr, None, Some(bin.clone()));
        assert_eq!(custom.active_model_id, "rainy-mn-custom");
        // Explicit preference wins when installed.
        let tiny_pref = detect_engine_status_with(&mgr, Some("whisper-tiny-mn"), Some(bin));
        assert_eq!(tiny_pref.active_model_id, "rainy-mn-custom");
        fs::write(dir.path().join("ggml-tiny.bin"), b"ggml").unwrap();
        let tiny_pref = detect_engine_status_with(
            &mgr,
            Some("whisper-tiny-mn"),
            Some(DiscoveredBinary {
                path: dir.path().join("x"),
                source: BinarySource::Path,
            }),
        );
        assert_eq!(tiny_pref.active_model_id, "whisper-tiny-mn");
    }

    #[test]
    fn catalog_has_verified_sha256_and_hugging_face_urls() {
        let dir = tempdir().unwrap();
        let models = ModelManager::new(dir.path()).list_models();
        let ids: Vec<&str> = models.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "whisper-mn-finetuned",
                "whisper-large-v3-turbo-mn",
                "whisper-small-mn",
                "whisper-tiny-mn",
                "rainy-mn-custom",
                "moonshine-mn"
            ]
        );
        for m in models.iter().filter(|m| {
            m.id != "rainy-mn-custom" && m.id != "whisper-mn-finetuned" && m.id != "moonshine-mn"
        }) {
            assert_eq!(m.expected_sha256.len(), 64, "{}", m.id);
            assert!(m
                .expected_sha256
                .chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
            assert!(m
                .download_url
                .starts_with("https://huggingface.co/ggerganov/whisper.cpp/resolve/main/"));
        }
        let small = models.iter().find(|m| m.id == "whisper-small-mn").unwrap();
        assert_eq!(small.filename, "ggml-small.bin");
        assert_eq!(
            small.expected_sha256,
            "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b"
        );
        let tiny = models.iter().find(|m| m.id == "whisper-tiny-mn").unwrap();
        assert_eq!(tiny.filename, "ggml-tiny.bin");
        assert_eq!(
            tiny.expected_sha256,
            "be07e048e1e599ad46341c8d2a135645097a538221678b7acdd1b1919c6e1b21"
        );
    }

    #[cfg(unix)]
    #[test]
    fn runs_fake_whisper_cli_and_kills_on_cancel_or_timeout() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempdir().unwrap();
        let script = dir.path().join("rainydive-speech");
        fs::write(
            &script,
            "#!/bin/sh\nif [ \"$1\" = \"--help\" ]; then echo 'usage: whisper-cli'; exit 0; fi\nfor a in \"$@\"; do if [ \"$a\" = \"sleep\" ]; then sleep 30; fi; done\ncase \"$*\" in *slow*) sleep 30;; esac\nprintf '[00:00:00.000 --> 00:00:02.000]  Рэйни, тооны машин нээ\\n'\n",
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(dir.path().join("ggml-small.bin"), b"ggml").unwrap();
        let wav = dir.path().join("a.wav");
        fs::write(&wav, encode_wav_16k_mono(&[0.0; 1600])).unwrap();
        let slow = dir.path().join("slow.wav");
        fs::write(&slow, b"slow").unwrap();

        let stop = EmergencyStop::new();
        let token = stop.token();
        let runner = OfflineSpeechRunner::with_binary(
            dir.path(),
            Some(DiscoveredBinary {
                path: script.clone(),
                source: BinarySource::Env,
            }),
        );
        assert!(runner.probe(&token).unwrap().contains("usage"));
        let t = runner
            .transcribe_wav(&wav, "ggml-small.bin", true, &token)
            .unwrap();
        assert_eq!(t.raw_text, "Рэйни, тооны машин нээ");
        assert!(t.wake_word_matched);
        assert_eq!(t.command_text.as_deref(), Some("тооны машин нээ"));

        let timed = runner.clone().with_timeout(Duration::from_millis(300));
        let started = Instant::now();
        let err = timed
            .transcribe_wav(&slow, "ggml-small.bin", false, &token)
            .unwrap_err();
        assert!(matches!(err, SpeechError::Timeout(_)));
        assert!(started.elapsed() < Duration::from_secs(5));

        let stop2 = EmergencyStop::new();
        let token2 = stop2.token();
        let canceller = stop2.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            canceller.trigger();
        });
        let started = Instant::now();
        let err = runner
            .transcribe_wav(&slow, "ggml-small.bin", false, &token2)
            .unwrap_err();
        assert!(matches!(err, SpeechError::Cancelled));
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn builds_cloud_whisper_multipart_with_mongolian_language() {
        let body = build_whisper_multipart(b"RIFFtest", "whisper-large-v3-turbo", "BOUND123");
        let text = String::from_utf8_lossy(&body);
        assert!(text.contains("--BOUND123\r\n"));
        assert!(text.contains("name=\"model\"\r\n\r\nwhisper-large-v3-turbo"));
        assert!(text.contains("name=\"language\"\r\n\r\nmn"));
        assert!(text.contains("filename=\"speech.wav\""));
        assert!(text.contains("RIFFtest"));
        assert!(text.ends_with("--BOUND123--\r\n"));
    }

    #[test]
    fn moonshine_selection_does_not_map_to_ggml_tiny() {
        let dir = tempdir().unwrap();
        fs::write(dir.path().join("ggml-tiny.bin"), b"ggml").unwrap();
        fs::write(dir.path().join("ggml-whisper-small-mn-q5_0.bin"), b"ggml").unwrap();
        let mgr = ModelManager::with_bundled_dirs(dir.path(), Vec::new());

        let whisper = resolve_offline_engine_choice(&mgr, &OfflineSpeechModel::WhisperMn);
        match whisper {
            OfflineEngineChoice::Whisper { model } => {
                assert_eq!(model.id, DEFAULT_MODEL_ID);
                assert_eq!(model.filename, "ggml-whisper-small-mn-q5_0.bin");
            }
            other => panic!("expected whisper default, got {other:?}"),
        }

        // Incomplete Moonshine pack must not pretend ggml-tiny is Moonshine.
        let moon_dir = dir.path().join("moonshine-mn");
        fs::create_dir_all(&moon_dir).unwrap();
        fs::write(moon_dir.join("mn_bpe.model"), b"tok").unwrap();
        let listed = mgr.list_models();
        let moon = listed.iter().find(|m| m.id == MOONSHINE_MODEL_ID).unwrap();
        assert!(!moon.installed);
        assert!(mgr
            .resolve_active_model(Some(MOONSHINE_MODEL_ID))
            .unwrap()
            .filename
            .ends_with(".bin"));

        let fallback =
            resolve_offline_engine_choice(&mgr, &OfflineSpeechModel::MoonshineMnExperimental);
        match fallback {
            OfflineEngineChoice::Whisper { model } => {
                assert_ne!(model.id, MOONSHINE_MODEL_ID);
                assert_eq!(model.filename, "ggml-whisper-small-mn-q5_0.bin");
            }
            other => panic!("expected whisper fallback, got {other:?}"),
        }

        fs::write(moon_dir.join("enc.int8.onnx"), b"enc").unwrap();
        fs::write(moon_dir.join("dec.int8.onnx"), b"dec").unwrap();
        let ready =
            resolve_offline_engine_choice(&mgr, &OfflineSpeechModel::MoonshineMnExperimental);
        match ready {
            OfflineEngineChoice::Moonshine { pack_dir } => {
                assert!(pack_dir.ends_with("moonshine-mn"));
            }
            other => panic!("expected moonshine pack, got {other:?}"),
        }
        let moon = mgr
            .list_models()
            .into_iter()
            .find(|m| m.id == MOONSHINE_MODEL_ID)
            .unwrap();
        assert!(moon.installed);
        assert!(
            mgr.resolve_active_model(Some("whisper-tiny-mn"))
                .unwrap()
                .id
                == "whisper-tiny-mn"
        );
    }
}
