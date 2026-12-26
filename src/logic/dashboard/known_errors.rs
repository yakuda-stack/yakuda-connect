use crate::logic::config::lists;
use crate::logic::dashboard::server;
use crate::logic::system::{i18n, log};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

const FILE: &str = "known_errors.json";
const FOUND: &str = "{found}";
const HARMLESS: [&str; 3] = [" WARN ", " INFO ", " DEBUG "];

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fix {
    Rebuild,
    Port,
    Encoder,
    BitDepth,
    #[default]
    #[serde(other)]
    Nothing,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct File {
    errors: Vec<Known>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
struct Known {
    key: String,
    #[serde(rename = "match")]
    patterns: Vec<String>,
    running: bool,
    fix: Fix,
    text: HashMap<String, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub key: String,
    pub text: String,
    pub fix: Fix,
}

impl Known {
    fn found(&self, text: &str) -> Option<Found> {
        let detail = text
        .lines()
        .filter(|line| !HARMLESS.iter().any(|level| line.contains(level)))
        .find_map(|line| self.patterns.iter().find_map(|pattern| matched(line, pattern)))?;
        let text = self.text.get(i18n::current()).or_else(|| self.text.get("en")).or_else(|| self.text.values().next())?;
        Some(Found { key: self.key.clone(), text: text.replace(FOUND, &detail), fix: self.fix })
    }
}

pub fn after_crash() -> Option<Found> {
    find(&server_log()?, false)
}

pub fn while_running() -> Option<Found> {
    find(&server_log()?, true)
}

fn server_log() -> Option<String> {
    log::read_tail(Path::new(&server::log_path()?))
}

fn find(text: &str, running: bool) -> Option<Found> {
    all().iter().filter(|known| known.running || !running).find_map(|known| known.found(text))
}

fn matched(line: &str, pattern: &str) -> Option<String> {
    let Some((before, after)) = pattern.split_once(FOUND) else {
        return (!pattern.is_empty() && line.contains(pattern)).then(String::new);
    };
    let (_, rest) = line.split_once(before)?;
    let detail = if after.is_empty() { rest } else { rest.split_once(after)?.0 };
    Some(detail.trim().to_string())
}

fn all() -> &'static [Known] {
    static ERRORS: OnceLock<Vec<Known>> = OnceLock::new();
    ERRORS.get_or_init(|| {
        let mut errors = lists::bundled::<File>(FILE, include_str!("../../../assets/config/known_errors.json")).errors;
        if let Some(own) = lists::own::<File>(FILE) {
            lists::merge(&mut errors, own.errors, |known| &known.key);
        }
        errors
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fix(text: &str, running: bool) -> Option<Fix> {
        find(text, running).map(|found| found.fix)
    }

    #[test]
    fn names_the_missing_library() {
        let text = "wivrn-server: error while loading shared libraries: libboost_iostreams.so.1.92.0: cannot open shared object file: No such file or directory\n";
        let found = find(text, false).unwrap_or_else(|| panic!("not found"));
        assert_eq!(found.fix, Fix::Rebuild);
        assert!(found.text.ends_with("libboost_iostreams.so.1.92.0"), "{}", found.text);
        assert_eq!(fix(text, true), None);
    }

    #[test]
    fn knows_port_encoder_and_bit_depth() {
        assert_eq!(fix("start\nAddress already in use\n", false), Some(Fix::Port));
        assert_eq!(fix("Failed to find a suitable video encoder", true), Some(Fix::Encoder));
        assert_eq!(fix("x264 encoder only supports 8-bit encoding", true), Some(Fix::BitDepth));
        assert_eq!(fix(" WARN [get] Failed to find a suitable video encoder", true), None);
        assert_eq!(fix("something else", false), None);
    }

    #[test]
    fn every_entry_is_complete() {
        for known in all() {
            assert!(!known.patterns.is_empty() && known.fix != Fix::Nothing, "{}", known.key);
            for language in ["de", "en", "fr"] {
                assert!(known.text.contains_key(language), "{} {language}", known.key);
            }
        }
    }
}
