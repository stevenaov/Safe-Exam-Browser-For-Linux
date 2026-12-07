# Paridad con Safe Exam Browser Oficial y Hoja de Ruta (v0.5.0+)

Este documento detalla de forma estructurada todo lo que le falta a **SEB-Linux (v0.4.0-experimental)** para alcanzar paridad completa con **Safe Exam Browser Desktop para Windows (`seb-win-refactoring`)**, tomando como referencia la arquitectura oficial de sus módulos y definiendo cómo implementarlo de forma nativa en Linux.

---

## Resumen rápido de dónde estamos (v0.4.0-experimental)

Ya está implementado y probado:
- Lectura/escritura y cifrado/descifrado de archivos `.seb` (`plnd`, `pswd`, `pwcc`, `gzip`).
- Persistencia del cliente (`SebClientSettings.seb`), protección con contraseña de administrador y utilitario de restablecimiento (`--reset`).
- Navegador kiosco en Rust (`GTK 3` + `WebKitGTK 4.1`) con sesión efímera, barra de tareas, Action Center deslizante y barra superior del navegador estrictamente gobernadas por el archivo `.seb`.
- Controles nativos de Linux: audio (`wpctl`/`pactl`), Wi-Fi (`nmcli`), idioma de teclado (`setxkbmap`), batería (`/sys/class/power_supply`) y prevención de suspensión (`systemd-inhibit`).
- Auditoría de seguridad base: detección de máquina virtual, conteo y tipo de pantallas (interna vs externa), monitoreo de procesos prohibidos, lanzamiento de aplicaciones permitidas (con mapeo Windows → Linux/Flatpak) y gestión de portapapeles.
- Herramienta gráfica completa de configuración (`seb-config-tool`, 10 pestañas) y perfil de sesión Wayland Kiosco (`labwc` / `sway` / `cage`).

---

## 1. Compatibilidad directa con exámenes y LMS (Prioridad Alta)

Funciones que muchos campus virtuales (Moodle, OpenOLAT, Inspera, ILIAS, Canvas) comprueban activamente durante un examen.

### 1.1. Cabeceras HTTP de verificación y API JavaScript (`window.SafeExamBrowser`)
- **Referencia oficial:** `SafeExamBrowser.Browser/Handlers/ResourceHandler.cs`, `RenderProcessMessageHandler.cs`, `Content/Api.js`, `SafeExamBrowser.Configuration/Cryptography/KeyGenerator.cs`.
- **Estado actual:** `crates/seb-config/src/config_key.rs` ya calcula el `ConfigKey` canónico (SHA-256), pero todavía no se inyecta en las peticiones HTTP ni en JavaScript.
- **Qué falta implementar:**
  1. Inyectar en cada petición del marco principal (y del mismo host) las cabeceras:
     - `X-SafeExamBrowser-ConfigKeyHash = SHA256(url_sin_fragmento + configurationKey)` cuando `sendBrowserExamKey` / `examSessionClearCookiesOnStart` / `sendConfigurationKey` esté activo.
     - `X-SafeExamBrowser-RequestHash = SHA256(url_sin_fragmento + browserExamKey)` cuando `browserExamKey` esté habilitado (soportando `customBrowserExamKey`).
  2. Exponer la API JavaScript `window.SafeExamBrowser.security` (`configKey`, `browserExamKey`, `appVersion`, `updateKeys(callback)`).
  3. **Estrategia técnica en Linux (WebKitGTK 4.1):** implementar una `WebKitWebExtension` en C/Rust o un proxy HTTP/HTTPS local transparente para añadir las cabeceras a nivel de red, más `UserContentManager` (`UserScript`) para inyectar `Api.js` al inicio del documento.

### 1.2. Descarga directa de configuraciones mediante enlaces `seb://` y `sebs://`
- **Referencia oficial:** `SafeExamBrowser.Configuration/DataResources/NetworkResourceLoader.cs`, `ResourceHandler.cs` (`ReplaceSebScheme`).
- **Estado actual:** El protocolo `seb://` y `sebs://` está registrado en `.desktop` y reconocido en CLI, pero solo se abren archivos locales o ya descargados.
- **Qué falta implementar:**
  - Convertir `seb://` → `http://` y `sebs://` → `https://`.
  - Descargar el archivo `.seb` remoto (soportando cookies/sesión o autenticación HTTP si el campus la requiere), validar el contenido y lanzar o reconfigurar la sesión automáticamente.

### 1.3. Filtro de contenido embebido (`URLFilterEnableContentFilter`)
- **Referencia oficial:** `SafeExamBrowser.Browser/Handlers/ResourceHandler.cs`, `Content/BlockedContent.html`, `Filters/RequestFilter.cs`.
- **Estado actual:** Se filtran navegaciones de página principal y ventanas emergentes (popups), mostrando `BlockedPage.html`.
- **Qué falta implementar:**
  - Interceptar también sub-recursos (iframes, scripts, hojas de estilo, imágenes, peticiones XHR/fetch) cuando `URLFilterEnableContentFilter = true`.
  - Responder con `BlockedContent.html` o cancelar el recurso según la regla aplicable.

### 1.4. Scripts de endurecimiento dentro de la página web
- **Referencia oficial:** `SafeExamBrowser.Browser/Handlers/RenderProcessMessageHandler.cs`, `Content/Clipboard.js`, `Content/PageZoom.js`, `ResourceHandler.cs` (PDF).
- **Qué falta implementar:**
  - **Bloqueo de impresión (`allowPrint = false`):** sobreescribir `window.print` y bloquear `Ctrl+P` en el motor web.
  - **Bloqueo de zoom táctil/JS (`allowPageZoom = false`):** inyectar `PageZoom.js` para evitar gestos de pellizco o zoom por rueda/script.
  - **Portapapeles virtual aislado (`Clipboard.js`):** permitir copiar/pegar solo dentro del propio navegador sin pasar por el portapapeles del sistema operativo cuando la política es *Isolated*.
  - **Visor PDF seguro:** ocultar la barra de herramientas de descarga/impresión (`#toolbar=0`) cuando se abre un PDF incrustado y las descargas/impresión están deshabilitadas.

### 1.5. Cifrado `.seb` mediante certificados digitales X.509
- **Referencia oficial:** `SafeExamBrowser.Configuration/Cryptography/PublicKeyEncryption.cs`, `PublicKeySymmetricEncryption.cs`, `CertificateStore.cs`.
- **Estado actual:** Se soportan `plnd`, `pswd`, `pwcc` y `gzip`.
- **Qué falta implementar:**
  - Descifrado y cifrado de prefijos `pkph` (cifrado con llave pública/certificado) y `phsk` (cifrado híbrido con certificado + llave simétrica), leyendo certificados instalados en el almacén del usuario/sistema Linux (`~/.config/seb-linux/certs/` o PKCS#12 / sistema).

---

## 2. Seguridad profunda del sistema operativo Linux (Prioridad Alta)

Equivalente nativo en Linux a los módulos `SafeExamBrowser.Service`, `SafeExamBrowser.Lockdown`, `SafeExamBrowser.Monitoring` y `SafeExamBrowser.Applications` de Windows.

### 2.1. Servicio privilegiado de bloqueo y auto-restauración (`seb-linux-lockdown`)
- **Referencia oficial:** `SafeExamBrowser.Service/*`, `SafeExamBrowser.Lockdown/*` (`AutoRestoreMechanism.cs`, `FeatureConfigurationBackup.cs`).
- **Qué falta implementar:**
  - Demonio `systemd` (con autorización `polkit`) que al iniciar el examen:
    - Guarde una copia de respaldo del estado previo del sistema.
    - Bloquee el cambio de terminales virtuales (`Ctrl+Alt+F1..F6` vía `logind` / configuración de sesión).
    - Silencie y pause demonios de notificaciones de escritorio (`D-Bus`).
    - Bloquee acciones de apagar, reiniciar, suspender o cambiar de usuario.
    - Desactive portales de captura/grabación de pantalla (`xdg-desktop-portal` / PipeWire screencast) cuando `allowWindowCapture = false`.
  - **Auto-restauración ante fallos:** si el equipo pierde energía o se cierra abruptamente, el servicio restaura automáticamente la configuración normal en el siguiente arranque.

### 2.2. Detector de sesiones remotas y escritorios compartidos
- **Referencia oficial:** `SafeExamBrowser.Monitoring/RemoteSessionDetector.cs`.
- **Qué falta implementar:**
  - Verificar variables y procesos de acceso remoto: `SSH_CONNECTION`, `DISPLAY` remoto, servidores `Xvnc`/`x11vnc`/`xrdp`/`wayvnc`, y procesos de control remoto (`anydesk`, `teamviewer`, `rustdesk`, `chrome-remote-desktop`, `nomachine`, `parsec`).
  - Bloquear inicio o mostrar `LockScreen` cuando `allowVirtualMachine` / política de sesión remota lo prohíba.

### 2.3. Detector de suspensión o congelamiento del proceso
- **Referencia oficial:** `SafeExamBrowser.Monitoring/Suspension/SuspensionMonitor.cs`, `ThreadMonitor.cs`.
- **Qué falta implementar:**
  - Hilo vigilante con reloj monotónico (`CLOCK_MONOTONIC`) y timeouts aleatorios para detectar si alguien suspendió el sistema o pausó el proceso (`SIGSTOP` / depurador `ptrace` / `TracerPid` en `/proc/self/status`).

### 2.4. Gestión real de ventanas de aplicaciones permitidas y `Taskview` interno
- **Referencia oficial:** `SafeExamBrowser.Applications/*`, `SafeExamBrowser.Monitoring/Applications/ApplicationMonitor.cs`, `SafeExamBrowser.UserInterface.Desktop/Windows/Taskview.xaml.cs`.
- **Estado actual:** SEB-Linux puede lanzar aplicaciones permitidas (ej. Zoom, calculadora) desde la barra de tareas y el Action Center.
- **Qué falta implementar:**
  - Rastrear ventanas abiertas de cada aplicación permitida (vía protocolo Wayland `wlr-foreign-toplevel-management` en `labwc`/`sway`, o X11/EWMH en sesiones X11).
  - Mostrar las ventanas activas de cada aplicación en la barra inferior y en un selector seguro interno (`Taskview`, tipo `Alt+Tab` controlado dentro del kiosco).
  - Bloquear/ocultar ventanas emergentes que no pertenezcan ni al navegador ni a la lista blanca.
  - Terminar limpiamente las aplicaciones lanzadas por la sesión al cerrar el examen.

---

## 3. Funciones avanzadas y ecosistema SEB 3.x (Prioridad Media)

Funciones presentes en SEB Windows utilizadas por universidades con infraestructura avanzada.

### 3.1. Integración con SEB Server
- **Referencia oficial:** `SafeExamBrowser.Server/*`, `SafeExamBrowser.Browser/Integrations/MoodleIntegration.cs`, `EdxIntegration.cs`, `Windows/ExamSelectionDialog.xaml`, `ServerFailureDialog.xaml`, `Controls/*/RaiseHandControl.xaml`.
- **Qué falta implementar:**
  - Flujo OAuth2 y handshake con el servidor SEB (`OAuth2TokenRequest`, `AvailableExamsRequest`, `SelectExamRequest`, `ExamConfigurationRequest`, `FinishHandshakeRequest`).
  - Diálogo de selección de examen al arrancar en modo servidor.
  - Ping periódico, envío de eventos/logs, estado de red y batería (`PingRequest`, `PowerSupplyRequest`, `NetworkAdapterRequest`, `LogRequest`).
  - Extracción automática del identificador del estudiante desde cookies/respuestas del LMS (`MoodleIntegration`, `EdxIntegration`).
  - Control **"Levantar la mano"** (`RaiseHandRequest` / `LowerHandRequest`) en la barra de tareas y Action Center.
  - Recepción de instrucciones remotas del docente: **bloqueo remoto de pantalla** (`LockScreenRequest`), confirmación de desbloqueo y cierre remoto de sesión.

### 3.2. Screen Proctoring (Supervisión de pantalla)
- **Referencia oficial:** `SafeExamBrowser.Proctoring/*`, `Windows/ProctoringWindow.xaml`, `ProctoringFinalizationDialog.xaml`.
- **Qué falta implementar:**
  - Captura periódica y por disparadores (teclado, ratón, cambio de ventana) de pantalla en Wayland/X11.
  - Compresión, metadatos, cifrado y buffer local con cola de transmisión (`TransmissionSpooler`) hacia el servicio de proctoring.
  - Indicador visual en la barra y diálogo de espera al finalizar el examen hasta completar la subida de capturas pendientes.

### 3.3. Modo táctil/móvil, restricción de versión y diálogos completos
- **Referencia oficial:** `SafeExamBrowser.UserInterface.Mobile/*`, `VersionRestrictionOperation.cs`, `CredentialsDialog.xaml`, `FileSystemDialog.xaml`.
- **Qué falta implementar:**
  - Layout adaptado a pantallas táctiles (`touchOptimized = true`) con controles más grandes y soporte de teclado en pantalla.
  - Validación de restricciones de versión (`sebVersion` / `VersionRestrictionOperation`).
  - Diálogo nativo de autenticación HTTP Basic/Digest (`CredentialsDialog`) y selector de archivos restringido a carpetas permitidas (`FileSystemDialog`).

### 3.4. Internacionalización (i18n) y empaquetado nativo
- **Referencia oficial:** `SafeExamBrowser.I18n/*`, `Setup/*`, `SetupBundle/*`.
- **Qué falta implementar:**
  - Sistema de traducciones multi-idioma (español, inglés, alemán, francés, portugués, etc.) automático según el `locale` del sistema.
  - Empaquetado nativo listo para instalar sin compilar:
    - Paquete **`.rpm`** para Fedora (`cargo-generate-rpm` / SPEC oficial + repositorio COPR).
    - Paquete **`.deb`** para Ubuntu/Debian (`cargo-deb` / PPA).
    - Pruebas completas en **Fedora 45 bare-metal** (sesión GDM `SEB-Linux Kiosk (Wayland)` con `labwc`, Zoom real Flatpak/RPM, audio PipeWire, Wi-Fi `nmcli` y `LockScreen` sin `--dev-mode`).
  - Integración continua en GitHub Actions (`.github/workflows/ci.yml`) cuando se habilite el permiso `workflow` en la cuenta de GitHub.

---

## 4. Límite arquitectónico frente al SEB oficial (Transparencia)

### Módulo de Integridad oficial y SEB Verificator (`SafeExamBrowser.Integrity`)
- **Referencia oficial:** `SafeExamBrowser.Integrity/IntegrityModule.cs`, `Verificator.cs`, `Windows/VerificatorOverlay.xaml`.
- **Por qué no puede ser 100% idéntico de forma independiente:**
  - Las versiones oficiales de Windows y macOS incorporan un módulo de integridad de código cerrado firmado criptográficamente por **ETH Zürich / SEB Alliance**.
  - Ese módulo genera la **App Signature Key (ASK)**, el **Browser Exam Key (BEK)** oficial vinculado a la firma del binario y los códigos QR dinámicos del **SEB Verificator**.
  - Un cliente comunitario de Linux **no puede ni debe** falsificar esa firma privada.
- **Cómo convive SEB-Linux con esto:**
  - Funciona de forma legítima y completa con exámenes que validan mediante **Config Key**, reglas estándar de Moodle/LMS, o instituciones que admitan la firma/clave propia de SEB-Linux.
  - Si en el futuro el proyecto se integra con la comunidad oficial o instituciones Linux, la arquitectura de claves ya está preparada para enchufar un módulo de firma propio.

---

## Orden sugerido de implementación por versiones

| Versión objetivo | Foco principal | Entregables clave |
|---|---|---|
| **v0.5.0** | Compatibilidad total con Moodle/LMS | Cabeceras `ConfigKeyHash` / `RequestHash`, API JS `window.SafeExamBrowser`, descarga directa `seb://` / `sebs://`, bloqueo de impresión/PDF y filtro de contenido embebido. |
| **v0.6.0** | Endurecimiento Linux real | Detector de escritorio remoto y suspensión, servicio `systemd` de bloqueo + auto-restauración, gestión de ventanas de apps permitidas (Zoom) y `Taskview` interno. |
| **v0.7.0** | Cifrado completo y empaquetado | Certificados X.509 (`pkph`/`phsk`), traducciones i18n, diálogos de credenciales/archivos restringidos, paquetes `.rpm` y `.deb` + CI en GitHub Actions. |
| **v0.8.0+** | Ecosistema SEB Server & Proctoring | Cliente completo de `SEB Server` (OAuth2, *Raise Hand*, bloqueo remoto), `Screen Proctoring` y modo táctil/tablet. |
