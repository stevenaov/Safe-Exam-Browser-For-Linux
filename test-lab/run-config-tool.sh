#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-/var/tmp/seb-linux-target}"
BIN="$TARGET_DIR/debug/seb-config-tool"

cd "$ROOT_DIR"

echo "==> Compilando seb-config-tool..."
CARGO_TARGET_DIR="$TARGET_DIR" cargo build -p seb-browser --bin seb-config-tool

echo "==> Abriendo SEB-Linux Configuration Tool..."
"$BIN" "$@"
