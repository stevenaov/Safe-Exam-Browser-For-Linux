use serde::{Deserialize, Serialize};
use std::env;
use std::fs;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisplayEnvironment {
    pub session_type: String,
    pub wayland_display: Option<String>,
    pub x11_display: Option<String>,
    pub kiosk_compositor_detected: bool,
    pub connected_displays: u32,
    pub connected_connectors: Vec<String>,
    pub has_external_display: bool,
}

pub fn inspect_display_environment() -> DisplayEnvironment {
    let wayland_display = env::var("WAYLAND_DISPLAY").ok().filter(|s| !s.is_empty());
    let x11_display = env::var("DISPLAY").ok().filter(|s| !s.is_empty());
    let session_type = env::var("XDG_SESSION_TYPE")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            if wayland_display.is_some() {
                "wayland".into()
            } else if x11_display.is_some() {
                "x11".into()
            } else {
                "headless".into()
            }
        });

    let kiosk_compositor_detected = detect_kiosk_compositor();
    let connected_connectors = list_drm_connected_connectors();
    let has_external_display = connected_connectors.iter().any(|c| !is_builtin_connector(c));
    let connected_displays = if connected_connectors.is_empty()
        && (wayland_display.is_some() || x11_display.is_some())
    {
        1
    } else {
        connected_connectors.len() as u32
    };

    DisplayEnvironment {
        session_type,
        wayland_display,
        x11_display,
        kiosk_compositor_detected,
        connected_displays,
        connected_connectors,
        has_external_display,
    }
}

fn is_builtin_connector(connector: &str) -> bool {
    let lower = connector.to_ascii_lowercase();
    lower.contains("-edp-")
        || lower.contains("-lvds-")
        || lower.contains("-dsi-")
        || lower.contains("-virtual-")
}

/// Comprueba si el proceso padre (o ancestro cercano) es un compositor kiosco Wayland
/// (`labwc`, `sway`, `cage`, `gamescope`) o si la sesión marcó explícitamente `SEB_KIOSK_SESSION=1`.
fn detect_kiosk_compositor() -> bool {
    if env::var("SEB_KIOSK_SESSION").ok().as_deref() == Some("1") {
        return true;
    }

    let mut current_pid = std::process::id();
    for _ in 0..5 {
        let status_path = format!("/proc/{current_pid}/status");
        let Ok(status) = fs::read_to_string(&status_path) else {
            break;
        };
        let ppid = status
            .lines()
            .find_map(|line| line.strip_prefix("PPid:"))
            .and_then(|v| v.trim().parse::<u32>().ok());

        let Some(parent) = ppid else {
            break;
        };
        if parent <= 1 {
            break;
        }
        if let Ok(comm) = fs::read_to_string(format!("/proc/{parent}/comm")) {
            let name = comm.trim().to_ascii_lowercase();
            if name == "cage" || name == "labwc" || name == "sway" || name == "gamescope" {
                return true;
            }
        }
        current_pid = parent;
    }
    false
}

/// Lista conectores DRM activos en `/sys/class/drm/card*-*/status`.
fn list_drm_connected_connectors() -> Vec<String> {
    let mut connectors = Vec::new();
    if let Ok(entries) = fs::read_dir("/sys/class/drm") {
        for entry in entries.flatten() {
            let status_file = entry.path().join("status");
            if let Ok(status) = fs::read_to_string(status_file) {
                if status.trim() == "connected" {
                    connectors.push(entry.file_name().to_string_lossy().to_string());
                }
            }
        }
    }
    connectors.sort();
    connectors
}
