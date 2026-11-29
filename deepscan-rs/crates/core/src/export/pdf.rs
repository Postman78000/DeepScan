//! Rapport PDF : en-tête, identification, paramètres, carte, vue 3D, statistiques,
//! validation, observations et annexe.

use super::image::{render_size, resample, Rgba};
use super::{prepare_output, raster3d, write_file, Provenance};
use crate::i18n::{number, optional};
use crate::model::CScan;
use crate::palette::{load_palette, Palette};
use crate::processing::colors::{
    color_range, colorize, display_grid, has_loss, hex_to_rgb, palette_index,
};
use crate::processing::isolines::isolines;
use crate::processing::statistics::{compute_statistics, Rect, Statistics};
use crate::profile::{Direction, Family, RangeMode};
use crate::reader::LoadResult;
use crate::settings::ViewSettings;
use crate::textio::normalize_key;
use crate::{Error, Result};
use pdf_writer::{Content, Filter, Name, Pdf, Rect as PdfRect, Ref, Str, TextStr};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const MM: f32 = 72.0 / 25.4;
const A4: (f32, f32) = (595.2756, 841.8898);
const MARGIN: f32 = 14.0 * MM;
const RASTER_DPI: f32 = 300.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Orientation {
    #[default]
    Landscape,
    Portrait,
}

/// Zone d'intérêt annotée sur la carte.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Annotation {
    pub rect: Rect,
    #[serde(default)]
    pub comment: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ReportInfo {
    pub title: String,
    pub report_number: String,
    pub operator: String,
    pub client: String,
    /// Ouvrage.
    pub structure: String,
    /// Repère.
    pub reference: String,
    pub logo: Option<PathBuf>,
    pub observations: String,
    pub annotations: Vec<Annotation>,
    pub orientation: Orientation,
    pub include_3d: bool,
    /// Graduation tous les N échantillons (Scan, Index) ou N couleurs (Z).
    pub div_x: Option<usize>,
    pub div_y: Option<usize>,
    pub div_z: Option<usize>,
}

impl Default for ReportInfo {
    fn default() -> Self {
        Self {
            title: "Rapport d'inspection C-scan".into(),
            report_number: String::new(),
            operator: String::new(),
            client: String::new(),
            structure: String::new(),
            reference: String::new(),
            logo: None,
            observations: String::new(),
            annotations: Vec::new(),
            orientation: Orientation::Landscape,
            include_3d: true,
            div_x: None,
            div_y: None,
            div_z: None,
        }
    }
}

// --- Texte --------------------------------------------------------------------------------

/// Les polices PDF standard ne couvrent que le jeu WinAnsi (cp1252).
fn encode(text: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '∞' => bytes.extend_from_slice(b"inf"),
            '≥' => bytes.extend_from_slice(b">="),
            '≤' => bytes.extend_from_slice(b"<="),
            '−' => bytes.push(b'-'),
            '€' => bytes.push(0x80),
            '…' => bytes.push(0x85),
            'Œ' => bytes.push(0x8C),
            '‘' => bytes.push(0x91),
            '’' => bytes.push(0x92),
            '“' => bytes.push(0x93),
            '”' => bytes.push(0x94),
            '•' => bytes.push(0x95),
            '–' => bytes.push(0x96),
            '—' => bytes.push(0x97),
            'œ' => bytes.push(0x9C),
            '\t' => bytes.push(b' '),
            ' '..='~' | '\u{A0}'..='\u{FF}' => bytes.push(c as u8),
            _ => bytes.push(b'?'),
        }
    }
    bytes
}

/// Largeurs Helvetica (millièmes) des caractères 32 à 126.
const WIDTHS: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

fn char_width(c: char) -> u16 {
    let plain = match c {
        'à' | 'â' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' => 'i',
        'ô' | 'ö' => 'o',
        'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'É' | 'È' | 'Ê' => 'E',
        'À' => 'A',
        '—' => return 1000,
        other => other,
    };
    WIDTHS
        .get((plain as usize).wrapping_sub(32))
        .copied()
        .unwrap_or(556)
}

fn text_width(text: &str, size: f32, bold: bool) -> f32 {
    let units: u32 = text.chars().map(|c| u32::from(char_width(c))).sum();
    units as f32 / 1000.0 * size * if bold { 1.07 } else { 1.0 }
}

/// Coupe aux espaces, et à l'intérieur des mots trop longs (empreintes, chemins).
fn wrap(text: &str, size: f32, width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if text_width(&candidate, size, false) <= width {
                line = candidate;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            for c in word.chars() {
                line.push(c);
                if line.chars().count() > 1 && text_width(&line, size, false) > width {
                    line.pop();
                    lines.push(std::mem::replace(&mut line, c.to_string()));
                }
            }
        }
        lines.push(line);
    }
    lines
}

fn draw_text(content: &mut Content, x: f32, y: f32, size: f32, bold: bool, text: &str) {
    content.begin_text();
    content.set_font(Name(if bold { b"F2" } else { b"F1" }), size);
    content.next_line(x, y);
    content.show(Str(&encode(text)));
    content.end_text();
}

fn gray(content: &mut Content, level: f32) {
    content.set_fill_rgb(level, level, level);
    content.set_stroke_rgb(level, level, level);
}

fn fill_color(content: &mut Content, [r, g, b]: [u8; 3]) {
    content.set_fill_rgb(
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
    );
}

fn line(content: &mut Content, from: (f32, f32), to: (f32, f32)) {
    content.move_to(from.0, from.1);
    content.line_to(to.0, to.1);
    content.stroke();
}

// --- Mise en page -------------------------------------------------------------------------

struct Picture {
    name: String,
    width: u32,
    height: u32,
    rgb: Vec<u8>,
    alpha: Option<Vec<u8>>,
}

struct Page {
    content: Content,
    pictures: Vec<usize>,
}

struct Layout {
    size: (f32, f32),
    pages: Vec<Page>,
    pictures: Vec<Picture>,
    /// Position verticale courante (le bas de ce qui a été écrit).
    y: f32,
}

impl Layout {
    fn new(size: (f32, f32)) -> Layout {
        let mut layout = Layout {
            size,
            pages: Vec::new(),
            pictures: Vec::new(),
            y: 0.0,
        };
        layout.new_page();
        layout
    }

    fn new_page(&mut self) {
        self.pages.push(Page {
            content: Content::new(),
            pictures: Vec::new(),
        });
        self.y = self.size.1 - MARGIN;
    }

    fn width(&self) -> f32 {
        self.size.0 - 2.0 * MARGIN
    }

    fn content(&mut self) -> &mut Content {
        &mut self.pages.last_mut().expect("au moins une page").content
    }

    fn reserve(&mut self, height: f32) {
        if self.y - height < MARGIN && self.y < self.size.1 - MARGIN {
            self.new_page();
        }
    }

    fn picture(&mut self, image: &Rgba, x: f32, y: f32, width: f32, height: f32) {
        let rgb = image
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect();
        let transparent = image.pixels.as_chunks::<4>().0.iter().any(|p| p[3] != 255);
        let alpha = transparent.then(|| {
            image
                .pixels
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| p[3])
                .collect()
        });
        let name = format!("I{}", self.pictures.len());
        self.pictures.push(Picture {
            name: name.clone(),
            width: image.width as u32,
            height: image.height as u32,
            rgb,
            alpha,
        });
        let index = self.pictures.len() - 1;
        let page = self.pages.last_mut().expect("au moins une page");
        page.pictures.push(index);
        page.content.save_state();
        page.content.transform([width, 0.0, 0.0, height, x, y]);
        page.content.x_object(Name(name.as_bytes()));
        page.content.restore_state();
    }

    fn title(&mut self, text: &str) {
        let width = self.width();
        for part in wrap(text, 16.0, width / 1.07) {
            self.reserve(22.0);
            self.y -= 20.0;
            let x = MARGIN + (width - text_width(&part, 16.0, true)) / 2.0;
            let y = self.y;
            let content = self.content();
            gray(content, 0.0);
            draw_text(content, x, y, 16.0, true, &part);
        }
        self.y -= 8.0;
    }

    /// Titre de section, gardé avec au moins `keep` points de ce qui suit.
    fn heading(&mut self, text: &str, keep: f32) {
        self.reserve(24.0 + keep);
        self.y -= 19.0;
        let y = self.y;
        let content = self.content();
        gray(content, 0.0);
        draw_text(content, MARGIN, y, 11.5, true, text);
        self.y -= 6.0;
    }

    fn paragraph(&mut self, text: &str, size: f32) {
        let width = self.width();
        for part in wrap(text, size, width) {
            self.reserve(size * 1.35);
            self.y -= size * 1.35;
            let y = self.y + 2.0;
            let content = self.content();
            gray(content, 0.0);
            draw_text(content, MARGIN, y, size, false, &part);
        }
    }

    fn table_row(&mut self, cells: &[Vec<String>], widths: &[f32], shaded: bool) {
        const SIZE: f32 = 7.5;
        const LEADING: f32 = 9.5;
        let lines = cells.iter().map(Vec::len).max().unwrap_or(1);
        let height = lines as f32 * LEADING + 5.0;
        let top = self.y;
        let total: f32 = widths.iter().sum();
        let content = self.content();
        if shaded {
            gray(content, 0.91);
            content.rect(MARGIN, top - height, total, height);
            content.fill_nonzero();
        }
        content.set_line_width(0.4);
        let mut x = MARGIN;
        for (cell, &width) in cells.iter().zip(widths) {
            gray(content, 0.78);
            content.rect(x, top - height, width, height);
            content.stroke();
            gray(content, 0.0);
            for (k, text) in cell.iter().enumerate() {
                draw_text(
                    content,
                    x + 4.0,
                    top - 9.0 - k as f32 * LEADING,
                    SIZE,
                    false,
                    text,
                );
            }
            x += width;
        }
        self.y -= height;
    }

    /// Tableau ; `header` est répété en haut de chaque page.
    fn table(&mut self, header: Option<&[&str]>, rows: &[Vec<String>], fractions: &[f32]) {
        let widths: Vec<f32> = fractions.iter().map(|f| f * self.width()).collect();
        let wrapped = |row: &[String]| -> Vec<Vec<String>> {
            row.iter()
                .zip(&widths)
                .map(|(c, w)| wrap(c, 7.5, w - 8.0))
                .collect()
        };
        let head: Option<Vec<Vec<String>>> =
            header.map(|h| wrapped(&h.iter().map(|s| s.to_string()).collect::<Vec<_>>()));
        let mut head_pending = head.is_some();
        // Une cellule plus haute que la page est découpée en plusieurs lignes de tableau.
        let capacity = (((self.size.1 - 2.0 * MARGIN) / 9.5) as usize)
            .saturating_sub(6)
            .max(1);
        for row in rows {
            let cells = wrapped(row);
            let lines = cells.iter().map(Vec::len).max().unwrap_or(1);
            for start in (0..lines).step_by(capacity) {
                let part: Vec<Vec<String>> = cells
                    .iter()
                    .map(|c| c.iter().skip(start).take(capacity).cloned().collect())
                    .collect();
                let height = part.iter().map(Vec::len).max().unwrap_or(1) as f32 * 9.5 + 5.0;
                let needed = height + if head_pending { 15.0 } else { 0.0 };
                if self.y - needed < MARGIN {
                    self.new_page();
                    head_pending = head.is_some();
                }
                if head_pending {
                    self.table_row(head.as_ref().expect("en-tête"), &widths, true);
                    head_pending = false;
                }
                self.table_row(&part, &widths, false);
            }
        }
    }

    fn pairs(&mut self, pairs: &[(&str, String)]) {
        let rows: Vec<Vec<String>> = pairs
            .iter()
            .map(|(k, v)| vec![k.to_string(), v.clone()])
            .collect();
        self.table(None, &rows, &[0.25, 0.75]);
    }

    fn finish(self, info: &ReportInfo, subject: &str, keywords: &str, footer: &str) -> Vec<u8> {
        let mut pdf = Pdf::new();
        let mut next = 1;
        let mut allocate = move || {
            next += 1;
            Ref::new(next - 1)
        };
        let (catalog, tree, regular, bold, document) =
            (allocate(), allocate(), allocate(), allocate(), allocate());
        pdf.catalog(catalog).pages(tree);
        for (id, name) in [(regular, &b"Helvetica"[..]), (bold, &b"Helvetica-Bold"[..])] {
            pdf.type1_font(id)
                .base_font(Name(name))
                .encoding_predefined(Name(b"WinAnsiEncoding"));
        }
        let mut picture_refs = Vec::with_capacity(self.pictures.len());
        for picture in &self.pictures {
            let id = allocate();
            let mask = picture.alpha.as_ref().map(|alpha| {
                let mask = allocate();
                let data = miniz_oxide::deflate::compress_to_vec_zlib(alpha, 6);
                let mut image = pdf.image_xobject(mask, &data);
                image.filter(Filter::FlateDecode);
                image
                    .width(picture.width as i32)
                    .height(picture.height as i32);
                image.color_space().device_gray();
                image.bits_per_component(8);
                mask
            });
            let data = miniz_oxide::deflate::compress_to_vec_zlib(&picture.rgb, 6);
            let mut image = pdf.image_xobject(id, &data);
            image.filter(Filter::FlateDecode);
            image
                .width(picture.width as i32)
                .height(picture.height as i32);
            image.color_space().device_rgb();
            image.bits_per_component(8);
            if let Some(mask) = mask {
                image.s_mask(mask);
            }
            picture_refs.push(id);
        }

        let count = self.pages.len();
        let mut page_refs = Vec::with_capacity(count);
        for (number, mut page) in self.pages.into_iter().enumerate() {
            let (id, stream) = (allocate(), allocate());
            page_refs.push(id);
            gray(&mut page.content, 0.0);
            draw_text(&mut page.content, MARGIN, 7.0 * MM, 7.0, false, footer);
            let label = format!("Page {} / {count}", number + 1);
            let x = self.size.0 - MARGIN - text_width(&label, 7.0, false);
            draw_text(&mut page.content, x, 7.0 * MM, 7.0, false, &label);
            let data = miniz_oxide::deflate::compress_to_vec_zlib(&page.content.finish(), 6);
            pdf.stream(stream, &data).filter(Filter::FlateDecode);

            let mut writer = pdf.page(id);
            writer.parent(tree).contents(stream);
            writer.media_box(PdfRect::new(0.0, 0.0, self.size.0, self.size.1));
            let mut resources = writer.resources();
            resources
                .fonts()
                .pair(Name(b"F1"), regular)
                .pair(Name(b"F2"), bold);
            if !page.pictures.is_empty() {
                let mut objects = resources.x_objects();
                for &index in &page.pictures {
                    objects.pair(
                        Name(self.pictures[index].name.as_bytes()),
                        picture_refs[index],
                    );
                }
            }
        }
        pdf.pages(tree)
            .kids(page_refs.iter().copied())
            .count(count as i32);
        let author = if info.operator.is_empty() {
            "DeepScan"
        } else {
            &info.operator
        };
        pdf.document_info(document)
            .title(TextStr(&info.title))
            .author(TextStr(author))
            .subject(TextStr(subject))
            .keywords(TextStr(keywords))
            .producer(TextStr("DeepScan"));
        pdf.finish()
    }
}

// --- Graduations --------------------------------------------------------------------------

fn nice_ticks(low: f64, high: f64, target: usize) -> Vec<f64> {
    if high.partial_cmp(&low) != Some(std::cmp::Ordering::Greater) {
        return vec![low];
    }
    let raw = (high - low) / target.max(1) as f64;
    let magnitude = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0]
        .into_iter()
        .map(|m| m * magnitude)
        .find(|&s| s >= raw)
        .unwrap_or(10.0 * magnitude);
    let first = (low / step - 1e-9).ceil() * step;
    let count = ((high - first) / step + 1e-9) as usize + 1;
    (0..count).map(|k| first + k as f64 * step).collect()
}

/// Plus grande longueur de la forme 1, 2 ou 5 × 10ⁿ qui ne dépasse pas `target`.
fn round_length(target: f64) -> f64 {
    let magnitude = 10f64.powf(target.log10().floor());
    [5.0, 2.0, 1.0]
        .into_iter()
        .map(|m| m * magnitude)
        .find(|&v| v <= target)
        .unwrap_or(magnitude)
}

fn tick_text(value: f64) -> String {
    let rounded = (value * 1e4).round() / 1e4;
    format!("{}", rounded + 0.0).replace('.', ",")
}

fn axis_ticks(positions: &[f64], every: Option<usize>, low: f64, high: f64) -> Vec<f64> {
    match every.filter(|&n| n > 0) {
        Some(n) => {
            let mut ticks: Vec<f64> = positions.iter().step_by(n).copied().collect();
            if ticks.last() != positions.last() {
                ticks.extend(positions.last());
            }
            ticks
        }
        None => nice_ticks(low, high, 10),
    }
}

// --- Carte --------------------------------------------------------------------------------

fn draw_map(
    layout: &mut Layout,
    scan: &CScan,
    settings: &ViewSettings,
    info: &ReportInfo,
    palette: &Palette,
) -> Result<()> {
    const LEFT: f32 = 42.0;
    const BOTTOM: f32 = 46.0;
    const LEGEND: f32 = 86.0;
    let cropped = settings
        .crop_to_measured
        .then(|| scan.cropped_to_measured());
    let shown = cropped.as_ref().unwrap_or(scan);
    let area_w = layout.width();
    let area_h = layout.y - MARGIN - 6.0;
    let origin = (MARGIN, layout.y - area_h);
    let [scan_min, scan_max, index_min, index_max] = shown.extent();
    let (span_x, span_y) = ((scan_max - scan_min) as f32, (index_max - index_min) as f32);
    let (room_x, room_y) = (area_w - LEFT - LEGEND, area_h - BOTTOM - 8.0);
    let scale = (room_x / span_x).min(room_y / span_y); // points par mm
    let (map_w, map_h) = (span_x * scale, span_y * scale);
    let x0 = origin.0 + LEFT + (room_x - map_w) / 2.0;
    let y0 = origin.1 + BOTTOM + (room_y - map_h) / 2.0;
    let px = |v: f64| x0 + ((v - scan_min) as f32) * scale;
    let py = |v: f64| y0 + ((v - index_min) as f32) * scale;

    // Au moins 300 dpi, et au moins un pixel par échantillon.
    let (rows, cols) = shown.shape();
    let dpi_width = ((map_w / 72.0 * RASTER_DPI).ceil() as usize).max(cols);
    let dpi_height = ((map_h / 72.0 * RASTER_DPI).ceil() as usize).max(rows);
    if (dpi_width as u64) * (dpi_height as u64) > super::image::MAX_PIXELS {
        let (w, h) = render_size(shown, 1.0);
        return Err(Error::Export(format!(
            "Carte trop grande pour le rapport ({w} × {h} mm)"
        )));
    }
    let rgba = colorize(shown, scan, settings, palette);
    let raster = resample(&rgba, rows, cols, dpi_width, dpi_height);
    layout.picture(&raster, x0, y0, map_w, map_h);

    let grid = display_grid(shown, settings);
    let lines = if settings.isolines.enabled {
        isolines(shown, settings, &grid.values)
    } else {
        Vec::new()
    };
    let content = layout.content();
    content.save_state();
    content.rect(x0, y0, map_w, map_h);
    content.clip_nonzero();
    content.end_path();
    gray(content, 0.0);
    content.set_line_width(0.4);
    for isoline in &lines {
        for path in &isoline.paths {
            content.move_to(px(path[0][0]), py(path[0][1]));
            for p in &path[1..] {
                content.line_to(px(p[0]), py(p[1]));
            }
            content.stroke();
        }
    }
    for isoline in &lines {
        if let Some(longest) = isoline.paths.iter().max_by_key(|p| p.len()) {
            let [x, y] = longest[longest.len() / 2];
            let label = tick_text((isoline.level * 100.0).round() / 100.0);
            gray(content, 1.0);
            content.rect(
                px(x) - 1.0,
                py(y) - 1.0,
                text_width(&label, 5.5, false) + 2.0,
                6.5,
            );
            content.fill_nonzero();
            gray(content, 0.0);
            draw_text(content, px(x), py(y), 5.5, false, &label);
        }
    }
    for (position, annotation) in info.annotations.iter().enumerate() {
        let r = annotation.rect;
        gray(content, 0.0);
        content.set_line_width(1.2);
        content.set_dash_pattern([4.0, 2.0], 0.0);
        content.rect(
            px(r.scan_min),
            py(r.index_min),
            px(r.scan_max) - px(r.scan_min),
            py(r.index_max) - py(r.index_min),
        );
        content.stroke();
        content.set_dash_pattern([], 0.0);
        let label = (position + 1).to_string();
        gray(content, 1.0);
        content.rect(px(r.scan_min), py(r.index_max) - 10.0, 10.0, 10.0);
        content.fill_nonzero();
        gray(content, 0.0);
        draw_text(
            content,
            px(r.scan_min) + 2.5,
            py(r.index_max) - 7.5,
            7.0,
            true,
            &label,
        );
    }
    content.restore_state();

    // Axes
    gray(content, 0.0);
    content.set_line_width(0.6);
    content.rect(x0, y0, map_w, map_h);
    content.stroke();
    let mut last = f32::NEG_INFINITY;
    for value in axis_ticks(&shown.scan, info.div_x, scan_min, scan_max) {
        let at = px(value);
        line(content, (at, y0), (at, y0 - 3.0));
        if at - last >= 9.0 {
            let text = tick_text(value);
            content.save_state();
            content.transform([0.0, 1.0, -1.0, 0.0, at + 2.5, y0 - 5.0]);
            draw_text(
                content,
                -text_width(&text, 7.0, false),
                0.0,
                7.0,
                false,
                &text,
            );
            content.restore_state();
            last = at;
        }
    }
    last = f32::NEG_INFINITY;
    for value in axis_ticks(&shown.index, info.div_y, index_min, index_max) {
        let at = py(value);
        line(content, (x0, at), (x0 - 3.0, at));
        if at - last >= 8.0 {
            let text = tick_text(value);
            draw_text(
                content,
                x0 - 5.0 - text_width(&text, 7.0, false),
                at - 2.5,
                7.0,
                false,
                &text,
            );
            last = at;
        }
    }
    draw_text(
        content,
        x0 + map_w / 2.0 - 28.0,
        y0 - 36.0,
        8.0,
        false,
        "Axe Scan (mm)",
    );
    content.save_state();
    content.transform([0.0, 1.0, -1.0, 0.0, x0 - 34.0, y0 + map_h / 2.0 - 30.0]);
    draw_text(content, 0.0, 0.0, 8.0, false, "Axe Index (mm)");
    content.restore_state();

    // Échelle graphique
    let length = round_length((scan_max - scan_min) / 4.0);
    let bar_y = y0 - 36.0;
    let end = x0 + length as f32 * scale;
    content.set_line_width(2.0);
    line(content, (x0, bar_y + 3.0), (end, bar_y + 3.0));
    content.set_line_width(0.6);
    line(content, (x0, bar_y), (x0, bar_y + 6.0));
    line(content, (end, bar_y), (end, bar_y + 6.0));
    draw_text(
        content,
        x0,
        bar_y - 8.0,
        7.0,
        false,
        &format!("{} mm", tick_text(length)),
    );

    // Légende : même plage que la carte (celle de la grille entière).
    let (low, high) = color_range(scan, settings);
    let full = display_grid(scan, settings);
    let mut entries: Vec<(String, String)> = settings
        .thresholds
        .iter()
        .map(|t| {
            let sign = if t.direction == Direction::Below {
                "<"
            } else {
                ">"
            };
            (
                t.color.clone(),
                format!("{sign} {} {}", number(t.value, 2), scan.unit),
            )
        })
        .collect();
    if let Some(color) = &settings.nodata_color {
        entries.push((color.clone(), "sans mesure".into()));
    }
    let x = x0 + map_w + 14.0;
    let total = map_h.max(120.0).min(origin.1 + area_h - y0 - 12.0);
    let room = 11.0 * entries.len() as f32;
    let bar = (total - room - 4.0).max(60.0);
    let bottom = y0 + room + 2.0;
    let step = bar / 256.0;
    for (i, &color) in palette.iter().enumerate() {
        fill_color(content, color);
        content.rect(x, bottom + i as f32 * step, 14.0, step + 0.3);
        content.fill_nonzero();
    }
    gray(content, 0.0);
    content.rect(x, bottom, 14.0, bar);
    content.stroke();
    let ticks: Vec<f64> = match info.div_z.filter(|&n| n > 0) {
        Some(n) => {
            let mut positions: Vec<usize> = (0..256).step_by(n).collect();
            if positions.last() != Some(&255) {
                positions.push(255);
            }
            positions
                .into_iter()
                .map(|i| low + (high - low) * i as f64 / 255.0)
                .collect()
        }
        None => (0..7)
            .map(|i| low + (high - low) * f64::from(i) / 6.0)
            .collect(),
    };
    last = f32::NEG_INFINITY;
    for value in ticks {
        let at = bottom + ((value - low) / (high - low)) as f32 * bar;
        line(content, (x + 14.0, at), (x + 17.0, at));
        if at - last >= 8.0 {
            draw_text(content, x + 19.0, at - 2.5, 7.0, false, &number(value, 2));
            last = at;
        }
    }
    draw_text(
        content,
        x,
        bottom + bar + 5.0,
        7.0,
        true,
        &format!("{} ({})", full.label, full.unit),
    );
    for (position, (color, text)) in entries.iter().enumerate() {
        let at = y0 - 8.0 + 11.0 * (entries.len() - position) as f32;
        fill_color(content, hex_to_rgb(color));
        content.rect(x, at, 8.0, 8.0);
        content.fill_nonzero_and_stroke();
        gray(content, 0.0);
        draw_text(content, x + 12.0, at + 1.5, 7.0, false, text);
    }
    layout.y = origin.1;
    Ok(())
}

fn draw_histogram(
    layout: &mut Layout,
    scan: &CScan,
    settings: &ViewSettings,
    stats: &Statistics,
    palette: &Palette,
) {
    if stats.histogram_counts.is_empty() {
        return;
    }
    const HEIGHT: f32 = 130.0;
    layout.reserve(HEIGHT + 8.0);
    layout.y -= HEIGHT + 8.0;
    let (left, bottom) = (MARGIN + 36.0, layout.y + 24.0);
    let (width, height) = (layout.width() - 46.0, HEIGHT - 32.0);
    let edges = &stats.histogram_edges;
    let (low, high) = (edges[0], edges[edges.len() - 1]);
    let peak = stats
        .histogram_counts
        .iter()
        .copied()
        .max()
        .unwrap_or(1)
        .max(1);
    let loss = display_grid(scan, settings).is_loss;
    let range = color_range(scan, settings);
    let at = |v: f64| left + ((v - low) / (high - low)) as f32 * width;
    let content = layout.content();
    content.set_line_width(0.3);
    for (i, &count) in stats.histogram_counts.iter().enumerate() {
        let center = (edges[i] + edges[i + 1]) / 2.0;
        let color = if loss {
            [120, 120, 120]
        } else {
            palette[palette_index(center, range.0, range.1)]
        };
        content.set_stroke_rgb(0.5, 0.5, 0.5);
        fill_color(content, color);
        let bar = count as f32 / peak as f32 * height;
        content.rect(at(edges[i]), bottom, at(edges[i + 1]) - at(edges[i]), bar);
        content.fill_nonzero_and_stroke();
    }
    gray(content, 0.0);
    content.set_line_width(0.6);
    line(content, (left, bottom), (left + width, bottom));
    line(content, (left, bottom), (left, bottom + height));
    for value in nice_ticks(low, high, 8) {
        let x = at(value);
        let text = tick_text(value);
        line(content, (x, bottom), (x, bottom - 3.0));
        draw_text(
            content,
            x - text_width(&text, 7.0, false) / 2.0,
            bottom - 11.0,
            7.0,
            false,
            &text,
        );
    }
    let top = peak.to_string();
    draw_text(
        content,
        left - 4.0 - text_width(&top, 7.0, false),
        bottom + height - 3.0,
        7.0,
        false,
        &top,
    );
    draw_text(content, left - 9.0, bottom - 2.0, 7.0, false, "0");
    let label = format!("Valeur mesurée ({})", stats.unit);
    draw_text(
        content,
        left + width / 2.0 - 35.0,
        bottom - 22.0,
        7.0,
        false,
        &label,
    );
    draw_text(
        content,
        left + 4.0,
        bottom + height + 1.0,
        7.0,
        false,
        "Nombre de cellules",
    );
}

// --- Contenu ------------------------------------------------------------------------------

fn parameter_rows(scan: &CScan, settings: &ViewSettings) -> Vec<(&'static str, String)> {
    let (low, high) = color_range(scan, settings);
    let grid = display_grid(scan, settings);
    let mode = match settings.color_range {
        _ if grid.is_loss => "automatique",
        RangeMode::Auto => "automatique",
        RangeMode::Header => "en-tête",
        RangeMode::Manual => "manuelle",
    };
    let thresholds: Vec<String> = settings
        .thresholds
        .iter()
        .map(|t| {
            let side = if t.direction == Direction::Below {
                "sous"
            } else {
                "au-dessus de"
            };
            format!("{side} {} {} ({})", number(t.value, 2), scan.unit, t.color)
        })
        .collect();
    let mut rows = vec![
        (
            "Grandeur affichée",
            format!("{} ({})", grid.label, grid.unit),
        ),
        ("Palette", settings.palette.clone()),
        (
            "Plage de couleurs",
            format!(
                "{mode} : {} à {} {}",
                number(low, 2),
                number(high, 2),
                grid.unit
            ),
        ),
        (
            "Seuils d'alerte",
            if thresholds.is_empty() {
                "aucun".into()
            } else {
                thresholds.join("\n")
            },
        ),
    ];
    if scan.profile.family == Family::Ultrasound {
        if let Some(value) = settings.nominal_thickness {
            rows.push(("Épaisseur nominale", format!("{} mm", number(value, 2))));
        }
        if let Some(value) = settings.sound_velocity {
            rows.push(("Vitesse du son", format!("{} m/s", number(value, 0))));
        }
    }
    let lines = match &settings.isolines.values {
        _ if !settings.isolines.enabled => "désactivées".to_string(),
        Some(values) if !values.is_empty() => values
            .iter()
            .map(|&v| tick_text(v))
            .collect::<Vec<_>>()
            .join(" ; "),
        _ => format!("{} niveaux", settings.isolines.count),
    };
    rows.push(("Isolignes", lines));
    let crop = if settings.crop_to_measured {
        "oui"
    } else {
        "non"
    };
    rows.push(("Recadrage sur la zone mesurée", crop.into()));
    rows
}

fn statistics_rows(stats: &Statistics) -> Vec<(String, String)> {
    let unit = &stats.unit;
    let two = |a: Option<f64>, b: Option<f64>| format!("{} / {}", optional(a, 2), optional(b, 2));
    let mut rows: Vec<(String, String)> = vec![
        (
            "Cellules mesurées / sans mesure".into(),
            format!("{} / {}", stats.measured, stats.missing),
        ),
        (
            "Surface mesurée".into(),
            format!("{} mm²", number(stats.measured_area_mm2, 0)),
        ),
        (
            "Minimum / maximum".into(),
            format!("{} {unit}", two(stats.minimum, stats.maximum)),
        ),
        (
            "Moyenne / médiane".into(),
            format!("{} {unit}", two(stats.mean, stats.median)),
        ),
        (
            "Écart-type".into(),
            format!("{} {unit}", optional(stats.std, 2)),
        ),
    ];
    if let Some(count) = stats.saturated_count {
        let percent = optional(stats.saturated_percent, 1);
        rows.push(("Saturées".into(), format!("{count} ({percent} %)")));
    }
    if stats.loss_mean_percent.is_some() {
        rows.push((
            "Perte d'épaisseur moyenne / maximale".into(),
            format!(
                "{} % / {} %",
                optional(stats.loss_mean_percent, 1),
                optional(stats.loss_max_percent, 1)
            ),
        ));
    }
    for t in &stats.thresholds {
        let side = if t.direction == Direction::Below {
            "sous"
        } else {
            "au-dessus de"
        };
        rows.push((
            format!("Seuil {} {unit} (alerte {side})", number(t.value, 2)),
            format!(
                "sous : {} % ; au-dessus : {} % ; surface en alerte : {} mm²",
                number(t.below_percent, 1),
                number(t.above_percent, 1),
                number(t.alert_area_mm2, 0)
            ),
        ));
    }
    rows
}

fn load_logo(path: &Path) -> Result<Rgba> {
    let unreadable = || Error::Export(format!("Logo illisible : {}", path.display()));
    let mut reader = image::ImageReader::open(path)
        .and_then(|r| r.with_guessed_format())
        .map_err(|_| unreadable())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8000);
    limits.max_image_height = Some(8000);
    reader.limits(limits);
    let logo = reader.decode().map_err(|_| unreadable())?.to_rgba8();
    Ok(Rgba {
        width: logo.width() as usize,
        height: logo.height() as usize,
        pixels: logo.into_raw(),
    })
}

pub fn build_pdf(
    result: &LoadResult,
    settings: &ViewSettings,
    info: &ReportInfo,
) -> Result<Vec<u8>> {
    let Some(scan) = &result.scan else {
        return Err(Error::Export(
            "Pas de rapport pour un fichier refusé".into(),
        ));
    };
    settings.validate()?;
    let palette = load_palette(&settings.palette)?;
    let provenance = Provenance::of(scan, settings);
    let size = match info.orientation {
        Orientation::Landscape => (A4.1, A4.0),
        Orientation::Portrait => A4,
    };
    let mut layout = Layout::new(size);
    let dash = |s: &str| {
        if s.is_empty() {
            "—".to_string()
        } else {
            s.to_string()
        }
    };

    if let Some(path) = &info.logo {
        let logo = load_logo(path)?;
        let scale = (45.0 * MM / logo.width as f32).min(18.0 * MM / logo.height as f32);
        let (w, h) = (logo.width as f32 * scale, logo.height as f32 * scale);
        layout.y -= h;
        let y = layout.y;
        layout.picture(&logo, MARGIN, y, w, h);
    }
    layout.title(&info.title);
    layout.pairs(&[
        ("N° de rapport", dash(&info.report_number)),
        (
            "Date d'édition",
            chrono::Local::now().format("%d/%m/%Y %H:%M").to_string(),
        ),
        ("Opérateur", dash(&info.operator)),
        ("Client", dash(&info.client)),
        ("Ouvrage", dash(&info.structure)),
        ("Repère", dash(&info.reference)),
    ]);
    let metadata = |key: &str| {
        let wanted = normalize_key(key);
        scan.metadata
            .iter()
            .find(|(k, _)| normalize_key(k) == wanted)
            .map_or("—".to_string(), |(_, v)| v.clone())
    };
    let gate: Vec<String> = scan
        .metadata
        .iter()
        .filter(|(k, _)| normalize_key(k).starts_with("gate"))
        .map(|(k, v)| format!("{k} = {v}"))
        .collect();
    let (rows, cols) = scan.shape();
    layout.heading("Identification", 90.0);
    layout.pairs(&[
        ("Fichier source", scan.source_name()),
        ("Empreinte SHA-256", scan.source_sha256.clone()),
        (
            "Profil",
            format!("{} ({})", scan.profile.label, scan.profile.id),
        ),
        ("Date d'inspection", metadata("Inspection Date")),
        ("Groupe", metadata("Group")),
        ("Loi focale", metadata("Focal Law")),
        ("Porte", dash(&gate.join(" ; "))),
        (
            "Grille",
            format!(
                "{rows} lignes (Index) × {cols} colonnes (Scan) ; pas {} × {} mm",
                number(scan.scan_step, 4),
                number(scan.index_step, 4)
            ),
        ),
    ]);
    layout.heading("Paramètres", 90.0);
    layout.pairs(&parameter_rows(scan, settings));
    if settings.display_loss && has_loss(scan, settings) {
        layout.paragraph(
            "Les couleurs montrent la perte d'épaisseur ; les seuils portent sur l'épaisseur mesurée.",
            7.5,
        );
    }

    layout.new_page();
    layout.heading("Carte C-scan", 0.0);
    draw_map(&mut layout, scan, settings, info, &palette)?;

    if info.include_3d {
        layout.new_page();
        layout.heading("Vue 3D (isométrique)", 0.0);
        match raster3d::render_isometric(scan, settings, 2000, 1300) {
            Ok(view) => {
                let width = layout
                    .width()
                    .min((layout.y - MARGIN - 24.0) * 2000.0 / 1300.0);
                let height = width * 1300.0 / 2000.0;
                layout.y -= height;
                let y = layout.y;
                layout.picture(&view, MARGIN, y, width, height);
                let direction = if settings.z_inverted {
                    "vers le bas"
                } else {
                    "vers le haut"
                };
                layout.paragraph(
                    &format!(
                        "Valeurs {direction} ; exagération verticale × {}. Scan vers la droite, Index vers le fond.",
                        number(settings.z_exaggeration, 1)
                    ),
                    7.5,
                );
            }
            Err(error) => layout.paragraph(&error.to_string(), 8.5),
        }
    }

    layout.new_page();
    let stats = compute_statistics(scan, settings, None);
    layout.heading("Statistiques (carte entière)", 90.0);
    let rows: Vec<Vec<String>> = statistics_rows(&stats)
        .into_iter()
        .map(|(k, v)| vec![k, v])
        .collect();
    layout.table(None, &rows, &[0.25, 0.75]);
    draw_histogram(&mut layout, scan, settings, &stats, &palette);

    layout.heading("Validation du fichier", 40.0);
    if result.report.issues.is_empty() {
        layout.paragraph("Aucune anomalie.", 8.5);
    } else {
        let rows: Vec<Vec<String>> = result
            .report
            .issues
            .iter()
            .map(|i| vec![i.code.to_string(), i.level.label(), i.message.clone()])
            .collect();
        layout.table(
            Some(&["Code", "Niveau", "Message"]),
            &rows,
            &[0.07, 0.13, 0.80],
        );
    }

    layout.heading("Observations", 20.0);
    layout.paragraph(&dash(&info.observations), 8.5);
    if !info.annotations.is_empty() {
        let rows: Vec<Vec<String>> = info
            .annotations
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let r = a.rect;
                let local = compute_statistics(scan, settings, Some(r));
                vec![
                    (i + 1).to_string(),
                    format!("{} à {}", number(r.scan_min, 1), number(r.scan_max, 1)),
                    format!("{} à {}", number(r.index_min, 1), number(r.index_max, 1)),
                    format!(
                        "{} / {} / {}",
                        optional(local.minimum, 2),
                        optional(local.mean, 2),
                        optional(local.maximum, 2)
                    ),
                    a.comment.clone(),
                ]
            })
            .collect();
        layout.y -= 4.0;
        let values = format!("Min / moy. / max ({})", scan.unit);
        let header = [
            "Zone",
            "Scan (mm)",
            "Index (mm)",
            values.as_str(),
            "Commentaire",
        ];
        layout.table(Some(&header), &rows, &[0.06, 0.15, 0.15, 0.22, 0.42]);
    }

    layout.heading("Annexe — métadonnées complètes de l'en-tête", 40.0);
    let rows: Vec<Vec<String>> = result
        .metadata
        .iter()
        .map(|(k, v)| vec![k.clone(), v.clone()])
        .collect();
    layout.table(Some(&["Clé", "Valeur"]), &rows, &[0.30, 0.70]);

    let footer = format!(
        "DeepScan {} · {} · SHA-256 {}…",
        crate::VERSION,
        scan.source_name(),
        scan.source_sha256.get(..16).unwrap_or_default()
    );
    let subject = format!("{} ({})", scan.source_name(), scan.profile.id);
    Ok(layout.finish(info, &subject, &provenance.to_json(), &footer))
}

pub fn export_pdf(
    result: &LoadResult,
    settings: &ViewSettings,
    path: &Path,
    info: &ReportInfo,
) -> Result<()> {
    prepare_output(path, Some(&result.path))?;
    write_file(path, &build_pdf(result, settings, info)?)
}
