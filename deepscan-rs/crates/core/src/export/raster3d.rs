//! Vue 3D isométrique calculée par le processeur, pour le rapport PDF.
//! Elle ne dépend ni de la carte graphique ni de l'interface : la ligne de commande l'obtient aussi.

use super::image::Rgba;
use crate::model::CScan;
use crate::processing::surface::{build_mesh, MeshOptions};
use crate::settings::ViewSettings;
use crate::Result;

/// Direction de la caméra : Scan vers la droite, Index vers le fond, vue de dessus.
const CAMERA: [f64; 3] = [-0.6, -1.0, 0.9];
const SUPERSAMPLING: usize = 2;

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    let length = dot(a, a).sqrt();
    if length > 0.0 {
        a.map(|x| x / length)
    } else {
        a
    }
}

/// Image `width × height` (fond blanc), avec l'orientation et l'exagération des réglages.
pub fn render_isometric(
    scan: &CScan,
    settings: &ViewSettings,
    width: usize,
    height: usize,
) -> Result<Rgba> {
    let options = MeshOptions {
        inverted: settings.z_inverted,
        exaggeration: Some(settings.z_exaggeration),
        ..MeshOptions::default()
    };
    let mesh = build_mesh(scan, options)?;
    let colors = super::mesh::vertex_colors(scan, settings, &mesh)?;

    let toward_camera = unit(CAMERA);
    let right = unit(cross(toward_camera.map(|x| -x), [0.0, 0.0, 1.0]));
    let up = unit(cross(toward_camera, right));
    let projected: Vec<[f64; 3]> = mesh
        .vertices
        .iter()
        .map(|&p| [dot(p, right), dot(p, up), dot(p, toward_camera)])
        .collect();

    let (w, h) = (width * SUPERSAMPLING, height * SUPERSAMPLING);
    let bounds = |k: usize| {
        projected
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| {
                (a.min(p[k]), b.max(p[k]))
            })
    };
    let ((x0, x1), (y0, y1)) = (bounds(0), bounds(1));
    let scale = 0.92 * (w as f64 / (x1 - x0).max(1e-9)).min(h as f64 / (y1 - y0).max(1e-9));
    let screen: Vec<[f64; 3]> = projected
        .iter()
        .map(|p| {
            [
                w as f64 / 2.0 + (p[0] - (x0 + x1) / 2.0) * scale,
                h as f64 / 2.0 - (p[1] - (y0 + y1) / 2.0) * scale,
                p[2],
            ]
        })
        .collect();

    let mut pixels = vec![255u8; w * h * 4];
    let mut depth = vec![f64::NEG_INFINITY; w * h];
    let light = unit([-0.3, -0.5, 1.0]);
    for face in &mesh.faces {
        let ids = face.map(|v| v as usize);
        let [a, b, c] = ids.map(|v| screen[v]);
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
        if area.abs() < 1e-12 {
            continue;
        }
        let [p, q, r] = ids.map(|v| mesh.vertices[v]);
        let normal = unit(cross(sub(q, p), sub(r, p)));
        // Léger ombrage : il rend les reliefs lisibles sans dénaturer les couleurs.
        let shade = 0.78 + 0.22 * dot(normal, light).abs();
        let clamp = |v: f64, max: usize| (v.max(0.0) as usize).min(max - 1);
        let (min_x, max_x) = (
            clamp(a[0].min(b[0]).min(c[0]).floor(), w),
            clamp(a[0].max(b[0]).max(c[0]).ceil(), w),
        );
        let (min_y, max_y) = (
            clamp(a[1].min(b[1]).min(c[1]).floor(), h),
            clamp(a[1].max(b[1]).max(c[1]).ceil(), h),
        );
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let edge = |u: [f64; 3], v: [f64; 3]| {
                    ((v[0] - u[0]) * (py - u[1]) - (px - u[0]) * (v[1] - u[1])) / area
                };
                let weights = [edge(b, c), edge(c, a), edge(a, b)];
                if weights.iter().any(|&t| t < -1e-9) {
                    continue;
                }
                let z = weights[0] * a[2] + weights[1] * b[2] + weights[2] * c[2];
                let at = y * w + x;
                if z <= depth[at] {
                    continue;
                }
                depth[at] = z;
                for channel in 0..3 {
                    let value: f64 = (0..3)
                        .map(|k| weights[k] * f64::from(colors[ids[k]][channel]))
                        .sum();
                    pixels[at * 4 + channel] = (value * shade).clamp(0.0, 255.0) as u8;
                }
            }
        }
    }

    // Réduction par moyenne (anticrénelage).
    let samples = (SUPERSAMPLING * SUPERSAMPLING) as u32;
    let mut output = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            for channel in 0..4 {
                let total: u32 = (0..SUPERSAMPLING)
                    .flat_map(|dy| (0..SUPERSAMPLING).map(move |dx| (dx, dy)))
                    .map(|(dx, dy)| {
                        let at = (y * SUPERSAMPLING + dy) * w + x * SUPERSAMPLING + dx;
                        u32::from(pixels[at * 4 + channel])
                    })
                    .sum();
                output.push((total / samples) as u8);
            }
        }
    }
    Ok(Rgba {
        width,
        height,
        pixels: output,
    })
}
