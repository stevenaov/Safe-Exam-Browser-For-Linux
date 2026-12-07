#!/usr/bin/env bash
set -euo pipefail

# Lanza SEB-Linux dentro de una sesión Wayland Kiosco aislada:
#   1) Preferido: `labwc` (compositor Wayland multi-ventana bloqueado, permite
#      usar el navegador + aplicaciones permitidas como Zoom o Calculadora).
#   2) Alternativa: `sway` con configuración kiosco cerrada.
#   3) Respaldo: `cage` (ventana única a pantalla completa).

CONFIG_FILE="${1:-/etc/seb-linux/default.seb}"

export SEB_KIOSK_SESSION=1
export GDK_BACKEND=wayland
export QT_QPA_PLATFORM=wayland
export MOZ_ENABLE_WAYLAND=1

if [ -f "$CONFIG_FILE" ]; then
    SEB_CMD="/usr/local/bin/seb-browser \"$CONFIG_FILE\""
    export SEB_CONFIG_ARG="$CONFIG_FILE"
else
    SEB_CMD="/usr/local/bin/seb-browser"
    export SEB_CONFIG_ARG=""
fi

if command -v labwc >/dev/null 2>&1 && [ -d /etc/seb-linux/labwc ]; then
    exec labwc -C /etc/seb-linux/labwc -s "$SEB_CMD"
elif command -v sway >/dev/null 2>&1 && [ -f /etc/seb-linux/sway-kiosk.conf ]; then
    exec sway -c /etc/seb-linux/sway-kiosk.conf
elif command -v cage >/dev/null 2>&1; then
    if [ -f "$CONFIG_FILE" ]; then
        exec cage -s -- /usr/local/bin/seb-browser "$CONFIG_FILE"
    else
        exec cage -s -- /usr/local/bin/seb-browser
    fi
else
    echo "Error: no se encontró ningún compositor Wayland kiosco (labwc, sway o cage)." >&2
    exit 1
fi
