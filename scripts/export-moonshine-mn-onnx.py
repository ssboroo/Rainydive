#!/usr/bin/env python3
"""Export orgilj/moonshine-mn to int8 ONNX encoder/decoder graphs for Rainydive.

This is a cleaned, reproducible version of the legacy setup/export.py flow:
  1. Download (or reuse) the Hugging Face checkpoint.
  2. Patch Moonshine RoPE so ONNX export stays in rank-4 Gather ops.
  3. Export encoder (`audio` -> `out`) and decoder (`ids`, `memory` -> `out`).
  4. Dynamically quantize MatMul/Gemm weights to int8.
  5. Copy the custom SentencePiece tokenizer (`mn_bpe.model`, vocab 2003).

End users never need Python: Rainydive loads the exported files with `ort`.
"""

from __future__ import annotations

import argparse
import hashlib
import shutil
import sys
from pathlib import Path

TOKENIZER_SHA256 = "a23510d1ccd07f7219758f14f32eca9b542e9af6c7c03f6e16c25d898dac4107"
REPO_ID = "orgilj/moonshine-mn"


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def download_checkpoint(dest: Path) -> None:
    from huggingface_hub import snapshot_download

    dest.mkdir(parents=True, exist_ok=True)
    snapshot_download(repo_id=REPO_ID, local_dir=str(dest), local_dir_use_symlinks=False)


def patch_rotary() -> None:
    import torch
    import transformers.models.moonshine.modeling_moonshine as mm

    def rotary(q, k, cos, sin, position_ids=None, unsqueeze_dim=1):
        n = int(cos.shape[-1])
        index = torch.arange(n, device=q.device) // 2
        a = cos.unsqueeze(unsqueeze_dim).index_select(-1, index)
        b = sin.unsqueeze(unsqueeze_dim).index_select(-1, index)
        flip = torch.tensor([i ^ 1 for i in range(n)], device=q.device)
        sign = torch.tensor([-1.0, 1.0] * (n // 2), device=q.device, dtype=q.dtype)

        def apply(x):
            y = x[..., :n]
            return torch.cat((y * a + y.index_select(-1, flip) * sign * b, x[..., n:]), -1)

        return apply(q), apply(k)

    mm.apply_rotary_pos_emb = rotary


def export_pack(model_dir: Path, out_dir: Path) -> None:
    import numpy as np
    import onnxruntime as ort
    import torch
    from onnxruntime.quantization import QuantType, quantize_dynamic
    from transformers import MoonshineForConditionalGeneration

    patch_rotary()
    model = MoonshineForConditionalGeneration.from_pretrained(
        str(model_dir), attn_implementation="eager"
    ).eval()
    model.config.use_cache = False

    class Encoder(torch.nn.Module):
        def __init__(self) -> None:
            super().__init__()
            self.enc = model.model.encoder

        def forward(self, x):
            return self.enc(input_values=x, return_dict=False)[0]

    class Decoder(torch.nn.Module):
        def __init__(self) -> None:
            super().__init__()
            self.dec = model.model.decoder
            self.proj = model.get_output_embeddings()

        def forward(self, tokens, memory):
            hidden = self.dec(
                input_ids=tokens,
                encoder_hidden_states=memory,
                use_cache=False,
                return_dict=False,
            )[0]
            return self.proj(hidden[:, -1, :])

    out_dir.mkdir(parents=True, exist_ok=True)
    encoder = Encoder().eval()
    decoder = Decoder().eval()

    def export(name: str, module: torch.nn.Module, args, input_names, axes) -> Path:
        fp32 = out_dir / f"{name}.fp32.onnx"
        int8 = out_dir / f"{name}.int8.onnx"
        torch.onnx.export(
            module,
            args,
            str(fp32),
            input_names=input_names,
            output_names=["out"],
            dynamic_axes=axes,
            opset_version=17,
        )
        quantize_dynamic(
            str(fp32),
            str(int8),
            weight_type=QuantType.QInt8,
            op_types_to_quantize=["MatMul", "Gemm"],
        )
        fp32.unlink(missing_ok=True)
        return int8

    with torch.no_grad():
        audio = torch.randn(1, 32_000)
        memory = encoder(audio)
        export(
            "enc",
            encoder,
            (audio,),
            ["audio"],
            {"audio": {1: "samples"}, "out": {1: "steps"}},
        )
        export(
            "dec",
            decoder,
            (torch.tensor([[1, 3, 4]]), memory),
            ["ids", "memory"],
            {"ids": {1: "length"}, "memory": {1: "steps"}},
        )

    tokenizer_src = model_dir / "mn_bpe.model"
    tokenizer_dst = out_dir / "mn_bpe.model"
    shutil.copy2(tokenizer_src, tokenizer_dst)
    actual = sha256_file(tokenizer_dst)
    if actual != TOKENIZER_SHA256:
        raise SystemExit(f"mn_bpe.model SHA-256 mismatch: {actual}")

    encoder_sess = ort.InferenceSession(str(out_dir / "enc.int8.onnx"), providers=["CPUExecutionProvider"])
    decoder_sess = ort.InferenceSession(str(out_dir / "dec.int8.onnx"), providers=["CPUExecutionProvider"])
    for samples in (24_000, 48_000):
        encoded = encoder_sess.run(None, {"audio": np.zeros((1, samples), np.float32)})[0]
        for length in (1, 2, 8):
            logits = decoder_sess.run(
                None,
                {
                    "ids": np.ones((1, length), np.int64),
                    "memory": encoded,
                },
            )[0]
            if logits.shape != (1, 2003) or not np.isfinite(logits).all():
                raise SystemExit(f"Unexpected decoder logits shape {logits.shape}")
    print(f"Exported Moonshine MN ONNX pack to {out_dir}")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model-dir", type=Path, default=Path("models-src/moonshine-mn"))
    parser.add_argument("--out", type=Path, default=Path("src-tauri/sidecar-bundle/models/moonshine-mn"))
    parser.add_argument("--skip-download", action="store_true")
    args = parser.parse_args()

    if not args.skip_download or not (args.model_dir / "mn_bpe.model").is_file():
        download_checkpoint(args.model_dir)
    export_pack(args.model_dir, args.out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
