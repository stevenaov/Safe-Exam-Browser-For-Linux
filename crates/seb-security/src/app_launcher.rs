use seb_config::ProcessRule;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

#[derive(Debug, Clone)]
pub struct ResolvedCommand {
    pub program: String,
    pub args: Vec<String>,
}

/// Resuelve un ejecutable de `permittedProcesses` (nativo de Linux o nombre común de Windows)
/// a un comando ejecutable real instalado en el sistema Linux (nativo o Flatpak).
pub fn resolve_linux_command(rule: &ProcessRule) -> Option<ResolvedCommand> {
    let raw = if !rule.executable.trim().is_empty() {
        rule.executable.trim()
    } else {
        rule.original_name.trim()
    };
    if raw.is_empty() {
        return None;
    }

    // 1. Si es una ruta absoluta ejecutable en Linux, usarla directamente.
    if raw.starts_with('/') && Path::new(raw).exists() {
        return Some(ResolvedCommand {
            program: raw.to_string(),
            args: rule.arguments.clone(),
        });
    }

    // 2. Normalizar quitando ruta y sufijo .exe
    let base = Path::new(raw)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(raw)
        .trim_end_matches(".exe")
        .trim_end_matches(".EXE")
        .to_ascii_lowercase();

    // 3. Buscar coincidencia directa en PATH.
    if command_exists(&base) {
        return Some(ResolvedCommand {
            program: base,
            args: rule.arguments.clone(),
        });
    }

    // 4. Mapeo automático de apps frecuentes (Windows/SEB -> Linux nativo o Flatpak).
    let candidates: &[(&str, &[&str])] = match base.as_str() {
        "zoom" | "zoomworkplace" => &[
            ("zoom", &[]),
            ("flatpak", &["run", "us.zoom.Zoom"]),
        ],
        "calc" | "calculator" | "calculatorapp" => &[
            ("gnome-calculator", &[]),
            ("kcalc", &[]),
            ("qalculate-gtk", &[]),
            ("galculator", &[]),
        ],
        "geogebra" | "geogebracalculator" => &[
            ("geogebra", &[]),
            ("flatpak", &["run", "org.geogebra.GeoGebra"]),
        ],
        "notepad" => &[("gnome-text-editor", &[]), ("kwrite", &[]), ("gedit", &[])],
        "soffice" | "libreoffice" | "winword" | "excel" => &[
            ("libreoffice", &[]),
            ("flatpak", &["run", "org.libreoffice.LibreOffice"]),
        ],
        "code" => &[
            ("code", &[]),
            ("flatpak", &["run", "com.visualstudio.code"]),
        ],
        _ => &[],
    };

    for (prog, prefix_args) in candidates {
        if *prog == "flatpak" {
            if let Some(app_id) = prefix_args.get(1) {
                if flatpak_installed(app_id) {
                    let mut args: Vec<String> =
                        prefix_args.iter().map(|s| (*s).to_string()).collect();
                    args.extend(rule.arguments.clone());
                    return Some(ResolvedCommand {
                        program: "flatpak".into(),
                        args,
                    });
                }
            }
        } else if command_exists(prog) {
            let mut args: Vec<String> = prefix_args.iter().map(|s| (*s).to_string()).collect();
            args.extend(rule.arguments.clone());
            return Some(ResolvedCommand {
                program: (*prog).to_string(),
                args,
            });
        }
    }

    None
}

/// Administra el ciclo de vida de aplicaciones permitidas lanzadas durante el examen.
#[derive(Default)]
pub struct AppLauncher {
    children: Mutex<Vec<Child>>,
}

impl AppLauncher {
    pub fn new() -> Self {
        Self {
            children: Mutex::new(Vec::new()),
        }
    }

    /// Lanza una aplicación permitida si existe en el sistema.
    pub fn launch(&self, rule: &ProcessRule) -> Result<String, String> {
        let Some(cmd) = resolve_linux_command(rule) else {
            return Err(format!(
                "No se encontró '{}' instalado en este sistema Linux.",
                rule.display_title()
            ));
        };

        let child = Command::new(&cmd.program)
            .args(&cmd.args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("No se pudo iniciar {}: {e}", cmd.program))?;

        let label = format!("{} (PID {})", rule.display_title(), child.id());
        if let Ok(mut guard) = self.children.lock() {
            guard.push(child);
        }
        Ok(label)
    }

    /// Lanza automáticamente todas las apps permitidas con `active && autostart`.
    pub fn launch_autostart(&self, rules: &[ProcessRule]) -> Vec<Result<String, String>> {
        rules
            .iter()
            .filter(|r| r.active && r.autostart)
            .map(|r| self.launch(r))
            .collect()
    }

    /// Termina todas las apps lanzadas al salir de la sesión de examen.
    pub fn terminate_all(&self) {
        if let Ok(mut guard) = self.children.lock() {
            for child in guard.iter_mut() {
                let _ = child.kill();
                let _ = child.wait();
            }
            guard.clear();
        }
    }
}

impl Drop for AppLauncher {
    fn drop(&mut self) {
        self.terminate_all();
    }
}

fn command_exists(name: &str) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path_var).any(|dir| {
        let full = dir.join(name);
        full.is_file()
    })
}

fn flatpak_installed(app_id: &str) -> bool {
    if !command_exists("flatpak") {
        return false;
    }
    Command::new("flatpak")
        .args(["info", app_id])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}
