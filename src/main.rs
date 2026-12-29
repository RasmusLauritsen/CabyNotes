mod editor;
mod files;
mod find_dialog;
mod pages;
mod theme;

use eframe::egui;
use std::process::{Command, ExitCode};

const APP_ID: &str = "io.github.RasmusLauritsen.CabyNotes";

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    if first.as_deref() == Some("--version".as_ref()) {
        println!("CabyNotes {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    let first = if first.as_deref() == Some("--".as_ref()) {
        args.next()
    } else {
        first
    };

    // Initialize the locale before the event loop starts threads.
    unsafe { libc::setlocale(libc::LC_TIME, c"".as_ptr()) };
    let result = (|| {
        for file in args {
            let mut child = Command::new(std::env::current_exe()?)
                .arg("--")
                .arg(file)
                .spawn()?;
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))?;
        let options = eframe::NativeOptions {
            renderer: eframe::Renderer::Glow,
            viewport: egui::ViewportBuilder::default()
                .with_app_id(APP_ID)
                .with_icon(icon)
                .with_inner_size([850.0, 530.0])
                .with_min_inner_size([300.0, 220.0]),
            ..Default::default()
        };
        eframe::run_native(
            "CabyNotes",
            options,
            Box::new(move |cc| {
                let mut editor = editor::Editor::new(&cc.egui_ctx);
                if let Some(path) = first {
                    editor.open(&gio::File::for_commandline_arg(path));
                }
                Ok(Box::new(editor))
            }),
        )?;
        Ok::<(), Box<dyn std::error::Error>>(())
    })();
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("CabyNotes: {error}");
            ExitCode::FAILURE
        }
    }
}
