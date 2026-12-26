use crate::logic::controls::games::ControlGame;
use crate::logic::controls::openxr::rules;
use crate::logic::controls::openxr::state::{self, State};
use crate::logic::mods::{jedi, zip_mod};
use serde_json::Value;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};

const LINKS: &str = ".config/yakuda-connect-rust/openxr_links.json";
const NAME_MAX: usize = 31;
const DEPTH: usize = 6;
const FOLDERS: usize = 3000;
const MODS: [(&str, &str); 3] = [(zip_mod::CYBERPUNK, "CyberpunkVRPort"), (jedi::ACADEMY, "JKXRL"), (jedi::OUTCAST, "JKXRL")];
pub const OWN_ID: &str = "openxr:";

pub fn attach(games: &mut Vec<ControlGame>, running: &HashMap<i32, String>) {
    let apps = state::known();
    let mut links = read_links();
    let before = links.clone();
    games.retain(|game| !game.id.starts_with(OWN_ID));
    let live: HashMap<String, &String> = running.iter().filter_map(|(pid, name)| Some((steam_appid(*pid)?, name))).collect();
    let mut used = HashSet::new();
    for game in games.iter_mut() {
        let known = |name: &String| apps.contains(name);
        let from_mod = || MODS.iter().find(|(id, _)| *id == game.id).map(|(_, name)| name.to_string());
        let app = live
        .get(&game.id)
        .map(|name| name.to_string())
        .filter(known)
        .or_else(|| links.get(&game.id).cloned().filter(known))
        .or_else(|| from_mod().filter(known))
        .or_else(|| apps.iter().find(|app| state::display(app).eq_ignore_ascii_case(&game.name)).cloned())
        .or_else(|| in_folder(&game.folder, &apps));
        if let Some(app) = &app {
            links.insert(game.id.clone(), app.clone());
            used.insert(app.clone());
        }
        game.app = app.filter(|_| game.actions.is_none());
    }
    if links != before {
        save_links(&links);
    }
    for app in apps.into_iter().filter(|app| !used.contains(app)) {
        games.push(ControlGame { id: format!("{OWN_ID}{app}"), name: state::display(&app).into(), folder: PathBuf::new(), actions: None, manual: false, modded: false, app: Some(app) });
    }
    games.sort_by_key(|game| (game.actions.is_none() && game.app.is_none(), game.name.to_lowercase()));
}

pub fn belongs(id: &str, name: &str, folder: &Path, app: &str) -> bool {
    id.strip_prefix(OWN_ID) == Some(app)
    || MODS.iter().any(|(known, other)| *known == id && *other == app)
    || state::display(app).eq_ignore_ascii_case(name)
    || in_folder(folder, &[app.to_string()]).is_some()
}

pub fn state_of(game: &ControlGame) -> Option<State> {
    let app = game.app.clone().or_else(|| read_links().remove(&game.id))?;
    Some(state::load(&app)).filter(|state| !state.actions.is_empty())
}

pub fn add_sticks(state: &mut State, binding: &Value) {
    let reported: HashSet<String> = state.bindings.iter().filter(|(_, paths)| !paths.is_empty()).map(|(name, _)| name.clone()).collect();
    let sets = binding["bindings"].as_object().into_iter().flatten();
    for source in sets.flat_map(|(_, set)| set["sources"].as_array().into_iter().flatten()) {
        let Some((hand, part)) = source["path"].as_str().and_then(|path| path.strip_prefix("/user/hand/")?.split_once("/input/")) else { continue; };
        let Some(output) = source["inputs"]["position"]["output"].as_str() else { continue; };
        let wanted = output.rsplit('/').next().unwrap_or(output);
        let Some(name) = state.actions().map(|action| &action.name).find(|name| name.eq_ignore_ascii_case(wanted)).cloned() else { continue; };
        if !["joystick", "thumbstick"].contains(&part) || !["left", "right"].contains(&hand) || reported.contains(&name) {
            continue;
        }
        let path = rules::path(hand, "thumbstick");
        let paths = state.bindings.entry(name).or_default();
        if !paths.contains(&path) {
            paths.push(path);
        }
    }
}

pub fn expand(name: &str, pid: i32) -> String {
    if name.len() < NAME_MAX {
        return name.into();
    }
    let raw = fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
    raw.split(|byte| *byte == 0).map(|part| String::from_utf8_lossy(part).into_owned()).find_map(|part| longer(&part, name)).unwrap_or_else(|| name.into())
}

fn longer(part: &str, name: &str) -> Option<String> {
    let last = part.rsplit('\\').next().unwrap_or(part);
    [last, part]
    .into_iter()
    .map(|text| if text.to_lowercase().ends_with(".exe") { &text[..text.len() - 4] } else { text })
    .find(|text| text.starts_with(name) && text.len() > name.len() && state::valid_app(text))
    .map(str::to_string)
}

fn steam_appid(pid: i32) -> Option<String> {
    let raw = fs::read(format!("/proc/{pid}/environ")).ok()?;
    raw.split(|byte| *byte == 0).map(String::from_utf8_lossy).find_map(|entry| entry.strip_prefix("SteamAppId=").or_else(|| entry.strip_prefix("SteamGameId=")).filter(|id| *id != "0").map(str::to_string))
}

fn in_folder(folder: &Path, apps: &[String]) -> Option<String> {
    if folder.as_os_str().is_empty() || apps.is_empty() {
        return None;
    }
    let exact = |app: &&String| app.contains('/') && [format!("{app}.exe"), app.to_string()].iter().any(|file| folder.join(file).is_file());
    if let Some(app) = apps.iter().find(exact) {
        return Some(app.clone());
    }
    let names: HashMap<String, &String> = apps.iter().flat_map(|app| {
        let name = state::display(app).to_lowercase();
        [(format!("{name}.exe"), app), (name, app)]
    })
    .collect();
    let mut queue = VecDeque::from([(folder.to_path_buf(), 0)]);
    let mut seen = 0;
    while let Some((dir, depth)) = queue.pop_front() {
        seen += 1;
        if seen > FOLDERS {
            return None;
        }
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let Ok(kind) = entry.file_type() else { continue; };
            if kind.is_dir() {
                if depth < DEPTH {
                    queue.push_back((entry.path(), depth + 1));
                }
            } else if let Some(app) = names.get(&entry.file_name().to_string_lossy().to_lowercase()) {
                return Some(app.to_string());
            }
        }
    }
    None
}

pub fn read_links() -> HashMap<String, String> {
    fs::read_to_string(links_file()).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

fn save_links(links: &HashMap<String, String>) {
    let path = links_file();
    if let (Some(dir), Ok(text)) = (path.parent(), serde_json::to_string_pretty(links)) {
        let _ = fs::create_dir_all(dir);
        let _ = fs::write(path, text);
    }
}

fn links_file() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(LINKS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::controls::openxr::state::tests::action;
    use serde_json::json;

    #[test]
    fn finds_the_game_by_its_files() {
        let dir = std::env::temp_dir().join(format!("yakuda-openxr-link-{}", std::process::id()));
        let bin = dir.join("GalGun2/Binaries/Win64");
        fs::create_dir_all(&bin).and_then(|()| fs::write(bin.join("GalGun2-Win64-Shipping.exe"), "")).unwrap_or_else(|err| panic!("{err}"));
        let apps = ["Wanderer".to_string(), "GalGun2/Binaries/Win64/GalGun2-Win64-Shipping".to_string()];
        assert_eq!(in_folder(&dir, &apps).as_ref(), Some(&apps[1]));
        assert_eq!(in_folder(&dir, &apps[..1]), None);
        fs::write(dir.join("wanderer.EXE"), "").unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(in_folder(&dir, &apps[..1]).as_ref(), Some(&apps[0]));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn takes_the_sticks_from_the_action_file() {
        let source = |path: &str, action: &str| json!({"path": path, "mode": "joystick", "inputs": {"position": {"output": action}}});
        let binding = json!({"bindings": {"/actions/global": {"sources": [
            source("/user/hand/left/input/joystick", "/actions/global/in/Move"),
            source("/user/hand/right/input/thumbstick", "/actions/global/in/rotate"),
            source("/user/hand/right/input/trackpad", "/actions/global/in/scroll"),
            source("/user/hand/right/input/joystick", "/actions/global/in/unknown"),
        ]}}});
        let both = ["left", "right"];
        let mut state = State { actions: vec![action("move", 3, &both), action("rotate", 3, &both), action("scroll", 3, &both)], ..State::default() };
        add_sticks(&mut state, &binding);
        assert_eq!(state.bindings, [("move".to_string(), vec![rules::path("left", "thumbstick")]), ("rotate".to_string(), vec![rules::path("right", "thumbstick")])].into());
        rules::set_deadzone(&mut state, "left", 0.1);
        assert_eq!((state.mappings.len(), state.mappings[0].action.as_str(), rules::deadzone(&state, "right")), (1, "move", Some(0.0)));
    }

    #[test]
    fn completes_long_names() {
        let full = "Z:\\x\\..\\Game/Binaries/Win64/Game-Win64-Shipping.exe";
        assert_eq!(longer(full, "Game/Binaries/Win64/Game-Win64").as_deref(), Some("Game/Binaries/Win64/Game-Win64-Shipping"));
        assert_eq!(longer("other", "Game/Binaries"), None);
    }
}
