//! Couleurs : une seule plage pour la carte, la légende et les exports.

use crate::i18n::t;
use crate::model::{finite_range, CScan};
use crate::palette::{Palette, Rgb};
use crate::profile::{Direction, RangeMode, Threshold};
use crate::settings::ViewSettings;
use crate::textio::Header;
use crate::validation::resolve_range;
use std::borrow::Cow;

/// Grandeur affichée par les couleurs : la mesure, ou la perte d'épaisseur.
pub struct DisplayGrid<'a> {
    pub values: Cow<'a, [f64]>,
    pub unit: String,
    pub label: String,
    pub is_loss: bool,
}

pub fn quantity_label(quantity: &str) -> String {
    t(&format!("quantity.{quantity}"), &[])
}

pub fn has_loss(scan: &CScan, settings: &ViewSettings) -> bool {
    scan.quantity == "thickness" && settings.nominal_thickness.is_some()
}

/// (nominale − mesurée) / nominale, en %.
pub fn thickness_loss(value: f64, nominal: f64) -> f64 {
    (nominal - value) / nominal * 100.0
}

pub fn display_grid<'a>(scan: &'a CScan, settings: &ViewSettings) -> DisplayGrid<'a> {
    match settings.nominal_thickness {
        Some(nominal) if settings.display_loss && has_loss(scan, settings) => DisplayGrid {
            values: Cow::Owned(
                scan.values
                    .iter()
                    .map(|&v| thickness_loss(v, nominal))
                    .collect(),
            ),
            unit: "%".into(),
            label: t("quantity.loss", &[]),
            is_loss: true,
        },
        _ => DisplayGrid {
            values: Cow::Borrowed(&scan.values),
            unit: scan.unit.clone(),
            label: quantity_label(&scan.quantity),
            is_loss: false,
        },
    }
}

/// En mode perte, « en-tête » et « manuelle » (exprimés en mm) retombent sur automatique.
pub fn color_range(scan: &CScan, settings: &ViewSettings) -> (f64, f64) {
    let grid = display_grid(scan, settings);
    let auto = finite_range(&grid.values).unwrap_or((0.0, 1.0));
    let (mut low, mut high) = (None, None);
    if !grid.is_loss {
        match settings.color_range {
            RangeMode::Header => {
                let header = Header::from_entries(&scan.metadata);
                (low, high) = resolve_range(scan.profile.header_range.as_ref(), &header);
            }
            RangeMode::Manual => (low, high) = (settings.vmin, settings.vmax),
            RangeMode::Auto => {}
        }
    }
    let low = low.unwrap_or(auto.0);
    let mut high = high.unwrap_or(auto.1);
    if high <= low {
        high = low + 1.0;
    }
    (low, high)
}

pub fn hex_to_rgb(color: &str) -> Rgb {
    let part = |i: usize| {
        color
            .get(i..i + 2)
            .and_then(|s| u8::from_str_radix(s, 16).ok())
            .unwrap_or(0)
    };
    [part(1), part(3), part(5)]
}

/// Indice 0 à 255 ; les valeurs hors plage sont ramenées aux extrémités.
#[inline]
pub fn palette_index(value: f64, low: f64, high: f64) -> usize {
    let scaled = (value - low) / (high - low);
    if scaled.is_nan() {
        0
    } else {
        (scaled.clamp(0.0, 1.0) * 255.0) as usize
    }
}

/// Alerte : strictement sous, ou strictement au-dessus du seuil.
#[inline]
pub fn is_alert(value: f64, threshold: &Threshold) -> bool {
    match threshold.direction {
        Direction::Below => value < threshold.value,
        Direction::Above => value > threshold.value,
    }
}

/// Indice du seuil qui colore la valeur : le plus sévère l'emporte.
pub fn winning_threshold(value: f64, thresholds: &[Threshold]) -> Option<usize> {
    let hits = || {
        thresholds
            .iter()
            .enumerate()
            .filter(move |(_, t)| is_alert(value, t))
    };
    // Les seuils « au-dessus » priment sur les seuils « sous » s'ils se recouvrent.
    hits()
        .filter(|(_, t)| t.direction == Direction::Above)
        .max_by(|a, b| a.1.value.total_cmp(&b.1.value))
        .or_else(|| {
            hits()
                .filter(|(_, t)| t.direction == Direction::Below)
                .min_by(|a, b| a.1.value.total_cmp(&b.1.value))
        })
        .map(|(i, _)| i)
}

/// Couleur d'une cellule. Les seuils portent toujours sur la grandeur mesurée.
pub struct Painter<'a> {
    palette: &'a Palette,
    low: f64,
    high: f64,
    thresholds: &'a [Threshold],
    threshold_colors: Vec<Rgb>,
}

impl<'a> Painter<'a> {
    pub fn new(scan: &CScan, settings: &'a ViewSettings, palette: &'a Palette) -> Self {
        let (low, high) = color_range(scan, settings);
        Painter {
            palette,
            low,
            high,
            thresholds: &settings.thresholds,
            threshold_colors: settings
                .thresholds
                .iter()
                .map(|t| hex_to_rgb(&t.color))
                .collect(),
        }
    }

    #[inline]
    pub fn rgb(&self, shown: f64, measured: f64) -> Rgb {
        match winning_threshold(measured, self.thresholds) {
            Some(i) => self.threshold_colors[i],
            None => self.palette[palette_index(shown, self.low, self.high)],
        }
    }
}

/// Image RGBA (4 octets par cellule) ; la ligne 0 est l'Index le plus bas.
/// `reference` fixe la plage de couleurs (la carte entière, même quand `scan` est recadré).
pub fn colorize(
    scan: &CScan,
    reference: &CScan,
    settings: &ViewSettings,
    palette: &Palette,
) -> Vec<u8> {
    let grid = display_grid(scan, settings);
    let painter = Painter::new(reference, settings, palette);
    let missing = match &settings.nodata_color {
        Some(color) => {
            let [r, g, b] = hex_to_rgb(color);
            [r, g, b, 255]
        }
        None => [0, 0, 0, 0],
    };
    let mut rgba = Vec::with_capacity(scan.values.len() * 4);
    for (&shown, &measured) in grid.values.iter().zip(&scan.values) {
        if measured.is_finite() {
            let [r, g, b] = painter.rgb(shown, measured);
            rgba.extend_from_slice(&[r, g, b, 255]);
        } else {
            rgba.extend_from_slice(&missing);
        }
    }
    rgba
}
