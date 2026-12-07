# SEB-Linux (v0.4.0-experimental)

Navegador de exámenes en modo kiosco nativo para **Linux** (**Fedora** y **Ubuntu/Debian**), escrito en **Rust** con **GTK 3**, **WebKitGTK 4.1** y sesión **Wayland Kiosco (`labwc` / `sway` / `cage`)**, diseñado como un port completo y fiel al comportamiento e interfaz de Safe Exam Browser Desktop.

> **Aviso:** Proyecto independiente y open-source (MPL-2.0) orientado a aprendizaje, laboratorios Linux y pruebas locales.

## Documentación del proyecto

- **[Estado del Proyecto y Pendientes](docs/ESTADO_DEL_PROYECTO.md)** — Qué está implementado en v0.4.0-experimental, qué se probó y resumen general.
- **[Paridad con SEB Oficial y Hoja de Ruta (v0.5.0+)](docs/PARIDAD_Y_ROADMAP_SEB.md)** — Análisis completo frente a SEB Windows (`seb-win-refactoring`) con todo lo que falta implementar por prioridad y versión.
- **[Arquitectura Técnica](docs/ARQUITECTURA.md)** — Estructura de crates (`seb-config`, `seb-security`, `seb-browser`), controles de sistema Linux, shell SEB y modo kiosco.
- **[Guía de Instalación y Uso](docs/GUIA_USO_E_INSTALACION.md)** — Paso a paso para instalar en Fedora 45 / Ubuntu, configurar Zoom, usar `--reset` y trabajar con el escritorio web de pruebas en WSL2.

## Novedades clave en v0.4.0-experimental (Port completo de SEB Desktop)

- **Visibilidad estricta gobernada por el `.seb`:** la barra de tareas, el panel lateral **Action Center** (`showSideMenu`), la barra superior del navegador (`enableBrowserWindowToolbar`), el menú de navegador (`Zoom`, `Buscar`, `DevTools`) y el botón de logs (`allowApplicationLog` + `showApplicationLogButton`) muestran **únicamente** lo permitido por el archivo `.seb`, replicando `ShellOperation.cs` y `BrowserWindow.xaml.cs` de SEB Windows.
- **Shell de escritorio interactivo (`shell.rs`):**
  - **Action Center** deslizante (`Ctrl+Shift+M` o botón `≡` cuando `showSideMenu = true`).
  - **Audio** con popover deslizador 0–100% + Mute (`wpctl`/`pactl`) y aplicación de volumen/mute inicial (`audioMute`, `audioSetVolumeLevel`, `audioVolumeLevel`).
  - **Red / Wi-Fi** con popover interactivo (`nmcli`) para ver y conectarse a redes cuando `allowWlan = true`.
  - **Teclado** con selector de distribución (`setxkbmap`) cuando `showInputLanguage = true`.
  - **Batería** con alertas visuales según `batteryChargeThresholdLow` y `batteryChargeThresholdCritical`.
  - **Selector multi-ventana** al pulsar *Safe Exam Browser* con ventanas adicionales abiertas.
- **Motor del navegador completo (`browser.rs`):** ajustes independientes para ventana principal y ventanas adicionales (`width`, `height`, `position`, `browserViewMode`, `UrlPolicy`, `allowReload`, `showReloadWarning`), página de bloqueo nativa (`BlockedPage.html`), control de descargas y reconfiguración `.seb` (`allowDownloads`, `downloadAndOpenSebConfig`), control de subidas (`allowUploads`), permisos de cámara/micrófono (`allowVideoCapture`/`allowAudioCapture`), `quitURLRestart`, User-Agent configurable y botón medio del ratón.
- **Energía y pantallas (`seb-security`):** `AlwaysOnGuard` (`systemd-inhibit` para `displayAlwaysOn` / `systemAlwaysOn`), política de pantalla integrada obligatoria (`allowedDisplayBuiltinEnforce`) y portapapeles aislado vs bloqueado.
- **Configuration Tool v0.4.0 y Reset Utility:** todas las opciones de SEB Windows organizadas en 10 pestañas con desplazamiento + botón **Restablecer cliente** y comando `seb-browser --reset`.

## Instalación rápida en Linux

```bash
# Fedora (45 y recientes)
./packaging/install-fedora.sh

# Ubuntu / Debian
./packaging/install-ubuntu.sh
```
