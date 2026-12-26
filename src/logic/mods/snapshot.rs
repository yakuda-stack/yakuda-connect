use crate::logic::games::all_backups;
use crate::logic::games::prefix::Prefix;
use crate::logic::games::{dead_space, steam_config};
use crate::logic::mods::{jedi, list, zip_mod};
use crate::logic::system::shell;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};

const DIR: &str = ".config/yakuda-connect-rust/backups/mods";
const META: &str = "snapshot.json";
const STATE: &str = "state.json";
const GAME: &str = "game";
const SAVES: &str = "saves";
const STEAM: &str = "steam";
const BS_MANAGER: &str = "bsmanager";
const BS_SAVES: &str = "AppData/LocalLow/Hyperbolic Magnetism";
const BS_USER: &str = "SharedContent/compatdata/pfx/drive_c/users/steamuser";
const BS_SHARED: &str = "SharedContent/Playlists";
const BS_FOLDERS: [&str; 2] = ["UserData", "Playlists"];
const X4_SAVES: &str = ".config/EgoSoft/X4";
const SKIP_DIRS: [&str; 3] = ["logs", "replays", "cache"];
const PART: &str = ".part";
const TYPES: [&str; 9] = ["exe", "dll", "so", "ini", "cfg", "json", "xml", "bat", "x86_64"];
const MAX_SIZE: u64 = 100_000_000;
const CYBERPUNK_SAVES: &str = "Saved Games/CD Projekt Red/Cyberpunk 2077";
const DEAD_SPACE_SAVES: &str = "AppData/Local/Electronic Arts";

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Reason {
    Before,
    Manual,
    Restore,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Snapshot {
    #[serde(skip)]
    pub id: String,
    pub reason: Reason,
    pub proton: Option<String>,
    pub options: String,
    pub files: usize,
    pub bytes: u64,
    sizes: HashMap<String, u64>,
}

struct Area {
    name: String,
    dir: PathBuf,
}

#[derive(Default, Serialize, Deserialize)]
struct Tracking {
    before: String,
    added: Option<BTreeSet<String>>,
}

pub fn list(appid: &str) -> Vec<Snapshot> {
    let Ok(entries) = fs::read_dir(dir(appid)) else { return Vec::new(); };
    let mut list: Vec<Snapshot> = entries.flatten().filter_map(|entry| load(appid, &entry.file_name().to_string_lossy())).collect();
    list.sort_by(|a, b| b.id.cmp(&a.id));
    list
}

pub fn before(appid: &str) -> Option<String> {
    tracking(appid).map(|tracking| tracking.before)
}

pub fn begin(appid: &str) -> io::Result<()> {
    if tracking(appid).is_some() {
        return Ok(());
    }
    let before = create(appid, Reason::Before)?;
    save_tracking(appid, &Tracking { before, added: None })
}

pub fn note_added(appid: &str) -> io::Result<()> {
    let Some(mut tracking) = tracking(appid).filter(|tracking| tracking.added.is_none()) else { return Ok(()); };
    tracking.added = Some(new_files(appid, &tracking.before)?);
    save_tracking(appid, &tracking)
}

pub fn protect(appid: &str, files: &[String]) -> io::Result<()> {
    let Some(mut tracking) = tracking(appid) else { return Ok(()); };
    let before = load(appid, &tracking.before).ok_or_else(|| io::Error::other("no backup"))?;
    let game = game_dir(appid)?;
    let saved = dir(appid).join(&tracking.before).join(GAME);
    let mut added = tracking.added.take().unwrap_or_default();
    for file in files {
        if !before.sizes.contains_key(file) {
            added.insert(file.clone());
        } else if !saved.join(file).exists() && game.join(file).is_file() {
            copy(&game.join(file), &saved.join(file))?;
        }
    }
    tracking.added = Some(added);
    save_tracking(appid, &tracking)
}

pub fn added(appid: &str) -> usize {
    let Some(tracking) = tracking(appid) else { return 0; };
    tracking.added.map_or_else(|| new_files(appid, &tracking.before).map_or(0, |files| files.len()), |files| files.len())
}

pub fn create(appid: &str, reason: Reason) -> io::Result<String> {
    let areas = areas(appid)?;
    let options = match steam_config::launch_options(appid) {
        Some(options) => options,
        None if list::has_setup(appid) => return Err(io::Error::other("no steam config")),
        None => String::new(),
    };
    let root = dir(appid);
    fs::create_dir_all(&root)?;
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700))?;
    let stamp = shell::run("date", &["+%Y-%m-%d_%H-%M-%S"]).trim().to_string();
    if stamp.is_empty() {
        return Err(io::Error::other("no date"));
    }
    let id = (1..100)
    .map(|count| if count == 1 { stamp.clone() } else { format!("{stamp}_{count}") })
    .find(|id| !root.join(id).exists())
    .ok_or_else(|| io::Error::other("no free name"))?;
    let part = root.join(format!("{id}{PART}"));
    let meta = Snapshot { id: id.clone(), reason, proton: steam_config::proton(appid), options, files: 0, bytes: 0, sizes: HashMap::new() };
    let result = fill(&part, &areas, meta).and_then(|()| fs::rename(&part, root.join(&id)));
    if result.is_err() {
        let _ = fs::remove_dir_all(part);
    } else {
        all_backups::remember_name(&root, appid);
    }
    result.map(|()| id)
}

pub fn restore(appid: &str, id: &str) -> io::Result<()> {
    let source = dir(appid).join(id);
    areas(appid)?.iter().try_for_each(|area| copy_all(&source.join(&area.name), &area.dir))
}

pub fn restore_settings(appid: &str, id: &str) -> bool {
    load(appid, id).is_some_and(|snapshot| {
        (steam_config::proton(appid) == snapshot.proton || steam_config::set_proton(appid, snapshot.proton.as_deref()))
        && steam_config::set_launch_options(appid, &snapshot.options)
    })
}

pub fn remove_mod(appid: &str) -> io::Result<usize> {
    note_added(appid)?;
    let tracking = tracking(appid).ok_or_else(|| io::Error::other("no backup"))?;
    let before = load(appid, &tracking.before).ok_or_else(|| io::Error::other("no backup"))?;
    let game = game_dir(appid)?;
    clean(&game, &tracking.added.unwrap_or_default())?;
    copy_all(&dir(appid).join(&tracking.before).join(GAME), &game)?;
    remove_own_dirs(&game, zip_mod::own_dirs(appid), &before)?;
    zip_mod::forget_version(appid);
    jedi::remove_runtime(appid)?;
    let now = sizes(&game)?;
    Ok(before.sizes.iter().filter(|(path, size)| now.get(*path) != Some(size)).count())
}

pub fn forget_mod(appid: &str) {
    let _ = fs::remove_file(dir(appid).join(STATE));
}

pub fn folder(appid: &str, id: &str) -> Option<PathBuf> {
    load(appid, id).map(|_| dir(appid).join(id))
}

pub fn delete(appid: &str, id: &str) -> io::Result<()> {
    if before(appid).as_deref() == Some(id) || !list(appid).iter().any(|snapshot| snapshot.id == id) {
        return Err(io::Error::other("not allowed"));
    }
    fs::remove_dir_all(dir(appid).join(id))
}

pub fn delete_original(appid: &str, id: &str) -> io::Result<()> {
    if before(appid).as_deref() == Some(id) {
        forget_mod(appid);
    }
    delete(appid, id)
}

fn fill(target: &Path, areas: &[Area], mut meta: Snapshot) -> io::Result<()> {
    fs::create_dir_all(target)?;
    for area in areas.iter().filter(|area| area.dir.is_dir()) {
        let game = area.name == GAME;
        for (path, size) in walk(&area.dir)? {
            if if game { wanted(&path, size) } else { is_save(&path) } {
                copy(&area.dir.join(&path), &target.join(&area.name).join(&path))?;
                meta.files += 1;
                meta.bytes += size;
            }
            if game {
                meta.sizes.insert(path.to_string_lossy().into(), size);
            }
        }
    }
    if meta.files == 0 {
        return Err(io::ErrorKind::NotFound.into());
    }
    fs::write(target.join(META), serde_json::to_string_pretty(&meta)?)
}

fn is_save(path: &Path) -> bool {
    let skipped = path.parent().is_some_and(|dir| dir.components().any(|part| SKIP_DIRS.contains(&part.as_os_str().to_string_lossy().to_lowercase().as_str())));
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    !skipped && !name.ends_with(".log") && !jedi::is_runtime(&name)
}

fn wanted(path: &Path, size: u64) -> bool {
    size <= MAX_SIZE && path.extension().is_some_and(|end| TYPES.contains(&end.to_string_lossy().to_lowercase().as_str()))
}

fn new_files(appid: &str, before: &str) -> io::Result<BTreeSet<String>> {
    let before = load(appid, before).ok_or_else(|| io::Error::other("no backup"))?;
    Ok(sizes(&game_dir(appid)?)?.into_keys().filter(|path| !before.sizes.contains_key(path)).collect())
}

fn sizes(dir: &Path) -> io::Result<HashMap<String, u64>> {
    Ok(walk(dir)?.into_iter().map(|(path, size)| (path.to_string_lossy().into(), size)).collect())
}

fn clean(dir: &Path, files: &BTreeSet<String>) -> io::Result<()> {
    for file in files {
        let path = Path::new(file);
        if !path.components().all(|part| matches!(part, Component::Normal(_))) {
            return Err(io::Error::other("bad path"));
        }
        match fs::remove_file(dir.join(path)) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(err),
            _ => {}
        }
        for parent in path.ancestors().skip(1).filter(|parent| !parent.as_os_str().is_empty()) {
            if fs::remove_dir(dir.join(parent)).is_err() {
                break;
            }
        }
    }
    Ok(())
}

fn remove_own_dirs(game: &Path, dirs: &[String], before: &Snapshot) -> io::Result<()> {
    for dir in dirs {
        let path = zip_mod::real_path(game, dir);
        let start = format!("{}/", dir.to_lowercase());
        if path.is_dir() && !before.sizes.keys().any(|file| file.to_lowercase().starts_with(&start)) {
            fs::remove_dir_all(path)?;
        }
    }
    Ok(())
}

fn copy_all(from: &Path, to: &Path) -> io::Result<()> {
    if !from.is_dir() {
        return Ok(());
    }
    for (path, _) in walk(from)? {
        let target = to.join(&path);
        let part = PathBuf::from(format!("{}.yakuda{PART}", target.display()));
        copy(&from.join(&path), &part)?;
        fs::rename(part, target)?;
    }
    Ok(())
}

fn copy(from: &Path, to: &Path) -> io::Result<()> {
    if let Some(dir) = to.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::copy(from, to).map(|_| ())
}

fn walk(root: &Path) -> io::Result<Vec<(PathBuf, u64)>> {
    let mut files = Vec::new();
    let mut open = vec![PathBuf::new()];
    while let Some(dir) = open.pop() {
        for entry in fs::read_dir(root.join(&dir))? {
            let entry = entry?;
            let meta = entry.metadata()?;
            let path = dir.join(entry.file_name());
            if meta.is_dir() {
                open.push(path);
            } else if meta.is_file() {
                files.push((path, meta.len()));
            }
        }
    }
    Ok(files)
}

fn areas(appid: &str) -> io::Result<Vec<Area>> {
    let area = |name: &str, dir: PathBuf| Area { name: name.into(), dir };
    let game = game_dir(appid)?;
    let prefix = Prefix::find(appid).map(|prefix| prefix.user());
    Ok(match appid {
        list::BEAT_SABER => {
            let mut areas: Vec<Area> = prefix.map(|user| area(SAVES, user.join(BS_SAVES))).into_iter().collect();
            areas.extend(BS_FOLDERS.map(|folder| area(&format!("{STEAM}/{folder}"), game.join(folder))));
            if let Some(dir) = list::bs_dirs().first() {
                areas.push(area(&format!("{BS_MANAGER}/{SAVES}"), dir.join(BS_USER).join(BS_SAVES)));
                areas.push(area(&format!("{BS_MANAGER}/shared"), dir.join(BS_SHARED)));
            }
            for version in list::instances() {
                let name = version.file_name().unwrap_or_default().to_string_lossy().to_string();
                areas.extend(BS_FOLDERS.map(|folder| area(&format!("{BS_MANAGER}/versions/{name}/{folder}"), version.join(folder))));
            }
            without_doubles(areas)
        }
        list::X4 => vec![area(SAVES, PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(X4_SAVES))],
        dead_space::APPID => std::iter::once(area(GAME, game)).chain(prefix.map(|user| area(SAVES, user.join(DEAD_SPACE_SAVES)))).collect(),
        zip_mod::CYBERPUNK => std::iter::once(area(GAME, game)).chain(prefix.map(|user| area(SAVES, user.join(CYBERPUNK_SAVES)))).collect(),
        zip_mod::PORTAL | zip_mod::PORTAL_2 => {
            let saves = zip_mod::real_path(&game, if appid == zip_mod::PORTAL { "portal/SAVE" } else { "portal2/SAVE" });
            vec![area(GAME, game), area(SAVES, saves)]
        }
        _ => std::iter::once(area(GAME, game)).chain(jedi::home(appid).map(|home| area(SAVES, home))).collect(),
    })
}

fn without_doubles(areas: Vec<Area>) -> Vec<Area> {
    let mut known = HashSet::new();
    areas.into_iter().filter(|area| fs::canonicalize(&area.dir).map_or(true, |dir| known.insert(dir))).collect()
}

fn game_dir(appid: &str) -> io::Result<PathBuf> {
    list::game_dir(appid).ok_or_else(|| io::Error::other("no game"))
}

fn load(appid: &str, id: &str) -> Option<Snapshot> {
    if id.ends_with(PART) {
        return None;
    }
    let text = fs::read_to_string(dir(appid).join(id).join(META)).ok()?;
    Some(Snapshot { id: id.into(), ..serde_json::from_str(&text).ok()? })
}

fn tracking(appid: &str) -> Option<Tracking> {
    let tracking: Tracking = serde_json::from_str(&fs::read_to_string(dir(appid).join(STATE)).ok()?).ok()?;
    load(appid, &tracking.before).map(|_| tracking)
}

fn save_tracking(appid: &str, tracking: &Tracking) -> io::Result<()> {
    fs::write(dir(appid).join(STATE), serde_json::to_string_pretty(tracking)?)
}

pub fn root() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(DIR)
}

fn dir(appid: &str) -> PathBuf {
    root().join(appid)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(dir: &Path, path: &str, text: &str) {
        let path = dir.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn only_new_files_go_and_originals_return() {
        let root = std::env::temp_dir().join(format!("yakuda-mods-{}", std::process::id()));
        let (game, backup) = (root.join("game"), root.join("backup"));
        put(&game, "Game.exe", "original");
        put(&game, "data/big.pak", "data");
        let meta = Snapshot { id: String::new(), reason: Reason::Before, proton: None, options: String::new(), files: 0, bytes: 0, sizes: HashMap::new() };
        fill(&backup, &[Area { name: GAME.into(), dir: game.clone() }], meta).unwrap();
        assert!(!backup.join("game/data/big.pak").exists());

        put(&game, "Game.exe", "changed");
        put(&game, "dsvr/sub/mod.dll", "mod");
        put(&game, "data/extra.dll", "mod");
        let old: Snapshot = serde_json::from_str(&fs::read_to_string(backup.join(META)).unwrap()).unwrap();
        let new: BTreeSet<String> = sizes(&game).unwrap().into_keys().filter(|path| !old.sizes.contains_key(path)).collect();
        assert_eq!(new.iter().map(String::as_str).collect::<Vec<_>>(), ["data/extra.dll", "dsvr/sub/mod.dll"]);
        clean(&game, &new).unwrap();
        copy_all(&backup.join(GAME), &game).unwrap();

        assert_eq!(sizes(&game).unwrap(), old.sizes);
        assert_eq!(fs::read_to_string(game.join("Game.exe")).unwrap(), "original");
        assert!(!game.join("dsvr").exists());
        assert!(clean(&game, &BTreeSet::from(["../x".into()])).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn saves_without_logs_and_replays() {
        assert!(is_save(Path::new("BeatSaberPlus/Config.json")));
        assert!(is_save(Path::new("LocalLeaderboards.dat")));
        assert!(!is_save(Path::new("BeatLeader/Replays/a.bsor")));
        assert!(!is_save(Path::new("Logs/_latest.txt")));
        assert!(!is_save(Path::new("Player.log")));
    }

    #[test]
    fn linked_folders_count_once() {
        let root = std::env::temp_dir().join(format!("yakuda-links-{}", std::process::id()));
        put(&root, "shared/a.bplist", "a");
        std::os::unix::fs::symlink(root.join("shared"), root.join("link")).unwrap();
        let areas = ["shared", "link", "missing"].map(|name| Area { name: name.into(), dir: root.join(name) });
        assert_eq!(without_doubles(areas.into()).iter().map(|area| area.name.as_str()).collect::<Vec<_>>(), ["shared", "missing"]);
        fs::remove_dir_all(root).unwrap();
    }
}
