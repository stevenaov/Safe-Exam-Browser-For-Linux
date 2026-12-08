use anyhow::{bail, Context, Result};
use seb_config::{SebConfig, WebPolicy};
use std::path::{Path, PathBuf};
use webkit2gtk::{glib::variant::ToVariant, WebContext, WebContextExt, WebView, WebViewExt};

const EXTENSION_NAME: &str = "libseb_web_extension.so";
const INSTALLED_EXTENSIONS: &str = "/usr/local/lib/seb-linux/web-extensions";

pub fn configure_context(context: &WebContext, config: &SebConfig) -> Result<()> {
    let policy = WebPolicy::from_config(config);
    let required = policy.send_config_key || policy.content_rules.is_some();
    let adjacent = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf));
    let directory = adjacent
        .into_iter()
        .chain([PathBuf::from(INSTALLED_EXTENSIONS)])
        .find(|candidate| candidate.join(EXTENSION_NAME).is_file());
    let Some(directory) = directory else {
        if required {
            bail!("el .seb requiere Config Key o filtro de contenido. Compila e instala seb-web-extension junto al navegador");
        }
        return Ok(());
    };
    let directory = directory
        .to_str()
        .context("ruta inválida para la extensión WebKit")?
        .to_owned();
    let settings = serde_json::to_string(&policy)?.to_variant();
    context.connect_initialize_web_extensions(move |context| {
        context.set_web_extensions_directory(&directory);
        context.set_web_extensions_initialization_user_data(&settings);
    });
    Ok(())
}

pub fn configure_view(view: &WebView, config: &SebConfig) {
    if !config.allow_print {
        view.connect_print(|_, _| true);
    }
}
