#!/usr/bin/env bash
set -euo pipefail

echo "==> Instalando dependencias de SEB-Linux para Fedora..."
sudo dnf -y install \
    rust cargo gcc pkg-config \
    gtk3-devel webkit2gtk4.1-devel libsoup3-devel openssl-devel \
    labwc cage wl-clipboard adwaita-icon-theme shared-mime-info desktop-file-utils

echo "==> Compilando seb-browser y seb-config-tool en modo release..."
cargo build --release --workspace

echo "==> Instalando binarios..."
sudo install -Dm755 target/release/seb-browser /usr/local/bin/seb-browser
sudo install -Dm755 target/release/seb-config-tool /usr/local/bin/seb-config-tool
sudo install -Dm755 target/release/libseb_web_extension.so /usr/local/lib/seb-linux/web-extensions/libseb_web_extension.so

echo "==> Instalando sesión Wayland Kiosco multi-app (labwc / sway / cage)..."
sudo install -Dm755 packaging/kiosk/seb-linux-kiosk.sh /usr/local/bin/seb-linux-kiosk
sudo install -Dm644 packaging/kiosk/seb-linux-kiosk.desktop /usr/share/wayland-sessions/seb-linux-kiosk.desktop
sudo install -Dm644 packaging/kiosk/labwc/rc.xml /etc/seb-linux/labwc/rc.xml
sudo install -Dm644 packaging/kiosk/sway-kiosk.conf /etc/seb-linux/sway-kiosk.conf

echo "==> Registrando doble clic en archivos .seb y enlaces seb:// ..."
sudo install -Dm644 packaging/desktop/seb-linux-mime.xml /usr/share/mime/packages/seb-linux-mime.xml
sudo install -Dm644 packaging/desktop/seb-browser.desktop /usr/share/applications/seb-browser.desktop
sudo install -Dm644 packaging/desktop/seb-config-tool.desktop /usr/share/applications/seb-config-tool.desktop
sudo update-mime-database /usr/share/mime || true
sudo update-desktop-database /usr/share/applications || true
xdg-mime default seb-browser.desktop application/x-seb || true
xdg-mime default seb-browser.desktop x-scheme-handler/seb || true
xdg-mime default seb-browser.desktop x-scheme-handler/sebs || true

echo ""
echo "Listo. Ahora puedes:"
echo "  1) Hacer doble clic en cualquier archivo .seb para abrirlo en SEB-Linux."
echo "  2) Abrir 'SEB-Linux Configuration Tool' desde tu menú de aplicaciones."
echo "  3) Cerrar sesión y elegir 'SEB-Linux Kiosk (Wayland)' en GDM/SDDM (soporta navegador + apps permitidas)."
