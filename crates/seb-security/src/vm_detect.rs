use serde::{Deserialize, Serialize};
use std::fs;
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VmStatus {
    pub is_virtualized: bool,
    pub is_wsl: bool,
    pub detected_vendor: Option<String>,
    pub evidence: Vec<String>,
}

const KNOWN_VM_SIGNATURES: &[(&str, &str)] = &[
    ("vmware", "VMware"),
    ("virtualbox", "VirtualBox"),
    ("vbox", "VirtualBox"),
    ("qemu", "QEMU/KVM"),
    ("kvm", "KVM"),
    ("bochs", "Bochs"),
    ("xen", "Xen"),
    ("parallels", "Parallels"),
    ("microsoft corporation", "Hyper-V / WSL"),
    ("hyper-v", "Hyper-V"),
];

pub fn detect_vm() -> VmStatus {
    let mut evidence = Vec::new();
    let mut detected_vendor = None;
    let mut is_wsl = false;

    // 1. Revisar kernel (/proc/version) para detectar WSL.
    if let Ok(proc_ver) = fs::read_to_string("/proc/version") {
        let lower = proc_ver.to_ascii_lowercase();
        if lower.contains("microsoft") || lower.contains("wsl") {
            is_wsl = true;
            evidence.push("Kernel WSL detectado en /proc/version".into());
            detected_vendor = Some("WSL2".into());
        }
    }

    // 2. Revisar DMI en /sys/class/dmi/id/*
    for dmi_path in [
        "/sys/class/dmi/id/product_name",
        "/sys/class/dmi/id/sys_vendor",
        "/sys/class/dmi/id/board_vendor",
        "/sys/class/dmi/id/bios_vendor",
    ] {
        if let Ok(content) = fs::read_to_string(dmi_path) {
            let trimmed = content.trim();
            let lower = trimmed.to_ascii_lowercase();
            for (sig, vendor_name) in KNOWN_VM_SIGNATURES {
                if lower.contains(sig) {
                    evidence.push(format!("{dmi_path}: {trimmed}"));
                    if detected_vendor.is_none() {
                        detected_vendor = Some((*vendor_name).into());
                    }
                }
            }
        }
    }

    // 3. Revisar bandera `hypervisor` en /proc/cpuinfo
    if let Ok(cpuinfo) = fs::read_to_string("/proc/cpuinfo") {
        if cpuinfo
            .lines()
            .any(|l| l.starts_with("flags") && l.split_whitespace().any(|f| f == "hypervisor"))
        {
            evidence.push("Flag CPU `hypervisor` presente en /proc/cpuinfo".into());
            if detected_vendor.is_none() {
                detected_vendor = Some("Hypervisor genérico".into());
            }
        }
    }

    // 4. Usar systemd-detect-virt si está disponible en Linux.
    if let Ok(output) = Command::new("systemd-detect-virt").output() {
        let out = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !out.is_empty() && out != "none" {
            evidence.push(format!("systemd-detect-virt reportó: {out}"));
            if out == "wsl" {
                is_wsl = true;
            }
            if detected_vendor.is_none() {
                detected_vendor = Some(out);
            }
        }
    }

    VmStatus {
        is_virtualized: !evidence.is_empty(),
        is_wsl,
        detected_vendor,
        evidence,
    }
}
