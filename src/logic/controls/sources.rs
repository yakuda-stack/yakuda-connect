use crate::logic::config::wivrn_config::{self, CompatMode};
use crate::logic::controls::games::ControlGame;
use crate::logic::controls::manifest;
use crate::logic::mods::zip_mod;
use crate::logic::system::openvr_compat;
use serde_json::Value;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const XRIZER_DIR: &str = "xrizer";
const OPENCOMPOSITE_DIR: &str = "OpenComposite";
const VAPOR_FILE: &str = "vapor_binding.json";
const FOCUS3: &str = "vive_focus3_controller";
const FOCUS3_XRIZER: &str = "vivefocus3";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    Default,
    Xrizer,
    Vapor,
    OpenComposite,
    Empty,
}

impl Source {
    pub fn in_use() -> Option<Source> {
        let path = match wivrn_config::compat_mode() {
            CompatMode::Path(path) => path,
            CompatMode::Default => openvr_compat::autodetect_path(),
            CompatMode::Disabled => return None,
        }
        .to_lowercase();
        [("xrizer", Source::Xrizer), ("opencomposite", Source::OpenComposite), ("vapor", Source::Vapor)].into_iter().find(|(name, _)| path.contains(name)).map(|(_, source)| source)
    }

    pub fn target(self) -> Source {
        if matches!(self, Source::Vapor | Source::OpenComposite) { self } else { Source::Xrizer }
    }

    pub fn key(self) -> &'static str {
        match self {
            Source::Default => "controls_source_default",
            Source::Xrizer => "controls_source_xrizer",
            Source::Vapor => "controls_source_vapor",
            Source::OpenComposite => "controls_source_opencomposite",
            Source::Empty => "controls_source_empty",
        }
    }
}

pub fn available(game: &ControlGame, controller: &str) -> Vec<Source> {
    let mut found = Vec::new();
    if default_url(game, controller).is_some() {
        found.push(Source::Default);
    }
    if xrizer_files(&game.folder, controller).iter().any(|file| file.is_file()) {
        found.push(Source::Xrizer);
    }
    if vapor_controller(&game.folder).as_deref() == Some(controller) {
        found.push(Source::Vapor);
    }
    if opencomposite_file(&game.folder, controller).is_file() {
        found.push(Source::OpenComposite);
    }
    found.push(Source::Empty);
    found
}

pub fn file(game: &ControlGame, controller: &str, source: Source) -> Option<PathBuf> {
    match source {
        Source::Default => {
            let dir = game.actions.as_ref()?.parent()?;
            Some(zip_mod::real_path(dir, &default_url(game, controller)?.replace('\\', "/")))
        }
        Source::Xrizer => xrizer_files(&game.folder, controller).into_iter().find(|file| file.is_file()),
        Source::Vapor => Some(game.folder.join(VAPOR_FILE)),
        Source::OpenComposite => Some(opencomposite_file(&game.folder, controller)),
        Source::Empty => None,
    }
}

pub fn empty(game: &ControlGame, controller: &str) -> Value {
    let mut binding = file(game, controller, Source::Default).and_then(|path| manifest::read_json(&path).ok()).unwrap_or_default();
    for set in binding.get_mut("bindings").and_then(Value::as_object_mut).into_iter().flat_map(|sets| sets.values_mut()).filter_map(Value::as_object_mut) {
        set.shift_remove("sources");
        set.shift_remove("chords");
    }
    binding
}

pub fn save(game: &ControlGame, controller: &str, target: Source, binding: &Value) -> io::Result<PathBuf> {
    let path = match target {
        Source::Vapor => game.folder.join(VAPOR_FILE),
        Source::OpenComposite => opencomposite_file(&game.folder, controller),
        _ => xrizer_files(&game.folder, controller).swap_remove(0),
    };
    let mut data = binding.as_object().cloned().unwrap_or_default();
    data.insert("controller_type".into(), controller.into());
    fs::create_dir_all(path.parent().unwrap_or(&game.folder))?;
    if path.is_file() {
        let first = with_ending(&path, ".original");
        if !first.exists() {
            fs::copy(&path, first)?;
        }
        fs::copy(&path, with_ending(&path, ".bak"))?;
    }
    let part = with_ending(&path, ".part");
    fs::write(&part, format!("{}\n", serde_json::to_string_pretty(&data)?))?;
    fs::rename(part, &path)?;
    Ok(path)
}

fn with_ending(path: &Path, ending: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(ending);
    name.into()
}

fn default_url(game: &ControlGame, controller: &str) -> Option<String> {
    let data = manifest::read_json(game.actions.as_ref()?).ok()?;
    data["default_bindings"]
    .as_array()?
    .iter()
    .find(|entry| entry["controller_type"].as_str() == Some(controller))?["binding_url"]
    .as_str()
    .filter(|url| !url.is_empty())
    .map(str::to_string)
}

fn xrizer_files(folder: &Path, controller: &str) -> Vec<PathBuf> {
    let plain = controller.replace('_', "");
    let mut names = vec![plain];
    if controller == FOCUS3 {
        names.insert(0, FOCUS3_XRIZER.into());
    }
    names.into_iter().map(|name| folder.join(XRIZER_DIR).join(format!("{name}.json"))).collect()
}

fn opencomposite_file(folder: &Path, controller: &str) -> PathBuf {
    folder.join(OPENCOMPOSITE_DIR).join(format!("{controller}.json"))
}

fn vapor_controller(folder: &Path) -> Option<String> {
    manifest::read_json(&folder.join(VAPOR_FILE)).ok()?["controller_type"].as_str().map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_every_source() {
        let dir = std::env::temp_dir().join(format!("yakuda-controls-sources-{}", std::process::id()));
        let write = |path: &str, text: &str| {
            let path = dir.join(path);
            fs::create_dir_all(path.parent().unwrap_or(&dir)).and_then(|()| fs::write(path, text)).unwrap_or_else(|err| panic!("{err}"));
        };
        write("Data/actions.json", r#"{"actions":[],"default_bindings":[{"controller_type":"knuckles","binding_url":"Index.JSON"},{"controller_type":"oculus_touch","binding_url":"gone.json"}]}"#);
        write("Data/index.json", r#"{"bindings":{"/actions/a":{"poses":[1],"sources":[2],"chords":[3]}}}"#);
        write("xrizer/oculustouch.json", "{}");
        write("xrizer/vivefocus3controller.json", "{}");
        write("OpenComposite/oculus_touch.json", "{}");
        write("vapor_binding.json", r#"{"controller_type":"knuckles"}"#);
        let game = ControlGame { id: "steam:1".into(), name: "Test".into(), folder: dir.clone(), actions: Some(dir.join("Data/actions.json")), manual: false, modded: false, app: None };

        assert_eq!(available(&game, "oculus_touch"), [Source::Default, Source::Xrizer, Source::OpenComposite, Source::Empty]);
        assert_eq!(available(&game, "knuckles"), [Source::Default, Source::Vapor, Source::Empty]);
        assert_eq!(available(&game, "vive_controller"), [Source::Empty]);
        assert_eq!(file(&game, "knuckles", Source::Default), Some(dir.join("Data/index.json")));
        assert!(file(&game, "oculus_touch", Source::Default).is_some_and(|file| !file.exists()));
        assert_eq!(file(&game, FOCUS3, Source::Xrizer), Some(dir.join("xrizer/vivefocus3controller.json")));
        write("xrizer/vivefocus3.json", "{}");
        assert_eq!(file(&game, FOCUS3, Source::Xrizer), Some(dir.join("xrizer/vivefocus3.json")));

        assert_eq!(empty(&game, "knuckles"), serde_json::json!({"bindings": {"/actions/a": {"poses": [1]}}}));
        assert_eq!(empty(&game, "vive_controller"), Value::Null);

        let new = serde_json::json!({"bindings": {}});
        let saved = save(&game, FOCUS3, Source::Xrizer, &new).unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(saved, dir.join("xrizer/vivefocus3.json"));
        assert_eq!(fs::read_to_string(dir.join("xrizer/vivefocus3.json.original")).unwrap_or_default(), "{}");
        save(&game, FOCUS3, Source::Xrizer, &new).unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(fs::read_to_string(dir.join("xrizer/vivefocus3.json.original")).unwrap_or_default(), "{}");
        assert!(fs::read_to_string(dir.join("xrizer/vivefocus3.json.bak")).is_ok_and(|text| text.contains(FOCUS3)));
        let _ = fs::remove_dir_all(dir);
    }
}
