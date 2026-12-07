use gtk::prelude::*;
use seb_config::SebConfig;
use seb_security::{scan_prohibited_processes, terminate_process, ProhibitedProcessHit};

/// Muestra el asistente previo al examen cuando hay procesos prohibidos abiertos,
/// permitiendo al estudiante cerrarlos automáticamente (como en SEB Windows).
/// Devuelve `true` si se limpiaron los procesos y puede continuar.
pub fn resolve_prohibited_processes_dialog(
    config: &SebConfig,
    hits: &[ProhibitedProcessHit],
) -> bool {
    if hits.is_empty() {
        return true;
    }

    let list_text = hits
        .iter()
        .map(|h| format!("  • {} (PID {})", h.name, h.pid))
        .collect::<Vec<_>>()
        .join("\n");

    let msg = format!(
        "Se detectaron aplicaciones prohibidas en ejecución antes de iniciar el examen:\n\n\
         {list_text}\n\n\
         ¿Deseas cerrar estas aplicaciones automáticamente para continuar?"
    );

    let dlg = gtk::MessageDialog::new(
        None::<&gtk::Window>,
        gtk::DialogFlags::MODAL,
        gtk::MessageType::Warning,
        gtk::ButtonsType::None,
        &msg,
    );
    dlg.set_title("SEB-Linux — Aplicaciones prohibidas");
    dlg.add_button("Cancelar", gtk::ResponseType::Cancel);
    dlg.add_button("Cerrar procesos y continuar", gtk::ResponseType::Accept);

    let resp = dlg.run();
    dlg.close();

    if resp != gtk::ResponseType::Accept {
        return false;
    }

    for hit in hits {
        let strong = config
            .prohibited_processes
            .iter()
            .find(|r| r.executable.eq_ignore_ascii_case(&hit.matched_rule))
            .map(|r| r.strong_kill)
            .unwrap_or(false);
        terminate_process(hit.pid, strong);
    }

    std::thread::sleep(std::time::Duration::from_millis(600));
    scan_prohibited_processes(&config.prohibited_processes).is_empty()
}

/// Crea una ventana de bienvenida breve (`SplashScreen`) mientras se inicializa la sesión.
pub fn show_splash_screen(status: &str) -> gtk::Window {
    let win = gtk::Window::new(gtk::WindowType::Popup);
    win.set_position(gtk::WindowPosition::Center);
    win.set_default_size(420, 170);

    let frame = gtk::Frame::new(None);
    let vbox = gtk::Box::new(gtk::Orientation::Vertical, 10);
    vbox.set_margin_top(24);
    vbox.set_margin_bottom(24);
    vbox.set_margin_start(28);
    vbox.set_margin_end(28);
    vbox.set_halign(gtk::Align::Center);
    vbox.set_valign(gtk::Align::Center);

    let icon = gtk::Image::from_icon_name(Some("security-high-symbolic"), gtk::IconSize::Dialog);
    let title = gtk::Label::new(None);
    title.set_markup("<span size='x-large' weight='bold'>SEB-Linux</span>");
    let sub = gtk::Label::new(Some(status));

    vbox.pack_start(&icon, false, false, 0);
    vbox.pack_start(&title, false, false, 0);
    vbox.pack_start(&sub, false, false, 0);
    frame.add(&vbox);
    win.add(&frame);
    win.show_all();

    while gtk::events_pending() {
        gtk::main_iteration();
    }
    win
}
