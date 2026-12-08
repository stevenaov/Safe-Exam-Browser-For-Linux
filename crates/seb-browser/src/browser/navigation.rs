use super::confirm_simple_quit;
use crate::{log_window::SessionLog, shell::BrowserWindowRegistry};
use gtk::{glib, prelude::*};
use seb_config::SebConfig;
use std::{cell::Cell, rc::Rc};
use webkit2gtk::{
    gio, PolicyDecision, PolicyDecisionExt, WebContextExt, WebView, WebViewExt,
    WebsiteDataManagerExtManual, WebsiteDataTypes,
};

pub(super) struct QuitUrl {
    pub(super) config: SebConfig,
    pub(super) window: gtk::Window,
    pub(super) view: WebView,
    pub(super) windows: BrowserWindowRegistry,
    pub(super) allow_close: Rc<Cell<bool>>,
    pub(super) alert: gtk::Label,
    pub(super) log: SessionLog,
    pub(super) resetting: Cell<bool>,
}

impl QuitUrl {
    pub(super) fn handle(self: &Rc<Self>, uri: &str, decision: &PolicyDecision) -> bool {
        if self.resetting.get() {
            decision.ignore();
            return true;
        }
        if !self
            .config
            .quit_url
            .as_deref()
            .is_some_and(|quit_url| matches_quit_url(uri, quit_url))
        {
            return false;
        }

        decision.ignore();
        if self.config.reset_on_quit_url {
            self.reset_browser();
        } else if !self.config.quit_url_confirm || confirm_simple_quit(&self.window) {
            self.log.push("INFO", "Quit URL alcanzada; saliendo.");
            self.allow_close.set(true);
            self.window.close();
        }
        true
    }

    fn reset_browser(self: &Rc<Self>) {
        let Some(manager) = self
            .view
            .context()
            .and_then(|context| context.website_data_manager())
        else {
            self.reset_failed("WebKitGTK no expuso el almacén de datos de la sesión");
            return;
        };

        self.resetting.set(true);
        self.log.push(
            "INFO",
            "Quit URL alcanzada; restableciendo datos de navegación.",
        );
        self.view.stop_loading();
        for (_, popup) in self.windows.list() {
            if popup != self.window {
                popup.close();
            }
        }
        if self.config.clipboard_policy != 0 {
            seb_security::clear_clipboard();
        }

        let mut data_types = WebsiteDataTypes::ALL;
        if !(self.config.delete_cookies_on_startup && self.config.delete_cookies_on_shutdown) {
            data_types.remove(WebsiteDataTypes::COOKIES);
        }

        let navigation = Rc::clone(self);
        glib::MainContext::default().spawn_local(async move {
            let result = gio::GioFuture::new(&manager, move |manager, cancellable, send| {
                manager.clear(
                    data_types,
                    glib::TimeSpan::from_seconds(0),
                    Some(cancellable),
                    move |result| {
                        send.resolve(result);
                    },
                );
            })
            .await;
            navigation.resetting.set(false);
            match result {
                Ok(()) => navigation.view.load_uri(&navigation.config.start_url),
                Err(error) => navigation.reset_failed(&error.to_string()),
            }
        });
    }

    fn reset_failed(&self, reason: &str) {
        self.log.push(
            "ERROR",
            format!("No se pudo limpiar la sesión de navegación: {reason}"),
        );
        self.alert
            .set_text("No se pudo restablecer la sesión del navegador");
        self.alert.show();
    }
}

fn matches_quit_url(uri: &str, quit_url: &str) -> bool {
    uri.trim_end_matches('/')
        .eq_ignore_ascii_case(quit_url.trim_end_matches('/'))
}
