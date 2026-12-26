//! Moonshine MN tokenizer, greedy decoding helpers, and model-pack layout.
//!
//! `orgilj/moonshine-mn` uses a custom SentencePiece BPE tokenizer (`mn_bpe.model`)
//! with vocab size 2003:
//! - id 0: blank / unk slot used by the original trainer
//! - id 1: BOS / decoder start
//! - id 2: EOS / PAD
//! - ids 3..: SentencePiece pieces (`piece_id = token_id - 3`)

use std::fs;
use std::path::{Path, PathBuf};

use thiserror::Error;

/// Catalog id of the optional Moonshine Mongolian ONNX model.
pub const MOONSHINE_MODEL_ID: &str = "moonshine-mn";
/// Directory name that holds the Moonshine encoder, decoder, and tokenizer.
pub const MOONSHINE_DIR_NAME: &str = "moonshine-mn";
pub const MOONSHINE_ENCODER_FILE: &str = "enc.int8.onnx";
pub const MOONSHINE_DECODER_FILE: &str = "dec.int8.onnx";
pub const MOONSHINE_TOKENIZER_FILE: &str = "mn_bpe.model";
pub const MOONSHINE_TOKENIZER_URL: &str =
    "https://huggingface.co/orgilj/moonshine-mn/resolve/main/mn_bpe.model";
pub const MOONSHINE_TOKENIZER_SHA256: &str =
    "a23510d1ccd07f7219758f14f32eca9b542e9af6c7c03f6e16c25d898dac4107";
/// Optional env var pointing at a folder that already contains exported ONNX files.
pub const MOONSHINE_ONNX_DIR_ENV: &str = "RAINYDIVE_MOONSHINE_ONNX_DIR";

pub const MOONSHINE_VOCAB_SIZE: usize = 2003;
pub const MOONSHINE_SP_OFFSET: u32 = 3;
pub const MOONSHINE_BOS_ID: u32 = 1;
pub const MOONSHINE_EOS_ID: u32 = 2;
pub const MOONSHINE_PAD_ID: u32 = 2;
pub const MOONSHINE_MAX_LENGTH: usize = 194;
pub const MOONSHINE_HIDDEN_SIZE: usize = 416;
pub const MOONSHINE_SAMPLE_RATE: u32 = 16_000;

const SP_SPACE: char = '\u{2581}';

#[derive(Debug, Error)]
pub enum MoonshineTokenizerError {
    #[error("Moonshine tokenizer файл уншиж чадсангүй: {0}")]
    Io(#[from] std::io::Error),
    #[error("Moonshine SentencePiece загвар буруу байна: {0}")]
    Parse(String),
}

/// Required relative files for a complete Moonshine MN ONNX pack.
pub fn moonshine_pack_files() -> [&'static str; 3] {
    [
        MOONSHINE_ENCODER_FILE,
        MOONSHINE_DECODER_FILE,
        MOONSHINE_TOKENIZER_FILE,
    ]
}

/// Resolve a Moonshine pack directory from user models, bundled dirs, or an env override.
pub fn resolve_moonshine_pack_dir(models_dir: &Path, bundled_dirs: &[PathBuf]) -> Option<PathBuf> {
    if let Ok(env_dir) = std::env::var(MOONSHINE_ONNX_DIR_ENV) {
        let p = PathBuf::from(env_dir.trim());
        if moonshine_pack_complete(&p) {
            return Some(p);
        }
    }
    let mut candidates = vec![
        models_dir.join(MOONSHINE_DIR_NAME),
        models_dir.to_path_buf(),
    ];
    for dir in bundled_dirs {
        candidates.push(dir.join(MOONSHINE_DIR_NAME));
        candidates.push(dir.clone());
    }
    candidates
        .into_iter()
        .find(|dir| moonshine_pack_complete(dir))
}

pub fn moonshine_pack_complete(dir: &Path) -> bool {
    moonshine_pack_files().iter().all(|name| {
        fs::metadata(dir.join(name))
            .map(|m| m.is_file() && m.len() > 0)
            .unwrap_or(false)
    })
}

pub fn moonshine_pack_size_bytes(dir: &Path) -> u64 {
    moonshine_pack_files()
        .iter()
        .filter_map(|name| fs::metadata(dir.join(name)).ok().map(|m| m.len()))
        .sum()
}

/// Minimal SentencePiece BPE decoder for `mn_bpe.model`.
#[derive(Debug, Clone)]
pub struct MoonshineTokenizer {
    pieces: Vec<String>,
}

impl MoonshineTokenizer {
    pub fn from_file(path: &Path) -> Result<Self, MoonshineTokenizerError> {
        let bytes = fs::read(path)?;
        Self::from_sentencepiece_bytes(&bytes)
    }

    pub fn from_sentencepiece_bytes(bytes: &[u8]) -> Result<Self, MoonshineTokenizerError> {
        let pieces = parse_sentencepiece_pieces(bytes)?;
        if pieces.len() + MOONSHINE_SP_OFFSET as usize != MOONSHINE_VOCAB_SIZE {
            return Err(MoonshineTokenizerError::Parse(format!(
                "vocab size таарахгүй (pieces={}, expected {})",
                pieces.len(),
                MOONSHINE_VOCAB_SIZE - MOONSHINE_SP_OFFSET as usize
            )));
        }
        Ok(Self { pieces })
    }

    /// Test helper that skips protobuf parsing.
    pub fn from_pieces(pieces: Vec<String>) -> Self {
        Self { pieces }
    }

    pub fn vocab_size(&self) -> usize {
        self.pieces.len() + MOONSHINE_SP_OFFSET as usize
    }

    pub fn piece_count(&self) -> usize {
        self.pieces.len()
    }

    pub fn id_to_piece(&self, token_id: u32) -> Option<&str> {
        if token_id < MOONSHINE_SP_OFFSET {
            return None;
        }
        self.pieces
            .get((token_id - MOONSHINE_SP_OFFSET) as usize)
            .map(String::as_str)
    }

    /// Decode token ids using the same rules as `MnBPETokenizer.decode_ids`.
    pub fn decode_ids(&self, ids: &[u32]) -> String {
        let mut raw = String::new();
        for &id in ids {
            if id == MOONSHINE_EOS_ID {
                break;
            }
            if id < MOONSHINE_SP_OFFSET {
                continue;
            }
            if let Some(piece) = self.id_to_piece(id) {
                if piece == "<blank>" || piece == "<unk>" || piece == "<s>" || piece == "</s>" {
                    continue;
                }
                raw.push_str(piece);
            }
        }
        raw.replace(SP_SPACE, " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Greedy next-token helper used by the ONNX decoder loop and unit tests.
pub fn greedy_argmax(logits: &[f32]) -> Option<u32> {
    logits
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(idx, _)| idx as u32)
}

/// Apply a simple EOS / max-length stop to a growing greedy hypothesis.
pub fn greedy_decode_tokens<F>(max_length: usize, mut next_logits: F) -> Vec<u32>
where
    F: FnMut(&[u32]) -> Vec<f32>,
{
    let mut ids = vec![MOONSHINE_BOS_ID];
    let limit = max_length.clamp(2, MOONSHINE_MAX_LENGTH);
    while ids.len() < limit {
        let logits = next_logits(&ids);
        let Some(next) = greedy_argmax(&logits) else {
            break;
        };
        ids.push(next);
        if next == MOONSHINE_EOS_ID {
            break;
        }
    }
    ids
}

fn parse_sentencepiece_pieces(bytes: &[u8]) -> Result<Vec<String>, MoonshineTokenizerError> {
    let mut pieces = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let (key, next) = read_varint(bytes, i)?;
        i = next;
        let field = (key >> 3) as u32;
        let wire = (key & 0x7) as u8;
        match wire {
            0 => {
                let (_, next) = read_varint(bytes, i)?;
                i = next;
            }
            1 => {
                i = i
                    .checked_add(8)
                    .ok_or_else(|| parse_err("truncated fixed64"))?;
                if i > bytes.len() {
                    return Err(parse_err("truncated fixed64"));
                }
            }
            2 => {
                let (len, next) = read_varint(bytes, i)?;
                i = next;
                let end = i
                    .checked_add(len as usize)
                    .ok_or_else(|| parse_err("truncated length-delimited field"))?;
                if end > bytes.len() {
                    return Err(parse_err("truncated length-delimited field"));
                }
                if field == 1 {
                    pieces.push(parse_piece_message(&bytes[i..end])?);
                }
                i = end;
            }
            5 => {
                i = i
                    .checked_add(4)
                    .ok_or_else(|| parse_err("truncated fixed32"))?;
                if i > bytes.len() {
                    return Err(parse_err("truncated fixed32"));
                }
            }
            _ => return Err(parse_err(format!("unsupported wire type {wire}"))),
        }
    }
    if pieces.is_empty() {
        return Err(parse_err("SentencePiece pieces олдсонгүй"));
    }
    Ok(pieces)
}

fn parse_piece_message(bytes: &[u8]) -> Result<String, MoonshineTokenizerError> {
    let mut i = 0;
    let mut piece = None;
    while i < bytes.len() {
        let (key, next) = read_varint(bytes, i)?;
        i = next;
        let field = (key >> 3) as u32;
        let wire = (key & 0x7) as u8;
        match wire {
            0 => {
                let (_, next) = read_varint(bytes, i)?;
                i = next;
            }
            1 => {
                i = i
                    .checked_add(8)
                    .ok_or_else(|| parse_err("truncated piece fixed64"))?;
            }
            2 => {
                let (len, next) = read_varint(bytes, i)?;
                i = next;
                let end = i
                    .checked_add(len as usize)
                    .ok_or_else(|| parse_err("truncated piece bytes"))?;
                if end > bytes.len() {
                    return Err(parse_err("truncated piece bytes"));
                }
                if field == 1 {
                    piece = Some(
                        std::str::from_utf8(&bytes[i..end])
                            .map_err(|e| parse_err(format!("piece utf-8: {e}")))?
                            .to_string(),
                    );
                }
                i = end;
            }
            5 => {
                i = i
                    .checked_add(4)
                    .ok_or_else(|| parse_err("truncated piece fixed32"))?;
            }
            _ => return Err(parse_err(format!("unsupported piece wire type {wire}"))),
        }
    }
    piece.ok_or_else(|| parse_err("SentencePiece piece string missing"))
}

fn read_varint(bytes: &[u8], mut i: usize) -> Result<(u64, usize), MoonshineTokenizerError> {
    let mut shift = 0;
    let mut value = 0u64;
    loop {
        if i >= bytes.len() {
            return Err(parse_err("truncated varint"));
        }
        let b = bytes[i];
        i += 1;
        value |= u64::from(b & 0x7f) << shift;
        if b & 0x80 == 0 {
            return Ok((value, i));
        }
        shift += 7;
        if shift > 63 {
            return Err(parse_err("varint too long"));
        }
    }
}

fn parse_err(msg: impl Into<String>) -> MoonshineTokenizerError {
    MoonshineTokenizerError::Parse(msg.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_tokenizer() -> MoonshineTokenizer {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("testdata/mn_bpe.model");
        MoonshineTokenizer::from_file(&path).expect("mn_bpe.model fixture")
    }

    #[test]
    fn parses_moonshine_mn_sentencepiece_vocab() {
        let tok = fixture_tokenizer();
        assert_eq!(tok.piece_count(), 2000);
        assert_eq!(tok.vocab_size(), MOONSHINE_VOCAB_SIZE);
        assert_eq!(tok.id_to_piece(3), Some("<blank>"));
        assert_eq!(tok.id_to_piece(4), Some("<unk>"));
        assert_eq!(tok.id_to_piece(5), Some("▁б"));
        assert_eq!(tok.decode_ids(&[1, 5, 2]), "б");
    }

    #[test]
    fn decode_ids_skips_special_tokens_and_stops_at_eos() {
        let tok = MoonshineTokenizer::from_pieces(vec![
            "<blank>".into(),
            "<unk>".into(),
            "▁сайн".into(),
            "▁байна".into(),
            "▁уу".into(),
        ]);
        // ids: bos, ▁сайн (5), ▁байна (6), ▁уу (7), eos, ignored tail
        let text = tok.decode_ids(&[1, 5, 6, 7, 2, 5]);
        assert_eq!(text, "сайн байна уу");
        assert_eq!(tok.decode_ids(&[1, 2]), "");
        assert_eq!(tok.decode_ids(&[0, 1, 3, 4]), "");
    }

    #[test]
    fn greedy_decode_stops_on_eos_and_max_length() {
        let tokens = greedy_decode_tokens(8, |ids| {
            let mut logits = vec![0.0; 8];
            let next = match ids.len() {
                1 => 5,
                2 => 6,
                _ => MOONSHINE_EOS_ID,
            };
            logits[next as usize] = 1.0;
            logits
        });
        assert_eq!(tokens, vec![MOONSHINE_BOS_ID, 5, 6, MOONSHINE_EOS_ID]);

        let capped = greedy_decode_tokens(4, |_| {
            let mut logits = vec![0.0; 6];
            logits[4] = 3.0;
            logits
        });
        assert_eq!(capped.len(), 4);
        assert_eq!(capped[0], MOONSHINE_BOS_ID);
        assert!(capped.iter().skip(1).all(|&id| id == 4));
    }

    #[test]
    fn moonshine_pack_requires_encoder_decoder_and_tokenizer() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!moonshine_pack_complete(dir.path()));
        fs::write(dir.path().join(MOONSHINE_ENCODER_FILE), b"enc").unwrap();
        fs::write(dir.path().join(MOONSHINE_DECODER_FILE), b"dec").unwrap();
        assert!(!moonshine_pack_complete(dir.path()));
        fs::write(dir.path().join(MOONSHINE_TOKENIZER_FILE), b"tok").unwrap();
        assert!(moonshine_pack_complete(dir.path()));
        assert_eq!(moonshine_pack_size_bytes(dir.path()), 9);
    }
}
