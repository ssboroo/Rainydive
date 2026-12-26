#!/usr/bin/env python3
"""Download and SHA-256 verify the Silero VAD ONNX model used by Rainydive."""

from __future__ import annotations

import argparse
import hashlib
import sys
import urllib.request
from pathlib import Path

URL = "https://github.com/snakers4/silero-vad/raw/master/src/silero_vad/data/silero_vad.onnx"
SHA256 = "f6f4407b41e05e277e7f5cfd9b9ae957b1dfe763c6076a934734c0b448e09b31"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--out",
        type=Path,
        default=Path("src-tauri/sidecar-bundle/models/silero_vad.onnx"),
    )
    args = parser.parse_args()
    args.out.parent.mkdir(parents=True, exist_ok=True)
    urllib.request.urlretrieve(URL, args.out)
    digest = hashlib.sha256(args.out.read_bytes()).hexdigest()
    if digest != SHA256:
        args.out.unlink(missing_ok=True)
        raise SystemExit(f"Silero VAD SHA-256 mismatch: {digest}")
    print(f"Staged Silero VAD: {args.out} ({args.out.stat().st_size} bytes)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
