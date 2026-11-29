//! Jeu de référence et variantes générées.

mod common;

use common::*;
use deepscan_core::load_cscan;
use deepscan_core::textio::{decode, parse_number};
use deepscan_core::validation::Level;

#[test]
fn reference_files_match_the_expected_values() {
    let expected = [
        (
            "mantis",
            "mantis_depth",
            (188, 244),
            29151,
            (0.50, 8.82),
            ["V10", "V12", "V13"],
        ),
        (
            "omni_thickness",
            "omniscan_thickness",
            (501, 501),
            228716,
            (1.02, 9.16),
            ["V08", "V10", "V12"],
        ),
        (
            "omni_amplitude",
            "omniscan_amplitude",
            (248, 281),
            63282,
            (-108.91, 200.0),
            ["V09", "V10", "V12"],
        ),
    ];
    for (name, profile, shape, measured, range, codes) in expected {
        let result = load(name);
        let scan = result.scan.as_ref().unwrap();
        assert_eq!(scan.profile.id, profile);
        assert_eq!(scan.shape(), shape);
        assert_eq!(
            scan.values.iter().filter(|v| v.is_finite()).count(),
            measured
        );
        assert_eq!(scan.data_range(), Some(range));
        assert_eq!(
            result.report.codes(None).into_iter().collect::<Vec<_>>(),
            codes
        );
        assert_eq!(result.sha256.len(), 64);
        assert!(scan.scan.windows(2).all(|w| w[1] > w[0]));
        assert!(scan.index.windows(2).all(|w| w[1] > w[0]));
    }
}

#[test]
fn expected_counts() {
    let thickness = load("omni_thickness").report;
    let v08 = thickness.issues.iter().find(|i| i.code == "V08").unwrap();
    assert_eq!((v08.level, v08.count), (Level::Warning, Some(21195)));
    let amplitude = load("omni_amplitude");
    let v09 = amplitude
        .report
        .issues
        .iter()
        .find(|i| i.code == "V09")
        .unwrap();
    assert_eq!(v09.count, Some(9634));
    let negatives = amplitude
        .scan
        .unwrap()
        .values
        .iter()
        .filter(|v| **v < 0.0)
        .count();
    assert_eq!(negatives, 19202, "les amplitudes négatives sont conservées");
}

#[test]
fn mantis_first_file_row_is_the_highest_index() {
    let scan = scan("mantis");
    let text = decode(&std::fs::read(data_dir().join("mantis.txt")).unwrap())
        .unwrap()
        .0;
    let rows: Vec<Vec<&str>> = text
        .lines()
        .skip(22)
        .filter(|l| !l.is_empty())
        .map(|l| l.trim_end_matches('\t').split('\t').collect())
        .collect();
    let first = rows
        .iter()
        .position(|r| r.iter().any(|v| *v != "NaN"))
        .unwrap();
    let col = rows[first].iter().position(|v| *v != "NaN").unwrap();
    assert_eq!(
        scan.value(rows.len() - 1 - first, col),
        parse_number(rows[first][col]).unwrap()
    );
    assert_eq!(scan.index[0], 0.0);
}

#[test]
fn origins_come_from_header_or_labels() {
    let amplitude = scan("omni_amplitude");
    assert_eq!((amplitude.index[0], amplitude.index[247]), (0.0, 197.6));
    let text = decode(&std::fs::read(data_dir().join("mantis.txt")).unwrap())
        .unwrap()
        .0;
    let moved = text
        .replace("ScanStart (mm) = 0.0", "ScanStart (mm) = 12.5")
        .replace("IndexStart (mm) = 0.0", "IndexStart (mm) = -44.8");
    let moved = load_text(&moved).scan.unwrap();
    assert_eq!((moved.scan[0], moved.index[0]), (12.5, -44.8));
}

#[test]
fn export_variants_give_the_same_grid() {
    for name in NAMES {
        let reference = scan(name);
        let text = decode(&std::fs::read(data_dir().join(format!("{name}.txt"))).unwrap())
            .unwrap()
            .0
            .replace("\r\n", "\n");
        let utf16 = |little: bool, bom: bool| -> Vec<u8> {
            let prefix = bom.then_some('\u{feff}');
            prefix
                .into_iter()
                .chain(text.chars())
                .flat_map(|c| {
                    let unit = c as u16;
                    if little {
                        unit.to_le_bytes()
                    } else {
                        unit.to_be_bytes()
                    }
                })
                .collect()
        };
        let comma: String = text
            .split('\n')
            .map(|l| {
                if l.contains('=') {
                    l.to_string()
                } else {
                    l.replace('\t', ",")
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        let mut bom = vec![0xEF, 0xBB, 0xBF];
        bom.extend_from_slice(text.as_bytes());
        let variants: [(&str, Vec<u8>); 10] = [
            ("point-virgule", french(&text).into_bytes()),
            ("virgule", comma.into_bytes()),
            ("utf8 bom", bom),
            ("utf16 le bom", utf16(true, true)),
            ("utf16 be bom", utf16(false, true)),
            ("utf16 le", utf16(true, false)),
            ("utf16 be", utf16(false, false)),
            ("crlf", text.replace('\n', "\r\n").into_bytes()),
            ("cr", text.replace('\n', "\r").into_bytes()),
            (
                "entête multiligne",
                format!("Export du logiciel\n\n{text}").into_bytes(),
            ),
        ];
        for (label, content) in variants {
            let result = load_bytes(&content);
            let scan = result
                .scan
                .unwrap_or_else(|| panic!("{name} {label}: {:?}", result.report));
            assert!(
                same_values(&scan.values, &reference.values),
                "{name} {label}"
            );
            assert_eq!(scan.scan.len(), reference.scan.len(), "{name} {label}");
        }
    }
}

fn base() -> String {
    let rows = vec![
        vec!["5", "5.5", "6"],
        vec!["5", "---", "6"],
        vec!["4", "4.5", "ND"],
    ];
    omni_text(&rows, "Thickness", "")
}

#[test]
fn invalid_files_are_rejected_with_their_code() {
    let b = base();
    let cases = [
        (b.replace("Scan Resol. (mm) = 1.0\n", ""), "V01"),
        (
            b.replace("Scan Resol. (mm) = 1.0", "Scan Resol. (mm) = abc"),
            "V01",
        ),
        (
            b.replace("Scan Qty.(sample) = 3", "Scan Qty.(sample) = 3.5"),
            "V01",
        ),
        (
            b.replace("Scan Qty.(sample) = 3", "Scan Qty.(sample) = 4"),
            "V02",
        ),
        (
            b.replace(
                "Index Qty. (sample) = 3",
                "Index Qty. (sample) = 999999999999",
            ),
            "V02",
        ),
        (
            b.replace("Index Qty. (sample) = 3", "Index Qty. (sample) = 0"),
            "V02",
        ),
        (b.replace("\t5.5\t", "\t"), "V03"),
        (
            b.replace("Index Resol. (mm) = 1.0", "Index Resol. (mm) = -1"),
            "V04",
        ),
        (b.replace("0.00\t1.00\t2.00", "0.00\t1.00\t2.50"), "V05"),
        (b.replace("0.00\t1.00\t2.00", "0.00\tabc\t2.00"), "V05"),
        (b.split("mm\t").next().unwrap().to_string(), "V11"),
        (b.replace("C-Scan Thickness", "C-Scan Autre"), "P01"),
    ];
    for (text, code) in cases {
        let result = load_text(&text);
        assert!(result.scan.is_none(), "{code}");
        assert!(
            result.report.codes(Some(Level::Error)).contains(code),
            "{code}: {:?}",
            result.report
        );
    }
}

#[test]
fn warnings_masking_and_tokens() {
    let unknown = load_text(&omni_text(
        &[vec!["5", "???"], vec!["NaN", "6"]],
        "Thickness",
        "",
    ));
    let v06 = unknown
        .report
        .issues
        .iter()
        .find(|i| i.code == "V06")
        .unwrap();
    assert_eq!((v06.level, v06.count), (Level::Warning, Some(2)));
    assert!(unknown.scan.is_some());

    let mut rows = vec![vec!["5"; 20]; 10];
    rows[0][0] = "-3";
    let masked = load_text(&omni_text(&rows, "Thickness", ""));
    assert!(masked.report.codes(Some(Level::Warning)).contains("V07"));
    assert_eq!(
        masked
            .scan
            .unwrap()
            .values
            .iter()
            .filter(|v| v.is_finite())
            .count(),
        199
    );
    rows[0][1] = "500";
    rows[0][2] = "-1";
    let rejected = load_text(&omni_text(&rows, "Thickness", ""));
    assert!(rejected.scan.is_none() && rejected.report.codes(Some(Level::Error)).contains("V07"));

    let extra = "Ampl. Start (%) = -200\nAmpl. End (%) = 200\n";
    let rows = [vec!["-150", "0"], vec!["200", "3"]];
    let kept = load_text(&omni_text(&rows, "A Amplitude", extra))
        .scan
        .unwrap();
    assert_eq!(kept.data_range(), Some((-150.0, 200.0)));
    assert_eq!(kept.saturated.unwrap().iter().filter(|&&s| s).count(), 1);
    let bad = extra.replace("= -200", "= 300");
    assert!(load_text(&omni_text(&rows, "A Amplitude", &bad))
        .scan
        .is_none());

    let sparse = load_text(&omni_text(
        &[vec!["5", "---"], vec!["---", "---"]],
        "Thickness",
        "",
    ));
    assert!(sparse.report.codes(Some(Level::Warning)).contains("V10"));
    let empty = load_text(&omni_text(&[vec!["---", "---"]], "Thickness", ""));
    assert!(empty.scan.is_none() && empty.report.codes(None).contains("V11"));
}

#[test]
fn labels_rounding_mismatch_and_orientation() {
    // Pas de 1,0033 mm avec des étiquettes à deux décimales : écarts de 1,00 ou 1,01.
    let mut text = String::from(
        "Type = C-Scan Thickness\nScan Qty.(sample) = 40\nScan Resol. (mm) = 1.0033\n\
         Index Qty. (sample) = 1\nIndex Resol. (mm) = 1\nmm",
    );
    (0..40).for_each(|i| text.push_str(&format!("\t{:.2}", f64::from(i) * 1.0033)));
    text.push_str(&format!("\n0.00{}\n", "\t5".repeat(40)));
    let rounded = load_text(&text);
    assert!(rounded.scan.is_some() && !rounded.report.codes(None).contains("V05"));

    let mismatch = load_text(&base().replace("Scan Resol. (mm) = 1.0", "Scan Resol. (mm) = 2.0"));
    assert!(mismatch.report.codes(Some(Level::Warning)).contains("V05"));

    let ascending = omni_text(&[vec!["1", "1"], vec!["2", "2"]], "Thickness", "")
        .replace("\n1.00\t1\t1\n0.00\t2\t2", "\n0.00\t1\t1\n1.00\t2\t2");
    let result = load_text(&ascending);
    assert!(result.report.codes(Some(Level::Info)).contains("V05"));
    assert_eq!(result.scan.unwrap().values, [1.0, 1.0, 2.0, 2.0]);
}

#[test]
fn garbage_never_panics() {
    let cases: [&[u8]; 8] = [
        b"",
        &[0; 5000],
        b"bonjour\n",
        b"a = 1\n",
        b"\xff\xfe\x00",
        b"= = =\n\t\t\t\n",
        b"Scan Qty.(sample) = 3\n",
        b"\x01\x02\x03\x04\x05",
    ];
    let mut inputs: Vec<Vec<u8>> = cases.iter().map(|c| c.to_vec()).collect();
    inputs.push((0..=255u8).cycle().take(10_000).collect());
    for content in inputs {
        let result = load_bytes(&content);
        assert!(result.scan.is_none());
        assert!(!result.report.accepted());
        assert!(
            !result.report.codes(None).contains("E99"),
            "{:?}",
            result.report
        );
    }
}

#[test]
fn truncated_and_mutated_files_never_trigger_internal_errors() {
    let text = base();
    for end in 0..text.len() {
        if text.is_char_boundary(end) {
            let result = load_text(&text[..end]);
            assert!(
                !result.report.codes(None).contains("E99"),
                "coupe à {end}: {:?}",
                result.report
            );
        }
    }
    for position in 0..text.len() {
        for byte in *b"\t=9-;,\n" {
            let mut bytes = text.clone().into_bytes();
            bytes[position] = byte;
            let result = load_bytes(&bytes);
            assert!(
                !result.report.codes(None).contains("E99"),
                "{position} {byte}: {:?}",
                result.report
            );
        }
    }
}

#[test]
fn missing_unknown_and_forced_profiles() {
    let missing = load_cscan(&data_dir().join("absent.txt"), &profiles(), None);
    assert!(missing.report.codes(None).contains("E01"));
    let directory = load_cscan(&data_dir(), &profiles(), None);
    assert!(directory.report.codes(None).contains("E01"));
    let ascan = load("ascan_mantis");
    assert_eq!(
        ascan
            .report
            .codes(Some(Level::Error))
            .into_iter()
            .collect::<Vec<_>>(),
        ["P01"]
    );

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("f.txt");
    std::fs::write(&path, base().replace("C-Scan Thickness", "Autre")).unwrap();
    let forced = load_cscan(&path, &profiles(), Some("omniscan_thickness"));
    assert!(forced.scan.is_some() && forced.report.codes(None).contains("P04"));
    let unknown = load_cscan(&path, &profiles(), Some("inconnu"));
    assert!(unknown.report.codes(None).contains("P03"));

    let mut ambiguous = profiles();
    let mut copy =
        (**deepscan_core::profile::find(&ambiguous, "omniscan_thickness").unwrap()).clone();
    copy.id = "copie".into();
    ambiguous.push(std::sync::Arc::new(copy));
    std::fs::write(&path, base()).unwrap();
    let result = load_cscan(&path, &ambiguous, None);
    assert!(result.scan.is_none() && result.report.issues[0].message.contains("copie"));
}

#[test]
fn numbers() {
    assert_eq!(parse_number("+800.0"), Some(800.0));
    assert_eq!(parse_number(" -0,5 "), Some(-0.5));
    assert_eq!(parse_number("1e3"), Some(1000.0));
    assert_eq!(parse_number(".5"), Some(0.5));
    for text in [
        "nan", "NaN", "inf", "1.2.3", "1 000", "", "--", "1e", ".", "1e999",
    ] {
        assert_eq!(parse_number(text), None, "{text}");
    }
}
