//! Étapes 1, 2 et 4 de la lecture : décodage, en-tête et découpage de la matrice.

use encoding_rs::{UTF_16BE, UTF_16LE, WINDOWS_1252};

/// BOM, puis UTF-16 sans BOM, puis UTF-8 strict, puis cp1252.
/// Retourne `None` si le contenu n'est pas un texte.
pub fn decode(raw: &[u8]) -> Option<(String, &'static str)> {
    let utf16 = |bytes: &[u8], encoding: &'static encoding_rs::Encoding| {
        let (text, failed) = encoding.decode_without_bom_handling(bytes);
        (!failed).then(|| text.into_owned())
    };
    let (text, name) = if let Some(rest) = raw.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        (String::from_utf8(rest.to_vec()).ok()?, "utf-8-sig")
    } else if let Some(rest) = raw.strip_prefix(&[0xFF, 0xFE]) {
        (utf16(rest, UTF_16LE)?, "utf-16")
    } else if let Some(rest) = raw.strip_prefix(&[0xFE, 0xFF]) {
        (utf16(rest, UTF_16BE)?, "utf-16")
    } else {
        // UTF-16 sans BOM : un octet nul sur deux dans un texte ASCII.
        let sample = &raw[..raw.len().min(4096)];
        let zeros = |offset: usize| {
            sample
                .iter()
                .skip(offset)
                .step_by(2)
                .filter(|&&b| b == 0)
                .count()
        };
        if zeros(0) + zeros(1) > sample.len() / 4 {
            if zeros(1) > zeros(0) {
                (utf16(raw, UTF_16LE)?, "utf-16-le")
            } else {
                (utf16(raw, UTF_16BE)?, "utf-16-be")
            }
        } else if let Ok(text) = std::str::from_utf8(raw) {
            (text.to_string(), "utf-8")
        } else {
            (
                WINDOWS_1252.decode_without_bom_handling(raw).0.into_owned(),
                "cp1252",
            )
        }
    };
    // Un caractère de contrôle autre que tabulation et fins de ligne trahit un fichier binaire.
    let binary = text
        .chars()
        .any(|c| c < ' ' && !matches!(c, '\t' | '\r' | '\n' | '\x0C' | '\x1A'));
    (!binary).then_some((text, name))
}

/// Découpe sur LF, CRLF ou CR.
pub fn split_lines(text: &str) -> Vec<String> {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .split('\n')
        .map(str::to_string)
        .collect()
}

pub fn normalize_key(key: &str) -> String {
    key.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// En-tête `clé = valeur`, dans l'ordre du fichier.
#[derive(Debug, Clone, Default)]
pub struct Header {
    pub entries: Vec<(String, String)>,
    pub matrix_start: usize,
    pub ignored_lines: Vec<String>,
}

impl Header {
    pub fn from_entries(entries: &[(String, String)]) -> Header {
        Header {
            entries: entries.to_vec(),
            ..Header::default()
        }
    }

    fn add(&mut self, key: &str, value: &str) {
        match self.entries.iter_mut().find(|(k, _)| k == key) {
            Some(entry) => entry.1 = value.to_string(),
            None => self.entries.push((key.to_string(), value.to_string())),
        }
    }

    /// Recherche insensible à la casse et aux espaces multiples ; la dernière occurrence gagne.
    pub fn get(&self, key: &str) -> Option<&str> {
        let wanted = normalize_key(key);
        self.entries
            .iter()
            .rev()
            .find(|(k, _)| normalize_key(k) == wanted)
            .map(|(_, v)| v.as_str())
    }

    pub fn has(&self, key: &str) -> bool {
        self.get(key).is_some()
    }
}

fn looks_like_matrix(line: &str) -> bool {
    line.contains('\t') || line.contains(';') || line.matches(',').count() >= 2
}

/// Lignes `clé = valeur` jusqu'à la première ligne de matrice. Les lignes vides et le texte
/// libre (en-tête multiligne) sont tolérés.
pub fn parse_header(lines: &[String]) -> Header {
    let mut header = Header::default();
    for (number, line) in lines.iter().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let cleaned = line.trim_end_matches([' ', '\t', ';']);
        match cleaned.split_once('=') {
            Some((key, value)) if !key.contains(['\t', ';']) => {
                header.add(key.trim(), value.trim())
            }
            _ if looks_like_matrix(line) => {
                header.matrix_start = number;
                return header;
            }
            _ => header.ignored_lines.push(line.trim().to_string()),
        }
    }
    header.matrix_start = lines.len();
    header
}

/// Nombre avec point ou virgule décimale et signe facultatif ; `None` sinon
/// (en particulier pour « nan » et « inf »).
pub fn parse_number(text: &str) -> Option<f64> {
    let s = text.trim().as_bytes();
    let digits = |mut i: usize| {
        let start = i;
        while i < s.len() && s[i].is_ascii_digit() {
            i += 1;
        }
        (i, i - start)
    };
    let mut i = usize::from(matches!(s.first(), Some(b'+' | b'-')));
    let (after, whole) = digits(i);
    i = after;
    let mut fraction = 0;
    if matches!(s.get(i), Some(b'.' | b',')) {
        (i, fraction) = digits(i + 1);
    }
    if whole + fraction == 0 {
        return None;
    }
    if matches!(s.get(i), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(s.get(i + 1), Some(b'+' | b'-')));
        let (end, count) = digits(i + 1 + sign);
        if count == 0 {
            return None;
        }
        i = end;
    }
    if i != s.len() {
        return None;
    }
    text.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
}

/// Tabulation, sinon « ; », sinon « , » (la virgule n'est alors pas décimale).
pub fn detect_delimiter(lines: &[&str]) -> char {
    let sample = &lines[..lines.len().min(50)];
    ['\t', ';']
        .into_iter()
        .find(|&d| sample.iter().any(|l| l.contains(d)))
        .unwrap_or(',')
}

/// Champs de chaque ligne non vide, débarrassés de leurs espaces.
pub fn split_matrix<'a>(lines: &[&'a str], delimiter: char) -> Vec<Vec<&'a str>> {
    lines
        .iter()
        .filter(|l| !l.trim_matches([' ', '\r', '\n']).is_empty())
        .map(|l| l.split(delimiter).map(str::trim).collect())
        .collect()
}
