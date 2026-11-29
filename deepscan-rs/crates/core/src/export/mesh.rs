//! Exports maillés : OBJ + MTL coloré et STL binaire. Z en mm réels (sans exagération).

use super::{prepare_output, write_file, Provenance};
use crate::model::CScan;
use crate::palette::{load_palette, Rgb};
use crate::processing::colors::{display_grid, Painter};
use crate::processing::surface::{build_mesh, MeshOptions, SurfaceMesh};
use crate::settings::ViewSettings;
use crate::Result;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};

pub const SOLID_COLOR: Rgb = [160, 160, 160];

/// Couleurs par sommet, identiques à la carte 2D. Trous bouchés en gris.
pub fn vertex_colors(
    scan: &CScan,
    settings: &ViewSettings,
    mesh: &SurfaceMesh,
) -> Result<Vec<Rgb>> {
    let palette = load_palette(&settings.palette)?;
    let painter = Painter::new(scan, settings, &palette);
    let grid = display_grid(scan, settings);
    Ok(mesh
        .vertex_cells
        .iter()
        .map(|&cell| {
            let measured = scan.values[cell];
            if measured.is_finite() {
                painter.rgb(grid.values[cell], measured)
            } else {
                SOLID_COLOR
            }
        })
        .collect())
}

/// Une couleur par face (moyenne des trois sommets) ; flancs et base en gris.
fn face_colors(scan: &CScan, settings: &ViewSettings, mesh: &SurfaceMesh) -> Result<Vec<Rgb>> {
    let palette = load_palette(&settings.palette)?;
    let painter = Painter::new(scan, settings, &palette);
    let grid = display_grid(scan, settings);
    let mean = |values: &[f64], face: &[u32; 3]| {
        face.iter()
            .map(|&v| values[mesh.vertex_cells[v as usize]])
            .sum::<f64>()
            / 3.0
    };
    Ok(mesh
        .faces
        .iter()
        .enumerate()
        .map(|(i, face)| {
            let measured = mean(&scan.values, face);
            if i < mesh.top_faces && measured.is_finite() {
                painter.rgb(mean(&grid.values, face), measured)
            } else {
                SOLID_COLOR
            }
        })
        .collect())
}

fn mesh_options(settings: &ViewSettings, solid: bool, filled: bool) -> MeshOptions {
    MeshOptions {
        inverted: settings.z_inverted,
        exaggeration: None,
        solid,
        filled,
    }
}

pub fn export_obj(
    scan: &CScan,
    settings: &ViewSettings,
    path: &Path,
    solid: bool,
    filled: bool,
) -> Result<Vec<PathBuf>> {
    let material_path = path.with_extension("mtl");
    prepare_output(path, scan.source_path.as_deref())?;
    prepare_output(&material_path, scan.source_path.as_deref())?;
    let mesh = build_mesh(scan, mesh_options(settings, solid, filled))?;
    let colors = face_colors(scan, settings, &mesh)?;
    let mut groups: BTreeMap<Rgb, Vec<usize>> = BTreeMap::new();
    for (i, color) in colors.iter().enumerate() {
        groups.entry(*color).or_default().push(i);
    }
    let comments: String = Provenance::of(scan, settings)
        .lines()
        .iter()
        .map(|l| format!("# {l}\n"))
        .collect();
    let material_name = material_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();

    let mut materials = comments.clone();
    let mut object = comments;
    let _ = writeln!(object, "# unites : mm\nmtllib {material_name}");
    for [x, y, z] in &mesh.vertices {
        let _ = writeln!(object, "v {x:.5} {y:.5} {z:.5}");
    }
    for (i, (color, faces)) in groups.iter().enumerate() {
        let [r, g, b] = color.map(|c| f64::from(c) / 255.0);
        let _ = writeln!(materials, "newmtl c{i}\nKd {r:.4} {g:.4} {b:.4}");
        let _ = writeln!(object, "usemtl c{i}");
        for &face in faces {
            let [a, b, c] = mesh.faces[face].map(|v| v + 1);
            let _ = writeln!(object, "f {a} {b} {c}");
        }
    }
    write_file(&material_path, materials.as_bytes())?;
    write_file(path, object.as_bytes())?;
    Ok(vec![path.to_path_buf(), material_path])
}

/// STL binaire. Son en-tête de 80 octets est trop court : la provenance va dans un fichier joint.
pub fn export_stl(
    scan: &CScan,
    settings: &ViewSettings,
    path: &Path,
    solid: bool,
    filled: bool,
) -> Result<Vec<PathBuf>> {
    let mut sidecar = path.as_os_str().to_owned();
    sidecar.push(".meta.json");
    let sidecar = PathBuf::from(sidecar);
    prepare_output(path, scan.source_path.as_deref())?;
    prepare_output(&sidecar, scan.source_path.as_deref())?;
    let mesh = build_mesh(scan, mesh_options(settings, solid, filled))?;
    let provenance = Provenance::of(scan, settings);
    let mut header = format!(
        "DeepScan {} sha256 {}",
        provenance.profile, provenance.source_sha256
    )
    .into_bytes();
    header.resize(80, b' ');
    let mut out = header;
    out.extend_from_slice(&(mesh.faces.len() as u32).to_le_bytes());
    out.reserve(mesh.faces.len() * 50);
    for face in &mesh.faces {
        let [a, b, c] = face.map(|v| mesh.vertices[v as usize].map(|x| x as f32));
        let u: [f32; 3] = std::array::from_fn(|k| b[k] - a[k]);
        let v: [f32; 3] = std::array::from_fn(|k| c[k] - a[k]);
        let mut n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let length = n.iter().map(|x| x * x).sum::<f32>().sqrt();
        if length > 0.0 {
            n = n.map(|x| x / length);
        }
        for value in n.iter().chain(&a).chain(&b).chain(&c) {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.extend_from_slice(&[0, 0]);
    }
    write_file(path, &out)?;
    write_file(&sidecar, provenance.to_json().as_bytes())?;
    Ok(vec![path.to_path_buf(), sidecar])
}
