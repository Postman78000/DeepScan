// Pas de console derrière la fenêtre dans la version distribuée.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;

fn main() {
    std::panic::set_hook(Box::new(|info| {
        deepscan_core::log("ERROR", &format!("Défaut interne : {info}"));
    }));
    let state = match commands::AppState::new() {
        Ok(state) => state,
        Err(error) => {
            deepscan_core::log("ERROR", &error.to_string());
            eprintln!("{error}");
            std::process::exit(2);
        }
    };
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::startup,
            commands::open_file,
            commands::grid,
            commands::view,
            commands::pixels,
            commands::statistics,
            commands::mesh,
            commands::default_settings,
            commands::save_preset,
            commands::load_preset,
            commands::check_palette,
            commands::export,
            commands::report,
            commands::save_png,
            commands::capture_done,
        ])
        .run(tauri::generate_context!())
        .expect("impossible de démarrer l'application (WebView absent ?)");
}
