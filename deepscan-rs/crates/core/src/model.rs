//! Modèle de données : le C-scan validé.

use crate::profile::Profile;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

/// Vue de dessus Scan × Index, une valeur par cellule.
///
/// `values[row * cols + col]` est la valeur à `(scan[col], index[row])`. Les deux axes sont
/// croissants (la ligne 0 est donc l'Index le plus bas). Les axes donnent la position des
/// échantillons en mm, c'est-à-dire le centre des cellules. « Sans mesure » vaut NaN.
#[derive(Debug, Clone)]
pub struct CScan {
    pub values: Vec<f64>,
    pub scan: Vec<f64>,
    pub index: Vec<f64>,
    pub scan_step: f64,
    pub index_step: f64,
    pub quantity: String,
    pub unit: String,
    pub profile: Arc<Profile>,
    pub metadata: Vec<(String, String)>,
    pub source_path: Option<PathBuf>,
    pub source_sha256: String,
    pub saturated: Option<Vec<bool>>,
}

impl CScan {
    /// (lignes Index, colonnes Scan)
    pub fn shape(&self) -> (usize, usize) {
        (self.index.len(), self.scan.len())
    }

    #[inline]
    pub fn value(&self, row: usize, col: usize) -> f64 {
        self.values[row * self.scan.len() + col]
    }

    pub fn cell_area(&self) -> f64 {
        self.scan_step * self.index_step
    }

    pub fn source_name(&self) -> String {
        self.source_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// `[scan_min, scan_max, index_min, index_max]` des bords de cellules, en mm.
    pub fn extent(&self) -> [f64; 4] {
        [
            self.scan[0] - self.scan_step / 2.0,
            self.scan[self.scan.len() - 1] + self.scan_step / 2.0,
            self.index[0] - self.index_step / 2.0,
            self.index[self.index.len() - 1] + self.index_step / 2.0,
        ]
    }

    pub fn data_range(&self) -> Option<(f64, f64)> {
        finite_range(&self.values)
    }

    /// Plus petit rectangle (lignes, colonnes) contenant toutes les cellules mesurées.
    pub fn measured_ranges(&self) -> (Range<usize>, Range<usize>) {
        let (rows, cols) = self.shape();
        let (mut r0, mut r1, mut c0, mut c1) = (rows, 0, cols, 0);
        for r in 0..rows {
            for c in 0..cols {
                if self.value(r, c).is_finite() {
                    (r0, r1) = (r0.min(r), r1.max(r + 1));
                    (c0, c1) = (c0.min(c), c1.max(c + 1));
                }
            }
        }
        if r1 == 0 {
            (0..rows, 0..cols)
        } else {
            (r0..r1, c0..c1)
        }
    }

    /// Sous-grille qui conserve les coordonnées d'origine.
    pub fn crop(&self, rows: Range<usize>, cols: Range<usize>) -> CScan {
        let width = self.scan.len();
        let pick = |r: usize| r * width + cols.start..r * width + cols.end;
        CScan {
            values: rows
                .clone()
                .flat_map(|r| self.values[pick(r)].to_vec())
                .collect(),
            scan: self.scan[cols.clone()].to_vec(),
            index: self.index[rows.clone()].to_vec(),
            saturated: self
                .saturated
                .as_ref()
                .map(|s| rows.clone().flat_map(|r| s[pick(r)].to_vec()).collect()),
            metadata: self.metadata.clone(),
            profile: self.profile.clone(),
            quantity: self.quantity.clone(),
            unit: self.unit.clone(),
            source_path: self.source_path.clone(),
            source_sha256: self.source_sha256.clone(),
            ..*self
        }
    }

    pub fn cropped_to_measured(&self) -> CScan {
        let (rows, cols) = self.measured_ranges();
        self.crop(rows, cols)
    }
}

pub fn finite_range(values: &[f64]) -> Option<(f64, f64)> {
    values
        .iter()
        .filter(|v| v.is_finite())
        .fold(None, |acc, &v| match acc {
            None => Some((v, v)),
            Some((low, high)) => Some((low.min(v), high.max(v))),
        })
}
