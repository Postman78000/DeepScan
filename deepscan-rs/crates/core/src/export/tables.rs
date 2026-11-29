//! Exports CSV (grille) et JSON (validation et statistiques).

use super::{prepare_output, write_file, Provenance};
use crate::model::CScan;
use crate::processing::statistics::Statistics;
use crate::reader::LoadResult;
use crate::settings::ViewSettings;
use crate::{Error, Result};
use serde::Deserialize;
use std::fmt::Write;
use std::path::Path;

pub const JSON_SCHEMA: &str = "deepscan.report";
pub const JSON_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CsvStyle {
    /// « ; » et virgule décimale (Excel français).
    Fr,
    /// « , » et point décimal.
    En,
}

/// Dix chiffres significatifs, sans zéros superflus.
fn significant(value: f64) -> String {
    if value == 0.0 {
        return "0".into();
    }
    let exponent = value.abs().log10().floor() as i32;
    if !(-4..10).contains(&exponent) {
        return format!("{value:e}");
    }
    let text = format!("{value:.*}", (9 - exponent).max(0) as usize);
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        text
    }
}

/// Lignes de l'Index le plus haut au plus bas, comme à la source ; cellules sans mesure vides.
pub fn export_csv(
    scan: &CScan,
    settings: &ViewSettings,
    path: &Path,
    style: CsvStyle,
) -> Result<()> {
    prepare_output(path, scan.source_path.as_deref())?;
    let delimiter = if style == CsvStyle::Fr { ";" } else { "," };
    let text = |value: f64| {
        if !value.is_finite() {
            String::new()
        } else if style == CsvStyle::Fr {
            significant(value).replace('.', ",")
        } else {
            significant(value)
        }
    };
    let mut out = String::from("\u{feff}");
    for line in Provenance::of(scan, settings).lines() {
        let _ = write!(out, "# {line}\r\n");
    }
    let _ = write!(
        out,
        "# quantity: {} ({}) ; axes en mm\r\n",
        scan.quantity, scan.unit
    );
    let (rows, cols) = scan.shape();
    let header: Vec<String> = std::iter::once("mm".into())
        .chain(scan.scan.iter().map(|&x| text(x)))
        .collect();
    let _ = write!(out, "{}\r\n", header.join(delimiter));
    for row in (0..rows).rev() {
        out.push_str(&text(scan.index[row]));
        for col in 0..cols {
            out.push_str(delimiter);
            out.push_str(&text(scan.value(row, col)));
        }
        out.push_str("\r\n");
    }
    write_file(path, out.as_bytes())
}

pub fn report_document(
    result: &LoadResult,
    provenance: Option<&Provenance>,
    statistics: Option<&Statistics>,
) -> serde_json::Value {
    let metadata: serde_json::Map<String, serde_json::Value> = result
        .metadata
        .iter()
        .map(|(k, v)| (k.clone(), serde_json::Value::from(v.clone())))
        .collect();
    serde_json::json!({
        "schema": JSON_SCHEMA,
        "schema_version": JSON_SCHEMA_VERSION,
        "source": result.path.file_name().map(|n| n.to_string_lossy()),
        "source_sha256": result.sha256,
        "provenance": provenance,
        "validation": result.report.to_json(),
        "metadata": metadata,
        "statistics": statistics,
    })
}

pub fn export_json(
    result: &LoadResult,
    path: &Path,
    settings: Option<&ViewSettings>,
    statistics: Option<&Statistics>,
) -> Result<()> {
    prepare_output(path, Some(&result.path))?;
    let provenance = result
        .scan
        .as_ref()
        .zip(settings)
        .map(|(s, v)| Provenance::of(s, v));
    let document = report_document(result, provenance.as_ref(), statistics);
    let text = serde_json::to_string_pretty(&document).map_err(Error::export)?;
    write_file(path, text.as_bytes())
}
