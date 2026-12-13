#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // sin consola en Windows

mod app;
mod ics;
mod model;

use eframe::egui;
use model::Store;

fn main() -> eframe::Result {
    let mut store = Store::load(Store::default_path());

    // calendario --import archivo.ics
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--import") {
        let Some(path) = args.get(i + 1) else {
            eprintln!("Uso: calendario --import archivo.ics");
            std::process::exit(2);
        };
        match std::fs::read_to_string(path) {
            Ok(text) => {
                let mut added = 0;
                for ev in ics::parse(&text) {
                    if ev.uid.as_deref().is_some_and(|u| store.has_uid(u)) {
                        continue;
                    }
                    store.add(ev);
                    added += 1;
                }
                store.save();
                println!("Importados {added} eventos de {path}");
            }
            Err(e) => {
                eprintln!("No se pudo leer {path}: {e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Calendario")
            .with_inner_size([1150.0, 760.0])
            .with_min_inner_size([700.0, 450.0]),
        ..Default::default()
    };
    eframe::run_native(
        "calendario",
        options,
        Box::new(|cc| Ok(Box::new(app::CalendarApp::new(cc, store)))),
    )
}
