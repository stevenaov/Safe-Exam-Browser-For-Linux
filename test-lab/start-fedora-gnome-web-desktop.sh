#!/usr/bin/env bash
set -euo pipefail

unit=seb-gnome-browser.service
launcher=/usr/local/libexec/seb-gnome-web-session
width=1280
height=720

wait_for_display() {
    for ((attempt = 0; attempt < 40; attempt++)); do
        if xset q >/dev/null 2>&1; then
            return
        fi
        sleep 0.25
    done
    echo 'Xvnc no creó la pantalla de GNOME' >&2
    return 1
}

wait_for_socket() {
    for ((attempt = 0; attempt < 40; attempt++)); do
        if [[ -S "$XDG_RUNTIME_DIR/$1" ]]; then
            return
        fi
        sleep 0.25
    done
    echo "No apareció el socket $1" >&2
    return 1
}

recover_video() {
    # Se trata de la instancia privada de PipeWire de esta sesión. WirePlumber
    # puede dejar el stream de Devkit sin destino al clasificarlo como Unknown.
    local output=gnome-shell:output_1 input=mutter-devkit:input_1 links
    while :; do
        links=$(pw-link -l 2>/dev/null) || links=''
        if [[ "$links" != *"|-> $input"* ]] &&
            pw-link "$output" "$input" 2>/dev/null; then
            echo 'Vídeo de GNOME conectado a noVNC'
        fi
        sleep 1
    done
}

run_session() {
    unset DISPLAY
    export GDK_BACKEND=wayland WAYLAND_DISPLAY=seb-gnome-host
    export XDG_CURRENT_DESKTOP=GNOME XDG_SESSION_DESKTOP=gnome XDG_SESSION_TYPE=wayland
    export GDK_DISABLE=dmabuf GSK_RENDERER=cairo LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe
    export DCONF_PROFILE="$XDG_RUNTIME_DIR/dconf-profile"

    # Limita los ajustes de la vista remota a un perfil dconf propio.
    printf 'user-db:seb_gnome_web\n' > "$DCONF_PROFILE"
    gsettings set org.gnome.desktop.session idle-delay 0

    wireplumber &
    local manager=$!
    recover_video &
    local video=$!
    trap "kill $video $manager 2>/dev/null || true" EXIT
    gnome-shell --wayland --devkit --no-x11 --wayland-display=seb-gnome \
        "--devkit-args=--monitor-size=${width}x${height}"
}

serve() {
    export DISPLAY=:2 GDK_BACKEND=x11
    unset WAYLAND_DISPLAY

    Xvnc "$DISPLAY" -geometry "${width}x${height}" -depth 24 \
        -SecurityTypes None -AlwaysShared -localhost -rfbport 5902 &
    local xvnc=$!
    wait_for_display

    dbus-run-session xfwm4 --compositor=off &
    local frame=$!
    pipewire &
    local audio=$!
    wait_for_socket pipewire-0
    weston --no-config --backend=x11 --renderer=pixman --shell=kiosk \
        --socket=seb-gnome-host --width="$width" --height="$height" --fullscreen &
    local weston_pid=$!
    wait_for_socket seb-gnome-host

    websockify --web=/usr/share/novnc 127.0.0.1:6081 127.0.0.1:5902 &
    local web=$!

    # Conserva el mismo framebuffer y WebSocket al volver a iniciar GNOME.
    while :; do
        dbus-run-session -- "$launcher" --session &
        local session=$! completed
        wait -n -p completed "$xvnc" "$frame" "$audio" "$weston_pid" "$web" "$session" || true
        if [[ "${completed:-}" != "$session" ]]; then
            echo 'Se detuvo un componente del escritorio; systemd reiniciará el servicio' >&2
            return 1
        fi
        echo 'La sesión GNOME terminó; se abrirá de nuevo'
        sleep 1
    done
}

case "${1:-}" in
    --serve) serve; exit ;;
    --session) run_session; exit ;;
esac

if (( EUID != 0 )); then
    echo 'Ejecuta este lanzador como root con SEB_WSL_USER igual a tu usuario de Fedora.' >&2
    exit 1
fi

user=${SEB_WSL_USER:-${SUDO_USER:-}}
if [[ ! "$user" =~ ^[a-z_][a-z0-9_-]*$ ]] || ! uid=$(id -u "$user" 2>/dev/null) || [[ "$uid" == 0 ]]; then
    echo 'Indica un usuario de Fedora sin privilegios en SEB_WSL_USER.' >&2
    exit 1
fi

for program in Xvnc websockify xset xfwm4 pipewire pw-link wireplumber weston dbus-run-session gnome-shell gsettings; do
    command -v "$program" >/dev/null || { echo "Falta $program" >&2; exit 1; }
done

updated=false
if ! cmp -s -- "$0" "$launcher"; then
    install -Dm755 -- "$0" "$launcher"
    updated=true
fi
cat > "/etc/systemd/system/$unit" <<EOF
[Unit]
Description=Escritorio GNOME de Fedora para noVNC local
After=network.target

[Service]
User=$user
RuntimeDirectory=seb-gnome-browser
RuntimeDirectoryMode=0700
Environment=XDG_RUNTIME_DIR=/run/seb-gnome-browser
ExecStart=$launcher --serve
Restart=always
RestartSec=2

[Install]
WantedBy=multi-user.target
EOF

systemctl daemon-reload
systemctl enable "$unit"
if "$updated" && systemctl is-active --quiet "$unit"; then
    systemctl restart "$unit"
else
    systemctl start "$unit"
fi
echo 'GNOME en http://127.0.0.1:6081/vnc.html?autoconnect=1&resize=scale&reconnect=1'
