mod editor;
mod find_dialog;
mod line_numbers;

use gtk::{gio, prelude::*};

const APP_ID: &str = "io.github.RasmusLauritsen.CabyNotes";

fn main() -> gtk::glib::ExitCode {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--version")
    {
        println!("CabyNotes {}", env!("CARGO_PKG_VERSION"));
        return gtk::glib::ExitCode::SUCCESS;
    }

    let app = gtk::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_OPEN)
        .build();
    app.connect_startup(|app| {
        if let Some(display) = gtk::gdk::Display::default() {
            let style = gtk::CssProvider::new();
            style.load_from_data(include_str!("style.css"));
            gtk::style_context_add_provider_for_display(
                &display,
                &style,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
        editor::set_accelerators(app);
    });
    app.connect_activate(|app| {
        if let Some(window) = app.active_window() {
            window.present();
        } else {
            editor::Editor::open_window(app, None);
        }
    });
    app.connect_open(|app, files, _| {
        for file in files {
            editor::Editor::open_window(app, Some(file));
        }
    });
    app.run()
}
