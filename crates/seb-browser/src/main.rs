use anyhow::{bail, Context, Result};
use clap::Parser;
#[cfg(target_os = "linux")]
use seb_browser::client_settings;
use seb_browser::config_source::{
    is_seb_link, load_local_with_identity, load_remote, read_certificate_identity, read_settings,
    unpack_settings,
};
#[cfg(target_os = "linux")]
use seb_config::ConfigurationPurpose;
use seb_config::{
    encode_seb_for_certificate, write_sample_seb_file, CertificateEncryption, CertificateIdentity,
    SebConfig,
};
use seb_security::SecurityReport;
use std::{
    io::Write,
    path::{Path, PathBuf},
};
use tracing::info;

#[derive(Debug, Parser)]
#[command(
    name = "seb-browser",
    version,
    about = "SEB-Linux: Navegador de exámenes en modo kiosco nativo para Linux"
)]
struct Cli {
    /// Archivo .seb o enlace seb:// / sebs:// (permite abrir con doble clic)
    target: Option<String>,

    #[arg(long, hide = true, requires = "target")]
    downloaded_config: bool,

    /// Archivo de configuración .seb a cargar
    #[arg(short, long)]
    config: Option<PathBuf>,

    /// Contraseña para descifrar un archivo .seb protegido con contraseña
    #[arg(short, long)]
    password: Option<String>,

    /// Identidad PKCS#12 (.p12 o .pfx) para abrir configuraciones cifradas con certificado
    #[arg(long, conflicts_with_all = ["settings", "reset", "create_sample"])]
    certificate_identity: Option<PathBuf>,

    /// Archivo con la contraseña de la identidad PKCS#12, útil sin entorno gráfico
    #[arg(long, requires = "certificate_identity")]
    identity_password_file: Option<PathBuf>,

    /// URL inicial directa (útil para pruebas sin archivo .seb)
    #[arg(short, long)]
    url: Option<String>,

    /// Abre la herramienta gráfica de ajustes (SEB-Linux Configuration Tool)
    #[arg(long)]
    settings: bool,

    /// Restablece la configuración guardada del cliente (equivalente a SEB Reset Utility)
    #[arg(long)]
    reset: bool,

    /// Modo desarrollo: permite ejecutar en escritorio/WSL2 sin bloquear por VM o monitores
    #[arg(long)]
    dev_mode: bool,

    /// Ejecuta únicamente la auditoría de seguridad de Linux y muestra el resultado
    #[arg(long)]
    check_security: bool,

    /// Inspecciona un archivo .seb y muestra sus parámetros y Config Key
    #[arg(long)]
    inspect_config: Option<PathBuf>,

    /// Genera un archivo .seb de demostración en la ruta indicada
    #[arg(long)]
    create_sample: Option<PathBuf>,

    /// Contraseña de salida para el archivo .seb de ejemplo (--create-sample)
    #[arg(long)]
    quit_password: Option<String>,

    /// Contraseña de cifrado del archivo de ejemplo o del bloque interno al cifrar con certificado
    #[arg(long)]
    file_password: Option<String>,

    /// Crea una copia cifrada de un .seb existente con un certificado público
    #[arg(long, requires_all = ["encrypt_with_certificate", "output"], conflicts_with_all = ["settings", "reset", "create_sample", "inspect_config"])]
    encrypt_config: Option<PathBuf>,

    /// Certificado público X.509 RSA en PEM o DER para --encrypt-config
    #[arg(long, requires = "encrypt_config")]
    encrypt_with_certificate: Option<PathBuf>,

    /// Ruta de salida para --encrypt-config
    #[arg(long, requires = "encrypt_config")]
    output: Option<PathBuf>,

    /// Escribe el formato histórico pkhs en vez del híbrido phsk
    #[arg(long, requires = "encrypt_config")]
    legacy_certificate: bool,
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();

    // 0.0. Restablecer configuración del cliente (--reset, equivalente a SafeExamBrowser.ResetUtility)
    if cli.reset {
        #[cfg(target_os = "linux")]
        {
            return handle_reset_client();
        }
        #[cfg(not(target_os = "linux"))]
        {
            bail!("--reset está disponible únicamente en Linux.");
        }
    }

    // 0. Abrir herramienta gráfica de configuración si se pidió --settings
    if cli.settings {
        let initial = cli.config.clone().or_else(|| {
            cli.target
                .as_ref()
                .filter(|t| !is_seb_link(t))
                .map(PathBuf::from)
        });
        #[cfg(target_os = "linux")]
        {
            return seb_browser::config_tool::launch_config_tool(initial);
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = initial;
            bail!("SEB-Linux Configuration Tool requiere Linux (GTK3).");
        }
    }

    // 1. Generar archivo .seb de demostración
    if let Some(out_path) = &cli.create_sample {
        let start_url = cli.url.as_deref().unwrap_or("http://127.0.0.1:8765");
        let cfg = write_sample_seb_file(
            out_path,
            start_url,
            cli.quit_password.as_deref(),
            cli.file_password.as_deref(),
        )
        .with_context(|| format!("no se pudo crear el archivo .seb en {}", out_path.display()))?;

        println!("Archivo .seb de ejemplo creado en: {}", out_path.display());
        println!("  startURL   : {}", cfg.start_url);
        println!("  Config Key : {}", cfg.config_key);
        println!(
            "  Cifrado    : {}",
            if cli.file_password.is_some() {
                "Sí (RNCryptor AES-256-CBC)"
            } else {
                "No (plnd + gzip)"
            }
        );
        return Ok(());
    }

    let identity = cli
        .certificate_identity
        .as_deref()
        .map(|path| read_certificate_identity(path, cli.identity_password_file.as_deref()))
        .transpose()?;

    if let (Some(input), Some(certificate), Some(output)) = (
        cli.encrypt_config.as_deref(),
        cli.encrypt_with_certificate.as_deref(),
        cli.output.as_deref(),
    ) {
        let mode = if cli.legacy_certificate {
            CertificateEncryption::Legacy
        } else {
            CertificateEncryption::Hybrid
        };
        return encrypt_config(input, certificate, output, mode, &cli, identity.as_ref());
    }

    // 2. Inspeccionar un archivo .seb existente
    if let Some(inspect_path) = &cli.inspect_config {
        let cfg = (|| -> Result<SebConfig> {
            let bytes = std::fs::read(inspect_path)?;
            read_settings(
                &bytes,
                cli.password.as_deref(),
                identity.as_ref(),
                "archivo .seb",
                false,
            )
        })()
        .with_context(|| format!("no se pudo leer {}", inspect_path.display()))?;
        println!("{}", serde_json::to_string_pretty(&cfg)?);
        return Ok(());
    }

    // 3. Resolver configuración (incluye doble clic en .seb, seb:// y ConfigureClient)
    let (config, source_bytes) = resolve_config(&cli, identity.as_ref())?;

    #[cfg(target_os = "linux")]
    if !cli.check_security {
        let downloaded = cli.downloaded_config
            || (cli.config.is_none() && cli.target.as_deref().is_some_and(is_seb_link));
        if downloaded && !seb_browser::browser::confirm_downloaded_config(&config)? {
            return Ok(());
        }
        if let Some(bytes) = source_bytes.as_deref() {
            if config.config_purpose == ConfigurationPurpose::ConfigureClient
                && client_settings::replace(bytes)?
            {
                let path = client_settings::path();
                let should_launch = seb_browser::browser::confirm_start_after_client_config(
                    &path.to_string_lossy(),
                )?;
                if !should_launch {
                    info!(
                        "Configuración del cliente guardada; saliendo según elección del usuario."
                    );
                    return Ok(());
                }
            }
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = source_bytes;

    // 4. Si no estamos en --check-security ni --dev-mode, ofrecer cierre guiado de procesos prohibidos
    #[cfg(target_os = "linux")]
    if !cli.check_security && !cli.dev_mode {
        if !seb_browser::browser::prelaunch_prohibited_process_check(&config)? {
            bail!("Inicio cancelado porque quedaron procesos prohibidos en ejecución.");
        }
    }

    // 5. Auditoría de seguridad del sistema Linux
    let report = SecurityReport::audit(&config, cli.dev_mode);
    if cli.check_security {
        print_security_report(&report);
        if !report.passed {
            std::process::exit(2);
        }
        return Ok(());
    }

    print_security_report(&report);
    if !report.passed {
        #[cfg(target_os = "linux")]
        {
            seb_browser::browser::show_startup_security_error(&report);
        }
        bail!(
            "La auditoría de seguridad falló con {} violación(es). Corrige el entorno o usa --dev-mode para pruebas locales.",
            report.violations.len()
        );
    }

    info!("Iniciando SEB-Linux con URL: {}", config.start_url);

    #[cfg(target_os = "linux")]
    {
        seb_browser::browser::launch_kiosk_browser(config, report, cli.dev_mode)?;
        Ok(())
    }

    #[cfg(not(target_os = "linux"))]
    {
        bail!("La interfaz gráfica de SEB-Linux está compilada específicamente para Linux (GTK3 + WebKitGTK 4.1).");
    }
}

fn encrypt_config(
    input: &Path,
    certificate: &Path,
    output: &Path,
    mode: CertificateEncryption,
    cli: &Cli,
    identity: Option<&CertificateIdentity>,
) -> Result<()> {
    let source =
        std::fs::read(input).with_context(|| format!("no se pudo leer {}", input.display()))?;
    let plain = unpack_settings(
        &source,
        cli.password.as_deref(),
        identity,
        "archivo .seb",
        false,
    )?;
    SebConfig::parse_plist_bytes(&plain)?;
    let certificate =
        std::fs::read(certificate).context("no se pudo leer el certificado público")?;
    let encrypted =
        encode_seb_for_certificate(&plain, &certificate, mode, cli.file_password.as_deref())?;
    let parent = output
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut staged = tempfile::NamedTempFile::new_in(parent)?;
    staged.write_all(&encrypted)?;
    staged.as_file().sync_all()?;
    staged
        .persist_noclobber(output)
        .with_context(|| format!("no se pudo crear {}", output.display()))?;
    println!("Se creó la configuración cifrada en {}", output.display());
    Ok(())
}

fn resolve_config(
    cli: &Cli,
    identity: Option<&CertificateIdentity>,
) -> Result<(SebConfig, Option<Vec<u8>>)> {
    // Prioridad 1: --config explícito o argumento posicional de archivo .seb (soporta file:// URI)
    let file_candidate = cli.config.clone().or_else(|| {
        cli.target.as_ref().filter(|t| !is_seb_link(t)).map(|t| {
            if t.starts_with("file://") {
                url::Url::parse(t)
                    .ok()
                    .and_then(|u| u.to_file_path().ok())
                    .unwrap_or_else(|| PathBuf::from(t))
            } else {
                PathBuf::from(t)
            }
        })
    });

    if let Some(cfg_path) = file_candidate {
        let (cfg, bytes) = load_local_with_identity(&cfg_path, cli.password.as_deref(), identity)?;
        return Ok((cfg, Some(bytes)));
    }

    // Prioridad 2: descargar una configuración mediante seb:// o sebs://.
    if let Some(target) = cli.target.as_deref().filter(|target| is_seb_link(target)) {
        let (cfg, bytes) = load_remote(target, cli.password.as_deref(), identity)?;
        return Ok((cfg, Some(bytes)));
    }

    // Prioridad 3: configuración por defecto del cliente (~/.config/seb-linux/SebClientSettings.seb)
    #[cfg(target_os = "linux")]
    if cli.url.is_none() {
        if let Some(cfg) = client_settings::load_with_identity(cli.password.as_deref(), identity)? {
            return Ok((cfg, None));
        }
    }

    let url = cli.url.as_deref().unwrap_or("http://127.0.0.1:8765");
    let dict = SebConfig::build_sample_plist(url, cli.quit_password.as_deref());
    Ok((SebConfig::from_dictionary(&dict)?, None))
}

#[cfg(target_os = "linux")]
fn handle_reset_client() -> Result<()> {
    let path = client_settings::path();
    if client_settings::reset()? {
        println!(
            "Configuración del cliente restablecida: se eliminó {}",
            path.display()
        );
    } else {
        println!(
            "No existe ninguna configuración local guardada en {}.",
            path.display()
        );
    }
    Ok(())
}

fn print_security_report(report: &SecurityReport) {
    println!("=== Auditoría de Seguridad SEB-Linux ===");
    println!(
        "Estado general    : {}",
        if report.passed {
            "APROBADO"
        } else {
            "BLOQUEADO"
        }
    );
    println!(
        "Sesión gráfica    : {} (kiosco cage: {}, pantallas: {})",
        report.display.session_type,
        if report.display.kiosk_compositor_detected {
            "sí"
        } else {
            "no"
        },
        report.display.connected_displays
    );
    println!(
        "Virtualización    : {}",
        if report.vm.is_virtualized {
            report.vm.detected_vendor.as_deref().unwrap_or("detectada")
        } else {
            "ninguna (hardware nativo)"
        }
    );
    println!("Procesos bloqueados: {}", report.prohibited_processes.len());

    if !report.warnings.is_empty() {
        println!("\nAdvertencias:");
        for w in &report.warnings {
            println!("  [!] {w}");
        }
    }
    if !report.violations.is_empty() {
        println!("\nViolaciones (impiden iniciar sin --dev-mode):");
        for v in &report.violations {
            println!("  [X] {v}");
        }
    }
    println!("========================================");
}
