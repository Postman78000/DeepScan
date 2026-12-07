//! Palettes de 256 couleurs : XML (`<allColors>`), et fichiers .pal d'OmniScan tels que les
//! enregistre ESPalette, en texte (V1 : R,V,B,drapeau) ou en XML (V2 : `<MainColors>`).
//! Le format est reconnu d'après le contenu, pas d'après l'extension.

use crate::{Error, Result};
use std::path::Path;

pub type Rgb = [u8; 3];
pub type Palette = Vec<Rgb>;

pub const GRAYSCALE: &str = "grayscale256";
pub const BUILTIN_NAMES: [&str; 4] = [
    GRAYSCALE,
    "aerospatiale256",
    "pspalette_bleu_violet",
    "rainbow256",
];

fn builtin(name: &str) -> Option<&'static str> {
    match name {
        "aerospatiale256" => Some(include_str!("../assets/palettes/aerospatiale256.xml")),
        "rainbow256" => Some(include_str!("../assets/palettes/rainbow256.xml")),
        "pspalette_bleu_violet" => {
            Some(include_str!("../assets/palettes/pspalette_bleu_violet.pal"))
        }
        _ => None,
    }
}

/// Valeur d'un attribut `nom="…"` (guillemets simples ou doubles) dans une balise.
fn attribute(tag: &str, name: &str) -> Option<u8> {
    let mut rest = tag;
    while let Some(position) = rest.find(name) {
        let boundary = rest[..position]
            .chars()
            .next_back()
            .is_none_or(char::is_whitespace);
        let after = rest[position + name.len()..].trim_start();
        if boundary {
            if let Some(value) = after.strip_prefix('=') {
                let value = value.trim_start();
                let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
                let inner = &value[1..];
                return inner[..inner.find(quote)?].trim().parse().ok();
            }
        }
        rest = &rest[position + name.len()..];
    }
    None
}

fn parse_xml(text: &str) -> std::result::Result<Palette, String> {
    // Dans un fichier OmniScan, les `<SpecialColors>` ne font pas partie de l'échelle.
    let (block, element, names) = if text.contains("<MainColors") {
        ("MainColors", "Color", ["R", "G", "B"])
    } else {
        ("allColors", "color", ["red", "green", "blue"])
    };
    let start = text
        .find(&format!("<{block}"))
        .ok_or("balise <allColors> ou <MainColors> absente")?;
    let end = text[start..]
        .find(&format!("</{block}>"))
        .ok_or(format!("balise <{block}> non fermée"))?;
    text[start..start + end]
        .split(&format!("<{element}"))
        .skip(1)
        .map(|chunk| {
            let end = chunk
                .find('>')
                .ok_or(format!("balise <{element}> non fermée"))?;
            match names.map(|name| attribute(&chunk[..end], name)) {
                [Some(r), Some(g), Some(b)] => Ok([r, g, b]),
                _ => Err(format!(
                    "balise <{element}> : {} de 0 à 255 attendus",
                    names.join(", ")
                )),
            }
        })
        .collect()
}

fn parse_text(text: &str) -> std::result::Result<Palette, String> {
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|line| {
            let parts: Option<Vec<u8>> = line.split(',').map(|p| p.trim().parse().ok()).collect();
            match parts.as_deref() {
                Some([r, g, b] | [r, g, b, _]) => Ok([*r, *g, *b]),
                _ => Err(format!("ligne invalide « {line} »")),
            }
        })
        .collect()
}

fn parse(text: &str, name: &str) -> Result<Palette> {
    let text = text.trim_start_matches('\u{feff}');
    let colors = if text.trim_start().starts_with('<') {
        parse_xml(text)
    } else {
        parse_text(text)
    };
    let colors =
        colors.map_err(|e| Error::Palette(format!("Palette illisible « {name} » : {e}")))?;
    if colors.len() != 256 {
        return Err(Error::Palette(format!(
            "{name} : 256 couleurs attendues, {} trouvées",
            colors.len()
        )));
    }
    Ok(colors)
}

/// Nom d'une palette fournie, ou chemin d'un fichier .xml / .pal.
pub fn load_palette(name_or_path: &str) -> Result<Palette> {
    if name_or_path == GRAYSCALE {
        return Ok((0..=255u8).map(|i| [i, i, i]).collect());
    }
    if let Some(text) = builtin(name_or_path) {
        return parse(text, name_or_path);
    }
    let path = Path::new(name_or_path);
    if std::fs::metadata(path)
        .map(|m| !m.is_file() || m.len() > 1_000_000)
        .unwrap_or(true)
    {
        return Err(Error::Palette(format!(
            "Palette introuvable : {name_or_path}"
        )));
    }
    let text = std::fs::read_to_string(path)
        .map_err(|e| Error::Palette(format!("Palette illisible « {name_or_path} » : {e}")))?;
    parse(&text, name_or_path)
}
