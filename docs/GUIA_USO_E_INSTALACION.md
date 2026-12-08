# Guía de Instalación y Uso — SEB-Linux

Esta guía explica paso a paso cómo instalar y usar **SEB-Linux** en **Fedora 45**, **Ubuntu/Debian**, y cómo encender o apagar el escritorio de pruebas en **WSL2** desde Windows.

---

## 1. Instalación en Fedora 45 (cuando te pases a Linux)

1. Copia la carpeta `seb-linux` a tu PC con Fedora (o clónala desde tu repositorio Git).
2. Abre una terminal dentro de la carpeta `seb-linux` y ejecuta:
   ```bash
   chmod +x packaging/install-fedora.sh
   ./packaging/install-fedora.sh
   ```
3. Eso instala automáticamente:
   - Rust, GTK 3, WebKitGTK 4.1, `labwc`, `cage`, `wl-clipboard` e íconos Adwaita.
   - Los ejecutables `/usr/local/bin/seb-browser` y `/usr/local/bin/seb-config-tool`.
   - El soporte de **doble clic en archivos `.seb`** y enlaces `seb://`.
   - La sesión **`SEB-Linux Kiosk (Wayland)`** en la pantalla de inicio de sesión (GDM/SDDM).

### Instalar Zoom en Fedora 45 (para que funcione el botón de la barra inferior)
Si tu configuración `.seb` incluye Zoom en `permittedProcesses`, instálalo por cualquiera de estas dos vías (SEB-Linux detecta ambas automáticamente):
- **Opción A (Flatpak — recomendada en Fedora):**
  ```bash
  flatpak install flathub us.zoom.Zoom
  ```
- **Opción B (RPM oficial de Zoom):** descarga el `.rpm` desde zoom.us e instálalo con `sudo dnf install ./zoom_x86_64.rpm`.

---

## 2. Instalación en Ubuntu / Debian

Dentro de la carpeta `seb-linux`:
```bash
chmod +x packaging/install-ubuntu.sh
./packaging/install-ubuntu.sh
```

---

## 3. Cómo usar SEB-Linux en el día a día

### Abrir un archivo `.seb`
- Haz **doble clic** en cualquier archivo `.seb` desde tu gestor de archivos (GNOME Files / Thunar / Dolphin).
- Si el archivo tiene propósito **`Configure Client` (`sebConfigPurpose = 1`)**, SEB-Linux lo guarda permanentemente en `~/.config/seb-linux/SebClientSettings.seb` y te pregunta si deseas iniciar de inmediato.
- A partir de ese momento, cada vez que abras **SEB-Linux** desde tu menú de aplicaciones, cargará esa configuración guardada.
- Para enlaces directos del campus, abre `seb://` o `sebs://` con SEB-Linux. Si el portal muestra una pantalla de inicio de sesión, entra al campus y descarga el `.seb` desde allí.

### Usar el Modo Kiosco Real (Wayland)
Para el máximo aislamiento en Fedora/Ubuntu:
1. Cierra tu sesión de escritorio normal (GNOME/KDE).
2. En la pantalla de login (GDM/SDDM), haz clic en el ícono de engranaje y elige **`SEB-Linux Kiosk (Wayland)`**.
3. Inicia sesión. SEB-Linux arrancará en `labwc` con los atajos del escritorio desactivados y las aplicaciones autorizadas disponibles desde la barra inferior. Al salir de SEB regresarás a la pantalla de login.

Usa labwc o Sway para exámenes con aplicaciones externas. Cage es el respaldo para exámenes web de una sola aplicación. Si WebKitGTK muestra una pantalla en blanco en la sesión Wayland, el lanzador admite `SEB_DISABLE_DMABUF=1` como opción de diagnóstico.

### Abrir la herramienta de ajustes (`SEB-Linux Configuration Tool`)
- Búscala en el menú de aplicaciones como **`SEB-Linux Configuration Tool`** o ejecuta `seb-config-tool` en terminal.
- Si el cliente tiene una configuración protegida con contraseña de administrador (`hashedAdminPassword`), te pedirá la contraseña antes de mostrar los ajustes.

### Configuraciones cifradas con certificado

Al abrir un `.seb` con cifrado por certificado, el navegador y el editor solicitan la identidad PKCS#12 (`.p12` o `.pfx`) que contiene la clave privada RSA del destinatario. Para cifrar desde el editor, elige un certificado público RSA en la ventana **Guardar archivo .seb**. El editor usa el formato híbrido `phsk`.

```bash
# Inspección sin abrir la sesión del examen
seb-browser --inspect-config examen.seb --certificate-identity identidad.p12

# Crear una copia cifrada sin alterar el archivo de entrada
seb-browser --encrypt-config examen.seb --encrypt-with-certificate destinatario.pem --output protegido.seb
```

Para automatizar la lectura de una identidad protegida, `--identity-password-file` acepta un archivo con su contraseña. `--legacy-certificate` selecciona el formato histórico `pkhs` al crear una copia cifrada.

### Controles de la barra inferior y Action Center
- La barra inferior muestra **únicamente** los botones permitidos en el archivo `.seb` (Audio, Wi-Fi, Teclado, Reloj, Log, Aplicaciones permitidas y Salir).
- Si `showSideMenu` está habilitado, pulsa el botón `≡` (izquierda) o **`Ctrl+Shift+M`** para abrir el panel lateral **Action Center** (con apps, Acerca de, Audio, Red, Teclado, Reloj y Salir).
- Al pulsar **Audio**, se abre un control deslizante de volumen `0–100%` + Silencio; al pulsar **Wi-Fi** (`allowWlan`), puedes ver y conectarte a redes; al pulsar el **Idioma de teclado**, puedes cambiar entre distribuciones (`ES` / `LATAM` / `US`).

### Restablecer SEB-Linux a fábrica (borrar configuración guardada)
Puedes hacerlo de dos formas (equivalente a `SEBResetUtility` de Windows):
- Desde **SEB-Linux Configuration Tool** → pestaña **Archivo .seb** → botón **Restablecer configuración local del cliente (Reset)**.
- O desde terminal:
```bash
seb-browser --reset
```

### Comandos útiles de terminal (`seb-browser`)
```bash
# Ver auditoría de seguridad del sistema Linux (VM, procesos, pantallas, sesión)
seb-browser --check-security

# Abrir en modo desarrollo (permite probar en escritorio/VM sin bloqueo estricto)
seb-browser archivo.seb --dev-mode

# Restablecer configuración local del cliente (SebClientSettings.seb)
seb-browser --reset

# Crear un archivo .seb de demostración
seb-browser --create-sample ./demo.seb --url http://127.0.0.1:8765 --quit-password salir123

# Inspeccionar las opciones y el Config Key de un .seb en formato JSON
seb-browser --inspect-config ./demo.seb
```

---

## 4. Usar el escritorio de Fedora 45 en WSL2 desde Windows (lo que configuramos hoy)

### Encender el escritorio web de Fedora 45 (si reiniciaste Windows)
Abre PowerShell y ejecuta (ajustando la ruta de tu carpeta):
```powershell
wsl -d FedoraLinux-45 -u root -- bash /mnt/c/<ruta-al-proyecto>/seb-linux/test-lab/start-fedora-web-desktop.sh
```
Luego abre en **Google Chrome**:
- `http://localhost:6080/vnc.html?autoconnect=1&resize=scale`

En el escritorio de pruebas puedes abrir el navegador con `seb-browser --dev-mode seb://127.0.0.1:8765/session`. El portal sirve una configuración sintética y muestra si el hash de la cabecera coincide con el de la API JavaScript y si se bloqueó el subrecurso de prueba. La contraseña de salida es `salir123`.

### Abrir GNOME en Chrome

En Fedora WSL2, con GNOME Shell, Mutter Devkit, Weston, PipeWire, WirePlumber, TigerVNC y noVNC instalados, inicia la sesión local con el usuario que usas en Fedora:

```powershell
wsl -d FedoraLinux-45 -u root -- env SEB_WSL_USER=steve bash /mnt/c/<ruta-al-proyecto>/seb-linux/test-lab/start-fedora-gnome-web-desktop.sh
```

Abre [GNOME en Chrome](http://127.0.0.1:6081/vnc.html?autoconnect=1&resize=scale&reconnect=1). Desde la búsqueda de aplicaciones de GNOME puedes acceder a SEB-Linux y Configuration Tool. El servicio arranca con la distribución Fedora y repone la sesión y su vídeo si GNOME se cierra. El escritorio XFCE sigue disponible en el puerto `6080`.

### Apagar completamente Fedora 45 en WSL2 (libera toda la RAM y cierra todo)
```powershell
wsl --terminate FedoraLinux-45
```

### Recompilar y reinstalar cambios tras editar el código en WSL2
```powershell
wsl -d FedoraLinux-45 -u root -- bash /mnt/c/<ruta-al-proyecto>/seb-linux/test-lab/install-wsl-apps.sh
```

### Probar la integración con un LMS local

En una sesión gráfica Linux, desde la raíz del proyecto:

```bash
cargo build --workspace
python3 test-lab/smoke_browser.py target/debug/seb-browser --https
```

La prueba usa configuraciones sintéticas y puertos locales. `--https` añade la verificación de un certificado local con `openssl`.
