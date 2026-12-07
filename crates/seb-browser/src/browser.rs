use crate::lockscreen::{show_lock_screen, LockScreenOutcome};
use crate::log_window::SessionLog;
use crate::shell::{
    app_taskbar_button, build_action_center, build_taskbar, icon_button, BrowserWindowRegistry,
};
use crate::splash::{resolve_prohibited_processes_dialog, show_splash_screen};
use anyhow::{anyhow, Result};
use gtk::gdk;
use gtk::glib;
use gtk::prelude::*;
use seb_config::{
    BrowserViewMode, BrowserWindowSettings, HookedKeys, PopupPolicy, SebConfig, UrlFilterEngine,
    WindowPosition, WindowUrlPolicy,
};
use seb_security::{
    apply_initial_audio_policy, clear_clipboard, inspect_display_environment,
    scan_prohibited_processes, AlwaysOnGuard, AppLauncher, SecurityReport, SecurityWatcher,
};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use tracing::{info, warn};
use url::Url;
use webkit2gtk::glib::Cast;
use webkit2gtk::{
    DownloadExt, FindControllerExt, NavigationPolicyDecision, NavigationPolicyDecisionExt,
    NetworkProxyMode, NetworkProxySettings, PermissionRequestExt, PolicyDecisionExt,
    PolicyDecisionType, ResponsePolicyDecision, ResponsePolicyDecisionExt, SettingsExt,
    URIRequestExt, UserMediaPermissionRequest, UserMediaPermissionRequestExt, WebContext,
    WebContextExt, WebInspectorExt, WebView, WebViewExt, WebsiteDataManagerExt,
    WebsiteDataManagerExtManual, WebsiteDataTypes,
};

const SEB_DESKTOP_CSS: &str = r#"
window.seb-window {
    background-color: #f0f0f0;
}
box.seb-browser-toolbar {
    background-color: #f0f0f0;
    border-bottom: 1px solid #d3d3d3;
    padding: 4px 6px;
}
entry.seb-url-bar {
    background-color: #ffffff;
    color: #111827;
    border: 1px solid #cbd5e1;
    border-radius: 3px;
    padding: 2px 8px;
    min-height: 26px;
    font-size: 12px;
}
progressbar.seb-progress trough {
    min-height: 2px;
    background-color: transparent;
    border: none;
}
progressbar.seb-progress progress {
    min-height: 2px;
    background-color: #1e90ff;
    border: none;
}
box.seb-findbar {
    background-color: #f0f0f0;
    border-top: 1px solid #d3d3d3;
    padding: 4px 8px;
}
box.seb-taskbar {
    background-color: #f0f0f0;
    border-top: 1px solid #c8c8c8;
    padding: 0px 6px;
}
box.seb-action-center {
    background-color: rgba(242, 244, 248, 0.97);
    border-right: 1px solid #c5cbd6;
    padding: 12px;
}
label.seb-ac-title {
    color: #1f2937;
    font-size: 14px;
    font-weight: 700;
}
button.seb-ac-app-btn {
    background-color: #ffffff;
    color: #111827;
    border: 1px solid #d1d5db;
    border-radius: 4px;
    padding: 8px 10px;
    font-size: 13px;
}
button.seb-ac-app-btn:hover {
    background-color: #e6eef8;
    border-color: #1e90ff;
}
button.seb-ac-tile {
    background-color: #ffffff;
    color: #1f2937;
    border: 1px solid #d1d5db;
    border-radius: 4px;
    padding: 8px 4px;
    font-size: 11px;
}
button.seb-ac-tile:hover {
    background-color: #e5e7eb;
}
label.seb-ac-clock {
    background-color: #ffffff;
    color: #374151;
    border: 1px solid #d1d5db;
    border-radius: 4px;
    padding: 6px;
    font-size: 12px;
    font-weight: 600;
}
button.seb-app-btn {
    background: transparent;
    color: #111827;
    border: none;
    border-bottom: 2px solid transparent;
    border-radius: 0px;
    padding: 4px 10px;
    font-size: 12px;
    font-weight: 500;
}
button.seb-app-btn:hover {
    background-color: #e2e2e2;
}
button.seb-app-btn-active {
    background-color: #e6eef8;
    border-bottom: 2px solid #1e90ff;
    font-weight: 600;
}
button.seb-sys-btn {
    background: transparent;
    color: #222222;
    border: none;
    border-radius: 3px;
    padding: 4px 7px;
    min-height: 28px;
    font-size: 12px;
}
button.seb-sys-btn:hover {
    background-color: #dcdcdc;
}
button.seb-quit-btn {
    background: transparent;
    color: #b91c1c;
    border: none;
    border-radius: 3px;
    padding: 4px 10px;
    min-height: 30px;
}
button.seb-quit-btn:hover {
    background-color: #dc2626;
    color: #ffffff;
}
label.seb-clock {
    color: #4b5563;
    font-weight: 600;
    font-size: 12px;
    padding: 0px 8px;
}
label.seb-sys-text {
    color: #4b5563;
    font-size: 12px;
}
label.seb-bat-low {
    color: #b45309;
    font-weight: 700;
}
label.seb-bat-critical {
    color: #dc2626;
    font-weight: 700;
}
label.seb-badge-dev {
    background-color: #fef3c7;
    color: #92400e;
    border: 1px solid #f59e0b;
    border-radius: 4px;
    padding: 1px 6px;
    font-size: 11px;
    font-weight: 600;
}
label.seb-badge-alert {
    background-color: #fee2e2;
    color: #991b1b;
    border: 1px solid #ef4444;
    border-radius: 4px;
    padding: 1px 8px;
    font-size: 11px;
    font-weight: 600;
}
"#;

pub fn prompt_seb_file_password(filename: &str) -> Result<Option<String>> {
    gtk::init().map_err(|e| anyhow!("No se pudo inicializar GTK3: {e}"))?;

    let dialog = gtk::Dialog::with_buttons(
        Some("Contraseña de configuración SEB"),
        None::<&gtk::Window>,
        gtk::DialogFlags::MODAL,
        &[
            ("Cancelar", gtk::ResponseType::Cancel),
            ("Abrir", gtk::ResponseType::Accept),
        ],
    );
    dialog.set_default_size(380, 140);

    let area = dialog.content_area();
    area.set_margin_top(14);
    area.set_margin_bottom(14);
    area.set_margin_start(16);
    area.set_margin_end(16);
    area.set_spacing(8);

    let lbl = gtk::Label::new(Some(&format!(
        "El archivo '{filename}' está protegido.\nIngresa la contraseña de configuración:"
    )));
    lbl.set_xalign(0.0);
    let entry = gtk::Entry::new();
    entry.set_visibility(false);
    entry.set_activates_default(true);

    area.pack_start(&lbl, false, false, 0);
    area.pack_start(&entry, false, false, 0);
    dialog.set_default_response(gtk::ResponseType::Accept);
    dialog.show_all();

    let resp = dialog.run();
    let text = entry.text().to_string();
    dialog.close();

    if resp == gtk::ResponseType::Accept {
        Ok(Some(text))
    } else {
        Ok(None)
    }
}

/// Diálogo gráfico GTK para solicitar una contraseña de administrador (ConfigureClient / Config Tool / Reset).
pub fn prompt_admin_password(title: &str, message: &str) -> Result<Option<String>> {
    gtk::init().map_err(|e| anyhow!("No se pudo inicializar GTK3: {e}"))?;

    let dialog = gtk::Dialog::with_buttons(
        Some(title),
        None::<&gtk::Window>,
        gtk::DialogFlags::MODAL,
        &[
            ("Cancelar", gtk::ResponseType::Cancel),
            ("Aceptar", gtk::ResponseType::Accept),
        ],
    );
    dialog.set_default_size(400, 140);

    let area = dialog.content_area();
    area.set_margin_top(14);
    area.set_margin_bottom(14);
    area.set_margin_start(16);
    area.set_margin_end(16);
    area.set_spacing(8);

    let lbl = gtk::Label::new(Some(message));
    lbl.set_xalign(0.0);
    lbl.set_line_wrap(true);
    let entry = gtk::Entry::new();
    entry.set_visibility(false);
    entry.set_activates_default(true);

    area.pack_start(&lbl, false, false, 0);
    area.pack_start(&entry, false, false, 0);
    dialog.set_default_response(gtk::ResponseType::Accept);
    dialog.show_all();

    let resp = dialog.run();
    let text = entry.text().to_string();
    dialog.close();

    if resp == gtk::ResponseType::Accept {
        Ok(Some(text))
    } else {
        Ok(None)
    }
}

/// Diálogo oficial tras aplicar una configuración de cliente (`sebConfigPurpose = 1`).
pub fn confirm_start_after_client_config(saved_path: &str) -> Result<bool> {
    gtk::init().map_err(|e| anyhow!("No se pudo inicializar GTK3: {e}"))?;
    let dlg = gtk::MessageDialog::new(
        None::<&gtk::Window>,
        gtk::DialogFlags::MODAL,
        gtk::MessageType::Info,
        gtk::ButtonsType::YesNo,
        &format!(
            "La configuración del cliente se guardó correctamente en:\n{saved_path}\n\n\
             A partir de ahora, SEB-Linux cargará esta configuración automáticamente al abrirse.\n\n\
             ¿Deseas iniciar SEB-Linux ahora con la nueva configuración?"
        ),
    );
    dlg.set_title("SEB-Linux — Configuración del cliente guardada");
    let resp = dlg.run();
    dlg.close();
    Ok(resp == gtk::ResponseType::Yes)
}

/// Muestra una ventana gráfica explicando las violaciones de seguridad si se abrió sin terminal.
pub fn show_startup_security_error(report: &SecurityReport) {
    if gtk::init().is_err() {
        return;
    }
    let body = format!(
        "No se puede iniciar SEB-Linux debido a la auditoría de seguridad:\n\n• {}\n\n\
         Para pruebas en escritorio o WSL2, inicia con --dev-mode o ajusta la política en SEB-Linux Configuration Tool.",
        report.violations.join("\n• ")
    );
    let dlg = gtk::MessageDialog::new(
        None::<&gtk::Window>,
        gtk::DialogFlags::MODAL,
        gtk::MessageType::Error,
        gtk::ButtonsType::Ok,
        &body,
    );
    dlg.set_title("SEB-Linux — Arranque bloqueado");
    dlg.run();
    dlg.close();
}

/// Permite resolver procesos prohibidos mediante diálogo gráfico antes de bloquear el arranque.
pub fn prelaunch_prohibited_process_check(config: &SebConfig) -> Result<bool> {
    gtk::init().map_err(|e| anyhow!("No se pudo inicializar GTK3: {e}"))?;
    let hits = scan_prohibited_processes(&config.prohibited_processes);
    if hits.is_empty() {
        return Ok(true);
    }
    Ok(resolve_prohibited_processes_dialog(config, &hits))
}

#[derive(Clone)]
struct DownloadTracker {
    button: gtk::Button,
    entries: Rc<RefCell<Vec<String>>>,
}

impl DownloadTracker {
    fn new(button: gtk::Button) -> Self {
        let entries: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
        let entries_pop = Rc::clone(&entries);
        button.connect_clicked(move |btn| {
            let pop = gtk::Popover::new(Some(btn));
            pop.set_position(gtk::PositionType::Bottom);
            let bx = gtk::Box::new(gtk::Orientation::Vertical, 4);
            bx.set_margin_top(8);
            bx.set_margin_bottom(8);
            bx.set_margin_start(10);
            bx.set_margin_end(10);
            let hdr = gtk::Label::new(Some("Descargas de esta sesión"));
            hdr.set_xalign(0.0);
            bx.pack_start(&hdr, false, false, 2);
            bx.pack_start(&gtk::Separator::new(gtk::Orientation::Horizontal), false, false, 2);

            let items = entries_pop.borrow();
            if items.is_empty() {
                bx.pack_start(&gtk::Label::new(Some("Sin descargas todavía.")), false, false, 2);
            } else {
                for line in items.iter().rev().take(10) {
                    let lbl = gtk::Label::new(Some(line));
                    lbl.set_xalign(0.0);
                    bx.pack_start(&lbl, false, false, 0);
                }
            }
            pop.add(&bx);
            pop.show_all();
            pop.popup();
        });
        Self { button, entries }
    }

    fn record(&self, entry: String) {
        self.entries.borrow_mut().push(entry);
        self.button.set_no_show_all(false);
        self.button.show_all();
    }
}

pub fn launch_kiosk_browser(
    config: SebConfig,
    report: SecurityReport,
    dev_mode: bool,
) -> Result<()> {
    gtk::init().map_err(|e| anyhow!("No se pudo inicializar GTK3: {e}"))?;

    let splash = show_splash_screen("Inicializando entorno seguro de examen...");
    let log = SessionLog::new();
    log.push(
        "INFO",
        format!("Sesión SEB-Linux 0.4.0 iniciada para {}", config.start_url),
    );
    log.push(
        "INFO",
        format!(
            "Entorno: {} (kiosco: {}, pantallas: {})",
            report.display.session_type,
            report.display.kiosk_compositor_detected,
            report.display.connected_displays
        ),
    );

    // Aplicar política inicial de audio (`audioMute`, `audioSetVolumeLevel`, `audioVolumeLevel`)
    apply_initial_audio_policy(&config.audio);

    // Inhibir suspensión / apagado de pantalla (`displayAlwaysOn` / `systemAlwaysOn`)
    let _always_on_guard = AlwaysOnGuard::acquire(config.display_always_on, config.system_always_on);

    if config.clipboard_policy != 0 {
        clear_clipboard();
    }
    let watcher = Rc::new(SecurityWatcher::start(config.clone()));
    let app_launcher = Rc::new(AppLauncher::new());

    for res in app_launcher.launch_autostart(&config.permitted_processes) {
        match res {
            Ok(started) => {
                info!("Aplicación permitida autoiniciada: {started}");
                log.push("APP", format!("Autoiniciada: {started}"));
            }
            Err(err) => {
                warn!("No se pudo autoiniciar app permitida: {err}");
                log.push("WARN", err);
            }
        }
    }

    // Cargar CSS oficial SEB Desktop.
    let provider = gtk::CssProvider::new();
    provider
        .load_from_data(SEB_DESKTOP_CSS.as_bytes())
        .map_err(|e| anyhow!("Error cargando CSS GTK: {e}"))?;
    if let Some(screen) = gdk::Screen::default() {
        gtk::StyleContext::add_provider_for_screen(
            &screen,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    let base_title = format_window_title("Safe Exam Browser", &config.window_title_suffix);
    window.set_title(&base_title);
    window.set_icon_name(Some("web-browser"));
    window.style_context().add_class("seb-window");

    apply_window_geometry(
        &window,
        &config.main_window,
        config.browser_view_mode == BrowserViewMode::Fullscreen,
        true,
        dev_mode,
    );

    let win_registry = BrowserWindowRegistry::new(&base_title, &window);
    let allow_close = Rc::new(Cell::new(false));
    let lock_active = Rc::new(Cell::new(false));
    let url_filter = Rc::new(UrlFilterEngine::new(
        config.enable_url_filter,
        &config.url_filter_rules,
    ));

    let alert_label = gtk::Label::new(None);
    alert_label.style_context().add_class("seb-badge-alert");
    alert_label.set_no_show_all(true);

    let app_stack = gtk::Box::new(gtk::Orientation::Horizontal, 2);

    let on_quit: Rc<dyn Fn()> = {
        let win_ref = window.clone();
        let cfg_ref = config.clone();
        let allow_close_btn = Rc::clone(&allow_close);
        Rc::new(move || {
            if prompt_quit(&win_ref, &cfg_ref, dev_mode) {
                allow_close_btn.set(true);
                win_ref.close();
            }
        })
    };

    // Action Center (`showSideMenu`)
    let action_center = if config.show_side_menu {
        Some(build_action_center(
            &window,
            &config,
            &report,
            dev_mode,
            Rc::clone(&allow_close),
            Rc::clone(&app_launcher),
            win_registry.clone(),
            &alert_label,
            log.clone(),
            Rc::clone(&on_quit),
        ))
    } else {
        None
    };

    // Contenedor vertical principal (Toolbar + Progress + WebView/Apps + Findbar + Taskbar)
    let root_box = gtk::Box::new(gtk::Orientation::Vertical, 0);

    // Sesión WebKitGTK efímera + Proxy + Corrector ortográfico + Descargas
    let web_context = WebContext::new_ephemeral();
    web_context.set_spell_checking_enabled(config.allow_spell_check);
    apply_proxy_settings(&web_context, &config, &log);

    let downloads_btn = icon_button("folder-download-symbolic", "Descargas");
    downloads_btn.set_no_show_all(true);
    let download_tracker = DownloadTracker::new(downloads_btn.clone());

    wire_downloads(
        &web_context,
        &window,
        &config,
        &download_tracker,
        &alert_label,
        log.clone(),
        dev_mode,
    );

    let mut find_widgets: Option<(gtk::Box, gtk::Entry)> = None;
    let mut main_webview: Option<WebView> = None;

    if config.enable_seb_browser {
        let webview = create_configured_webview(&web_context, &config, dev_mode);
        let (findbar, find_entry) = build_findbar(&webview);

        let url_entry = gtk::Entry::new();
        url_entry.style_context().add_class("seb-url-bar");
        url_entry.set_editable(config.main_window.allow_address_bar);
        url_entry.set_text(&config.start_url);

        if config.enable_browser_toolbar {
            let top_bar = build_browser_toolbar(
                &window,
                &webview,
                &config,
                &config.main_window,
                true,
                &url_entry,
                &downloads_btn,
                &findbar,
                &find_entry,
                Rc::clone(&url_filter),
                dev_mode,
            );
            root_box.pack_start(&top_bar, false, false, 0);
        }

        let progress_bar = gtk::ProgressBar::new();
        progress_bar.style_context().add_class("seb-progress");
        progress_bar.set_fraction(0.0);
        root_box.pack_start(&progress_bar, false, false, 0);

        {
            let pb = progress_bar.clone();
            webview.connect_estimated_load_progress_notify(move |wv| {
                let p = wv.estimated_load_progress();
                if p >= 1.0 || p <= 0.0 {
                    pb.set_fraction(0.0);
                } else {
                    pb.set_fraction(p);
                }
            });
        }

        root_box.pack_start(&webview, true, true, 0);
        root_box.pack_start(&findbar, false, false, 0);

        // Actualizar URL y título según `WindowUrlPolicy`
        wire_url_and_title_policy(
            &window,
            &webview,
            &url_entry,
            config.main_window.url_policy,
            &config.window_title_suffix,
            &win_registry,
        );

        // Permisos WebRTC (cámara / micrófono) y subida de archivos (`allowUploads`)
        wire_media_and_uploads(&webview, &window, &config, &log);

        // Política de navegación, URL Filter, BlockedPage.html, Multi-ventana, Quit URL / Reset
        {
            let filter = Rc::clone(&url_filter);
            let alert_lbl = alert_label.clone();
            let cfg_nav = config.clone();
            let allow_close_nav = Rc::clone(&allow_close);
            let win_nav = window.clone();
            let ctx_nav = web_context.clone();
            let stack_nav = app_stack.clone();
            let reg_nav = win_registry.clone();
            let log_nav = log.clone();
            let start_host = extract_host(&config.start_url);

            webview.connect_decide_policy(move |wv, decision, decision_type| match decision_type {
                PolicyDecisionType::NavigationAction | PolicyDecisionType::NewWindowAction => {
                    if let Ok(nav_dec) = decision.clone().downcast::<NavigationPolicyDecision>() {
                        if let Some(action) = nav_dec.navigation_action() {
                            if let Some(req) = action.request() {
                                if let Some(uri) = req.uri() {
                                    let uri_str = uri.as_str();

                                    // 1. Quit URL (salir o reiniciar sesión si `quitURLRestart == true`)
                                    if let Some(ref q_url) = cfg_nav.quit_url {
                                        if uri_str == q_url {
                                            decision.ignore();
                                            if cfg_nav.reset_on_quit_url {
                                                log_nav.push(
                                                    "INFO",
                                                    "Quit URL con reinicio alcanzada; restableciendo navegador.",
                                                );
                                                if let Some(mgr) = ctx_nav.website_data_manager() {
                                                    mgr.clear(
                                                        WebsiteDataTypes::ALL,
                                                        glib::TimeSpan::from_seconds(0),
                                                        webkit2gtk::gio::Cancellable::NONE,
                                                        |_| {},
                                                    );
                                                }
                                                wv.load_uri(&cfg_nav.start_url);
                                                return true;
                                            }
                                            let confirmed = if cfg_nav.quit_url_confirm {
                                                confirm_simple_quit(&win_nav)
                                            } else {
                                                true
                                            };
                                            if confirmed {
                                                log_nav.push("INFO", "Quit URL alcanzada; saliendo.");
                                                allow_close_nav.set(true);
                                                win_nav.close();
                                            }
                                            return true;
                                        }
                                    }

                                    // 2. Filtro de URL -> renderiza BlockedPage.html fiel a SEB Windows
                                    if !filter.is_allowed(uri_str) {
                                        warn!("URL bloqueada por filtro: {uri_str}");
                                        log_nav.push("FILTER", format!("Bloqueada: {uri_str}"));
                                        alert_lbl.set_text(&format!(
                                            "Bloqueado: {}",
                                            format_host(uri_str)
                                        ));
                                        alert_lbl.show();
                                        decision.ignore();
                                        if decision_type == PolicyDecisionType::NavigationAction {
                                            let html = render_blocked_page_html(
                                                uri_str,
                                                cfg_nav.main_window.url_policy.can_show_on_error(),
                                            );
                                            wv.load_html(&html, Some("about:blank"));
                                        }
                                        return true;
                                    }

                                    alert_lbl.hide();

                                    // 3. Ventanas adicionales / Popups
                                    if decision_type == PolicyDecisionType::NewWindowAction {
                                        if cfg_nav.popup_block_foreign_host
                                            && extract_host(uri_str) != start_host
                                        {
                                            log_nav.push(
                                                "POPUP",
                                                format!("Ventana emergente externa bloqueada: {uri_str}"),
                                            );
                                            alert_lbl.set_text("Ventana externa bloqueada");
                                            alert_lbl.show();
                                            decision.ignore();
                                            return true;
                                        }

                                        match cfg_nav.popup_policy {
                                            PopupPolicy::Block => {
                                                log_nav.push(
                                                    "POPUP",
                                                    format!("Nueva ventana bloqueada: {uri_str}"),
                                                );
                                                decision.ignore();
                                                return true;
                                            }
                                            PopupPolicy::OpenInSameWindow => {
                                                wv.load_uri(uri_str);
                                                decision.ignore();
                                                return true;
                                            }
                                            PopupPolicy::OpenInNewWindow => {
                                                log_nav.push(
                                                    "POPUP",
                                                    format!("Abriendo ventana adicional: {uri_str}"),
                                                );
                                                spawn_secondary_browser_window(
                                                    &win_nav,
                                                    &ctx_nav,
                                                    &cfg_nav,
                                                    Rc::clone(&filter),
                                                    &stack_nav,
                                                    &reg_nav,
                                                    uri_str,
                                                    dev_mode,
                                                    log_nav.clone(),
                                                );
                                                decision.ignore();
                                                return true;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    false
                }
                PolicyDecisionType::Response => {
                    if let Ok(resp_dec) = decision.clone().downcast::<ResponsePolicyDecision>() {
                        if !resp_dec.is_mime_type_supported() {
                            let is_seb = resp_dec
                                .request()
                                .and_then(|r| r.uri())
                                .map(|u| u.as_str().to_ascii_lowercase().contains(".seb"))
                                .unwrap_or(false);

                            if is_seb && cfg_nav.allow_config_downloads {
                                decision.download();
                                return true;
                            }
                            if cfg_nav.allow_downloads {
                                decision.download();
                                return true;
                            }
                            warn!("Descarga bloqueada por configuración del examen.");
                            log_nav.push("SECURITY", "Intento de descarga bloqueado.");
                            alert_lbl.set_text("Descarga bloqueada");
                            alert_lbl.show();
                            decision.ignore();
                            return true;
                        }
                    }
                    false
                }
                _ => false,
            });
        }

        find_widgets = Some((findbar, find_entry));
        main_webview = Some(webview);
    } else {
        // Modo sin navegador (`enableSebBrowser == false`): escritorio kiosco solo con apps permitidas.
        let placeholder = gtk::Label::new(Some(
            "El navegador integrado está desactivado en esta configuración.\n\
             Utiliza la barra inferior o el Centro de acciones para abrir las aplicaciones permitidas.",
        ));
        placeholder.set_justify(gtk::Justification::Center);
        root_box.pack_start(&placeholder, true, true, 0);
    }

    // Barra de tareas inferior (`showTaskBar`)
    if config.show_taskbar {
        let taskbar = build_taskbar(
            &window,
            &config,
            &report,
            dev_mode,
            &app_stack,
            &alert_label,
            Rc::clone(&app_launcher),
            win_registry.clone(),
            action_center.clone(),
            log.clone(),
            Rc::clone(&on_quit),
        );
        root_box.pack_end(&taskbar, false, false, 0);
    }

    // Envolver en GtkOverlay para superponer el Action Center (`showSideMenu`)
    if let Some(ref rev) = action_center {
        let overlay = gtk::Overlay::new();
        overlay.add(&root_box);
        overlay.add_overlay(rev);
        window.add(&overlay);
    } else {
        window.add(&root_box);
    }

    // Bloqueo de teclas según `HookedKeys`, `allowReload`, `showReloadWarning` y atajo Action Center
    wire_keyboard_lockdown(
        &window,
        &config,
        &config.main_window,
        main_webview.clone(),
        action_center.clone(),
        dev_mode,
        find_widgets.clone(),
    );

    // Impedir cierre no autorizado.
    {
        let allow_close_ref = Rc::clone(&allow_close);
        window.connect_delete_event(move |_, _| {
            if allow_close_ref.get() || dev_mode {
                gtk::main_quit();
                glib::Propagation::Proceed
            } else {
                warn!("Cierre bloqueado: utiliza el botón de salida en la barra inferior.");
                glib::Propagation::Stop
            }
        });
    }

    // Monitor continuo en tiempo real: procesos prohibidos + nuevas pantallas -> LockScreen.
    {
        let watcher_ref = Rc::clone(&watcher);
        let alert_lbl = alert_label.clone();
        let win_ref = window.clone();
        let cfg_watch = config.clone();
        let lock_flag = Rc::clone(&lock_active);
        let allow_close_watch = Rc::clone(&allow_close);
        let log_watch = log.clone();

        glib::timeout_add_seconds_local(3, move || {
            let alerts = watcher_ref.current_alerts();
            let disp = inspect_display_environment();
            let display_violation = !cfg_watch.ignore_display_error
                && (disp.connected_displays > cfg_watch.allowed_displays_max_number
                    || (cfg_watch.internal_display_only && disp.has_external_display));

            let violation_reason = if !alerts.is_empty() {
                Some(alerts.join("\n"))
            } else if display_violation {
                Some(format!(
                    "Configuración de pantallas no permitida ({} detectadas; máximo: {}, solo interna: {}).",
                    disp.connected_displays,
                    cfg_watch.allowed_displays_max_number,
                    if cfg_watch.internal_display_only { "sí" } else { "no" }
                ))
            } else {
                None
            };

            if let Some(reason) = violation_reason {
                alert_lbl.set_text(&reason.lines().next().unwrap_or("Alerta de seguridad"));
                alert_lbl.show();
                log_watch.push("SECURITY", &reason);

                if !dev_mode && !lock_flag.get() {
                    lock_flag.set(true);
                    let res = show_lock_screen(&win_ref, &cfg_watch, &reason, dev_mode);
                    lock_flag.set(false);
                    if res == LockScreenOutcome::TerminateSession {
                        allow_close_watch.set(true);
                        win_ref.close();
                        return glib::ControlFlow::Break;
                    }
                }
            }
            glib::ControlFlow::Continue
        });
    }

    if let Some(ref wv) = main_webview {
        wv.load_uri(&config.start_url);
    }
    splash.close();
    window.show_all();
    if let Some((ref fb, _)) = find_widgets {
        fb.hide();
    }
    alert_label.hide();
    downloads_btn.hide();
    gtk::main();

    watcher.stop();
    app_launcher.terminate_all();
    if config.clipboard_policy != 0 {
        clear_clipboard();
    }
    Ok(())
}

fn apply_window_geometry(
    window: &gtk::Window,
    win_cfg: &BrowserWindowSettings,
    fullscreen: bool,
    is_main: bool,
    dev_mode: bool,
) {
    let (screen_w, screen_h) = gdk::Display::default()
        .and_then(|d| d.primary_monitor().or_else(|| d.monitor(0)))
        .map(|m| {
            let g = m.geometry();
            (g.width(), g.height())
        })
        .unwrap_or((1280, 820));

    if is_main && fullscreen && !dev_mode {
        window.set_decorated(false);
        window.set_keep_above(true);
        window.fullscreen();
        return;
    }

    if is_main && !dev_mode {
        window.set_decorated(false);
        window.set_keep_above(true);
    }

    let fallback_w = if is_main {
        (screen_w - 80).clamp(800, 1366)
    } else {
        (screen_w / 2).clamp(640, 1024)
    };
    let fallback_h = if is_main {
        (screen_h - 80).clamp(600, 860)
    } else {
        (screen_h - 120).clamp(500, 760)
    };

    let target_w = BrowserWindowSettings::resolve_dimension(&win_cfg.width, screen_w, fallback_w);
    let target_h = BrowserWindowSettings::resolve_dimension(&win_cfg.height, screen_h, fallback_h);

    // En modo desarrollo evitamos ocupar 100% si es la ventana principal para poder ver el escritorio.
    let (w, h) = if is_main && dev_mode && target_w >= screen_w && target_h >= screen_h {
        ((screen_w - 60).max(960), (screen_h - 80).max(680))
    } else {
        (target_w, target_h)
    };

    window.set_default_size(w, h);
    let x = match win_cfg.position {
        WindowPosition::Left => 0,
        WindowPosition::Center => ((screen_w - w) / 2).max(0),
        WindowPosition::Right => (screen_w - w).max(0),
    };
    let y = ((screen_h - h) / 2).max(0);
    window.move_(x, y);
}

fn create_configured_webview(
    web_context: &WebContext,
    config: &SebConfig,
    dev_mode: bool,
) -> WebView {
    let webview = WebView::with_context(web_context);
    if let Some(settings) = WebViewExt::settings(&webview) {
        settings.set_enable_javascript(true);
        settings.set_enable_developer_extras(config.allow_developer_console);
        settings.set_javascript_can_open_windows_automatically(false);
        settings.set_allow_file_access_from_file_urls(false);
        settings.set_allow_universal_access_from_file_urls(false);
        settings.set_enable_write_console_messages_to_stdout(dev_mode);
        let ua = config.effective_user_agent();
        settings.set_user_agent(Some(&ua));
    }

    let allow_right_click = config.enable_right_mouse;
    webview.connect_context_menu(move |_, _, _, _| !allow_right_click);

    if !config.enable_middle_mouse {
        webview.connect_button_press_event(|_, ev| {
            if ev.button() == 2 {
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
    }
    webview
}

fn wire_media_and_uploads(
    webview: &WebView,
    window: &gtk::Window,
    config: &SebConfig,
    log: &SessionLog,
) {
    // 1. Permisos de cámara y micrófono (`allowVideoCapture` / `allowAudioCapture`)
    {
        let allow_vid = config.allow_video_capture;
        let allow_aud = config.allow_audio_capture;
        let log_perm = log.clone();
        webview.connect_permission_request(move |_, req| {
            if let Ok(media) = req.clone().downcast::<UserMediaPermissionRequest>() {
                let needs_vid = media.is_for_video_device();
                let needs_aud = media.is_for_audio_device();
                if (needs_vid && !allow_vid) || (needs_aud && !allow_aud) {
                    log_perm.push("SECURITY", "Permiso de cámara/micrófono denegado por .seb");
                    req.deny();
                } else {
                    log_perm.push("INFO", "Permiso de cámara/micrófono concedido");
                    req.allow();
                }
                return true;
            }
            false
        });
    }

    // 2. Política de subida de archivos (`allowUploads`)
    if !config.allow_uploads {
        let win_ref = window.clone();
        let log_ul = log.clone();
        webview.connect_run_file_chooser(move |_, _req| {
            log_ul.push("SECURITY", "Intento de subida de archivo bloqueado (allowUploads=false)");
            let dlg = gtk::MessageDialog::new(
                Some(&win_ref),
                gtk::DialogFlags::MODAL,
                gtk::MessageType::Warning,
                gtk::ButtonsType::Ok,
                "La subida de archivos está deshabilitada por la configuración del examen.",
            );
            dlg.set_title("Subida no permitida");
            dlg.run();
            dlg.close();
            true
        });
    }
}

fn wire_downloads(
    web_context: &WebContext,
    window: &gtk::Window,
    config: &SebConfig,
    tracker: &DownloadTracker,
    alert_label: &gtk::Label,
    log: SessionLog,
    dev_mode: bool,
) {
    let cfg = config.clone();
    let win_ref = window.clone();
    let tracker_ref = tracker.clone();
    let alert_ref = alert_label.clone();

    web_context.connect_download_started(move |_, download| {
        let uri_str = download
            .request()
            .and_then(|r| r.uri())
            .map(|u| u.to_string())
            .unwrap_or_default();
        let is_seb_file = uri_str.to_ascii_lowercase().contains(".seb");

        if is_seb_file && cfg.allow_config_downloads {
            let tmp_path = std::env::temp_dir().join("seb-downloaded-config.seb");
            let dest_uri = format!("file://{}", tmp_path.display());
            download.set_destination(&dest_uri);
            log.push("INFO", format!("Descargando archivo de configuración .seb: {uri_str}"));

            let win_done = win_ref.clone();
            let path_done = tmp_path.clone();
            download.connect_finished(move |_| {
                let dlg = gtk::MessageDialog::new(
                    Some(&win_done),
                    gtk::DialogFlags::MODAL,
                    gtk::MessageType::Question,
                    gtk::ButtonsType::YesNo,
                    "Se descargó un archivo de configuración .seb.\n¿Deseas abrirlo en SEB-Linux ahora?",
                );
                dlg.set_title("Archivo .seb descargado");
                let resp = dlg.run();
                dlg.close();
                if resp == gtk::ResponseType::Yes {
                    if let Ok(exe) = std::env::current_exe() {
                        let mut cmd = Command::new(exe);
                        if dev_mode {
                            cmd.arg("--dev-mode");
                        }
                        cmd.arg(&path_done);
                        let _ = cmd.spawn();
                    }
                }
            });
            return;
        }

        if !cfg.allow_downloads {
            download.cancel();
            log.push("SECURITY", format!("Descarga cancelada: {uri_str}"));
            alert_ref.set_text("Descarga bloqueada");
            alert_ref.show();
            return;
        }

        let filename = uri_str
            .rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("archivo_descargado")
            .split('?')
            .next()
            .unwrap_or("archivo_descargado")
            .to_string();

        let target_dir = if cfg.use_temp_down_upload_dir {
            std::env::temp_dir().join("seb-linux-downloads")
        } else {
            PathBuf::from(&cfg.download_directory)
        };
        let _ = std::fs::create_dir_all(&target_dir);

        let dest_path = if cfg.allow_custom_down_upload_location {
            let chooser = gtk::FileChooserDialog::with_buttons(
                Some("Guardar descarga"),
                Some(&win_ref),
                gtk::FileChooserAction::Save,
                &[
                    ("Cancelar", gtk::ResponseType::Cancel),
                    ("Guardar", gtk::ResponseType::Accept),
                ],
            );
            chooser.set_current_name(&filename);
            let _ = chooser.set_current_folder(&target_dir);
            let res = chooser.run();
            let chosen = chooser.filename();
            chooser.close();
            if res != gtk::ResponseType::Accept {
                download.cancel();
                return;
            }
            chosen.unwrap_or_else(|| target_dir.join(&filename))
        } else {
            target_dir.join(&filename)
        };

        let dest_uri = format!("file://{}", dest_path.display());
        download.set_destination(&dest_uri);
        log.push("INFO", format!("Descargando {} -> {}", filename, dest_path.display()));

        let trk = tracker_ref.clone();
        let fname = filename.clone();
        download.connect_finished(move |_| {
            trk.record(format!("✓ {fname}"));
        });

        let trk_err = tracker_ref.clone();
        let fname_err = filename;
        download.connect_failed(move |_, err| {
            trk_err.record(format!("✗ {fname_err} ({err})"));
        });
    });
}

fn wire_url_and_title_policy(
    window: &gtk::Window,
    webview: &WebView,
    url_entry: &gtk::Entry,
    policy: WindowUrlPolicy,
    suffix: &str,
    registry: &BrowserWindowRegistry,
) {
    let entry_ref = url_entry.clone();
    let win_uri = window.clone();
    let reg_uri = registry.clone();
    let suf_uri = suffix.to_string();
    webview.connect_uri_notify(move |wv| {
        if let Some(uri) = wv.uri() {
            let u = uri.as_str();
            entry_ref.set_text(u);
            if matches!(policy, WindowUrlPolicy::Always | WindowUrlPolicy::BeforeTitle) {
                let t = format_window_title(u, &suf_uri);
                win_uri.set_title(&t);
                reg_uri.update_title(&win_uri, &t);
            }
        }
    });

    let win_t = window.clone();
    let reg_t = registry.clone();
    let suf_t = suffix.to_string();
    webview.connect_title_notify(move |wv| {
        if policy != WindowUrlPolicy::Always {
            if let Some(title) = wv.title() {
                if !title.is_empty() {
                    let t = format_window_title(title.as_str(), &suf_t);
                    win_t.set_title(&t);
                    reg_t.update_title(&win_t, &t);
                }
            }
        }
    });
}

fn format_window_title(base: &str, suffix: &str) -> String {
    let suf = suffix.trim();
    if suf.is_empty() {
        base.to_string()
    } else {
        format!("{base} — {suf}")
    }
}

fn apply_proxy_settings(web_context: &WebContext, config: &SebConfig, log: &SessionLog) {
    if config.proxy.policy != 1 {
        return;
    }
    let Some(data_mgr) = web_context.website_data_manager() else {
        return;
    };

    let default_uri = if config.proxy.socks_enable && !config.proxy.socks_host.is_empty() {
        Some(format!(
            "socks5://{}:{}",
            config.proxy.socks_host, config.proxy.socks_port
        ))
    } else if config.proxy.https_enable && !config.proxy.https_host.is_empty() {
        Some(format!(
            "http://{}:{}",
            config.proxy.https_host, config.proxy.https_port
        ))
    } else if config.proxy.http_enable && !config.proxy.http_host.is_empty() {
        Some(format!(
            "http://{}:{}",
            config.proxy.http_host, config.proxy.http_port
        ))
    } else {
        None
    };

    if let Some(uri) = default_uri {
        let bypass_refs: Vec<&str> = config.proxy.bypass_list.iter().map(|s| s.as_str()).collect();
        let mut settings = NetworkProxySettings::new(Some(&uri), &bypass_refs);
        if config.proxy.http_enable && !config.proxy.http_host.is_empty() {
            settings.add_proxy_for_scheme(
                "http",
                &format!("http://{}:{}", config.proxy.http_host, config.proxy.http_port),
            );
        }
        if config.proxy.https_enable && !config.proxy.https_host.is_empty() {
            settings.add_proxy_for_scheme(
                "https",
                &format!("http://{}:{}", config.proxy.https_host, config.proxy.https_port),
            );
        }
        data_mgr.set_network_proxy_settings(NetworkProxyMode::Custom, Some(&mut settings));
        log.push("NET", format!("Proxy personalizado activo: {uri}"));
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_secondary_browser_window(
    parent: &gtk::Window,
    web_context: &WebContext,
    config: &SebConfig,
    url_filter: Rc<UrlFilterEngine>,
    app_stack: &gtk::Box,
    win_registry: &BrowserWindowRegistry,
    uri: &str,
    dev_mode: bool,
    log: SessionLog,
) {
    let add_cfg = &config.additional_window;
    let win = gtk::Window::new(gtk::WindowType::Toplevel);
    let host = format_host(uri);
    let init_title = format_window_title(&host, &config.window_title_suffix);
    win.set_title(&init_title);
    win.set_transient_for(Some(parent));
    win.style_context().add_class("seb-window");

    apply_window_geometry(&win, add_cfg, false, false, dev_mode);

    let wv = create_configured_webview(web_context, config, dev_mode);
    let (findbar, find_entry) = build_findbar(&wv);
    let url_e = gtk::Entry::new();
    url_e.style_context().add_class("seb-url-bar");
    url_e.set_editable(add_cfg.allow_address_bar);
    url_e.set_text(uri);

    let dl_dummy = icon_button("folder-download-symbolic", "Descargas");
    dl_dummy.set_no_show_all(true);

    let vbox = gtk::Box::new(gtk::Orientation::Vertical, 0);

    if config.enable_browser_toolbar {
        let top = build_browser_toolbar(
            &win,
            &wv,
            config,
            add_cfg,
            false,
            &url_e,
            &dl_dummy,
            &findbar,
            &find_entry,
            Rc::clone(&url_filter),
            dev_mode,
        );
        vbox.pack_start(&top, false, false, 0);
    }

    let progress = gtk::ProgressBar::new();
    progress.style_context().add_class("seb-progress");
    progress.set_fraction(0.0);
    {
        let pb = progress.clone();
        wv.connect_estimated_load_progress_notify(move |v| {
            let p = v.estimated_load_progress();
            pb.set_fraction(if p >= 1.0 || p <= 0.0 { 0.0 } else { p });
        });
    }
    vbox.pack_start(&progress, false, false, 0);
    vbox.pack_start(&wv, true, true, 0);
    vbox.pack_start(&findbar, false, false, 0);
    win.add(&vbox);

    win_registry.register(init_title, win.clone());
    wire_url_and_title_policy(
        &win,
        &wv,
        &url_e,
        add_cfg.url_policy,
        &config.window_title_suffix,
        win_registry,
    );
    wire_media_and_uploads(&wv, &win, config, &log);

    {
        let f = Rc::clone(&url_filter);
        let l = log.clone();
        let show_err_url = add_cfg.url_policy.can_show_on_error();
        wv.connect_decide_policy(move |view, decision, dt| {
            if dt == PolicyDecisionType::NavigationAction
                || dt == PolicyDecisionType::NewWindowAction
            {
                if let Ok(nav) = decision.clone().downcast::<NavigationPolicyDecision>() {
                    if let Some(act) = nav.navigation_action() {
                        if let Some(req) = act.request() {
                            if let Some(u) = req.uri() {
                                if !f.is_allowed(u.as_str()) {
                                    l.push(
                                        "FILTER",
                                        format!("Bloqueada en ventana adicional: {}", u.as_str()),
                                    );
                                    decision.ignore();
                                    if dt == PolicyDecisionType::NavigationAction {
                                        let html =
                                            render_blocked_page_html(u.as_str(), show_err_url);
                                        view.load_html(&html, Some("about:blank"));
                                    }
                                    return true;
                                }
                            }
                        }
                    }
                }
            }
            false
        });
    }

    wire_keyboard_lockdown(
        &win,
        config,
        add_cfg,
        Some(wv.clone()),
        None,
        dev_mode,
        Some((findbar.clone(), find_entry)),
    );

    // Botón de la ventana adicional en la barra inferior de SEB.
    let task_btn = app_taskbar_button("window-new-symbolic", &host, false);
    {
        let w_focus = win.clone();
        task_btn.connect_clicked(move |_| w_focus.present());
    }
    app_stack.pack_start(&task_btn, false, false, 0);
    task_btn.show_all();

    {
        let stack_rm = app_stack.clone();
        let btn_rm = task_btn.clone();
        let reg_rm = win_registry.clone();
        win.connect_destroy(move |w| {
            stack_rm.remove(&btn_rm);
            reg_rm.unregister(w);
        });
    }

    wv.load_uri(uri);
    win.show_all();
    findbar.hide();
    dl_dummy.hide();
}

#[allow(clippy::too_many_arguments)]
fn wire_keyboard_lockdown(
    window: &gtk::Window,
    config: &SebConfig,
    win_cfg: &BrowserWindowSettings,
    webview: Option<WebView>,
    action_center: Option<gtk::Revealer>,
    dev_mode: bool,
    find_widgets: Option<(gtk::Box, gtk::Entry)>,
) {
    let hk: HookedKeys = config.hooked_keys.clone();
    let allow_nav = win_cfg.allow_navigation;
    let allow_reload = win_cfg.allow_reload;
    let show_reload_warning = win_cfg.show_reload_warning;
    let allow_devtools = config.allow_developer_console;
    let allow_find = config.allow_find;
    let allow_print = config.allow_print;
    let block_clipboard = config.clipboard_policy == 1 && !dev_mode;
    let win_ref = window.clone();

    window.connect_key_press_event(move |_, event| {
        let key = event.keyval();
        let state = event.state();
        let ctrl = state.contains(gdk::ModifierType::CONTROL_MASK);
        let alt = state.contains(gdk::ModifierType::MOD1_MASK);
        let shift = state.contains(gdk::ModifierType::SHIFT_MASK);

        // Ctrl+Shift+M -> Alternar Action Center (si está habilitado)
        if ctrl
            && shift
            && matches!(key, gdk::keys::constants::m | gdk::keys::constants::M)
        {
            if let Some(ref rev) = action_center {
                rev.set_reveal_child(!rev.reveals_child());
                return glib::Propagation::Stop;
            }
        }

        // Ctrl+F -> Barra de búsqueda (si allowFind)
        if ctrl && matches!(key, gdk::keys::constants::f | gdk::keys::constants::F) {
            if allow_find {
                if let Some((ref fb, ref fe)) = find_widgets {
                    fb.show_all();
                    fe.grab_focus();
                }
            }
            return glib::Propagation::Stop;
        }

        // F5 -> Recargar página respetando enableF5, allowReload y showReloadWarning
        if key == gdk::keys::constants::F5 {
            if hk.enable_f5 && allow_reload {
                if let Some(ref wv) = webview {
                    request_page_reload(&win_ref, wv, allow_reload, show_reload_warning);
                }
            }
            return glib::Propagation::Stop;
        }

        if key == gdk::keys::constants::Escape {
            if let Some(ref rev) = action_center {
                if rev.reveals_child() {
                    rev.set_reveal_child(false);
                    return glib::Propagation::Stop;
                }
            }
            if let Some((ref fb, _)) = find_widgets {
                if fb.is_visible() {
                    fb.hide();
                    return glib::Propagation::Stop;
                }
            }
            if !hk.enable_esc || (alt && !hk.enable_alt_esc) || (ctrl && !hk.enable_ctrl_esc) {
                return glib::Propagation::Stop;
            }
        }

        // Hooked Keys: F1-F12, PrintScreen, Super
        let blocked_fn = match key {
            gdk::keys::constants::F1 => !hk.enable_f1,
            gdk::keys::constants::F2 => !hk.enable_f2,
            gdk::keys::constants::F3 => !hk.enable_f3,
            gdk::keys::constants::F4 => !hk.enable_f4 && !alt,
            gdk::keys::constants::F6 => !hk.enable_f6,
            gdk::keys::constants::F7 => !hk.enable_f7,
            gdk::keys::constants::F8 => !hk.enable_f8,
            gdk::keys::constants::F9 => !hk.enable_f9,
            gdk::keys::constants::F10 => !hk.enable_f10,
            gdk::keys::constants::F11 => !hk.enable_f11 && !dev_mode,
            gdk::keys::constants::F12 => !hk.enable_f12 && !allow_devtools,
            gdk::keys::constants::Print => !hk.enable_print_screen,
            gdk::keys::constants::Super_L | gdk::keys::constants::Super_R => !hk.enable_start_menu,
            _ => false,
        };
        if blocked_fn {
            return glib::Propagation::Stop;
        }

        if alt && key == gdk::keys::constants::Tab && !hk.enable_alt_tab {
            return glib::Propagation::Stop;
        }
        if alt && key == gdk::keys::constants::F4 && !dev_mode && !hk.enable_alt_f4 {
            return glib::Propagation::Stop;
        }
        if ctrl && shift && !allow_devtools {
            if matches!(
                key,
                gdk::keys::constants::I
                    | gdk::keys::constants::i
                    | gdk::keys::constants::J
                    | gdk::keys::constants::j
                    | gdk::keys::constants::C
                    | gdk::keys::constants::c
            ) {
                return glib::Propagation::Stop;
            }
        }
        if ctrl {
            if !allow_print && matches!(key, gdk::keys::constants::p | gdk::keys::constants::P) {
                return glib::Propagation::Stop;
            }
            if matches!(
                key,
                gdk::keys::constants::u
                    | gdk::keys::constants::U
                    | gdk::keys::constants::s
                    | gdk::keys::constants::S
                    | gdk::keys::constants::o
                    | gdk::keys::constants::O
                    | gdk::keys::constants::n
                    | gdk::keys::constants::N
                    | gdk::keys::constants::t
                    | gdk::keys::constants::T
                    | gdk::keys::constants::w
                    | gdk::keys::constants::W
            ) {
                return glib::Propagation::Stop;
            }
            if block_clipboard
                && matches!(
                    key,
                    gdk::keys::constants::c
                        | gdk::keys::constants::C
                        | gdk::keys::constants::v
                        | gdk::keys::constants::V
                        | gdk::keys::constants::x
                        | gdk::keys::constants::X
                )
            {
                clear_clipboard();
                return glib::Propagation::Stop;
            }
        }
        if alt
            && !allow_nav
            && matches!(key, gdk::keys::constants::Left | gdk::keys::constants::Right)
        {
            return glib::Propagation::Stop;
        }

        glib::Propagation::Proceed
    });
}

/// Barra superior del navegador fiel a `BrowserWindow.xaml` + `BrowserWindow.xaml.cs`:
/// muestra estrictamente los botones permitidos por la configuración de ventana del `.seb`.
#[allow(clippy::too_many_arguments)]
fn build_browser_toolbar(
    window: &gtk::Window,
    webview: &WebView,
    config: &SebConfig,
    win_cfg: &BrowserWindowSettings,
    is_main_window: bool,
    url_entry: &gtk::Entry,
    downloads_btn: &gtk::Button,
    findbar: &gtk::Box,
    find_entry: &gtk::Entry,
    url_filter: Rc<UrlFilterEngine>,
    dev_mode: bool,
) -> gtk::Box {
    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    toolbar.style_context().add_class("seb-browser-toolbar");

    // 1. Botón Inicio (solo ventana principal y si `restartExamUseStartURL` o `restartExamURL`)
    if is_main_window && config.show_home_button() {
        let home_btn = icon_button("go-home-symbolic", "Volver a la página de inicio");
        let target_url = if config.restart_exam_use_start_url {
            config.start_url.clone()
        } else {
            config
                .restart_exam_url
                .clone()
                .unwrap_or_else(|| config.start_url.clone())
        };
        let wv = webview.clone();
        let win_ref = window.clone();
        let cfg_home = config.clone();
        home_btn.connect_clicked(move |_| {
            let ok = if cfg_home.restart_exam_password_protected
                && cfg_home.hashed_quit_password.is_some()
            {
                prompt_quit(&win_ref, &cfg_home, dev_mode)
            } else {
                let title = if cfg_home.restart_exam_text.trim().is_empty() {
                    "Volver al inicio"
                } else {
                    cfg_home.restart_exam_text.trim()
                };
                let dlg = gtk::MessageDialog::new(
                    Some(&win_ref),
                    gtk::DialogFlags::MODAL,
                    gtk::MessageType::Question,
                    gtk::ButtonsType::YesNo,
                    "¿Deseas volver a la página de inicio del examen?",
                );
                dlg.set_title(title);
                let r = dlg.run();
                dlg.close();
                r == gtk::ResponseType::Yes
            };
            if ok {
                wv.load_uri(&target_url);
            }
        });
        toolbar.pack_start(&home_btn, false, false, 0);
    }

    // 2. Atrás y Adelante (solo si `win_cfg.allow_navigation`, con estado dinámico)
    if win_cfg.allow_navigation {
        let back_btn = icon_button("go-previous-symbolic", "Atrás");
        let fwd_btn = icon_button("go-next-symbolic", "Adelante");
        back_btn.set_sensitive(false);
        fwd_btn.set_sensitive(false);

        {
            let wv_back = webview.clone();
            back_btn.connect_clicked(move |_| {
                if wv_back.can_go_back() {
                    wv_back.go_back();
                }
            });
        }
        {
            let wv_fwd = webview.clone();
            fwd_btn.connect_clicked(move |_| {
                if wv_fwd.can_go_forward() {
                    wv_fwd.go_forward();
                }
            });
        }
        {
            let b = back_btn.clone();
            let f = fwd_btn.clone();
            webview.connect_load_changed(move |wv, _| {
                b.set_sensitive(wv.can_go_back());
                f.set_sensitive(wv.can_go_forward());
            });
        }

        toolbar.pack_start(&back_btn, false, false, 0);
        toolbar.pack_start(&fwd_btn, false, false, 0);
    }

    // 3. Recargar (visible solo si `showReloadButton`; activo solo si `win_cfg.allow_reload`)
    if config.show_reload_button {
        let reload_btn = icon_button("view-refresh-symbolic", "Recargar página");
        reload_btn.set_sensitive(win_cfg.allow_reload);
        let wv_reload = webview.clone();
        let win_ref = window.clone();
        let allow_r = win_cfg.allow_reload;
        let warn_r = win_cfg.show_reload_warning;
        reload_btn.connect_clicked(move |_| {
            request_page_reload(&win_ref, &wv_reload, allow_r, warn_r);
        });
        toolbar.pack_start(&reload_btn, false, false, 0);
    }

    // 4. Barra de direcciones (visible SOLO si `win_cfg.allow_address_bar`, igual que `BrowserWindow.xaml.cs:527`)
    if win_cfg.allow_address_bar {
        let wv_go = webview.clone();
        let filter_ref = Rc::clone(&url_filter);
        url_entry.connect_activate(move |entry| {
            let raw = entry.text().to_string();
            let target = if raw.starts_with("http://") || raw.starts_with("https://") {
                raw
            } else {
                format!("https://{raw}")
            };
            if filter_ref.is_allowed(&target) {
                wv_go.load_uri(&target);
            }
        });
        toolbar.pack_start(url_entry, true, true, 6);
    } else {
        // Espaciador flexible vacío para alinear menú y descargas a la derecha.
        let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        toolbar.pack_start(&spacer, true, true, 0);
    }

    // 5. Botón de Descargas (oculto hasta que ocurra una descarga permitida)
    toolbar.pack_start(downloads_btn, false, false, 0);

    // 6. Botón Menú (≡) fiel a `BrowserWindow.xaml` (solo si Zoom, Buscar o DevTools están permitidos)
    if config.enable_zoom_page || config.allow_find || config.allow_developer_console {
        let menu_btn = icon_button("open-menu-symbolic", "Menú del navegador");
        let wv_menu = webview.clone();
        let fb_menu = findbar.clone();
        let fe_menu = find_entry.clone();
        let allow_zoom = config.enable_zoom_page;
        let allow_find = config.allow_find;
        let allow_dev = config.allow_developer_console;

        menu_btn.connect_clicked(move |btn| {
            let pop = gtk::Popover::new(Some(btn));
            pop.set_position(gtk::PositionType::Bottom);

            let bx = gtk::Box::new(gtk::Orientation::Vertical, 6);
            bx.set_margin_top(10);
            bx.set_margin_bottom(10);
            bx.set_margin_start(12);
            bx.set_margin_end(12);
            bx.set_size_request(240, -1);

            if allow_zoom {
                let zrow = gtk::Box::new(gtk::Orientation::Horizontal, 4);
                let zlbl = gtk::Label::new(Some("Zoom:"));
                zlbl.set_xalign(0.0);
                let z_out = icon_button("zoom-out-symbolic", "Alejar");
                let cur_pct = format!("{:.0}%", wv_menu.zoom_level() * 100.0);
                let z_reset = gtk::Button::with_label(&cur_pct);
                z_reset.style_context().add_class("seb-sys-btn");
                let z_in = icon_button("zoom-in-symbolic", "Acercar");

                {
                    let wv = wv_menu.clone();
                    let zr = z_reset.clone();
                    z_out.connect_clicked(move |_| {
                        let next = (wv.zoom_level() - 0.1).clamp(0.5, 2.5);
                        wv.set_zoom_level(next);
                        zr.set_label(&format!("{:.0}%", next * 100.0));
                    });
                }
                {
                    let wv = wv_menu.clone();
                    let zr = z_reset.clone();
                    z_reset.connect_clicked(move |_| {
                        wv.set_zoom_level(1.0);
                        zr.set_label("100%");
                    });
                }
                {
                    let wv = wv_menu.clone();
                    let zr = z_reset.clone();
                    z_in.connect_clicked(move |_| {
                        let next = (wv.zoom_level() + 0.1).clamp(0.5, 2.5);
                        wv.set_zoom_level(next);
                        zr.set_label(&format!("{:.0}%", next * 100.0));
                    });
                }

                zrow.pack_start(&zlbl, true, true, 0);
                zrow.pack_start(&z_out, false, false, 0);
                zrow.pack_start(&z_reset, false, false, 0);
                zrow.pack_start(&z_in, false, false, 0);
                bx.pack_start(&zrow, false, false, 0);
            }

            if allow_find {
                let find_item = gtk::Button::with_label("Buscar en la página (Ctrl+F)");
                find_item.style_context().add_class("seb-sys-btn");
                let fb = fb_menu.clone();
                let fe = fe_menu.clone();
                let p = pop.clone();
                find_item.connect_clicked(move |_| {
                    p.popdown();
                    fb.show_all();
                    fe.grab_focus();
                });
                bx.pack_start(&find_item, false, false, 0);
            }

            if allow_dev {
                let dev_item = gtk::Button::with_label("Consola de desarrollador");
                dev_item.style_context().add_class("seb-sys-btn");
                let wv = wv_menu.clone();
                let p = pop.clone();
                dev_item.connect_clicked(move |_| {
                    p.popdown();
                    if let Some(insp) = wv.inspector() {
                        insp.show();
                    }
                });
                bx.pack_start(&dev_item, false, false, 0);
            }

            pop.add(&bx);
            pop.show_all();
            pop.popup();
        });
        toolbar.pack_start(&menu_btn, false, false, 0);
    }

    toolbar
}

fn request_page_reload(
    window: &gtk::Window,
    webview: &WebView,
    allow_reload: bool,
    show_warning: bool,
) {
    if !allow_reload {
        return;
    }
    if show_warning {
        let dlg = gtk::MessageDialog::new(
            Some(window),
            gtk::DialogFlags::MODAL,
            gtk::MessageType::Question,
            gtk::ButtonsType::YesNo,
            "¿Estás seguro de que deseas recargar la página actual?\nPodrías perder cambios no guardados.",
        );
        dlg.set_title("Recargar página");
        let resp = dlg.run();
        dlg.close();
        if resp != gtk::ResponseType::Yes {
            return;
        }
    }
    webview.reload();
}

fn build_findbar(webview: &WebView) -> (gtk::Box, gtk::Entry) {
    let findbar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    findbar.style_context().add_class("seb-findbar");
    findbar.set_no_show_all(true);

    let entry = gtk::Entry::new();
    entry.set_placeholder_text(Some("Buscar en la página..."));
    entry.set_width_chars(24);

    let prev_btn = icon_button("go-up-symbolic", "Anterior");
    let next_btn = icon_button("go-down-symbolic", "Siguiente");
    let case_chk = gtk::CheckButton::with_label("Mayús./Minús.");
    let close_btn = icon_button("window-close-symbolic", "Cerrar búsqueda");

    {
        let wv = webview.clone();
        let chk = case_chk.clone();
        entry.connect_changed(move |e| {
            let txt = e.text();
            if let Some(fc) = wv.find_controller() {
                if txt.is_empty() {
                    fc.search_finish();
                } else {
                    let flags = if chk.is_active() { 0 } else { 1 };
                    fc.search(txt.as_str(), flags, 200);
                }
            }
        });
    }
    {
        let wv = webview.clone();
        let ent = entry.clone();
        case_chk.connect_toggled(move |chk| {
            let txt = ent.text();
            if !txt.is_empty() {
                if let Some(fc) = wv.find_controller() {
                    let flags = if chk.is_active() { 0 } else { 1 };
                    fc.search(txt.as_str(), flags, 200);
                }
            }
        });
    }
    {
        let wv = webview.clone();
        entry.connect_activate(move |_| {
            if let Some(fc) = wv.find_controller() {
                fc.search_next();
            }
        });
    }
    {
        let wv = webview.clone();
        prev_btn.connect_clicked(move |_| {
            if let Some(fc) = wv.find_controller() {
                fc.search_previous();
            }
        });
    }
    {
        let wv = webview.clone();
        next_btn.connect_clicked(move |_| {
            if let Some(fc) = wv.find_controller() {
                fc.search_next();
            }
        });
    }
    {
        let fb = findbar.clone();
        let wv = webview.clone();
        close_btn.connect_clicked(move |_| {
            if let Some(fc) = wv.find_controller() {
                fc.search_finish();
            }
            fb.hide();
        });
    }

    findbar.pack_start(&entry, false, false, 0);
    findbar.pack_start(&prev_btn, false, false, 0);
    findbar.pack_start(&next_btn, false, false, 0);
    findbar.pack_start(&case_chk, false, false, 6);
    findbar.pack_end(&close_btn, false, false, 0);

    (findbar, entry)
}

fn render_blocked_page_html(uri: &str, show_url: bool) -> String {
    let escaped = uri
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let detail = if show_url {
        format!("<p style=\"color:#4b5563;font-size:13px;word-break:break-all\">{escaped}</p>")
    } else {
        String::new()
    };
    format!(
        r#"<!DOCTYPE html>
<html style="height:100%;width:100%">
<head><meta charset="utf-8"><title>Página bloqueada — Safe Exam Browser</title></head>
<body style="background:#e5e7eb;display:flex;align-items:center;justify-content:center;font-family:sans-serif;height:100%;margin:0">
  <div style="background:#fff;border:1px solid #d1d5db;border-radius:8px;padding:28px 36px;max-width:520px;text-align:center;box-shadow:0 4px 16px rgba(0,0,0,0.08)">
    <h2 style="margin:0 0 10px 0;color:#b91c1c">Acceso bloqueado</h2>
    <p style="color:#1f2937;margin:0 0 12px 0">Esta dirección no está permitida por el filtro de URL del examen.</p>
    {detail}
    <button onclick="window.history.back()" style="margin-top:12px;padding:8px 18px;border:1px solid #9ca3af;border-radius:4px;background:#f3f4f6;cursor:pointer;font-size:14px">&#x2190; Volver</button>
  </div>
</body>
</html>"#
    )
}

fn confirm_simple_quit(parent: &gtk::Window) -> bool {
    let dialog = gtk::MessageDialog::new(
        Some(parent),
        gtk::DialogFlags::MODAL,
        gtk::MessageType::Question,
        gtk::ButtonsType::YesNo,
        "¿Seguro que deseas salir de la sesión de examen?",
    );
    dialog.set_title("Confirmar salida");
    let resp = dialog.run();
    dialog.close();
    resp == gtk::ResponseType::Yes
}

fn prompt_quit(parent: &gtk::Window, config: &SebConfig, dev_mode: bool) -> bool {
    if config.hashed_quit_password.is_none() {
        return confirm_simple_quit(parent);
    }

    let dialog = gtk::Dialog::with_buttons(
        Some("Contraseña de salida"),
        Some(parent),
        gtk::DialogFlags::MODAL,
        &[
            ("Cancelar", gtk::ResponseType::Cancel),
            ("Salir", gtk::ResponseType::Accept),
        ],
    );

    let area = dialog.content_area();
    area.set_margin_top(12);
    area.set_margin_bottom(12);
    area.set_margin_start(16);
    area.set_margin_end(16);
    area.set_spacing(8);

    let prompt = gtk::Label::new(Some(if dev_mode {
        "Ingresa la contraseña de salida configurada en el archivo .seb:"
    } else {
        "Se requiere contraseña para finalizar la sesión:"
    }));
    let entry = gtk::Entry::new();
    entry.set_visibility(false);
    entry.set_activates_default(true);

    area.pack_start(&prompt, false, false, 0);
    area.pack_start(&entry, false, false, 0);
    dialog.set_default_response(gtk::ResponseType::Accept);
    dialog.show_all();

    let response = dialog.run();
    let entered = entry.text().to_string();
    dialog.close();

    if response == gtk::ResponseType::Accept {
        if config.verify_quit_password(&entered) {
            return true;
        }
        let err = gtk::MessageDialog::new(
            Some(parent),
            gtk::DialogFlags::MODAL,
            gtk::MessageType::Error,
            gtk::ButtonsType::Ok,
            "Contraseña incorrecta.",
        );
        err.run();
        err.close();
    }
    false
}

fn format_host(raw: &str) -> String {
    Url::parse(raw)
        .ok()
        .and_then(|u| {
            u.host_str().map(|h| match u.port() {
                Some(p) => format!("{h}:{p}"),
                None => h.to_string(),
            })
        })
        .unwrap_or_else(|| raw.to_string())
}

fn extract_host(raw: &str) -> Option<String> {
    Url::parse(raw)
        .ok()
        .and_then(|u| u.host_str().map(|s| s.to_ascii_lowercase()))
}
