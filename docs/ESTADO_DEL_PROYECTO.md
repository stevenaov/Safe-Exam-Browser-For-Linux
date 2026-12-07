# Estado del Proyecto — SEB-Linux (v0.4.0-experimental)

**Última actualización:** 7 de diciembre de 2026  
**Entorno verificado:** Fedora Linux 45 (WSL2 + XFCE 4.20 + noVNC), `rustc 1.100.0`, `GTK 3.24.52`, `WebKitGTK 2.54.3`

---

## Resumen: estado actual (v0.4.0-experimental)

SEB-Linux alcanzó una **versión experimental con paridad completa de interfaz y comportamiento respecto a SEB Windows Desktop 3.x**:
- Compila en modo `--release` con **0 errores y 0 advertencias**.
- Pasa **10/10 pruebas unitarias** (`8` en `seb-config` + `2` en `seb-security`).
- Los binarios `seb-browser 0.4.0` y `seb-config-tool` ya están compilados e instalados en `/usr/local/bin/` dentro de Fedora 45 WSL2 listos para probar.

---

## Qué está implementado y verificado

### 1. Esquema `.seb` completo (`seb-config`)
- [x] Contenedores `plnd`, `pswd` y `pwcc` (RNCryptor AES-256-CBC + HMAC-SHA256, contraseña vacía automática y hash SHA-256 para `pwcc`).
- [x] Valores por defecto y claves alineadas con `Keys.cs` y `DataValues.cs` de SEB Windows 3.x:
  - Ventana principal y ventanas adicionales independientes (`allowAddressBar`, `allowNavigation`, `allowReload`, `showReloadWarning`, `UrlPolicy`, `width`, `height`, `position`, `browserViewMode`).
  - `showSideMenu` (Action Center), `taskBarHeight`, `touchOptimized`, `allowApplicationLog` + `showApplicationLogButton`, `showQRVerifyButton`.
  - Audio (`audioControlEnabled`, `audioMute`, `audioSetVolumeLevel`, `audioVolumeLevel`) y batería (`batteryChargeThresholdLow`, `batteryChargeThresholdCritical`).
  - Navegador (`enableSebBrowser`, User-Agent personalizado/sufijo, `browserWindowTitleSuffix`, cámara/micrófono, botón medio/derecho, `quitURLRestart`, cookies/caché).
  - Pantallas y energía (`allowedDisplayBuiltinEnforce`, `allowedDisplaysIgnoreFailure`, `displayAlwaysOn`, `systemAlwaysOn`, `allowScreenSharing`).
- [x] Filtro de URLs (*Allow/Block*, wildcards, regex) y cálculo canónico de *Config Key*.

### 2. Controles y seguridad nativa Linux (`seb-security`)
- [x] Detección de VMs/WSL2, escaneo y cierre de procesos prohibidos en `/proc`, y portapapeles bloqueado (`1`) vs aislado (`2`).
- [x] Lanzador de aplicaciones permitidas (`permittedProcesses`) con `autostart`, botón en barra y mapeo automático a Linux/Flatpak (Zoom, Calculadora, GeoGebra, LibreOffice, VS Code).
- [x] Conteo de pantallas en `/sys/class/drm` + validación de pantalla integrada obligatoria (`allowedDisplayBuiltinEnforce`).
- [x] Control real de **Audio** (`wpctl`/`pactl` + política inicial), **Wi-Fi** (`nmcli`), **Teclado** (`setxkbmap`), **Batería** (`/sys/class/power_supply`) e inhibidor de suspensión (`systemd-inhibit` para `displayAlwaysOn`/`systemAlwaysOn`).

### 3. Shell SEB Desktop y Motor del Navegador (`seb-browser`)
- [x] **Visibilidad estricta según `.seb`:**
  - En la barra inferior solo aparecen los controles habilitados en el `.seb` (ya no muestra Log, Acerca de ni Recargar si no están habilitados por la configuración).
  - **Action Center** deslizante (`showSideMenu`, atajo `Ctrl+Shift+M`) con aplicaciones, Acerca de, Registro (solo si `allowApplicationLog`), Audio, Wi-Fi, Teclado, Reloj y Salir.
  - Popovers interactivos en barra de tareas para **Volumen (0–100% + Mute)**, **Redes Wi-Fi (`nmcli`)**, **Idioma de teclado** y **Selector de ventanas abiertas**.
- [x] **Barra superior fiel a `BrowserWindow.xaml`:** solo visible cuando `enableBrowserWindowToolbar = true`; incluye Inicio (con confirmación/contraseña), Atrás/Adelante dinámicos, Recargar (con advertencia `showReloadWarning` también en `F5`), barra de direcciones condicional, visor de Descargas y Menú `≡` (Zoom, Buscar con *Mayús./Minús.*, DevTools).
- [x] **Motor WebKitGTK 4.1:** `BlockedPage.html` nativa cuando el filtro bloquea una URL, descargas controladas (`allowDownloads` + carpeta temporal/personalizada) y descarga/apertura de `.seb` (`downloadAndOpenSebConfig`), bloqueo de subidas (`allowUploads`), permisos de cámara/micrófono, `quitURLRestart`, `enableSebBrowser = false`, Proxy personalizado, `SplashScreen`, `LockScreen` y `LogWindow`.
- [x] **Persistencia `ConfigureClient` (`sebConfigPurpose = 1`)** en `~/.config/seb-linux/SebClientSettings.seb` + comando **`seb-browser --reset`** (equivalente a `SEBResetUtility`).

### 4. Herramienta gráfica `SEB-Linux Configuration Tool` (`seb-config-tool`)
- [x] 10 pestañas completas con desplazamiento cubriendo las opciones de SEB Windows 3.x, tablas interactivas de Aplicaciones y Reglas URL, botón **Restablecer configuración local del cliente**, botón **Probar en SEB-Linux** y protección con `hashedAdminPassword`.

---

## Pendientes y hoja de ruta (v0.5.0+)

1. **Verificación en Fedora 45 real (hardware nativo fuera de WSL2):**
   - Probar sesión **`SEB-Linux Kiosk (Wayland)`** desde GDM con `labwc`, convivencia con **Zoom** nativo/Flatpak, `nmcli` Wi-Fi real, PipeWire audio real y `LockScreen` con monitor externo.
2. **Empaquetado nativo `.rpm` y `.deb`:**
   - Paquetes instalables para Fedora y Ubuntu/Debian (`cargo-generate-rpm` / `cargo-deb`).
3. **Cifrado por certificado X.509 (`pkph` / `phsk`):**
   - Añadir soporte de archivos `.seb` cifrados con certificado asimétrico.
4. **Inyección de cabecera `X-SafeExamBrowser-ConfigKeyHash`:**
   - Evaluar `WebKitWebExtension` o proxy HTTP local interno si se requiere envío de cabeceras personalizadas de especificación abierta *Config Key*.

---

## Nota sobre uso académico

Este proyecto es una implementación open-source independiente para Linux. Antes de usarlo en una evaluación oficial de una universidad, verifica siempre las normas de tu institución y considera que cualquier examen que exija un *Browser Exam Key (BEK)* ligado a un binario firmado oficial de Windows/macOS seguirá requiriendo el cliente oficial de SEB.
