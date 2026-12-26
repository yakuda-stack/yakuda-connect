use crate::logic::config::settings;
use crate::logic::system::{log, shell};
use serde::Deserialize;
use std::fs;
use std::path::PathBuf;
use std::sync::{PoisonError, RwLock};

const URL: &str = "https://raw.githubusercontent.com/yakuda-stack/yakuda-connect/main/assets/config";
const DIR: &str = ".config/yakuda-connect-rust";
const ALLOWED_KEY: &str = "tools_list_online";
pub const MAX_BYTES: usize = 2_000_000;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Info {
    pub version: String,
}

pub struct Shared<T: 'static>(RwLock<Option<&'static T>>);

impl<T> Shared<T> {
    pub const fn new() -> Shared<T> {
        Shared(RwLock::new(None))
    }

    pub fn get(&self, load: fn() -> T) -> &'static T {
        if let Some(list) = *self.0.read().unwrap_or_else(PoisonError::into_inner) {
            return list;
        }
        self.0.write().unwrap_or_else(PoisonError::into_inner).get_or_insert_with(|| Box::leak(Box::new(load())))
    }

    pub fn set(&self, list: T) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = Some(Box::leak(Box::new(list)));
    }
}

pub fn allowed() -> bool {
    settings::get(ALLOWED_KEY).as_deref() == Some("true")
}

pub fn set_allowed(on: bool) {
    settings::set(ALLOWED_KEY, if on { "true" } else { "false" });
}

pub fn saved<T>(name: &str, than: &str, read: fn(&str) -> Result<T, String>, info: fn(&T) -> &Info) -> Option<T> {
    if !allowed() {
        return None;
    }
    let list = read(&fs::read_to_string(file(name)?).ok()?).ok()?;
    newer(&info(&list).version, than).then_some(list)
}

pub fn update<T>(name: &str, than: &str, read: fn(&str) -> Result<T, String>, info: fn(&T) -> &Info) -> bool {
    if !allowed() {
        return false;
    }
    let url = format!("{URL}/{name}");
    let text = shell::run_long("curl", &["-fsSL", "--proto", "=https", "--max-time", "10", "--max-filesize", &MAX_BYTES.to_string(), "-A", "yakuda-connect", &url]);
    if text.trim().is_empty() {
        return false;
    }
    match read(&text) {
        Ok(list) if newer(&info(&list).version, than) && save(name, &text) => {
            log::info(format!("{name} {} (GitHub)", info(&list).version));
            true
        }
        Ok(_) => false,
        Err(err) => {
            log::warn(format!("{name} (GitHub): {err}"));
            false
        }
    }
}

fn save(name: &str, text: &str) -> bool {
    let Some(file) = file(name) else { return false; };
    let part = file.with_extension("json.part");
    if let Some(dir) = file.parent() {
        let _ = fs::create_dir_all(dir);
    }
    fs::write(&part, text).and_then(|()| fs::rename(&part, &file)).inspect_err(|err| log::warn(format!("{}: {err}", file.display()))).is_ok()
}

pub fn supported(what: &str, needed: &str, app: &str) -> bool {
    let fits = numbers(needed).is_none_or(|needed| Some(needed) <= numbers(app));
    if !fits {
        log::info(format!("{what}: hidden, needs version {needed}"));
    }
    fits
}

pub fn newer(one: &str, other: &str) -> bool {
    numbers(one) > numbers(other)
}

pub fn numbers(text: &str) -> Option<Vec<u32>> {
    let mut parts = text.trim().trim_start_matches(['v', 'V']).split('.').map(|part| part.parse().ok()).collect::<Option<Vec<u32>>>()?;
    while parts.last() == Some(&0) {
        parts.pop();
    }
    Some(parts)
}

fn file(name: &str) -> Option<PathBuf> {
    let name = name.trim_end_matches(".json");
    Some(PathBuf::from(std::env::var("HOME").ok()?).join(DIR).join(format!("{name}-remote.json")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions_as_numbers() {
        assert!(newer("1.3.10", "1.3.9") && newer("v2", "1.9.9") && newer("1.4", "1.3.9"));
        assert!(!newer("1.3.9", "1.3.9") && !newer("1.4.0", "1.4") && !newer("abc", "1.0"));
        assert_eq!(numbers(" 1.0.0"), numbers("v1.0.0"));
    }

    #[test]
    fn hides_what_needs_a_newer_app() {
        for shown in ["", "typo", "1.5.4", " 1.0.0", "v1.5"] {
            assert!(supported("x", shown, "1.5.4"), "{shown}");
        }
        assert!(!supported("x", "1.5.5", "1.5.4") && !supported("x", "v2.0", "1.5.4"));
    }

    #[test]
    fn a_shared_list_can_be_replaced() {
        static LIST: Shared<u32> = Shared::new();
        assert_eq!(*LIST.get(|| 1), 1);
        LIST.set(2);
        assert_eq!(*LIST.get(|| 1), 2);
    }
}
