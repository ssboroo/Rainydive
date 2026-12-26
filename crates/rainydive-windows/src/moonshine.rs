//! Offline Moonshine MN ASR using int8 ONNX encoder/decoder graphs via `ort`.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use ort::session::Session;
use ort::value::Tensor;
use rainydive_core::moonshine::{
    greedy_argmax, MoonshineTokenizer, MOONSHINE_BOS_ID, MOONSHINE_DECODER_FILE,
    MOONSHINE_ENCODER_FILE, MOONSHINE_EOS_ID, MOONSHINE_MAX_LENGTH, MOONSHINE_TOKENIZER_FILE,
    MOONSHINE_VOCAB_SIZE,
};
use thiserror::Error;

use crate::ort_runtime::ensure_ort_env;

#[derive(Debug, Error)]
pub enum MoonshineError {
    #[error("{0}")]
    Message(String),
}

struct MoonshineEngine {
    encoder: Session,
    decoder: Session,
    tokenizer: MoonshineTokenizer,
    pack_dir: PathBuf,
}

static ENGINE: Mutex<Option<MoonshineEngine>> = Mutex::new(None);

fn load_engine(pack_dir: &Path) -> Result<MoonshineEngine, MoonshineError> {
    let env = ensure_ort_env().map_err(MoonshineError::Message)?;
    let encoder_path = pack_dir.join(MOONSHINE_ENCODER_FILE);
    let decoder_path = pack_dir.join(MOONSHINE_DECODER_FILE);
    let tokenizer_path = pack_dir.join(MOONSHINE_TOKENIZER_FILE);
    if !encoder_path.is_file() || !decoder_path.is_file() || !tokenizer_path.is_file() {
        return Err(MoonshineError::Message(
            "Moonshine MN ONNX файлууд дутуу байна (enc.int8.onnx, dec.int8.onnx, mn_bpe.model)"
                .into(),
        ));
    }
    let tokenizer = MoonshineTokenizer::from_file(&tokenizer_path)
        .map_err(|e| MoonshineError::Message(e.to_string()))?;
    let encoder = Session::builder(env)
        .map_err(|e| MoonshineError::Message(format!("Moonshine encoder builder: {e}")))?
        .with_intra_threads(2)
        .map_err(|e| MoonshineError::Message(format!("Moonshine encoder threads: {e}")))?
        .commit_from_file(&encoder_path)
        .map_err(|e| MoonshineError::Message(format!("Moonshine encoder ачаалж чадсангүй: {e}")))?;
    let decoder = Session::builder(env)
        .map_err(|e| MoonshineError::Message(format!("Moonshine decoder builder: {e}")))?
        .with_intra_threads(2)
        .map_err(|e| MoonshineError::Message(format!("Moonshine decoder threads: {e}")))?
        .commit_from_file(&decoder_path)
        .map_err(|e| MoonshineError::Message(format!("Moonshine decoder ачаалж чадсангүй: {e}")))?;
    Ok(MoonshineEngine {
        encoder,
        decoder,
        tokenizer,
        pack_dir: pack_dir.to_path_buf(),
    })
}

fn with_engine<T>(
    pack_dir: &Path,
    f: impl FnOnce(&mut MoonshineEngine) -> Result<T, MoonshineError>,
) -> Result<T, MoonshineError> {
    let mut slot = ENGINE
        .lock()
        .map_err(|_| MoonshineError::Message("Moonshine engine lock poisoned".into()))?;
    let reload = slot
        .as_ref()
        .map(|e| e.pack_dir != pack_dir)
        .unwrap_or(true);
    if reload {
        *slot = Some(load_engine(pack_dir)?);
    }
    f(slot.as_mut().expect("moonshine engine"))
}

fn pad_audio(pcm: &[f32]) -> Vec<f32> {
    // Moonshine expects at least a short 16 kHz window; pad very small clips with silence.
    const MIN_SAMPLES: usize = 1_600;
    if pcm.len() >= MIN_SAMPLES {
        pcm.to_vec()
    } else {
        let mut out = pcm.to_vec();
        out.resize(MIN_SAMPLES, 0.0);
        out
    }
}

/// Transcribe 16 kHz mono PCM with the Moonshine MN ONNX pack.
pub fn transcribe_moonshine_pcm(pcm: &[f32], pack_dir: &Path) -> Result<String, MoonshineError> {
    if pcm.is_empty() {
        return Ok(String::new());
    }
    with_engine(pack_dir, |engine| {
        let audio = pad_audio(pcm);
        let audio_tensor = Tensor::<f32>::from_array(([1usize, audio.len()], audio))
            .map_err(|e| MoonshineError::Message(format!("Moonshine audio tensor: {e}")))?;
        let enc_out = engine
            .encoder
            .run(ort::inputs!["audio" => audio_tensor])
            .map_err(|e| MoonshineError::Message(format!("Moonshine encoder inference: {e}")))?;
        let (mem_shape, mem_data) = enc_out[0]
            .try_extract_tensor::<f32>()
            .map_err(|e| MoonshineError::Message(format!("Moonshine encoder output: {e}")))?;
        let mem_dims: Vec<usize> = mem_shape.iter().map(|&d| d as usize).collect();
        if mem_dims.len() != 3 {
            return Err(MoonshineError::Message(format!(
                "Moonshine encoder гаралтын хэмжээ буруу: {mem_dims:?}"
            )));
        }
        let memory = mem_data.to_vec();

        let mut ids: Vec<i64> = vec![MOONSHINE_BOS_ID as i64];
        while ids.len() < MOONSHINE_MAX_LENGTH {
            let ids_tensor = Tensor::<i64>::from_array(([1usize, ids.len()], ids.clone()))
                .map_err(|e| MoonshineError::Message(format!("Moonshine ids tensor: {e}")))?;
            let mem_tensor = Tensor::<f32>::from_array((mem_dims.clone(), memory.clone()))
                .map_err(|e| MoonshineError::Message(format!("Moonshine memory tensor: {e}")))?;
            let dec_out = engine
                .decoder
                .run(ort::inputs!["ids" => ids_tensor, "memory" => mem_tensor])
                .map_err(|e| {
                    MoonshineError::Message(format!("Moonshine decoder inference: {e}"))
                })?;
            let (_shape, logits) = dec_out[0]
                .try_extract_tensor::<f32>()
                .map_err(|e| MoonshineError::Message(format!("Moonshine decoder output: {e}")))?;
            if logits.len() < MOONSHINE_VOCAB_SIZE {
                return Err(MoonshineError::Message(format!(
                    "Moonshine logits vocab таарахгүй: {}",
                    logits.len()
                )));
            }
            let last = &logits[logits.len() - MOONSHINE_VOCAB_SIZE..];
            let next = greedy_argmax(last).unwrap_or(MOONSHINE_EOS_ID);
            ids.push(next as i64);
            if next == MOONSHINE_EOS_ID {
                break;
            }
        }
        let token_ids: Vec<u32> = ids.iter().map(|&id| id as u32).collect();
        Ok(engine.tokenizer.decode_ids(&token_ids))
    })
}

pub fn moonshine_runtime_ready(pack_dir: &Path) -> Result<(), MoonshineError> {
    with_engine(pack_dir, |_| Ok(()))
}
