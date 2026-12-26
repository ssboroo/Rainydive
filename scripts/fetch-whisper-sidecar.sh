#!/usr/bin/env bash
# Linux/macOS dev helper: installs the whisper.cpp CLI as the RAINYDIVE offline
# speech sidecar at ~/.local/share/rainydive/bin/rainydive-speech.
#
# Usage:
#   scripts/fetch-whisper-sidecar.sh            # build pinned b5907 from source (cmake)
#   scripts/fetch-whisper-sidecar.sh --download # Linux x64: use the official prebuilt tarball
set -euo pipefail

TAG="b5907"
DEST_DIR="${RAINYDIVE_BIN_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/rainydive/bin}"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$DEST_DIR"

if [[ "${1:-}" == "--download" ]]; then
  ASSET="whisper-bin-ubuntu-x64.tar.gz"
  SHA256="a6199027fe5b4239c84171d2bca4c0ff44ec86a515494d5a39b237b212d429bd"
  URL="https://github.com/ggml-org/whisper.cpp/releases/download/${TAG}/${ASSET}"
  echo "Downloading ${URL}"
  curl -sSfL -o "$WORK/$ASSET" "$URL"
  echo "${SHA256}  $WORK/$ASSET" | sha256sum -c -
  tar -xzf "$WORK/$ASSET" -C "$WORK"
  CLI="$(find "$WORK" -type f -name whisper-cli | head -n 1)"
  [[ -n "$CLI" ]] || { echo "whisper-cli not found in $ASSET" >&2; exit 1; }
  SRC_DIR="$(dirname "$CLI")"
  cp "$CLI" "$DEST_DIR/rainydive-speech"
  # Keep shared libraries next to the binary if the tarball ships any.
  find "$SRC_DIR" -maxdepth 1 \( -type f -o -type l \) -name '*.so*' -exec cp -P {} "$DEST_DIR/" \;
  # Drop libraries that whisper-cli does not load.
  rm -f "$DEST_DIR"/libparakeet.so*
else
  command -v cmake >/dev/null || { echo "cmake is required to build whisper.cpp" >&2; exit 1; }
  git clone --depth 1 --branch "$TAG" https://github.com/ggml-org/whisper.cpp "$WORK/whisper.cpp"
  cmake -S "$WORK/whisper.cpp" -B "$WORK/build" -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=OFF -DWHISPER_BUILD_TESTS=OFF
  cmake --build "$WORK/build" --config Release -j "$(getconf _NPROCESSORS_ONLN 2>/dev/null || echo 2)" --target whisper-cli
  cp "$WORK/build/bin/whisper-cli" "$DEST_DIR/rainydive-speech"
fi

chmod +x "$DEST_DIR/rainydive-speech"
"$DEST_DIR/rainydive-speech" --help >/dev/null
echo "Installed ${DEST_DIR}/rainydive-speech (whisper.cpp ${TAG})"

MODELS_DIR="${RAINYDIVE_MODELS_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/rainydive/models}"
mkdir -p "$MODELS_DIR"
python3 "$(dirname "$0")/fetch-silero-vad.py" --out "$MODELS_DIR/silero_vad.onnx" || {
  echo "Silero VAD download skipped; Rainydive will fall back to RMS speech detection." >&2
}
