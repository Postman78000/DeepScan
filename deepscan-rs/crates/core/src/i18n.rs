//! Messages du cœur, externalisés pour une traduction future (`assets/messages_fr.yaml`).

use std::collections::HashMap;
use std::sync::OnceLock;

fn catalog() -> &'static HashMap<String, String> {
    static CATALOG: OnceLock<HashMap<String, String>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_yaml_ng::from_str(include_str!("../assets/messages_fr.yaml"))
            .expect("catalogue de messages intégré invalide")
    })
}

/// Texte associé à `id` avec ses paramètres `{nom}` ; l'identifiant lui-même s'il est inconnu.
pub fn t(id: &str, values: &[(&str, String)]) -> String {
    let Some(template) = catalog().get(id) else {
        return id.to_string();
    };
    // Un seul passage : une valeur contenant « {autre} » n'est pas réinterprétée.
    let mut result = String::new();
    let mut rest = template.as_str();
    while let Some(open) = rest.find('{') {
        result.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('}').and_then(|close| {
            values
                .iter()
                .find(|(name, _)| *name == &after[..close])
                .map(|v| (close, v))
        }) {
            Some((close, (_, value))) => {
                result.push_str(value);
                rest = &after[close + 1..];
            }
            None => {
                result.push('{');
                rest = after;
            }
        }
    }
    result.push_str(rest);
    result
}

/// Nombre à la française (virgule décimale) ; tiret si absent.
pub fn number(value: f64, digits: usize) -> String {
    if value.is_nan() {
        return "—".into();
    }
    format!("{value:.digits$}").replace('.', ",")
}

pub fn optional(value: Option<f64>, digits: usize) -> String {
    number(value.unwrap_or(f64::NAN), digits)
}
