mod common;

use common::*;
use deepscan_core::export::image::{export_image, render_image};
use deepscan_core::export::mesh::{export_obj, export_stl};
use deepscan_core::export::pdf::{export_pdf, Annotation, Orientation, ReportInfo};
use deepscan_core::export::step::{build_step, StepOptions, Surface};
use deepscan_core::export::tables::{export_csv, export_json, CsvStyle};
use deepscan_core::processing::statistics::{compute_statistics, Rect};
use deepscan_core::profile::{Direction, Threshold};
use deepscan_core::textio::parse_number;
use deepscan_core::ViewSettings;

/// Non-régression visuelle : comparaison aux images de référence de `testdata/reference`.
#[test]
fn rendering_matches_the_reference_images_pixel_for_pixel() {
    for name in NAMES {
        let scan = scan(name);
        let image = render_image(&scan, &ViewSettings::for_scan(&scan), 1.0, true).unwrap();
        let reference = image::open(data_dir().join(format!("reference/{name}.png")))
            .unwrap()
            .to_rgba8();
        assert_eq!(
            (image.width as u32, image.height as u32),
            (reference.width(), reference.height()),
            "{name}"
        );
        let different = image
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .zip(reference.as_raw().as_chunks::<4>().0)
            // La couleur d'un pixel entièrement transparent ne se voit pas.
            .filter(|(a, b)| a != b && !(a[3] == 0 && b[3] == 0))
            .count();
        assert_eq!(different, 0, "{name} : {different} pixels différents");
    }
}

#[test]
fn image_formats_proportions_and_metadata() {
    let scan = scan("mantis");
    let settings = ViewSettings::for_scan(&scan);
    let directory = tempfile::tempdir().unwrap();
    for extension in ["png", "tiff", "jpg"] {
        let path = directory.path().join(format!("carte.{extension}"));
        export_image(&scan, &settings, &path, 3.0).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let hash = scan.source_sha256.as_bytes();
        assert!(
            bytes.windows(hash.len()).any(|w| w == hash),
            "{extension} : empreinte absente"
        );
        if extension != "tiff" {
            let decoded = image::load_from_memory(&bytes).unwrap();
            // Proportions exactes malgré les pas non entiers.
            let expected = |n: f64, step: f64| (n * step * 3.0).round() as u32;
            assert_eq!(decoded.width(), expected(244.0, scan.scan_step));
            assert_eq!(decoded.height(), expected(188.0, scan.index_step));
        }
    }
    let mut cropped = settings.clone();
    cropped.crop_to_measured = true;
    cropped.isolines.enabled = true;
    let full = render_image(&scan, &settings, 1.0, true).unwrap();
    assert!(render_image(&scan, &cropped, 1.0, true).unwrap().width < full.width);
    for (name, ppm) in [
        ("a.bmp", 1.0),
        ("a.png", 0.0),
        ("a.png", 500.0),
        ("a.png", f64::NAN),
    ] {
        assert!(export_image(&scan, &settings, &directory.path().join(name), ppm).is_err());
    }
    let source = scan.source_path.clone().unwrap();
    assert!(
        export_csv(&scan, &settings, &source, CsvStyle::Fr).is_err(),
        "source protégée"
    );
}

#[test]
fn csv_roundtrip() {
    let scan = scan("omni_amplitude");
    let directory = tempfile::tempdir().unwrap();
    for style in [CsvStyle::Fr, CsvStyle::En] {
        let path = directory.path().join("g.csv");
        export_csv(&scan, &ViewSettings::for_scan(&scan), &path, style).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with('\u{feff}') && text.contains(&scan.source_sha256));
        let delimiter = if style == CsvStyle::Fr { ';' } else { ',' };
        let rows: Vec<Vec<&str>> = text
            .trim_start_matches('\u{feff}')
            .lines()
            .filter(|l| !l.starts_with('#'))
            .map(|l| l.split(delimiter).collect())
            .collect();
        let (n_rows, n_cols) = scan.shape();
        assert_eq!(rows.len(), n_rows + 1);
        for (k, row) in rows[1..].iter().enumerate() {
            for col in 0..n_cols {
                let value = parse_number(row[col + 1]).unwrap_or(f64::NAN);
                let expected = scan.value(n_rows - 1 - k, col);
                assert!(value == expected || (value.is_nan() && expected.is_nan()));
            }
        }
    }
}

#[test]
fn json_report() {
    let result = load("omni_thickness");
    let scan = result.scan.as_ref().unwrap();
    let settings = ViewSettings::for_scan(scan);
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("r.json");
    let stats = compute_statistics(scan, &settings, None);
    export_json(&result, &path, Some(&settings), Some(&stats)).unwrap();
    let document: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(document["schema"], "deepscan.report");
    assert_eq!(document["validation"]["accepted"], true);
    assert_eq!(document["statistics"]["measured"], 228716);
    assert!(export_json(&result, &result.path, None, None).is_err());
}

#[test]
fn mesh_files() {
    let scan = small(&[
        vec!["1", "2", "3"],
        vec!["1", "2", "3"],
        vec!["1", "2", "---"],
    ]);
    let mut settings = ViewSettings::for_scan(&scan);
    settings.thresholds = vec![Threshold {
        value: 10.0,
        direction: Direction::Below,
        color: "#00ff00".into(),
    }];
    let directory = tempfile::tempdir().unwrap();
    let files = export_obj(
        &scan,
        &settings,
        &directory.path().join("o.obj"),
        true,
        false,
    )
    .unwrap();
    let object = std::fs::read_to_string(&files[0]).unwrap();
    let materials = std::fs::read_to_string(&files[1]).unwrap();
    assert!(!object.to_lowercase().contains("nan") && object.contains("mtllib o.mtl"));
    assert!(
        materials.contains("Kd 0.0000 1.0000 0.0000"),
        "couleur du seuil"
    );
    assert!(
        materials.contains("Kd 0.6275 0.6275 0.6275"),
        "base et flancs gris"
    );
    let files = export_stl(
        &scan,
        &settings,
        &directory.path().join("s.stl"),
        true,
        false,
    )
    .unwrap();
    let bytes = std::fs::read(&files[0]).unwrap();
    let count = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
    assert_eq!(bytes.len(), 84 + 50 * count);
    assert!(std::fs::read_to_string(&files[1])
        .unwrap()
        .contains(&scan.source_sha256));
}

/// Contrôle de la syntaxe et des références. La validité géométrique B-Rep n'est pas contrôlée
/// ici : elle demande l'ouverture du fichier dans un logiciel CAO.
fn check_step_syntax(content: &str) {
    assert!(content.starts_with("ISO-10303-21;") && content.ends_with("END-ISO-10303-21;\n"));
    assert!(
        content.contains("B_SPLINE_SURFACE_WITH_KNOTS") && content.contains("AUTOMOTIVE_DESIGN")
    );
    assert!(
        !content.contains("TRIANGULATED") && !content.contains("NaN") && !content.contains("inf)")
    );
    let data = &content[content.find("DATA;").unwrap()..];
    let mut defined = 0usize;
    let mut highest = 0usize;
    for line in data.lines().filter(|l| l.starts_with('#')) {
        let (id, body) = line.split_once('=').unwrap();
        defined += 1;
        assert_eq!(id[1..].parse::<usize>().unwrap(), defined);
        for reference in body.split('#').skip(1) {
            let digits: String = reference.chars().take_while(char::is_ascii_digit).collect();
            highest = highest.max(digits.parse().unwrap());
        }
    }
    assert!(highest <= defined);
}

#[test]
fn step_variants() {
    for name in NAMES {
        let scan = scan(name);
        let settings = ViewSettings::for_scan(&scan);
        for degree in [1, 3] {
            for solid in [false, true] {
                for filled in [false, true] {
                    let options = StepOptions {
                        solid,
                        filled,
                        degree,
                    };
                    let content = build_step(&scan, &settings, options).unwrap();
                    check_step_syntax(&content);
                    assert!(content.contains(&scan.source_sha256));
                    assert_eq!(content.contains("MANIFOLD_SOLID_BREP"), solid);
                    if filled {
                        let faces = content.matches("=ADVANCED_FACE(").count();
                        assert_eq!(faces, if solid { 6 } else { 1 });
                    }
                }
            }
        }
    }
}

/// Coordonnées des points 3D d'un fichier STEP.
fn step_points(content: &str) -> Vec<[f64; 3]> {
    content
        .lines()
        .filter_map(|l| l.split_once("=CARTESIAN_POINT('',("))
        .filter_map(|(_, rest)| {
            let values: Vec<f64> = rest
                .trim_end_matches([';', ')'])
                .split(',')
                .map(|v| v.parse().unwrap())
                .collect();
            values.try_into().ok()
        })
        .collect()
}

#[test]
fn step_values_downward_keeps_the_part_in_place() {
    let scan = small(&[
        vec!["6", "6", "6"],
        vec!["6", "2", "6"],
        vec!["4", "6", "6"],
    ]);
    let mut settings = ViewSettings::for_scan(&scan);
    let options = StepOptions {
        solid: true,
        ..Default::default()
    };
    for (inverted, low, high) in [(false, 0.0, 6.0), (true, -6.0, 0.0)] {
        settings.z_inverted = inverted;
        let content = build_step(&scan, &settings, options).unwrap();
        check_step_syntax(&content);
        let points = step_points(&content);
        // Le premier point est un pôle ou un sommet, le dernier le repère du modèle.
        let range = |k: usize| {
            points[..points.len() - 1]
                .iter()
                .fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p[k]), b.max(p[k])))
        };
        assert_eq!(range(2), (low, high));
        assert_eq!(range(1), (scan.index[0], scan.index[2]));
        // Chaque mesure reste à sa position Scan et Index.
        let z = if inverted { -4.0 } else { 4.0 };
        assert!(points.contains(&[scan.scan[0], scan.index[0], z]));
    }
}

#[test]
fn step_islands_and_refusals() {
    let mut ring = vec![vec!["3"; 9]; 9];
    for (i, row) in ring.iter_mut().enumerate() {
        for (j, value) in row.iter_mut().enumerate() {
            let hole = (2..7).contains(&i) && (2..7).contains(&j);
            let island = (3..6).contains(&i) && (3..6).contains(&j);
            if hole && !island {
                *value = "---";
            }
        }
    }
    let scan = small(&ring);
    let settings = ViewSettings::for_scan(&scan);
    let content = build_step(
        &scan,
        &settings,
        StepOptions {
            solid: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(content.matches("=MANIFOLD_SOLID_BREP(").count(), 2);
    let bad = StepOptions {
        degree: 2,
        ..Default::default()
    };
    assert!(build_step(&scan, &settings, bad).is_err());
    assert!(build_step(
        &small(&[vec!["1", "2", "3"]]),
        &settings,
        Default::default()
    )
    .is_err());
}

#[test]
fn interpolating_surfaces_pass_through_every_sample() {
    let x: Vec<f64> = (0..23).map(|i| f64::from(i) * 1.0033).collect();
    let y: Vec<f64> = (0..11).map(|j| -4.0 + f64::from(j) * 0.8).collect();
    let z: Vec<f64> = (0..x.len() * y.len())
        .map(|k| ((k * 37 % 101) as f64) / 7.0)
        .collect();
    for degree in [1, 3] {
        let surface = Surface::interpolate(&x, &y, z.clone(), degree);
        for (j, &v) in y.iter().enumerate() {
            for (i, &u) in x.iter().enumerate() {
                assert!(
                    (surface.evaluate(u, v) - z[j * x.len() + i]).abs() < 1e-9,
                    "{degree}"
                );
            }
        }
        // La base d'un solide est placée sous le point le plus bas de la surface.
        let lowest = z.iter().copied().fold(f64::INFINITY, f64::min);
        assert!(surface.minimum() <= lowest);
        if degree == 3 {
            assert!(
                surface.minimum() < lowest - 0.1,
                "le degré 3 dépasse les mesures"
            );
        }
    }
    // Moins de 4 échantillons : le degré retombe à 1.
    let flat = Surface::interpolate(&x[..3], &y[..2], vec![1.0; 6], 3);
    assert!((flat.evaluate(1.5, -3.5) - 1.0).abs() < 1e-12);
}

#[test]
fn pdf_reports() {
    let directory = tempfile::tempdir().unwrap();
    let logo = directory.path().join("logo.png");
    image::RgbaImage::from_pixel(200, 80, image::Rgba([0, 0, 128, 255]))
        .save(&logo)
        .unwrap();
    for name in NAMES {
        let result = load(name);
        let mut settings = ViewSettings::for_scan(result.scan.as_ref().unwrap());
        settings.thresholds = vec![Threshold {
            value: 3.0,
            direction: Direction::Below,
            color: "#ff0000".into(),
        }];
        settings.isolines.enabled = true;
        settings.nodata_color = Some("#808080".into());
        let rect = Rect {
            scan_min: 10.0,
            scan_max: 60.0,
            index_min: 10.0,
            index_max: 60.0,
        };
        for orientation in [Orientation::Landscape, Orientation::Portrait] {
            let info = ReportInfo {
                report_number: "R-1".into(),
                operator: "Opérateur <&> (essai)".into(),
                observations: "ligne 1\nligne ≥ 2 ∞ 漢".into(),
                annotations: vec![Annotation {
                    rect,
                    comment: "x".repeat(20_000),
                }],
                logo: Some(logo.clone()),
                orientation,
                div_x: Some(50),
                div_y: Some(50),
                div_z: Some(51),
                ..ReportInfo::default()
            };
            let path = directory.path().join("r.pdf");
            export_pdf(&result, &settings, &path, &info).unwrap();
            let bytes = std::fs::read(&path).unwrap();
            assert!(bytes.starts_with(b"%PDF") && bytes.len() > 20_000);
        }
    }
    let result = load("mantis");
    let settings = ViewSettings::for_scan(result.scan.as_ref().unwrap());
    let refused = load("ascan_mantis");
    let path = directory.path().join("x.pdf");
    assert!(export_pdf(&refused, &settings, &path, &ReportInfo::default()).is_err());
    let info = ReportInfo {
        logo: Some(directory.path().join("absent.png")),
        ..Default::default()
    };
    assert!(export_pdf(&result, &settings, &path, &info).is_err());
}
