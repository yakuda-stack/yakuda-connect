use crate::logic::games::backup::{self, Reason};
use crate::logic::games::prefix::Prefix;
use crate::logic::games::{all_backups, appinfo, pictures, shortcuts};
use crate::logic::system::i18n::tr;
use crate::logic::system::log;
use crate::logic::tools::steam;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const PREFIXES: &str = "compatdata";
const SHADERS: &str = "shadercache";
const LIBRARY_FILES: [&str; 2] = ["steamapps/libraryfolders.vdf", "config/libraryfolders.vdf"];
const BLOCK: u64 = 512;

pub struct Game {
    pub appid: String,
    pub name: Option<String>,
    pub bytes: u64,
    pub last_used: Option<SystemTime>,
    prefixes: Vec<PathBuf>,
    shaders: Vec<PathBuf>,
}

pub struct Found {
    pub games: Vec<Game>,
    pub shaders: Vec<PathBuf>,
    pub skipped: usize,
}

pub enum Problem {
    Missing(Vec<PathBuf>),
    Installed,
    Failed(String),
}

impl Game {
    pub fn title(&self) -> String {
        format!("{} ({})", self.name.clone().unwrap_or_else(|| tr("cleanup_unknown_game")), self.appid)
    }

    pub fn used(&self) -> String {
        let date = self.last_used.map(log::date).and_then(|date| date.split(',').next().map(str::to_string)).unwrap_or_else(|| "?".into());
        tr("cleanup_last_used").replace("{date}", &date)
    }
}

impl From<io::Error> for Problem {
    fn from(err: io::Error) -> Self {
        Problem::Failed(err.to_string())
    }
}

pub fn find() -> Result<Found, Problem> {
    let mut found = search(&libraries(&steam::roots())?)?;
    let appids: HashSet<String> = found.games.iter().map(|game| game.appid.clone()).collect();
    let mut names = appinfo::names(&appids);
    for game in &mut found.games {
        game.name = names.remove(&game.appid).filter(|name| !name.trim().is_empty());
    }
    Ok(found)
}

fn search(libraries: &[PathBuf]) -> Result<Found, Problem> {
    let installed = installed(libraries)?;
    let prefixes = app_dirs(libraries, PREFIXES);
    let mut shaders = app_dirs(libraries, SHADERS);
    let skipped = prefixes.keys().filter(|appid| shortcuts::is_shortcut(appid)).count();
    shaders.retain(|appid, _| !installed.contains(appid) && !foreign(appid));
    let mut games = Vec::new();
    for (appid, prefixes) in prefixes {
        if installed.contains(&appid) || foreign(&appid) {
            continue;
        }
        let shaders = shaders.remove(&appid).unwrap_or_default();
        games.push(Game {
            name: None,
            bytes: prefixes.iter().chain(&shaders).map(|dir| dir_size(dir)).sum(),
            last_used: prefixes.iter().filter_map(|dir| last_used(dir)).max(),
            appid,
            prefixes,
            shaders,
        });
    }
    games.sort_by_key(|game| std::cmp::Reverse(game.bytes));
    Ok(Found { games, shaders: shaders.into_values().flatten().collect(), skipped })
}

pub fn saves(game: &Game) -> io::Result<(usize, u64)> {
    let mut total = (0, 0);
    for prefix in game.prefixes.iter().filter_map(|dir| Prefix::at(dir)) {
        let (files, bytes) = backup::estimate(&prefix)?;
        total = (total.0 + files, total.1 + bytes);
    }
    Ok(total)
}

pub fn save(game: &Game) -> io::Result<PathBuf> {
    for dir in &game.prefixes {
        let Some(prefix) = Prefix::at(dir) else { continue; };
        let version = fs::read_to_string(dir.join("version")).unwrap_or_default();
        backup::create(&game.appid, &prefix, Reason::Delete, version.lines().next().unwrap_or_default())?;
    }
    if let Some(newest) = backup::list(&game.appid).first() {
        all_backups::stop_asking(&game.appid, &newest.id);
    }
    Ok(backup::root().join(&game.appid))
}

pub fn delete(game: &Game) -> Result<(), Problem> {
    if installed(&libraries(&steam::roots())?)?.contains(&game.appid) {
        return Err(Problem::Installed);
    }
    for prefix in game.prefixes.iter().filter_map(|dir| Prefix::at(dir)) {
        pictures::rescue(&game.appid, &prefix)?;
    }
    for dir in game.prefixes.iter().chain(&game.shaders) {
        remove(dir)?;
    }
    Ok(())
}

pub fn delete_shaders(dirs: &[PathBuf]) -> Result<(u64, usize), Problem> {
    let installed = installed(&libraries(&steam::roots())?)?;
    let (mut freed, mut failed) = (0, 0);
    for dir in dirs {
        if dir.file_name().is_some_and(|name| installed.contains(name.to_string_lossy().as_ref())) {
            continue;
        }
        let bytes = dir_size(dir);
        match remove(dir) {
            Ok(()) => freed += bytes,
            Err(_) => failed += 1,
        }
    }
    Ok((freed, failed))
}

pub fn size_text(bytes: u64) -> String {
    let mut value = bytes as f64;
    for unit in ["B", "KB", "MB"] {
        if value < 1024.0 {
            return format!("{value:.0} {unit}");
        }
        value /= 1024.0;
    }
    format!("{value:.1} GB")
}

pub fn size_of(dirs: &[PathBuf]) -> u64 {
    dirs.iter().map(|dir| dir_size(dir)).sum()
}

fn libraries(roots: &[PathBuf]) -> Result<Vec<PathBuf>, Problem> {
    let mut dirs = Vec::new();
    let mut missing = BTreeSet::new();
    for root in roots {
        dirs.push(root.join("steamapps"));
        for file in LIBRARY_FILES.map(|file| root.join(file)) {
            let text = match fs::read_to_string(&file) {
                Ok(text) => text,
                Err(err) if err.kind() == io::ErrorKind::NotFound => continue,
                Err(_) => {
                    missing.insert(file);
                    continue;
                }
            };
            for library in steam::library_paths(&text).map(|path| Path::new(path).join("steamapps")) {
                if library.is_dir() {
                    dirs.push(library);
                } else {
                    missing.insert(library);
                }
            }
        }
    }
    if !missing.is_empty() {
        return Err(Problem::Missing(missing.into_iter().collect()));
    }
    Ok(unique(dirs))
}

fn installed(libraries: &[PathBuf]) -> Result<HashSet<String>, Problem> {
    let mut appids = HashSet::new();
    for library in libraries {
        let entries = fs::read_dir(library).map_err(|_| Problem::Missing(vec![library.clone()]))?;
        for entry in entries {
            let name = entry.map_err(|_| Problem::Missing(vec![library.clone()]))?.file_name().to_string_lossy().to_string();
            if let Some(appid) = name.strip_prefix("appmanifest_").and_then(|rest| rest.strip_suffix(".acf")) {
                appids.insert(appid.to_string());
            }
        }
    }
    Ok(appids)
}

fn app_dirs(libraries: &[PathBuf], kind: &str) -> BTreeMap<String, Vec<PathBuf>> {
    let mut found: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
    for base in unique(libraries.iter().map(|library| library.join(kind)).collect()) {
        let Ok(entries) = fs::read_dir(base) else { continue; };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if is_appid(&name) && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                found.entry(name).or_default().push(entry.path());
            }
        }
    }
    found
}

fn unique(dirs: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    dirs.into_iter().filter(|dir| dir.canonicalize().is_ok_and(|real| real.is_dir() && seen.insert(real))).collect()
}

fn is_appid(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_digit()) && name.bytes().any(|byte| byte != b'0')
}

fn foreign(appid: &str) -> bool {
    appid.parse::<u32>().is_err() || shortcuts::is_shortcut(appid) || steam::is_tool(appid, "")
}

fn dir_size(dir: &Path) -> u64 {
    add_size(dir, &mut HashSet::new())
}

fn add_size(dir: &Path, seen: &mut HashSet<(u64, u64)>) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else { return 0; };
    entries
    .flatten()
    .filter_map(|entry| Some((entry.path(), entry.metadata().ok()?)))
    .map(|(path, meta)| {
        if meta.is_dir() {
            add_size(&path, seen)
        } else if meta.nlink() > 1 && !seen.insert((meta.dev(), meta.ino())) {
            0
        } else {
            meta.blocks() * BLOCK
        }
    })
    .sum()
}

fn last_used(dir: &Path) -> Option<SystemTime> {
    [dir.join("pfx/user.reg"), dir.to_path_buf()].iter().find_map(|path| fs::metadata(path).ok()?.modified().ok())
}

fn remove(dir: &Path) -> io::Result<()> {
    let kind = dir.parent().and_then(Path::file_name).unwrap_or_default();
    let name = dir.file_name().unwrap_or_default().to_string_lossy();
    if (kind != PREFIXES && kind != SHADERS) || !is_appid(&name) || !fs::symlink_metadata(dir)?.is_dir() {
        return Err(io::Error::other(format!("{}?", dir.display())));
    }
    fs::remove_dir_all(dir).inspect(|()| log::info(format!("deleted: {}", dir.display()))).inspect_err(|err| log::warn(format!("{}: {err}", dir.display())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn steam(name: &str) -> io::Result<PathBuf> {
        let root = std::env::temp_dir().join(format!("yakuda-leftovers-{name}-{}", std::process::id()));
        for dir in ["compatdata/100/pfx", "compatdata/200/pfx", "compatdata/0", "compatdata/2147483999/pfx", "compatdata/1070560", "compatdata/99999999999", "shadercache/200", "shadercache/300", "shadercache/100"] {
            fs::create_dir_all(root.join("steamapps").join(dir))?;
        }
        fs::write(root.join("steamapps/appmanifest_100.acf"), "")?;
        fs::write(root.join("steamapps/compatdata/200/pfx/user.reg"), "x".repeat(9000))?;
        symlink(root.join("steamapps/compatdata/200"), root.join("steamapps/compatdata/400"))?;
        Ok(root)
    }

    #[test]
    fn offers_only_what_belongs_to_removed_games() -> io::Result<()> {
        let root = steam("find")?;
        let found = libraries(&[root.clone(), root.join("nothing")]).and_then(|dirs| search(&dirs)).unwrap_or(Found { games: Vec::new(), shaders: Vec::new(), skipped: 0 });
        assert_eq!(found.games.iter().map(|game| game.appid.as_str()).collect::<Vec<_>>(), ["200"]);
        assert!(found.games[0].bytes >= 9000 && found.games[0].shaders.len() == 1);
        assert_eq!(found.shaders, [root.join("steamapps/shadercache/300")]);
        assert_eq!(found.skipped, 1);
        fs::remove_dir_all(root)
    }

    #[test]
    fn a_missing_drive_stops_everything() -> io::Result<()> {
        let root = steam("missing")?;
        fs::write(root.join("steamapps/libraryfolders.vdf"), "\"path\"\t\t\"/mnt/not/there\"\n")?;
        assert!(matches!(libraries(std::slice::from_ref(&root)), Err(Problem::Missing(dirs)) if dirs == [PathBuf::from("/mnt/not/there/steamapps")]));
        fs::remove_dir_all(root)
    }

    #[test]
    fn removes_nothing_outside_the_two_folders() -> io::Result<()> {
        let root = steam("remove")?;
        assert!(remove(&root.join("steamapps")).is_err());
        assert!(remove(&root.join("steamapps/compatdata/400")).is_err());
        assert!(remove(&root.join("steamapps/compatdata/0")).is_err());
        assert!(remove(&root.join("steamapps/compatdata/200")).is_ok());
        assert!(!root.join("steamapps/compatdata/200").exists());
        fs::remove_dir_all(root)
    }
}
