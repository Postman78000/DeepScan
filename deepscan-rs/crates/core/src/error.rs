//! Erreurs. Chaque erreur porte un code affichable.

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("[E10] {0}")]
    Profile(String),
    #[error("[E20] {0}")]
    Palette(String),
    #[error("[E30] {0}")]
    Settings(String),
    #[error("[E40] {0}")]
    Export(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub(crate) fn export(error: impl std::fmt::Display) -> Self {
        Error::Export(error.to_string())
    }
}
