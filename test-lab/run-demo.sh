#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-/var/tmp/seb-linux-target}"
BIN="$TARGET_DIR/debug/seb-browser"

cd "$ROOT_DIR"

echo "==> Compilando seb-browser (incremental)..."
CARGO_TARGET_DIR="$TARGET_DIR" cargo build --workspace

echo "==> Iniciando servidor LMS de prueba en http://127.0.0.1:8765 ..."
python3 "$SCRIPT_DIR/mock_lms.py" 8765 &
LMS_PID=$!
trap 'kill "$LMS_PID" 2>/dev/null || true' EXIT

sleep 1

echo "==> Abriendo SEB-Linux en modo desarrollo (WSLg / escritorio)..."
echo "    (Para salir haz clic en el ícono de apagado a la derecha e ingresa: salir123)"
"$BIN" --dev-mode 'seb://127.0.0.1:8765/session'
