use crate::logic::controls::layout::{self, Layouts};
use crate::logic::controls::openxr::state::Mapping;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const FILE: &str = ".config/yakuda-connect-rust/controls_profiles.json";
const PYTHON_FILE: &str = ".config/yakuda-connect/controls_profiles.json";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Setup {
    pub game: String,
    pub controller: String,
    #[serde(skip_serializing_if = "Value::is_null")]
    pub binding: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mappings: Option<Vec<Mapping>>,
    pub layout: Layouts,
}

pub fn load() -> BTreeMap<String, Setup> {
    let read = |file: &str| fs::read_to_string(home().join(file)).ok().and_then(|text| serde_json::from_str::<Value>(&text).ok());
    match read(FILE) {
        Some(data) => serde_json::from_value(data["profiles"].clone()).unwrap_or_default(),
        None => read(PYTHON_FILE).map(|data| from_python(&data)).unwrap_or_default(),
    }
}

pub fn save(setups: &BTreeMap<String, Setup>) -> io::Result<()> {
    let path = home().join(FILE);
    let part = path.with_extension("json.part");
    fs::create_dir_all(path.parent().unwrap_or(Path::new("/")))?;
    fs::write(&part, serde_json::to_string_pretty(&json!({ "profiles": setups }))?)?;
    fs::rename(part, path)
}

pub fn fits(setup: &Setup, game: &str, controller: &str, openxr: bool) -> bool {
    setup.game == game && setup.mappings.is_some() == openxr && (openxr || setup.controller == controller)
}

fn from_python(data: &Value) -> BTreeMap<String, Setup> {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let profiles = data["profiles"].as_object().into_iter().flatten().filter(|(_, entry)| entry["binding"].is_object());
    profiles
    .map(|(name, entry)| (name.clone(), Setup { game: text(&entry["game"]), controller: text(&entry["controller"]), binding: entry["binding"].clone(), mappings: None, layout: layout::from_python(&entry["layout"]) }))
    .collect()
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_profiles_are_understood() {
        let data = json!({"profiles": {"Mine": {"saved": "x", "game": "VRChat", "controller": "knuckles", "layout": {"knuckles:left": {"order": ["/input/a"]}}, "binding": {"bindings": {}}}, "broken": 5}});
        let setups = from_python(&data);
        assert_eq!(setups.len(), 1);
        assert!(fits(&setups["Mine"], "VRChat", "knuckles", false) && !fits(&setups["Mine"], "VRChat", "oculus_touch", false) && !fits(&setups["Mine"], "VRChat", "knuckles", true));
        let again: BTreeMap<String, Setup> = serde_json::from_value(json!(setups)).unwrap_or_default();
        assert_eq!(again, setups);
    }
}
