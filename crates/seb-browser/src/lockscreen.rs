use gtk::gdk;
use gtk::glib;
use gtk::prelude::*;
use seb_config::SebConfig;
use std::cell::Cell;
use std::rc::Rc;

/// Pantalla de bloqueo a pantalla completa estilo `LockScreen.xaml` de SEB oficial.
/// Se muestra cuando ocurre una violación de seguridad en tiempo real y exige
/// contraseña de administrador/salida para continuar (o finalizar el examen).
pub fn show_lock_screen(
    parent: &gtk::Window,
    config: &SebConfig,
    reason: &str,
    dev_mode: bool,
) -> LockScreenOutcome {
    let outcome = Rc::new(Cell::new(LockScreenOutcome::Unlocked));
    let unlocked = Rc::new(Cell::new(false));

    let bg = if config.lock_screen_color.starts_with('#') {
        config.lock_screen_color.as_str()
    } else {
        "#b91c1c"
    };

    let css = format!(
        r#"
        window.seb-lockscreen {{
            background-color: {bg};
        }}
        label.seb-lock-title {{
            color: #ffffff;
            font-size: 26px;
            font-weight: 700;
        }}
        label.seb-lock-body {{
            color: #fee2e2;
            font-size: 15px;
        }}
        "#
    );
    let provider = gtk::CssProvider::new();
    let _ = provider.load_from_data(css.as_bytes());
    if let Some(screen) = gdk::Screen::default() {
        gtk::StyleContext::add_provider_for_screen(
            &screen,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    let dialog = gtk::Window::new(gtk::WindowType::Toplevel);
    dialog.set_title("SEB-Linux — Sesión Bloqueada");
    dialog.style_context().add_class("seb-lockscreen");
    dialog.set_transient_for(Some(parent));
    dialog.set_modal(true);
    dialog.set_decorated(false);
    dialog.set_keep_above(true);
    if dev_mode {
        dialog.set_default_size(760, 440);
        dialog.set_position(gtk::WindowPosition::CenterOnParent);
    } else {
        dialog.fullscreen();
    }

    let center = gtk::Box::new(gtk::Orientation::Vertical, 14);
    center.set_halign(gtk::Align::Center);
    center.set_valign(gtk::Align::Center);
    center.set_margin_start(40);
    center.set_margin_end(40);

    let icon = gtk::Image::from_icon_name(Some("dialog-password-symbolic"), gtk::IconSize::Dialog);
    let title = gtk::Label::new(Some("SEB-Linux Bloqueado"));
    title.style_context().add_class("seb-lock-title");

    let body = gtk::Label::new(Some(&format!(
        "Se detectó un evento de seguridad durante la sesión:\n\n{reason}\n\n\
         Ingresa la contraseña de administrador/salida para desbloquear."
    )));
    body.style_context().add_class("seb-lock-body");
    body.set_justify(gtk::Justification::Center);
    body.set_line_wrap(true);

    let pwd_entry = gtk::Entry::new();
    pwd_entry.set_visibility(false);
    pwd_entry.set_placeholder_text(Some("Contraseña de desbloqueo"));
    pwd_entry.set_width_chars(28);

    let err_lbl = gtk::Label::new(None);
    err_lbl.style_context().add_class("seb-lock-body");

    let btn_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    btn_row.set_halign(gtk::Align::Center);
    let unlock_btn = gtk::Button::with_label("Desbloquear");
    let terminate_btn = gtk::Button::with_label("Finalizar sesión");
    btn_row.pack_start(&unlock_btn, false, false, 0);
    btn_row.pack_start(&terminate_btn, false, false, 0);

    center.pack_start(&icon, false, false, 0);
    center.pack_start(&title, false, false, 0);
    center.pack_start(&body, false, false, 0);
    center.pack_start(&pwd_entry, false, false, 4);
    center.pack_start(&err_lbl, false, false, 0);
    center.pack_start(&btn_row, false, false, 8);
    dialog.add(&center);

    let cfg_unlock = config.clone();
    let unlocked_ref = Rc::clone(&unlocked);
    let outcome_ref = Rc::clone(&outcome);
    let dlg_ref = dialog.clone();
    let entry_ref = pwd_entry.clone();
    let err_ref = err_lbl.clone();
    let verify_and_unlock = Rc::new(move || {
        let entered = entry_ref.text().to_string();
        if dev_mode && entered.is_empty() && cfg_unlock.hashed_admin_password.is_none() {
            unlocked_ref.set(true);
            outcome_ref.set(LockScreenOutcome::Unlocked);
            dlg_ref.close();
            return;
        }
        if cfg_unlock.verify_admin_password(&entered) {
            unlocked_ref.set(true);
            outcome_ref.set(LockScreenOutcome::Unlocked);
            dlg_ref.close();
        } else {
            err_ref.set_text("Contraseña incorrecta. Intenta de nuevo.");
            entry_ref.set_text("");
        }
    });

    {
        let f = Rc::clone(&verify_and_unlock);
        unlock_btn.connect_clicked(move |_| f());
    }
    {
        let f = Rc::clone(&verify_and_unlock);
        pwd_entry.connect_activate(move |_| f());
    }
    {
        let cfg_term = config.clone();
        let unlocked_t = Rc::clone(&unlocked);
        let outcome_t = Rc::clone(&outcome);
        let dlg_t = dialog.clone();
        let entry_t = pwd_entry.clone();
        let err_t = err_lbl.clone();
        terminate_btn.connect_clicked(move |_| {
            let entered = entry_t.text().to_string();
            if dev_mode || cfg_term.verify_admin_password(&entered) {
                unlocked_t.set(true);
                outcome_t.set(LockScreenOutcome::TerminateSession);
                dlg_t.close();
            } else {
                err_t.set_text("Se requiere contraseña válida para finalizar.");
            }
        });
    }

    {
        let unlocked_close = Rc::clone(&unlocked);
        dialog.connect_delete_event(move |_, _| {
            if unlocked_close.get() {
                gtk::main_quit();
                glib::Propagation::Proceed
            } else {
                glib::Propagation::Stop
            }
        });
    }

    dialog.show_all();
    gtk::main();

    outcome.get()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockScreenOutcome {
    Unlocked,
    TerminateSession,
}
