//! Surface 3D : maillage triangulé, avec trous ou fermé en solide.

use crate::model::CScan;
use crate::{Error, Result};
use std::collections::HashSet;

/// Matière (mm) laissée au-delà de la surface quand la base ne peut pas être le plan Z = 0.
pub const BASE_THICKNESS: f64 = 1.0;

/// Bouche les cellules sans mesure, de proche en proche, par la moyenne des voisines.
pub fn fill_holes(values: &[f64], cols: usize) -> Result<Vec<f64>> {
    let rows = values.len() / cols;
    let mut filled = values.to_vec();
    let mut missing: Vec<usize> = (0..values.len())
        .filter(|&i| !values[i].is_finite())
        .collect();
    if missing.len() == values.len() {
        return Err(Error::Export(
            "Aucune valeur à partir de laquelle boucher les trous".into(),
        ));
    }
    while !missing.is_empty() {
        // Tous les voisins sont lus avant d'écrire : le remplissage est symétrique.
        let updates: Vec<(usize, f64)> = missing
            .iter()
            .filter_map(|&i| {
                let (r, c) = (i / cols, i % cols);
                let neighbours = [
                    (r > 0).then(|| i - cols),
                    (r + 1 < rows).then(|| i + cols),
                    (c > 0).then(|| i - 1),
                    (c + 1 < cols).then(|| i + 1),
                ];
                let (sum, count) = neighbours
                    .into_iter()
                    .flatten()
                    .filter(|&n| filled[n].is_finite())
                    .fold((0.0, 0), |(s, k), n| (s + filled[n], k + 1));
                (count > 0).then(|| (i, sum / count as f64))
            })
            .collect();
        for (i, value) in updates {
            filled[i] = value;
        }
        missing.retain(|&i| !filled[i].is_finite());
    }
    Ok(filled)
}

/// Quadrilatères entre échantillons voisins : `(rows - 1) × (cols - 1)` cases.
#[derive(Clone)]
pub struct QuadMask {
    pub rows: usize,
    pub cols: usize,
    pub cells: Vec<bool>,
}

impl QuadMask {
    pub fn full(rows: usize, cols: usize) -> QuadMask {
        QuadMask {
            rows,
            cols,
            cells: vec![true; rows * cols],
        }
    }

    #[inline]
    pub fn get(&self, row: isize, col: isize) -> bool {
        row >= 0
            && col >= 0
            && (row as usize) < self.rows
            && (col as usize) < self.cols
            && self.cells[row as usize * self.cols + col as usize]
    }

    pub fn any(&self) -> bool {
        self.cells.iter().any(|&c| c)
    }
}

/// Quadrilatères dont les quatre coins sont mesurés. Les contacts en un seul sommet sont
/// supprimés : ils rendraient le solide non étanche.
pub fn quad_mask(values: &[f64], rows: usize, cols: usize) -> QuadMask {
    let mut mask = QuadMask {
        rows: rows.saturating_sub(1),
        cols: cols.saturating_sub(1),
        cells: Vec::new(),
    };
    let valid = |r: usize, c: usize| values[r * cols + c].is_finite();
    mask.cells = (0..mask.rows)
        .flat_map(|r| (0..mask.cols).map(move |c| (r, c)))
        .map(|(r, c)| valid(r, c) && valid(r, c + 1) && valid(r + 1, c) && valid(r + 1, c + 1))
        .collect();
    loop {
        let mut changed = false;
        for r in 0..mask.rows.saturating_sub(1) {
            for c in 0..mask.cols.saturating_sub(1) {
                let (r_, c_) = (r as isize, c as isize);
                let a = mask.get(r_, c_);
                let b = mask.get(r_, c_ + 1);
                let d = mask.get(r_ + 1, c_ + 1);
                let e = mask.get(r_ + 1, c_);
                if a && d && !b && !e {
                    mask.cells[(r + 1) * mask.cols + c + 1] = false;
                    changed = true;
                } else if b && e && !a && !d {
                    mask.cells[(r + 1) * mask.cols + c] = false;
                    changed = true;
                }
            }
        }
        if !changed {
            return mask;
        }
    }
}

pub fn height(value: f64, inverted: bool, exaggeration: f64) -> f64 {
    value
        * if inverted {
            -exaggeration
        } else {
            exaggeration
        }
}

/// Face plane d'un solide : la face par laquelle la pièce a été contrôlée, au plan Z = 0.
/// Valeurs vers le bas, elle est au-dessus de la surface mesurée ; sinon en dessous.
/// Si des valeurs atteignent ou traversent ce plan, la face est écartée de la surface.
pub fn base_height(lowest: f64, highest: f64, inverted: bool) -> f64 {
    match inverted {
        true if highest < -1e-3 => 0.0,
        true => highest + BASE_THICKNESS,
        false if lowest > 1e-3 => 0.0,
        false => lowest - BASE_THICKNESS,
    }
}

pub struct SurfaceMesh {
    /// Sommets en mm.
    pub vertices: Vec<[f64; 3]>,
    /// Triangles, normales vers l'extérieur.
    pub faces: Vec<[u32; 3]>,
    /// Indice à plat de la cellule d'origine de chaque sommet.
    pub vertex_cells: Vec<usize>,
    /// Les `top_faces` premières faces sont la surface mesurée.
    pub top_faces: usize,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct MeshOptions {
    pub inverted: bool,
    pub exaggeration: Option<f64>,
    pub solid: bool,
    pub filled: bool,
}

/// Un sommet par échantillon. Sans `filled`, les zones sans mesure restent des trous.
pub fn build_mesh(scan: &CScan, options: MeshOptions) -> Result<SurfaceMesh> {
    let (rows, cols) = scan.shape();
    if rows < 2 || cols < 2 {
        return Err(Error::Export(
            "La 3D demande au moins 2 × 2 échantillons".into(),
        ));
    }
    if rows.saturating_mul(cols) > 20_000_000 {
        return Err(Error::Export("Grille trop grande pour la 3D".into()));
    }
    let values = if options.filled {
        fill_holes(&scan.values, cols)?
    } else {
        scan.values.clone()
    };
    let mask = quad_mask(&values, rows, cols);
    if !mask.any() {
        return Err(Error::Export(
            "Aucune surface continue : pas quatre cellules voisines mesurées".into(),
        ));
    }
    let exaggeration = options.exaggeration.unwrap_or(1.0);

    let mut remap = vec![u32::MAX; values.len()];
    let mut vertices = Vec::new();
    let mut vertex_cells = Vec::new();
    let mut faces = Vec::new();
    let mut vertex = |i: usize| {
        if remap[i] == u32::MAX {
            remap[i] = vertices.len() as u32;
            vertices.push([
                scan.scan[i % cols],
                scan.index[i / cols],
                height(values[i], options.inverted, exaggeration),
            ]);
            vertex_cells.push(i);
        }
        remap[i]
    };
    for r in 0..mask.rows {
        for c in 0..mask.cols {
            if mask.cells[r * mask.cols + c] {
                let a = r * cols + c;
                let (a_, b, e, d) = (
                    vertex(a),
                    vertex(a + 1),
                    vertex(a + cols),
                    vertex(a + cols + 1),
                );
                faces.push([a_, b, d]);
                faces.push([a_, d, e]);
            }
        }
    }
    let top_faces = faces.len();
    if !options.solid {
        return Ok(SurfaceMesh {
            vertices,
            faces,
            vertex_cells,
            top_faces,
        });
    }

    let count = vertices.len() as u32;
    let (lowest, highest) = vertices
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
            (a.min(v[2]), b.max(v[2]))
        });
    let base = base_height(lowest, highest, options.inverted);
    let bottom: Vec<[f64; 3]> = vertices.iter().map(|v| [v[0], v[1], base]).collect();
    vertices.extend(bottom);
    vertex_cells.extend_from_within(..);

    let edges: Vec<(u32, u32)> = faces
        .iter()
        .flat_map(|f| [(f[0], f[1]), (f[1], f[2]), (f[2], f[0])])
        .collect();
    let set: HashSet<(u32, u32)> = edges.iter().copied().collect();
    let reversed: Vec<[u32; 3]> = faces
        .iter()
        .map(|f| [f[2] + count, f[1] + count, f[0] + count])
        .collect();
    faces.extend(reversed);
    for (start, end) in edges.into_iter().filter(|&(a, b)| !set.contains(&(b, a))) {
        faces.push([start + count, end + count, end]);
        faces.push([start + count, end, start]);
    }
    // Base au-dessus de la surface : le solide serait retourné, les triangles sont réorientés.
    if options.inverted {
        faces.iter_mut().for_each(|f| f.swap(1, 2));
    }
    Ok(SurfaceMesh {
        vertices,
        faces,
        vertex_cells,
        top_faces,
    })
}
