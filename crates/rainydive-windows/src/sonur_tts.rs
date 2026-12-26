//! Chimege Sonur ONNX Offline Mongolian TTS Engine.
//!
//! Uses the official public Chimege Sonur ONNX models (https://sonur.chimege.com)
//! loaded dynamically via `ort` (Microsoft ONNX Runtime `onnxruntime.dll`).
//!
//! Voices supported:
//! - `female1_fast` (`female1_80.onnx` + `female1_80_vocoder.onnx`, 3.2 MB — bundled!)
//! - `female1`, `female2`, `female3`, `male1`, `male2`, `male3` (downloadable 6-voice pack)

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use ort::environment::Environment;
use ort::session::Session;
use ort::value::Tensor;
use rainydive_core::CancelToken;
use serde::{Deserialize, Serialize};

pub const SONUR_PACK_URL: &str = "https://sonur.chimege.com/files/c15_tts_library.zip";
pub const SONUR_SAMPLE_RATE: u32 = 22_050;

/// Exact Chimege Sonur symbol table from `c15_tts_library/tts_inference.py`.
const SONUR_SYMBOLS: &[char] = &[
    '_', '-', '!', '\'', '(', ')', ',', '.', ':', ';', '?', ' ',
    'а', 'б', 'в', 'г', 'д', 'е', 'ё', 'ж', 'з', 'и', 'й', 'к', 'л', 'м', 'н', 'о', 'ө',
    'п', 'р', 'с', 'т', 'у', 'ү', 'ф', 'х', 'ц', 'ч', 'ш', 'ъ', 'ы', 'ь', 'э', 'ю', 'я',
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SonurVoiceInfo {
    pub id: String,
    pub name_mn: String,
    pub installed: bool,
    pub bundled: bool,
    pub tts_file: String,
    pub vocoder_file: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SonurStatus {
    pub runtime_available: bool,
    pub runtime_path: Option<String>,
    pub active_voice: String,
    pub active_voice_ready: bool,
    pub voices: Vec<SonurVoiceInfo>,
    pub tts_dir: String,
}

struct VoiceDef {
    id: &'static str,
    name_mn: &'static str,
    tts_file: &'static str,
    vocoder_file: &'static str,
    fallback_vocoder: &'static str,
}

const VOICE_DEFS: &[VoiceDef] = &[
    VoiceDef {
        id: "female1_fast",
        name_mn: "RAINY Хоолой 1 (Шуурхай · Эмэгтэй)",
        tts_file: "female1_80.onnx",
        vocoder_file: "female1_80_vocoder.onnx",
        fallback_vocoder: "female1_80_vocoder.onnx",
    },
    VoiceDef {
        id: "female1",
        name_mn: "RAINY Хоолой 1 (Эмэгтэй)",
        tts_file: "female1.onnx",
        vocoder_file: "female1_vocoderv3.onnx",
        fallback_vocoder: "female1_vocoder.onnx",
    },
    VoiceDef {
        id: "female2",
        name_mn: "RAINY Хоолой 2 (Эмэгтэй)",
        tts_file: "female2.onnx",
        vocoder_file: "female2_vocoderv3.onnx",
        fallback_vocoder: "female2_vocoder.onnx",
    },
    VoiceDef {
        id: "female3",
        name_mn: "RAINY Хоолой 3 (Эмэгтэй)",
        tts_file: "female3.onnx",
        vocoder_file: "female3_vocoderv3.onnx",
        fallback_vocoder: "female3_vocoder.onnx",
    },
    VoiceDef {
        id: "male1",
        name_mn: "RAINY Хоолой 4 (Эрэгтэй)",
        tts_file: "male1.onnx",
        vocoder_file: "male1_vocoderv3.onnx",
        fallback_vocoder: "male1_vocoder.onnx",
    },
    VoiceDef {
        id: "male2",
        name_mn: "RAINY Хоолой 5 (Эрэгтэй)",
        tts_file: "male2.onnx",
        vocoder_file: "male2_vocoderv3.onnx",
        fallback_vocoder: "male2_vocoder.onnx",
    },
    VoiceDef {
        id: "male3",
        name_mn: "RAINY Хоолой 6 (Эрэгтэй)",
        tts_file: "male3.onnx",
        vocoder_file: "male3_vocoderv3.onnx",
        fallback_vocoder: "male3_vocoder.onnx",
    },
];

/// User-writable directory for downloaded Chimege Sonur ONNX voices.
pub fn default_tts_dir() -> PathBuf {
    #[cfg(windows)]
    {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("RainyStudio")
            .join("Rainydive")
            .join("tts")
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
            .unwrap_or_else(std::env::temp_dir)
            .join("rainydive")
            .join("tts")
    }
}

/// Bundled read-only TTS directories shipped with the application.
pub fn bundled_tts_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(env_dir) = std::env::var("RAINYDIVE_TTS_DIR") {
        let p = PathBuf::from(env_dir.trim());
        if p.is_dir() {
            dirs.push(p);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            for cand in [
                exe_dir.join("tts"),
                exe_dir.join("resources").join("tts"),
                exe_dir.join("..").join("resources").join("tts"),
            ] {
                if cand.is_dir() && !dirs.contains(&cand) {
                    dirs.push(cand);
                }
            }
        }
    }
    dirs
}

/// Discover the ONNX Runtime shared library (`onnxruntime.dll` on Windows, `libonnxruntime.so` on Linux).
pub fn discover_onnxruntime_lib() -> Option<PathBuf> {
    if let Ok(env_path) = std::env::var("ORT_DYLIB_PATH") {
        let p = PathBuf::from(env_path.trim());
        if p.is_file() {
            return Some(p);
        }
    }
    #[cfg(windows)]
    let names = ["onnxruntime.dll"];
    #[cfg(not(windows))]
    let names = ["libonnxruntime.so", "libonnxruntime.so.1"];

    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            for dir in [exe_dir.to_path_buf(), exe_dir.join("bin"), exe_dir.join("resources").join("bin")] {
                for n in &names {
                    let p = dir.join(n);
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
        }
    }
    None
}

static ORT_ENV: OnceLock<Result<Environment, String>> = OnceLock::new();

pub(crate) fn ensure_ort_env() -> Result<&'static Environment, String> {
    let res = ORT_ENV.get_or_init(|| {
        let lib = discover_onnxruntime_lib()
            .ok_or_else(|| "ONNX Runtime (onnxruntime.dll) олдсонгүй".to_string())?;
        let env = ort::init_from(lib.to_string_lossy().as_ref())
            .map_err(|e| format!("ONNX Runtime номын сан ачаалж чадсангүй: {e}"))?
            .build()
            .map_err(|e| format!("ONNX Runtime эхлүүлж чадсангүй: {e}"))?;
        Ok(env)
    });
    match res {
        Ok(env) => Ok(env),
        Err(err) => Err(err.clone()),
    }
}

fn find_file_in_dirs(filename: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    for d in dirs {
        let p = d.join(filename);
        if fs::metadata(&p).map(|m| m.is_file() && m.len() > 1024).unwrap_or(false) {
            return Some(p);
        }
    }
    None
}

pub fn resolve_voice_files(voice_id: &str, user_dir: &Path) -> Option<(PathBuf, PathBuf)> {
    let mut dirs = vec![user_dir.to_path_buf()];
    dirs.extend(bundled_tts_dirs());

    let def = VOICE_DEFS
        .iter()
        .find(|d| d.id == voice_id)
        .or_else(|| VOICE_DEFS.first())?;

    if let Some(tts) = find_file_in_dirs(def.tts_file, &dirs) {
        if let Some(voc) = find_file_in_dirs(def.vocoder_file, &dirs)
            .or_else(|| find_file_in_dirs(def.fallback_vocoder, &dirs))
        {
            return Some((tts, voc));
        }
    }
    // Fall back to female1_fast if requested voice isn't downloaded yet
    let fast = &VOICE_DEFS[0];
    if def.id != fast.id {
        if let (Some(tts), Some(voc)) = (
            find_file_in_dirs(fast.tts_file, &dirs),
            find_file_in_dirs(fast.vocoder_file, &dirs),
        ) {
            return Some((tts, voc));
        }
    }
    None
}

pub fn get_sonur_status(active_voice: &str) -> SonurStatus {
    let user_dir = default_tts_dir();
    let bundled = bundled_tts_dirs();
    let mut all_dirs = vec![user_dir.clone()];
    all_dirs.extend(bundled.iter().cloned());

    let rt = discover_onnxruntime_lib();
    let voices: Vec<SonurVoiceInfo> = VOICE_DEFS
        .iter()
        .map(|d| {
            let in_bundled = find_file_in_dirs(d.tts_file, &bundled).is_some()
                && (find_file_in_dirs(d.vocoder_file, &bundled).is_some()
                    || find_file_in_dirs(d.fallback_vocoder, &bundled).is_some());
            let installed = find_file_in_dirs(d.tts_file, &all_dirs).is_some()
                && (find_file_in_dirs(d.vocoder_file, &all_dirs).is_some()
                    || find_file_in_dirs(d.fallback_vocoder, &all_dirs).is_some());
            SonurVoiceInfo {
                id: d.id.to_string(),
                name_mn: d.name_mn.to_string(),
                installed,
                bundled: in_bundled,
                tts_file: d.tts_file.to_string(),
                vocoder_file: d.vocoder_file.to_string(),
            }
        })
        .collect();

    let active_voice_ready = resolve_voice_files(active_voice, &user_dir).is_some();
    SonurStatus {
        runtime_available: rt.is_some(),
        runtime_path: rt.map(|p| p.display().to_string()),
        active_voice: active_voice.to_string(),
        active_voice_ready,
        voices,
        tts_dir: user_dir.display().to_string(),
    }
}

/// Convert digits and simple math operators into Mongolian words so Chimege Sonur
/// speaks results like "25 + 75 = 100" naturally.
pub fn normalize_for_sonur(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() * 2);
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if ch.is_ascii_digit() {
            let start = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
            let num_str: String = chars[start..i].iter().collect();
            if let Ok(n) = num_str.parse::<u64>() {
                out.push(' ');
                out.push_str(&number_to_mongolian(n));
                out.push(' ');
            }
            continue;
        }
        match ch {
            '+' => out.push_str(" нэмэх "),
            '=' => out.push_str(" тэнцүү "),
            '*' | '×' => out.push_str(" үржих "),
            '/' | '÷' => out.push_str(" хуваах "),
            '%' => out.push_str(" хувь "),
            '₮' => out.push_str(" төгрөг "),
            'щ' | 'Щ' => out.push_str("шч"),
            _ => out.push(ch),
        }
        i += 1;
    }
    let cleaned: String = out
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    cleaned
}

fn number_to_mongolian(n: u64) -> String {
    if n == 0 {
        return "тэг".to_string();
    }
    if n >= 1_000_000 {
        return n
            .to_string()
            .chars()
            .map(|c| digit_word(c as u8 - b'0'))
            .collect::<Vec<_>>()
            .join(" ");
    }
    let mut parts = Vec::new();
    let thousands = n / 1000;
    let rem = n % 1000;
    if thousands > 0 {
        if thousands > 1 {
            parts.push(under_1000_mn(thousands, true));
        }
        parts.push("мянга".to_string());
    }
    if rem > 0 {
        parts.push(under_1000_mn(rem, false));
    }
    parts.join(" ")
}

fn under_1000_mn(n: u64, modifier: bool) -> String {
    let mut parts = Vec::new();
    let h = n / 100;
    let t = (n % 100) / 10;
    let o = n % 10;
    if h > 0 {
        if h > 1 {
            parts.push(digit_word_mod(h as u8).to_string());
        }
        parts.push(if t > 0 || o > 0 || modifier { "зуун" } else { "зуу" }.to_string());
    }
    if t > 0 {
        let has_tail = o > 0 || modifier;
        let tw = match (t, has_tail) {
            (1, true) => "арван",
            (1, false) => "арав",
            (2, true) => "хорин",
            (2, false) => "хорь",
            (3, true) => "гучин",
            (3, false) => "гуч",
            (4, true) => "дөчин",
            (4, false) => "дөч",
            (5, true) => "тавин",
            (5, false) => "тавь",
            (6, true) => "жаран",
            (6, false) => "жар",
            (7, true) => "далан",
            (7, false) => "дал",
            (8, true) => "наян",
            (8, false) => "ная",
            (9, true) => "ерэн",
            (9, false) => "ер",
            _ => "",
        };
        parts.push(tw.to_string());
    }
    if o > 0 {
        parts.push(if modifier { digit_word_mod(o as u8) } else { digit_word(o as u8) }.to_string());
    }
    parts.join(" ")
}

fn digit_word(d: u8) -> &'static str {
    match d {
        0 => "тэг",
        1 => "нэг",
        2 => "хоёр",
        3 => "гурав",
        4 => "дөрөв",
        5 => "тав",
        6 => "зургаа",
        7 => "долоо",
        8 => "найм",
        9 => "ес",
        _ => "",
    }
}

fn digit_word_mod(d: u8) -> &'static str {
    match d {
        1 => "нэгэн",
        2 => "хоёр",
        3 => "гурван",
        4 => "дөрвөн",
        5 => "таван",
        6 => "зургаан",
        7 => "долоон",
        8 => "найман",
        9 => "есөн",
        _ => "",
    }
}

/// Map normalized Mongolian text into Chimege Sonur token IDs.
pub fn text_to_sonur_sequence(raw: &str) -> Vec<i64> {
    let mut text = normalize_for_sonur(raw);
    if text.is_empty() {
        return Vec::new();
    }
    if !matches!(text.chars().last(), Some('.' | '?' | '!')) {
        text.push('.');
    }
    text.chars()
        .filter_map(|c| {
            if c == '_' {
                return None;
            }
            SONUR_SYMBOLS.iter().position(|&s| s == c).map(|idx| idx as i64)
        })
        .collect()
}

/// Synthesize Mongolian text to 22,050 Hz 16-bit mono WAV bytes using Chimege Sonur ONNX.
pub fn synthesize_sonur_wav(
    text: &str,
    tts_model_path: &Path,
    vocoder_model_path: &Path,
    speed: f32,
) -> Result<Vec<u8>, String> {
    let env = ensure_ort_env()?;
    let seq = text_to_sonur_sequence(text);
    let has_letter = seq.iter().any(|&id| id >= 12);
    if !has_letter {
        return Err("Монгол үсэг агуулсан текст алга".into());
    }

    let mut tts_sess = Session::builder(env)
        .map_err(|e| format!("TTS session builder error: {e}"))?
        .with_intra_threads(2)
        .map_err(|e| format!("TTS threads error: {e}"))?
        .commit_from_file(tts_model_path)
        .map_err(|e| format!("TTS ONNX ачаалж чадсангүй: {e}"))?;

    let mut voc_sess = Session::builder(env)
        .map_err(|e| format!("Vocoder session builder error: {e}"))?
        .with_intra_threads(2)
        .map_err(|e| format!("Vocoder threads error: {e}"))?
        .commit_from_file(vocoder_model_path)
        .map_err(|e| format!("Vocoder ONNX ачаалж чадсангүй: {e}"))?;

    let seq_len = seq.len();
    let text_tensor = Tensor::<i64>::from_array(([1usize, seq_len], seq))
        .map_err(|e| format!("text tensor error: {e}"))?;
    let len_tensor = Tensor::<i64>::from_array(([1usize], vec![seq_len as i64]))
        .map_err(|e| format!("length tensor error: {e}"))?;
    let speed_val = speed.clamp(0.6, 1.6);
    let speed_tensor = Tensor::<f32>::from_array(([0usize; 0], vec![speed_val]))
        .map_err(|e| format!("speed tensor error: {e}"))?;

    let tts_outputs = tts_sess
        .run(ort::inputs![
            "text" => text_tensor,
            "text_lengths" => len_tensor,
            "speed" => speed_tensor,
        ])
        .map_err(|e| format!("TTS inference алдаа: {e}"))?;

    let (mel_shape, mel_data) = tts_outputs[0]
        .try_extract_tensor::<f32>()
        .map_err(|e| format!("Mel extract алдаа: {e}"))?;
    let mel_dims: Vec<usize> = mel_shape.iter().map(|&d| d as usize).collect();
    let mel_tensor = Tensor::<f32>::from_array((mel_dims, mel_data.to_vec()))
        .map_err(|e| format!("Mel tensor error: {e}"))?;

    let voc_outputs = voc_sess
        .run(ort::inputs!["z" => mel_tensor])
        .map_err(|e| format!("Vocoder inference алдаа: {e}"))?;

    let (_audio_shape, audio_data) = voc_outputs[0]
        .try_extract_tensor::<f32>()
        .map_err(|e| format!("Audio extract алдаа: {e}"))?;

    Ok(encode_wav_pcm16(audio_data, SONUR_SAMPLE_RATE))
}

/// Encode float32 mono PCM (-1.0..1.0) into a standard 16-bit PCM WAV byte buffer.
pub fn encode_wav_pcm16(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let mut buf = Vec::with_capacity(44 + data_bytes as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&1u16.to_le_bytes()); // mono
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes());
    buf.extend_from_slice(&16u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        let clamped = (s * 32767.0).clamp(-32768.0, 32767.0) as i16;
        buf.extend_from_slice(&clamped.to_le_bytes());
    }
    buf
}

/// Download the official Chimege Sonur 6-voice ONNX pack (`c15_tts_library.zip`, ~188 MB)
/// and extract all `*.onnx` voice models into `dest_dir`.
pub fn download_sonur_voice_pack(dest_dir: &Path, cancel: &CancelToken) -> Result<usize, String> {
    if cancel.is_cancelled() {
        return Err("Татах ажиллагаа цуцлагдлаа".into());
    }
    fs::create_dir_all(dest_dir).map_err(|e| format!("TTS хавтас үүсгэж чадсангүй: {e}"))?;
    let tmp_zip = dest_dir.join("c15_tts_library.zip.part");

    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(300)))
        .build()
        .into();
    let mut resp = agent
        .get(SONUR_PACK_URL)
        .call()
        .map_err(|e| format!("RAINY Хоолой багц татаж чадсангүй: {e}"))?;

    let mut out = File::create(&tmp_zip).map_err(|e| format!("Түр файл үүсгэж чадсангүй: {e}"))?;
    let mut reader = resp.body_mut().as_reader();
    let mut buf = [0u8; 64 * 1024];
    loop {
        if cancel.is_cancelled() {
            drop(out);
            let _ = fs::remove_file(&tmp_zip);
            return Err("Татах ажиллагаа цуцлагдлаа".into());
        }
        let n = io::Read::read(&mut reader, &mut buf)
            .map_err(|e| format!("Татах урсгал тасарлаа: {e}"))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])
            .map_err(|e| format!("Бичих алдаа: {e}"))?;
    }
    out.flush().map_err(|e| e.to_string())?;
    drop(out);

    let zip_file = File::open(&tmp_zip).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(zip_file)
        .map_err(|e| format!("ZIP задлахад алдаа гарлаа: {e}"))?;
    let mut extracted = 0usize;
    for idx in 0..archive.len() {
        if cancel.is_cancelled() {
            let _ = fs::remove_file(&tmp_zip);
            return Err("Татах ажиллагаа цуцлагдлаа".into());
        }
        let mut entry = archive.by_index(idx).map_err(|e| e.to_string())?;
        let name = entry.name().to_string();
        if !name.ends_with(".onnx") {
            continue;
        }
        let Some(file_name) = Path::new(&name).file_name() else {
            continue;
        };
        let target = dest_dir.join(file_name);
        let mut f = File::create(&target).map_err(|e| e.to_string())?;
        io::copy(&mut entry, &mut f).map_err(|e| e.to_string())?;
        extracted += 1;
    }
    let _ = fs::remove_file(&tmp_zip);
    Ok(extracted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_mongolian_numbers_and_math_for_sonur() {
        let norm = normalize_for_sonur("25 + 75 = 100");
        assert!(norm.contains("хорин тав"));
        assert!(norm.contains("нэмэх"));
        assert!(norm.contains("далан тав"));
        assert!(norm.contains("тэнцүү"));
        assert!(norm.contains("зуу"));
    }

    #[test]
    fn encodes_mongolian_text_into_valid_sonur_token_ids() {
        let seq = text_to_sonur_sequence("Сайн байна уу");
        assert!(!seq.is_empty());
        assert!(seq.iter().all(|&id| id > 0 && (id as usize) < SONUR_SYMBOLS.len()));
        assert_eq!(*seq.last().unwrap(), SONUR_SYMBOLS.iter().position(|&c| c == '.').unwrap() as i64);
    }

    #[test]
    fn encodes_valid_22khz_wav_header() {
        let wav = encode_wav_pcm16(&[0.0, 0.5, -0.5, 1.0], SONUR_SAMPLE_RATE);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 22_050);
        assert_eq!(wav.len(), 44 + 8);
    }
}
