//! Spoken Mongolian TTS feedback for Rainydive v2.
//!
//! Primary (Windows online): Microsoft Edge Neural TTS (`mn-MN-YesuiNeural`) via
//! .NET `ClientWebSocket` using the `Sec-MS-GEC` v2 token, played via Windows `winmm.dll` MCI.
//! Offline fallback (Windows): Windows SAPI5 (native `mn` voice if installed, otherwise
//! phonetic Latin transliteration so Rainydive still speaks audibly offline).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;

use rainydive_core::CancelToken;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TtsConfig {
    pub enabled: bool,
    pub rate: i8,
    pub volume: u8,
    #[serde(default = "default_voice_id")]
    pub voice: String,
}

fn default_voice_id() -> String {
    "female1_fast".to_string()
}

impl Default for TtsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            rate: 0,
            volume: 90,
            voice: default_voice_id(),
        }
    }
}

impl TtsConfig {
    pub fn clamped(self) -> Self {
        let voice = if self.voice.trim().is_empty() {
            default_voice_id()
        } else {
            self.voice
        };
        Self {
            enabled: self.enabled,
            rate: self.rate.clamp(-10, 10),
            volume: self.volume.min(100),
            voice,
        }
    }
    pub fn is_muted(&self) -> bool {
        !self.enabled || self.volume == 0
    }
}

pub fn sanitize_tts_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len().min(320));
    let mut prev_space = true;
    for ch in raw.chars() {
        if ch.is_control() {
            if !prev_space { out.push(' '); prev_space = true; }
            continue;
        }
        if ch.is_whitespace() {
            if !prev_space { out.push(' '); prev_space = true; }
        } else {
            out.push(ch);
            prev_space = false;
        }
        if out.chars().count() >= 320 { break; }
    }
    out.trim().to_string()
}

pub fn transliterate_mn_to_latin(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 2);
    for ch in text.chars() {
        match ch {
            'А' => out.push('A'), 'а' => out.push('a'),
            'Б' => out.push('B'), 'б' => out.push('b'),
            'В' => out.push('V'), 'в' => out.push('v'),
            'Г' => out.push('G'), 'г' => out.push('g'),
            'Д' => out.push('D'), 'д' => out.push('d'),
            'Е' => out.push_str("Ye"), 'е' => out.push_str("ye"),
            'Ё' => out.push_str("Yo"), 'ё' => out.push_str("yo"),
            'Ж' => out.push('J'), 'ж' => out.push('j'),
            'З' => out.push('Z'), 'з' => out.push('z'),
            'И' | 'Й' => out.push('I'), 'и' | 'й' => out.push('i'),
            'К' => out.push('K'), 'к' => out.push('k'),
            'Л' => out.push('L'), 'л' => out.push('l'),
            'М' => out.push('M'), 'м' => out.push('m'),
            'Н' => out.push('N'), 'н' => out.push('n'),
            'О' | 'Ө' => out.push('O'), 'о' | 'ө' => out.push('o'),
            'П' => out.push('P'), 'п' => out.push('p'),
            'Р' => out.push('R'), 'р' => out.push('r'),
            'С' => out.push('S'), 'с' => out.push('s'),
            'Т' => out.push('T'), 'т' => out.push('t'),
            'У' | 'Ү' => out.push('U'), 'у' | 'ү' => out.push('u'),
            'Ф' => out.push('F'), 'ф' => out.push('f'),
            'Х' => out.push_str("Kh"), 'х' => out.push_str("kh"),
            'Ц' => out.push_str("Ts"), 'ц' => out.push_str("ts"),
            'Ч' => out.push_str("Ch"), 'ч' => out.push_str("ch"),
            'Ш' => out.push_str("Sh"), 'ш' => out.push_str("sh"),
            'Щ' => out.push_str("Shch"), 'щ' => out.push_str("shch"),
            'Ы' => out.push('Y'), 'ы' => out.push('y'),
            'Э' => out.push('E'), 'э' => out.push('e'),
            'Ю' => out.push_str("Yu"), 'ю' => out.push_str("yu"),
            'Я' => out.push_str("Ya"), 'я' => out.push_str("ya"),
            'Ъ' | 'ъ' | 'Ь' | 'ь' => {}
            other => out.push(other),
        }
    }
    out
}

const TRUSTED_CLIENT_TOKEN: &str = "6A5AA1D4EAFF4E9FB37E23D68491D6F4";
const WIN_EPOCH: u64 = 11_644_473_600;

const SHA256_INITIAL: [u32; 8] = [0x6A09E667, 0xBB67AE85, 0x3C6EF372, 0xA54FF53A, 0x510E527F, 0x9B05688C, 0x1F83D9AB, 0x5BE0CD19];
const SHA256_STATE: [u32; 8] = [0xFD9FBEA2, 0x91243CE7, 0xBE499094, 0xCD2E1E0A, 0x6C006F49, 0x04BD35AB, 0xFEB0A7E4, 0x03EFFBD2];
const SHA256_SCHEDULE: [u32; 14] = [0xEB24BF9E, 0x1558691F, 0xA0C09EE2, 0x0CFA32BA, 0xA622EE8C, 0xD1DD9491, 0xC0DD25A0, 0xF9E70AB6, 0xF0C31573, 0x7058CE4E, 0x7188E606, 0x00E5AB33, 0xD258B060, 0x72766564];
const SHA256_ROUND_CONSTANTS: [u32; 64] = [
    0x428A2F98, 0x71374491, 0xB5C0FBCF, 0xE9B5DBA5, 0x3956C25B, 0x59F111F1, 0x923F82A4, 0xAB1C5ED5,
    0xD807AA98, 0x12835B01, 0x243185BE, 0x550C7DC3, 0x72BE5D74, 0x80DEB1FE, 0x9BDC06A7, 0xC19BF174,
    0xE49B69C1, 0xEFBE4786, 0x0FC19DC6, 0x240CA1CC, 0x2DE92C6F, 0x4A7484AA, 0x5CB0A9DC, 0x76F988DA,
    0x983E5152, 0xA831C66D, 0xB00327C8, 0xBF597FC7, 0xC6E00BF3, 0xD5A79147, 0x06CA6351, 0x14292967,
    0x27B70A85, 0x2E1B2138, 0x4D2C6DFC, 0x53380D13, 0x650A7354, 0x766A0ABB, 0x81C2C92E, 0x92722C85,
    0xA2BFE8A1, 0xA81A664B, 0xC24B8B70, 0xC76C51A3, 0xD192E819, 0xD6990624, 0xF40E3585, 0x106AA070,
    0x19A4C116, 0x1E376C08, 0x2748774C, 0x34B0BCB5, 0x391C0CB3, 0x4ED8AA4A, 0x5B9CCA4F, 0x682E6FF3,
    0x748F82EE, 0x78A5636F, 0x84C87814, 0x8CC70208, 0x90BEFFFA, 0xA4506CEB, 0xBEF9A3F7, 0xC67178F2,
];
const SHA256_ADJUSTMENT: u32 = 0xC9DC06A7;
const SHA256_SIGMA0_ADJUSTMENT: u32 = 0x059C0B80;
const SHA256_SIGMA1_ADJUSTMENT: u32 = 0x000B92C0;
const CS64_COEFFICIENTS: [(u32, u32); 14] = [
    (0xE82E91B1, 0xB32700D0), (0x44DE24C6, 0x88DFF51D), (0x3BEB65BC, 0x29514038),
    (0xC89C5933, 0xB328CBDF), (0x8D1EC211, 0xD405B4D5), (0x314EF5D5, 0x26E55F3C),
    (0xE92491B1, 0x607801C6), (0xF0A5B9D5, 0x82B2C1FB), (0x06064CF3, 0xFA51A3DA),
    (0xDA79FA60, 0x207CC464), (0xBED20560, 0x3C3C74F3), (0x89F9C9F8, 0xD2D14B61),
    (0x35FA38C6, 0xBB04A2C1), (0xCB49E3C6, 0xC5626167),
];
const CS64_FACTOR: u32 = 0x82893933;
const CS64_ADJUSTMENT0: u32 = 0xF2F90B1A;
const CS64_ADJUSTMENT1: u32 = 0x0B1A0000;

#[inline] fn sigma0(v: u32) -> u32 { v.rotate_right(7) ^ v.rotate_right(18) ^ (v >> 3) }
#[inline] fn sigma1(v: u32) -> u32 { v.rotate_right(17) ^ v.rotate_right(19) ^ (v >> 10) }

fn expand_schedule(words: &mut Vec<u32>, first_word: usize) {
    for i in first_word..64 {
        let w = sigma1(words[i - 2]).wrapping_add(words[i - 7]).wrapping_add(sigma0(words[i - 15])).wrapping_add(words[i - 16]);
        words.push(w);
    }
}

fn sha256_rounds(state: [u32; 8], words: &[u32], first_round: usize) -> [u32; 8] {
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
    for i in first_round..64 {
        let k = if first_round == 14 && i == 14 { SHA256_ADJUSTMENT } else { SHA256_ROUND_CONSTANTS[i] };
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = g ^ (e & (f ^ g));
        let t1 = h.wrapping_add(s1).wrapping_add(ch).wrapping_add(k).wrapping_add(words[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) | (c & (a | b));
        let t2 = s0.wrapping_add(maj);
        h = g; g = f; f = e; e = d.wrapping_add(t1); d = c; c = b; b = a; a = t1.wrapping_add(t2);
    }
    [a, b, c, d, e, f, g, h]
}

fn sha256_init_salt(salt: &[u8]) -> [u32; 8] {
    let mut words = Vec::with_capacity(64);
    words.extend_from_slice(&[0u32; 14]);
    words.push(((salt[0] as u32) << 16) | ((salt[1] as u32) << 8) | (salt[2] as u32));
    words.push(u32::from_be_bytes([salt[3], salt[4], salt[5], salt[6]]));
    for i in 16..30 {
        let mut v = SHA256_SCHEDULE[i - 16];
        if i - 2 >= 14 {
            let s1 = if i == 16 { sigma1(words[i - 2]) ^ SHA256_SIGMA1_ADJUSTMENT } else { sigma1(words[i - 2]) };
            v = v.wrapping_add(s1);
        }
        if i - 7 >= 14 { v = v.wrapping_add(words[i - 7]); }
        if i - 15 >= 14 {
            let s0 = if i == 29 { sigma0(words[i - 15]) ^ SHA256_SIGMA0_ADJUSTMENT } else { sigma0(words[i - 15]) };
            v = v.wrapping_add(s0);
        }
        words.push(v);
    }
    let w30 = sigma1(words[28]).wrapping_add(words[23]).wrapping_add(sigma0(words[15])).wrapping_add(words[14]).wrapping_add(SHA256_ADJUSTMENT).wrapping_sub(SHA256_ROUND_CONSTANTS[14]);
    words.push(w30);
    expand_schedule(&mut words, 31);
    let working = sha256_rounds(SHA256_STATE, &words, 14);
    let mut out = [0u32; 8];
    for i in 0..8 { out[i] = SHA256_INITIAL[i].wrapping_add(working[i]); }
    out
}

fn gec_sha256_digest(data: &[u8]) -> [u8; 32] {
    let total_len = 57 + data.len();
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(&data[7..]);
    padded.push(0x80);
    let pad_zeros = (55isize - total_len as isize).rem_euclid(64) as usize;
    padded.resize(padded.len() + pad_zeros, 0);
    padded.extend_from_slice(&((total_len as u64) * 8).to_be_bytes());
    let mut state = sha256_init_salt(&data[..7]);
    for chunk in padded.as_chunks::<64>().0 {
        let mut words = Vec::with_capacity(64);
        for w in chunk.as_chunks::<4>().0 { words.push(u32::from_be_bytes(*w)); }
        expand_schedule(&mut words, 16);
        let working = sha256_rounds(state, &words, 0);
        for i in 0..8 { state[i] = state[i].wrapping_add(working[i]); }
    }
    let mut out = [0u8; 32];
    for (i, w) in state.iter().enumerate() { out[i * 4..i * 4 + 4].copy_from_slice(&w.to_be_bytes()); }
    out
}

fn gec_cs64_digest(data: &[u8], digest: &[u8; 32]) -> (u32, u32) {
    let key_a = u32::from_le_bytes([digest[0], digest[1], digest[2], digest[3]]) | 1;
    let key_b = u32::from_le_bytes([digest[4], digest[5], digest[6], digest[7]]) | 1;
    let factors = [key_a.wrapping_mul(CS64_FACTOR), key_b.wrapping_mul(CS64_FACTOR)];
    let mut terms: Vec<u32> = CS64_COEFFICIENTS.iter().enumerate().map(|(i, &(c, _))| c.wrapping_mul(factors[i % 2])).collect();
    let mut offsets: Vec<u32> = CS64_COEFFICIENTS.iter().map(|&(_, off)| off).collect();
    let mut prefixed = Vec::with_capacity(1 + data.len() + 4);
    prefixed.push(0u8);
    prefixed.extend_from_slice(data);
    while prefixed.len() % 4 != 0 { prefixed.push(0); }
    let mut words: Vec<u32> = prefixed.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect();
    if words.len() % 2 != 0 { words.push(0); }
    for (i, &word) in words.iter().enumerate() {
        let mut term = word.wrapping_mul(if i % 2 == 0 { key_a } else { key_b });
        let mut offset = word.rotate_left(16).wrapping_mul(if i % 2 == 0 { 0xEF0569FB } else { 0xC31713DB });
        if i == 0 { term = term.wrapping_add(CS64_ADJUSTMENT0.wrapping_mul(factors[0])); offset = offset.wrapping_add(CS64_ADJUSTMENT1); }
        terms.push(term); offsets.push(offset);
    }
    let (mut swap_acc, mut swap_last, mut state, mut acc) = (0u32, 0u32, 0u32, 0u32);
    for i in (0..terms.len()).step_by(2) {
        let (x, y) = (terms[i], terms[i + 1]);
        let t = offsets[i].wrapping_add(x).rotate_left(16);
        let q = t.wrapping_mul(0x76F50F34);
        swap_acc = swap_acc.wrapping_add(q.rotate_left(16).wrapping_mul(0xC3EFEA97).wrapping_add(q));
        let t = offsets[i + 1].wrapping_add(y).rotate_left(16);
        let q = t.wrapping_mul(0x1881CE3C);
        swap_last = q.rotate_left(16).wrapping_mul(0x35BD1EC9).wrapping_add(q);
        swap_acc = swap_acc.wrapping_add(swap_last);
        state = state.wrapping_mul(key_a).wrapping_add(x);
        state = state.rotate_left(16).wrapping_mul(0xCF98B111);
        state = state.rotate_left(16).wrapping_mul(0x87085B9F);
        state = state.rotate_left(16).wrapping_mul(0x12CEB96D);
        state = state.rotate_left(16).wrapping_mul(0x257E1D83);
        acc = acc.wrapping_add(state);
        let t = state.wrapping_mul(key_b).wrapping_add(y);
        let t = t.rotate_left(16).wrapping_mul(0xA27416F5);
        let t = t.rotate_left(16).wrapping_mul(0xD38396FF);
        state = t.rotate_left(16).wrapping_mul(0x7C932B89).rotate_left(16).wrapping_mul(0xBFA49F69);
        acc = acc.wrapping_add(state);
    }
    (swap_last ^ state, swap_acc ^ acc)
}

pub fn generate_sec_ms_gec_v2(unix_timestamp: u64) -> String {
    let mut ticks = unix_timestamp + WIN_EPOCH;
    ticks -= ticks % 300;
    let filetime = (ticks as u128) * 10_000_000u128;
    let input = format!("{filetime}{TRUSTED_CLIENT_TOKEN}");
    let digest = gec_sha256_digest(input.as_bytes());
    let (lo, hi) = gec_cs64_digest(input.as_bytes(), &digest);
    let mut cs64_bytes = [0u8; 8];
    cs64_bytes[..4].copy_from_slice(&lo.to_le_bytes());
    cs64_bytes[4..].copy_from_slice(&hi.to_le_bytes());
    let mut out = String::with_capacity(81);
    for b in cs64_bytes { out.push_str(&format!("{b:02X}")); }
    out.push('-');
    for b in digest { out.push_str(&format!("{b:02X}")); }
    out
}

struct SpeakJob { text: String, config: TtsConfig, cancel: CancelToken }

pub struct TtsSpeaker {
    config: Arc<Mutex<TtsConfig>>,
    tx: Mutex<Option<mpsc::Sender<SpeakJob>>>,
    last_spoken: Arc<Mutex<Option<String>>>,
    spoken_count: Arc<AtomicU64>,
}

impl TtsSpeaker {
    pub fn new(config: TtsConfig) -> Self {
        let config = Arc::new(Mutex::new(config.clamped()));
        let last_spoken = Arc::new(Mutex::new(None));
        let spoken_count = Arc::new(AtomicU64::new(0));
        let (tx, rx) = mpsc::channel::<SpeakJob>();
        let last_clone = Arc::clone(&last_spoken);
        let count_clone = Arc::clone(&spoken_count);
        let _ = thread::Builder::new().name("rainydive-tts".into()).spawn(move || {
            while let Ok(job) = rx.recv() {
                if job.cancel.is_cancelled() || job.config.is_muted() { continue; }
                if speak_blocking(&job) {
                    if let Ok(mut guard) = last_clone.lock() { *guard = Some(job.text); }
                    count_clone.fetch_add(1, Ordering::SeqCst);
                }
            }
        });
        Self { config, tx: Mutex::new(Some(tx)), last_spoken, spoken_count }
    }
    pub fn config(&self) -> TtsConfig { self.config.lock().map(|c| c.clone()).unwrap_or_default() }
    pub fn set_config(&self, config: TtsConfig) { if let Ok(mut g) = self.config.lock() { *g = config.clamped(); } }
    pub fn speak(&self, text: &str, cancel: &CancelToken) -> bool {
        let cfg = self.config();
        if cfg.is_muted() || cancel.is_cancelled() { return false; }
        self.enqueue(text, cfg, cancel)
    }
    pub fn speak_preview(&self, text: &str, cancel: &CancelToken) -> bool {
        let cfg = self.config();
        if cfg.volume == 0 || cancel.is_cancelled() { return false; }
        self.enqueue(text, TtsConfig { enabled: true, ..cfg }, cancel)
    }
    fn enqueue(&self, text: &str, config: TtsConfig, cancel: &CancelToken) -> bool {
        let cleaned = sanitize_tts_text(text);
        if cleaned.is_empty() { return false; }
        if let Ok(guard) = self.tx.lock() {
            if let Some(tx) = guard.as_ref() {
                return tx.send(SpeakJob { text: cleaned, config, cancel: cancel.clone() }).is_ok();
            }
        }
        false
    }
    pub fn last_spoken(&self) -> Option<String> { self.last_spoken.lock().ok().and_then(|g| g.clone()) }
    pub fn spoken_count(&self) -> u64 { self.spoken_count.load(Ordering::SeqCst) }
}

#[cfg(windows)]
fn try_speak_sonur_offline(job: &SpeakJob) -> bool {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let user_dir = crate::sonur_tts::default_tts_dir();
    let Some((tts_path, voc_path)) = crate::sonur_tts::resolve_voice_files(&job.config.voice, &user_dir) else {
        return false;
    };
    let speed = (1.0f32 + (job.config.rate as f32) * 0.04).clamp(0.7, 1.4);
    let Ok(wav_bytes) = crate::sonur_tts::synthesize_sonur_wav(&job.text, &tts_path, &voc_path, speed) else {
        return false;
    };
    if wav_bytes.len() < 128 || job.cancel.is_cancelled() {
        return false;
    }
    let tmp = std::env::temp_dir().join(format!(
        "rainydive-sonur-{}-{}.wav",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    if std::fs::write(&tmp, &wav_bytes).is_err() {
        return false;
    }
    let ps = r#"$p = $env:RAINYDIVE_WAV; $player = New-Object System.Media.SoundPlayer $p; $player.PlaySync()"#;
    let status = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", ps])
        .env("RAINYDIVE_WAV", &tmp)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status();
    let _ = std::fs::remove_file(&tmp);
    status.map(|s| s.success()).unwrap_or(false)
}

#[cfg(windows)]
fn speak_blocking(job: &SpeakJob) -> bool {
    if try_speak_sonur_offline(job) {
        return true;
    }
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const SPEAK_TIMEOUT: Duration = Duration::from_secs(20);
    const TTS_SCRIPT: &str = r##"
$ErrorActionPreference = 'SilentlyContinue'
$text = $env:RAINYDIVE_TTS_TEXT
$fallback = $env:RAINYDIVE_TTS_FALLBACK
$gec = $env:RAINYDIVE_TTS_GEC
$rate = [int]$env:RAINYDIVE_TTS_RATE
$vol = [int]$env:RAINYDIVE_TTS_VOLUME
if ([string]::IsNullOrWhiteSpace($text)) { exit 0 }

$played = $false
try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $connId = [Guid]::NewGuid().ToString('N')
    $muid = [Guid]::NewGuid().ToString('N').ToUpper()
    $uri = [Uri]("wss://speech.platform.bing.com/consumer/speech/synthesize/readaloud/edge/v1?TrustedClientToken=6A5AA1D4EAFF4E9FB37E23D68491D6F4&Sec-MS-GEC=$gec&Sec-MS-GEC-Version=2-143.0.3650.75&ConnectionId=$connId")
    $ws = New-Object System.Net.WebSockets.ClientWebSocket
    $ws.Options.SetRequestHeader('Pragma', 'no-cache')
    $ws.Options.SetRequestHeader('Cache-Control', 'no-cache')
    $ws.Options.SetRequestHeader('Origin', 'chrome-extension://jdiccldimpdaibmpdkjnbmckianbfold')
    $ws.Options.SetRequestHeader('User-Agent', 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36 Edg/143.0.0.0')
    $ws.Options.SetRequestHeader('Cookie', "muid=$muid;")
    $cts = New-Object System.Threading.CancellationTokenSource(8000)
    $ws.ConnectAsync($uri, $cts.Token).GetAwaiter().GetResult()

    $ts = [DateTime]::UtcNow.ToString('ddd MMM dd yyyy HH:mm:ss') + ' GMT+0000 (Coordinated Universal Time)'
    $crlf = "`r`n"
    $cfgJson = '{"context":{"synthesis":{"audio":{"metadataoptions":{"sentenceBoundaryEnabled":false,"wordBoundaryEnabled":false},"outputFormat":"audio-24khz-48kbitrate-mono-mp3"}}}}'
    $cfg = "X-Timestamp:$ts$crlf" + "Content-Type:application/json; charset=utf-8$crlf" + "Path:speech.config$crlf$crlf" + $cfgJson
    $cfgBytes = [Text.Encoding]::UTF8.GetBytes($cfg)
    $ws.SendAsync((New-Object ArraySegment[byte](,$cfgBytes)), [Net.WebSockets.WebSocketMessageType]::Text, $true, $cts.Token).GetAwaiter().GetResult()

    $esc = [Security.SecurityElement]::Escape($text)
    $ratePct = ($rate * 5)
    $rateStr = if ($ratePct -ge 0) { "+$ratePct%" } else { "$ratePct%" }
    $reqId = [Guid]::NewGuid().ToString('N')
    $ssmlBody = "<speak version='1.0' xmlns='http://www.w3.org/2001/10/synthesis' xml:lang='mn-MN'><voice name='mn-MN-YesuiNeural'><prosody rate='$rateStr' volume='+0%'>$esc</prosody></voice></speak>"
    $ssml = "X-RequestId:$reqId$crlf" + "Content-Type:application/ssml+xml$crlf" + "X-Timestamp:${ts}Z$crlf" + "Path:ssml$crlf$crlf" + $ssmlBody
    $ssmlBytes = [Text.Encoding]::UTF8.GetBytes($ssml)
    $ws.SendAsync((New-Object ArraySegment[byte](,$ssmlBytes)), [Net.WebSockets.WebSocketMessageType]::Text, $true, $cts.Token).GetAwaiter().GetResult()

    $ms = New-Object IO.MemoryStream
    $buf = New-Object byte[] 16384
    $seg = New-Object ArraySegment[byte](,$buf)
    while ($ws.State -eq [Net.WebSockets.WebSocketState]::Open) {
        $msgStream = New-Object IO.MemoryStream
        do {
            $res = $ws.ReceiveAsync($seg, $cts.Token).GetAwaiter().GetResult()
            if ($res.MessageType -eq [Net.WebSockets.WebSocketMessageType]::Close) { break }
            $msgStream.Write($buf, 0, $res.Count)
        } while (-not $res.EndOfMessage)
        if ($res.MessageType -eq [Net.WebSockets.WebSocketMessageType]::Close) { break }
        $msgBytes = $msgStream.ToArray()
        if ($res.MessageType -eq [Net.WebSockets.WebSocketMessageType]::Text) {
            $txt = [Text.Encoding]::UTF8.GetString($msgBytes)
            if ($txt -like '*Path:turn.end*') { break }
        } elseif ($res.MessageType -eq [Net.WebSockets.WebSocketMessageType]::Binary -and $msgBytes.Length -gt 2) {
            $hdrLen = ([int]$msgBytes[0] -shl 8) -bor [int]$msgBytes[1]
            $audioOff = 2 + $hdrLen
            if ($audioOff -lt $msgBytes.Length) {
                $ms.Write($msgBytes, $audioOff, $msgBytes.Length - $audioOff)
            }
        }
    }
    try { $ws.Dispose() } catch {}

    $mp3Bytes = $ms.ToArray()
    if ($mp3Bytes.Length -gt 256) {
        $tmp = Join-Path $env:TEMP ("rainydive-tts-" + [Guid]::NewGuid().ToString('N') + ".mp3")
        [IO.File]::WriteAllBytes($tmp, $mp3Bytes)
        Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; using System.Text; public static class RdMci { [DllImport("winmm.dll", CharSet = CharSet.Unicode)] public static extern int mciSendStringW(string cmd, StringBuilder ret, int retLen, IntPtr cb); }'
        $alias = "rdtts" + [Guid]::NewGuid().ToString('N').Substring(0, 8)
        [void][RdMci]::mciSendStringW("open `"$tmp`" type mpegvideo alias $alias", $null, 0, [IntPtr]::Zero)
        $mciVol = [Math]::Max(0, [Math]::Min(1000, $vol * 10))
        [void][RdMci]::mciSendStringW("setaudio $alias volume to $mciVol", $null, 0, [IntPtr]::Zero)
        [void][RdMci]::mciSendStringW("play $alias wait", $null, 0, [IntPtr]::Zero)
        [void][RdMci]::mciSendStringW("close $alias", $null, 0, [IntPtr]::Zero)
        Remove-Item -LiteralPath $tmp -Force -ErrorAction SilentlyContinue
        $played = $true
    }
} catch {
    $played = $false
}

if (-not $played) {
    Add-Type -AssemblyName System.Speech
    $synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
    $mnVoice = $synth.GetInstalledVoices() | Where-Object { $_.VoiceInfo.Culture.Name -like 'mn*' } | Select-Object -First 1
    if ($mnVoice) {
        $synth.SelectVoice($mnVoice.VoiceInfo.Name)
        $toSpeak = $text
    } else {
        $toSpeak = if ([string]::IsNullOrWhiteSpace($fallback)) { $text } else { $fallback }
    }
    $synth.Rate = $rate
    $synth.Volume = $vol
    $synth.Speak($toSpeak)
    $synth.Dispose()
}
"##;
    if cfg!(test) || std::env::var_os("RAINYDIVE_TTS_DRY").is_some() {
        return !job.cancel.is_cancelled();
    }
    let now_unix = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let gec = generate_sec_ms_gec_v2(now_unix);
    let fallback = transliterate_mn_to_latin(&job.text);
    let child = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", TTS_SCRIPT])
        .env("RAINYDIVE_TTS_TEXT", &job.text)
        .env("RAINYDIVE_TTS_FALLBACK", &fallback)
        .env("RAINYDIVE_TTS_GEC", &gec)
        .env("RAINYDIVE_TTS_RATE", job.config.rate.to_string())
        .env("RAINYDIVE_TTS_VOLUME", job.config.volume.to_string())
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .spawn();
    let mut child = match child { Ok(c) => c, Err(_) => return false };
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) => {
                if job.cancel.is_cancelled() || started.elapsed() > SPEAK_TIMEOUT {
                    let _ = child.kill(); let _ = child.wait(); return false;
                }
                thread::sleep(Duration::from_millis(30));
            }
            Err(_) => { let _ = child.kill(); let _ = child.wait(); return false; }
        }
    }
}

#[cfg(not(windows))]
fn speak_blocking(job: &SpeakJob) -> bool { !job.cancel.is_cancelled() }

#[cfg(test)]
mod tests {
    use super::*;
    use rainydive_core::EmergencyStop;
    use std::time::Duration;
    fn settle(speaker: &TtsSpeaker, expected: u64) {
        for _ in 0..40 { if speaker.spoken_count() >= expected { return; } thread::sleep(Duration::from_millis(10)); }
    }
    #[test]
    fn generates_exact_sec_ms_gec_v2_token() {
        assert_eq!(generate_sec_ms_gec_v2(1_700_000_000), "2CD23A2CA0B2595A-F3C846C370E05F9CC83ACC5F995C5F5D87A4D0F14CE8936A0F902E64099E38A2");
    }
    #[test]
    fn transliterates_mongolian_cyrillic_to_phonetic_latin() {
        assert_eq!(transliterate_mn_to_latin("Тооны машин нээлээ"), "Toony mashin neelee");
        assert_eq!(transliterate_mn_to_latin("Өнөөдөр цаг агаар сайхан"), "Onoodor tsag agaar saikhan");
    }
    #[test]
    fn sanitizes_control_chars_and_collapses_spaces() {
        assert_eq!(sanitize_tts_text("  Сайн\n\tбайна   уу!\u{0007} "), "Сайн байна уу!");
        assert_eq!(sanitize_tts_text("   \n\r  "), "");
        let long = "а".repeat(500);
        assert_eq!(sanitize_tts_text(&long).chars().count(), 320);
    }
    #[test]
    fn clamps_tts_config() {
        let cfg = TtsConfig { enabled: true, rate: 42, volume: 250, ..Default::default() }.clamped();
        assert_eq!(cfg.rate, 10); assert_eq!(cfg.volume, 100);
        let cfg = TtsConfig { enabled: true, rate: -99, volume: 0, ..Default::default() }.clamped();
        assert_eq!(cfg.rate, -10); assert!(cfg.is_muted());
    }
    #[test]
    fn muted_speaker_records_nothing() {
        let stop = EmergencyStop::new();
        let speaker = TtsSpeaker::new(TtsConfig { enabled: false, rate: 0, volume: 90, ..Default::default() });
        assert!(!speaker.speak("Сайн байна уу", &stop.token()));
        speaker.set_config(TtsConfig { enabled: true, rate: 0, volume: 0, ..Default::default() });
        assert!(!speaker.speak("Сайн байна уу", &stop.token()));
        assert!(!speaker.speak_preview("Сайн байна уу", &stop.token()));
        thread::sleep(Duration::from_millis(40));
        assert_eq!(speaker.last_spoken(), None); assert_eq!(speaker.spoken_count(), 0);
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
        assert_eq!(speaker.last_spoken(), None); assert_eq!(speaker.spoken_count(), 0);
    }
}
