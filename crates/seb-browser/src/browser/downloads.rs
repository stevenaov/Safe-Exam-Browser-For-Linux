use super::DownloadTracker;
use crate::{config_source::MAX_CONFIG_SIZE, log_window::SessionLog};
use anyhow::{Context, Result};
use gtk::prelude::*;
use seb_config::SebConfig;
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    process::Command,
    rc::Rc,
};
use url::Url;
use webkit2gtk::{
    Download, DownloadExt, PolicyDecision, PolicyDecisionExt, ResponsePolicyDecision,
    ResponsePolicyDecisionExt, URIRequestExt, URIResponse, URIResponseExt, WebContext,
    WebContextExt,
};

pub(super) fn handle_response(
    decision: &PolicyDecision,
    config: &SebConfig,
    log: &SessionLog,
    alert: Option<&gtk::Label>,
) -> bool {
    let Some(response) = decision.downcast_ref::<ResponsePolicyDecision>() else {
        return false;
    };
    let uri = response.request().and_then(|request| request.uri());
    let resource = response.response();
    let configuration = is_config_download(uri.as_deref(), resource.as_ref());
    let force_pdf_download = config.download_pdf_files
        && resource.and_then(|resource| resource.mime_type()).as_deref() == Some("application/pdf");
    if configuration || force_pdf_download || !response.is_mime_type_supported() {
        let allowed = if configuration {
            config.allow_config_downloads
        } else {
            config.allow_downloads
        };
        if allowed {
            decision.download();
        } else {
            decision.ignore();
            log.push(
                "SECURITY",
                "Descarga bloqueada por la configuración del examen",
            );
            if let Some(alert) = alert {
                alert.set_text("Descarga bloqueada");
                alert.show();
            }
        }
        return true;
    }
    false
}

pub(super) fn wire_downloads(
    context: &WebContext,
    window: &gtk::Window,
    config: &SebConfig,
    tracker: &DownloadTracker,
    alert: &gtk::Label,
    log: SessionLog,
    dev_mode: bool,
) {
    let config = Rc::new(config.clone());
    let window = window.clone();
    let tracker = tracker.clone();
    let alert = alert.clone();
    let temp_downloads = Rc::new(RefCell::new(None));
    context.connect_download_started(move |_, download| {
        let config = Rc::clone(&config);
        let window = window.clone();
        let tracker = tracker.clone();
        let alert = alert.clone();
        let log = log.clone();
        let temp_downloads = Rc::clone(&temp_downloads);
        download.connect_decide_destination(move |download, suggested| {
            let uri = download.request().and_then(|request| request.uri());
            let configuration = is_config_download(uri.as_deref(), download.response().as_ref())
                || has_seb_extension(suggested);
            if configuration && config.allow_config_downloads {
                if let Err(error) = save_config_download(download, &window, &log, dev_mode) {
                    download.cancel();
                    log.push(
                        "ERROR",
                        format!("No se pudo descargar la configuración: {error:#}"),
                    );
                }
            } else if !configuration && config.allow_downloads {
                if let Err(error) = save_download(
                    download,
                    &window,
                    &config,
                    &tracker,
                    &temp_downloads,
                    suggested,
                ) {
                    download.cancel();
                    log.push(
                        "ERROR",
                        format!("No se pudo guardar la descarga: {error:#}"),
                    );
                }
            } else {
                download.cancel();
                alert.set_text("Descarga bloqueada");
                alert.show();
                log.push(
                    "SECURITY",
                    "Descarga bloqueada por la configuración del examen",
                );
            }
            true
        });
    });
}

fn is_config_download(uri: Option<&str>, response: Option<&URIResponse>) -> bool {
    uri.and_then(|uri| Url::parse(uri).ok())
        .is_some_and(|url| has_seb_extension(url.path()))
        || response.is_some_and(|response| {
            response.mime_type().is_some_and(|mime| {
                matches!(mime.as_str(), "application/seb" | "application/x-seb")
            }) || response
                .suggested_filename()
                .is_some_and(|filename| has_seb_extension(&filename))
        })
}

fn has_seb_extension(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("seb"))
}

fn save_config_download(
    download: &Download,
    window: &gtk::Window,
    log: &SessionLog,
    dev_mode: bool,
) -> Result<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("exam.seb");
    set_destination(download, &path)?;
    let temp = Rc::new(RefCell::new(Some(temp)));
    let failed = Rc::clone(&temp);
    let log_failure = log.clone();
    download.connect_failed(move |_, error| {
        failed.borrow_mut().take();
        log_failure.push(
            "ERROR",
            format!("Descarga de configuración fallida: {error}"),
        );
    });
    download.connect_received_data(|download, _| {
        if download.received_data_length() > MAX_CONFIG_SIZE {
            download.cancel();
        }
    });

    let window = window.clone();
    let log = log.clone();
    download.connect_finished(move |_| {
        let Some(temp) = temp.borrow_mut().take() else {
            return;
        };
        let dialog = gtk::MessageDialog::new(
            Some(&window),
            gtk::DialogFlags::MODAL,
            gtk::MessageType::Question,
            gtk::ButtonsType::YesNo,
            "Se descargó un archivo .seb. ¿Deseas abrirlo en SEB-Linux?",
        );
        dialog.set_default_response(gtk::ResponseType::No);
        let open = dialog.run() == gtk::ResponseType::Yes;
        dialog.close();
        if !open {
            return;
        }
        let launch = || -> Result<_> {
            let mut command = Command::new(std::env::current_exe()?);
            if dev_mode {
                command.arg("--dev-mode");
            }
            Ok(command.arg("--downloaded-config").arg(&path).spawn()?)
        };
        match launch() {
            Ok(mut child) => {
                std::thread::spawn(move || {
                    let _ = child.wait();
                    drop(temp);
                });
            }
            Err(error) => log.push(
                "ERROR",
                format!("No se pudo abrir la configuración: {error:#}"),
            ),
        }
    });
    Ok(())
}

fn save_download(
    download: &Download,
    window: &gtk::Window,
    config: &SebConfig,
    tracker: &DownloadTracker,
    temp_downloads: &RefCell<Option<tempfile::TempDir>>,
    suggested: &str,
) -> Result<()> {
    let filename = Path::new(suggested)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("archivo_descargado");
    let directory = if config.use_temp_down_upload_dir {
        let mut temp = temp_downloads.borrow_mut();
        if temp.is_none() {
            *temp = Some(
                tempfile::Builder::new()
                    .prefix("seb-downloads-")
                    .tempdir()?,
            );
        }
        temp.as_ref()
            .context("directorio temporal no disponible")?
            .path()
            .to_owned()
    } else if config.download_directory.is_empty() {
        glib_download_dir().context("directorio de descargas no configurado")?
    } else {
        PathBuf::from(&config.download_directory)
    };
    let directory = std::env::current_dir()?.join(directory);
    std::fs::create_dir_all(&directory)?;

    let path = if config.allow_custom_down_upload_location {
        let chooser = gtk::FileChooserDialog::with_buttons(
            Some("Guardar descarga"),
            Some(window),
            gtk::FileChooserAction::Save,
            &[
                ("Cancelar", gtk::ResponseType::Cancel),
                ("Guardar", gtk::ResponseType::Accept),
            ],
        );
        chooser.set_current_name(filename);
        chooser.set_current_folder(&directory);
        let selected = (chooser.run() == gtk::ResponseType::Accept)
            .then(|| chooser.filename())
            .flatten();
        chooser.close();
        let Some(path) = selected else {
            download.cancel();
            return Ok(());
        };
        path
    } else {
        directory.join(filename)
    };
    set_destination(download, &path)?;

    let failed = Rc::new(std::cell::Cell::new(false));
    let succeeded = Rc::clone(&failed);
    let name = filename.to_owned();
    let tracker_ok = tracker.clone();
    download.connect_finished(move |_| {
        if !succeeded.get() {
            tracker_ok.record(format!("✓ {name}"));
        }
    });
    let name = filename.to_owned();
    let tracker = tracker.clone();
    download.connect_failed(move |_, error| {
        failed.set(true);
        tracker.record(format!("✗ {name} ({error})"));
    });
    Ok(())
}

fn glib_download_dir() -> Option<PathBuf> {
    gtk::glib::user_special_dir(gtk::glib::UserDirectory::Downloads)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Downloads")))
}

fn set_destination(download: &Download, path: &Path) -> Result<()> {
    let uri = Url::from_file_path(path)
        .ok()
        .context("ruta de descarga inválida")?;
    download.set_destination(uri.as_str());
    Ok(())
}
