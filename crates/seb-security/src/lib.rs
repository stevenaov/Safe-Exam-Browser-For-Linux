pub mod app_launcher;
pub mod clipboard;
pub mod display_check;
pub mod process_monitor;
pub mod system_controls;
pub mod vm_detect;

pub use app_launcher::{resolve_linux_command, AppLauncher, ResolvedCommand};
pub use clipboard::clear_clipboard;
pub use display_check::{inspect_display_environment, DisplayEnvironment};
pub use process_monitor::{scan_prohibited_processes, terminate_process, ProhibitedProcessHit};
pub use system_controls::{
    apply_initial_audio_policy, connect_wifi_network, detect_current_keyboard_code,
    get_audio_state, list_keyboard_layouts, list_wifi_networks, read_battery_info,
    read_network_summary, set_audio_mute, set_audio_volume, switch_keyboard_layout,
    toggle_audio_mute, AlwaysOnGuard, AudioState, BatteryInfo, KeyboardLayoutItem, NetworkSummary,
    WifiNetwork,
};
pub use vm_detect::{detect_vm, VmStatus};

use seb_config::SebConfig;
use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityReport {
    pub passed: bool,
    pub vm: VmStatus,
    pub display: DisplayEnvironment,
    pub prohibited_processes: Vec<ProhibitedProcessHit>,
    pub violations: Vec<String>,
    pub warnings: Vec<String>,
}

impl SecurityReport {
    /// Ejecuta una auditoría completa del entorno Linux según la política del archivo `.seb`.
    pub fn audit(config: &SebConfig, dev_mode: bool) -> Self {
        let vm = detect_vm();
        let display = inspect_display_environment();
        let prohibited_processes = scan_prohibited_processes(&config.prohibited_processes);

        let mut violations = Vec::new();
        let mut warnings = Vec::new();

        // 1. Política de máquina virtual
        if vm.is_virtualized && !config.allow_virtual_machine {
            let vendor = vm.detected_vendor.as_deref().unwrap_or("VM desconocida");
            let msg = format!(
                "Entorno virtualizado detectado ({vendor}) y la configuración prohíbe máquinas virtuales."
            );
            if dev_mode {
                warnings.push(format!("[dev-mode] {msg}"));
            } else {
                violations.push(msg);
            }
        }

        // 2. Política de monitores (cantidad y pantalla integrada obligatoria)
        if !config.ignore_display_error {
            if display.connected_displays > config.allowed_displays_max_number {
                let msg = format!(
                    "Se detectaron {} pantallas conectadas; máximo permitido: {}.",
                    display.connected_displays, config.allowed_displays_max_number
                );
                if dev_mode {
                    warnings.push(format!("[dev-mode] {msg}"));
                } else {
                    violations.push(msg);
                }
            }

            if config.internal_display_only && display.has_external_display {
                let msg = format!(
                    "Se detectó una pantalla externa conectada ({}) y la configuración exige solo pantalla integrada.",
                    display.connected_connectors.join(", ")
                );
                if dev_mode {
                    warnings.push(format!("[dev-mode] {msg}"));
                } else {
                    violations.push(msg);
                }
            }
        }

        // 3. Sesión kiosco Wayland
        if std::env::var("SEB_KIOSK_COMPOSITOR").as_deref() == Ok("cage")
            && config.permitted_processes.iter().any(|rule| rule.active)
        {
            let message = "La configuración admite aplicaciones externas. Usa labwc o sway para esta sesión; cage solo admite una aplicación.";
            if dev_mode {
                warnings.push(format!("[dev-mode] {message}"));
            } else {
                violations.push(message.into());
            }
        }
        if !display.kiosk_compositor_detected {
            warnings.push(
                "No se detectó compositor kiosco dedicado (`labwc`/`sway`/`cage`). Para aislamiento completo, inicia desde la sesión 'SEB-Linux Kiosk' en GDM/SDDM."
                    .into(),
            );
        }

        // 4. Procesos prohibidos
        for hit in &prohibited_processes {
            let msg = format!(
                "Proceso prohibido en ejecución: {} (PID {}, regla `{}`)",
                hit.name, hit.pid, hit.matched_rule
            );
            if dev_mode {
                warnings.push(format!("[dev-mode] {msg}"));
            } else {
                violations.push(msg);
            }
        }

        Self {
            passed: violations.is_empty(),
            vm,
            display,
            prohibited_processes,
            violations,
            warnings,
        }
    }
}

/// Monitor en segundo plano que vigila la aparición de procesos prohibidos
/// y aplica la política de portapapeles durante el examen.
pub struct SecurityWatcher {
    stop_flag: Arc<AtomicBool>,
    latest_alerts: Arc<Mutex<Vec<String>>>,
}

impl SecurityWatcher {
    pub fn start(config: SebConfig) -> Self {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let latest_alerts = Arc::new(Mutex::new(Vec::new()));

        let flag_clone = Arc::clone(&stop_flag);
        let alerts_clone = Arc::clone(&latest_alerts);

        thread::spawn(move || {
            if config.clipboard_policy != 0 {
                clear_clipboard();
            }
            while !flag_clone.load(Ordering::Relaxed) {
                // Política 1 = Bloquear portapapeles continuamente;
                // Política 2 = Aislado (solo se limpia al entrar y al salir, igual que SEB Windows).
                if config.clipboard_policy == 1 {
                    clear_clipboard();
                }
                let hits = scan_prohibited_processes(&config.prohibited_processes);
                if let Ok(mut guard) = alerts_clone.lock() {
                    guard.clear();
                    for hit in hits {
                        guard.push(format!("Proceso bloqueado: {} (PID {})", hit.name, hit.pid));
                    }
                }
                thread::sleep(Duration::from_secs(3));
            }
        });

        Self {
            stop_flag,
            latest_alerts,
        }
    }

    pub fn current_alerts(&self) -> Vec<String> {
        self.latest_alerts
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn stop(&self) {
        self.stop_flag.store(true, Ordering::Relaxed);
    }
}

impl Drop for SecurityWatcher {
    fn drop(&mut self) {
        self.stop();
    }
}
