//! Export STEP AP214 en B-Rep, écrit sans bibliothèque CAO externe (portable partout).
//!
//! La surface est une B-spline de paramètres (u, v) = (Scan, Index) en mm. Le contour des
//! zones mesurées suit des isocourbes de cette surface : les arêtes sont exactes, chaque arête
//! sur la surface porte sa courbe paramétrique (pcurve) et aucun maillage n'est produit.
//!
//! Degré 1 (défaut) : passe par toutes les mesures, sans dépassement entre elles.
//! Degré 3 : surface lisse passant par les mesures, qui peut dépasser aux marches abruptes.

use super::{prepare_output, write_file, Provenance};
use crate::model::CScan;
use crate::processing::surface::{base_height, fill_holes, quad_mask, QuadMask};
use crate::settings::ViewSettings;
use crate::{Error, Result};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::path::Path;

/// Tolérance déclarée dans le fichier (0,1 µm).
const TOLERANCE: &str = "1.E-4";
/// Au-delà, le fichier STEP devient inexploitable en CAO.
pub const MAX_FACES: usize = 60_000;

#[derive(Debug, Clone, Copy)]
pub struct StepOptions {
    pub solid: bool,
    /// Boucher les zones sans mesure (surface pleine sur toute la grille).
    pub filled: bool,
    pub degree: usize,
}

impl Default for StepOptions {
    fn default() -> Self {
        Self {
            solid: false,
            filled: false,
            degree: 1,
        }
    }
}

// --- B-spline -----------------------------------------------------------------------------

/// Vecteur de nœuds d'interpolation aux abscisses `x` (condition « not-a-knot » au degré 3).
struct Axis {
    degree: usize,
    knots: Vec<f64>,
    unique: Vec<f64>,
    multiplicities: Vec<usize>,
}

impl Axis {
    fn new(x: &[f64], degree: usize) -> Axis {
        let degree = if x.len() > degree { degree } else { 1 };
        let skip = if degree == 1 { 1 } else { 2 };
        let interior = &x[skip..x.len() - skip];
        let unique: Vec<f64> = std::iter::once(x[0])
            .chain(interior.iter().copied())
            .chain(std::iter::once(x[x.len() - 1]))
            .collect();
        let mut multiplicities = vec![1; unique.len()];
        multiplicities[0] = degree + 1;
        multiplicities[unique.len() - 1] = degree + 1;
        let knots = unique
            .iter()
            .zip(&multiplicities)
            .flat_map(|(&k, &m)| std::iter::repeat_n(k, m))
            .collect();
        Axis {
            degree,
            knots,
            unique,
            multiplicities,
        }
    }

    fn poles(&self) -> usize {
        self.knots.len() - self.degree - 1
    }

    /// Fonctions de base non nulles en `t` : (indice du premier pôle, valeurs).
    fn basis(&self, t: f64) -> (usize, [f64; 4]) {
        let p = self.degree;
        let span = self
            .knots
            .partition_point(|&k| k <= t)
            .clamp(p + 1, self.poles())
            - 1;
        let mut values = [0.0; 4];
        let (mut left, mut right) = ([0.0; 4], [0.0; 4]);
        values[0] = 1.0;
        for j in 1..=p {
            left[j] = t - self.knots[span + 1 - j];
            right[j] = self.knots[span + j] - t;
            let mut saved = 0.0;
            for r in 0..j {
                let width = right[r + 1] + left[j - r];
                let term = if width != 0.0 { values[r] / width } else { 0.0 };
                values[r] = saved + right[r + 1] * term;
                saved = left[j - r] * term;
            }
            values[j] = saved;
        }
        (span - p, values)
    }
}

/// Matrice de collocation bande, factorisée sans pivotage (elle est totalement positive).
struct Banded {
    n: usize,
    /// `rows[i][j - i + 3]` pour |i - j| ≤ 3.
    rows: Vec<[f64; 7]>,
}

impl Banded {
    fn new(axis: &Axis, x: &[f64]) -> Banded {
        let n = x.len();
        let mut rows = vec![[0.0; 7]; n];
        for (i, &t) in x.iter().enumerate() {
            let (first, values) = axis.basis(t);
            for (k, &value) in values.iter().enumerate().take(axis.degree + 1) {
                if value != 0.0 {
                    rows[i][first + k + 3 - i] = value;
                }
            }
        }
        for k in 0..n {
            for i in k + 1..n.min(k + 4) {
                let factor = rows[i][k + 3 - i] / rows[k][3];
                rows[i][k + 3 - i] = factor;
                for j in k + 1..n.min(k + 4) {
                    rows[i][j + 3 - i] -= factor * rows[k][j + 3 - k];
                }
            }
        }
        Banded { n, rows }
    }

    fn solve(&self, values: &mut [f64]) {
        for i in 1..self.n {
            for j in i.saturating_sub(3)..i {
                values[i] -= self.rows[i][j + 3 - i] * values[j];
            }
        }
        for i in (0..self.n).rev() {
            for j in i + 1..self.n.min(i + 4) {
                values[i] -= self.rows[i][j + 3 - i] * values[j];
            }
            values[i] /= self.rows[i][3];
        }
    }
}

/// Surface interpolant `z` : pôles en `(pole_x[i], pole_y[j], pole_z[j * nx + i])`.
pub struct Surface {
    x: Vec<f64>,
    y: Vec<f64>,
    z: Vec<f64>,
    u: Axis,
    v: Axis,
    pole_x: Vec<f64>,
    pole_y: Vec<f64>,
    pole_z: Vec<f64>,
}

impl Surface {
    pub fn interpolate(x: &[f64], y: &[f64], z: Vec<f64>, degree: usize) -> Surface {
        let (nx, ny) = (x.len(), y.len());
        let (u, v) = (Axis::new(x, degree), Axis::new(y, degree));
        let (mut pole_x, mut pole_y, mut pole_z) = (x.to_vec(), y.to_vec(), z.clone());
        if u.degree > 1 {
            let matrix = Banded::new(&u, x);
            matrix.solve(&mut pole_x);
            pole_z.chunks_mut(nx).for_each(|row| matrix.solve(row));
        }
        if v.degree > 1 {
            let matrix = Banded::new(&v, y);
            matrix.solve(&mut pole_y);
            let mut column = vec![0.0; ny];
            for i in 0..nx {
                (0..ny).for_each(|j| column[j] = pole_z[j * nx + i]);
                matrix.solve(&mut column);
                (0..ny).for_each(|j| pole_z[j * nx + i] = column[j]);
            }
        }
        Surface {
            x: x.to_vec(),
            y: y.to_vec(),
            z,
            u,
            v,
            pole_x,
            pole_y,
            pole_z,
        }
    }

    pub fn evaluate(&self, u: f64, v: f64) -> f64 {
        let (first_u, bu) = self.u.basis(u);
        let (first_v, bv) = self.v.basis(v);
        let nx = self.x.len();
        let mut total = 0.0;
        for (l, &wv) in bv.iter().enumerate().take(self.v.degree + 1) {
            for (k, &wu) in bu.iter().enumerate().take(self.u.degree + 1) {
                total += wv * wu * self.pole_z[(first_v + l) * nx + first_u + k];
            }
        }
        total
    }

    /// Point le plus bas : le degré 3 peut descendre sous les mesures.
    pub fn minimum(&self) -> f64 {
        let data = self.z.iter().copied().fold(f64::INFINITY, f64::min);
        if self.u.degree == 1 && self.v.degree == 1 {
            return data;
        }
        let fine = |a: &[f64]| -> Vec<f64> {
            a.windows(2)
                .flat_map(|w| (0..4).map(|k| w[0] + (w[1] - w[0]) * f64::from(k) / 4.0))
                .chain(std::iter::once(a[a.len() - 1]))
                .collect()
        };
        let (nx, us) = (self.x.len(), fine(&self.x));
        let bases: Vec<(usize, [f64; 4])> = us.iter().map(|&u| self.u.basis(u)).collect();
        let mut lowest = data;
        let mut row = vec![0.0; nx];
        for v in fine(&self.y) {
            let (first_v, bv) = self.v.basis(v);
            row.iter_mut().for_each(|r| *r = 0.0);
            for (l, &wv) in bv.iter().enumerate().take(self.v.degree + 1) {
                let poles = &self.pole_z[(first_v + l) * nx..][..nx];
                row.iter_mut().zip(poles).for_each(|(r, p)| *r += wv * p);
            }
            for (first, bu) in &bases {
                let value: f64 = (0..=self.u.degree).map(|k| bu[k] * row[first + k]).sum();
                lowest = lowest.min(value);
            }
        }
        lowest
    }
}

// --- Contours -----------------------------------------------------------------------------

/// (colonne i, ligne j) d'un échantillon.
pub type Corner = (usize, usize);

/// Composantes 4-connexes du masque (`usize::MAX` hors masque).
fn label_cells(mask: &QuadMask) -> Vec<usize> {
    let mut labels = vec![usize::MAX; mask.cells.len()];
    let mut next = 0;
    let mut stack = Vec::new();
    for start in 0..mask.cells.len() {
        if !mask.cells[start] || labels[start] != usize::MAX {
            continue;
        }
        labels[start] = next;
        stack.push(start);
        while let Some(cell) = stack.pop() {
            let (r, c) = ((cell / mask.cols) as isize, (cell % mask.cols) as isize);
            for (nr, nc) in [(r - 1, c), (r + 1, c), (r, c - 1), (r, c + 1)] {
                if mask.get(nr, nc) {
                    let n = nr as usize * mask.cols + nc as usize;
                    if labels[n] == usize::MAX {
                        labels[n] = next;
                        stack.push(n);
                    }
                }
            }
        }
        next += 1;
    }
    labels
}

pub struct Loop {
    pub component: usize,
    /// Sommets d'angle seulement.
    pub corners: Vec<Corner>,
    /// Aire signée en cases : positive pour un contour extérieur, négative pour un trou.
    pub area: f64,
}

/// Contours du masque, la matière à gauche du parcours. Le masque ne doit pas avoir de
/// contact diagonal (voir `quad_mask`).
pub fn boundary_loops(mask: &QuadMask) -> Result<Vec<Loop>> {
    let labels = label_cells(mask);
    let mut following: BTreeMap<Corner, (Corner, usize)> = BTreeMap::new();
    for r in 0..mask.rows {
        for c in 0..mask.cols {
            if !mask.cells[r * mask.cols + c] {
                continue;
            }
            let label = labels[r * mask.cols + c];
            let (ri, ci) = (r as isize, c as isize);
            for (absent, start, end) in [
                (!mask.get(ri - 1, ci), (c, r), (c + 1, r)),
                (!mask.get(ri, ci + 1), (c + 1, r), (c + 1, r + 1)),
                (!mask.get(ri + 1, ci), (c + 1, r + 1), (c, r + 1)),
                (!mask.get(ri, ci - 1), (c, r + 1), (c, r)),
            ] {
                if absent && following.insert(start, (end, label)).is_some() {
                    return Err(Error::Export("Contour non manifold".into()));
                }
            }
        }
    }
    let mut loops = Vec::new();
    while let Some((start, (mut point, component))) = following.pop_first() {
        let mut path = vec![start];
        while point != start {
            path.push(point);
            point = following
                .remove(&point)
                .ok_or_else(|| Error::Export("Contour ouvert".into()))?
                .0;
        }
        let n = path.len();
        let corners: Vec<Corner> = (0..n)
            .filter(|&k| {
                let (before, here, after) = (path[(k + n - 1) % n], path[k], path[(k + 1) % n]);
                !((before.0 == here.0 && here.0 == after.0)
                    || (before.1 == here.1 && here.1 == after.1))
            })
            .map(|k| path[k])
            .collect();
        let area = 0.5
            * (0..corners.len())
                .map(|k| {
                    let (a, b) = (corners[k], corners[(k + 1) % corners.len()]);
                    a.0 as f64 * b.1 as f64 - b.0 as f64 * a.1 as f64
                })
                .sum::<f64>();
        loops.push(Loop {
            component,
            corners,
            area,
        });
    }
    Ok(loops)
}

// --- Écriture STEP ------------------------------------------------------------------------

/// Réel au format ISO 10303-21 : le point décimal est obligatoire.
fn real(value: f64) -> String {
    let text = format!("{value:?}");
    match text.split_once('e') {
        Some((mantissa, exponent)) => {
            let dot = if mantissa.contains('.') { "" } else { "." };
            format!("{mantissa}{dot}E{exponent}")
        }
        None => text,
    }
}

fn reals(values: &[f64]) -> String {
    values
        .iter()
        .map(|&v| real(v))
        .collect::<Vec<_>>()
        .join(",")
}

fn references(ids: &[usize]) -> String {
    ids.iter()
        .map(|id| format!("#{id}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// Chaîne STEP : apostrophes doublées, caractères non ASCII en `\X2\`.
fn step_string(text: &str) -> String {
    let mut result = String::new();
    for c in text.chars() {
        match c {
            '\'' => result.push_str("''"),
            '\\' => result.push_str("\\\\"),
            ' '..='~' => result.push(c),
            _ => {
                result.push_str("\\X2\\");
                for unit in c.encode_utf16(&mut [0; 2]) {
                    let _ = write!(result, "{unit:04X}");
                }
                result.push_str("\\X0\\");
            }
        }
    }
    result
}

#[derive(Default)]
struct Writer {
    data: String,
    last: usize,
    /// Demi-tour autour de l'axe X des points et directions 3D (valeurs vers le bas). Une
    /// rotation conserve l'orientation des faces : la topologie du solide reste la même.
    turned: bool,
}

impl Writer {
    fn add(&mut self, entity: impl std::fmt::Display) -> usize {
        self.last += 1;
        let _ = writeln!(self.data, "#{}={entity};", self.last);
        self.last
    }

    fn oriented(&self, p: &[f64]) -> String {
        match *p {
            [x, y, z] if self.turned => reals(&[x, 0.0 - y, 0.0 - z]),
            _ => reals(p),
        }
    }

    fn point(&mut self, p: &[f64]) -> usize {
        let text = self.oriented(p);
        self.add(format_args!("CARTESIAN_POINT('',({text}))"))
    }

    fn direction(&mut self, d: &[f64]) -> usize {
        let text = self.oriented(d);
        self.add(format_args!("DIRECTION('',({text}))"))
    }

    fn line(&mut self, origin: &[f64], direction: &[f64]) -> usize {
        let p = self.point(origin);
        let d = self.direction(direction);
        let vector = self.add(format_args!("VECTOR('',#{d},1.0)"));
        self.add(format_args!("LINE('',#{p},#{vector})"))
    }

    fn placement(&mut self, origin: [f64; 3], normal: [f64; 3], reference: [f64; 3]) -> usize {
        let p = self.point(&origin);
        let n = self.direction(&normal);
        let r = self.direction(&reference);
        self.add(format_args!("AXIS2_PLACEMENT_3D('',#{p},#{n},#{r})"))
    }

    fn plane(&mut self, origin: [f64; 3], normal: [f64; 3], reference: [f64; 3]) -> usize {
        let placement = self.placement(origin, normal, reference);
        self.add(format_args!("PLANE('',#{placement})"))
    }
}

/// Une arête et le sens dans lequel un contour la parcourt.
#[derive(Clone, Copy)]
struct Oriented {
    edge: usize,
    forward: bool,
}

impl Oriented {
    fn reversed(self) -> Oriented {
        Oriented {
            forward: !self.forward,
            ..self
        }
    }
}

/// Construit des faces aux sommets et arêtes partagés (condition d'un solide valide).
struct Brep<'a> {
    writer: Writer,
    surface: &'a Surface,
    surface_id: usize,
    context_2d: usize,
    base: f64,
    vertices: HashMap<(Corner, bool), usize>,
    edges: HashMap<(u8, Corner, Corner), usize>,
    isocurves: HashMap<(bool, usize), usize>,
}

impl<'a> Brep<'a> {
    fn new(surface: &'a Surface, base: f64, turned: bool) -> Brep<'a> {
        let mut writer = Writer {
            turned,
            ..Writer::default()
        };
        let nx = surface.x.len();
        let mut rows = Vec::with_capacity(nx);
        for i in 0..nx {
            let ids: Vec<usize> = (0..surface.y.len())
                .map(|j| {
                    writer.point(&[
                        surface.pole_x[i],
                        surface.pole_y[j],
                        surface.pole_z[j * nx + i],
                    ])
                })
                .collect();
            rows.push(format!("({})", references(&ids)));
        }
        let (u, v) = (&surface.u, &surface.v);
        let list = |m: &[usize]| m.iter().map(usize::to_string).collect::<Vec<_>>().join(",");
        let surface_id = writer.add(format_args!(
            "B_SPLINE_SURFACE_WITH_KNOTS('',{},{},({}),.UNSPECIFIED.,.F.,.F.,.U.,({}),({}),({}),({}),.UNSPECIFIED.)",
            u.degree,
            v.degree,
            rows.join(","),
            list(&u.multiplicities),
            list(&v.multiplicities),
            reals(&u.unique),
            reals(&v.unique),
        ));
        let context_2d = writer.add(
            "(GEOMETRIC_REPRESENTATION_CONTEXT(2)PARAMETRIC_REPRESENTATION_CONTEXT()REPRESENTATION_CONTEXT('2D SPACE',''))",
        );
        Brep {
            writer,
            surface,
            surface_id,
            context_2d,
            base,
            vertices: HashMap::new(),
            edges: HashMap::new(),
            isocurves: HashMap::new(),
        }
    }

    fn position(&self, (i, j): Corner, bottom: bool) -> [f64; 3] {
        let s = self.surface;
        let z = if bottom {
            self.base
        } else {
            s.z[j * s.x.len() + i]
        };
        [s.x[i], s.y[j], z]
    }

    fn vertex(&mut self, corner: Corner, bottom: bool) -> usize {
        if let Some(&id) = self.vertices.get(&(corner, bottom)) {
            return id;
        }
        let position = self.position(corner, bottom);
        let point = self.writer.point(&position);
        let id = self.writer.add(format_args!("VERTEX_POINT('',#{point})"));
        self.vertices.insert((corner, bottom), id);
        id
    }

    /// Isocourbe complète de la surface, avec sa pcurve (droite dans l'espace (u, v)).
    /// `horizontal` : v = y[index] fixé, paramètre u ; sinon u = x[index], paramètre v.
    fn isocurve(&mut self, horizontal: bool, index: usize) -> usize {
        if let Some(&id) = self.isocurves.get(&(horizontal, index)) {
            return id;
        }
        let s = self.surface;
        let nx = s.x.len();
        let (along, across, fixed) = if horizontal {
            (&s.u, &s.v, s.y[index])
        } else {
            (&s.v, &s.u, s.x[index])
        };
        let (first, weights) = across.basis(fixed);
        let count = along.poles();
        let poles: Vec<usize> = (0..count)
            .map(|k| {
                let z: f64 = (0..=across.degree)
                    .filter(|&l| weights[l] != 0.0)
                    .map(|l| {
                        let m = first + l;
                        weights[l] * s.pole_z[if horizontal { m * nx + k } else { k * nx + m }]
                    })
                    .sum();
                let position = if horizontal {
                    [s.pole_x[k], fixed, z]
                } else {
                    [fixed, s.pole_y[k], z]
                };
                self.writer.point(&position)
            })
            .collect();
        let multiplicities: Vec<String> =
            along.multiplicities.iter().map(usize::to_string).collect();
        let curve = self.writer.add(format_args!(
            "B_SPLINE_CURVE_WITH_KNOTS('',{},({}),.UNSPECIFIED.,.F.,.F.,({}),({}),.UNSPECIFIED.)",
            along.degree,
            references(&poles),
            multiplicities.join(","),
            reals(&along.unique),
        ));
        let (origin, direction) = if horizontal {
            ([0.0, fixed], [1.0, 0.0])
        } else {
            ([fixed, 0.0], [0.0, 1.0])
        };
        let line = self.writer.line(&origin, &direction);
        let context = self.context_2d;
        let definition = self.writer.add(format_args!(
            "DEFINITIONAL_REPRESENTATION('',(#{line}),#{context})"
        ));
        let surface = self.surface_id;
        let pcurve = self
            .writer
            .add(format_args!("PCURVE('',#{surface},#{definition})"));
        let id = self.writer.add(format_args!(
            "SURFACE_CURVE('',#{curve},(#{pcurve}),.PCURVE_S1.)"
        ));
        self.isocurves.insert((horizontal, index), id);
        id
    }

    fn edge_curve(
        &mut self,
        key: (u8, Corner, Corner),
        ends: [usize; 2],
        geometry: usize,
    ) -> usize {
        let [start, end] = ends;
        let id = self.writer.add(format_args!(
            "EDGE_CURVE('',#{start},#{end},#{geometry},.T.)"
        ));
        self.edges.insert(key, id);
        id
    }

    /// Arête sur la surface, orientée de `a` vers `b`.
    fn top_edge(&mut self, a: Corner, b: Corner) -> Oriented {
        let (first, second) = (a.min(b), a.max(b));
        let key = (0, first, second);
        let edge = match self.edges.get(&key) {
            Some(&id) => id,
            None => {
                let horizontal = first.1 == second.1;
                let curve = self.isocurve(horizontal, if horizontal { first.1 } else { first.0 });
                let ends = [self.vertex(first, false), self.vertex(second, false)];
                self.edge_curve(key, ends, curve)
            }
        };
        Oriented {
            edge,
            forward: a == first,
        }
    }

    fn straight(
        &mut self,
        key: (u8, Corner, Corner),
        from: (Corner, bool),
        to: (Corner, bool),
    ) -> usize {
        if let Some(&id) = self.edges.get(&key) {
            return id;
        }
        let (p, q) = (self.position(from.0, from.1), self.position(to.0, to.1));
        let delta: [f64; 3] = std::array::from_fn(|k| q[k] - p[k]);
        let length = delta.iter().map(|d| d * d).sum::<f64>().sqrt();
        let line = self.writer.line(&p, &delta.map(|d| d / length));
        let ends = [self.vertex(from.0, from.1), self.vertex(to.0, to.1)];
        self.edge_curve(key, ends, line)
    }

    fn bottom_edge(&mut self, a: Corner, b: Corner) -> Oriented {
        let (first, second) = (a.min(b), a.max(b));
        let edge = self.straight((1, first, second), (first, true), (second, true));
        Oriented {
            edge,
            forward: a == first,
        }
    }

    /// Arête verticale, de la base vers la surface.
    fn side_edge(&mut self, corner: Corner) -> Oriented {
        let edge = self.straight((2, corner, corner), (corner, true), (corner, false));
        Oriented {
            edge,
            forward: true,
        }
    }

    fn face(&mut self, geometry: usize, loops: &[Vec<Oriented>], same_sense: bool) -> usize {
        let mut bounds = Vec::with_capacity(loops.len());
        for (k, edges) in loops.iter().enumerate() {
            let oriented: Vec<usize> = edges
                .iter()
                .map(|o| {
                    let sense = if o.forward { ".T." } else { ".F." };
                    let edge = o.edge;
                    self.writer
                        .add(format_args!("ORIENTED_EDGE('',*,*,#{edge},{sense})"))
                })
                .collect();
            let wire = self
                .writer
                .add(format_args!("EDGE_LOOP('',({}))", references(&oriented)));
            let kind = if k == 0 {
                "FACE_OUTER_BOUND"
            } else {
                "FACE_BOUND"
            };
            bounds.push(self.writer.add(format_args!("{kind}('',#{wire},.T.)")));
        }
        let sense = if same_sense { ".T." } else { ".F." };
        self.writer.add(format_args!(
            "ADVANCED_FACE('',({}),#{geometry},{sense})",
            references(&bounds)
        ))
    }

    /// Solide fermé d'une composante ; `loops[0]` est le contour extérieur.
    fn solid(&mut self, loops: &[Vec<Corner>]) -> Result<usize> {
        let segments: Vec<Vec<(Corner, Corner)>> = loops
            .iter()
            .map(|l| (0..l.len()).map(|k| (l[k], l[(k + 1) % l.len()])).collect())
            .collect();
        // Chaque arête doit servir exactement deux fois, en sens opposés.
        let mut uses: HashMap<usize, (u32, i32)> = HashMap::new();
        let mut record = |wires: &[Vec<Oriented>], face_forward: bool| {
            for o in wires.iter().flatten() {
                let entry = uses.entry(o.edge).or_default();
                entry.0 += 1;
                entry.1 += if o.forward == face_forward { 1 } else { -1 };
            }
        };

        let top: Vec<Vec<Oriented>> = segments
            .iter()
            .map(|s| s.iter().map(|&(a, b)| self.top_edge(a, b)).collect())
            .collect();
        let mut faces = vec![self.face(self.surface_id, &top, true)];
        record(&top, true);

        // La base regarde vers le bas : vue de ce côté, chaque contour est parcouru à l'envers.
        let bottom: Vec<Vec<Oriented>> = segments
            .iter()
            .map(|s| {
                s.iter()
                    .rev()
                    .map(|&(a, b)| self.bottom_edge(a, b).reversed())
                    .collect()
            })
            .collect();
        let plane = self
            .writer
            .plane([0.0, 0.0, self.base], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
        faces.push(self.face(plane, &bottom, false));
        record(&bottom, true);

        for &(a, b) in segments.iter().flatten() {
            let sign = |from: usize, to: usize| (to as isize - from as isize).signum() as f64;
            let (di, dj) = (sign(a.0, b.0), sign(a.1, b.1));
            let origin = self.position(a, true);
            // Normale vers l'extérieur : à droite du sens de parcours.
            let plane = self
                .writer
                .plane(origin, [dj, 0.0 - di, 0.0], [di, dj, 0.0]);
            let wire = vec![vec![
                self.bottom_edge(a, b),
                self.side_edge(b),
                self.top_edge(b, a),
                self.side_edge(a).reversed(),
            ]];
            faces.push(self.face(plane, &wire, true));
            record(&wire, true);
        }
        if uses
            .values()
            .any(|&(count, balance)| count != 2 || balance != 0)
        {
            return Err(Error::Export("Le solide produit n'est pas fermé".into()));
        }
        let shell = self
            .writer
            .add(format_args!("CLOSED_SHELL('',({}))", references(&faces)));
        Ok(self
            .writer
            .add(format_args!("MANIFOLD_SOLID_BREP('',#{shell})")))
    }

    /// Surface découpée d'une composante.
    fn sheet(&mut self, loops: &[Vec<Corner>]) -> usize {
        let wires: Vec<Vec<Oriented>> = loops
            .iter()
            .map(|l| {
                (0..l.len())
                    .map(|k| self.top_edge(l[k], l[(k + 1) % l.len()]))
                    .collect()
            })
            .collect();
        let face = self.face(self.surface_id, &wires, true);
        self.writer.add(format_args!("OPEN_SHELL('',(#{face}))"))
    }

    /// Structure de produit, unités et représentation autour des formes.
    fn finish(mut self, shapes: &[usize], solid: bool, name: &str) -> String {
        let w = &mut self.writer;
        // Le repère du modèle, lui, ne tourne pas.
        w.turned = false;
        let name = step_string(name);
        let length = w.add("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))");
        let angle = w.add("(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.))");
        let solid_angle = w.add("(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT())");
        let accuracy = w.add(format_args!(
            "UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE({TOLERANCE}),#{length},'distance_accuracy_value','confusion accuracy')"
        ));
        let context = w.add(format_args!(
            "(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#{accuracy}))GLOBAL_UNIT_ASSIGNED_CONTEXT((#{length},#{angle},#{solid_angle}))REPRESENTATION_CONTEXT('Context','3D'))"
        ));
        let axis = w.placement([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
        let representation = if solid {
            w.add(format_args!(
                "ADVANCED_BREP_SHAPE_REPRESENTATION('',(#{axis},{}),#{context})",
                references(shapes)
            ))
        } else {
            let model = w.add(format_args!(
                "SHELL_BASED_SURFACE_MODEL('',({}))",
                references(shapes)
            ));
            w.add(format_args!(
                "MANIFOLD_SURFACE_SHAPE_REPRESENTATION('',(#{axis},#{model}),#{context})"
            ))
        };
        let application =
            w.add("APPLICATION_CONTEXT('core data for automotive mechanical design processes')");
        w.add(format_args!(
            "APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,#{application})"
        ));
        let product_context = w.add(format_args!(
            "PRODUCT_CONTEXT('',#{application},'mechanical')"
        ));
        let product = w.add(format_args!(
            "PRODUCT('{name}','{name}','',(#{product_context}))"
        ));
        w.add(format_args!(
            "PRODUCT_RELATED_PRODUCT_CATEGORY('part',$,(#{product}))"
        ));
        let formation = w.add(format_args!(
            "PRODUCT_DEFINITION_FORMATION('','',#{product})"
        ));
        let definition_context = w.add(format_args!(
            "PRODUCT_DEFINITION_CONTEXT('part definition',#{application},'design')"
        ));
        let definition = w.add(format_args!(
            "PRODUCT_DEFINITION('design','',#{formation},#{definition_context})"
        ));
        let shape = w.add(format_args!(
            "PRODUCT_DEFINITION_SHAPE('','',#{definition})"
        ));
        w.add(format_args!(
            "SHAPE_DEFINITION_REPRESENTATION(#{shape},#{representation})"
        ));
        self.writer.data
    }
}

/// Contenu du fichier STEP. Z est en mm réels, sans exagération.
pub fn build_step(scan: &CScan, settings: &ViewSettings, options: StepOptions) -> Result<String> {
    if options.degree != 1 && options.degree != 3 {
        return Err(Error::Export("Degré de surface STEP : 1 ou 3".into()));
    }
    let (rows, cols) = scan.shape();
    if rows < 2 || cols < 2 {
        return Err(Error::Export(
            "La 3D demande au moins 2 × 2 échantillons".into(),
        ));
    }
    if rows.saturating_mul(cols) > 4_000_000 {
        return Err(Error::Export(
            "Grille trop grande pour un export STEP".into(),
        ));
    }
    let mut filled_values = fill_holes(&scan.values, cols)?;
    let mut mask = if options.filled {
        QuadMask::full(rows - 1, cols - 1)
    } else {
        quad_mask(&scan.values, rows, cols)
    };
    // Valeurs vers le bas : la pièce est construite retournée, face contrôlée en bas et Index
    // changé de signe, puis remise en place par un demi-tour à l'écriture des coordonnées.
    let mut index = scan.index.clone();
    if settings.z_inverted {
        index = index.iter().rev().map(|&y| -y).collect();
        filled_values = filled_values
            .chunks(cols)
            .rev()
            .flatten()
            .copied()
            .collect();
        mask.cells = mask
            .cells
            .chunks(mask.cols)
            .rev()
            .flatten()
            .copied()
            .collect();
    }
    if !mask.any() {
        return Err(Error::Export(
            "Aucune surface continue : pas quatre cellules voisines mesurées".into(),
        ));
    }
    let mut components: BTreeMap<usize, Vec<Loop>> = BTreeMap::new();
    let mut segments = 0;
    for contour in boundary_loops(&mask)? {
        segments += contour.corners.len();
        components
            .entry(contour.component)
            .or_default()
            .push(contour);
    }
    let faces = components.len()
        + if options.solid {
            segments + components.len()
        } else {
            0
        };
    if faces > MAX_FACES {
        return Err(Error::Export(format!(
            "Contour trop morcelé pour un STEP exploitable ({faces} faces) : activer le bouchage des trous"
        )));
    }

    let surface = Surface::interpolate(&scan.scan, &index, filled_values, options.degree);
    let minimum = surface.minimum();
    let base = base_height(minimum, minimum, false);
    let mut brep = Brep::new(&surface, base, settings.z_inverted);
    let mut shapes = Vec::with_capacity(components.len());
    for mut loops in components.into_values() {
        // Le contour extérieur (aire positive) doit venir en premier.
        loops.sort_by(|a, b| b.area.total_cmp(&a.area));
        let corners: Vec<Vec<Corner>> = loops.into_iter().map(|l| l.corners).collect();
        shapes.push(if options.solid {
            brep.solid(&corners)?
        } else {
            brep.sheet(&corners)
        });
    }
    let source = scan.source_name();
    let data = brep.finish(&shapes, options.solid, &source);

    let provenance = Provenance::of(scan, settings);
    // Commentaire ISO 10303-21 : ASCII, sans fermeture anticipée.
    let comment = super::image::ascii_json(&provenance.lines().join("\n")).replace("*/", "* /");
    Ok(format!(
        "ISO-10303-21;\n/*\n{comment}\n*/\nHEADER;\nFILE_DESCRIPTION(('DeepScan C-scan B-Rep'),'2;1');\n\
         FILE_NAME('{}','{}',(''),(''),'{}','DeepScan','');\n\
         FILE_SCHEMA(('AUTOMOTIVE_DESIGN {{ 1 0 10303 214 1 1 1 1 }}'));\nENDSEC;\nDATA;\n{data}ENDSEC;\nEND-ISO-10303-21;\n",
        step_string(&source),
        provenance.created,
        step_string(&provenance.generator),
    ))
}

pub fn export_step(
    scan: &CScan,
    settings: &ViewSettings,
    path: &Path,
    options: StepOptions,
) -> Result<()> {
    prepare_output(path, scan.source_path.as_deref())?;
    let content = build_step(scan, settings, options)?;
    write_file(path, content.as_bytes())
}
