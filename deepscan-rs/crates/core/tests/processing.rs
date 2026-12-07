mod common;

use common::*;
use deepscan_core::palette::{load_palette, BUILTIN_NAMES};
use deepscan_core::processing::colors::*;
use deepscan_core::processing::isolines::{isoline_levels, isolines};
use deepscan_core::processing::statistics::{compute_statistics, Rect};
use deepscan_core::processing::surface::*;
use deepscan_core::profile::{load_profiles, Direction, Profile, RangeMode, Threshold};
use deepscan_core::settings::{load_preset, save_preset};
use deepscan_core::ViewSettings;

fn threshold(value: f64, direction: Direction) -> Threshold {
    Threshold {
        value,
        direction,
        color: "#ff0000".into(),
    }
}

#[test]
fn palettes() {
    for name in BUILTIN_NAMES {
        assert_eq!(load_palette(name).unwrap().len(), 256, "{name}");
    }
    assert!(load_palette("absente").is_err());
    let directory = tempfile::tempdir().unwrap();
    for (name, content) in [
        ("court.pal", "1,2,3,0\n".to_string()),
        ("texte.pal", "abc\n".repeat(256)),
        ("hors.pal", "300,0,0,0\n".repeat(256)),
        ("vide.xml", "<palette/>".to_string()),
        ("casse.xml", "<palette><allColors>".to_string()),
        (
            "attr.xml",
            "<p><allColors><color red='1'/></allColors></p>".to_string(),
        ),
        ("balise.xml", "<allColors><color</allColors>".to_string()),
    ] {
        let path = directory.path().join(name);
        std::fs::write(&path, content).unwrap();
        assert!(load_palette(path.to_str().unwrap()).is_err(), "{name}");
    }
    let path = directory.path().join("ok.pal");
    std::fs::write(&path, "1,2,3,0\r\n".repeat(256)).unwrap();
    assert_eq!(
        load_palette(path.to_str().unwrap()).unwrap()[255],
        [1, 2, 3]
    );
}

#[test]
fn espalette_pal_files() {
    let directory = tempfile::tempdir().unwrap();
    let load = |content: String| {
        let path = directory.path().join("espalette.pal");
        std::fs::write(&path, content).unwrap();
        load_palette(path.to_str().unwrap())
    };
    // « OmniScan Palette V1 Text » : une couleur par ligne, avec un drapeau.
    let text = load(format!(
        "255,0,0,1
{}",
        "0,0,255,0
"
        .repeat(255)
    ))
    .unwrap();
    assert_eq!((text[0], text[255]), ([255, 0, 0], [0, 0, 255]));
    // « OmniScan Palette V2 XML » : même extension, les couleurs spéciales sont ignorées.
    let xml = |count: usize| {
        format!(
            "<?xml version='1.0'?>
<!-- Omniscan palette -->
<Palette><Version>2.0</Version>
             <SpecialColors><Color R=\"9\" G=\"9\" B=\"9\" F=\"\"></Color></SpecialColors>
             <MainColors>{}</MainColors></Palette>",
            "<Color R=\"1\" G=\"2\" B=\"3\" F=\"0\"></Color>
"
            .repeat(count)
        )
    };
    assert_eq!(load(xml(256)).unwrap(), vec![[1, 2, 3]; 256]);
    assert!(load(xml(255)).is_err());
}

#[test]
fn inspected_face_of_a_solid_is_on_top() {
    for name in ["mantis", "omni_thickness"] {
        let scan = scan(name);
        let settings = ViewSettings::for_scan(&scan);
        assert!(settings.z_inverted, "{name}");
        let options = MeshOptions {
            inverted: true,
            solid: true,
            ..Default::default()
        };
        let mesh = build_mesh(&scan, options).unwrap();
        // La face plane (seconde moitié des sommets) est au-dessus de la surface mesurée.
        let (measured, face) = mesh.vertices.split_at(mesh.vertices.len() / 2);
        assert!(
            measured.iter().zip(face).all(|(m, f)| f[2] > m[2]),
            "{name}"
        );
        let highest = measured.iter().map(|v| v[2]).fold(f64::MIN, f64::max);
        let expected = if highest < -1e-3 {
            0.0
        } else {
            highest + BASE_THICKNESS
        };
        assert_eq!(face[0][2], expected, "{name}");
    }
}

#[test]
fn one_range_for_colors_and_legend() {
    let scan = scan("omni_amplitude");
    let mut settings = ViewSettings::for_scan(&scan);
    assert_eq!(settings.palette, "grayscale256");
    assert_eq!(color_range(&scan, &settings), (-108.91, 200.0));
    settings.color_range = RangeMode::Header;
    assert_eq!(color_range(&scan, &settings), (-200.0, 200.0));
    let indices: Vec<usize> = [-200.0, 0.0, 200.0, -999.0, 999.0]
        .iter()
        .map(|&v| palette_index(v, -200.0, 200.0))
        .collect();
    assert_eq!(indices, [0, 127, 255, 0, 255]);
    settings.color_range = RangeMode::Manual;
    (settings.vmin, settings.vmax) = (Some(0.0), Some(50.0));
    assert_eq!(color_range(&scan, &settings), (0.0, 50.0));
    (settings.vmin, settings.vmax) = (Some(5.0), Some(1.0));
    assert!(settings.validate().is_err());
}

#[test]
fn most_severe_threshold_wins() {
    let thresholds = [
        threshold(2.0, Direction::Below),
        threshold(4.0, Direction::Below),
        threshold(9.0, Direction::Above),
    ];
    let winners: Vec<Option<usize>> = [1.0, 3.0, 7.0, 9.5]
        .iter()
        .map(|&v| winning_threshold(v, &thresholds))
        .collect();
    assert_eq!(winners, [Some(0), Some(1), None, Some(2)]);
    assert_eq!(winning_threshold(f64::NAN, &thresholds), None);
}

#[test]
fn loss_display_keeps_thresholds_on_measured_values() {
    let scan = small(&[vec!["8", "6"], vec!["4", "2"]]);
    let mut settings = ViewSettings::for_scan(&scan);
    settings.nominal_thickness = Some(8.0);
    settings.thresholds = vec![threshold(3.0, Direction::Below)];
    settings.display_loss = true;
    let grid = display_grid(&scan, &settings);
    assert_eq!((grid.unit.as_str(), grid.is_loss), ("%", true));
    assert_eq!(color_range(&scan, &settings), (0.0, 75.0));
    let palette = load_palette("rainbow256").unwrap();
    let rgba = colorize(&scan, &scan, &settings, &palette);
    assert_eq!(&rgba[4..7], &[255, 0, 0]); // ligne basse, 2e colonne : 2 mm
    let stats = compute_statistics(&scan, &settings, None);
    assert_eq!(
        (stats.loss_mean_percent, stats.loss_max_percent),
        (Some(37.5), Some(75.0))
    );
}

#[test]
fn statistics_and_region() {
    let scan = small(&[vec!["1", "2", "3"], vec!["4", "5", "---"]]);
    let mut settings = ViewSettings::for_scan(&scan);
    settings.thresholds = vec![threshold(3.0, Direction::Below)];
    let stats = compute_statistics(&scan, &settings, None);
    assert_eq!((stats.measured, stats.missing), (5, 1));
    assert_eq!(
        (stats.mean, stats.median, stats.measured_area_mm2),
        (Some(3.0), Some(3.0), 5.0)
    );
    let t = &stats.thresholds[0];
    assert_eq!(
        (t.below_percent, t.above_percent, t.alert_area_mm2),
        (40.0, 40.0, 2.0)
    );
    assert_eq!(stats.histogram_counts.iter().sum::<usize>(), 5);
    let rect = Rect {
        scan_min: 0.0,
        scan_max: 1.0,
        index_min: 0.5,
        index_max: 1.5,
    };
    let local = compute_statistics(&scan, &settings, Some(rect));
    assert_eq!(
        (local.cells, local.minimum, local.maximum),
        (2, Some(1.0), Some(2.0))
    );
    let outside = Rect {
        scan_min: 100.0,
        scan_max: 200.0,
        index_min: 100.0,
        index_max: 200.0,
    };
    let none = compute_statistics(&scan, &settings, Some(outside));
    assert_eq!((none.cells, none.mean), (0, None));
}

#[test]
fn isolines_follow_levels_and_stop_at_holes() {
    let scan = small(&[
        vec!["3", "3", "3"],
        vec!["2", "2", "2"],
        vec!["1", "1", "---"],
    ]);
    let mut settings = ViewSettings::for_scan(&scan);
    settings.isolines.values = Some(vec![2.5, 1.5, 2.5]);
    let lines = isolines(&scan, &settings, &scan.values);
    assert_eq!(
        lines.iter().map(|l| l.level).collect::<Vec<_>>(),
        [1.5, 2.5]
    );
    assert!(lines[1].paths[0].iter().all(|p| (p[1] - 1.5).abs() < 1e-12));
    assert_eq!(lines[1].paths.len(), 1);
    assert_eq!(lines[1].paths[0].len(), 3, "les deux segments sont chaînés");
    assert_eq!(
        lines[0].paths[0].len(),
        2,
        "pas de franchissement de la zone sans mesure"
    );
    settings.isolines.values = None;
    settings.isolines.count = 3;
    assert_eq!(isoline_levels(&settings, &scan.values), [1.5, 2.0, 2.5]);
}

#[test]
fn closed_isoline_is_one_loop() {
    let mut rows = vec![vec!["1"; 5]; 5];
    rows[2][2] = "9";
    let scan = small(&rows);
    let mut settings = ViewSettings::for_scan(&scan);
    settings.isolines.values = Some(vec![5.0]);
    let lines = isolines(&scan, &settings, &scan.values);
    assert_eq!(lines[0].paths.len(), 1);
    let path = &lines[0].paths[0];
    assert_eq!(path.first(), path.last());
    assert_eq!(path.len(), 5);
}

#[test]
fn crop_keeps_coordinates() {
    let scan = small(&[
        vec!["---", "---", "---"],
        vec!["---", "5", "6"],
        vec!["---", "7", "8"],
    ]);
    let cropped = scan.cropped_to_measured();
    assert_eq!(cropped.shape(), (2, 2));
    assert_eq!(
        (cropped.scan, cropped.index),
        (vec![1.0, 2.0], vec![0.0, 1.0])
    );
}

#[test]
fn holes_and_pinches() {
    let n = f64::NAN;
    let values = [1.0, n, 3.0, n, n, n, 5.0, n, 7.0];
    let filled = fill_holes(&values, 3).unwrap();
    assert!(filled.iter().all(|v| v.is_finite()));
    assert_eq!(
        (filled[0], filled[1], filled[4], filled[8]),
        (1.0, 2.0, 4.0, 7.0)
    );
    assert!(fill_holes(&[n; 4], 2).is_err());
    let mut grid = [1.0; 25];
    for i in [3, 4, 8, 9, 15, 16, 20, 21] {
        grid[i] = n;
    }
    let mask = quad_mask(&grid, 5, 5);
    for r in 0..3 {
        for c in 0..3 {
            let (a, b, d, e) = (
                mask.get(r, c),
                mask.get(r, c + 1),
                mask.get(r + 1, c + 1),
                mask.get(r + 1, c),
            );
            assert!(!(a && d && !b && !e) && !(b && e && !a && !d));
        }
    }
}

#[test]
fn solid_meshes_are_watertight_and_holes_are_kept() {
    for name in NAMES {
        let scan = scan(name);
        let inverted = ViewSettings::for_scan(&scan).z_inverted;
        let open = build_mesh(
            &scan,
            MeshOptions {
                inverted,
                ..Default::default()
            },
        )
        .unwrap();
        for (v, &cell) in open.vertices.iter().zip(&open.vertex_cells) {
            let value = scan.values[cell];
            assert!(value.is_finite());
            assert_eq!(v[2], if inverted { -value } else { value });
        }
        for filled in [false, true] {
            let options = MeshOptions {
                inverted,
                solid: true,
                filled,
                exaggeration: None,
            };
            let mesh = build_mesh(&scan, options).unwrap();
            // Chaque arête est partagée par exactement deux triangles, en sens opposés.
            let mut edges = std::collections::HashMap::new();
            for f in &mesh.faces {
                for (a, b) in [(f[0], f[1]), (f[1], f[2]), (f[2], f[0])] {
                    *edges.entry((a, b)).or_insert(0) += 1;
                }
            }
            assert!(edges
                .iter()
                .all(|(&(a, b), &n)| n == 1 && edges.get(&(b, a)) == Some(&1)));
            let volume: f64 = mesh
                .faces
                .iter()
                .map(|f| {
                    let [a, b, c] = f.map(|v| mesh.vertices[v as usize]);
                    (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                        + a[2] * (b[0] * c[1] - b[1] * c[0]))
                        / 6.0
                })
                .sum();
            assert!(volume > 0.0, "{name} normales vers l'extérieur");
        }
    }
    assert!(build_mesh(&small(&[vec!["1", "2", "3"]]), Default::default()).is_err());
}

#[test]
fn defaults_and_presets() {
    let mantis = ViewSettings::for_scan(&scan("mantis"));
    assert_eq!(
        (mantis.nominal_thickness, mantis.z_inverted),
        (Some(10.0), true)
    );
    assert!(!ViewSettings::for_scan(&scan("omni_amplitude")).z_inverted);
    let thickness = scan("omni_thickness");
    let mut settings = ViewSettings::for_scan(&thickness);
    settings.thresholds = vec![threshold(2.5, Direction::Below)];
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("p.json");
    save_preset(&settings, &thickness, &path).unwrap();
    assert_eq!(load_preset(&path, &thickness).unwrap(), settings);
    let error = load_preset(&path, &scan("omni_amplitude")).unwrap_err();
    assert!(error.to_string().contains("incompatible"));
    for content in [
        "[]",
        "{",
        r#"{"schema":"deepscan.preset","schema_version":99}"#,
    ] {
        std::fs::write(&path, content).unwrap();
        assert!(load_preset(&path, &thickness).is_err(), "{content}");
    }
}

#[test]
fn preset_with_schema_version_1_is_accepted() {
    let thickness = scan("omni_thickness");
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("v1.json");
    std::fs::write(
        &path,
        r##"{"schema":"deepscan.preset","schema_version":1,"profile":"omniscan_thickness","unit":"mm",
        "settings":{"palette":"rainbow256","color_range":"header","vmin":null,"vmax":null,
        "thresholds":[{"value":2.0,"direction":"below","color":"#ff0000"}],"nodata_color":null,
        "nominal_thickness":8.0,"sound_velocity":5920.0,"display_loss":false,
        "isolines":{"enabled":true,"count":4,"values":null},"crop_to_measured":false,
        "z_inverted":false,"z_exaggeration":1.0}}"##,
    )
    .unwrap();
    assert_eq!(load_preset(&path, &thickness).unwrap().isolines.count, 4);
}

#[test]
fn a_new_scanner_only_needs_a_yaml_file() {
    let yaml = include_str!("../assets/profiles/omniscan_thickness.yaml")
        .replace("id: omniscan_thickness", "id: autre_tof")
        .replace("\"Thickness\"", "\"TOF\"")
        .replace("unit: mm", "unit: ns");
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("autre.yaml"), yaml).unwrap();
    let _ = profiles();
    let loaded = load_profiles(&[directory.path().to_path_buf()]).unwrap();
    let file = directory.path().join("tof.txt");
    std::fs::write(
        &file,
        omni_text(&[vec!["1", "2"], vec!["3", "4"]], "TOF", ""),
    )
    .unwrap();
    let scan = deepscan_core::load_cscan(&file, &loaded, None)
        .scan
        .unwrap();
    assert_eq!(
        (scan.profile.id.as_str(), scan.unit.as_str()),
        ("autre_tof", "ns")
    );

    std::fs::write(directory.path().join("faux.yaml"), "id: x\n").unwrap();
    assert!(load_profiles(&[directory.path().to_path_buf()]).is_err());
    assert!(load_profiles(&[directory.path().join("absent")]).is_err());
    assert!(Profile::from_yaml("id: x\ncle_inconnue: 1\n").is_err());
}
