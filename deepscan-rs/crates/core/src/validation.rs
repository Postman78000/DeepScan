//! Rapport de validation et contrôles de cohérence physique (V07 à V13).

use crate::i18n::{number, t};
use crate::model::CScan;
use crate::profile::{Bound, ValueRange};
use crate::textio::{parse_number, Header};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Error,
    Warning,
    Info,
}

impl Level {
    pub fn label(self) -> String {
        t(
            match self {
                Level::Error => "level.error",
                Level::Warning => "level.warning",
                Level::Info => "level.info",
            },
            &[],
        )
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Issue {
    pub code: &'static str,
    pub level: Level,
    pub message: String,
    pub count: Option<usize>,
    pub percent: Option<f64>,
}

impl std::fmt::Display for Issue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {} : {}", self.level.label(), self.code, self.message)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Report {
    pub issues: Vec<Issue>,
    pub profile_id: Option<String>,
    pub encoding: String,
    pub delimiter: String,
}

impl Report {
    pub fn add(&mut self, code: &'static str, level: Level, message: String) {
        self.issues.push(Issue {
            code,
            level,
            message,
            count: None,
            percent: None,
        });
    }

    pub fn add_counted(
        &mut self,
        code: &'static str,
        level: Level,
        message: String,
        count: usize,
        percent: f64,
    ) {
        self.issues.push(Issue {
            code,
            level,
            message,
            count: Some(count),
            percent: Some(percent),
        });
    }

    pub fn accepted(&self) -> bool {
        !self.issues.iter().any(|i| i.level == Level::Error)
    }

    pub fn codes(&self, level: Option<Level>) -> std::collections::BTreeSet<&'static str> {
        self.issues
            .iter()
            .filter(|i| level.is_none_or(|l| i.level == l))
            .map(|i| i.code)
            .collect()
    }

    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "accepted": self.accepted(),
            "profile": self.profile_id,
            "encoding": self.encoding,
            "delimiter": self.delimiter,
            "issues": self.issues,
        })
    }
}

pub fn resolve_bound(bound: Option<&Bound>, header: &Header) -> Option<f64> {
    match bound? {
        Bound::Constant(value) => Some(*value),
        Bound::Key(spec) => header
            .get(&spec.key)
            .and_then(parse_number)
            .map(|v| v * spec.factor)
            .or(spec.default),
    }
}

pub fn resolve_range(range: Option<&ValueRange>, header: &Header) -> (Option<f64>, Option<f64>) {
    match range {
        None => (None, None),
        Some(r) => (
            resolve_bound(r.min.as_ref(), header),
            resolve_bound(r.max.as_ref(), header),
        ),
    }
}

fn range_text(low: Option<f64>, high: Option<f64>, unit: &str) -> String {
    let low = low.map_or("-∞".to_string(), |v| number(v, 2));
    let high = high.map_or("+∞".to_string(), |v| number(v, 2));
    format!("[{low} ; {high}] {unit}")
}

fn is_below(value: f64, low: Option<f64>) -> bool {
    low.is_some_and(|l| value < l - 1e-9)
}

fn is_above(value: f64, high: Option<f64>) -> bool {
    high.is_some_and(|h| value > h + 1e-9)
}

/// Masque les cellules hors plage dure et marque les cellules saturées.
pub(crate) fn check_physics(scan: &mut CScan, header: &Header, report: &mut Report) {
    let profile = scan.profile.clone();
    let tolerances = &profile.tolerances;
    let unit = scan.unit.clone();
    let total = scan.values.len();

    let (low, high) = resolve_range(Some(&profile.valid_range), header);
    let invalid = scan
        .values
        .iter()
        .filter(|&&v| is_below(v, low) || is_above(v, high))
        .count();
    if invalid > 0 {
        let fraction = invalid as f64 / total as f64;
        let error = fraction > tolerances.out_of_range_error;
        let message = t(
            if error { "V07.error" } else { "V07.masked" },
            &[
                ("count", invalid.to_string()),
                ("percent", number(100.0 * fraction, 2)),
                ("range", range_text(low, high, &unit)),
            ],
        );
        let level = if error { Level::Error } else { Level::Warning };
        report.add_counted("V07", level, message, invalid, 100.0 * fraction);
        for value in &mut scan.values {
            if is_below(*value, low) || is_above(*value, high) {
                *value = f64::NAN;
            }
        }
    }

    let measured = scan.values.iter().filter(|v| v.is_finite()).count();

    let (expected_low, expected_high) = resolve_range(profile.expected_range.as_ref(), header);
    let below = scan
        .values
        .iter()
        .filter(|&&v| is_below(v, expected_low))
        .count();
    let above = scan
        .values
        .iter()
        .filter(|&&v| is_above(v, expected_high))
        .count();
    if below + above > 0 {
        let percent = 100.0 * (below + above) as f64 / measured as f64;
        let message = t(
            "V08",
            &[
                ("count", (below + above).to_string()),
                ("percent", number(percent, 1)),
                ("range", range_text(expected_low, expected_high, &unit)),
                ("below", below.to_string()),
                ("above", above.to_string()),
            ],
        );
        report.add_counted("V08", Level::Warning, message, below + above, percent);
    }

    if profile.saturation {
        let saturated: Vec<bool> = scan
            .values
            .iter()
            .map(|&v| [low, high].iter().flatten().any(|&b| (v - b).abs() <= 1e-9))
            .collect();
        let count = saturated.iter().filter(|&&s| s).count();
        if count > 0 {
            let percent = 100.0 * count as f64 / measured as f64;
            let message = t(
                "V09",
                &[
                    ("count", count.to_string()),
                    ("percent", number(percent, 1)),
                ],
            );
            report.add_counted("V09", Level::Info, message, count, percent);
        }
        scan.saturated = Some(saturated);
    }

    let missing = total - measured;
    if missing > 0 {
        let fraction = missing as f64 / total as f64;
        let level = if fraction > tolerances.no_data_warning {
            Level::Warning
        } else {
            Level::Info
        };
        let message = t(
            "V10",
            &[
                ("count", missing.to_string()),
                ("percent", number(100.0 * fraction, 1)),
            ],
        );
        report.add_counted("V10", level, message, missing, 100.0 * fraction);
    }

    if measured == 0 {
        report.add("V11", Level::Error, t("V11.none", &[]));
    } else {
        let (rows, cols) = scan.shape();
        let empty_rows = (0..rows)
            .filter(|&r| (0..cols).all(|c| !scan.value(r, c).is_finite()))
            .count();
        let empty_cols = (0..cols)
            .filter(|&c| (0..rows).all(|r| !scan.value(r, c).is_finite()))
            .count();
        if empty_rows + empty_cols > 0 {
            let message = t(
                "V12",
                &[
                    ("rows", empty_rows.to_string()),
                    ("cols", empty_cols.to_string()),
                ],
            );
            report.add("V12", Level::Info, message);
        }
    }

    if let Some(check) = &profile.unit_check {
        if let Some(declared) = header.get(&check.key).filter(|v| !v.is_empty()) {
            let lower = declared.to_lowercase();
            if check
                .incompatible_values
                .iter()
                .any(|v| v.to_lowercase() == lower)
            {
                let message = t(
                    "V13",
                    &[
                        ("key", check.key.clone()),
                        ("value", declared.to_string()),
                        ("unit", unit),
                    ],
                );
                report.add("V13", Level::Info, message);
            }
        }
    }
}
