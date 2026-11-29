#![allow(dead_code)]
use deepscan_core::profile::{load_profiles, Profiles};
use deepscan_core::textio::parse_number;
use deepscan_core::{load_cscan, CScan, LoadResult};
use std::path::PathBuf;

pub const NAMES: [&str; 3] = ["mantis", "omni_thickness", "omni_amplitude"];

pub fn data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata")
}

/// Les profils de l'utilisateur ne doivent pas influencer les tests.
pub fn profiles() -> Profiles {
    std::env::set_var("DEEPSCAN_HOME", std::env::temp_dir().join("deepscan-tests"));
    std::env::remove_var("DEEPSCAN_PROFILES");
    load_profiles(&[]).unwrap()
}

pub fn load(name: &str) -> LoadResult {
    load_cscan(&data_dir().join(format!("{name}.txt")), &profiles(), None)
}

pub fn scan(name: &str) -> CScan {
    load(name).scan.expect("fichier de référence accepté")
}

pub fn load_bytes(content: &[u8]) -> LoadResult {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("cas.txt");
    std::fs::write(&path, content).unwrap();
    load_cscan(&path, &profiles(), None)
}

pub fn load_text(text: &str) -> LoadResult {
    load_bytes(text.as_bytes())
}

/// Petit fichier OmniScan ; `rows[0]` est la première ligne (Index le plus haut).
pub fn omni_text(rows: &[Vec<&str>], kind: &str, extra: &str) -> String {
    let (n_rows, n_cols) = (rows.len(), rows[0].len());
    let mut text = format!(
        "Type = C-Scan {kind}\nScan Qty.(sample) = {n_cols}\nScan Resol. (mm) = 1.0\n\
         Index Qty. (sample) = {n_rows}\nIndex Resol. (mm) = 1.0\n{extra}mm"
    );
    for j in 0..n_cols {
        text.push_str(&format!("\t{j}.00"));
    }
    text.push('\n');
    for (i, row) in rows.iter().enumerate() {
        text.push_str(&format!("{}.00\t{}\n", n_rows - 1 - i, row.join("\t")));
    }
    text
}

pub fn small(rows: &[Vec<&str>]) -> CScan {
    load_text(&omni_text(rows, "Thickness", ""))
        .scan
        .expect("fichier accepté")
}

/// « ; » et virgule décimale partout (en-tête, étiquettes et valeurs).
pub fn french(text: &str) -> String {
    text.split('\n')
        .map(|line| match line.split_once('=') {
            Some((key, value)) if parse_number(value).is_some() => {
                format!("{key}={}", value.replace('.', ","))
            }
            Some(_) => line.to_string(),
            None => line.replace('.', ",").replace('\t', ";"),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// NaN égaux entre eux.
pub fn same_values(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(x, y)| x == y || (x.is_nan() && y.is_nan()))
}
