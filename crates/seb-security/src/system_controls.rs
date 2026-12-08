use seb_config::AudioConfig;
use std::fs;
use std::process::{Child, Command, Stdio};

#[derive(Debug, Clone)]
pub struct AudioState {
    pub volume_percent: u32,
    pub muted: bool,
    pub sink_name: String,
    pub available: bool,
}

impl Default for AudioState {
    fn default() -> Self {
        Self {
            volume_percent: 50,
            muted: false,
            sink_name: "Audio del sistema".into(),
            available: false,
        }
    }
}

/// Lee el estado actual del audio en Linux (PipeWire `wpctl` con respaldo PulseAudio `pactl`).
pub fn get_audio_state() -> AudioState {
    if let Ok(out) = Command::new("wpctl")
        .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
        .output()
    {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            // Ejemplo: "Volume: 0.65" o "Volume: 0.65 [MUTED]"
            let muted = text.contains("MUTED");
            let vol = text
                .split_whitespace()
                .nth(1)
                .and_then(|s| s.parse::<f32>().ok())
                .map(|v| (v * 100.0).round().clamp(0.0, 100.0) as u32)
                .unwrap_or(50);
            let sink_name = get_wpctl_sink_name().unwrap_or_else(|| "Salida PipeWire".into());
            return AudioState {
                volume_percent: vol,
                muted,
                sink_name,
                available: true,
            };
        }
    }

    if let Ok(out) = Command::new("pactl")
        .args(["get-sink-volume", "@DEFAULT_SINK@"])
        .output()
    {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            let vol = text
                .split_whitespace()
                .find_map(|tok| tok.strip_suffix('%').and_then(|n| n.parse::<u32>().ok()))
                .unwrap_or(50)
                .min(100);
            let muted = Command::new("pactl")
                .args(["get-sink-mute", "@DEFAULT_SINK@"])
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).contains("yes"))
                .unwrap_or(false);
            return AudioState {
                volume_percent: vol,
                muted,
                sink_name: "Salida PulseAudio".into(),
                available: true,
            };
        }
    }

    AudioState::default()
}

fn get_wpctl_sink_name() -> Option<String> {
    let out = Command::new("wpctl")
        .args(["inspect", "@DEFAULT_AUDIO_SINK@"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        if let Some(rest) = line.trim().strip_prefix("* node.description = ") {
            return Some(rest.trim_matches('"').to_string());
        }
        if let Some(rest) = line.trim().strip_prefix("node.description = ") {
            return Some(rest.trim_matches('"').to_string());
        }
    }
    None
}

pub fn set_audio_volume(percent: u32) {
    let pct = percent.min(100);
    let ok = Command::new("wpctl")
        .args(["set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{pct}%")])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !ok {
        let _ = Command::new("pactl")
            .args(["set-sink-volume", "@DEFAULT_SINK@", &format!("{pct}%")])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

pub fn set_audio_mute(muted: bool) {
    let flag = if muted { "1" } else { "0" };
    let ok = Command::new("wpctl")
        .args(["set-mute", "@DEFAULT_AUDIO_SINK@", flag])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !ok {
        let _ = Command::new("pactl")
            .args(["set-sink-mute", "@DEFAULT_SINK@", flag])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

pub fn toggle_audio_mute() {
    let ok = Command::new("wpctl")
        .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !ok {
        let _ = Command::new("pactl")
            .args(["set-sink-mute", "@DEFAULT_SINK@", "toggle"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

/// Aplica la política de audio inicial definida en el archivo `.seb` (`audioMute`, `audioSetVolumeLevel`, `audioVolumeLevel`).
pub fn apply_initial_audio_policy(audio: &AudioConfig) {
    if audio.set_initial_volume {
        set_audio_volume(audio.initial_volume);
    }
    if audio.mute_audio {
        set_audio_mute(true);
    }
}

#[derive(Debug, Clone)]
pub struct WifiNetwork {
    pub ssid: String,
    pub signal: u32,
    pub security: String,
    pub active: bool,
}

#[derive(Debug, Clone)]
pub struct NetworkSummary {
    pub connected: bool,
    pub wireless: bool,
    pub interface_name: String,
    pub description: String,
}

pub fn read_network_summary() -> NetworkSummary {
    if let Ok(entries) = fs::read_dir("/sys/class/net") {
        let mut wired_fallback: Option<String> = None;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name == "lo" {
                continue;
            }
            let state = fs::read_to_string(entry.path().join("operstate"))
                .unwrap_or_default()
                .trim()
                .to_string();
            if state == "up" {
                if name.starts_with("wl") {
                    return NetworkSummary {
                        connected: true,
                        wireless: true,
                        interface_name: name.clone(),
                        description: format!("Wi-Fi conectado ({name})"),
                    };
                }
                wired_fallback = Some(name);
            }
        }
        if let Some(name) = wired_fallback {
            return NetworkSummary {
                connected: true,
                wireless: false,
                interface_name: name.clone(),
                description: format!("Red cableada ({name})"),
            };
        }
    }

    NetworkSummary {
        connected: false,
        wireless: false,
        interface_name: String::new(),
        description: "Sin conexión de red".into(),
    }
}

/// Lista redes Wi-Fi cercanas mediante `nmcli` (NetworkManager).
pub fn list_wifi_networks() -> Vec<WifiNetwork> {
    let Ok(out) = Command::new("nmcli")
        .args(["-t", "-f", "IN-USE,SSID,SIGNAL,SECURITY", "dev", "wifi", "list"])
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let mut nets = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let parts: Vec<&str> = line.split(':').collect();
        if parts.len() < 4 {
            continue;
        }
        let active = parts[0].trim() == "*";
        let ssid = parts[1].trim().to_string();
        if ssid.is_empty() || !seen.insert(ssid.clone()) {
            continue;
        }
        let signal = parts[2].trim().parse::<u32>().unwrap_or(0);
        let security = parts[3].trim().to_string();
        nets.push(WifiNetwork {
            ssid,
            signal,
            security,
            active,
        });
    }
    nets.sort_by(|a, b| b.active.cmp(&a.active).then_with(|| b.signal.cmp(&a.signal)));
    nets
}

pub fn connect_wifi_network(ssid: &str, password: Option<&str>) -> Result<(), String> {
    let mut cmd = Command::new("nmcli");
    cmd.args(["dev", "wifi", "connect", ssid]);
    if let Some(pwd) = password.filter(|p| !p.is_empty()) {
        cmd.args(["password", pwd]);
    }
    let out = cmd
        .output()
        .map_err(|e| format!("No se pudo ejecutar nmcli: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() {
            "No se pudo conectar a la red Wi-Fi.".into()
        } else {
            err
        })
    }
}

#[derive(Debug, Clone)]
pub struct KeyboardLayoutItem {
    pub code: String,
    pub label: String,
    pub active: bool,
}

/// Consulta sway por IPC en Wayland y `setxkbmap` en una sesión X11.
pub fn list_keyboard_layouts() -> Vec<KeyboardLayoutItem> {
    if wayland_session() {
        return sway_keyboard_layouts().unwrap_or_default();
    }

    if let Ok(out) = Command::new("setxkbmap").arg("-query").output() {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            if let Some(line) = text.lines().find(|l| l.trim_start().starts_with("layout:")) {
                let raw = line.split(':').nth(1).unwrap_or("").trim();
                let mut items: Vec<KeyboardLayoutItem> = raw
                    .split(',')
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .enumerate()
                    .map(|(idx, code)| KeyboardLayoutItem {
                        code: code.to_string(),
                        label: layout_display_name(code),
                        active: idx == 0,
                    })
                    .collect();
                if items.len() == 1 {
                    let current = items[0].code.clone();
                    for extra in ["es", "latam", "us"] {
                        if extra != current {
                            items.push(KeyboardLayoutItem {
                                code: extra.into(),
                                label: layout_display_name(extra),
                                active: false,
                            });
                        }
                    }
                }
                if !items.is_empty() {
                    return items;
                }
            }
        }
    }

    let current = detect_current_keyboard_code();
    let mut items = vec![KeyboardLayoutItem {
        code: current.to_ascii_lowercase(),
        label: layout_display_name(&current),
        active: true,
    }];
    for extra in ["es", "latam", "us"] {
        if !extra.eq_ignore_ascii_case(&current) {
            items.push(KeyboardLayoutItem {
                code: extra.into(),
                label: layout_display_name(extra),
                active: false,
            });
        }
    }
    items
}

pub fn detect_current_keyboard_code() -> String {
    if wayland_session() {
        return sway_keyboard_layouts()
            .and_then(|layouts| layouts.into_iter().find(|layout| layout.active))
            .map(|layout| layout.label)
            .unwrap_or_else(|| "Teclado".into());
    }
    if let Ok(out) = Command::new("setxkbmap").arg("-query").output() {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            if let Some(line) = text.lines().find(|l| l.trim_start().starts_with("layout:")) {
                if let Some(first) = line
                    .split(':')
                    .nth(1)
                    .and_then(|r| r.split(',').next())
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                {
                    return first.to_ascii_uppercase();
                }
            }
        }
    }
    let lang = std::env::var("LANG").unwrap_or_else(|_| "es".into());
    lang.split(['_', '.'])
        .next()
        .unwrap_or("ES")
        .to_ascii_uppercase()
}

pub fn switch_keyboard_layout(code: &str) -> bool {
    if wayland_session() {
        if std::env::var_os("SWAYSOCK").is_none() || code.parse::<usize>().is_err() {
            return false;
        }
        return Command::new("swaymsg")
            .args(["-t", "command", "input", "type:keyboard", "xkb_switch_layout", code])
            .output()
            .is_ok_and(|output| output.status.success());
    }
    Command::new("setxkbmap")
        .arg(code)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn wayland_session() -> bool {
    match std::env::var("XDG_SESSION_TYPE").as_deref() {
        Ok("x11") => false,
        Ok("wayland") => true,
        _ => std::env::var_os("WAYLAND_DISPLAY").is_some_and(|display| !display.is_empty()),
    }
}

fn sway_keyboard_layouts() -> Option<Vec<KeyboardLayoutItem>> {
    std::env::var_os("SWAYSOCK").filter(|socket| !socket.is_empty())?;
    let output = Command::new("swaymsg").args(["-r", "-t", "get_inputs"]).output().ok()?;
    if !output.status.success() {
        return None;
    }
    parse_sway_layouts(&output.stdout)
}

fn parse_sway_layouts(data: &[u8]) -> Option<Vec<KeyboardLayoutItem>> {
    #[derive(serde::Deserialize)]
    struct Input {
        xkb_layout_names: Option<Vec<String>>,
        xkb_active_layout_index: Option<usize>,
    }

    let mut keyboards = serde_json::from_slice::<Vec<Input>>(data).ok()?.into_iter()
        .filter_map(|input| input.xkb_layout_names.zip(input.xkb_active_layout_index));
    let (layouts, active) = keyboards.next()?;
    if keyboards.any(|(other_layouts, _)| other_layouts != layouts) {
        return None;
    }
    Some(layouts.into_iter().enumerate().map(|(index, label)| KeyboardLayoutItem {
        code: index.to_string(),
        label,
        active: active == index,
    }).collect())
}

#[cfg(test)]
mod keyboard_tests {
    use super::parse_sway_layouts;

    #[test]
    fn sway_layouts_use_configured_indices_and_skip_non_keyboards() {
        let inputs = br#"[
            {"type":"touchpad"},
            {"xkb_layout_names":["English (US)","Spanish (Latin American)"],"xkb_active_layout_index":1},
            {"xkb_layout_names":["English (US)","Spanish (Latin American)"],"xkb_active_layout_index":1}
        ]"#;
        let layouts = parse_sway_layouts(inputs).unwrap();
        assert_eq!(layouts[0].code, "0");
        assert!(!layouts[0].active);
        assert_eq!(layouts[1].code, "1");
        assert!(layouts[1].active);
    }
}

fn layout_display_name(code: &str) -> String {
    match code.to_ascii_lowercase().as_str() {
        "es" => "Español (ES)".into(),
        "latam" => "Español Latinoamérica (LATAM)".into(),
        "us" | "en" => "Inglés (US)".into(),
        "de" => "Alemán (DE)".into(),
        "fr" => "Francés (FR)".into(),
        "pt" | "br" => "Portugués (PT/BR)".into(),
        other => other.to_ascii_uppercase(),
    }
}

#[derive(Debug, Clone)]
pub struct BatteryInfo {
    pub capacity: u32,
    pub charging: bool,
    pub status: String,
}

pub fn read_battery_info() -> Option<BatteryInfo> {
    let entries = fs::read_dir("/sys/class/power_supply").ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        if !name_str.starts_with("BAT") {
            continue;
        }
        let cap_str = fs::read_to_string(entry.path().join("capacity")).ok()?;
        let capacity: u32 = cap_str.trim().parse().unwrap_or(100).min(100);
        let status = fs::read_to_string(entry.path().join("status"))
            .unwrap_or_default()
            .trim()
            .to_string();
        let charging = status.eq_ignore_ascii_case("charging") || status.eq_ignore_ascii_case("full");
        return Some(BatteryInfo {
            capacity,
            charging,
            status,
        });
    }
    None
}

/// Inhibidor de suspensión y apagado de pantalla (`displayAlwaysOn` / `systemAlwaysOn`).
pub struct AlwaysOnGuard {
    inhibit_child: Option<Child>,
}

impl AlwaysOnGuard {
    pub fn acquire(display_always_on: bool, system_always_on: bool) -> Self {
        if !display_always_on && !system_always_on {
            return Self {
                inhibit_child: None,
            };
        }

        let what = match (display_always_on, system_always_on) {
            (true, true) => "idle:sleep",
            (true, false) => "idle",
            (false, true) => "sleep",
            (false, false) => return Self { inhibit_child: None },
        };

        let child = Command::new("systemd-inhibit")
            .args([
                &format!("--what={what}"),
                "--who=SEB-Linux",
                "--why=Sesión de examen Safe Exam Browser",
                "--mode=block",
                "sleep",
                "infinity",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok();

        Self {
            inhibit_child: child,
        }
    }
}

impl Drop for AlwaysOnGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.inhibit_child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
