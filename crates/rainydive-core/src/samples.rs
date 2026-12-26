// Opt-in local collection. Only exact public prompts are eligible. No raw ASR
// transcript, device data, account, window title or user identifier is stored.
use crate::{encode_wav_16k_mono, secret::{protect_bytes, unprotect_bytes}, simple::{self, Task}, Intent};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Serialize;
use std::{fs, io::Write, path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicUsize, Ordering}, mpsc}};

const LIMIT: usize = 16;
const CONSENT: &str = "local-commands-v1";
type Answer<T> = Result<T, String>;

struct Clip {
    generation: usize,
    task: Task,
    prompt: &'static str,
    pcm: Vec<f32>,
}

#[derive(Serialize)]
pub struct Info {
    enabled: bool,
    counts: Vec<(&'static str, usize)>,
    limit: usize,
    warning: Option<String>,
}

struct Inner {
    dir: PathBuf,
    generation: AtomicUsize,
    lock: Mutex<Option<String>>,
    enabled_at: Mutex<Option<std::time::Instant>>,
}

pub struct Bank {
    inner: Arc<Inner>,
    tx: mpsc::SyncSender<Clip>,
}

fn error(e: impl std::fmt::Display) -> String { e.to_string() }

fn files(dir: &Path) -> Answer<Vec<PathBuf>> {
    if !dir.exists() { return Ok(vec![]); }
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir).map_err(error)? {
        let entry = entry.map_err(error)?;
        if entry.file_type().map_err(error)?.is_file()
            && entry.path().extension().is_some_and(|s| s == "rdclip") {
            paths.push(entry.path());
        }
    }
    Ok(paths)
}

// Reject clipped signals, silence, short clicks, long segments and steady noise.
// Keep a short margin rather than the whole microphone pre-roll and hangover.
fn crop(pcm: &[f32]) -> Option<&[f32]> {
    if !(4800..=88000).contains(&pcm.len()) || pcm.iter().any(|x| !x.is_finite())
        || pcm.iter().filter(|x| x.abs() >= 0.995).count() > pcm.len() / 100 {
        return None;
    }
    let power: Vec<f32> = pcm.as_chunks::<320>().0.iter()
        .map(|w| w.iter().map(|v| v*v).sum::<f32>() / 320.0).collect();
    let peak = power.iter().copied().fold(0.0, f32::max);
    if peak < 0.0004 { return None; }
    let voiced = |v: &f32| *v > peak * 0.012;
    let first = power.iter().position(voiced)?;
    let last = power.iter().rposition(voiced)?;
    let n = power.iter().filter(|v| voiced(v)).count();
    if n < 12 || last - first > 190 || n * 10 > power.len() * 9 { return None; }
    Some(&pcm[first.saturating_sub(3)*320..((last+4)*320).min(pcm.len())])
}

impl Inner {
    fn store(&self, clip: Clip) -> Answer<()> {
        let Some(pcm) = crop(&clip.pcm) else { return Ok(()) };
        let mut guard = self.lock.lock().map_err(error)?;
        if clip.generation & 1 == 0 || self.generation.load(Ordering::Acquire) != clip.generation {
            return Ok(());
        }
        let dir = self.dir.join(clip.task.id);
        let existing = files(&dir)?;
        if existing.len() >= LIMIT { return Ok(()); }
        let wav = encode_wav_16k_mono(pcm);
        let data = serde_json::json!({
            "schema": 1, "intent": clip.task.id, "prompt": clip.prompt,
            "label_source": "automatic_unverified", "wav_base64": STANDARD.encode(wav)
        }).to_string();
        for path in existing {
            let (plain, _) = unprotect_bytes(&fs::read_to_string(path).map_err(error)?).map_err(error)?;
            if plain == data.as_bytes() { return Ok(()); }
        }
        let encrypted = protect_bytes(data.as_bytes()).map_err(error)?;
        fs::create_dir_all(&dir).map_err(error)?;
        let path = dir.join(format!("{}.rdclip", uuid::Uuid::new_v4()));
        fs::write(path, encrypted).map_err(error)?;
        *guard = None;
        Ok(())
    }
}

impl Bank {
    pub fn new(dir: PathBuf) -> Self {
        let opted = fs::read_to_string(dir.join("consent")).is_ok_and(|s| s == CONSENT);
        let inner = Arc::new(Inner { dir, generation: AtomicUsize::new(usize::from(opted)), lock: Mutex::new(None), enabled_at: Mutex::new(None) });
        let (tx, rx) = mpsc::sync_channel(2);
        let worker = Arc::clone(&inner);
        std::thread::spawn(move || {
            while let Ok(clip) = rx.recv() {
                if let Err(e) = worker.store(clip) {
                    if let Ok(mut guard) = worker.lock.lock() { *guard = Some(e); }
                }
            }
        });
        Self { inner, tx }
    }

    pub fn generation(&self) -> usize { self.inner.generation.load(Ordering::Acquire) }

    pub fn offer(&self, generation: usize, text: &str, intent: &Intent, pcm: Vec<f32>) {
        if generation & 1 == 0 || generation != self.generation() { return; }
        // Exclude speech whose pre-roll may precede consent.
        let Ok(start) = self.inner.enabled_at.try_lock() else { return };
        if start.is_some_and(|t| t.elapsed().as_secs_f32() < pcm.len() as f32 / 16000.0 + 0.5) {
            return;
        }
        let normalized = crate::intent::normalize_mn(text);
        let key = normalized.trim_end_matches(['.', '!', ',', '…', ' ']);
        let Some(task) = simple::lookup(key) else { return };
        if &task.intent() != intent { return; }
        if let Some(&prompt) = task.forms.iter().find(|&&s| s == key) {
            let _ = self.tx.try_send(Clip { generation, task, prompt, pcm });
        }
    }

    pub fn configure(&self, enabled: bool, clear: bool) -> Answer<()> {
        let mut guard = self.inner.lock.lock().map_err(error)?;
        let path = self.inner.dir.join("consent");
        let current = self.generation();
        if clear || !enabled {
            self.inner.generation.store((current | 1) + 1, Ordering::Release);
            if path.exists() { fs::remove_file(path).map_err(error)?; }
        } else if current & 1 == 0 {
            fs::create_dir_all(&self.inner.dir).map_err(error)?;
            fs::write(path, CONSENT).map_err(error)?;
            *self.inner.enabled_at.lock().map_err(error)? = Some(std::time::Instant::now());
            self.inner.generation.store(current + 1, Ordering::Release);
        }
        if clear {
            for t in simple::TASKS {
                for file in files(&self.inner.dir.join(t.id))? { fs::remove_file(file).map_err(error)?; }
            }
        }
        *guard = None;
        Ok(())
    }

    pub fn info(&self) -> Answer<Info> {
        let warning = self.inner.lock.lock().map_err(error)?.clone();
        let mut counts = vec![];
        for t in simple::TASKS {
            counts.push((t.forms[0], files(&self.inner.dir.join(t.id))?.len()));
        }
        Ok(Info { enabled: self.generation() & 1 == 1, counts, limit: LIMIT, warning })
    }

    // Only an explicit export click may create a portable, unencrypted dataset.
    pub fn export(&self, downloads: &Path) -> Answer<String> {
        let _guard = self.inner.lock.lock().map_err(error)?;
        let path = downloads.join(format!("Rainydive-{}.jsonl", uuid::Uuid::new_v4()));
        let mut out = Vec::new();
        for task in simple::TASKS {
            for file in files(&self.inner.dir.join(task.id))?.into_iter().take(LIMIT) {
                let stored = fs::read_to_string(file).map_err(error)?;
                let (plain, legacy) = unprotect_bytes(&stored).map_err(error)?;
                if legacy { return Err("Баталгаагүй бичлэг байна.".into()); }
                out.extend_from_slice(&plain);
                out.push(b'\n');
            }
        }
        if out.is_empty() { return Err("Хадгалсан дээж алга.".into()); }
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(error)?;
        if let Err(e) = file.write_all(&out) {
            drop(file);
            let _ = fs::remove_file(&path);
            return Err(error(e));
        }
        Ok(path.display().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(generation: usize) -> Clip {
        let mut pcm = vec![0.0; 24000];
        for (i, v) in pcm[4000..14500].iter_mut().enumerate() {
            *v = (i as f32 * 0.13).sin() * 0.4;
        }
        let task = simple::TASKS[0];
        Clip { generation, task, prompt: task.forms[0], pcm }
    }

    #[test]
    fn opt_in_duplicates_revoke_clear_and_export() {
        let dir = tempfile::tempdir().unwrap();
        let b = Bank::new(dir.path().join("bank"));
        assert!(!b.info().unwrap().enabled);
        b.inner.store(clip(0)).unwrap();
        assert_eq!(b.info().unwrap().counts[0].1, 0);
        b.configure(true, false).unwrap();
        let g = b.generation();
        b.inner.store(clip(g)).unwrap();
        b.inner.store(clip(g)).unwrap();
        assert_eq!(b.info().unwrap().counts[0].1, 1);
        let path = b.export(dir.path()).unwrap();
        let json: serde_json::Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(json["intent"], "calculator");
        let audio = STANDARD.decode(json["wav_base64"].as_str().unwrap()).unwrap();
        assert!(audio.starts_with(b"RIFF"));
        b.configure(false, true).unwrap();
        b.configure(true, false).unwrap();
        b.inner.store(clip(g)).unwrap();
        assert_eq!(b.info().unwrap().counts[0].1, 0);
    }

    #[test]
    fn quality_filters_and_private_text() {
        assert!(crop(&vec![0.0; 32000]).is_none());
        assert!(crop(&vec![0.4; 32000]).is_none());
        assert!(crop(&vec![1.0; 32000]).is_none());
        for text in ["бич нууц үг", "тооны машин нээ 123", "файл хай", "сайн байна уу"] {
            assert!(simple::lookup(text).is_none());
        }
    }
}
