#!/usr/bin/env bash
set -euo pipefail

# Inicia escritorio completo Fedora 45 (XFCE) accesible desde Google Chrome
# en http://localhost:6080/vnc.html?autoconnect=1&resize=scale

USER_NAME="${SEB_WSL_USER:-fedora}"
HOME_DIR="/home/${USER_NAME}"

# Asegurar que el escritorio y el servidor LMS de prueba existan
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if ! id "$USER_NAME" >/dev/null 2>&1; then
    bash "${SCRIPT_DIR}/start-fedora-desktop.sh"
fi

# 1. Servicio systemd para Xvnc :1 (solo localhost:5901)
cat > /etc/systemd/system/seb-xvnc.service <<EOF
[Unit]
Description=Fedora 45 Xvnc Display :1 (localhost only)
After=network.target

[Service]
Type=simple
User=${USER_NAME}
ExecStartPre=-/usr/bin/rm -f /tmp/.X1-lock /tmp/.X11-unix/X1
ExecStart=/usr/bin/Xvnc :1 -geometry 1366x768 -depth 24 -SecurityTypes None -localhost -rfbport 5901
Restart=on-failure

[Install]
WantedBy=multi-user.target
EOF

# 2. Servicio systemd para el escritorio XFCE dentro de :1 (sin fugarse a WSLg)
cat > /etc/systemd/system/seb-xfce.service <<EOF
[Unit]
Description=Fedora 45 XFCE Desktop on Display :1
After=seb-xvnc.service
Requires=seb-xvnc.service

[Service]
Type=simple
User=${USER_NAME}
Environment=DISPLAY=:1
Environment=GDK_BACKEND=x11
Environment=XDG_SESSION_TYPE=x11
Environment=XDG_CURRENT_DESKTOP=XFCE
Environment=HOME=${HOME_DIR}
WorkingDirectory=${HOME_DIR}
ExecStartPre=/usr/bin/sleep 1
ExecStart=/usr/bin/dbus-run-session /usr/bin/startxfce4
Restart=on-failure

[Install]
WantedBy=multi-user.target
EOF

# 3. Servicio systemd para noVNC en http://127.0.0.1:6080
cat > /etc/systemd/system/seb-novnc.service <<EOF
[Unit]
Description=noVNC Web Desktop Bridge for Fedora 45
After=seb-xvnc.service
Requires=seb-xvnc.service

[Service]
Type=simple
ExecStart=/usr/bin/websockify --web=/usr/share/novnc 127.0.0.1:6080 127.0.0.1:5901
Restart=on-failure

[Install]
WantedBy=multi-user.target
EOF

systemctl daemon-reload
systemctl enable --now seb-xvnc seb-xfce seb-novnc seb-mock-lms
systemctl restart seb-xvnc seb-xfce seb-novnc

sleep 2
systemctl is-active seb-xvnc seb-xfce seb-novnc seb-mock-lms
echo "NOVNC_FEDORA45_READY"
