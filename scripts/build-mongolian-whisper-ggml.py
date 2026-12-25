#!/usr/bin/env python3
"""
Build the verified Mongolian fine-tuned Whisper GGML model (Blgn94/whisper-small-mn-v3)
for RAINYDIVE offline speech recognition.

Zero-PyTorch converter: requires only numpy and safetensors.
Usage:
  python scripts/build-mongolian-whisper-ggml.py \
    --out src-tauri/sidecar-bundle/models/ggml-whisper-small-mn-q5_0.bin \
    --quantize-bin path/to/whisper-quantize.exe
"""
import argparse
import hashlib
import json
import struct
import subprocess
import tempfile
import urllib.request
from pathlib import Path

import numpy as np
from safetensors.numpy import load_file

DEFAULT_REPO = "Blgn94/whisper-small-mn-v3"
MEL_FILTERS_URL = "https://raw.githubusercontent.com/openai/whisper/main/whisper/assets/mel_filters.npz"

CONV_MAP = {
    "self_attn.k_proj": "attn.key",
    "self_attn.q_proj": "attn.query",
    "self_attn.v_proj": "attn.value",
    "self_attn.out_proj": "attn.out",
    "self_attn_layer_norm": "attn_ln",
    "encoder_attn.q_proj": "cross_attn.query",
    "encoder_attn.v_proj": "cross_attn.value",
    "encoder_attn.out_proj": "cross_attn.out",
    "encoder_attn_layer_norm": "cross_attn_ln",
    "fc1": "mlp.0",
    "fc2": "mlp.2",
    "final_layer_norm": "mlp_ln",
    "encoder.layer_norm.bias": "encoder.ln_post.bias",
    "encoder.layer_norm.weight": "encoder.ln_post.weight",
    "encoder.embed_positions.weight": "encoder.positional_embedding",
    "decoder.layer_norm.bias": "decoder.ln.bias",
    "decoder.layer_norm.weight": "decoder.ln.weight",
    "decoder.embed_positions.weight": "decoder.positional_embedding",
    "decoder.embed_tokens.weight": "decoder.token_embedding.weight",
    "proj_out.weight": "decoder.proj.weight",
}


def bytes_to_unicode():
    bs = (
        list(range(ord("!"), ord("~") + 1))
        + list(range(ord("¡"), ord("¬") + 1))
        + list(range(ord("®"), ord("ÿ") + 1))
    )
    cs = bs[:]
    n = 0
    for b in range(2**8):
        if b not in bs:
            bs.append(b)
            cs.append(2**8 + n)
            n += 1
    return dict(zip(bs, [chr(x) for x in cs]))


def download_file(url: str, dest: Path):
    if dest.is_file() and dest.stat().st_size > 0:
        return
    dest.parent.mkdir(parents=True, exist_ok=True)
    print(f"Downloading {url} -> {dest}", flush=True)
    req = urllib.request.Request(url, headers={"User-Agent": "rainydive-ggml-builder/2.1"})
    with urllib.request.urlopen(req, timeout=240) as resp, open(dest, "wb") as f:
        while True:
            chunk = resp.read(1024 * 1024)
            if not chunk:
                break
            f.write(chunk)


def load_vocab(model_dir: Path) -> dict[str, int]:
    vocab_path = model_dir / "vocab.json"
    if vocab_path.is_file():
        return json.loads(vocab_path.read_text(encoding="utf-8"))
    tok_path = model_dir / "tokenizer.json"
    if tok_path.is_file():
        tok = json.loads(tok_path.read_text(encoding="utf-8"))
        return tok["model"]["vocab"]
    raise FileNotFoundError(f"Neither vocab.json nor tokenizer.json found in {model_dir}")


def convert_to_ggml(model_dir: Path, mel_filters_path: Path, out_bin: Path, use_f16: bool = True):
    hparams = json.loads((model_dir / "config.json").read_text(encoding="utf-8"))
    if "max_length" not in hparams or hparams["max_length"] is None:
        hparams["max_length"] = hparams.get("max_target_positions", 448)
    else:
        hparams["max_length"] = int(hparams["max_length"])

    n_mels = int(hparams["num_mel_bins"])
    with np.load(mel_filters_path) as f:
        filters = f[f"mel_{n_mels}"].astype(np.float32)

    tokens = load_vocab(model_dir)
    tensors = load_file(str(model_dir / "model.safetensors"))

    out_bin.parent.mkdir(parents=True, exist_ok=True)
    with open(out_bin, "wb") as fout:
        fout.write(struct.pack("i", 0x67676D6C))
        fout.write(struct.pack("i", int(hparams["vocab_size"])))
        fout.write(struct.pack("i", int(hparams["max_source_positions"])))
        fout.write(struct.pack("i", int(hparams["d_model"])))
        fout.write(struct.pack("i", int(hparams["encoder_attention_heads"])))
        fout.write(struct.pack("i", int(hparams["encoder_layers"])))
        fout.write(struct.pack("i", int(hparams["max_length"])))
        fout.write(struct.pack("i", int(hparams["d_model"])))
        fout.write(struct.pack("i", int(hparams["decoder_attention_heads"])))
        fout.write(struct.pack("i", int(hparams["decoder_layers"])))
        fout.write(struct.pack("i", n_mels))
        fout.write(struct.pack("i", 1 if use_f16 else 0))

        fout.write(struct.pack("i", filters.shape[0]))
        fout.write(struct.pack("i", filters.shape[1]))
        fout.write(filters.astype("<f4").tobytes())

        byte_decoder = {v: k for k, v in bytes_to_unicode().items()}
        fout.write(struct.pack("i", len(tokens)))
        for key, _idx in sorted(tokens.items(), key=lambda x: x[1]):
            text = bytearray([byte_decoder[c] for c in key])
            fout.write(struct.pack("i", len(text)))
            fout.write(text)

        for src_name, raw_arr in tensors.items():
            if src_name == "proj_out.weight":
                continue
            nn = src_name.split(".")[1:]
            if len(nn) > 1 and nn[1] == "layers":
                nn[1] = "blocks"
                mid = ".".join(nn[3:-1])
                if mid == "encoder_attn.k_proj":
                    mapped = "attn.key" if nn[0] == "encoder" else "cross_attn.key"
                else:
                    mapped = CONV_MAP[mid]
                name = ".".join(nn[:3] + [mapped] + nn[-1:])
            else:
                name = ".".join(nn)
                name = CONV_MAP.get(name, name)

            data = np.squeeze(raw_arr)
            if name in ("encoder.conv1.bias", "encoder.conv2.bias"):
                data = data.reshape(data.shape[0], 1)

            n_dims = len(data.shape)
            ftype = 1
            if use_f16:
                if (
                    n_dims < 2
                    or name
                    in (
                        "encoder.conv1.bias",
                        "encoder.conv2.bias",
                        "encoder.positional_embedding",
                        "decoder.positional_embedding",
                    )
                ):
                    data = data.astype("<f4")
                    ftype = 0
                else:
                    data = data.astype("<f2")
                    ftype = 1
            else:
                data = data.astype("<f4")
                ftype = 0

            name_bytes = name.encode("utf-8")
            fout.write(struct.pack("iii", n_dims, len(name_bytes), ftype))
            for i in range(n_dims):
                fout.write(struct.pack("i", data.shape[n_dims - 1 - i]))
            fout.write(name_bytes)
            fout.write(data.tobytes())

    print(f"Wrote GGML model: {out_bin} ({out_bin.stat().st_size / (1024*1024):.1f} MB)", flush=True)


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while True:
            b = f.read(1024 * 1024)
            if not b:
                break
            h.update(b)
    return h.hexdigest()


def main():
    p = argparse.ArgumentParser(description="Build Mongolian fine-tuned Whisper GGML model")
    p.add_argument("--repo", default=DEFAULT_REPO)
    p.add_argument("--work-dir", default="")
    p.add_argument("--out", required=True)
    p.add_argument("--quantize-bin", default="")
    p.add_argument("--quantize-type", default="q5_0")
    args = p.parse_args()

    out_path = Path(args.out)
    if out_path.is_file() and out_path.stat().st_size > 100_000_000:
        print(f"Model already exists: {out_path} ({out_path.stat().st_size} bytes)", flush=True)
        return

    tmp_ctx = tempfile.TemporaryDirectory(prefix="rainydive-mn-ggml-") if not args.work_dir else None
    try:
        work = Path(args.work_dir) if args.work_dir else Path(tmp_ctx.name)
        model_dir = work / "hf-model"
        base_url = f"https://huggingface.co/{args.repo}/resolve/main"

        download_file(f"{base_url}/config.json", model_dir / "config.json")
        download_file(f"{base_url}/model.safetensors", model_dir / "model.safetensors")
        try:
            download_file(f"{base_url}/vocab.json", model_dir / "vocab.json")
        except Exception:
            download_file(f"{base_url}/tokenizer.json", model_dir / "tokenizer.json")

        mel_path = work / "mel_filters.npz"
        download_file(MEL_FILTERS_URL, mel_path)

        if args.quantize_bin:
            f16_path = work / "ggml-model-f16.bin"
            convert_to_ggml(model_dir, mel_path, f16_path, use_f16=True)
            out_path.parent.mkdir(parents=True, exist_ok=True)
            print(f"Quantizing -> {out_path} ({args.quantize_type})", flush=True)
            subprocess.run([args.quantize_bin, str(f16_path), str(out_path), args.quantize_type], check=True)
        else:
            convert_to_ggml(model_dir, mel_path, out_path, use_f16=True)

        digest = sha256_file(out_path)
        print(f"Final GGML: {out_path} ({out_path.stat().st_size} bytes) sha256={digest}", flush=True)
    finally:
        if tmp_ctx is not None:
            tmp_ctx.cleanup()


if __name__ == "__main__":
    main()
