//! Ligne de commande : validate, render, export, report, profiles.
//! Codes de sortie : 0 succès ; 1 au moins un fichier refusé ; 2 erreur d'usage ou d'export.

use clap::{Args, Parser, Subcommand, ValueEnum};
use deepscan_core::export::image::export_image;
use deepscan_core::export::mesh::{export_obj, export_stl};
use deepscan_core::export::output_path;
use deepscan_core::export::pdf::{export_pdf, Annotation, Orientation, ReportInfo};
use deepscan_core::export::step::{export_step, StepOptions};
use deepscan_core::export::tables::{export_csv, export_json, CsvStyle};
use deepscan_core::processing::statistics::{compute_statistics, Rect};
use deepscan_core::profile::{load_profiles, Direction, RangeMode, Threshold};
use deepscan_core::settings::load_preset;
use deepscan_core::{load_cscan, Error, LoadResult, Result, ViewSettings};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "deepscan-cli", version, about = "Traitement de C-scans")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

// Une seule valeur de ce type existe, lue au démarrage : la taille des variantes est sans effet.
#[allow(clippy::large_enum_variant)]
#[derive(Subcommand)]
enum Command {
    /// Valider des fichiers
    Validate {
        #[command(flatten)]
        input: Input,
        /// Dossier où écrire un rapport JSON par fichier
        #[arg(long, value_name = "DOSSIER")]
        json: Option<PathBuf>,
    },
    /// Carte en image
    Render {
        #[command(flatten)]
        input: Input,
        #[command(flatten)]
        view: View,
        #[arg(long, value_enum, default_value_t = ImageFormat::Png)]
        format: ImageFormat,
        /// Résolution en pixels par mm
        #[arg(long, default_value_t = 4.0)]
        ppm: f64,
    },
    /// Exports
    Export {
        #[command(flatten)]
        input: Input,
        #[command(flatten)]
        view: View,
        /// Liste parmi png,tiff,jpg,csv,json,obj,stl,step
        #[arg(long, value_enum, value_delimiter = ',', required = true)]
        format: Vec<Format>,
        #[arg(long, default_value_t = 4.0)]
        ppm: f64,
        #[arg(long, value_enum, default_value_t = Style::Fr)]
        csv_style: Style,
        /// STL, OBJ, STEP : solide fermé
        #[arg(long)]
        solid: bool,
        /// Boucher les zones sans mesure
        #[arg(long)]
        fill_holes: bool,
        /// 1 : exact (défaut) ; 3 : lisse, peut dépasser les mesures
        #[arg(long, default_value_t = 1)]
        step_degree: usize,
    },
    /// Rapport PDF
    Report {
        #[command(flatten)]
        input: Input,
        #[command(flatten)]
        view: View,
        #[command(flatten)]
        report: ReportArgs,
    },
    /// Lister les profils
    Profiles {
        #[arg(long)]
        profiles_dir: Vec<PathBuf>,
    },
}

#[derive(Args)]
struct Input {
    /// Fichiers C-scan (traitement par lot)
    #[arg(required = true)]
    files: Vec<PathBuf>,
    /// Force un profil au lieu de la détection
    #[arg(long)]
    profile: Option<String>,
    #[arg(long)]
    profiles_dir: Vec<PathBuf>,
}

#[derive(Args)]
struct View {
    /// Dossier de sortie (défaut : à côté du fichier)
    #[arg(short, long)]
    output_dir: Option<PathBuf>,
    /// Préréglage JSON
    #[arg(long)]
    preset: Option<PathBuf>,
    /// Nom fourni, ou fichier .xml / .pal
    #[arg(long)]
    palette: Option<String>,
    #[arg(long, value_enum)]
    range: Option<Range>,
    /// Plage manuelle : minimum
    #[arg(long, allow_hyphen_values = true)]
    min: Option<f64>,
    /// Plage manuelle : maximum
    #[arg(long, allow_hyphen_values = true)]
    max: Option<f64>,
    /// below:2.5[:#ff0000] ou above:… (3 au plus)
    #[arg(long, value_parser = parse_threshold)]
    threshold: Vec<Threshold>,
    /// #rrggbb (défaut : transparent)
    #[arg(long)]
    nodata_color: Option<String>,
    /// Épaisseur nominale (mm)
    #[arg(long)]
    nominal: Option<f64>,
    /// Afficher la perte d'épaisseur
    #[arg(long)]
    loss: bool,
    /// Nombre d'isolignes
    #[arg(long, value_name = "N")]
    isolines: Option<usize>,
    /// Niveaux d'isolignes explicites, séparés par « ; »
    #[arg(long, allow_hyphen_values = true)]
    levels: Option<String>,
    /// Recadrer sur la zone mesurée
    #[arg(long)]
    crop: bool,
}

#[derive(Args)]
struct ReportArgs {
    #[arg(long)]
    title: Option<String>,
    /// N° de rapport
    #[arg(long, default_value = "")]
    number: String,
    #[arg(long, default_value = "")]
    operator: String,
    #[arg(long, default_value = "")]
    client: String,
    /// Ouvrage
    #[arg(long, default_value = "")]
    structure: String,
    /// Repère
    #[arg(long, default_value = "")]
    reference: String,
    #[arg(long, default_value = "")]
    observations: String,
    #[arg(long)]
    logo: Option<PathBuf>,
    /// scan_min,scan_max,index_min,index_max[:texte]
    #[arg(long, value_parser = parse_region, allow_hyphen_values = true)]
    region: Vec<Annotation>,
    #[arg(long)]
    portrait: bool,
    #[arg(long = "no-3d")]
    no_3d: bool,
    #[arg(long)]
    div_x: Option<usize>,
    #[arg(long)]
    div_y: Option<usize>,
    #[arg(long)]
    div_z: Option<usize>,
}

#[derive(Clone, Copy, ValueEnum)]
enum ImageFormat {
    Png,
    Tiff,
    Jpg,
}

#[derive(Clone, Copy, PartialEq, ValueEnum)]
enum Format {
    Png,
    Tiff,
    Jpg,
    Csv,
    Json,
    Obj,
    Stl,
    Step,
}

#[derive(Clone, Copy, ValueEnum)]
enum Style {
    Fr,
    En,
}

#[derive(Clone, Copy, ValueEnum)]
enum Range {
    Auto,
    Header,
}

fn number(text: &str) -> Option<f64> {
    text.trim()
        .replace(',', ".")
        .parse()
        .ok()
        .filter(|v: &f64| v.is_finite())
}

fn parse_threshold(text: &str) -> std::result::Result<Threshold, String> {
    let invalid = || format!("seuil invalide « {text} » (attendu below:2.5[:#ff0000] ou above:…)");
    let parts: Vec<&str> = text.split(':').collect();
    if !(2..=3).contains(&parts.len()) {
        return Err(invalid());
    }
    let direction = match parts[0] {
        "below" => Direction::Below,
        "above" => Direction::Above,
        _ => return Err(invalid()),
    };
    let color = parts
        .get(2)
        .map_or("#ff0000".to_string(), |s| s.to_string());
    if !deepscan_core::profile::is_hex_color(&color) {
        return Err(invalid());
    }
    Ok(Threshold {
        value: number(parts[1]).ok_or_else(invalid)?,
        direction,
        color,
    })
}

fn parse_region(text: &str) -> std::result::Result<Annotation, String> {
    let (coordinates, comment) = text.split_once(':').unwrap_or((text, ""));
    let values: Option<Vec<f64>> = coordinates
        .split(',')
        .map(|v| v.trim().parse().ok())
        .collect();
    match values.as_deref() {
        Some(&[a, b, c, d]) if a < b && c < d => Ok(Annotation {
            rect: Rect {
                scan_min: a,
                scan_max: b,
                index_min: c,
                index_max: d,
            },
            comment: comment.to_string(),
        }),
        _ => Err(format!(
            "zone invalide « {text} » (attendu scan_min,scan_max,index_min,index_max[:texte])"
        )),
    }
}

fn settings_for(result: &LoadResult, view: &View) -> Result<ViewSettings> {
    let scan = result.scan.as_ref().expect("fichier accepté");
    let mut settings = match &view.preset {
        Some(path) => load_preset(path, scan)?,
        None => ViewSettings::for_scan(scan),
    };
    if let Some(palette) = &view.palette {
        settings.palette = palette.clone();
    }
    match view.range {
        Some(Range::Auto) => settings.color_range = RangeMode::Auto,
        Some(Range::Header) => settings.color_range = RangeMode::Header,
        None => {}
    }
    if view.min.is_some() || view.max.is_some() {
        settings.color_range = RangeMode::Manual;
        settings.vmin = view.min;
        settings.vmax = view.max;
    }
    if !view.threshold.is_empty() {
        settings.thresholds = view.threshold.clone();
    }
    if let Some(color) = &view.nodata_color {
        settings.nodata_color = Some(color.clone());
    }
    if let Some(nominal) = view.nominal {
        settings.nominal_thickness = Some(nominal);
    }
    settings.display_loss |= view.loss;
    if let Some(count) = view.isolines {
        settings.isolines.enabled = true;
        settings.isolines.count = count;
    }
    if let Some(levels) = &view.levels {
        let values: Option<Vec<f64>> = levels.split(';').map(number).collect();
        settings.isolines.enabled = true;
        settings.isolines.values =
            Some(values.ok_or_else(|| Error::Settings("Niveaux d'isolignes invalides".into()))?);
    }
    settings.crop_to_measured |= view.crop;
    settings.validate()?;
    if settings.display_loss
        && (scan.quantity != "thickness" || settings.nominal_thickness.is_none())
    {
        return Err(Error::Settings(
            "--loss demande un C-scan d'épaisseur et une épaisseur nominale (--nominal)".into(),
        ));
    }
    Ok(settings)
}

fn written(path: &Path) {
    println!("  écrit : {}", path.display());
}

struct ExportArgs<'a> {
    view: &'a View,
    formats: &'a [Format],
    ppm: f64,
    style: CsvStyle,
    solid: bool,
    filled: bool,
    degree: usize,
}

fn export_one(result: &LoadResult, args: &ExportArgs) -> Result<()> {
    let scan = result.scan.as_ref().expect("fichier accepté");
    let settings = settings_for(result, args.view)?;
    let target = |suffix: &str, kind: &str| {
        output_path(&result.path, args.view.output_dir.as_deref(), suffix, kind)
    };
    for format in args.formats {
        let files = match format {
            Format::Png | Format::Tiff | Format::Jpg => {
                let suffix = match format {
                    Format::Png => ".png",
                    Format::Tiff => ".tiff",
                    _ => ".jpg",
                };
                let path = target(suffix, "carte");
                export_image(scan, &settings, &path, args.ppm)?;
                vec![path]
            }
            Format::Csv => {
                let path = target(".csv", "grille");
                export_csv(scan, &settings, &path, args.style)?;
                vec![path]
            }
            Format::Json => {
                let path = target(".json", "rapport");
                let stats = compute_statistics(scan, &settings, None);
                export_json(result, &path, Some(&settings), Some(&stats))?;
                vec![path]
            }
            Format::Obj => export_obj(
                scan,
                &settings,
                &target(".obj", ""),
                args.solid,
                args.filled,
            )?,
            Format::Stl => export_stl(
                scan,
                &settings,
                &target(".stl", ""),
                args.solid,
                args.filled,
            )?,
            Format::Step => {
                let path = target(".step", "");
                let options = StepOptions {
                    solid: args.solid,
                    filled: args.filled,
                    degree: args.degree,
                };
                export_step(scan, &settings, &path, options)?;
                vec![path]
            }
        };
        files.iter().for_each(|f| written(f));
    }
    Ok(())
}

fn report_one(result: &LoadResult, view: &View, args: &ReportArgs) -> Result<()> {
    let mut info = ReportInfo {
        report_number: args.number.clone(),
        operator: args.operator.clone(),
        client: args.client.clone(),
        structure: args.structure.clone(),
        reference: args.reference.clone(),
        observations: args.observations.clone(),
        logo: args.logo.clone(),
        annotations: args.region.clone(),
        orientation: if args.portrait {
            Orientation::Portrait
        } else {
            Orientation::Landscape
        },
        include_3d: !args.no_3d,
        div_x: args.div_x,
        div_y: args.div_y,
        div_z: args.div_z,
        ..ReportInfo::default()
    };
    if let Some(title) = &args.title {
        info.title = title.clone();
    }
    let path = output_path(&result.path, view.output_dir.as_deref(), ".pdf", "rapport");
    export_pdf(result, &settings_for(result, view)?, &path, &info)?;
    written(&path);
    Ok(())
}

fn print_report(result: &LoadResult) {
    let state = if result.scan.is_some() {
        "ACCEPTÉ"
    } else {
        "REFUSÉ"
    };
    let profile = result
        .report
        .profile_id
        .as_ref()
        .map(|p| format!(" [{p}]"))
        .unwrap_or_default();
    println!("{} : {state}{profile}", result.path.display());
    for issue in &result.report.issues {
        println!("  {issue}");
    }
}

type Action<'a> = dyn Fn(&LoadResult) -> Result<()> + 'a;

fn process(input: &Input, output_dir: Option<&Path>, action: &Action) -> Result<u8> {
    let profiles = load_profiles(&input.profiles_dir)?;
    let (mut rejected, mut failed) = (0, 0);
    let mut stems = HashSet::new();
    for path in &input.files {
        // Deux sources de même nom écriraient les mêmes fichiers dans un dossier commun.
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if output_dir.is_some() && !stems.insert(stem) {
            eprintln!(
                "{} : ignoré, un autre fichier du lot porte le même nom",
                path.display()
            );
            failed += 1;
            continue;
        }
        let result = load_cscan(path, &profiles, input.profile.as_deref());
        print_report(&result);
        // `validate` écrit son rapport JSON même pour un fichier refusé.
        if let Err(error) = action(&result) {
            eprintln!("  échec : {error}");
            failed += 1;
        }
        rejected += u32::from(result.scan.is_none());
    }
    Ok(if failed > 0 {
        2
    } else if rejected > 0 {
        1
    } else {
        0
    })
}

fn run(command: Command) -> Result<u8> {
    match command {
        Command::Profiles { profiles_dir } => {
            for profile in load_profiles(&profiles_dir)? {
                println!("{:24} {} ({})", profile.id, profile.label, profile.unit);
            }
            Ok(0)
        }
        Command::Validate { input, json } => process(&input, json.as_deref(), &|result| {
            if let Some(directory) = &json {
                let path = output_path(&result.path, Some(directory), ".json", "rapport");
                export_json(result, &path, None, None)?;
                written(&path);
            }
            Ok(())
        }),
        Command::Render {
            input,
            view,
            format,
            ppm,
        } => {
            let formats = [match format {
                ImageFormat::Png => Format::Png,
                ImageFormat::Tiff => Format::Tiff,
                ImageFormat::Jpg => Format::Jpg,
            }];
            process(
                &input,
                view.output_dir.as_deref(),
                &|result| match result.scan {
                    None => Ok(()),
                    Some(_) => export_one(
                        result,
                        &ExportArgs {
                            view: &view,
                            formats: &formats,
                            ppm,
                            style: CsvStyle::Fr,
                            solid: false,
                            filled: false,
                            degree: 1,
                        },
                    ),
                },
            )
        }
        Command::Export {
            input,
            view,
            format,
            ppm,
            csv_style,
            solid,
            fill_holes,
            step_degree,
        } => {
            let style = match csv_style {
                Style::Fr => CsvStyle::Fr,
                Style::En => CsvStyle::En,
            };
            process(
                &input,
                view.output_dir.as_deref(),
                &|result| match result.scan {
                    None => Ok(()),
                    Some(_) => export_one(
                        result,
                        &ExportArgs {
                            view: &view,
                            formats: &format,
                            ppm,
                            style,
                            solid,
                            filled: fill_holes,
                            degree: step_degree,
                        },
                    ),
                },
            )
        }
        Command::Report {
            input,
            view,
            report,
        } => process(
            &input,
            view.output_dir.as_deref(),
            &|result| match result.scan {
                None => Ok(()),
                Some(_) => report_one(result, &view, &report),
            },
        ),
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli.command) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("Erreur : {error}");
            ExitCode::from(2)
        }
    }
}
