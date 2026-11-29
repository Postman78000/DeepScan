//! Exports. Tous partent de la grille validée et portent leur provenance.

pub mod image;
pub mod mesh;
pub mod pdf;
pub mod raster3d;
pub mod step;
pub mod tables;

use crate::model::CScan;
use crate::settings::ViewSettings;
use crate::{Error, Result};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct Provenance {
    pub generator: String,
    pub created: String,
    pub source: String,
    pub source_sha256: String,
    pub profile: String,
    pub settings: serde_json::Value,
}

impl Provenance {
    pub fn of(scan: &CScan, settings: &ViewSettings) -> Provenance {
        Provenance {
            generator: format!("DeepScan {}", crate::VERSION),
            created: chrono::Local::now()
                .format("%Y-%m-%dT%H:%M:%S%:z")
                .to_string(),
            source: scan.source_name(),
            source_sha256: scan.source_sha256.clone(),
            profile: scan.profile.id.clone(),
            settings: serde_json::to_value(settings).unwrap_or_default(),
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Une information par ligne, pour les en-têtes de fichiers texte.
    pub fn lines(&self) -> Vec<String> {
        let clean = |s: &str| s.replace(['\r', '\n'], " ");
        vec![
            format!("generator: {}", self.generator),
            format!("created: {}", self.created),
            format!("source: {}", clean(&self.source)),
            format!("source_sha256: {}", self.source_sha256),
            format!("profile: {}", self.profile),
            format!("settings: {}", self.settings),
        ]
    }
}

/// Nom de sortie dérivé du fichier source ; `suffix` commence par un point.
pub fn output_path(source: &Path, directory: Option<&Path>, suffix: &str, kind: &str) -> PathBuf {
    let folder = directory
        .map(Path::to_path_buf)
        .or_else(|| source.parent().map(Path::to_path_buf))
        .unwrap_or_default();
    let stem = source
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let separator = if kind.is_empty() { "" } else { "_" };
    folder.join(format!("{stem}{separator}{kind}{suffix}"))
}

/// Crée le dossier de sortie et refuse d'écraser le fichier source.
pub(crate) fn prepare_output(path: &Path, source: Option<&Path>) -> Result<()> {
    if let Some(source) = source {
        let same = match (path.canonicalize(), source.canonicalize()) {
            (Ok(a), Ok(b)) => a == b,
            _ => path == source,
        };
        if same {
            return Err(Error::Export(
                "Un export ne peut pas écraser le fichier source".into(),
            ));
        }
    }
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(Error::export)?;
    }
    Ok(())
}

pub(crate) fn write_file(path: &Path, content: &[u8]) -> Result<()> {
    std::fs::write(path, content)
        .map_err(|e| Error::Export(format!("Écriture impossible « {} » : {e}", path.display())))
}
