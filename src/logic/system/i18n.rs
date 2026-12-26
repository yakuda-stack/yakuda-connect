use crate::logic::config::settings;
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{OnceLock, RwLock};

const FILES: &[(&str, &str)] = &[
    ("en", include_str!("../../../locales/en.json")),
    ("de", include_str!("../../../locales/de.json")),
    ("fr", include_str!("../../../locales/fr.json")),
];

const KEY: &str = "language";
const OLD_CONFIG: &str = ".config/yakuda-connect/config/config.json";
const SYSTEM: [&str; 3] = ["LC_ALL", "LC_MESSAGES", "LANG"];

type Table = HashMap<String, String>;

static TABLES: OnceLock<HashMap<&'static str, Table>> = OnceLock::new();
static CURRENT: RwLock<&'static str> = RwLock::new("en");

fn tables() -> &'static HashMap<&'static str, Table> {
    TABLES.get_or_init(|| {
        FILES
        .iter()
        .map(|(code, text)| {
            let table: Table = match serde_json::from_str(text) {
                Ok(t) => t,
             Err(e) => {
                 eprintln!("Locale '{}' could not be read: {}", code, e);
                 Table::new()
             }
            };
            (*code, table)
        })
        .collect()
    })
}

pub fn codes() -> Vec<&'static str> {
    FILES.iter().map(|(code, _)| *code).collect()
}

pub fn display_name(code: &str) -> String {
    tables()
    .get(code)
    .and_then(|t| t.get("language_name"))
    .cloned()
    .unwrap_or_else(|| code.to_string())
}

pub fn current() -> &'static str {
    *CURRENT.read().unwrap()
}

pub fn set_current(code: &str) {
    if let Some((found, _)) = FILES.iter().find(|(c, _)| *c == code) {
        *CURRENT.write().unwrap() = *found;
    }
}

pub fn tr(key: &str) -> String {
    let t = tables();
    t.get(current())
    .and_then(|table| table.get(key))
    .or_else(|| t.get("en").and_then(|table| table.get(key)))
    .cloned()
    .unwrap_or_else(|| key.to_string())
}

pub fn load_saved() {
    let code = settings::get(KEY).or_else(old_version).unwrap_or_else(|| of_system(|name| std::env::var(name).ok()));
    set_current(&code);
}

fn old_version() -> Option<String> {
    let file = Path::new(&std::env::var("HOME").ok()?).join(OLD_CONFIG);
    let data: Value = serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()?;
    data[KEY].as_str().map(str::to_string)
}

fn of_system(variable: impl Fn(&str) -> Option<String>) -> String {
    let value = SYSTEM.iter().find_map(|name| variable(name).filter(|value| !value.is_empty())).unwrap_or_default();
    value.split(['_', '.', '@', ':']).next().unwrap_or_default().to_lowercase()
}

pub fn save() {
    settings::set(KEY, current());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_in_the_language_of_the_system() {
        let system = |values: &[(&str, &str)]| of_system(|name| values.iter().find(|(key, _)| *key == name).map(|(_, value)| value.to_string()));
        assert_eq!(system(&[("LANG", "de_DE.UTF-8")]), "de");
        assert_eq!(system(&[("LANG", "de_DE.UTF-8"), ("LC_ALL", ""), ("LC_MESSAGES", "fr_FR")]), "fr");
        assert_eq!(system(&[("LANG", "C.UTF-8")]), "c");
        assert_eq!(system(&[]), "");
    }
}
