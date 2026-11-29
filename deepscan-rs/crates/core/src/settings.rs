//! Paramètres métier et d'affichage, et préréglages JSON.

use crate::model::CScan;
use crate::profile::{is_hex_color, RangeMode, Threshold};
use crate::textio::Header;
use crate::validation::resolve_bound;
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const PRESET_SCHEMA: &str = "deepscan.preset";
pub const PRESET_VERSION: u64 = 1;

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct IsolineSettings {
    pub enabled: bool,
    pub count: usize,
    /// Niveaux explicites, prioritaires sur `count`.
    pub values: Option<Vec<f64>>,
}

impl Default for IsolineSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            count: 8,
            values: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct ViewSettings {
    pub palette: String,
    pub color_range: RangeMode,
    pub vmin: Option<f64>,
    pub vmax: Option<f64>,
    pub thresholds: Vec<Threshold>,
    /// `None` : cellules sans mesure transparentes.
    pub nodata_color: Option<String>,
    pub nominal_thickness: Option<f64>,
    pub sound_velocity: Option<f64>,
    pub display_loss: bool,
    pub isolines: IsolineSettings,
    pub crop_to_measured: bool,
    pub z_inverted: bool,
    pub z_exaggeration: f64,
}

impl Default for ViewSettings {
    fn default() -> Self {
        Self {
            palette: "rainbow256".into(),
            color_range: RangeMode::Auto,
            vmin: None,
            vmax: None,
            thresholds: Vec::new(),
            nodata_color: None,
            nominal_thickness: None,
            sound_velocity: None,
            display_loss: false,
            isolines: IsolineSettings::default(),
            crop_to_measured: false,
            z_inverted: false,
            z_exaggeration: 1.0,
        }
    }
}

impl ViewSettings {
    pub fn validate(&self) -> Result<()> {
        let refuse = |m: &str| Err(Error::Settings(m.to_string()));
        let finite = |v: &Option<f64>| v.is_none_or(f64::is_finite);
        if self.thresholds.len() > 3 {
            return refuse("3 seuils au plus");
        }
        if self
            .thresholds
            .iter()
            .any(|t| !t.value.is_finite() || !is_hex_color(&t.color))
        {
            return refuse("Seuil invalide (valeur finie et couleur #rrggbb attendues)");
        }
        if self
            .nodata_color
            .as_deref()
            .is_some_and(|c| !is_hex_color(c))
        {
            return refuse("Couleur « sans mesure » invalide");
        }
        if ![
            self.vmin,
            self.vmax,
            self.nominal_thickness,
            self.sound_velocity,
        ]
        .iter()
        .all(finite)
        {
            return refuse("Valeur non finie");
        }
        if self.nominal_thickness.is_some_and(|v| v <= 0.0) {
            return refuse("L'épaisseur nominale doit être positive");
        }
        if self.sound_velocity.is_some_and(|v| v <= 0.0) {
            return refuse("La vitesse du son doit être positive");
        }
        if !(1..=50).contains(&self.isolines.count) {
            return refuse("Isolignes : 1 à 50 niveaux");
        }
        let levels = self.isolines.values.as_deref().unwrap_or_default();
        if levels.len() > 100 || levels.iter().any(|v| !v.is_finite()) {
            return refuse("Isolignes : 100 niveaux explicites finis au plus");
        }
        if !(1.0..=50.0).contains(&self.z_exaggeration) {
            return refuse("Exagération verticale : 1 à 50");
        }
        if self.color_range == RangeMode::Manual {
            if let (Some(low), Some(high)) = (self.vmin, self.vmax) {
                if low >= high {
                    return refuse("Plage manuelle : le minimum doit être inférieur au maximum");
                }
            }
        }
        Ok(())
    }

    pub fn for_scan(scan: &CScan) -> ViewSettings {
        let profile = &scan.profile;
        let header = Header::from_entries(&scan.metadata);
        let nominal = resolve_bound(profile.parameters.nominal_thickness.as_ref(), &header);
        ViewSettings {
            palette: profile.display.palette.clone(),
            color_range: profile.display.color_range,
            thresholds: profile.display.thresholds.clone(),
            z_inverted: profile.display.z_inverted,
            nominal_thickness: nominal.filter(|&v| v > 0.0),
            sound_velocity: profile.parameters.sound_velocity.filter(|&v| v > 0.0),
            ..ViewSettings::default()
        }
    }
}

pub fn save_preset(settings: &ViewSettings, scan: &CScan, path: &Path) -> Result<()> {
    settings.validate()?;
    let document = serde_json::json!({
        "schema": PRESET_SCHEMA,
        "schema_version": PRESET_VERSION,
        "profile": scan.profile.id,
        "unit": scan.unit,
        "settings": settings,
    });
    let text =
        serde_json::to_string_pretty(&document).map_err(|e| Error::Settings(e.to_string()))?;
    std::fs::write(path, text)
        .map_err(|e| Error::Settings(format!("Préréglage non enregistré : {e}")))
}

/// Les seuils et les plages ont une unité : un préréglage d'une autre unité est refusé.
pub fn load_preset(path: &Path, scan: &CScan) -> Result<ViewSettings> {
    let unreadable =
        |e: String| Error::Settings(format!("Préréglage illisible « {} » : {e}", path.display()));
    let text = std::fs::read_to_string(path).map_err(|e| unreadable(e.to_string()))?;
    let document: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| unreadable(e.to_string()))?;
    if document["schema"] != PRESET_SCHEMA {
        return Err(Error::Settings(
            "Ce fichier n'est pas un préréglage DeepScan".into(),
        ));
    }
    if document["schema_version"] != PRESET_VERSION {
        return Err(Error::Settings(format!(
            "Version de préréglage non prise en charge : {}",
            document["schema_version"]
        )));
    }
    if document["unit"] != scan.unit.as_str() {
        return Err(Error::Settings(format!(
            "Préréglage en « {} », incompatible avec un C-scan en « {} »",
            document["unit"].as_str().unwrap_or("?"),
            scan.unit
        )));
    }
    let settings: ViewSettings = serde_json::from_value(document["settings"].clone())
        .map_err(|e| unreadable(e.to_string()))?;
    settings.validate()?;
    Ok(settings)
}
