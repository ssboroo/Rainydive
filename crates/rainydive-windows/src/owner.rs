// Optional local inference using SpeechBrain ECAPA-TDNN (VoxCeleb),
// ONNX conversion by kenrunio/transcriber-speaker-onnx, Apache-2.0.
// Voice similarity is a convenience filter, not authentication.
use crate::sonur_tts::ensure_ort_env;
use ort::{session::Session, value::Tensor};
use rainydive_core::secret::{protect_bytes, unprotect_bytes};
use std::{fs, path::Path, sync::{Mutex, OnceLock}};

static SESSION: OnceLock<Mutex<Option<Session>>> = OnceLock::new();
const MODEL: &str = "ecapa-any-length.onnx";
const PROFILE: &str = "speaker-ecapa-v1.dat";
const DIM: usize = 192;

fn err(e: impl std::fmt::Display) -> String { e.to_string() }

fn unit(mut vector: Vec<f32>) -> Result<Vec<f32>, String> {
    let norm = vector.iter().map(|x| x*x).sum::<f32>().sqrt();
    if vector.len() != DIM || !norm.is_finite() || norm < 0.00001 {
        return Err("Хоолойн шинж чанарыг тодорхойлж чадсангүй.".into());
    }
    for x in &mut vector { *x /= norm; }
    Ok(vector)
}

fn similarity(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x,y)| x*y).sum()
}

fn extract(root: &Path, samples: &[f32]) -> Result<Vec<f32>, String> {
    let mut slot = SESSION.get_or_init(|| Mutex::new(None)).lock().map_err(err)?;
    if slot.is_none() {
        let path = root.join(MODEL);
        if !path.is_file() { return Err("Эзний хоолой таних загварыг эхлээд татна уу.".into()); }
        if !rainydive_core::verify_sha256(&path, SHA256).map_err(err)? { return Err("Загвар гэмтсэн байна.".into()); }
        let env = ensure_ort_env()?;
        *slot = Some(Session::builder(env).map_err(err)?.with_intra_threads(2).map_err(err)?
            .commit_from_file(&path).map_err(err)?);
    }
    let model = slot.as_mut().ok_or("Загвар ачаалагдаагүй.")?;
    let wav = Tensor::<f32>::from_array(([1usize, samples.len()], samples.to_vec())).map_err(err)?;
    let lens = Tensor::<f32>::from_array(([1usize], vec![1.0])).map_err(err)?;
    let outputs = model.run(ort::inputs!["wav" => wav, "lens" => lens]).map_err(err)?;
    let (_, data) = outputs[0].try_extract_tensor::<f32>().map_err(err)?;
    unit(data.to_vec())
}

fn vectors(root: &Path) -> Result<Vec<Vec<f32>>, String> {
    let stored = match fs::read_to_string(root.join(PROFILE)) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(err(e)),
    };
    let (raw, migrated) = unprotect_bytes(&stored).map_err(err)?;
    if migrated || raw.is_empty() || !raw.len().is_multiple_of(DIM*4) || raw.len() > DIM*4*3 {
        return Err("Хоолойн профайл гэмтсэн байна. Дахин бүртгэнэ үү.".into());
    }
    raw.as_chunks::<{DIM*4}>().0.iter().map(|v| {
        unit(v.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect())
    }).collect()
}

fn matches(reference: &[Vec<f32>], probe: &[f32]) -> bool {
    reference.iter().filter(|v| similarity(v, probe) >= 0.40).count() >= 2
}

pub fn accept(root: &Path, samples: &[f32]) -> Result<Option<bool>, String> {
    let refs = vectors(root)?;
    if refs.len() < 3 { return Ok(None); }
    let Some(voice) = voiced(samples) else { return Ok(Some(false)); };
    Ok(Some(matches(&refs, &extract(root, voice)?)))
}

fn voiced(samples: &[f32]) -> Option<&[f32]> {
    let loud = |frame: &[f32; 320]| frame.iter().any(|s| s.abs() > 0.025);
    let begin = samples.as_chunks::<320>().0.iter().position(loud)? * 320;
    let end = (samples.as_chunks::<320>().0.iter().rposition(loud)? + 1) * 320;
    if end - begin < 8000 { return None; }
    Some(&samples[begin.saturating_sub(800)..end.min(begin + 64000)])
}

pub fn enroll(root: &Path, pcm: &[f32]) -> Result<(), String> {
    let mut refs = vectors(root)?;
    if refs.len() >= 3 { return Err("Эхлээд хуучин профайлыг арилгана уу.".into()); }
    let voice = voiced(pcm).ok_or("Дээж хэт богино байна.")?;
    if voice.len() < 16000 { return Err("Нэг секундээс урт өгүүлбэр хэлнэ үү.".into()); }
    let print = extract(root, voice)?;
    if refs.iter().any(|v| similarity(v, &print) < 0.35) {
        return Err("Өмнөх дээжтэй таарахгүй байна. Чимээгүй газар дахин хэлнэ үү.".into());
    }
    refs.push(print);
    let bytes: Vec<_> = refs.into_iter().flatten().flat_map(f32::to_le_bytes).collect();
    let protected = protect_bytes(&bytes).map_err(err)?;
    fs::write(root.join(PROFILE), protected).map_err(err)
}

pub fn status(root: &Path) -> Result<(bool, usize), String> {
    Ok((root.join(MODEL).is_file(), vectors(root)?.len()))
}

pub fn erase(root: &Path) -> Result<(), String> {
    let path = root.join(PROFILE);
    if path.exists() { fs::remove_file(path).map_err(err)?; }
    Ok(())
}

#[test]
fn multiple_speaker_references_required() {
    let mut probe = vec![0.0; DIM];
    probe[0] = 1.0;
    let mut other = vec![0.0; DIM];
    other[1] = 1.0;
    let refs = [probe.clone(), probe.clone(), other.clone()];
    assert!(matches(&refs, &probe));
    assert!(!matches(&refs, &other));
    assert!(unit(vec![0.0; DIM]).is_err());
    assert!(voiced(&vec![0.0; 32000]).is_none());
}

const SHA256: &str = "700b63064ee98981186f59f247d28e56f7f6ab265d8b50ebb450db5a8ce21dc7";
pub fn download(root: &Path, token: &rainydive_core::CancelToken) -> Result<(), String> {
    use std::io::{Read, Write};
    fs::create_dir_all(root).map_err(err)?;
    let path = root.join(MODEL);
    if path.is_file() && rainydive_core::verify_sha256(&path, SHA256).map_err(err)? {
        return Ok(());
    }
    let tmp = root.join("speaker.onnx.part");
    let transfer = || -> Result<(), String> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(std::time::Duration::from_secs(300))).build().into();
        let mut response = agent.get("https://huggingface.co/kenrunio/transcriber-speaker-onnx/resolve/main/ecapa-any-length.onnx")
            .call().map_err(err)?;
        let mut reader = response.body_mut().as_reader();
        let mut output = fs::File::create(&tmp).map_err(err)?;
        let mut block = [0_u8; 65536];
        let mut total = 0;
        loop {
            if token.is_cancelled() { return Err("Цуцаллаа.".into()); }
            let n = reader.read(&mut block).map_err(err)?;
            if n == 0 { break; }
            total += n;
            if total > 100_000_000 { return Err("Файлын хэмжээ буруу.".into()); }
            output.write_all(&block[..n]).map_err(err)?;
        }
        drop(output);
        if !rainydive_core::verify_sha256(&tmp, SHA256).map_err(err)? {
            return Err("Хоолой таних загварын хяналтын нийлбэр зөрөв.".into());
        }
        fs::rename(&tmp, &path).map_err(err)
    };
    let result = transfer();
    if result.is_err() { let _ = fs::remove_file(tmp); }
    result
}
