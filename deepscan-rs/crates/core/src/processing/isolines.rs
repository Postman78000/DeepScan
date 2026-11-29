//! Isolignes par « marching squares ». Les zones sans mesure ne sont pas franchies.

use crate::model::{finite_range, CScan};
use crate::settings::ViewSettings;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize)]
pub struct Isoline {
    pub level: f64,
    /// Chemins en mm : `[scan, index]`.
    pub paths: Vec<Vec<[f64; 2]>>,
}

/// Niveaux explicites, sinon `count` niveaux régulièrement espacés entre min et max.
pub fn isoline_levels(settings: &ViewSettings, values: &[f64]) -> Vec<f64> {
    if let Some(explicit) = settings.isolines.values.as_ref().filter(|v| !v.is_empty()) {
        let mut levels = explicit.clone();
        levels.sort_by(f64::total_cmp);
        levels.dedup();
        return levels;
    }
    match finite_range(values) {
        Some((low, high)) if low < high => {
            let step = (high - low) / (settings.isolines.count + 1) as f64;
            (1..=settings.isolines.count)
                .map(|i| low + i as f64 * step)
                .collect()
        }
        _ => Vec::new(),
    }
}

/// Une arête de la grille : (ligne, colonne, verticale ?).
type Edge = (usize, usize, bool);

fn segments(scan: &CScan, values: &[f64], level: f64) -> Vec<[Edge; 2]> {
    let (rows, cols) = scan.shape();
    let mut result = Vec::new();
    for r in 0..rows.saturating_sub(1) {
        for c in 0..cols.saturating_sub(1) {
            let corner = |dr: usize, dc: usize| values[(r + dr) * cols + c + dc];
            let (a, b, d, e) = (corner(0, 0), corner(0, 1), corner(1, 1), corner(1, 0));
            if !(a.is_finite() && b.is_finite() && d.is_finite() && e.is_finite()) {
                continue;
            }
            let bottom: Edge = (r, c, false);
            let right: Edge = (r, c + 1, true);
            let top: Edge = (r + 1, c, false);
            let left: Edge = (r, c, true);
            let above = |v: f64| v > level;
            let mut crossed = Vec::with_capacity(4);
            for (edge, u, v) in [(bottom, a, b), (right, b, d), (top, d, e), (left, e, a)] {
                if above(u) != above(v) {
                    crossed.push(edge);
                }
            }
            match crossed.len() {
                2 => result.push([crossed[0], crossed[1]]),
                4 => {
                    // Selle : la valeur au centre décide des coins reliés.
                    let center = (a + b + d + e) / 4.0;
                    if above(center) == above(a) {
                        result.push([bottom, right]);
                        result.push([top, left]);
                    } else {
                        result.push([left, bottom]);
                        result.push([right, top]);
                    }
                }
                _ => {}
            }
        }
    }
    result
}

fn point(scan: &CScan, values: &[f64], level: f64, (r, c, vertical): Edge) -> [f64; 2] {
    let cols = scan.scan.len();
    let (r2, c2) = if vertical { (r + 1, c) } else { (r, c + 1) };
    let (u, v) = (values[r * cols + c], values[r2 * cols + c2]);
    let f = (level - u) / (v - u);
    [
        scan.scan[c] + f * (scan.scan[c2] - scan.scan[c]),
        scan.index[r] + f * (scan.index[r2] - scan.index[r]),
    ]
}

/// Chaîne les segments qui partagent une arête.
fn join(list: &[[Edge; 2]]) -> Vec<Vec<Edge>> {
    let mut at: HashMap<Edge, Vec<usize>> = HashMap::new();
    for (i, segment) in list.iter().enumerate() {
        for edge in segment {
            at.entry(*edge).or_default().push(i);
        }
    }
    let mut used = vec![false; list.len()];
    let mut paths = Vec::new();
    // D'abord les chemins ouverts (extrémités), puis les boucles.
    let ends = (0..list.len()).filter(|&i| list[i].iter().any(|e| at[e].len() == 1));
    let order: Vec<usize> = ends.chain(0..list.len()).collect();
    for start in order {
        if used[start] {
            continue;
        }
        used[start] = true;
        let mut ends = list[start];
        if at[&ends[1]].len() == 1 {
            ends.swap(0, 1);
        }
        let mut path = vec![ends[0], ends[1]];
        loop {
            let last = path[path.len() - 1];
            let Some(&next) = at[&last].iter().find(|&&i| !used[i]) else {
                break;
            };
            used[next] = true;
            let [a, b] = list[next];
            path.push(if a == last { b } else { a });
        }
        paths.push(path);
    }
    paths
}

/// Isolignes de la grandeur `values` (même forme que le C-scan).
pub fn isolines(scan: &CScan, settings: &ViewSettings, values: &[f64]) -> Vec<Isoline> {
    isoline_levels(settings, values)
        .into_iter()
        .filter_map(|level| {
            let paths: Vec<Vec<[f64; 2]>> = join(&segments(scan, values, level))
                .into_iter()
                .map(|path| {
                    path.into_iter()
                        .map(|e| point(scan, values, level, e))
                        .collect()
                })
                .collect();
            (!paths.is_empty()).then_some(Isoline { level, paths })
        })
        .collect()
}
