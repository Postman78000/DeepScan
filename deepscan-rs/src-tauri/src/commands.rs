//! Commandes appelées par l'interface. Toute la logique reste dans `deepscan-core`.
//! Les gros tableaux (valeurs, pixels, maillage) sont transmis en binaire.

use deepscan_core::export::image::export_image;
use deepscan_core::export::mesh::{export_obj, export_stl, vertex_colors};
use deepscan_core::export::pdf::{export_pdf, ReportInfo};
use deepscan_core::export::step::{export_step, StepOptions};
use deepscan_core::export::tables::{export_csv, export_json, CsvStyle};
use deepscan_core::palette::{load_palette as read_palette, Rgb, BUILTIN_NAMES};
use deepscan_core::processing::colors::{color_range, colorize, display_grid, quantity_label};
use deepscan_core::processing::isolines::{isolines, Isoline};
use deepscan_core::processing::statistics::{compute_statistics, Rect, Statistics};
use deepscan_core::processing::surface::{build_mesh, MeshOptions};
use deepscan_core::profile::{load_profiles, Profiles};
use deepscan_core::validation::Issue;
use deepscan_core::{load_cscan, CScan, LoadResult, ViewSettings};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::ipc::Response;
use tauri::State;

const MAX_ISOLINE_POINTS: usize = 400_000;

pub struct AppState {
    profiles: Profiles,
    loaded: Mutex<Option<Arc<LoadResult>>>,
}

impl AppState {
    pub fn new() -> deepscan_core::Result<AppState> {
        Ok(AppState {
            profiles: load_profiles(&[])?,
            loaded: Mutex::new(None),
        })
    }

    fn current(&self) -> Result<Arc<LoadResult>, String> {
        self.loaded
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
            .ok_or_else(|| "Aucun fichier ouvert".to_string())
    }
}

/// Une erreur, même un défaut interne, devient un message : l'application ne s'arrête pas.
fn guard<T>(task: impl FnOnce() -> deepscan_core::Result<T>) -> Result<T, String> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(task)) {
        Ok(result) => result.map_err(|e| {
            deepscan_core::log("WARNING", &e.to_string());
            e.to_string()
        }),
        Err(_) => Err("[E99] Erreur inattendue ; détails dans le journal".to_string()),
    }
}

fn scan_of(result: &LoadResult) -> &CScan {
    // Seuls les fichiers acceptés sont conservés dans l'état.
    result.scan.as_ref().expect("fichier accepté")
}

// --- Démarrage ----------------------------------------------------------------------------

#[derive(Serialize)]
pub struct ProfileInfo {
    id: String,
    label: String,
}

#[derive(Serialize)]
pub struct Startup {
    version: &'static str,
    profiles: Vec<ProfileInfo>,
    palettes: Vec<&'static str>,
    /// Fichier passé sur la ligne de commande (ouverture par glisser sur l'icône).
    file: Option<String>,
    /// `--capture DOSSIER` : contrôle automatique de bon fonctionnement de l'interface.
    capture: Option<String>,
}

#[tauri::command]
pub fn startup(state: State<'_, AppState>) -> Startup {
    let mut arguments = std::env::args().skip(1);
    let (mut file, mut capture) = (None, None);
    while let Some(argument) = arguments.next() {
        if argument == "--capture" {
            capture = arguments.next();
        } else if !argument.starts_with('-') {
            file = Some(argument);
        }
    }
    Startup {
        version: deepscan_core::VERSION,
        profiles: state
            .profiles
            .iter()
            .map(|p| ProfileInfo {
                id: p.id.clone(),
                label: p.label.clone(),
            })
            .collect(),
        palettes: BUILTIN_NAMES.to_vec(),
        file,
        capture,
    }
}

// --- Lecture ------------------------------------------------------------------------------

#[derive(Serialize)]
pub struct IssueView {
    #[serde(flatten)]
    issue: Issue,
    label: String,
}

#[derive(Serialize)]
pub struct ScanInfo {
    profile_label: String,
    quantity: String,
    quantity_label: String,
    unit: String,
    scan: Vec<f64>,
    index: Vec<f64>,
    scan_step: f64,
    index_step: f64,
    has_saturation: bool,
    data_min: f64,
    data_max: f64,
}

#[derive(Serialize)]
pub struct Opened {
    file_name: String,
    path: String,
    issues: Vec<IssueView>,
    metadata: Vec<(String, String)>,
    /// Absent quand le fichier est refusé : le précédent reste alors ouvert.
    scan: Option<ScanInfo>,
    settings: Option<ViewSettings>,
}

#[tauri::command(async)]
pub fn open_file(
    state: State<'_, AppState>,
    path: PathBuf,
    profile_id: Option<String>,
) -> Result<Opened, String> {
    guard(|| {
        let result = load_cscan(&path, &state.profiles, profile_id.as_deref());
        let info = result.scan.as_ref().map(|scan| {
            let (data_min, data_max) = scan.data_range().unwrap_or((0.0, 0.0));
            ScanInfo {
                profile_label: scan.profile.label.clone(),
                quantity: scan.quantity.clone(),
                quantity_label: quantity_label(&scan.quantity),
                unit: scan.unit.clone(),
                scan: scan.scan.clone(),
                index: scan.index.clone(),
                scan_step: scan.scan_step,
                index_step: scan.index_step,
                has_saturation: scan.saturated.is_some(),
                data_min,
                data_max,
            }
        });
        let opened = Opened {
            file_name: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            path: path.to_string_lossy().into_owned(),
            issues: result
                .report
                .issues
                .iter()
                .map(|i| IssueView {
                    label: i.level.label(),
                    issue: i.clone(),
                })
                .collect(),
            metadata: result.metadata.clone(),
            settings: result.scan.as_ref().map(ViewSettings::for_scan),
            scan: info,
        };
        if result.scan.is_some() {
            *state.loaded.lock().unwrap_or_else(|p| p.into_inner()) = Some(Arc::new(result));
        }
        Ok(opened)
    })
}

/// Valeurs en `f64` petit-boutiste, puis un octet de saturation par cellule si disponible.
#[tauri::command(async)]
pub fn grid(state: State<'_, AppState>) -> Result<Response, String> {
    let result = state.current()?;
    let scan = scan_of(&result);
    let mut bytes: Vec<u8> = scan.values.iter().flat_map(|v| v.to_le_bytes()).collect();
    if let Some(saturated) = &scan.saturated {
        bytes.extend(saturated.iter().map(|&s| u8::from(s)));
    }
    Ok(Response::new(bytes))
}

// --- Affichage ----------------------------------------------------------------------------

#[derive(Serialize)]
pub struct ViewData {
    low: f64,
    high: f64,
    unit: String,
    label: String,
    is_loss: bool,
    palette: Vec<Rgb>,
    isolines: Vec<Isoline>,
    isolines_too_dense: bool,
    /// Étendue à cadrer : zone mesurée si le recadrage est demandé, sinon la carte.
    extent: [f64; 4],
}

#[tauri::command(async)]
pub fn view(state: State<'_, AppState>, settings: ViewSettings) -> Result<ViewData, String> {
    let result = state.current()?;
    let scan = scan_of(&result);
    guard(|| {
        settings.validate()?;
        let palette = read_palette(&settings.palette)?;
        let grid = display_grid(scan, &settings);
        let (low, high) = color_range(scan, &settings);
        let mut lines = if settings.isolines.enabled {
            isolines(scan, &settings, &grid.values)
        } else {
            Vec::new()
        };
        let points: usize = lines.iter().flat_map(|l| &l.paths).map(Vec::len).sum();
        let too_dense = points > MAX_ISOLINE_POINTS;
        if too_dense {
            lines.clear();
        }
        let extent = if settings.crop_to_measured {
            scan.cropped_to_measured().extent()
        } else {
            scan.extent()
        };
        Ok(ViewData {
            low,
            high,
            unit: grid.unit,
            label: grid.label,
            is_loss: grid.is_loss,
            palette,
            isolines: lines,
            isolines_too_dense: too_dense,
            extent,
        })
    })
}

/// Image RGBA de la grille, un pixel par cellule, ligne 0 = Index le plus bas.
#[tauri::command(async)]
pub fn pixels(state: State<'_, AppState>, settings: ViewSettings) -> Result<Response, String> {
    let result = state.current()?;
    let scan = scan_of(&result);
    guard(|| {
        settings.validate()?;
        let palette = read_palette(&settings.palette)?;
        Ok(Response::new(colorize(scan, scan, &settings, &palette)))
    })
}

#[tauri::command(async)]
pub fn statistics(
    state: State<'_, AppState>,
    settings: ViewSettings,
    region: Option<Rect>,
) -> Result<Statistics, String> {
    let result = state.current()?;
    guard(|| {
        settings.validate()?;
        Ok(compute_statistics(scan_of(&result), &settings, region))
    })
}

/// `u32` sommets, `u32` triangles, positions `f32`, couleurs RGBA, indices `u32`.
#[tauri::command(async)]
pub fn mesh(
    state: State<'_, AppState>,
    settings: ViewSettings,
    solid: bool,
) -> Result<Response, String> {
    let result = state.current()?;
    let scan = scan_of(&result);
    guard(|| {
        settings.validate()?;
        let options = MeshOptions {
            inverted: settings.z_inverted,
            exaggeration: Some(settings.z_exaggeration),
            solid,
            filled: false,
        };
        let mesh = build_mesh(scan, options)?;
        let colors = vertex_colors(scan, &settings, &mesh)?;
        let mut bytes = Vec::with_capacity(8 + mesh.vertices.len() * 16 + mesh.faces.len() * 12);
        bytes.extend((mesh.vertices.len() as u32).to_le_bytes());
        bytes.extend((mesh.faces.len() as u32).to_le_bytes());
        bytes.extend(
            mesh.vertices
                .iter()
                .flatten()
                .flat_map(|&v| (v as f32).to_le_bytes()),
        );
        bytes.extend(colors.iter().flat_map(|&[r, g, b]| [r, g, b, 255]));
        bytes.extend(mesh.faces.iter().flatten().flat_map(|i| i.to_le_bytes()));
        Ok(Response::new(bytes))
    })
}

// --- Réglages -----------------------------------------------------------------------------

#[tauri::command]
pub fn default_settings(state: State<'_, AppState>) -> Result<ViewSettings, String> {
    let result = state.current()?;
    Ok(ViewSettings::for_scan(scan_of(&result)))
}

#[tauri::command(async)]
pub fn save_preset(
    state: State<'_, AppState>,
    path: PathBuf,
    settings: ViewSettings,
) -> Result<(), String> {
    let result = state.current()?;
    guard(|| deepscan_core::settings::save_preset(&settings, scan_of(&result), &path))
}

#[tauri::command(async)]
pub fn load_preset(state: State<'_, AppState>, path: PathBuf) -> Result<ViewSettings, String> {
    let result = state.current()?;
    guard(|| deepscan_core::settings::load_preset(&path, scan_of(&result)))
}

#[tauri::command(async)]
pub fn check_palette(name: String) -> Result<(), String> {
    guard(|| read_palette(&name).map(|_| ()))
}

// --- Exports ------------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Image,
    Csv,
    Json,
    Obj,
    Stl,
    Step,
}

#[derive(Deserialize)]
pub struct ExportOptions {
    ppm: f64,
    csv_style: CsvStyle,
    solid: bool,
    filled: bool,
    degree: usize,
}

#[tauri::command(async)]
pub fn export(
    state: State<'_, AppState>,
    kind: Kind,
    path: PathBuf,
    settings: ViewSettings,
    options: ExportOptions,
) -> Result<(), String> {
    let result = state.current()?;
    let scan = scan_of(&result);
    guard(|| {
        settings.validate()?;
        match kind {
            Kind::Image => export_image(scan, &settings, &path, options.ppm),
            Kind::Csv => export_csv(scan, &settings, &path, options.csv_style),
            Kind::Json => {
                let stats = compute_statistics(scan, &settings, None);
                export_json(&result, &path, Some(&settings), Some(&stats))
            }
            Kind::Obj => {
                export_obj(scan, &settings, &path, options.solid, options.filled).map(|_| ())
            }
            Kind::Stl => {
                export_stl(scan, &settings, &path, options.solid, options.filled).map(|_| ())
            }
            Kind::Step => export_step(
                scan,
                &settings,
                &path,
                StepOptions {
                    solid: options.solid,
                    filled: options.filled,
                    degree: options.degree,
                },
            ),
        }
    })
}

#[tauri::command(async)]
pub fn report(
    state: State<'_, AppState>,
    path: PathBuf,
    settings: ViewSettings,
    info: ReportInfo,
) -> Result<(), String> {
    let result = state.current()?;
    guard(|| export_pdf(&result, &settings, &path, &info))
}

fn write_png(path: &Path, data: &[u8]) -> Result<(), String> {
    let is_png = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"));
    if !is_png || !data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err("Seule une image PNG peut être enregistrée".into());
    }
    std::fs::write(path, data).map_err(|e| e.to_string())
}

/// Capture de la vue 3D.
#[tauri::command(async)]
pub fn save_png(path: PathBuf, data: Vec<u8>) -> Result<(), String> {
    write_png(&path, &data)
}

/// Fin du contrôle `--capture` : écrit les images et le compte rendu, puis quitte.
/// Sans effet si l'application n'a pas été lancée avec `--capture`.
#[tauri::command(async)]
pub fn capture_done(
    app: tauri::AppHandle,
    images: Vec<(String, Vec<u8>)>,
    summary: String,
    success: bool,
) -> Result<(), String> {
    let arguments: Vec<String> = std::env::args().collect();
    let directory = arguments
        .iter()
        .position(|a| a == "--capture")
        .and_then(|i| arguments.get(i + 1))
        .map(PathBuf::from)
        .ok_or("Mode capture inactif")?;
    std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    for (name, data) in images {
        let name = Path::new(&name)
            .file_name()
            .ok_or("Nom invalide")?
            .to_owned();
        write_png(&directory.join(name), &data)?;
    }
    std::fs::write(directory.join("compte_rendu.txt"), summary).map_err(|e| e.to_string())?;
    app.exit(if success { 0 } else { 1 });
    Ok(())
}
