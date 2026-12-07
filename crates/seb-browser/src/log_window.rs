use chrono::Local;
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

/// Registro en memoria de eventos de la sesión de examen para el visor `LogWindow`.
#[derive(Clone, Default)]
pub struct SessionLog {
    entries: Rc<RefCell<Vec<String>>>,
}

impl SessionLog {
    pub fn new() -> Self {
        Self {
            entries: Rc::new(RefCell::new(Vec::new())),
        }
    }

    pub fn push(&self, level: &str, message: impl AsRef<str>) {
        let ts = Local::now().format("%H:%M:%S");
        let line = format!("[{ts}] [{level}] {}", message.as_ref());
        let mut list = self.entries.borrow_mut();
        list.push(line);
        if list.len() > 500 {
            list.remove(0);
        }
    }

    pub fn dump_text(&self) -> String {
        self.entries.borrow().join("\n")
    }
}

/// Abre la ventana de registro (`LogWindow`) estilo SEB Desktop.
pub fn show_log_window(parent: &gtk::Window, log: &SessionLog) {
    let win = gtk::Window::new(gtk::WindowType::Toplevel);
    win.set_title("SEB-Linux — Registro de Sesión (Log)");
    win.set_default_size(720, 420);
    win.set_transient_for(Some(parent));
    win.set_modal(false);

    let vbox = gtk::Box::new(gtk::Orientation::Vertical, 6);
    vbox.set_margin_top(10);
    vbox.set_margin_bottom(10);
    vbox.set_margin_start(10);
    vbox.set_margin_end(10);

    let view = gtk::TextView::new();
    view.set_editable(false);
    view.set_monospace(true);
    if let Some(buf) = view.buffer() {
        buf.set_text(&log.dump_text());
    }

    let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    scroll.set_shadow_type(gtk::ShadowType::In);
    scroll.add(&view);

    let btn_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let refresh_btn = gtk::Button::with_label("Actualizar");
    let close_btn = gtk::Button::with_label("Cerrar");

    {
        let log_ref = log.clone();
        let view_ref = view.clone();
        refresh_btn.connect_clicked(move |_| {
            if let Some(buf) = view_ref.buffer() {
                buf.set_text(&log_ref.dump_text());
            }
        });
    }
    {
        let win_ref = win.clone();
        close_btn.connect_clicked(move |_| win_ref.close());
    }

    btn_row.pack_start(&refresh_btn, false, false, 0);
    btn_row.pack_end(&close_btn, false, false, 0);

    vbox.pack_start(&scroll, true, true, 0);
    vbox.pack_end(&btn_row, false, false, 0);
    win.add(&vbox);
    win.show_all();
}
