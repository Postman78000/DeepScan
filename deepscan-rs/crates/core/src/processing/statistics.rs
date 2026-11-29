//! Statistiques sur toute la carte ou sur un rectangle.

use crate::model::{finite_range, CScan};
use crate::processing::colors::{has_loss, is_alert, thickness_loss};
use crate::profile::Direction;
use crate::settings::ViewSettings;
use serde::{Deserialize, Serialize};
use std::ops::Range;

pub const HISTOGRAM_BINS: usize = 40;

/// Rectangle en mm (Scan en X, Index en Y).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
pub struct Rect {
    pub scan_min: f64,
    pub scan_max: f64,
    pub index_min: f64,
    pub index_max: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ThresholdStats {
    pub value: f64,
    pub direction: Direction,
    pub color: String,
    pub below_count: usize,
    pub above_count: usize,
    pub below_percent: f64,
    pub above_percent: f64,
    pub alert_area_mm2: f64,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Statistics {
    pub unit: String,
    pub cells: usize,
    pub measured: usize,
    pub missing: usize,
    pub measured_area_mm2: f64,
    pub minimum: Option<f64>,
    pub maximum: Option<f64>,
    pub mean: Option<f64>,
    pub std: Option<f64>,
    pub median: Option<f64>,
    pub saturated_count: Option<usize>,
    pub saturated_percent: Option<f64>,
    pub loss_mean_percent: Option<f64>,
    pub loss_max_percent: Option<f64>,
    pub thresholds: Vec<ThresholdStats>,
    pub histogram_counts: Vec<usize>,
    pub histogram_edges: Vec<f64>,
    pub region: Option<Rect>,
}

/// Cellules dont le centre est dans le rectangle.
pub fn region_ranges(scan: &CScan, region: &Rect) -> (Range<usize>, Range<usize>) {
    let inside = |axis: &[f64], low: f64, high: f64| {
        let start = axis.partition_point(|&v| v < low);
        let end = axis.partition_point(|&v| v <= high);
        start..end.max(start)
    };
    (
        inside(&scan.index, region.index_min, region.index_max),
        inside(&scan.scan, region.scan_min, region.scan_max),
    )
}

pub fn compute_statistics(
    scan: &CScan,
    settings: &ViewSettings,
    region: Option<Rect>,
) -> Statistics {
    let (rows, cols) = match &region {
        Some(r) => region_ranges(scan, r),
        None => (0..scan.index.len(), 0..scan.scan.len()),
    };
    let width = scan.scan.len();
    let indices: Vec<usize> = rows
        .flat_map(|r| cols.clone().map(move |c| r * width + c))
        .collect();
    let mut values: Vec<f64> = indices
        .iter()
        .map(|&i| scan.values[i])
        .filter(|v| v.is_finite())
        .collect();
    let measured = values.len();
    let percent = |n: usize| {
        if measured > 0 {
            100.0 * n as f64 / measured as f64
        } else {
            0.0
        }
    };

    let mut stats = Statistics {
        unit: scan.unit.clone(),
        cells: indices.len(),
        measured,
        missing: indices.len() - measured,
        measured_area_mm2: measured as f64 * scan.cell_area(),
        region,
        ..Statistics::default()
    };
    if let Some(saturated) = &scan.saturated {
        let count = indices.iter().filter(|&&i| saturated[i]).count();
        stats.saturated_count = Some(count);
        stats.saturated_percent = Some(percent(count));
    }
    stats.thresholds = settings
        .thresholds
        .iter()
        .map(|th| {
            let below = values.iter().filter(|&&v| v < th.value).count();
            let above = values.iter().filter(|&&v| v > th.value).count();
            let alerts = values.iter().filter(|&&v| is_alert(v, th)).count();
            ThresholdStats {
                value: th.value,
                direction: th.direction,
                color: th.color.clone(),
                below_count: below,
                above_count: above,
                below_percent: percent(below),
                above_percent: percent(above),
                alert_area_mm2: alerts as f64 * scan.cell_area(),
            }
        })
        .collect();
    let Some((minimum, maximum)) = finite_range(&values) else {
        return stats;
    };

    let n = measured as f64;
    let mean = values.iter().sum::<f64>() / n;
    let variance = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n;
    values.sort_by(f64::total_cmp);
    let middle = measured / 2;
    let median = if measured % 2 == 1 {
        values[middle]
    } else {
        (values[middle - 1] + values[middle]) / 2.0
    };
    stats.minimum = Some(minimum);
    stats.maximum = Some(maximum);
    stats.mean = Some(mean);
    stats.std = Some(variance.sqrt());
    stats.median = Some(median);

    if let Some(nominal) = settings
        .nominal_thickness
        .filter(|_| has_loss(scan, settings))
    {
        stats.loss_mean_percent = Some(thickness_loss(mean, nominal));
        stats.loss_max_percent = Some(thickness_loss(minimum, nominal));
    }

    let (low, high) = if minimum == maximum {
        (minimum - 0.5, maximum + 0.5)
    } else {
        (minimum, maximum)
    };
    let step = (high - low) / HISTOGRAM_BINS as f64;
    let mut counts = vec![0; HISTOGRAM_BINS];
    for &v in &values {
        counts[(((v - low) / step) as usize).min(HISTOGRAM_BINS - 1)] += 1;
    }
    stats.histogram_counts = counts;
    stats.histogram_edges = (0..=HISTOGRAM_BINS)
        .map(|i| low + i as f64 * step)
        .collect();
    stats
}
