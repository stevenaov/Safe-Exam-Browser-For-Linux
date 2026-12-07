use std::process::{Command, Stdio};

/// Limpia el portapapeles de Wayland y/o X11 para evitar copiar/pegar contenido externo.
pub fn clear_clipboard() {
    // Wayland (wl-clipboard)
    if std::env::var("WAYLAND_DISPLAY").is_ok() {
        let _ = Command::new("wl-copy")
            .arg("--clear")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = Command::new("wl-copy")
            .args(["--primary", "--clear"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    // X11 (xclip / xsel)
    if std::env::var("DISPLAY").is_ok() {
        let _ = Command::new("xsel")
            .args(["-bc"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = Command::new("xsel")
            .args(["-pc"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}
