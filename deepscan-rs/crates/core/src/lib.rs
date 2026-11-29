//! Cœur de DeepScan : lecture, validation, traitements et exports de C-scans.
//! Cette bibliothèque ne dépend d'aucune interface ni d'aucune API propre à un système.

pub mod error;
pub mod export;
pub mod i18n;
pub mod model;
pub mod palette;
pub mod processing;
pub mod profile;
pub mod reader;
pub mod settings;
pub mod textio;
pub mod validation;

pub use error::{Error, Result};
pub use model::CScan;
pub use reader::{load_cscan, LoadResult};
pub use settings::ViewSettings;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Dossier des données de l'utilisateur (journal, profils ajoutés).
/// `DEEPSCAN_HOME` le remplace, par exemple pour les tests.
pub fn user_data_dir() -> std::path::PathBuf {
    use std::path::PathBuf;
    let var = |name: &str| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    if let Some(home) = var("DEEPSCAN_HOME") {
        return home;
    }
    let base = if cfg!(windows) {
        var("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local/share")))
    };
    base.unwrap_or_else(std::env::temp_dir).join("DeepScan")
}

/// Ajoute une ligne horodatée au journal. Un journal inaccessible n'interrompt rien.
pub fn log(level: &str, message: &str) {
    use std::io::Write;
    let directory = user_data_dir().join("logs");
    if std::fs::create_dir_all(&directory).is_err() {
        return;
    }
    let path = directory.join("deepscan.log");
    // Rotation simple : au-delà de 2 Mo, l'ancien journal est conservé une fois.
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 2_000_000) {
        let _ = std::fs::rename(&path, directory.join("deepscan.log.1"));
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f");
        let _ = writeln!(file, "{now} {level} {}", message.replace(['\r', '\n'], " "));
    }
}
