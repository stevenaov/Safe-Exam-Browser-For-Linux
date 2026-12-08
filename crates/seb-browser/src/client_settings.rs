use crate::{
    browser::prompt_admin_password,
    config_source::{load_local, load_local_with_identity},
};
use anyhow::{bail, Context, Result};
use seb_config::{CertificateIdentity, SebConfig};
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

pub fn path() -> PathBuf {
    let home = std::env::var_os("HOME").unwrap_or_else(|| "/tmp".into());
    PathBuf::from(home).join(".config/seb-linux/SebClientSettings.seb")
}

pub fn load(password: Option<&str>) -> Result<Option<SebConfig>> {
    load_with_identity(password, None)
}

pub fn load_with_identity(
    password: Option<&str>,
    identity: Option<&CertificateIdentity>,
) -> Result<Option<SebConfig>> {
    load_local_with_identity(&path(), password, identity)
        .map(|source| Some(source.0))
        .or_else(|error| {
            if error
                .downcast_ref::<std::io::Error>()
                .is_some_and(|error| error.kind() == ErrorKind::NotFound)
            {
                Ok(None)
            } else {
                Err(error)
            }
        })
}

pub fn reset() -> Result<bool> {
    let dest = path();
    if !dest.try_exists()? {
        return Ok(false);
    }
    let _lock = lock_settings(&dest)?;
    let Some(previous) = load(None)? else {
        return Ok(false);
    };
    authorize(&previous)?;
    fs::remove_file(dest)?;
    Ok(true)
}

/// Guarda exactamente los bytes ya validados, sin descifrar ni perder ajustes desconocidos.
pub fn replace(bytes: &[u8]) -> Result<bool> {
    let dest = path();
    let _lock = lock_settings(&dest)?;
    match fs::read(&dest) {
        Ok(previous) if previous == bytes => return Ok(false),
        Ok(_) => {
            let (previous, _) = load_local(&dest, None)?;
            authorize(&previous)?;
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }

    let parent = dest.parent().context("ruta de configuración inválida")?;
    let mut staged = tempfile::NamedTempFile::new_in(parent)?;
    staged.write_all(bytes)?;
    staged.as_file().sync_all()?;
    staged.persist(&dest).with_context(|| {
        format!(
            "no se pudo guardar la configuración del cliente en {}",
            dest.display()
        )
    })?;
    Ok(true)
}

fn lock_settings(dest: &Path) -> Result<fs::File> {
    let parent = dest.parent().context("ruta de configuración inválida")?;
    fs::create_dir_all(parent)?;
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(parent.join("SebClientSettings.lock"))?;
    lock.try_lock()
        .context("ya hay otra operación sobre la configuración del cliente")?;
    Ok(lock)
}

fn authorize(previous: &SebConfig) -> Result<()> {
    if previous.hashed_admin_password.is_none() {
        return Ok(());
    }
    let mut message =
        "La configuración local está protegida. Ingresa la contraseña de administrador actual:";
    for _ in 0..5 {
        let password = prompt_admin_password("Autenticación de administrador", message)?
            .context("operación cancelada por el usuario")?;
        if previous.verify_admin_password(&password) {
            return Ok(());
        }
        message = "Contraseña incorrecta. Ingresa la contraseña de administrador actual:";
    }
    bail!("se agotaron los intentos de contraseña de administrador")
}
