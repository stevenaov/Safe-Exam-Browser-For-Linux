use crate::log_window::{show_log_window, SessionLog};
use chrono::Local;
use gtk::glib;
use gtk::prelude::*;
use seb_config::{ProcessRule, SebConfig};
use seb_security::{
    connect_wifi_network, detect_current_keyboard_code, get_audio_state, list_keyboard_layouts,
    list_wifi_networks, read_battery_info, read_network_summary, set_audio_volume,
    switch_keyboard_layout, toggle_audio_mute, AppLauncher, SecurityReport,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use tracing::{info, warn};

/// Registro de ventanas abiertas del navegador para el selector en Taskbar / ActionCenter.
#[derive(Clone)]
pub struct BrowserWindowRegistry {
    windows: Rc<RefCell<Vec<(String, gtk::Window)>>>,
}

impl BrowserWindowRegistry {
    pub fn new(main_title: &str, main_win: &gtk::Window) -> Self {
        Self {
            windows: Rc::new(RefCell::new(vec![(
                main_title.to_string(),
                main_win.clone(),
            )])),
        }
    }

    pub fn register(&self, title: String, win: gtk::Window) {
        self.windows.borrow_mut().push((title, win));
    }

    pub fn unregister(&self, win: &gtk::Window) {
        self.windows.borrow_mut().retain(|(_, w)| w != win);
    }

    pub fn update_title(&self, win: &gtk::Window, title: &str) {
        for (t, w) in self.windows.borrow_mut().iter_mut() {
            if w == win {
                *t = title.to_string();
                break;
            }
        }
    }

    pub fn list(&self) -> Vec<(String, gtk::Window)> {
        self.windows.borrow().clone()
    }
}

pub fn icon_button(icon_name: &str, tooltip: &str) -> gtk::Button {
    let btn = gtk::Button::new();
    btn.style_context().add_class("seb-sys-btn");
    btn.set_image(Some(&gtk::Image::from_icon_name(
        Some(icon_name),
        gtk::IconSize::Menu,
    )));
    btn.set_tooltip_text(Some(tooltip));
    btn
}

pub fn app_taskbar_button(icon_name: &str, title: &str, active: bool) -> gtk::Button {
    let btn = gtk::Button::new();
    btn.style_context().add_class("seb-app-btn");
    if active {
        btn.style_context().add_class("seb-app-btn-active");
    }
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let img = gtk::Image::from_icon_name(Some(icon_name), gtk::IconSize::Menu);
    let lbl = gtk::Label::new(Some(title));
    content.pack_start(&img, false, false, 0);
    content.pack_start(&lbl, false, false, 0);
    btn.add(&content);
    btn
}

pub fn pick_app_icon(rule: &ProcessRule) -> &'static str {
    let lower = format!("{} {}", rule.executable, rule.title).to_ascii_lowercase();
    if lower.contains("zoom") || lower.contains("meet") || lower.contains("teams") {
        "camera-web-symbolic"
    } else if lower.contains("calc") {
        "accessories-calculator-symbolic"
    } else if lower.contains("code") || lower.contains("term") {
        "utilities-terminal-symbolic"
    } else if lower.contains("office") || lower.contains("doc") {
        "x-office-document-symbolic"
    } else {
        "application-x-executable-symbolic"
    }
}

/// Construye el panel lateral deslizante **Action Center** (`showSideMenu`),
/// fiel a `SafeExamBrowser.UserInterface.Desktop/Windows/ActionCenter.xaml`.
#[allow(clippy::too_many_arguments)]
pub fn build_action_center(
    window: &gtk::Window,
    config: &SebConfig,
    report: &SecurityReport,
    dev_mode: bool,
    allow_close: Rc<Cell<bool>>,
    app_launcher: Rc<AppLauncher>,
    win_registry: BrowserWindowRegistry,
    alert_label: &gtk::Label,
    log: SessionLog,
    on_quit: Rc<dyn Fn()>,
) -> gtk::Revealer {
    let revealer = gtk::Revealer::new();
    revealer.set_transition_type(gtk::RevealerTransitionType::SlideRight);
    revealer.set_transition_duration(220);
    revealer.set_reveal_child(false);
    revealer.set_halign(gtk::Align::Start);
    revealer.set_valign(gtk::Align::Fill);

    let panel = gtk::Box::new(gtk::Orientation::Vertical, 8);
    panel.style_context().add_class("seb-action-center");
    panel.set_size_request(300, -1);

    // Cabecera
    let hdr = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let hdr_lbl = gtk::Label::new(Some("Centro de acciones SEB"));
    hdr_lbl.style_context().add_class("seb-ac-title");
    hdr_lbl.set_xalign(0.0);
    let close_btn = icon_button("window-close-symbolic", "Cerrar panel");
    {
        let rev = revealer.clone();
        close_btn.connect_clicked(move |_| rev.set_reveal_child(false));
    }
    hdr.pack_start(&hdr_lbl, true, true, 0);
    hdr.pack_end(&close_btn, false, false, 0);
    panel.pack_start(&hdr, false, false, 4);
    panel.pack_start(&gtk::Separator::new(gtk::Orientation::Horizontal), false, false, 0);

    // Sección Aplicaciones
    let apps_scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    apps_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    let apps_box = gtk::Box::new(gtk::Orientation::Vertical, 6);

    if config.enable_seb_browser {
        let seb_btn = action_center_app_button("web-browser-symbolic", "Safe Exam Browser");
        let win_ref = window.clone();
        let rev_ref = revealer.clone();
        seb_btn.connect_clicked(move |_| {
            rev_ref.set_reveal_child(false);
            win_ref.present();
        });
        apps_box.pack_start(&seb_btn, false, false, 0);
    }

    for app in config
        .permitted_processes
        .iter()
        .filter(|p| p.active && p.icon_in_taskbar)
    {
        let btn = action_center_app_button(pick_app_icon(app), app.display_title());
        let rule_clone = app.clone();
        let launcher_ref = Rc::clone(&app_launcher);
        let alert_ref = alert_label.clone();
        let log_ref = log.clone();
        let rev_ref = revealer.clone();
        btn.connect_clicked(move |_| {
            rev_ref.set_reveal_child(false);
            match launcher_ref.launch(&rule_clone) {
                Ok(started) => {
                    info!("Aplicación permitida lanzada desde Action Center: {started}");
                    log_ref.push("APP", format!("Lanzada: {started}"));
                    alert_ref.hide();
                }
                Err(err) => {
                    warn!("{err}");
                    log_ref.push("WARN", &err);
                    alert_ref.set_text(&err);
                    alert_ref.show();
                }
            }
        });
        apps_box.pack_start(&btn, false, false, 0);
    }

    // Botón para ver ventanas abiertas del navegador
    if config.enable_seb_browser {
        let wins_btn = action_center_app_button("window-new-symbolic", "Ventanas abiertas");
        let reg = win_registry.clone();
        wins_btn.connect_clicked(move |btn| {
            show_browser_windows_popover(btn, &reg);
        });
        apps_box.pack_start(&wins_btn, false, false, 0);
    }

    apps_scroll.add(&apps_box);
    panel.pack_start(&apps_scroll, true, true, 4);
    panel.pack_start(&gtk::Separator::new(gtk::Orientation::Horizontal), false, false, 0);

    // Rejilla inferior de controles (fiel a `ActionCenter.xaml` ControlPanel)
    let grid = gtk::Grid::new();
    grid.set_row_spacing(6);
    grid.set_column_spacing(6);
    grid.set_column_homogeneous(true);

    let mut tiles: Vec<gtk::Widget> = Vec::new();

    // Acerca de (siempre disponible en Action Center, igual que `DataValues.cs:345`)
    {
        let about_btn = action_center_tile("dialog-information-symbolic", "Acerca de");
        let win_ref = window.clone();
        let cfg_clone = config.clone();
        let rep_clone = report.clone();
        let rev_ref = revealer.clone();
        about_btn.connect_clicked(move |_| {
            rev_ref.set_reveal_child(false);
            show_about_dialog(&win_ref, &cfg_clone, &rep_clone);
        });
        tiles.push(about_btn.upcast());
    }

    // Log (solo si `allowApplicationLog == true` o `--dev-mode`)
    if config.show_log_in_action_center() || dev_mode {
        let log_btn = action_center_tile("utilities-terminal-symbolic", "Registro");
        let win_ref = window.clone();
        let log_ref = log.clone();
        let rev_ref = revealer.clone();
        log_btn.connect_clicked(move |_| {
            rev_ref.set_reveal_child(false);
            show_log_window(&win_ref, &log_ref);
        });
        tiles.push(log_btn.upcast());
    }

    // Audio
    if config.audio.control_enabled {
        let audio_btn = action_center_tile("audio-volume-high-symbolic", "Audio");
        audio_btn.connect_clicked(move |btn| {
            show_audio_popover(btn, None);
        });
        tiles.push(audio_btn.upcast());
    }

    // Red / Wi-Fi
    if config.show_wlan_control {
        let net_btn = action_center_tile("network-wireless-signal-excellent-symbolic", "Red / Wi-Fi");
        let win_ref = window.clone();
        net_btn.connect_clicked(move |btn| {
            show_network_popover(btn, &win_ref);
        });
        tiles.push(net_btn.upcast());
    }

    // Teclado
    if config.show_input_language {
        let kb_btn = action_center_tile(
            "input-keyboard-symbolic",
            &detect_current_keyboard_code(),
        );
        kb_btn.connect_clicked(move |btn| {
            show_keyboard_popover(btn, None);
        });
        tiles.push(kb_btn.upcast());
    }

    // Reloj
    if config.show_time {
        let clk_lbl = gtk::Label::new(Some(&Local::now().format("%H:%M\n%d/%m").to_string()));
        clk_lbl.set_justify(gtk::Justification::Center);
        clk_lbl.style_context().add_class("seb-ac-clock");
        let clk_ref = clk_lbl.clone();
        glib::timeout_add_seconds_local(15, move || {
            clk_ref.set_text(&Local::now().format("%H:%M\n%d/%m").to_string());
            glib::ControlFlow::Continue
        });
        tiles.push(clk_lbl.upcast());
    }

    // Salir
    if config.allow_quit || dev_mode {
        let quit_btn = action_center_tile("system-shutdown-symbolic", "Salir");
        quit_btn.style_context().add_class("seb-quit-btn");
        let quit_cb = Rc::clone(&on_quit);
        let rev_ref = revealer.clone();
        let _ = allow_close;
        quit_btn.connect_clicked(move |_| {
            rev_ref.set_reveal_child(false);
            quit_cb();
        });
        tiles.push(quit_btn.upcast());
    }

    for (idx, widget) in tiles.into_iter().enumerate() {
        let col = (idx % 3) as i32;
        let row = (idx / 3) as i32;
        grid.attach(&widget, col, row, 1, 1);
    }

    panel.pack_end(&grid, false, false, 4);
    revealer.add(&panel);
    revealer
}

fn action_center_app_button(icon_name: &str, title: &str) -> gtk::Button {
    let btn = gtk::Button::new();
    btn.style_context().add_class("seb-ac-app-btn");
    let bx = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let img = gtk::Image::from_icon_name(Some(icon_name), gtk::IconSize::LargeToolbar);
    let lbl = gtk::Label::new(Some(title));
    lbl.set_xalign(0.0);
    bx.pack_start(&img, false, false, 0);
    bx.pack_start(&lbl, true, true, 0);
    btn.add(&bx);
    btn
}

fn action_center_tile(icon_name: &str, label: &str) -> gtk::Button {
    let btn = gtk::Button::new();
    btn.style_context().add_class("seb-ac-tile");
    let bx = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let img = gtk::Image::from_icon_name(Some(icon_name), gtk::IconSize::Button);
    let lbl = gtk::Label::new(Some(label));
    bx.pack_start(&img, false, false, 0);
    bx.pack_start(&lbl, false, false, 0);
    btn.add(&bx);
    btn
}

/// Construye la barra de tareas inferior fiel a `Taskbar.xaml` + `ShellOperation.cs`:
/// muestra **únicamente** los controles permitidos por el archivo `.seb`.
#[allow(clippy::too_many_arguments)]
pub fn build_taskbar(
    window: &gtk::Window,
    config: &SebConfig,
    report: &SecurityReport,
    dev_mode: bool,
    app_stack: &gtk::Box,
    alert_label: &gtk::Label,
    app_launcher: Rc<AppLauncher>,
    win_registry: BrowserWindowRegistry,
    action_center: Option<gtk::Revealer>,
    log: SessionLog,
    on_quit: Rc<dyn Fn()>,
) -> gtk::Box {
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    bar.style_context().add_class("seb-taskbar");
    let height = if config.touch_optimized {
        config.taskbar_height.max(52)
    } else {
        config.taskbar_height
    };
    bar.set_size_request(-1, height as i32);

    // === IZQUIERDA: Action Center (si showSideMenu), Navegador y Apps Permitidas ===
    if let Some(ref rev) = action_center {
        let menu_btn = icon_button("open-menu-symbolic", "Centro de acciones SEB (Ctrl+Shift+M)");
        let rev_ref = rev.clone();
        menu_btn.connect_clicked(move |_| {
            rev_ref.set_reveal_child(!rev_ref.reveals_child());
        });
        bar.pack_start(&menu_btn, false, false, 2);
    }

    if config.enable_seb_browser {
        let browser_btn = app_taskbar_button("web-browser-symbolic", "Safe Exam Browser", true);
        let reg = win_registry.clone();
        let win_ref = window.clone();
        browser_btn.connect_clicked(move |btn| {
            let list = reg.list();
            if list.len() > 1 {
                show_browser_windows_popover(btn, &reg);
            } else {
                win_ref.present();
            }
        });
        app_stack.pack_start(&browser_btn, false, false, 0);
    }

    for app in config
        .permitted_processes
        .iter()
        .filter(|p| p.active && p.icon_in_taskbar)
    {
        let icon = pick_app_icon(app);
        let btn = app_taskbar_button(icon, app.display_title(), false);
        let rule_clone = app.clone();
        let launcher_ref = Rc::clone(&app_launcher);
        let alert_ref = alert_label.clone();
        let log_ref = log.clone();
        btn.connect_clicked(move |_| match launcher_ref.launch(&rule_clone) {
            Ok(started) => {
                info!("Aplicación permitida lanzada: {started}");
                log_ref.push("APP", format!("Lanzada: {started}"));
                alert_ref.hide();
            }
            Err(err) => {
                warn!("{err}");
                log_ref.push("WARN", &err);
                alert_ref.set_text(&err);
                alert_ref.show();
            }
        });
        app_stack.pack_start(&btn, false, false, 0);
    }

    bar.pack_start(app_stack, false, false, 0);

    if dev_mode {
        let dev_badge = gtk::Label::new(Some("Dev"));
        dev_badge.style_context().add_class("seb-badge-dev");
        dev_badge.set_tooltip_text(Some("Ejecutando en modo desarrollo (--dev-mode)"));
        bar.pack_start(&dev_badge, false, false, 4);
    }
    bar.pack_start(alert_label, false, false, 6);

    // === DERECHA (orden exacto de Taskbar.xaml + ShellOperation.cs) ===

    // 1. Botón Salir (solo si allowQuit == true o dev_mode)
    if config.allow_quit || dev_mode {
        let quit_btn = gtk::Button::new();
        quit_btn.style_context().add_class("seb-quit-btn");
        quit_btn.set_image(Some(&gtk::Image::from_icon_name(
            Some("system-shutdown-symbolic"),
            gtk::IconSize::Button,
        )));
        quit_btn.set_tooltip_text(Some("Salir de Safe Exam Browser"));
        let quit_cb = Rc::clone(&on_quit);
        quit_btn.connect_clicked(move |_| quit_cb());
        bar.pack_end(&quit_btn, false, false, 0);
    }

    // 2. Reloj (solo si showTime == true)
    if config.show_time {
        let clock_label = gtk::Label::new(Some(&Local::now().format("%H:%M").to_string()));
        clock_label.style_context().add_class("seb-clock");
        clock_label.set_tooltip_text(Some(&Local::now().format("%d/%m/%Y %H:%M:%S").to_string()));
        let clock_ref = clock_label.clone();
        glib::timeout_add_seconds_local(1, move || {
            let now = Local::now();
            clock_ref.set_text(&now.format("%H:%M").to_string());
            clock_ref.set_tooltip_text(Some(&now.format("%d/%m/%Y %H:%M:%S").to_string()));
            glib::ControlFlow::Continue
        });
        bar.pack_end(&clock_label, false, false, 0);
    }

    // 3. Idioma / Distribución de teclado interactivo (solo si showInputLanguage == true)
    if config.show_input_language {
        let kb_btn = gtk::Button::with_label(&detect_current_keyboard_code());
        kb_btn.style_context().add_class("seb-sys-btn");
        kb_btn.set_tooltip_text(Some("Cambiar idioma / distribución de teclado"));
        let kb_btn_ref = kb_btn.clone();
        kb_btn.connect_clicked(move |btn| {
            show_keyboard_popover(btn, Some(kb_btn_ref.clone()));
        });
        bar.pack_end(&kb_btn, false, false, 2);
    }

    // 4. Control de Audio con popover de volumen 0–100% + Mute (solo si audioControlEnabled == true)
    if config.audio.control_enabled {
        let initial_audio = get_audio_state();
        let initial_icon = pick_audio_icon(initial_audio.muted, initial_audio.volume_percent);
        let audio_btn = icon_button(initial_icon, "Volumen y silencio");
        let audio_btn_ref = audio_btn.clone();
        audio_btn.connect_clicked(move |btn| {
            show_audio_popover(btn, Some(audio_btn_ref.clone()));
        });
        bar.pack_end(&audio_btn, false, false, 2);
    }

    // 5. Red / Wi-Fi interactivo con popover nmcli (solo si allowWlan == true)
    if config.show_wlan_control {
        let summary = read_network_summary();
        let net_btn = icon_button(pick_network_icon(&summary), &summary.description);
        let net_btn_poll = net_btn.clone();
        glib::timeout_add_seconds_local(15, move || {
            let s = read_network_summary();
            net_btn_poll.set_image(Some(&gtk::Image::from_icon_name(
                Some(pick_network_icon(&s)),
                gtk::IconSize::Menu,
            )));
            net_btn_poll.set_tooltip_text(Some(&s.description));
            glib::ControlFlow::Continue
        });
        let win_ref = window.clone();
        net_btn.connect_clicked(move |btn| {
            show_network_popover(btn, &win_ref);
        });
        bar.pack_end(&net_btn, false, false, 2);
    }

    // 6. Batería (solo si el equipo tiene batería física, con umbrales Low/Critical del .seb)
    if let Some(bat) = read_battery_info() {
        let bat_box = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let (icon_name, warn_class) = pick_battery_visual(
            bat.capacity,
            bat.charging,
            config.battery_threshold_low,
            config.battery_threshold_critical,
        );
        let bat_icon = gtk::Image::from_icon_name(Some(icon_name), gtk::IconSize::Menu);
        let bat_lbl = gtk::Label::new(Some(&format!("{}%", bat.capacity)));
        bat_lbl.style_context().add_class("seb-sys-text");
        if let Some(cls) = warn_class {
            bat_lbl.style_context().add_class(cls);
        }
        bat_box.pack_start(&bat_icon, false, false, 0);
        bat_box.pack_start(&bat_lbl, false, false, 0);
        bat_box.set_tooltip_text(Some(&format!("Batería: {}% ({})", bat.capacity, bat.status)));

        let icon_ref = bat_icon.clone();
        let lbl_ref = bat_lbl.clone();
        let box_ref = bat_box.clone();
        let low_th = config.battery_threshold_low;
        let crit_th = config.battery_threshold_critical;
        glib::timeout_add_seconds_local(30, move || {
            if let Some(info) = read_battery_info() {
                let (ic, wcls) = pick_battery_visual(info.capacity, info.charging, low_th, crit_th);
                icon_ref.set_from_icon_name(Some(ic), gtk::IconSize::Menu);
                lbl_ref.set_text(&format!("{}%", info.capacity));
                lbl_ref.style_context().remove_class("seb-bat-low");
                lbl_ref.style_context().remove_class("seb-bat-critical");
                if let Some(cls) = wcls {
                    lbl_ref.style_context().add_class(cls);
                }
                box_ref.set_tooltip_text(Some(&format!(
                    "Batería: {}% ({})",
                    info.capacity, info.status
                )));
            }
            glib::ControlFlow::Continue
        });
        bar.pack_end(&bat_box, false, false, 6);
    }

    // 7. Notificaciones (fiel a `ShellOperation.cs`):
    //    - LogWindow: SOLO si `allowApplicationLog && showApplicationLogButton`
    //    - About: en ActionCenter cuando `showSideMenu == true`; solo en Taskbar si `showSideMenu == false`
    if config.show_log_in_taskbar() {
        let log_btn = icon_button("utilities-terminal-symbolic", "Ver registro de sesión (Log)");
        let win_ref = window.clone();
        let log_ref = log.clone();
        log_btn.connect_clicked(move |_| show_log_window(&win_ref, &log_ref));
        bar.pack_end(&log_btn, false, false, 2);
    }

    if !config.show_side_menu {
        let info_btn = icon_button("dialog-information-symbolic", "Acerca de SEB-Linux");
        let win_ref = window.clone();
        let cfg_clone = config.clone();
        let rep_clone = report.clone();
        info_btn.connect_clicked(move |_| show_about_dialog(&win_ref, &cfg_clone, &rep_clone));
        bar.pack_end(&info_btn, false, false, 2);
    }

    bar
}

fn show_browser_windows_popover(anchor: &gtk::Button, registry: &BrowserWindowRegistry) {
    let pop = gtk::Popover::new(Some(anchor));
    pop.set_position(gtk::PositionType::Top);
    let bx = gtk::Box::new(gtk::Orientation::Vertical, 4);
    bx.set_margin_top(8);
    bx.set_margin_bottom(8);
    bx.set_margin_start(8);
    bx.set_margin_end(8);

    let title = gtk::Label::new(Some("Ventanas de Safe Exam Browser"));
    title.set_xalign(0.0);
    bx.pack_start(&title, false, false, 2);

    for (name, win) in registry.list() {
        let btn = gtk::Button::with_label(&name);
        btn.style_context().add_class("seb-sys-btn");
        let p = pop.clone();
        btn.connect_clicked(move |_| {
            win.present();
            p.popdown();
        });
        bx.pack_start(&btn, false, false, 0);
    }

    pop.add(&bx);
    pop.show_all();
    pop.popup();
}

/// Popover de Audio fiel a `AudioControl.xaml`: nombre de salida, Mute y deslizador 0–100%.
fn show_audio_popover(anchor: &gtk::Button, taskbar_btn: Option<gtk::Button>) {
    let state = get_audio_state();
    let pop = gtk::Popover::new(Some(anchor));
    pop.set_position(gtk::PositionType::Top);

    let bx = gtk::Box::new(gtk::Orientation::Vertical, 6);
    bx.set_margin_top(10);
    bx.set_margin_bottom(10);
    bx.set_margin_start(12);
    bx.set_margin_end(12);

    let sink_lbl = gtk::Label::new(Some(&state.sink_name));
    sink_lbl.set_max_width_chars(32);
    sink_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
    bx.pack_start(&sink_lbl, false, false, 0);

    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let mute_btn = icon_button(
        pick_audio_icon(state.muted, state.volume_percent),
        "Silenciar / activar",
    );
    let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 1.0);
    scale.set_draw_value(false);
    scale.set_size_request(190, -1);
    scale.set_value(state.volume_percent as f64);

    let pct_lbl = gtk::Label::new(Some(&format!("{}%", state.volume_percent)));
    pct_lbl.set_width_chars(4);

    {
        let mute_btn_ref = mute_btn.clone();
        let tb_ref = taskbar_btn.clone();
        let scale_ref = scale.clone();
        mute_btn.connect_clicked(move |_| {
            toggle_audio_mute();
            let now = get_audio_state();
            let ic = pick_audio_icon(now.muted, now.volume_percent);
            mute_btn_ref.set_image(Some(&gtk::Image::from_icon_name(
                Some(ic),
                gtk::IconSize::Menu,
            )));
            if let Some(ref tb) = tb_ref {
                tb.set_image(Some(&gtk::Image::from_icon_name(
                    Some(ic),
                    gtk::IconSize::Menu,
                )));
            }
            scale_ref.set_value(now.volume_percent as f64);
        });
    }

    {
        let pct_ref = pct_lbl.clone();
        let mute_btn_ref = mute_btn.clone();
        let tb_ref = taskbar_btn;
        scale.connect_value_changed(move |s| {
            let val = s.value().round() as u32;
            set_audio_volume(val);
            pct_ref.set_text(&format!("{val}%"));
            let ic = pick_audio_icon(val == 0, val);
            mute_btn_ref.set_image(Some(&gtk::Image::from_icon_name(
                Some(ic),
                gtk::IconSize::Menu,
            )));
            if let Some(ref tb) = tb_ref {
                tb.set_image(Some(&gtk::Image::from_icon_name(
                    Some(ic),
                    gtk::IconSize::Menu,
                )));
            }
        });
    }

    row.pack_start(&mute_btn, false, false, 0);
    row.pack_start(&scale, true, true, 0);
    row.pack_start(&pct_lbl, false, false, 0);
    bx.pack_start(&row, false, false, 0);

    if !state.available {
        let note = gtk::Label::new(Some("Sin servidor de audio PipeWire/PulseAudio activo."));
        note.style_context().add_class("seb-sys-text");
        bx.pack_start(&note, false, false, 0);
    }

    pop.add(&bx);
    pop.show_all();
    pop.popup();
}

/// Popover de Red / Wi-Fi fiel a `NetworkControl.xaml` (usa `nmcli` en Linux).
fn show_network_popover(anchor: &gtk::Button, parent_win: &gtk::Window) {
    let pop = gtk::Popover::new(Some(anchor));
    pop.set_position(gtk::PositionType::Top);

    let bx = gtk::Box::new(gtk::Orientation::Vertical, 6);
    bx.set_margin_top(10);
    bx.set_margin_bottom(10);
    bx.set_margin_start(12);
    bx.set_margin_end(12);
    bx.set_size_request(280, -1);

    let summary = read_network_summary();
    let hdr = gtk::Label::new(Some(&summary.description));
    hdr.set_xalign(0.0);
    bx.pack_start(&hdr, false, false, 0);
    bx.pack_start(&gtk::Separator::new(gtk::Orientation::Horizontal), false, false, 0);

    let nets = list_wifi_networks();
    if nets.is_empty() {
        let empty = gtk::Label::new(Some(
            "No se detectaron redes Wi-Fi (conexión cableada o sin NetworkManager).",
        ));
        empty.set_line_wrap(true);
        empty.set_max_width_chars(34);
        empty.style_context().add_class("seb-sys-text");
        bx.pack_start(&empty, false, false, 4);
    } else {
        let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_min_content_height(140);
        scroll.set_max_content_height(240);
        let list_box = gtk::Box::new(gtk::Orientation::Vertical, 4);

        for net in nets.into_iter().take(12) {
            let label = format!(
                "{} {} ({}%{})",
                if net.active { "●" } else { "○" },
                net.ssid,
                net.signal,
                if net.security.is_empty() || net.security == "--" {
                    ""
                } else {
                    ", protegida"
                }
            );
            let btn = gtk::Button::with_label(&label);
            btn.style_context().add_class("seb-sys-btn");
            let ssid = net.ssid.clone();
            let needs_pwd = !net.security.is_empty() && net.security != "--" && !net.active;
            let win_ref = parent_win.clone();
            let pop_ref = pop.clone();
            btn.connect_clicked(move |_| {
                pop_ref.popdown();
                let pwd = if needs_pwd {
                    prompt_wifi_password(&win_ref, &ssid)
                } else {
                    Some(String::new())
                };
                if let Some(p) = pwd {
                    if let Err(err) = connect_wifi_network(&ssid, Some(&p)) {
                        let dlg = gtk::MessageDialog::new(
                            Some(&win_ref),
                            gtk::DialogFlags::MODAL,
                            gtk::MessageType::Error,
                            gtk::ButtonsType::Ok,
                            &err,
                        );
                        dlg.set_title("Error de conexión Wi-Fi");
                        dlg.run();
                        dlg.close();
                    }
                }
            });
            list_box.pack_start(&btn, false, false, 0);
        }
        scroll.add(&list_box);
        bx.pack_start(&scroll, true, true, 0);
    }

    pop.add(&bx);
    pop.show_all();
    pop.popup();
}

fn prompt_wifi_password(parent: &gtk::Window, ssid: &str) -> Option<String> {
    let dialog = gtk::Dialog::with_buttons(
        Some(&format!("Conectar a {ssid}")),
        Some(parent),
        gtk::DialogFlags::MODAL,
        &[
            ("Cancelar", gtk::ResponseType::Cancel),
            ("Conectar", gtk::ResponseType::Accept),
        ],
    );
    let area = dialog.content_area();
    area.set_margin_top(12);
    area.set_margin_bottom(12);
    area.set_margin_start(14);
    area.set_margin_end(14);
    area.set_spacing(8);

    let lbl = gtk::Label::new(Some(&format!("Contraseña de red Wi-Fi '{ssid}':")));
    let entry = gtk::Entry::new();
    entry.set_visibility(false);
    entry.set_activates_default(true);
    area.pack_start(&lbl, false, false, 0);
    area.pack_start(&entry, false, false, 0);
    dialog.set_default_response(gtk::ResponseType::Accept);
    dialog.show_all();

    let resp = dialog.run();
    let pwd = entry.text().to_string();
    dialog.close();
    if resp == gtk::ResponseType::Accept {
        Some(pwd)
    } else {
        None
    }
}

/// Popover de distribución de teclado fiel a `KeyboardLayoutControl.xaml`.
fn show_keyboard_popover(anchor: &gtk::Button, taskbar_btn: Option<gtk::Button>) {
    let pop = gtk::Popover::new(Some(anchor));
    pop.set_position(gtk::PositionType::Top);

    let bx = gtk::Box::new(gtk::Orientation::Vertical, 4);
    bx.set_margin_top(8);
    bx.set_margin_bottom(8);
    bx.set_margin_start(10);
    bx.set_margin_end(10);

    let hdr = gtk::Label::new(Some("Distribución de teclado"));
    hdr.set_xalign(0.0);
    bx.pack_start(&hdr, false, false, 2);

    let layouts = list_keyboard_layouts();
    if layouts.is_empty() {
        let unavailable = gtk::Label::new(Some("La sesión no permite cambiar la distribución desde SEB-Linux."));
        unavailable.set_xalign(0.0);
        bx.pack_start(&unavailable, false, false, 0);
    }

    for item in layouts {
        let txt = if item.active {
            format!("● {}", item.label)
        } else {
            format!("○ {}", item.label)
        };
        let btn = gtk::Button::with_label(&txt);
        btn.style_context().add_class("seb-sys-btn");
        let code = item.code.clone();
        let tb = taskbar_btn.clone();
        let pop_ref = pop.clone();
        btn.connect_clicked(move |button| {
            if !switch_keyboard_layout(&code) {
                button.set_label("No se pudo cambiar la distribución");
                return;
            }
            if let Some(ref b) = tb {
                b.set_label(&detect_current_keyboard_code());
            }
            pop_ref.popdown();
        });
        bx.pack_start(&btn, false, false, 0);
    }

    pop.add(&bx);
    pop.show_all();
    pop.popup();
}

pub fn show_about_dialog(parent: &gtk::Window, config: &SebConfig, report: &SecurityReport) {
    let msg = format!(
        "SEB-Linux v0.4.0-experimental (Rust + GTK3 + WebKitGTK 4.1)\n\
         Port completo para Linux inspirado en Safe Exam Browser Desktop\n\n\
         URL inicial: {}\n\
         Sesión gráfica: {} (kiosco: {}, pantallas: {})\n\
         Modo ventana: {:?} | Action Center: {}\n\
         Filtro de URL: {} ({} reglas)\n\
         Apps permitidas: {} | Procesos prohibidos: {}\n\
         Política popups: {:?}\n\
         Config Key:\n{}",
        config.start_url,
        report.display.session_type,
        if report.display.kiosk_compositor_detected {
            "sí"
        } else {
            "no"
        },
        report.display.connected_displays,
        config.browser_view_mode,
        if config.show_side_menu { "activo" } else { "oculto" },
        if config.enable_url_filter { "activo" } else { "inactivo" },
        config.url_filter_rules.len(),
        config.permitted_processes.len(),
        config.prohibited_processes.len(),
        config.popup_policy,
        config.config_key
    );
    let dlg = gtk::MessageDialog::new(
        Some(parent),
        gtk::DialogFlags::MODAL,
        gtk::MessageType::Info,
        gtk::ButtonsType::Ok,
        &msg,
    );
    dlg.set_title("Acerca de SEB-Linux");
    dlg.run();
    dlg.close();
}

fn pick_audio_icon(muted: bool, volume: u32) -> &'static str {
    if muted || volume == 0 {
        "audio-volume-muted-symbolic"
    } else if volume < 35 {
        "audio-volume-low-symbolic"
    } else if volume < 70 {
        "audio-volume-medium-symbolic"
    } else {
        "audio-volume-high-symbolic"
    }
}

fn pick_network_icon(summary: &seb_security::NetworkSummary) -> &'static str {
    if !summary.connected {
        "network-offline-symbolic"
    } else if summary.wireless {
        "network-wireless-signal-excellent-symbolic"
    } else {
        "network-wired-symbolic"
    }
}

fn pick_battery_visual(
    cap: u32,
    charging: bool,
    low_threshold: f64,
    critical_threshold: f64,
) -> (&'static str, Option<&'static str>) {
    let frac = cap as f64 / 100.0;
    let warn_class = if !charging && frac <= critical_threshold {
        Some("seb-bat-critical")
    } else if !charging && frac <= low_threshold {
        Some("seb-bat-low")
    } else {
        None
    };

    let icon = match (cap, charging) {
        (90..=100, true) => "battery-full-charged-symbolic",
        (90..=100, false) => "battery-full-symbolic",
        (50..=89, true) => "battery-good-charging-symbolic",
        (50..=89, false) => "battery-good-symbolic",
        (20..=49, true) => "battery-low-charging-symbolic",
        (20..=49, false) => "battery-low-symbolic",
        (_, true) => "battery-caution-charging-symbolic",
        (_, false) => "battery-caution-symbolic",
    };
    (icon, warn_class)
}
