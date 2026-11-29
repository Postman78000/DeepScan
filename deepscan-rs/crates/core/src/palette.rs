//! Palettes de 256 couleurs : XML (`<allColors>`) et .pal texte (R,G,B,A).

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

fn builtin(name: &str) -> Option<(&'static str, bool)> {
    match name {
        "aerospatiale256" => Some((include_str!("../assets/palettes/aerospatiale256.xml"), true)),
        "rainbow256" => Some((include_str!("../assets/palettes/rainbow256.xml"), true)),
        "pspalette_bleu_violet" => Some((
            include_str!("../assets/palettes/pspalette_bleu_violet.pal"),
            false,
        )),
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
    let start = text
        .find("<allColors")
        .ok_or("balise <allColors> absente")?;
    let end = text[start..]
        .find("</allColors>")
        .ok_or("balise <allColors> non fermée")?;
    text[start..start + end]
        .split("<color")
        .skip(1)
        .map(|chunk| {
            let tag = &chunk[..chunk.find('>').ok_or("balise <color> non fermée")?];
            match (
                attribute(tag, "red"),
                attribute(tag, "green"),
                attribute(tag, "blue"),
            ) {
                (Some(r), Some(g), Some(b)) => Ok([r, g, b]),
                _ => Err("balise <color> : red, green et blue de 0 à 255 attendus".to_string()),
            }
        })
        .collect()
}

fn parse_pal(text: &str) -> std::result::Result<Palette, String> {
    text.trim_start_matches('\u{feff}')
        .lines()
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

fn checked(colors: std::result::Result<Palette, String>, name: &str) -> Result<Palette> {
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
    if let Some((text, is_xml)) = builtin(name_or_path) {
        return checked(
            if is_xml {
                parse_xml(text)
            } else {
                parse_pal(text)
            },
            name_or_path,
        );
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
    let is_xml = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("xml"));
    checked(
        if is_xml {
            parse_xml(&text)
        } else {
            parse_pal(&text)
        },
        name_or_path,
    )
}
