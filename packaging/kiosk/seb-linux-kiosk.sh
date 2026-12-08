#!/usr/bin/env bash
set -euo pipefail

# Lanza SEB-Linux dentro de una sesión Wayland Kiosco aislada:
#   1) Preferido: `labwc` (compositor Wayland multi-ventana bloqueado, permite
#      usar el navegador + aplicaciones permitidas como Zoom o Calculadora).
#   2) Alternativa: `sway` con configuración kiosco cerrada.
#   3) Respaldo: `cage` (ventana única a pantalla completa).

run_session() {
    local -a browser=(/usr/local/bin/seb-browser)
    if [ -n "${SEB_CONFIG_ARG:-}" ]; then
        browser+=(--config "$SEB_CONFIG_ARG")
    fi

    if command -v dbus-update-activation-environment >/dev/null 2>&1; then
        local -a environment=(WAYLAND_DISPLAY XDG_CURRENT_DESKTOP)
        [ -z "${DISPLAY:-}" ] || environment+=(DISPLAY)
        dbus-update-activation-environment --systemd "${environment[@]}" || true
    fi

    case "${SEB_KIOSK_COMPOSITOR:-}" in
        sway) trap 'swaymsg exit >/dev/null 2>&1 || true' EXIT ;;
        labwc-legacy) trap 'labwc --exit >/dev/null 2>&1 || true' EXIT ;;
    esac
    "${browser[@]}"
}

if [ "${1:-}" = '--run-session' ]; then
    run_session
    exit
fi

CONFIG_FILE="${1:-/etc/seb-linux/default.seb}"
SESSION_COMMAND='/usr/local/bin/seb-linux-kiosk --run-session'

export SEB_KIOSK_SESSION=1
export GDK_BACKEND=wayland
export QT_QPA_PLATFORM=wayland
export MOZ_ENABLE_WAYLAND=1
export XDG_SESSION_TYPE=wayland

if [ "${SEB_DISABLE_DMABUF:-0}" = 1 ]; then
    export WEBKIT_DISABLE_DMABUF_RENDERER=1
fi

if [ -f "$CONFIG_FILE" ]; then
    export SEB_CONFIG_ARG="$CONFIG_FILE"
else
    export SEB_CONFIG_ARG=""
fi

if command -v labwc >/dev/null 2>&1 && [ -r /etc/seb-linux/labwc/rc.xml ]; then
    export XDG_CURRENT_DESKTOP=labwc
    if [[ $(labwc --help 2>&1) == *--session* ]]; then
        export SEB_KIOSK_COMPOSITOR=labwc
        exec labwc -C /etc/seb-linux/labwc --session "$SESSION_COMMAND"
    fi
    export SEB_KIOSK_COMPOSITOR=labwc-legacy
    exec labwc -C /etc/seb-linux/labwc --startup "$SESSION_COMMAND"
elif command -v sway >/dev/null 2>&1 && [ -f /etc/seb-linux/sway-kiosk.conf ]; then
    export XDG_CURRENT_DESKTOP=sway
    export SEB_KIOSK_COMPOSITOR=sway
    exec sway -c /etc/seb-linux/sway-kiosk.conf
elif command -v cage >/dev/null 2>&1; then
    export XDG_CURRENT_DESKTOP=cage
    export SEB_KIOSK_COMPOSITOR=cage
    exec cage -- /usr/local/bin/seb-linux-kiosk --run-session
else
    echo "Error: no se encontró ningún compositor Wayland kiosco (labwc, sway o cage)." >&2
    exit 1
fi
