use anyhow::{bail, ensure, Context, Result};
use seb_config::{decode_seb_with_identity, CertificateIdentity, CryptoError, SebConfig};
use std::{io::Read, path::Path, time::Duration};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use url::Url;

pub(crate) const MAX_CONFIG_SIZE: u64 = 16 * 1024 * 1024;
const MAX_REDIRECTS: usize = 5;

pub fn is_seb_link(target: &str) -> bool {
    target.split_once(':').is_some_and(|(scheme, _)| {
        scheme.eq_ignore_ascii_case("seb") || scheme.eq_ignore_ascii_case("sebs")
    })
}

fn parse_seb_link(target: &str) -> Result<Url> {
    let (scheme, address) = target.split_once("://").context("enlace SEB inválido")?;
    let scheme = match scheme.to_ascii_lowercase().as_str() {
        "seb" => "http",
        "sebs" => "https",
        _ => bail!("se esperaba un enlace seb:// o sebs://"),
    };
    ensure!(
        !address.starts_with(['/', '\\']),
        "el enlace SEB necesita un host"
    );
    let mut url = Url::parse(&format!("{scheme}://{address}"))?;
    validate_http_url(&url)?;
    url.set_fragment(None);
    Ok(url)
}

fn validate_http_url(url: &Url) -> Result<()> {
    ensure!(
        matches!(url.scheme(), "https" | "http")
            && url.has_host()
            && url.username().is_empty()
            && url.password().is_none(),
        "se esperaba una URL HTTP(S) con host y sin credenciales incrustadas"
    );
    Ok(())
}

pub fn load_local(path: &Path, password: Option<&str>) -> Result<(SebConfig, Vec<u8>)> {
    load_local_with_identity(path, password, None)
}

pub fn load_local_with_identity(
    path: &Path,
    password: Option<&str>,
    identity: Option<&CertificateIdentity>,
) -> Result<(SebConfig, Vec<u8>)> {
    let bytes =
        std::fs::read(path).with_context(|| format!("no se pudo leer {}", path.display()))?;
    let filename = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("archivo.seb");
    let config = read_settings(&bytes, password, identity, filename, true)
        .with_context(|| format!("error al cargar {}", path.display()))?;
    Ok((config, bytes))
}

pub fn load_remote(
    target: &str,
    password: Option<&str>,
    identity: Option<&CertificateIdentity>,
) -> Result<(SebConfig, Vec<u8>)> {
    let url = parse_seb_link(target)?;
    let bytes = download(url).context("no se pudo descargar la configuración SEB")?;
    let config = read_settings(&bytes, password, identity, "configuración SEB remota", true)?;
    validate_http_url(&Url::parse(&config.start_url).context("startURL no es una URL válida")?)?;
    Ok((config, bytes))
}

pub fn read_settings(
    bytes: &[u8],
    password: Option<&str>,
    identity: Option<&CertificateIdentity>,
    label: &str,
    interactive: bool,
) -> Result<SebConfig> {
    let plain = unpack_settings(bytes, password, identity, label, interactive)?;
    Ok(SebConfig::parse_plist_bytes(&plain)?)
}

pub fn unpack_settings(
    bytes: &[u8],
    password: Option<&str>,
    identity: Option<&CertificateIdentity>,
    label: &str,
    interactive: bool,
) -> Result<Vec<u8>> {
    #[cfg(not(target_os = "linux"))]
    let _ = label;

    let result = decode_seb_with_identity(bytes, password, identity);
    #[cfg(target_os = "linux")]
    let selected = if interactive && matches!(result, Err(CryptoError::CertificateRequired)) {
        Some(select_certificate_identity()?)
    } else {
        None
    };
    #[cfg(target_os = "linux")]
    let (result, identity) = match selected.as_ref() {
        Some(selected) => (
            decode_seb_with_identity(bytes, password, Some(selected)),
            Some(selected),
        ),
        None => (result, identity),
    };

    match result {
        Ok(plain) => Ok(plain),
        Err(CryptoError::PasswordRequired) if interactive && password.is_none() => {
            #[cfg(target_os = "linux")]
            {
                let password = crate::browser::prompt_seb_file_password(label)?
                    .context("apertura cancelada por el usuario")?;
                decode_seb_with_identity(bytes, Some(&password), identity)
                    .context("no se pudo descifrar la configuración")
            }
            #[cfg(not(target_os = "linux"))]
            bail!("{label} está cifrado; usa --password");
        }
        Err(error) => Err(error.into()),
    }
}

pub fn read_certificate_identity(
    path: &Path,
    password_file: Option<&Path>,
) -> Result<CertificateIdentity> {
    let bytes = std::fs::read(path).context("no se pudo leer la identidad PKCS#12")?;
    if let Some(password_file) = password_file {
        let password = std::fs::read_to_string(password_file)
            .context("no se pudo leer el archivo con la contraseña de la identidad")?;
        return Ok(CertificateIdentity::from_pkcs12(
            &bytes,
            password.trim_end_matches(['\r', '\n']),
        )?);
    }
    match CertificateIdentity::from_pkcs12(&bytes, "") {
        Ok(identity) => Ok(identity),
        Err(error) => {
            #[cfg(target_os = "linux")]
            if gtk::init().is_ok() {
                let password = crate::browser::prompt_admin_password(
                    "Contraseña de la identidad PKCS#12",
                    "Ingresa la contraseña del certificado seleccionado.",
                )?
                .context("apertura de la identidad cancelada")?;
                return Ok(CertificateIdentity::from_pkcs12(&bytes, &password)?);
            }
            Err(error).context(
                "no se pudo abrir la identidad; indica --identity-password-file si está protegida",
            )
        }
    }
}

#[cfg(target_os = "linux")]
fn select_certificate_identity() -> Result<CertificateIdentity> {
    use gtk::prelude::*;

    gtk::init().context("selecciona una identidad PKCS#12 con --certificate-identity")?;
    let dialog = gtk::FileChooserDialog::with_buttons(
        Some("Selecciona la identidad PKCS#12 de este archivo .seb"),
        None::<&gtk::Window>,
        gtk::FileChooserAction::Open,
        &[
            ("Cancelar", gtk::ResponseType::Cancel),
            ("Abrir", gtk::ResponseType::Accept),
        ],
    );
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("Identidad PKCS#12 (.p12 o .pfx)"));
    for pattern in ["*.p12", "*.pfx", "*.P12", "*.PFX"] {
        filter.add_pattern(pattern);
    }
    dialog.add_filter(filter);
    let path = (dialog.run() == gtk::ResponseType::Accept)
        .then(|| dialog.filename())
        .flatten();
    dialog.close();
    read_certificate_identity(&path.context("apertura de la identidad cancelada")?, None)
}

fn download(mut url: Url) -> Result<Vec<u8>> {
    let agent = ureq::Agent::config_builder()
        .user_agent(concat!("SEB-Linux/", env!("CARGO_PKG_VERSION")))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_global(Some(Duration::from_secs(15)))
        .max_redirects(0)
        .http_status_as_error(false)
        .build()
        .new_agent();

    for redirects in 0..=MAX_REDIRECTS {
        let mut response = agent.get(url.as_str()).call()?;
        let status = response.status();
        if matches!(status.as_u16(), 301 | 302 | 303 | 307 | 308) {
            ensure!(
                redirects < MAX_REDIRECTS,
                "demasiadas redirecciones en el enlace SEB"
            );
            let location = response
                .headers()
                .get("Location")
                .context("la redirección no indica un destino")?
                .to_str()?;
            let mut next = url.join(location)?;
            validate_http_url(&next)?;
            ensure!(
                url.scheme() != "https" || next.scheme() == "https",
                "la redirección cambiaría HTTPS a HTTP"
            );
            next.set_fragment(None);
            url = next;
            continue;
        }

        ensure!(
            status.is_success(),
            "el servidor devolvió HTTP {} al descargar el .seb",
            status.as_u16()
        );
        if response
            .headers()
            .get("Content-Type")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split(';').next())
            .is_some_and(|value| value.trim().eq_ignore_ascii_case("text/html"))
        {
            bail!(
                "el servidor devolvió una página HTML; abre el portal para obtener el archivo .seb"
            );
        }

        let mut bytes = Vec::new();
        response
            .body_mut()
            .as_reader()
            .take(MAX_CONFIG_SIZE + 1)
            .read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() as u64 <= MAX_CONFIG_SIZE,
            "el archivo .seb excede 16 MiB"
        );
        return Ok(bytes);
    }

    unreachable!("el último salto devuelve un resultado")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_protocol_without_losing_path_or_query() {
        let url =
            parse_seb_link("SEBS://Portal.example:8443/exam%20settings?token=abc#page").unwrap();
        assert_eq!(
            url.as_str(),
            "https://portal.example:8443/exam%20settings?token=abc"
        );
        assert_eq!(
            parse_seb_link("seb://localhost:8765/config.seb")
                .unwrap()
                .scheme(),
            "http"
        );
        assert!(parse_seb_link("seb:///settings").is_err());
        assert!(parse_seb_link("sebs://student:password@portal.example/settings").is_err());
        assert!(parse_seb_link("file:///tmp/settings.seb").is_err());
    }
}
