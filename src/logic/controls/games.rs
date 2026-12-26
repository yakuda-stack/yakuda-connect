use crate::logic::controls::manifest;
use crate::logic::controls::openxr::link;
use crate::logic::games::prefix::Prefix;
use crate::logic::games::{my_games, scan, shortcuts};
use crate::logic::mods::{list, zip_mod};
use crate::logic::tools::{catalog, steam};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};

const NAMES: [&str; 4] = ["actions.json", "action_manifest.json", "vr_actions.json", "steamvr_actions.json"];
const UNREAL_NAME: &str = "steamvr_manifest.json";
const MANUAL_FILE: &str = ".config/yakuda-connect-rust/controls_manifests.json";
const PREFIX_DIRS: [&str; 5] = ["AppData/Local", "AppData/LocalLow", "AppData/Roaming", "Documents", "Saved Games"];
const NO_SEARCH: [&str; 14] = ["/", "/usr", "/usr/bin", "/usr/local", "/usr/local/bin", "/bin", "/opt", "/home", "/tmp", "/var", "/etc", "/mnt", "/media", "/run"];
const STEAM_DEPTH: usize = 8;
const PREFIX_DEPTH: usize = 7;
const PREFIX_FOLDERS: usize = 8000;
const OTHER_FOLDERS: usize = 4000;

#[derive(Clone, Debug)]
pub struct ControlGame {
    pub id: String,
    pub name: String,
    pub folder: PathBuf,
    pub actions: Option<PathBuf>,
    pub manual: bool,
    pub modded: bool,
    pub app: Option<String>,
}

pub fn all(running: &HashMap<i32, String>) -> Vec<ControlGame> {
    let vr: HashMap<String, String> = scan::scan().into_iter().map(|game| (game.appid, game.name)).collect();
    let chosen = chosen();
    let mut games = Vec::new();
    let mut known = HashSet::new();

    for app in steam::installed_apps() {
        let is_vr = vr.contains_key(&app.appid);
        let picked = chosen.contains_key(&app.appid);
        let modded = list::is_flat(&app.appid) && (is_vr || zip_mod::installed(&app.appid));
        if catalog::all().any(|tool| tool.steam_appid == app.appid) {
            continue;
        }
        known.insert(app.appid.clone());
        let actions = find(&app.dir, STEAM_DEPTH, usize::MAX).or_else(|| if is_vr || modded { in_prefix(&app.appid) } else { None });
        if actions.is_some() || is_vr || modded || picked {
            games.push(ControlGame { id: app.appid, name: app.name, folder: app.dir, actions, manual: false, modded, app: None });
        }
    }
    for (appid, name) in vr.into_iter().filter(|(appid, _)| !known.contains(appid)) {
        let Some((start, exe)) = shortcuts::location(&appid) else { continue; };
        let folder = game_folder(&start, &exe).unwrap_or_default();
        let actions = find(&folder, STEAM_DEPTH, OTHER_FOLDERS).or_else(|| in_prefix(&appid));
        games.push(ControlGame { id: appid, name, folder, actions, manual: false, modded: false, app: None });
    }
    for own in my_games::own() {
        let folder = game_folder("", &own.exe.to_string_lossy()).unwrap_or_default();
        let actions = find(&folder, STEAM_DEPTH, OTHER_FOLDERS);
        games.push(ControlGame { id: own.id, name: own.name, folder, actions, manual: false, modded: false, app: None });
    }
    for game in &mut games {
        if let Some(path) = chosen.get(&game.id).filter(|path| path.is_file()) {
            set_actions(game, path.clone());
        }
    }
    link::attach(&mut games, running);
    games
}

pub fn choose(game: &mut ControlGame, path: PathBuf) -> bool {
    let mut files = chosen();
    files.insert(game.id.clone(), path.clone());
    let saved = save(&files);
    if saved {
        set_actions(game, path);
    }
    saved
}

pub fn forget_choice(id: &str) -> bool {
    let mut files = chosen();
    files.remove(id);
    save(&files)
}

fn set_actions(game: &mut ControlGame, path: PathBuf) {
    if game.folder.as_os_str().is_empty() {
        game.folder = path.parent().unwrap_or(Path::new("")).into();
    }
    game.actions = Some(path);
    game.manual = true;
}

fn find(folder: &Path, max_depth: usize, max_folders: usize) -> Option<PathBuf> {
    if folder.as_os_str().is_empty() {
        return None;
    }
    let mut queue = VecDeque::from([(folder.to_path_buf(), 0)]);
    let mut seen = 0;
    while let Some((dir, depth)) = queue.pop_front() {
        seen += 1;
        if seen > max_folders {
            return None;
        }
        let Ok(entries) = fs::read_dir(&dir) else { continue; };
        let mut folders = Vec::new();
        let mut files = Vec::new();
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else { continue; };
            if kind.is_dir() {
                folders.push(entry.path());
            } else {
                files.push(entry.path());
            }
        }
        if let Some(found) = files.into_iter().find(|file| is_action_file(file)) {
            return Some(found);
        }
        if depth < max_depth {
            folders.sort();
            queue.extend(folders.into_iter().map(|folder| (folder, depth + 1)));
        }
    }
    None
}

fn is_action_file(file: &Path) -> bool {
    let name = file.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    (NAMES.contains(&name.as_str()) || name == UNREAL_NAME) && manifest::is_manifest(file)
}

fn in_prefix(appid: &str) -> Option<PathBuf> {
    let user = Prefix::find(appid)?.user();
    PREFIX_DIRS.iter().find_map(|dir| find(&user.join(dir), PREFIX_DEPTH, PREFIX_FOLDERS))
}

fn game_folder(start: &str, exe: &str) -> Option<PathBuf> {
    let home = home();
    let clean = |text: &str| PathBuf::from(text.trim().trim_matches(['"', '\'']));
    let exe = clean(exe);
    [clean(start), exe.parent().unwrap_or(Path::new("")).into()]
    .into_iter()
    .filter(|dir| dir.is_absolute())
    .filter_map(|dir| fs::canonicalize(dir).ok())
    .find(|dir| dir.is_dir() && *dir != home && !NO_SEARCH.iter().any(|no| dir.as_path() == Path::new(no)))
}

fn chosen() -> HashMap<String, PathBuf> {
    fs::read_to_string(home().join(MANUAL_FILE)).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

fn save(files: &HashMap<String, PathBuf>) -> bool {
    let path = home().join(MANUAL_FILE);
    let part = path.with_extension("json.part");
    let write = || {
        fs::create_dir_all(path.parent().unwrap_or(Path::new("/")))?;
        fs::write(&part, serde_json::to_string_pretty(files)?)?;
        fs::rename(&part, &path)
    };
    write().is_ok()
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_action_file() {
        let dir = std::env::temp_dir().join(format!("yakuda-controls-games-{}", std::process::id()));
        let deep = dir.join("Game_Data/StreamingAssets/SteamVR");
        let write = |path: PathBuf, text: &str| fs::create_dir_all(path.parent().unwrap_or(&dir)).and_then(|()| fs::write(&path, text)).unwrap_or_else(|err| panic!("{err}"));
        write(dir.join("Config/steamvr_manifest.json"), r#"{"other":1}"#);
        write(dir.join("actions.json"), r#"[1, 2]"#);
        write(deep.join("actions.json"), r#"{"actions":[],"action_sets":[]}"#);
        assert_eq!(find(&dir, STEAM_DEPTH, usize::MAX), Some(deep.join("actions.json")));
        assert_eq!(find(&dir, 1, usize::MAX), None);
        assert_eq!(find(&dir, STEAM_DEPTH, 2), None);
        write(dir.join("Config/steamvr_manifest.json"), r#"{"actions":[]}"#);
        assert_eq!(find(&dir, STEAM_DEPTH, usize::MAX), Some(dir.join("Config/steamvr_manifest.json")));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn never_searches_system_folders() {
        assert_eq!(game_folder("\"/usr/bin/\"", "/usr/bin/heroic"), None);
        assert_eq!(game_folder("", "relative/game.exe"), None);
        assert_eq!(game_folder("", "/usr/lib/game.sh"), fs::canonicalize("/usr/lib").ok());
    }
}
