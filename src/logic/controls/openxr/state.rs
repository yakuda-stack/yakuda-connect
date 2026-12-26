use crate::logic::controls::profiles;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io;
use std::path::PathBuf;

const DIR: &str = ".config/yakuda-connect-rust/xrbinder";
const PYTHON_DIR: &str = ".config/yakuda-connect/xrbinder";
const HIDDEN: [&str; 3] = ["wineopenxr test instance", "HelloXR", "xr-hotas"];
const LEGACY_SET: &str = "xrizer-legacy-set";
const HANDS: [&str; 2] = ["left", "right"];

pub type Paths = BTreeMap<String, Vec<String>>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Bool,
    Float,
    Vector2,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Action {
    pub name: String,
    pub set: String,
    #[serde(rename = "type")]
    pub kind: i32,
    pub description: String,
    pub hands: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mapping {
    pub action: String,
    pub hand: String,
    pub source: String,
    pub source_hand: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub tilt: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tilt_threshold: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deadzone: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub app: String,
    pub actions: Vec<Action>,
    pub bindings: Paths,
    pub sources: Paths,
    pub bindings_guessed: bool,
    pub mappings: Vec<Mapping>,
}

impl Action {
    pub fn kind(&self) -> Option<Kind> {
        match self.kind {
            1 => Some(Kind::Bool),
            2 => Some(Kind::Float),
            3 => Some(Kind::Vector2),
            _ => None,
        }
    }

    pub fn label(&self) -> &str {
        if self.description.is_empty() { &self.name } else { &self.description }
    }

    pub fn hands(&self) -> Vec<&str> {
        if self.hands.is_empty() { vec![""] } else { self.hands.iter().map(String::as_str).collect() }
    }
}

impl State {
    pub fn actions(&self) -> impl Iterator<Item = &Action> {
        self.actions.iter().filter(|action| action.kind().is_some() && valid_action(&action.name))
    }

    pub fn is_legacy(&self) -> bool {
        self.actions.iter().any(|action| action.set == LEGACY_SET)
    }

    pub fn controller(&self) -> &'static str {
        let bound = |name: &str| self.sources.get(name).is_some_and(|paths| !paths.is_empty());
        if ["x_click", "y_click", "x_touch", "y_touch", "thumbrest_touch"].iter().any(|name| bound(name)) {
            profiles::DEFAULT
        } else if bound("trackpad_touch") && bound("a_click") {
            "knuckles"
        } else if bound("trackpad_click") && bound("menu_click") && !bound("thumbstick") {
            "vive_controller"
        } else {
            profiles::DEFAULT
        }
    }

    pub fn learn(&mut self, actions: Vec<Action>, bindings: Paths, sources: Paths) {
        self.actions = actions;
        if has_paths(&bindings) || self.bindings_guessed || !has_paths(&self.bindings) {
            self.bindings = bindings;
            self.bindings_guessed = false;
        }
        if has_paths(&sources) || !has_paths(&self.sources) {
            self.sources = sources;
        }
        self.complete();
    }

    fn complete(&mut self) {
        for action in &self.actions {
            for path in self.bindings.get_mut(&action.name).into_iter().flatten() {
                complete_path(path, action.kind());
            }
        }
        if has_paths(&self.bindings) {
            return;
        }
        let known: Paths = legacy(self.controller())
        .iter()
        .filter(|(name, _, _)| self.actions.iter().any(|action| action.set == LEGACY_SET && action.name == *name))
        .map(|(name, left, right)| {
            let paths = HANDS.iter().zip([left, right]).map(|(hand, part)| format!("/user/hand/{hand}/input/{part}"));
            (name.to_string(), paths.collect())
        })
        .collect();
        if !known.is_empty() {
            self.bindings = known;
            self.bindings_guessed = true;
        }
    }
}

pub fn load(app: &str) -> State {
    let mut state = [DIR, PYTHON_DIR].iter().find_map(|dir| read(home().join(dir).join(file_name(app)))).unwrap_or_default();
    state.app = app.into();
    state.complete();
    state
}

pub fn save(state: &State) -> io::Result<()> {
    let path = home().join(DIR).join(file_name(&state.app));
    let part = path.with_extension("json.part");
    fs::create_dir_all(home().join(DIR))?;
    fs::write(&part, serde_json::to_string_pretty(state)?)?;
    fs::rename(part, path)
}

pub fn known() -> Vec<String> {
    let mut seen = HashSet::new();
    let files = [DIR, PYTHON_DIR].into_iter().filter_map(|dir| fs::read_dir(home().join(dir)).ok()).flat_map(|entries| entries.flatten());
    let mut apps: Vec<String> = files
    .filter(|entry| entry.path().extension().is_some_and(|ending| ending == "json"))
    .filter_map(|entry| read(entry.path()))
    .filter(|state| !state.actions.is_empty() && valid_app(&state.app) && seen.insert(state.app.clone()))
    .map(|state| state.app)
    .collect();
    apps.sort();
    apps
}

pub fn valid_app(name: &str) -> bool {
    !HIDDEN.contains(&name) && !name.contains('\0') && name.split('/').all(|part| !["", ".", ".."].contains(&part))
}

pub fn display(app: &str) -> &str {
    app.trim_end_matches('/').rsplit('/').next().unwrap_or(app)
}

pub fn valid_action(name: &str) -> bool {
    !name.is_empty() && !name.contains(|letter: char| ".#;=[]".contains(letter) || letter.is_whitespace())
}

fn has_paths(paths: &Paths) -> bool {
    paths.values().any(|list| !list.is_empty())
}

fn complete_path(path: &mut String, kind: Option<Kind>) {
    let Some((_, part)) = path.split_once("/input/") else { return; };
    if part.contains('/') {
        return;
    }
    match (part, kind) {
        (_, Some(Kind::Vector2) | None) => {}
        ("trigger" | "squeeze", _) => path.push_str("/value"),
        (_, Some(Kind::Bool)) => path.push_str("/click"),
        _ => {}
    }
}

fn legacy(controller: &str) -> &'static [(&'static str, &'static str, &'static str)] {
    match controller {
        "knuckles" => &[
            ("trigger-click", "trigger/click", "trigger/click"),
            ("trigger", "trigger/value", "trigger/value"),
            ("squeeze", "squeeze/value", "squeeze/value"),
            ("grip-click", "squeeze/value", "squeeze/value"),
            ("app-menu", "b/click", "b/click"),
            ("a", "a/click", "a/click"),
            ("main-joystick", "thumbstick", "thumbstick"),
            ("main-joystick-click", "thumbstick/click", "thumbstick/click"),
            ("main-joystick-touch", "thumbstick/touch", "thumbstick/touch"),
        ],
        "vive_controller" => &[
            ("trigger-click", "trigger/click", "trigger/click"),
            ("trigger", "trigger/value", "trigger/value"),
            ("squeeze", "squeeze/click", "squeeze/click"),
            ("grip-click", "squeeze/click", "squeeze/click"),
            ("app-menu", "menu/click", "menu/click"),
            ("main-joystick", "trackpad", "trackpad"),
            ("main-joystick-click", "trackpad/click", "trackpad/click"),
            ("main-joystick-touch", "trackpad/touch", "trackpad/touch"),
        ],
        _ => &[
            ("trigger-click", "trigger/value", "trigger/value"),
            ("trigger", "trigger/value", "trigger/value"),
            ("squeeze", "squeeze/value", "squeeze/value"),
            ("grip-click", "squeeze/value", "squeeze/value"),
            ("app-menu", "y/click", "b/click"),
            ("a", "x/click", "a/click"),
            ("main-joystick", "thumbstick", "thumbstick"),
            ("main-joystick-click", "thumbstick/click", "thumbstick/click"),
            ("main-joystick-touch", "thumbstick/touch", "thumbstick/touch"),
        ],
    }
}

fn file_name(app: &str) -> String {
    let name: String = app.chars().map(|letter| if letter.is_alphanumeric() || "-_ .".contains(letter) { letter } else { '_' }).collect();
    format!("{}.json", name.trim())
}

fn read(path: PathBuf) -> Option<State> {
    serde_json::from_str(&fs::read_to_string(path).ok()?).ok()
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn action(name: &str, kind: i32, hands: &[&str]) -> Action {
        Action { name: name.into(), set: "main".into(), kind, description: String::new(), hands: hands.iter().map(|hand| hand.to_string()).collect() }
    }

    #[test]
    fn old_games_get_the_known_keys() {
        let mut state = State::default();
        let old = |name: &str, kind| Action { set: LEGACY_SET.into(), ..action(name, kind, &HANDS) };
        state.learn(vec![old("a", 1), old("app-menu", 1)], Paths::new(), Paths::new());
        assert!(state.bindings_guessed && state.is_legacy());
        assert_eq!(state.bindings["a"], ["/user/hand/left/input/x/click", "/user/hand/right/input/a/click"]);
        assert_eq!(state.bindings.len(), 2);

        let real: Paths = [("a".to_string(), vec!["/user/hand/left/input/squeeze".to_string()])].into();
        state.learn(state.actions.clone(), real, Paths::new());
        assert_eq!((state.bindings["a"][0].as_str(), state.bindings_guessed), ("/user/hand/left/input/squeeze/value", false));
        state.learn(state.actions.clone(), Paths::new(), Paths::new());
        assert_eq!(state.bindings.len(), 1);
    }

    #[test]
    fn names_stay_in_the_folder() {
        assert!(valid_app("GalGun2/Binaries/Win64/GalGun2-Win64-Shipping") && !valid_app("../x") && !valid_app("/x") && !valid_app(""));
        assert!(!valid_app("xr-hotas"));
        assert_eq!(file_name("Gal/Gun"), "Gal_Gun.json");
        assert_eq!(display("Gal/Gun"), "Gun");
    }
}
