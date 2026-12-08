# Estado del Proyecto — SEB-Linux (v0.4.0-experimental)

**Última actualización:** 7 de diciembre de 2026  
**Entorno de pruebas:** Fedora Linux 45 en WSL2, con XFCE y GNOME por noVNC y labwc para el laboratorio de integración. `rustc 1.100.0`, `GTK 3.24.52`, `WebKitGTK 2.54.3`.

---

## Resumen: estado actual (v0.4.0-experimental)

SEB-Linux cuenta con una **base experimental de navegador kiosco y un editor de configuraciones `.seb`**. Los binarios instalados en Fedora WSL2 incluyen cambios de desarrollo hacia v0.5.0. La versión publicada sigue siendo `v0.4.0-experimental`.

### Verificación de la compilación de desarrollo

- `cargo test --workspace` pasa **15 pruebas unitarias** (`11` en `seb-config`, `3` en `seb-security` y `1` en `seb-browser`).
- En el laboratorio de WSL2 se verificaron la descarga por `seb://` y `sebs://`, la validación TLS, Config Key por HTTP y JavaScript, el filtro de subrecursos, las descargas y `quitURLRestart`. El intercambio de `pkhs` y `phsk` se comprobó con OpenSSL, con pruebas adicionales de interoperabilidad con Windows pendientes.
- Se verificaron la apertura de GNOME en Chrome y la recuperación del escritorio al cerrar su sesión. Esta configuración sirve para probar la aplicación dentro de WSL2. La validación de aislamiento, Zoom y pantallas corresponde a Fedora nativo.

## Trabajo hacia v0.5.0

- `seb://` y `sebs://` descargan y validan el `.seb` antes de abrir la sesión. Se conservan los bytes originales cuando se aplica una configuración de cliente. La descarga directa admite redirecciones y cookies de la misma carga. El inicio de sesión interactivo del portal queda pendiente.
- La extensión Rust para WebKitGTK aplica el filtro de subrecursos cuando ambas opciones de filtrado están activas. La cabecera `ConfigKeyHash` se envía al mismo origen de `startURL` si `sendBrowserExamKey` está activo. La API JavaScript ofrece Config Key en el documento principal de ese origen.
- Se aplica `allowPrint` al evento de impresión de WebKitGTK y `downloadPDFFiles` a las respuestas PDF. Se unificaron la autorización y el guardado atómico de ajustes del cliente entre CLI y editor, y se aislaron las descargas `.seb` en directorios temporales únicos.
- Cuando se usa `quitURLRestart`, SEB-Linux espera la limpieza de los datos web antes de navegar otra vez a `startURL`. El reinicio cierra ventanas adicionales y respeta las dos opciones de limpieza de cookies. La URL de salida se procesa desde la ventana principal y las adicionales.
- El navegador y el editor abren configuraciones `pkhs` y `phsk` con una identidad PKCS#12 y clave RSA. El editor exporta en `phsk`. La CLI permite exportar en ambos formatos conservando el plist de entrada.
- La sesión `labwc` tiene bindings explícitos para evitar que el compositor active sus atajos predeterminados. El lanzador separa las sesiones web de Cage y las multiventana de labwc/Sway. Queda pendiente la validación del kiosco y de Zoom en hardware nativo.

---

## Qué está implementado y verificado

### 1. Configuraciones `.seb` (`seb-config`)
- [x] Contenedores `plnd`, `pswd` y `pwcc` (RNCryptor AES-256-CBC + HMAC-SHA256, contraseña vacía automática y hash SHA-256 para `pwcc`).
- [x] Claves y valores por defecto implementados tomando como referencia `Keys.cs` y `DataValues.cs` de SEB Windows 3.x:
  - Ventana principal y ventanas adicionales independientes (`allowAddressBar`, `allowNavigation`, `allowReload`, `showReloadWarning`, `UrlPolicy`, `width`, `height`, `position`, `browserViewMode`).
  - `showSideMenu` (Action Center), `taskBarHeight`, `touchOptimized`, `allowApplicationLog` + `showApplicationLogButton`, `showQRVerifyButton`.
  - Audio (`audioControlEnabled`, `audioMute`, `audioSetVolumeLevel`, `audioVolumeLevel`) y batería (`batteryChargeThresholdLow`, `batteryChargeThresholdCritical`).
  - Navegador (`enableSebBrowser`, User-Agent personalizado/sufijo, `browserWindowTitleSuffix`, cámara/micrófono, botón medio/derecho, `quitURLRestart`, cookies/caché).
  - Pantallas y energía (`allowedDisplayBuiltinEnforce`, `allowedDisplaysIgnoreFailure`, `displayAlwaysOn`, `systemAlwaysOn`, `allowScreenSharing`).
- [x] Filtro de URLs (*Allow/Block*, wildcards, regex) y cálculo canónico de *Config Key*.

### 2. Controles y seguridad nativa Linux (`seb-security`)
- [x] Detección de VMs/WSL2, escaneo y cierre de procesos prohibidos en `/proc`, y bloqueo y limpieza del portapapeles. La política de aislamiento aún requiere un portapapeles interno para copiar y pegar dentro del navegador.
- [x] Lanzador de aplicaciones permitidas (`permittedProcesses`) con `autostart`, botón en barra y mapeo automático a Linux/Flatpak (Zoom, Calculadora, GeoGebra, LibreOffice, VS Code).
- [x] Conteo de pantallas en `/sys/class/drm` + validación de pantalla integrada obligatoria (`allowedDisplayBuiltinEnforce`).
- [x] Control de **Audio** (`wpctl`/`pactl` + política inicial), **Wi-Fi** (`nmcli`), **Teclado** (`setxkbmap` en X11 e IPC en Sway), **Batería** (`/sys/class/power_supply`) e inhibidor de suspensión (`systemd-inhibit` para `displayAlwaysOn`/`systemAlwaysOn`).

### 3. Shell SEB Desktop y Motor del Navegador (`seb-browser`)
- [x] **Visibilidad estricta según `.seb`:**
  - En la barra inferior solo aparecen los controles habilitados en el `.seb` (ya no muestra Log, Acerca de ni Recargar si no están habilitados por la configuración).
  - **Action Center** deslizante (`showSideMenu`, atajo `Ctrl+Shift+M`) con aplicaciones, Acerca de, Registro (solo si `allowApplicationLog`), Audio, Wi-Fi, Teclado, Reloj y Salir.
  - Popovers interactivos en barra de tareas para **Volumen (0–100% + Mute)**, **Redes Wi-Fi (`nmcli`)**, **Idioma de teclado** y **Selector de ventanas abiertas**.
- [x] **Barra superior fiel a `BrowserWindow.xaml`:** solo visible cuando `enableBrowserWindowToolbar = true`; incluye Inicio (con confirmación/contraseña), Atrás/Adelante dinámicos, Recargar (con advertencia `showReloadWarning` también en `F5`), barra de direcciones condicional, visor de Descargas y Menú `≡` (Zoom, Buscar con *Mayús./Minús.*, DevTools).
- [x] **Motor WebKitGTK 4.1:** `BlockedPage.html` nativa cuando el filtro bloquea una URL, descargas controladas (`allowDownloads` + carpeta temporal/personalizada) y descarga/apertura de `.seb` (`downloadAndOpenSebConfig`), bloqueo de subidas (`allowUploads`), permisos de cámara/micrófono, `quitURLRestart`, `enableSebBrowser = false`, Proxy personalizado, `SplashScreen`, `LockScreen` y `LogWindow`.
- [x] **Persistencia `ConfigureClient` (`sebConfigPurpose = 1`)** en `~/.config/seb-linux/SebClientSettings.seb` + comando **`seb-browser --reset`** (equivalente a `SEBResetUtility`).

### 4. Herramienta gráfica `SEB-Linux Configuration Tool` (`seb-config-tool`)
- [x] 10 pestañas para las opciones implementadas, tablas interactivas de Aplicaciones y Reglas URL, botón **Restablecer configuración local del cliente**, botón **Probar en SEB-Linux** y protección con `hashedAdminPassword`.

---

## Pendientes y hoja de ruta (v0.5.0+)

1. **Verificación en Fedora 45 real (hardware nativo fuera de WSL2):**
   - Probar sesión **`SEB-Linux Kiosk (Wayland)`** desde GDM con `labwc`, convivencia con **Zoom** nativo/Flatpak, `nmcli` Wi-Fi real, PipeWire audio real y `LockScreen` con monitor externo.
2. **Empaquetado nativo `.rpm` y `.deb`:**
   - Paquetes instalables para Fedora y Ubuntu/Debian (`cargo-generate-rpm` / `cargo-deb`).
3. **Identidades del sistema:**
   - Integrar almacenes gestionados de claves privadas y validar más configuraciones producidas por el editor de Windows.
4. **Compatibilidad LMS y seguridad Linux:**
   - Validar Config Key contra configuraciones generadas por el cliente oficial y una instancia Moodle de pruebas. Completar autenticación para configuraciones remotas, PDF y portapapeles aislado. Ver la hoja de ruta para el servicio de bloqueo, Taskview y SEB Server.

---

## Nota sobre uso académico

Este proyecto es una implementación open-source independiente para Linux. Antes de usarlo en una evaluación oficial de una universidad, verifica siempre las normas de tu institución y considera que cualquier examen que exija un *Browser Exam Key (BEK)* ligado a un binario firmado oficial de Windows/macOS seguirá requiriendo el cliente oficial de SEB.
