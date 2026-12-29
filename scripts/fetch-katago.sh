#!/usr/bin/env bash
# Downloads KataGo + a neural net for development, verifies SHA-256 checksums
# from scripts/katago.lock and places them where the app expects them:
#   src-tauri/binaries/katago-<target-triple>   (Tauri sidecar naming)
#   katago/<backend>/                            (full extracted release)
#   katago/models/<net>.bin.gz
#   katago/extras/<human net>.bin.gz             (--human: for human-like opponents)
#   katago/cpu/katago                            (--cpu: CPU build for the backend choice, and its net b10)
#
# Usage: scripts/fetch-katago.sh [--backend opencl|eigen|eigenavx2|cuda] [--model b18] [--no-model] [--no-binary] [--cpu] [--human]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
LOCK="$ROOT/scripts/katago.lock"
BACKEND="opencl"
MODEL="b18"
WITH_MODEL=1
WITH_BINARY=1
WITH_CPU=0
WITH_HUMAN=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --backend) BACKEND="$2"; shift 2 ;;
    --model) MODEL="$2"; shift 2 ;;
    --no-model) WITH_MODEL=0; shift ;;
    --no-binary) WITH_BINARY=0; shift ;;
    --cpu) WITH_CPU=1; shift ;;
    --human) WITH_HUMAN=1; shift ;;
    -h|--help) sed -n '2,10p' "$0"; exit 0 ;;
    *) echo "Unknown argument: $1" >&2; exit 2 ;;
  esac
done

die() { echo "error: $*" >&2; exit 1; }

case "$BACKEND" in
  opencl|eigen|eigenavx2|cuda) ;;
  *) die "unknown backend '$BACKEND' (opencl|eigen|eigenavx2|cuda)" ;;
esac

sha256() {
  if command -v sha256sum >/dev/null; then sha256sum "$1" | cut -d' ' -f1
  else shasum -a 256 "$1" | cut -d' ' -f1; fi
}

lock_entry() { # key -> "sha url"
  awk -v k="$1" '$1 == k { print $2, $3; found=1 } END { exit !found }' "$LOCK" \
    || die "no entry '$1' in $LOCK"
}

# Downloads url to dest (if missing) and verifies the checksum.
fetch() {
  local url="$1" sha="$2" dest="$3"
  if [[ -f "$dest" && "$(sha256 "$dest")" == "$sha" ]]; then
    echo "ok (cached): $(basename "$dest")"; return
  fi
  echo "downloading: $url"
  curl -fL --retry 3 -o "$dest.part" "$url"
  local got; got="$(sha256 "$dest.part")"
  if [[ "$got" != "$sha" ]]; then
    rm -f "$dest.part"
    die "checksum mismatch for $(basename "$dest"): expected $sha, got $got"
  fi
  mv "$dest.part" "$dest"
  echo "ok (verified): $(basename "$dest")"
}

TRIPLE="$(rustc -vV | sed -n 's/^host: //p')"
[[ -n "$TRIPLE" ]] || die "could not determine target triple (is rustc installed?)"
BIN_DIR="$ROOT/src-tauri/binaries"
KG_DIR="$ROOT/katago"
mkdir -p "$BIN_DIR" "$KG_DIR/downloads" "$KG_DIR/models"

case "$(uname -s)" in
  Linux)  OS="linux" ;;
  Darwin) OS="macos" ;;
  *) die "unsupported OS $(uname -s); on Windows use scripts/fetch-katago.ps1" ;;
esac

if [[ "$WITH_BINARY" == 0 ]]; then
  echo "skipping KataGo binary (--no-binary)"
elif [[ "$OS" == "macos" ]]; then
  # No official macOS binaries: use Homebrew's build (Metal/OpenCL).
  command -v brew >/dev/null || die "install Homebrew, then: brew install katago"
  brew list katago >/dev/null 2>&1 || die "run: brew install katago"
  cp "$(brew --prefix)/bin/katago" "$BIN_DIR/katago-$TRIPLE"
  echo "ok: copied Homebrew katago to $BIN_DIR/katago-$TRIPLE"
else
  read -r SHA URL < <(lock_entry "linux-$BACKEND")
  ZIP="$KG_DIR/downloads/$(basename "$URL")"
  fetch "$URL" "$SHA" "$ZIP"
  rm -rf "${KG_DIR:?}/${BACKEND:?}" && mkdir -p "$KG_DIR/$BACKEND"
  unzip -q "$ZIP" -d "$KG_DIR/$BACKEND"
  install -m 755 "$KG_DIR/$BACKEND/katago" "$BIN_DIR/katago-$TRIPLE"
  echo "ok: $BIN_DIR/katago-$TRIPLE ($BACKEND)"
fi

if [[ "$WITH_CPU" == 1 ]]; then
  [[ "$OS" == "linux" ]] || die "--cpu: no official CPU build for $OS"
  read -r SHA URL < <(lock_entry "linux-eigen")
  ZIP="$KG_DIR/downloads/$(basename "$URL")"
  fetch "$URL" "$SHA" "$ZIP"
  rm -rf "${KG_DIR:?}/eigen" "${KG_DIR:?}/cpu" && mkdir -p "$KG_DIR/eigen" "$KG_DIR/cpu"
  unzip -q "$ZIP" -d "$KG_DIR/eigen"
  install -m 755 "$KG_DIR/eigen/katago" "$KG_DIR/cpu/katago"
  echo "ok: $KG_DIR/cpu/katago (eigen)"
fi
if [[ "$WITH_MODEL" == 1 ]]; then
  if [[ "$WITH_CPU" == 1 ]]; then # the bigger nets are too slow there
    read -r SHA URL < <(lock_entry "model-b10")
    fetch "$URL" "$SHA" "$KG_DIR/models/$(basename "$URL")"
  fi
  read -r SHA URL < <(lock_entry "model-$MODEL")
  fetch "$URL" "$SHA" "$KG_DIR/models/$(basename "$URL")"
fi
if [[ "$WITH_HUMAN" == 1 ]]; then
  mkdir -p "$KG_DIR/extras"
  read -r SHA URL < <(lock_entry "model-human")
  fetch "$URL" "$SHA" "$KG_DIR/extras/$(basename "$URL")"
fi

echo "done."
