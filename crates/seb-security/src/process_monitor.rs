use seb_config::ProcessRule;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProhibitedProcessHit {
    pub pid: u32,
    pub name: String,
    pub cmdline: String,
    pub matched_rule: String,
}

/// Lista base de herramientas de captura de pantalla y acceso remoto en Linux.
pub const DEFAULT_LINUX_WATCHLIST: &[&str] = &[
    "obs",
    "flameshot",
    "spectacle",
    "gnome-screenshot",
    "kazam",
    "simplescreenrecorder",
    "anydesk",
    "teamviewer",
    "rustdesk",
    "x11vnc",
    "wayvnc",
    "scrcpy",
];

/// Escanea `/proc` en Linux y devuelve los procesos activos que coinciden con reglas prohibidas.
pub fn scan_prohibited_processes(config_rules: &[ProcessRule]) -> Vec<ProhibitedProcessHit> {
    let mut blocked_terms: Vec<String> = config_rules
        .iter()
        .filter(|r| r.active)
        .map(|r| normalize_exec(&r.executable))
        .filter(|s| !s.is_empty())
        .collect();

    for &default_proc in DEFAULT_LINUX_WATCHLIST {
        let term = default_proc.to_string();
        if !blocked_terms.contains(&term) {
            blocked_terms.push(term);
        }
    }

    let my_pid = std::process::id();
    let mut hits = Vec::new();

    let Ok(entries) = fs::read_dir("/proc") else {
        return hits;
    };

    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let Some(pid_str) = file_name.to_str() else {
            continue;
        };
        let Ok(pid) = pid_str.parse::<u32>() else {
            continue;
        };
        if pid == my_pid {
            continue;
        }

        let proc_dir = entry.path();
        let name = read_comm(&proc_dir).unwrap_or_default();
        let cmdline = read_cmdline(&proc_dir).unwrap_or_default();
        if name.is_empty() && cmdline.is_empty() {
            continue;
        }

        let name_lower = name.to_ascii_lowercase();
        let cmd_lower = cmdline.to_ascii_lowercase();

        for rule in &blocked_terms {
            if matches_process(&name_lower, &cmd_lower, rule) {
                hits.push(ProhibitedProcessHit {
                    pid,
                    name: name.clone(),
                    cmdline: cmdline.clone(),
                    matched_rule: rule.clone(),
                });
                break;
            }
        }
    }

    hits
}

/// Intenta cerrar un proceso prohibido (SIGTERM o SIGKILL si `strong_kill` es true).
pub fn terminate_process(pid: u32, strong_kill: bool) -> bool {
    let sig = if strong_kill { "-9" } else { "-15" };
    std::process::Command::new("kill")
        .args([sig, &pid.to_string()])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn normalize_exec(raw: &str) -> String {
    let base = Path::new(raw)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(raw);
    base.trim()
        .trim_end_matches(".exe")
        .to_ascii_lowercase()
}

fn read_comm(proc_dir: &Path) -> Option<String> {
    fs::read_to_string(proc_dir.join("comm"))
        .ok()
        .map(|s| s.trim().to_string())
}

fn read_cmdline(proc_dir: &Path) -> Option<String> {
    let raw = fs::read(proc_dir.join("cmdline")).ok()?;
    if raw.is_empty() {
        return None;
    }
    let parts: Vec<String> = raw
        .split(|&b| b == 0)
        .filter(|s| !s.is_empty())
        .map(|s| String::from_utf8_lossy(s).to_string())
        .collect();
    Some(parts.join(" "))
}

fn matches_process(comm_lower: &str, cmdline_lower: &str, rule: &str) -> bool {
    if comm_lower == rule {
        return true;
    }
    // Coincidencia con el primer token del cmdline (ejecutable real, ej. /usr/bin/obs)
    if let Some(first_arg) = cmdline_lower.split_whitespace().next() {
        let base = Path::new(first_arg)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(first_arg);
        if base == rule {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_exe_names() {
        assert_eq!(normalize_exec("OBS.exe"), "obs");
        assert_eq!(normalize_exec("/usr/bin/flameshot"), "flameshot");
    }

    #[test]
    fn matches_exact_process_name_without_false_positives() {
        assert!(matches_process("obs", "/usr/bin/obs --minimize", "obs"));
        assert!(!matches_process("obsidian", "/usr/bin/obsidian", "obs"));
    }
}
