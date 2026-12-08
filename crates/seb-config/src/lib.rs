mod certificate;
pub mod config_key;
pub mod crypto;
pub mod plist_parser;
pub mod url_filter;
mod web_policy;

pub use config_key::{compute_config_key, compute_config_key_hash};
pub use certificate::{CertificateEncryption, CertificateIdentity};
pub use crypto::{decode_seb_container, decode_seb_with_identity, encode_password_seb, encode_plain_seb, encode_seb_for_certificate, CryptoError};
pub use plist_parser::{
    sha256_hex, AudioConfig, BrowserViewMode, BrowserWindowSettings, ConfigurationPurpose,
    HookedKeys, ParseError, PopupPolicy, ProcessRule, ProxyConfig, SebConfig, WindowPosition,
    WindowUrlPolicy,
};
pub use url_filter::{FilterAction, UrlFilterEngine, UrlFilterRule};
pub use web_policy::WebPolicy;

use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SebConfigError {
    #[error("error de lectura/escritura: {0}")]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Crypto(#[from] CryptoError),
    #[error(transparent)]
    Parse(#[from] ParseError),
}

/// Carga y decodifica un archivo `.seb` desde disco.
pub fn load_seb_file(path: impl AsRef<Path>, password: Option<&str>) -> Result<SebConfig, SebConfigError> {
    let bytes = std::fs::read(path)?;
    load_seb_bytes(&bytes, password)
}

/// Decodifica y parsea un archivo `.seb` desde memoria.
pub fn load_seb_bytes(bytes: &[u8], password: Option<&str>) -> Result<SebConfig, SebConfigError> {
    let plist_bytes = decode_seb_container(bytes, password)?;
    Ok(SebConfig::parse_plist_bytes(&plist_bytes)?)
}

/// Guarda un `SebConfig` completo a disco en formato `.seb` (plano o cifrado con contraseña).
pub fn save_seb_file(
    path: impl AsRef<Path>,
    config: &SebConfig,
    file_password: Option<&str>,
) -> Result<String, SebConfigError> {
    let (encoded, config_key) = encode_config(config, file_password)?;
    std::fs::write(path, encoded)?;
    Ok(config_key)
}

pub fn encode_config(
    config: &SebConfig,
    file_password: Option<&str>,
) -> Result<(Vec<u8>, String), SebConfigError> {
    let (xml_buf, config_key) = config_xml(config)?;
    let encoded = match file_password.filter(|p| !p.is_empty()) {
        Some(pwd) => encode_password_seb(&xml_buf, pwd)?,
        None => encode_plain_seb(&xml_buf)?,
    };

    Ok((encoded, config_key))
}

pub fn encode_config_for_certificate(
    config: &SebConfig,
    certificate: &[u8],
    file_password: Option<&str>,
) -> Result<(Vec<u8>, String), SebConfigError> {
    let (xml, config_key) = config_xml(config)?;
    let encoded = encode_seb_for_certificate(&xml, certificate, CertificateEncryption::Hybrid, file_password)?;
    Ok((encoded, config_key))
}

fn config_xml(config: &SebConfig) -> Result<(Vec<u8>, String), SebConfigError> {
    let dict = config.to_dictionary();
    let config_key = compute_config_key(&dict);
    let mut xml = Vec::new();
    plist::to_writer_xml(&mut xml, &plist::Value::Dictionary(dict)).map_err(ParseError::InvalidPlist)?;
    Ok((xml, config_key))
}

/// Genera y guarda un archivo `.seb` de ejemplo (sin cifrar o cifrado con contraseña).
pub fn write_sample_seb_file(
    path: impl AsRef<Path>,
    start_url: &str,
    quit_password: Option<&str>,
    file_password: Option<&str>,
) -> Result<SebConfig, SebConfigError> {
    let dict = SebConfig::build_sample_plist(start_url, quit_password);
    let mut xml_buf = Vec::new();
    plist::to_writer_xml(&mut xml_buf, &plist::Value::Dictionary(dict))
        .map_err(ParseError::InvalidPlist)?;

    let encoded = match file_password {
        Some(pwd) => encode_password_seb(&xml_buf, pwd)?,
        None => encode_plain_seb(&xml_buf)?,
    };

    std::fs::write(path, &encoded)?;
    load_seb_bytes(&encoded, file_password)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_plain_seb() {
        let dict = SebConfig::build_sample_plist("http://127.0.0.1:8765/exam", Some("salir123"));
        let mut xml = Vec::new();
        plist::to_writer_xml(&mut xml, &plist::Value::Dictionary(dict)).unwrap();
        let seb_bytes = encode_plain_seb(&xml).unwrap();

        let parsed = load_seb_bytes(&seb_bytes, None).unwrap();
        assert_eq!(parsed.start_url, "http://127.0.0.1:8765/exam");
        assert!(parsed.verify_quit_password("salir123"));
        assert!(!parsed.verify_quit_password("incorrecta"));
        assert!(parsed.enable_url_filter);
        assert!(!parsed.config_key.is_empty());
    }

    #[test]
    fn roundtrip_empty_password_pswd_opens_without_prompt() {
        let dict = SebConfig::build_sample_plist("http://127.0.0.1:8765/auto", None);
        let mut xml = Vec::new();
        plist::to_writer_xml(&mut xml, &plist::Value::Dictionary(dict)).unwrap();
        let seb_bytes = encode_password_seb(&xml, "").unwrap();

        let parsed = load_seb_bytes(&seb_bytes, None).unwrap();
        assert_eq!(parsed.start_url, "http://127.0.0.1:8765/auto");
    }

    #[test]
    fn roundtrip_password_encrypted_seb() {
        let dict = SebConfig::build_sample_plist("http://127.0.0.1:8765/secure", None);
        let mut xml = Vec::new();
        plist::to_writer_xml(&mut xml, &plist::Value::Dictionary(dict)).unwrap();
        let seb_bytes = encode_password_seb(&xml, "clave-secreta-2026").unwrap();

        assert!(load_seb_bytes(&seb_bytes, None).is_err());
        assert!(load_seb_bytes(&seb_bytes, Some("mala")).is_err());

        let parsed = load_seb_bytes(&seb_bytes, Some("clave-secreta-2026")).unwrap();
        assert_eq!(parsed.start_url, "http://127.0.0.1:8765/secure");
    }

    #[test]
    fn roundtrip_windows_parity_fields() {
        let dict = SebConfig::build_sample_plist("http://127.0.0.1:8765/full", None);
        let mut cfg = SebConfig::from_dictionary(&dict).unwrap();
        cfg.browser_view_mode = BrowserViewMode::Fullscreen;
        cfg.show_side_menu = false;
        cfg.allow_application_log = false;
        cfg.show_application_log_button = true;
        cfg.main_window.allow_reload = false;
        cfg.main_window.show_reload_warning = true;
        cfg.main_window.url_policy = WindowUrlPolicy::BeforeTitle;
        cfg.additional_window.width = "60%".into();
        cfg.additional_window.position = WindowPosition::Left;
        cfg.audio.mute_audio = true;
        cfg.audio.set_initial_volume = true;
        cfg.audio.initial_volume = 40;
        cfg.internal_display_only = true;
        cfg.reset_on_quit_url = true;

        let mut xml = Vec::new();
        plist::to_writer_xml(&mut xml, &plist::Value::Dictionary(cfg.to_dictionary())).unwrap();
        let seb_bytes = encode_plain_seb(&xml).unwrap();
        let loaded = load_seb_bytes(&seb_bytes, None).unwrap();

        assert_eq!(loaded.browser_view_mode, BrowserViewMode::Fullscreen);
        assert!(!loaded.show_side_menu);
        assert!(!loaded.show_log_in_taskbar());
        assert!(!loaded.main_window.allow_reload);
        assert!(loaded.main_window.show_reload_warning);
        assert_eq!(loaded.main_window.url_policy, WindowUrlPolicy::BeforeTitle);
        assert_eq!(loaded.additional_window.width, "60%");
        assert_eq!(loaded.additional_window.position, WindowPosition::Left);
        assert!(loaded.audio.mute_audio);
        assert_eq!(loaded.audio.initial_volume, 40);
        assert!(loaded.internal_display_only);
        assert!(loaded.reset_on_quit_url);
        assert_eq!(BrowserWindowSettings::resolve_dimension("50%", 1920, 800), 960);
        assert_eq!(BrowserWindowSettings::resolve_dimension("1000", 1920, 800), 1000);
    }
}
