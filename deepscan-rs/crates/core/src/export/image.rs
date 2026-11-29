//! Carte C-scan en PNG, TIFF ou JPEG, aux proportions exactes.

use super::{prepare_output, write_file, Provenance};
use crate::model::CScan;
use crate::palette::load_palette;
use crate::processing::colors::{colorize, display_grid};
use crate::processing::isolines::isolines;
use crate::settings::ViewSettings;
use crate::{Error, Result};
use std::io::Cursor;
use std::path::Path;

pub const DEFAULT_PX_PER_MM: f64 = 4.0;
pub const MAX_PIXELS: u64 = 100_000_000;

pub struct Rgba {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

impl Rgba {
    fn put(&mut self, x: i64, y: i64, color: [u8; 4]) {
        if x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height {
            let at = (y as usize * self.width + x as usize) * 4;
            self.pixels[at..at + 4].copy_from_slice(&color);
        }
    }

    fn line(&mut self, from: (f64, f64), to: (f64, f64), thickness: i64, color: [u8; 4]) {
        let steps = (to.0 - from.0)
            .abs()
            .max((to.1 - from.1).abs())
            .ceil()
            .max(1.0) as usize;
        for k in 0..=steps {
            let f = k as f64 / steps as f64;
            let x = (from.0 + f * (to.0 - from.0)).floor() as i64 - (thickness - 1) / 2;
            let y = (from.1 + f * (to.1 - from.1)).floor() as i64 - (thickness - 1) / 2;
            for dy in 0..thickness {
                for dx in 0..thickness {
                    self.put(x + dx, y + dy, color);
                }
            }
        }
    }
}

/// Plus proche voisin ; la ligne 0 du résultat est le haut de l'image (Index max).
pub fn resample(rgba: &[u8], rows: usize, cols: usize, width: usize, height: usize) -> Rgba {
    let pick = |k: usize, count: usize, size: usize| {
        (((k as f64 + 0.5) * count as f64 / size as f64) as usize).min(count - 1)
    };
    let columns: Vec<usize> = (0..width).map(|x| pick(x, cols, width)).collect();
    let mut pixels = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        let row = rows - 1 - pick(y, rows, height);
        for &col in &columns {
            let at = (row * cols + col) * 4;
            pixels.extend_from_slice(&rgba[at..at + 4]);
        }
    }
    Rgba {
        width,
        height,
        pixels,
    }
}

pub fn render_size(scan: &CScan, px_per_mm: f64) -> (f64, f64) {
    let [x0, x1, y0, y1] = scan.extent();
    (
        ((x1 - x0) * px_per_mm).round_ties_even().max(1.0),
        ((y1 - y0) * px_per_mm).round_ties_even().max(1.0),
    )
}

/// Image de la carte seule. Applique le recadrage d'affichage s'il est demandé.
pub fn render_image(
    scan: &CScan,
    settings: &ViewSettings,
    px_per_mm: f64,
    with_isolines: bool,
) -> Result<Rgba> {
    settings.validate()?;
    if !(px_per_mm > 0.0 && px_per_mm.is_finite()) {
        return Err(Error::Export(
            "La résolution (px/mm) doit être positive".into(),
        ));
    }
    let palette = load_palette(&settings.palette)?;
    let cropped = settings
        .crop_to_measured
        .then(|| scan.cropped_to_measured());
    let shown = cropped.as_ref().unwrap_or(scan);
    let (width, height) = render_size(shown, px_per_mm);
    if width * height > MAX_PIXELS as f64 {
        return Err(Error::Export(format!(
            "Image trop grande ({width} × {height} px) : réduire la résolution"
        )));
    }
    // La plage couleur reste celle de la carte entière : un recadrage ne change pas les couleurs.
    let rgba = colorize(shown, scan, settings, &palette);
    let (rows, cols) = shown.shape();
    let mut image = resample(&rgba, rows, cols, width as usize, height as usize);
    if with_isolines && settings.isolines.enabled {
        let [x0, _, _, y1] = shown.extent();
        let thickness = (px_per_mm / 4.0).round().max(1.0) as i64;
        let grid = display_grid(shown, settings);
        for line in isolines(shown, settings, &grid.values) {
            for path in line.paths {
                for pair in path.windows(2) {
                    let at = |p: [f64; 2]| ((p[0] - x0) * px_per_mm, (y1 - p[1]) * px_per_mm);
                    image.line(at(pair[0]), at(pair[1]), thickness, [0, 0, 0, 255]);
                }
            }
        }
    }
    Ok(image)
}

pub fn encode_png(image: &Rgba, metadata: Option<&str>, px_per_mm: Option<f64>) -> Result<Vec<u8>> {
    let mut output = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut output, image.width as u32, image.height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        if let Some(ppm) = px_per_mm {
            let per_metre = (ppm * 1000.0).round() as u32;
            encoder.set_pixel_dims(Some(png::PixelDimensions {
                xppu: per_metre,
                yppu: per_metre,
                unit: png::Unit::Meter,
            }));
        }
        if let Some(text) = metadata {
            encoder
                .add_itxt_chunk("deepscan".into(), text.into())
                .map_err(Error::export)?;
        }
        let mut writer = encoder.write_header().map_err(Error::export)?;
        writer
            .write_image_data(&image.pixels)
            .map_err(Error::export)?;
        writer.finish().map_err(Error::export)?;
    }
    Ok(output)
}

fn encode_tiff(image: &Rgba, metadata: &str) -> Result<Vec<u8>> {
    use tiff::encoder::{colortype::RGBA8, Compression, TiffEncoder};
    let mut buffer = Cursor::new(Vec::new());
    {
        let mut encoder = TiffEncoder::new(&mut buffer)
            .map_err(Error::export)?
            .with_compression(Compression::Lzw);
        let mut page = encoder
            .new_image::<RGBA8>(image.width as u32, image.height as u32)
            .map_err(Error::export)?;
        // Les chaînes TIFF sont ASCII : les autres caractères sont échappés en JSON (\uXXXX).
        let ascii = ascii_json(metadata);
        page.encoder()
            .write_tag(tiff::tags::Tag::ImageDescription, ascii.as_str())
            .map_err(Error::export)?;
        page.write_data(&image.pixels).map_err(Error::export)?;
    }
    Ok(buffer.into_inner())
}

pub(crate) fn ascii_json(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii() {
            result.push(c);
        } else {
            for unit in c.encode_utf16(&mut [0; 2]) {
                result.push_str(&format!("\\u{unit:04x}"));
            }
        }
    }
    result
}

fn encode_jpeg(image: &Rgba, metadata: &str) -> Result<Vec<u8>> {
    if image.width > u16::MAX as usize || image.height > u16::MAX as usize {
        return Err(Error::Export(
            "Image trop grande pour le format JPEG".into(),
        ));
    }
    // JPEG sans transparence : les cellules sans mesure sont blanches.
    let rgb: Vec<u8> = image
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| {
            if p[3] == 0 {
                [255, 255, 255]
            } else {
                [p[0], p[1], p[2]]
            }
        })
        .collect();
    let mut output = Vec::new();
    jpeg_encoder::Encoder::new(&mut output, 95)
        .encode(
            &rgb,
            image.width as u16,
            image.height as u16,
            jpeg_encoder::ColorType::Rgb,
        )
        .map_err(Error::export)?;
    // Segment commentaire (COM) juste après le marqueur de début d'image.
    let comment = metadata.as_bytes();
    let length = comment.len().min(65_533);
    let mut segment = vec![0xFF, 0xFE];
    segment.extend_from_slice(&((length + 2) as u16).to_be_bytes());
    segment.extend_from_slice(&comment[..length]);
    output.splice(2..2, segment);
    Ok(output)
}

pub fn export_image(
    scan: &CScan,
    settings: &ViewSettings,
    path: &Path,
    px_per_mm: f64,
) -> Result<()> {
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if !["png", "tif", "tiff", "jpg", "jpeg"].contains(&extension.as_str()) {
        return Err(Error::Export(format!(
            "Format d'image non pris en charge : .{extension}"
        )));
    }
    prepare_output(path, scan.source_path.as_deref())?;
    let image = render_image(scan, settings, px_per_mm, true)?;
    let metadata = Provenance::of(scan, settings).to_json();
    let bytes = match extension.as_str() {
        "png" => encode_png(&image, Some(&metadata), Some(px_per_mm))?,
        "tif" | "tiff" => encode_tiff(&image, &metadata)?,
        _ => encode_jpeg(&image, &metadata)?,
    };
    write_file(path, &bytes)
}
