//! Profils de scanners : un fichier YAML par couple modèle × grandeur.

use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct KeyBound {
    pub key: String,
    #[serde(default = "one")]
    pub factor: f64,
    #[serde(default)]
    pub default: Option<f64>,
}

fn one() -> f64 {
    1.0
}

/// Constante, ou valeur lue dans l'en-tête (`valeur × factor`, sinon `default`).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Bound {
    Constant(f64),
    Key(KeyBound),
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ValueRange {
    #[serde(default)]
    pub min: Option<Bound>,
    #[serde(default)]
    pub max: Option<Bound>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DetectRules {
    pub required_keys: Vec<String>,
    #[serde(default)]
    pub type_contains: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyType {
    #[default]
    Str,
    Int,
    Float,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HeaderKey {
    pub name: String,
    #[serde(rename = "type", default)]
    pub kind: KeyType,
    #[serde(default)]
    pub required: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    Header,
    Labels,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GridSpec {
    pub scan_qty: String,
    pub index_qty: String,
    pub scan_step: String,
    pub index_step: String,
    pub origin: Origin,
    #[serde(default)]
    pub scan_origin: Option<String>,
    #[serde(default)]
    pub index_origin: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FirstRow {
    #[default]
    IndexMax,
    IndexMin,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AxesSpec {
    #[serde(default)]
    pub first_row: FirstRow,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Labels {
    #[default]
    None,
    Both,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LayoutSpec {
    #[serde(default)]
    pub labels: Labels,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UnitCheck {
    pub key: String,
    pub incompatible_values: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Tolerances {
    pub label_step: f64,
    pub out_of_range_error: f64,
    pub no_data_warning: f64,
}

impl Default for Tolerances {
    fn default() -> Self {
        Self {
            label_step: 0.005,
            out_of_range_error: 0.01,
            no_data_warning: 0.5,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    #[default]
    Below,
    Above,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Threshold {
    pub value: f64,
    #[serde(default)]
    pub direction: Direction,
    #[serde(default = "red")]
    pub color: String,
}

fn red() -> String {
    "#ff0000".into()
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ParametersSpec {
    #[serde(default)]
    pub nominal_thickness: Option<Bound>,
    #[serde(default)]
    pub sound_velocity: Option<f64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RangeMode {
    #[default]
    Auto,
    Header,
    Manual,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct DisplaySpec {
    pub palette: String,
    pub color_range: RangeMode,
    pub z_inverted: bool,
    pub thresholds: Vec<Threshold>,
}

impl Default for DisplaySpec {
    fn default() -> Self {
        Self {
            palette: "rainbow256".into(),
            color_range: RangeMode::Auto,
            z_inverted: false,
            thresholds: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Family {
    Ultrasound,
    Gpr,
    Ferroscan,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub id: String,
    pub label: String,
    pub family: Family,
    pub quantity: String,
    pub unit: String,
    pub detect: DetectRules,
    pub header_keys: Vec<HeaderKey>,
    pub grid: GridSpec,
    #[serde(default)]
    pub axes: AxesSpec,
    #[serde(default)]
    pub layout: LayoutSpec,
    pub no_data: Vec<String>,
    pub valid_range: ValueRange,
    #[serde(default)]
    pub expected_range: Option<ValueRange>,
    #[serde(default)]
    pub header_range: Option<ValueRange>,
    #[serde(default)]
    pub saturation: bool,
    #[serde(default)]
    pub unit_check: Option<UnitCheck>,
    #[serde(default)]
    pub tolerances: Tolerances,
    #[serde(default)]
    pub parameters: ParametersSpec,
    #[serde(default)]
    pub display: DisplaySpec,
}

pub fn is_hex_color(text: &str) -> bool {
    text.len() == 7 && text.starts_with('#') && text[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

impl Profile {
    pub fn from_yaml(text: &str) -> std::result::Result<Profile, String> {
        let profile: Profile = serde_yaml_ng::from_str(text).map_err(|e| e.to_string())?;
        let id_ok = !profile.id.is_empty()
            && profile
                .id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
        if !id_ok {
            return Err("id : minuscules, chiffres et « _ » uniquement".into());
        }
        if profile.detect.required_keys.is_empty() {
            return Err("detect.required_keys ne peut pas être vide".into());
        }
        let grid = &profile.grid;
        if grid.origin == Origin::Labels && profile.layout.labels != Labels::Both {
            return Err("origin: labels exige layout.labels: both".into());
        }
        if grid.origin == Origin::Header
            && (grid.scan_origin.is_none() || grid.index_origin.is_none())
        {
            return Err("origin: header exige scan_origin et index_origin".into());
        }
        let thresholds = &profile.display.thresholds;
        if thresholds.len() > 3 || thresholds.iter().any(|t| !is_hex_color(&t.color)) {
            return Err("display.thresholds : 3 seuils au plus, couleurs au format #rrggbb".into());
        }
        Ok(profile)
    }
}

const BUILTIN: [&str; 3] = [
    include_str!("../assets/profiles/mantis_depth.yaml"),
    include_str!("../assets/profiles/omniscan_amplitude.yaml"),
    include_str!("../assets/profiles/omniscan_thickness.yaml"),
];

/// Profils dans l'ordre de chargement ; un identifiant répété remplace le précédent.
pub type Profiles = Vec<Arc<Profile>>;

pub fn find<'a>(profiles: &'a Profiles, id: &str) -> Option<&'a Arc<Profile>> {
    profiles.iter().find(|p| p.id == id)
}

fn insert(profiles: &mut Profiles, profile: Profile) {
    match profiles.iter_mut().find(|p| p.id == profile.id) {
        Some(slot) => *slot = Arc::new(profile),
        None => profiles.push(Arc::new(profile)),
    }
}

fn yaml_files(directory: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|p| p.extension().is_some_and(|e| e == "yaml" || e == "yml"))
        .collect();
    files.sort();
    files
}

fn load_file(path: &Path) -> Result<Profile> {
    let invalid =
        |e: String| Error::Profile(format!("Profil invalide « {} » : {e}", path.display()));
    let text = std::fs::read_to_string(path).map_err(|e| invalid(e.to_string()))?;
    Profile::from_yaml(&text).map_err(invalid)
}

/// Profils livrés, puis ceux de l'utilisateur, puis ceux des dossiers demandés.
/// Un profil invalide du dossier utilisateur est signalé au journal ; dans un dossier
/// demandé explicitement, il provoque une erreur.
pub fn load_profiles(extra: &[PathBuf]) -> Result<Profiles> {
    let mut profiles = Profiles::new();
    for text in BUILTIN {
        let profile = Profile::from_yaml(text).map_err(Error::Profile)?;
        insert(&mut profiles, profile);
    }
    let mut user = vec![crate::user_data_dir().join("profiles")];
    if let Some(directory) = std::env::var_os("DEEPSCAN_PROFILES").filter(|v| !v.is_empty()) {
        user.push(directory.into());
    }
    for path in user.iter().flat_map(|d| yaml_files(d)) {
        match load_file(&path) {
            Ok(profile) => insert(&mut profiles, profile),
            Err(error) => crate::log("WARNING", &error.to_string()),
        }
    }
    for directory in extra {
        if !directory.is_dir() {
            return Err(Error::Profile(format!(
                "Dossier de profils introuvable : {}",
                directory.display()
            )));
        }
        for path in yaml_files(directory) {
            insert(&mut profiles, load_file(&path)?);
        }
    }
    Ok(profiles)
}
