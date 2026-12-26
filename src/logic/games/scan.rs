use crate::logic::games::{appinfo, my_games, shortcuts, vr_files};
use crate::logic::mods::list;
use crate::logic::tools::{catalog, steam};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const GAMES_FILE: &str = ".config/yakuda-connect-rust/games.json";
const CHECK_VERSION: u32 = 1;

#[derive(Clone, Serialize, Deserialize)]
pub struct Game {
    pub appid: String,
    pub name: String,
}

#[derive(Clone, Serialize, Deserialize)]
struct FileCheck {
    stamp: String,
    vr: bool,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    check_version: u32,
    games: Vec<Game>,
    file_checks: HashMap<String, FileCheck>,
}

pub fn saved() -> Vec<Game> {
    let mut games = load().games;
    games.retain(|game| !in_tools_tab(&game.appid));
    games
}

pub fn candidates() -> Vec<Game> {
    let installed = steam::installed_apps().into_iter().map(|app| Game { appid: app.appid, name: app.name });
    let others = shortcuts::all().into_iter().map(|game| Game { appid: game.appid, name: game.name });
    let mut games: Vec<Game> = installed.chain(others).filter(|game| !in_tools_tab(&game.appid)).collect();
    games.sort_by_key(|game| game.name.to_lowercase());
    games
}

pub fn remember(game: &Game) {
    let mut known = load();
    if known.games.iter().all(|old| old.appid != game.appid) {
        known.games.push(game.clone());
        save(&known);
    }
}

pub fn forget(appid: &str) {
    let mut known = load();
    known.games.retain(|game| game.appid != appid);
    save(&known);
}

pub fn scan() -> Vec<Game> {
    let apps = steam::installed_apps();
    let appids: HashSet<String> = apps.iter().map(|app| app.appid.clone()).collect();
    let tags = appinfo::tags(&appids);
    let added = my_games::from_steam();
    let mut known = load();
    if known.check_version != CHECK_VERSION {
        known.file_checks.clear();
    }

    let mut games = Vec::new();
    let mut file_checks = HashMap::new();
    for app in apps {
        if added.contains(&app.appid) || (list::is_flat(&app.appid) && list::ready(&app.appid)) {
            games.push(Game { appid: app.appid, name: app.name });
            continue;
        }
        let tag = tags.get(&app.appid);
        if tag.is_some_and(|tag| !tag.playable) || in_tools_tab(&app.appid) {
            continue;
        }
        let vr = tag.is_some_and(|tag| tag.vr) || {
            let check = check_files(&app.dir, known.file_checks.remove(&app.appid));
            let vr = check.as_ref().is_some_and(|check| check.vr);
            if let Some(check) = check {
                file_checks.insert(app.appid.clone(), check);
            }
            vr
        };
        if vr {
            games.push(Game { appid: app.appid, name: app.name });
        }
    }
    games.extend(my_games::steam_shortcuts());
    save(&Saved { check_version: CHECK_VERSION, games: games.clone(), file_checks });
    games
}

fn in_tools_tab(appid: &str) -> bool {
    catalog::all().any(|tool| tool.steam_appid == appid)
}

fn check_files(dir: &Path, known: Option<FileCheck>) -> Option<FileCheck> {
    let changed = fs::metadata(dir).ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    let stamp = format!("{}:{}", changed.as_nanos(), dir.display());
    known
    .filter(|check| check.stamp == stamp)
    .or_else(|| Some(FileCheck { vr: vr_files::looks_like_vr(dir), stamp }))
}

fn load() -> Saved {
    fs::read_to_string(file_path()).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

fn save(saved: &Saved) {
    let path = file_path();
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string_pretty(saved) {
        let _ = fs::write(path, text);
    }
}

fn file_path() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(GAMES_FILE)
}
