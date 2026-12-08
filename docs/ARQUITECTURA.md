# Arquitectura Técnica de SEB-Linux (v0.4.0-experimental)

SEB-Linux está estructurado como un **workspace de Rust** dividido en cuatro crates, más scripts de integración con el escritorio Linux y un laboratorio local de pruebas.

## Mapa de carpetas

```text
seb-linux/
├── Cargo.toml                          # Workspace de Rust v0.4.0 (MPL-2.0)
├── README.md                           # Resumen principal e índice
├── docs/
│   ├── ARQUITECTURA.md                 # Este documento
│   ├── ESTADO_DEL_PROYECTO.md          # Progreso actual, pruebas y pendientes
│   └── GUIA_USO_E_INSTALACION.md       # Guía práctica para Fedora, Ubuntu y WSL2
├── crates/
│   ├── seb-config/                     # Contenedores .seb, criptografía, filtros y Config Key
│   ├── seb-security/                   # Seguridad Linux, audio, Wi-Fi, teclado, pantallas y AlwaysOn
│   ├── seb-browser/                    # Binarios gráficos: seb-browser y seb-config-tool
│   └── seb-web-extension/              # Extensión del proceso de WebKitGTK
├── packaging/
│   ├── install-fedora.sh               # Instalador completo para Fedora (dnf)
│   ├── install-ubuntu.sh               # Instalador completo para Ubuntu/Debian (apt)
│   ├── desktop/                        # Asociación MIME (*.seb, seb://) y lanzadores .desktop
│   └── kiosk/                          # Sesión Wayland kiosco multi-app (labwc / sway / cage)
└── test-lab/                           # Servidor local de pruebas y scripts WSL2/noVNC
```

---

## 1. Crate `seb-config` (`crates/seb-config/`)

Implementa la especificación abierta de archivos `.seb` tomando como referencia `SafeExamBrowser/seb-win-refactoring` (`Keys.cs`, `DataValues.cs` y todos los `DataMapper`).

| Archivo | Responsabilidad |
|---|---|
| `src/crypto.rs` | Decodificación y codificación del contenedor `.seb`: capa `gzip`, `plnd`, `pswd` y `pwcc` (RNCryptor AES-256-CBC + PBKDF2-HMAC-SHA1 + HMAC-SHA256, prueba automática de contraseña vacía `""` y hash SHA-256 en `pwcc`). |
| `src/certificate.rs` | Importación de identidades PKCS#12 RSA y cifrado por certificado en formatos `pkhs` y `phsk`. |
| `src/plist_parser.rs` | Modelo `SebConfig` con los ajustes implementados y sus valores por defecto, tomando como referencia SEB Windows 3.x. Incluye ajustes independientes de ventanas, audio, batería, barra de tareas, captura multimedia, energía, pantallas, atajos, proxy y procesos. |
| `src/url_filter.rs` | Motor de filtrado de URLs (`UrlFilterEngine`): reglas *Allow/Block* con wildcards y regex, más bloqueo permanente de `file://` y `javascript:`. |
| `src/config_key.rs` | Cálculo canónico del *Config Key* (SHA-256) y `compute_config_key_hash`. |
| `src/lib.rs` | API pública (`load_seb_file`, `load_seb_bytes`, `save_seb_file`, `write_sample_seb_file`) y serialización de configuraciones para el editor. |

---

## 2. Crate `seb-security` (`crates/seb-security/`)

Encapsula seguridad nativa Linux y controles del sistema operativo.

| Archivo | Responsabilidad |
|---|---|
| `src/vm_detect.rs` | Detección de virtualización y WSL2 (`/proc/version`, `/sys/class/dmi/id/*`, `/proc/cpuinfo`, `systemd-detect-virt`). |
| `src/process_monitor.rs` | Escaneo en `/proc` contra `prohibitedProcesses` + lista base de capturadores/acceso remoto Linux + `terminate_process` (`SIGTERM`/`SIGKILL`). |
| `src/app_launcher.rs` | Lanzador de `permittedProcesses` (`autostart`, traducción Windows → Linux/Flatpak para Zoom, Calculadora, GeoGebra, LibreOffice, VS Code) y terminación limpia al salir. |
| `src/display_check.rs` | Detección de sesión gráfica (`wayland`/`x11`), compositor kiosco (`labwc`/`sway`/`cage`), conteo de conectores DRM (`/sys/class/drm`) y detección de monitores externos vs pantalla integrada (`eDP`/`LVDS`/`DSI`). |
| `src/system_controls.rs` | Control nativo Linux para la interfaz SEB: volumen y mute en PipeWire (`wpctl`) / PulseAudio (`pactl`) con política inicial (`audioMute`, `audioSetVolumeLevel`), escaneo y conexión Wi-Fi vía NetworkManager (`nmcli`), cambio de distribución de teclado (`setxkbmap`), lectura de batería (`/sys/class/power_supply`) e inhibidor de suspensión/pantalla (`AlwaysOnGuard` con `systemd-inhibit`). |
| `src/clipboard.rs` | Limpieza del portapapeles en Wayland (`wl-copy --clear`) y X11 (`xsel -bc/-pc`). |
| `src/lib.rs` | Auditoría `SecurityReport::audit` (incluye `allowedDisplayBuiltinEnforce` y `allowedDisplaysIgnoreFailure`) y `SecurityWatcher` (distingue portapapeles bloqueado `1` vs aislado `2`). |

---

## 3. Crate `seb-browser` (`crates/seb-browser/`)

Compila dos binarios gráficos nativos con **GTK 3** y **WebKitGTK 4.1** (`v2_32`):

### Binario `seb-browser` (`src/main.rs`)
- **CLI, doble clic y Reset Utility:** abre `*.seb`, URIs `file://`, enlaces `seb://` / `sebs://`, soporta `--settings`, `--reset` (equivalente a `SafeExamBrowser.ResetUtility`), `--dev-mode`, `--check-security`, `--inspect-config` y `--create-sample`.
- **Persistencia `ConfigureClient` (`sebConfigPurpose = 1`):** guarda una copia permanente en `~/.config/seb-linux/SebClientSettings.seb` (pidiendo `hashedAdminPassword` si reemplaza una configuración protegida distinta).
- **Fuentes y almacenamiento:** `config_source.rs` descarga enlaces SEB y comparte el mismo decodificador que los archivos locales. `client_settings.rs` centraliza la autorización y el reemplazo atómico del archivo local entre CLI y editor. `browser/downloads.rs` aplica las políticas de descarga de ambas ventanas.
- **Módulos gráficos:**
  - `src/shell.rs`: **Taskbar** fiel a `Taskbar.xaml` + `ShellOperation.cs` (mostrando estrictamente lo habilitado por el `.seb`), **Action Center** deslizante (`showSideMenu`, `Ctrl+Shift+M`), popovers interactivos de **Audio** (slider 0–100% + Mute), **Red/Wi-Fi** (`nmcli`), **Teclado** (`setxkbmap`), **Ventanas abiertas** y diálogo **Acerca de**.
  - `src/browser.rs`: ventana principal y ventanas adicionales respetando `BrowserWindowSettings` independientes (tamaño porcentual/absoluto, posición, `browserViewMode`, `UrlPolicy`, barra de direcciones, Atrás/Adelante dinámicos, Recargar con advertencia `showReloadWarning`, menú `≡` con Zoom/Buscar/DevTools, barra de búsqueda con *Mayús./Minús.*), `BlockedPage.html` nativa, descargas controladas + apertura de `.seb` descargados (`downloadAndOpenSebConfig`), bloqueo de subidas (`allowUploads`), permisos de cámara/micrófono, `quitURLRestart`, User-Agent configurable, `HookedKeys`, Proxy personalizado y soporte para `enableSebBrowser = false`.
  - `src/splash.rs`: `SplashScreen` de arranque y cierre guiado de procesos prohibidos.
  - `src/lockscreen.rs`: pantalla de bloqueo a pantalla completa (`LockScreen`) ante violaciones en tiempo real.
  - `src/log_window.rs`: visor `LogWindow` de eventos en vivo (solo visible si `allowApplicationLog = true`).

### Binario `seb-config-tool` (`src/bin/seb-config-tool.rs` + `src/config_tool.rs`)
- Interfaz de **10 pestañas** para los ajustes implementados. Incluye el restablecimiento del cliente, la edición de reglas y aplicaciones, y el guardado con certificado X.509.
- Protegido al inicio con `hashedAdminPassword` igual que `SEBConfigTool.exe`.

---

## 4. Extensión de WebKitGTK (`seb-web-extension`)

La biblioteca se carga en el proceso web antes de abrir el examen. Comparte con `seb-config` las reglas de URL y el cálculo de hash. Interviene en las peticiones y redirecciones de WebKitGTK para aplicar `URLFilterEnableContentFilter` y acotar `ConfigKeyHash` al origen del examen. También publica la API JavaScript de Config Key en los documentos principales de ese origen.

## 5. Integración de escritorio y Modo Kiosco Wayland (`packaging/`)

- **Doble clic y enlaces:** `packaging/desktop/seb-linux-mime.xml`, `seb-browser.desktop` y `seb-config-tool.desktop`.
- **Sesión Kiosco multi-app:** `packaging/kiosk/seb-linux-kiosk.desktop` registra **`SEB-Linux Kiosk (Wayland)`** en GDM/SDDM usando **`labwc`** (`rc.xml` sin atajos de escritorio), con respaldo automático en **`sway`** y **`cage`**.
