#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-/var/tmp/seb-linux-target}"

cd "$ROOT_DIR"

echo "==> Instalando herramientas de escritorio y compositor labwc en Fedora 45 (WSL)..."
dnf -y install shared-mime-info desktop-file-utils labwc adwaita-icon-theme >/dev/null 2>&1 || true

echo "==> Compilando seb-browser y seb-config-tool..."
CARGO_TARGET_DIR="$TARGET_DIR" cargo build --workspace

echo "==> Instalando binarios en /usr/local/bin/..."
install -Dm755 "$TARGET_DIR/debug/seb-browser" /usr/local/bin/seb-browser
install -Dm755 "$TARGET_DIR/debug/seb-config-tool" /usr/local/bin/seb-config-tool
install -Dm755 "$TARGET_DIR/debug/libseb_web_extension.so" /usr/local/lib/seb-linux/web-extensions/libseb_web_extension.so

echo "==> Instalando sesión kiosco Wayland (labwc / sway / cage)..."
install -Dm755 packaging/kiosk/seb-linux-kiosk.sh /usr/local/bin/seb-linux-kiosk
install -Dm644 packaging/kiosk/seb-linux-kiosk.desktop /usr/share/wayland-sessions/seb-linux-kiosk.desktop
install -Dm644 packaging/kiosk/labwc/rc.xml /etc/seb-linux/labwc/rc.xml
install -Dm644 packaging/kiosk/sway-kiosk.conf /etc/seb-linux/sway-kiosk.conf

echo "==> Registrando apps en /usr/share/applications/ (aparecen en el Menú de Inicio de Windows)..."
install -Dm644 packaging/desktop/seb-linux-mime.xml /usr/share/mime/packages/seb-linux-mime.xml
install -Dm644 packaging/desktop/seb-config-tool.desktop /usr/share/applications/seb-config-tool.desktop
sed 's|Exec=/usr/local/bin/seb-browser %u|Exec=/usr/local/bin/seb-browser --dev-mode %u|' \
    packaging/desktop/seb-browser.desktop > /usr/share/applications/seb-browser.desktop
chmod 644 /usr/share/applications/seb-browser.desktop

update-mime-database /usr/share/mime || true
update-desktop-database /usr/share/applications || true

client_config="${HOME}/.config/seb-linux/SebClientSettings.seb"
if [ ! -e "$client_config" ] && [ ! -L "$client_config" ]; then
    echo "==> Creando configuración local de demostración (contraseña de salida: salir123)..."
    mkdir -p "$(dirname "$client_config")"
    /usr/local/bin/seb-browser --create-sample "$client_config" \
        --url "http://127.0.0.1:8765" \
        --quit-password "salir123"
fi

echo "INSTALLED_IN_FEDORA45_OK"
