//! Chaîne de lecture en cinq étapes : décodage, en-tête, profil, matrice, cohérence.

use crate::i18n::{number, t};
use crate::model::CScan;
use crate::profile::{find, FirstRow, KeyType, Labels, Origin, Profile, Profiles};
use crate::textio::{
    decode, detect_delimiter, parse_header, parse_number, split_lines, split_matrix, Header,
};
use crate::validation::{check_physics, resolve_range, Level, Report};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const MAX_FILE_SIZE: u64 = 512 * 1024 * 1024;

/// `scan` est absent quand le fichier est refusé.
#[derive(Debug, Clone)]
pub struct LoadResult {
    pub path: PathBuf,
    pub report: Report,
    pub scan: Option<CScan>,
    pub metadata: Vec<(String, String)>,
    pub sha256: String,
}

/// Interrompt la lecture : l'erreur est déjà dans le rapport.
struct Rejected;
type Step<T> = std::result::Result<T, Rejected>;

fn fail<T>(report: &mut Report, code: &'static str, message: String) -> Step<T> {
    report.add(code, Level::Error, message);
    Err(Rejected)
}

pub fn matching_profiles<'a>(header: &Header, profiles: &'a Profiles) -> Vec<&'a Arc<Profile>> {
    profiles
        .iter()
        .filter(|p| {
            p.detect.required_keys.iter().all(|k| header.has(k))
                && p.detect.type_contains.as_ref().is_none_or(|wanted| {
                    header
                        .get("Type")
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&wanted.to_lowercase())
                })
        })
        .collect()
}

fn identify(
    header: &Header,
    profiles: &Profiles,
    forced: Option<&str>,
    report: &mut Report,
) -> Step<Arc<Profile>> {
    let ids = |list: Vec<&Arc<Profile>>| {
        list.iter()
            .map(|p| p.id.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    if let Some(id) = forced {
        return match find(profiles, id) {
            Some(profile) => {
                report.add(
                    "P04",
                    Level::Info,
                    t("P04", &[("profile", profile.label.clone())]),
                );
                Ok(profile.clone())
            }
            None => {
                let values = [
                    ("profile", id.to_string()),
                    ("known", ids(profiles.iter().collect())),
                ];
                fail(report, "P03", t("P03", &values))
            }
        };
    }
    let found = matching_profiles(header, profiles);
    match found.len() {
        1 => Ok(found[0].clone()),
        0 => {
            let message = t("P01", &[("known", ids(profiles.iter().collect()))]);
            fail(report, "P01", message)
        }
        _ => {
            let message = t("P02", &[("candidates", ids(found))]);
            fail(report, "P02", message)
        }
    }
}

/// V01 : présence et type des clés déclarées par le profil.
fn check_header(header: &Header, profile: &Profile, report: &mut Report) -> Step<()> {
    for spec in &profile.header_keys {
        let level = if spec.required {
            Level::Error
        } else {
            Level::Warning
        };
        let Some(raw) = header.get(&spec.name).filter(|v| !v.is_empty()) else {
            if spec.required {
                report.add(
                    "V01",
                    level,
                    t("V01.missing", &[("key", spec.name.clone())]),
                );
            }
            continue;
        };
        let (valid, type_name) = match spec.kind {
            KeyType::Str => (true, "str"),
            KeyType::Int => (parse_number(raw).is_some_and(|v| v.fract() == 0.0), "int"),
            KeyType::Float => (parse_number(raw).is_some(), "float"),
        };
        if !valid {
            let values = [
                ("key", spec.name.clone()),
                ("value", raw.to_string()),
                ("type", type_name.to_string()),
            ];
            report.add("V01", level, t("V01.type", &values));
        }
    }
    if report.accepted() {
        Ok(())
    } else {
        Err(Rejected)
    }
}

fn header_number(header: &Header, key: &str, report: &mut Report) -> Step<f64> {
    match header.get(key).and_then(parse_number) {
        Some(value) => Ok(value),
        None => fail(report, "V01", t("V01.missing", &[("key", key.to_string())])),
    }
}

/// V05 : étiquettes numériques, monotones et régulières. Retourne un axe régulier.
fn axis_labels(
    tokens: &[&str],
    step: f64,
    axis: &str,
    profile: &Profile,
    report: &mut Report,
) -> Step<Vec<f64>> {
    let axis_value = || [("axis", axis.to_string())];
    let Some(labels) = tokens
        .iter()
        .map(|s| parse_number(s))
        .collect::<Option<Vec<f64>>>()
    else {
        return fail(report, "V05", t("V05.not_numeric", &axis_value()));
    };
    let n = labels.len();
    if n < 2 {
        return Ok(labels);
    }
    let (first, last) = (labels[0], labels[n - 1]);
    let mean = (last - first) / (n - 1) as f64;
    // Les étiquettes sont arrondies : la tolérance ne peut pas être plus fine que leur résolution.
    let decimals = tokens
        .iter()
        .map(|s| {
            s.replace(',', ".")
                .split_once('.')
                .map_or(0, |(_, f)| f.len())
        })
        .max()
        .unwrap_or(0);
    let resolution = 10f64.powi(-(decimals as i32));
    let tolerance = profile.tolerances.label_step;
    let irregular = mean == 0.0
        || labels.windows(2).any(|w| {
            let diff = w[1] - w[0];
            diff * mean <= 0.0
                || (diff - mean).abs() > (tolerance * mean.abs()).max(1.01 * resolution)
        });
    if irregular {
        return fail(report, "V05", t("V05.irregular", &axis_value()));
    }
    if (mean.abs() - step).abs() > tolerance * step + resolution / (n - 1) as f64 {
        let values = [
            ("axis", axis.to_string()),
            ("labels", number(mean.abs(), 4)),
            ("header", number(step, 4)),
        ];
        report.add("V05", Level::Warning, t("V05.mismatch", &values));
    }
    let delta = (last - first) / (n - 1) as f64;
    Ok((0..n)
        .map(|i| {
            if i == n - 1 {
                last
            } else {
                first + i as f64 * delta
            }
        })
        .collect())
}

/// Jetons vers nombres ; V06 pour les jetons inconnus du profil.
fn convert(rows: &[&[&str]], profile: &Profile, report: &mut Report) -> Vec<f64> {
    let no_data: Vec<String> = profile.no_data.iter().map(|s| s.to_lowercase()).collect();
    let mut cache: HashMap<&str, (f64, bool)> = HashMap::new();
    let mut unknown: Vec<(&str, usize)> = Vec::new();
    let mut unknown_total = 0;
    let total: usize = rows.iter().map(|r| r.len()).sum();
    let mut values = Vec::with_capacity(total);
    for row in rows {
        for &token in row.iter() {
            let (value, known) = *cache.entry(token).or_insert_with(|| {
                if no_data.contains(&token.to_lowercase()) {
                    (f64::NAN, true)
                } else {
                    parse_number(token).map_or((f64::NAN, false), |v| (v, true))
                }
            });
            if !known {
                unknown_total += 1;
                if let Some(entry) = unknown.iter_mut().find(|(name, _)| *name == token) {
                    entry.1 += 1;
                } else if unknown.len() < 1000 {
                    unknown.push((token, 1));
                }
            }
            values.push(value);
        }
    }
    if unknown_total > 0 {
        unknown.sort_by_key(|a| std::cmp::Reverse(a.1));
        let examples = unknown
            .iter()
            .take(5)
            .map(|(token, n)| format!("« {} » ({n})", token.chars().take(20).collect::<String>()))
            .collect::<Vec<_>>()
            .join(", ");
        let message = t(
            "V06",
            &[("count", unknown_total.to_string()), ("examples", examples)],
        );
        let percent = 100.0 * unknown_total as f64 / total as f64;
        report.add_counted("V06", Level::Warning, message, unknown_total, percent);
    }
    values
}

fn flip_rows(values: &mut [f64], cols: usize) {
    let rows = values.len() / cols;
    for r in 0..rows / 2 {
        for c in 0..cols {
            values.swap(r * cols + c, (rows - 1 - r) * cols + c);
        }
    }
}

fn build_scan(
    lines: &[String],
    header: &Header,
    profile: &Arc<Profile>,
    report: &mut Report,
) -> Step<CScan> {
    let grid = &profile.grid;
    let scan_qty = header_number(header, &grid.scan_qty, report)?;
    let index_qty = header_number(header, &grid.index_qty, report)?;
    let scan_step = header_number(header, &grid.scan_step, report)?;
    let index_step = header_number(header, &grid.index_step, report)?;
    if scan_step <= 0.0 || index_step <= 0.0 {
        let values = [
            ("scan", scan_step.to_string()),
            ("index", index_step.to_string()),
        ];
        return fail(report, "V04", t("V04", &values));
    }
    if [scan_qty, index_qty]
        .iter()
        .any(|&q| q < 1.0 || q.fract() != 0.0)
    {
        let values = [
            ("scan", scan_qty.to_string()),
            ("index", index_qty.to_string()),
        ];
        return fail(report, "V02", t("V02.quantity", &values));
    }
    let (n_cols, n_rows) = (scan_qty as usize, index_qty as usize);

    let matrix: Vec<&str> = lines[header.matrix_start..]
        .iter()
        .map(String::as_str)
        .collect();
    let non_empty: Vec<&str> = matrix
        .iter()
        .copied()
        .filter(|l| !l.trim().is_empty())
        .collect();
    let delimiter = detect_delimiter(&non_empty);
    report.delimiter = delimiter.to_string();
    let mut rows = split_matrix(&matrix, delimiter);
    if rows.is_empty() {
        return fail(report, "V11", t("V11.empty", &[]));
    }

    let with_labels = profile.layout.labels == Labels::Both;
    let offset = usize::from(with_labels);
    let expected_fields = n_cols.saturating_add(offset);
    for row in &mut rows {
        if row.len() == expected_fields.saturating_add(1) && row.last() == Some(&"") {
            row.pop();
        }
    }

    // V03 : la largeur la plus fréquente sert de référence.
    let mut widths: Vec<(usize, usize)> = Vec::new();
    for row in &rows {
        match widths.iter_mut().find(|(w, _)| *w == row.len()) {
            Some(entry) => entry.1 += 1,
            None => widths.push((row.len(), 1)),
        }
    }
    if widths.len() > 1 {
        let usual = widths.iter().max_by_key(|(_, n)| *n).map_or(0, |w| w.0);
        let (position, bad) = rows
            .iter()
            .enumerate()
            .find(|(_, r)| r.len() != usual)
            .expect("une ligne diffère");
        let values = [
            ("row", (position + 1).to_string()),
            ("found", bad.len().to_string()),
            ("usual", usual.to_string()),
        ];
        return fail(report, "V03", t("V03", &values));
    }

    let found_rows = rows.len() - offset;
    let found_cols = rows[0].len() - offset;
    if found_rows != n_rows || found_cols != n_cols {
        let values = [
            ("rows", found_rows.to_string()),
            ("cols", found_cols.to_string()),
            ("index_qty", n_rows.to_string()),
            ("scan_qty", n_cols.to_string()),
        ];
        return fail(report, "V02", t("V02.size", &values));
    }

    let mut labels = None;
    if with_labels {
        let scan_axis = axis_labels(&rows[0][1..], scan_step, "Scan", profile, report)?;
        let first_column: Vec<&str> = rows[1..].iter().map(|r| r[0]).collect();
        let index_axis = axis_labels(&first_column, index_step, "Index", profile, report)?;
        labels = Some((scan_axis, index_axis));
    }
    let body: Vec<&[&str]> = rows[offset..].iter().map(|r| &r[offset..]).collect();
    let mut values = convert(&body, profile, report);

    let (scan_axis, index_axis) = match (grid.origin, labels) {
        (Origin::Labels, Some((mut scan_axis, mut index_axis))) => {
            let descending = n_rows > 1 && index_axis[0] > index_axis[n_rows - 1];
            if n_rows > 1 && descending != (profile.axes.first_row == FirstRow::IndexMax) {
                report.add("V05", Level::Info, t("V05.orientation", &[]));
            }
            if descending {
                flip_rows(&mut values, n_cols);
                index_axis.reverse();
            }
            if n_cols > 1 && scan_axis[0] > scan_axis[n_cols - 1] {
                values.chunks_mut(n_cols).for_each(<[f64]>::reverse);
                scan_axis.reverse();
            }
            (scan_axis, index_axis)
        }
        _ => {
            let key = |k: &Option<String>| k.clone().unwrap_or_default();
            let scan_start = header_number(header, &key(&grid.scan_origin), report)?;
            let index_start = header_number(header, &key(&grid.index_origin), report)?;
            if profile.axes.first_row == FirstRow::IndexMax {
                flip_rows(&mut values, n_cols);
            }
            (
                (0..n_cols)
                    .map(|i| scan_start + i as f64 * scan_step)
                    .collect(),
                (0..n_rows)
                    .map(|i| index_start + i as f64 * index_step)
                    .collect(),
            )
        }
    };

    Ok(CScan {
        values,
        scan: scan_axis,
        index: index_axis,
        scan_step,
        index_step,
        quantity: profile.quantity.clone(),
        unit: profile.unit.clone(),
        profile: profile.clone(),
        metadata: header.entries.clone(),
        source_path: None,
        source_sha256: String::new(),
        saturated: None,
    })
}

fn read_into(result: &mut LoadResult, profiles: &Profiles, forced: Option<&str>) -> Step<()> {
    let report = &mut result.report;
    let read_error = |e: std::io::Error| t("E01", &[("reason", e.to_string())]);
    let info = match std::fs::metadata(&result.path) {
        Ok(info) if info.is_file() => info,
        Ok(_) => {
            return fail(
                report,
                "E01",
                t("E01", &[("reason", "pas un fichier".into())]),
            )
        }
        Err(error) => return fail(report, "E01", read_error(error)),
    };
    if info.len() > MAX_FILE_SIZE {
        let size = (MAX_FILE_SIZE / 1024 / 1024).to_string();
        return fail(report, "E02", t("E02", &[("size", size)]));
    }
    let raw = match std::fs::read(&result.path) {
        Ok(raw) => raw,
        Err(error) => return fail(report, "E01", read_error(error)),
    };
    result.sha256 = Sha256::digest(&raw)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let Some((text, encoding)) = decode(&raw) else {
        return fail(report, "E03", t("E03", &[]));
    };
    report.encoding = encoding.to_string();

    let lines = split_lines(&text);
    let header = parse_header(&lines);
    result.metadata = header.entries.clone();
    let profile = identify(&header, profiles, forced, report)?;
    report.profile_id = Some(profile.id.clone());
    check_header(&header, &profile, report)?;
    let (low, high) = resolve_range(Some(&profile.valid_range), &header);
    if let (Some(low), Some(high)) = (low, high) {
        if low >= high {
            let values = [("low", number(low, 2)), ("high", number(high, 2))];
            report.add("V07", Level::Error, t("V07.bounds", &values));
        }
    }
    let mut scan = build_scan(&lines, &header, &profile, report)?;
    check_physics(&mut scan, &header, report);
    if report.accepted() {
        scan.source_path = Some(result.path.clone());
        scan.source_sha256 = result.sha256.clone();
        result.scan = Some(scan);
    }
    Ok(())
}

/// Lit et valide un fichier. Ne retourne jamais d'erreur : toute anomalie va dans le rapport,
/// y compris un défaut interne (code E99), pour que l'application ne s'arrête jamais.
pub fn load_cscan(path: &Path, profiles: &Profiles, forced: Option<&str>) -> LoadResult {
    let empty = LoadResult {
        path: path.to_path_buf(),
        report: Report::default(),
        scan: None,
        metadata: Vec::new(),
        sha256: String::new(),
    };
    let mut result = empty.clone();
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = read_into(&mut result, profiles, forced);
    }));
    if let Err(panic) = outcome {
        let reason = panic
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| panic.downcast_ref::<String>().cloned())
            .unwrap_or_default();
        crate::log(
            "ERROR",
            &format!("Défaut interne sur {} : {reason}", path.display()),
        );
        result = empty;
        result
            .report
            .add("E99", Level::Error, t("E99", &[("reason", reason)]));
    }
    crate::log(
        "INFO",
        &format!(
            "Lecture {} : {} (profil {}, {} message(s))",
            path.display(),
            if result.scan.is_some() {
                "acceptée"
            } else {
                "refusée"
            },
            result.report.profile_id.as_deref().unwrap_or("—"),
            result.report.issues.len()
        ),
    );
    result
}
