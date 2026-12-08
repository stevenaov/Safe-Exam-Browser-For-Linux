# Paridad con Safe Exam Browser Oficial y Hoja de Ruta (v0.5.0+)

Este documento detalla de forma estructurada todo lo que le falta a **SEB-Linux (v0.4.0-experimental)** para alcanzar paridad completa con **Safe Exam Browser Desktop para Windows (`seb-win-refactoring`)**, tomando como referencia la arquitectura oficial de sus módulos y definiendo cómo implementarlo de forma nativa en Linux.

---

## Resumen de la compilación de desarrollo

Funciones implementadas:
- Lectura y escritura de archivos `.seb` (`plnd`, `pswd`, `pwcc`, `gzip`, `pkhs` y `phsk`).
- Persistencia del cliente (`SebClientSettings.seb`), protección con contraseña de administrador y utilitario de restablecimiento (`--reset`).
- Navegador kiosco en Rust (`GTK 3` + `WebKitGTK 4.1`) con sesión efímera, barra de tareas, Action Center deslizante y barra superior del navegador estrictamente gobernadas por el archivo `.seb`.
- Controles nativos de Linux para audio, Wi-Fi, teclado en X11 y Sway, batería e inhibición de suspensión.
- Auditoría de seguridad base, monitoreo de procesos, lanzamiento de aplicaciones permitidas y bloqueo o limpieza del portapapeles según la política. El portapapeles aislado sigue pendiente.
- Herramienta gráfica de configuración de 10 pestañas y perfiles de sesión Wayland para labwc, Sway y Cage.

Las pruebas y el alcance de la instalación local se registran en [Estado del proyecto](ESTADO_DEL_PROYECTO.md).

---

## 1. Compatibilidad directa con exámenes y LMS (Prioridad Alta)

Funciones que muchos campus virtuales (Moodle, OpenOLAT, Inspera, ILIAS, Canvas) comprueban activamente durante un examen.

### 1.1. Cabeceras HTTP de verificación y API JavaScript (`window.SafeExamBrowser`)
- **Referencia oficial:** `SafeExamBrowser.Browser/Handlers/ResourceHandler.cs`, `RenderProcessMessageHandler.cs`, `Content/Api.js`, `SafeExamBrowser.Configuration/Cryptography/KeyGenerator.cs`.
- **Implementado en desarrollo:** la extensión Rust `seb-web-extension` conecta `send-request` en WebKitGTK 4.1. Envía `X-SafeExamBrowser-ConfigKeyHash` cuando `sendBrowserExamKey` está activo y la petición pertenece al origen de `startURL`. El documento principal de ese origen recibe `window.SafeExamBrowser.version`, `security.configKey` y `security.updateKeys(callback)`. `examSessionClearCookiesOnStart` corresponde a la gestión de cookies y se maneja por separado.
- **Pendiente:** verificar una matriz de `.seb` oficiales y LMS. `X-SafeExamBrowser-RequestHash`, Browser Exam Key y las funciones de integridad quedan en el alcance de una integración explícita que acepte la identidad de SEB-Linux.

### 1.2. Descarga directa de configuraciones mediante enlaces `seb://` y `sebs://`
- **Referencia oficial:** `SafeExamBrowser.Configuration/DataResources/NetworkResourceLoader.cs`, `ResourceHandler.cs` (`ReplaceSebScheme`).
- **Implementado en desarrollo:** se descarga y valida la configuración remota con HTTP/HTTPS, TLS del sistema, tiempos límite, redirecciones y límite de tamaño. Los enlaces `sebs://` mantienen HTTPS durante las redirecciones. Se aplican las protecciones de la configuración local si el archivo solicita `Configure Client`.
- **Pendiente:** autenticación interactiva HTTP/portal y continuación de la descarga con esa sesión.

### 1.3. Filtro de contenido embebido (`URLFilterEnableContentFilter`)
- **Referencia oficial:** `SafeExamBrowser.Browser/Handlers/ResourceHandler.cs`, `Content/BlockedContent.html`, `Filters/RequestFilter.cs`.
- **Implementado en desarrollo:** se mantienen las reglas de navegación y, al activar `URLFilterEnable` y `URLFilterEnableContentFilter`, la extensión cancela las peticiones de recursos bloqueadas antes de que salgan a la red. Se validó una petición `fetch` directa y otra redirigida.
- **Pendiente:** ampliar la matriz de recursos y motores PDF y verificar la cobertura de peticiones sin documento principal.

### 1.4. Scripts de endurecimiento dentro de la página web
- **Referencia oficial:** `SafeExamBrowser.Browser/Handlers/RenderProcessMessageHandler.cs`, `Content/Clipboard.js`, `Content/PageZoom.js`, `ResourceHandler.cs` (PDF).
- **Implementado en desarrollo:** `allowPrint = false` bloquea el atajo y el evento de impresión de WebKitGTK.
- **Qué falta implementar:**
  - **Bloqueo de zoom táctil/JS (`allowPageZoom = false`):** inyectar `PageZoom.js` para evitar gestos de pellizco o zoom por rueda/script.
  - **Portapapeles virtual aislado (`Clipboard.js`):** permitir copiar/pegar solo dentro del propio navegador sin pasar por el portapapeles del sistema operativo cuando la política es *Isolated*.
  - **Visor PDF seguro:** ocultar la barra de herramientas de descarga/impresión (`#toolbar=0`) cuando se abre un PDF incrustado y las descargas/impresión están deshabilitadas.

### 1.5. Cifrado `.seb` mediante certificados digitales X.509
- **Referencia oficial:** `SafeExamBrowser.Configuration/Cryptography/PublicKeyEncryption.cs`, `PublicKeySymmetricEncryption.cs`, `CertificateStore.cs`.
- **Implementado en desarrollo:** importación de identidades PKCS#12 RSA para leer `pkhs` y `phsk` en el navegador y el editor, exportación híbrida desde el editor y exportación de ambos formatos desde la CLI.
- **Pendiente:** integración con almacenes de identidades del usuario y pruebas adicionales con archivos exportados por Windows.

### 1.6. Fidelidad de las configuraciones al editarlas

- Elaborar una matriz por ajuste que indique si se lee, se aplica y se ha probado en Linux.
- Conservar al guardar las opciones que el editor todavía no maneja. Hoy el editor recompone el plist a partir de los campos del modelo, por lo que una edición puede perder claves ajenas a ese modelo.
- Mostrar qué restricciones obligatorias del examen carecen de soporte antes de iniciar la sesión.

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

### Validación del cliente e integridad

Config Key identifica los ajustes del examen. Browser Exam Key (BEK) incorpora también la identidad de la aplicación y cambia con la versión del cliente. Los exámenes configurados para aceptar exclusivamente un BEK oficial requieren un cliente admitido por la institución. La aprobación de una identidad de SEB-Linux depende de la integración y de las políticas del LMS. [Integración oficial de SEB](https://safeexambrowser.org/developer/seb-integration.html)

SEB-Linux implementa Config Key y lo ha probado en el laboratorio. Queda verificar su aceptación en una instancia Moodle de pruebas con configuraciones producidas por el editor oficial. App Signature Key y SEB Verificator permanecen pendientes.

---

## Orden sugerido de implementación por versiones

| Versión objetivo | Foco principal | Entregables clave |
|---|---|---|
| **v0.5.0** | Compatibilidad LMS mediante Config Key | Config Key HTTP/JavaScript, descarga directa `seb://` / `sebs://`, bloqueo de impresión y filtro de subrecursos. Quedan autenticación interactiva, PDF y validación con Moodle de pruebas. |
| **v0.6.0** | Endurecimiento Linux real | Detector de escritorio remoto y suspensión, servicio `systemd` de bloqueo + auto-restauración, gestión de ventanas de apps permitidas (Zoom) y `Taskview` interno. |
| **v0.7.0** | Identidades y empaquetado | Almacén de certificados, traducciones i18n, diálogos de credenciales/archivos restringidos, paquetes `.rpm` y `.deb` + CI en GitHub Actions. |
| **v0.8.0+** | Ecosistema SEB Server & Proctoring | Cliente completo de `SEB Server` (OAuth2, *Raise Hand*, bloqueo remoto), `Screen Proctoring` y modo táctil/tablet. |
