use anyhow::{bail, Context, Result};
use clap::Parser;
use seb_config::{
    load_seb_file, write_sample_seb_file, ConfigurationPurpose, CryptoError, SebConfig,
    SebConfigError,
};
use seb_security::SecurityReport;
use std::path::PathBuf;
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

    /// Archivo de configuración .seb a cargar
    #[arg(short, long)]
    config: Option<PathBuf>,

    /// Contraseña para descifrar un archivo .seb protegido con contraseña
    #[arg(short, long)]
    password: Option<String>,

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

    /// Contraseña de cifrado del archivo .seb de ejemplo (--create-sample)
    #[arg(long)]
    file_password: Option<String>,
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
                .filter(|t| !t.starts_with("seb://") && !t.starts_with("sebs://"))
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

    // 2. Inspeccionar un archivo .seb existente
    if let Some(inspect_path) = &cli.inspect_config {
        let cfg = load_seb_file(inspect_path, cli.password.as_deref())
            .with_context(|| format!("no se pudo leer {}", inspect_path.display()))?;
        println!("{}", serde_json::to_string_pretty(&cfg)?);
        return Ok(());
    }

    // 3. Resolver configuración (incluye doble clic en .seb, seb:// y ConfigureClient)
    let (config, opened_file_path) = resolve_config(&cli)?;

    // 3.5. Si se abrió un archivo .seb con sebConfigPurpose == ConfigureClient (1),
    // guardarlo permanentemente como SebClientSettings.seb (igual que SEB Windows).
    #[cfg(target_os = "linux")]
    if !cli.check_security {
        if let Some(ref src_path) = opened_file_path {
            if config.config_purpose == ConfigurationPurpose::ConfigureClient {
                let should_launch = handle_client_configuration(src_path, &config)?;
                if !should_launch {
                    info!("Configuración del cliente guardada; saliendo según elección del usuario.");
                    return Ok(());
                }
            }
        }
    }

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

fn resolve_config(cli: &Cli) -> Result<(SebConfig, Option<PathBuf>)> {
    // Prioridad 1: --config explícito o argumento posicional de archivo .seb (soporta file:// URI)
    let file_candidate = cli.config.clone().or_else(|| {
        cli.target
            .as_ref()
            .filter(|t| !t.starts_with("seb://") && !t.starts_with("sebs://"))
            .map(|t| {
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
        let cfg = load_seb_with_fallback_prompt(&cfg_path, cli.password.as_deref())?;
        return Ok((cfg, Some(cfg_path)));
    }

    // Prioridad 2: enlace seb:// o sebs:// (abre la URL HTTP/HTTPS correspondiente)
    if let Some(ref target) = cli.target {
        if let Some(rest) = target.strip_prefix("sebs://") {
            let url = format!("https://{rest}");
            let dict = SebConfig::build_sample_plist(&url, cli.quit_password.as_deref());
            return Ok((SebConfig::from_dictionary(&dict)?, None));
        }
        if let Some(rest) = target.strip_prefix("seb://") {
            let url = format!("http://{rest}");
            let dict = SebConfig::build_sample_plist(&url, cli.quit_password.as_deref());
            return Ok((SebConfig::from_dictionary(&dict)?, None));
        }
    }

    // Prioridad 3: configuración por defecto del cliente (~/.config/seb-linux/SebClientSettings.seb)
    #[cfg(target_os = "linux")]
    if cli.url.is_none() {
        let default_path = seb_browser::config_tool::client_settings_path();
        if default_path.exists() {
            if let Ok(cfg) = load_seb_file(&default_path, cli.password.as_deref()) {
                return Ok((cfg, None));
            }
        }
    }

    let url = cli.url.as_deref().unwrap_or("http://127.0.0.1:8765");
    let dict = SebConfig::build_sample_plist(url, cli.quit_password.as_deref());
    Ok((SebConfig::from_dictionary(&dict)?, None))
}

#[cfg(target_os = "linux")]
fn handle_reset_client() -> Result<()> {
    let path = seb_browser::config_tool::client_settings_path();
    if !path.exists() {
        println!(
            "No existe ninguna configuración local guardada en {}.",
            path.display()
        );
        return Ok(());
    }
    if let Ok(existing) = load_seb_file(&path, None) {
        if existing.hashed_admin_password.is_some() {
            let Some(pwd) = seb_browser::browser::prompt_admin_password(
                "SEB-Linux Reset",
                "La configuración del cliente está protegida.\nIngresa la contraseña de administrador para restablecerla:",
            )?
            else {
                bail!("Restablecimiento cancelado por el usuario.");
            };
            if !existing.verify_admin_password(&pwd) {
                bail!("Contraseña de administrador incorrecta.");
            }
        }
    }
    std::fs::remove_file(&path)?;
    println!("Configuración del cliente restablecida: se eliminó {}", path.display());
    Ok(())
}

#[cfg(target_os = "linux")]
fn handle_client_configuration(src_path: &PathBuf, next_config: &SebConfig) -> Result<bool> {
    let dest_path = seb_browser::config_tool::client_settings_path();

    // Si ya existe una configuración local protegida con otra contraseña de administrador,
    // pedir autenticación igual que `IsRequiredToAuthenticateForClientConfiguration`.
    if dest_path.exists() && dest_path != *src_path {
        if let Ok(existing) = load_seb_file(&dest_path, None) {
            if let Some(ref existing_admin) = existing.hashed_admin_password {
                let same_admin = next_config
                    .hashed_admin_password
                    .as_ref()
                    .map(|h| h.eq_ignore_ascii_case(existing_admin))
                    .unwrap_or(false);
                if !same_admin {
                    let mut authorized = false;
                    for attempt in 1..=5 {
                        let msg = if attempt == 1 {
                            "Ya existe una configuración local protegida.\nIngresa la contraseña de administrador actual para reemplazarla:"
                        } else {
                            "Contraseña incorrecta. Ingresa la contraseña de administrador actual:"
                        };
                        let Some(pwd) = seb_browser::browser::prompt_admin_password(
                            "Autenticación de administrador",
                            msg,
                        )?
                        else {
                            bail!("Reconfiguración del cliente cancelada por el usuario.");
                        };
                        if existing.verify_admin_password(&pwd) {
                            authorized = true;
                            break;
                        }
                    }
                    if !authorized {
                        bail!("Se agotaron los intentos de contraseña de administrador.");
                    }
                }
            }
        }
    }

    if let Some(parent) = dest_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if dest_path != *src_path {
        std::fs::copy(src_path, &dest_path).with_context(|| {
            format!(
                "no se pudo guardar la configuración del cliente en {}",
                dest_path.display()
            )
        })?;
    }
    info!(
        "Configuración del cliente guardada permanentemente en {}",
        dest_path.display()
    );

    seb_browser::browser::confirm_start_after_client_config(&dest_path.to_string_lossy())
}

fn load_seb_with_fallback_prompt(path: &PathBuf, cli_password: Option<&str>) -> Result<SebConfig> {
    match load_seb_file(path, cli_password) {
        Ok(cfg) => Ok(cfg),
        Err(SebConfigError::Crypto(CryptoError::PasswordRequired)) if cli_password.is_none() => {
            #[cfg(target_os = "linux")]
            {
                let filename = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("archivo.seb");
                if let Some(pwd) = seb_browser::browser::prompt_seb_file_password(filename)? {
                    return load_seb_file(path, Some(&pwd))
                        .with_context(|| format!("contraseña incorrecta para {}", path.display()));
                }
                bail!("Apertura cancelada por el usuario.");
            }
            #[cfg(not(target_os = "linux"))]
            {
                bail!("El archivo .seb está cifrado; usa --password.");
            }
        }
        Err(e) => Err(e).with_context(|| format!("error al cargar {}", path.display())),
    }
}

fn print_security_report(report: &SecurityReport) {
    println!("=== Auditoría de Seguridad SEB-Linux ===");
    println!(
        "Estado general    : {}",
        if report.passed { "APROBADO" } else { "BLOQUEADO" }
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
            report
                .vm
                .detected_vendor
                .as_deref()
                .unwrap_or("detectada")
        } else {
            "ninguna (hardware nativo)"
        }
    );
    println!(
        "Procesos bloqueados: {}",
        report.prohibited_processes.len()
    );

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
