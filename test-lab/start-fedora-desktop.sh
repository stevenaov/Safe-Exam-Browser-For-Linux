#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
USER_NAME="${SEB_WSL_USER:-fedora}"
USER_PASS="fedora"
RDP_PORT="3390"

if ! id "$USER_NAME" >/dev/null 2>&1; then
    useradd -m -G wheel -s /bin/bash "$USER_NAME"
    echo "${USER_NAME}:${USER_PASS}" | chpasswd
fi

HOME_DIR="/home/${USER_NAME}"

sed -i "s/^port=3389/port=${RDP_PORT}/" /etc/xrdp/xrdp.ini
sed -i 's/^max_bpp=32/max_bpp=24/' /etc/xrdp/xrdp.ini
sed -i 's/^use_vsock=true/use_vsock=false/' /etc/xrdp/xrdp.ini 2>/dev/null || true

cat > "${HOME_DIR}/.Xclients" <<'EOF'
#!/usr/bin/env bash
unset WAYLAND_DISPLAY
export GDK_BACKEND=x11
export XDG_SESSION_TYPE=x11
export XDG_CURRENT_DESKTOP=XFCE
exec dbus-run-session startxfce4
EOF
chmod +x "${HOME_DIR}/.Xclients"

mkdir -p "${HOME_DIR}/Desktop" "${HOME_DIR}/.config/seb-linux" "${HOME_DIR}/.config"

/usr/local/bin/seb-browser --create-sample "${HOME_DIR}/.config/seb-linux/SebClientSettings.seb" \
    --url "http://127.0.0.1:8765" \
    --quit-password "salir123" >/dev/null

cp "${HOME_DIR}/.config/seb-linux/SebClientSettings.seb" "${HOME_DIR}/Desktop/demo-examen.seb"
cp /usr/share/applications/seb-browser.desktop "${HOME_DIR}/Desktop/SEB-Linux.desktop"
cp /usr/share/applications/seb-config-tool.desktop "${HOME_DIR}/Desktop/SEB-Linux-Config.desktop"
chmod +x "${HOME_DIR}/Desktop/SEB-Linux.desktop" "${HOME_DIR}/Desktop/SEB-Linux-Config.desktop"

cat > "${HOME_DIR}/.config/mimeapps.list" <<'EOF'
[Default Applications]
application/x-seb=seb-browser.desktop
x-scheme-handler/seb=seb-browser.desktop
x-scheme-handler/sebs=seb-browser.desktop
EOF

chown -R "${USER_NAME}:${USER_NAME}" "${HOME_DIR}"

# Servicio systemd para el servidor local de demostración
cat > /etc/systemd/system/seb-mock-lms.service <<EOF
[Unit]
Description=SEB-Linux Local Demo LMS Server
After=network.target

[Service]
Type=simple
ExecStart=/usr/bin/python3 ${SCRIPT_DIR}/mock_lms.py 8765
Restart=on-failure

[Install]
WantedBy=multi-user.target
EOF

systemctl daemon-reload
systemctl enable --now xrdp-sesman xrdp seb-mock-lms
systemctl restart xrdp-sesman xrdp seb-mock-lms

echo "SYSTEMD_XRDP_READY_PORT_${RDP_PORT}"
