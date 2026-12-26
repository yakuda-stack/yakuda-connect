use crate::logic::games::all_backups;
use crate::logic::config::settings;
use crate::logic::games::prefix::Prefix;
use crate::logic::games::registry;
use crate::logic::system::shell;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

pub const AUTO_OPTIMIZE: &str = "backup_auto_optimize";
pub const AUTO_PROTON: &str = "backup_auto_proton";
pub const AUTO_MODS: &str = "backup_auto_mods";
pub const CLEAN_OLD: &str = "backup_clean_old";
pub const ASK_GONE: &str = "backup_ask_gone";
const BACKUP_DIR: &str = ".config/yakuda-connect-rust/backups/games";
const META: &str = "backup.json";
const REGISTRY: &str = "registry.reg";
const FILES: &str = "files";
const PART: &str = ".part";
const SOURCES: [&str; 5] = ["AppData/LocalLow", "AppData/Roaming", "AppData/Local", "Documents", "Saved Games"];
const SKIP_PARTS: [&str; 2] = ["cache", "crash"];
const SKIP_DIRS: [&str; 5] = ["logs", "microsoft", "temp", "tmp", "tools"];
const SKIP_ENDINGS: [&str; 3] = [".log", ".dmp", ".tmp"];
const SKIP_STARTS: [&str; 1] = ["output_log_"];

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Reason {
    Manual,
    Change,
    Delete,
    Restore,
}

#[derive(Serialize, Deserialize)]
pub struct Backup {
    #[serde(skip)]
    pub id: String,
    pub reason: Reason,
    pub proton: String,
    pub files: usize,
    pub bytes: u64,
}

pub fn automatic(key: &str) -> bool {
    settings::get(key).as_deref() != Some("false")
}

pub fn list(appid: &str) -> Vec<Backup> {
    let Ok(entries) = fs::read_dir(game_dir(appid)) else { return Vec::new(); };
    let mut list: Vec<Backup> = entries
    .flatten()
    .filter_map(|entry| {
        let id = entry.file_name().to_string_lossy().to_string();
        let text = fs::read_to_string(entry.path().join(META)).ok().filter(|_| !id.ends_with(PART))?;
        Some(Backup { id, ..serde_json::from_str(&text).ok()? })
    })
    .collect();
    list.sort_by(|a, b| b.id.cmp(&a.id));
    list
}

pub fn estimate(prefix: &Prefix) -> io::Result<(usize, u64)> {
    let files = sources(prefix)?;
    let part = game_registry(prefix)?;
    let bytes = files.iter().map(|(_, size)| size).sum::<u64>() + part.len() as u64;
    Ok((files.len() + usize::from(!part.is_empty()), bytes))
}

pub fn create(appid: &str, prefix: &Prefix, reason: Reason, proton: &str) -> io::Result<()> {
    let root = game_dir(appid);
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
    let result = fill(&part, prefix, reason, proton).and_then(|()| fs::rename(&part, root.join(id)));
    if result.is_err() {
        let _ = fs::remove_dir_all(part);
    } else {
        all_backups::remember_name(&root, appid);
    }
    result
}

pub fn restore(appid: &str, id: &str, prefix: &Prefix) -> io::Result<()> {
    let dir = game_dir(appid).join(id);
    let mut files = Vec::new();
    walk(&dir.join(FILES), &mut files, &|_, _| true)?;
    let user = prefix.user();
    for (file, _) in files {
        let target = user.join(file.strip_prefix(dir.join(FILES)).map_err(io::Error::other)?);
        copy(&file, &target)?;
    }
    if let Ok(part) = fs::read(dir.join(REGISTRY)) {
        let path = prefix.registry();
        let merged = registry::merge(&fs::read(&path)?, &part);
        let temp = path.with_extension("reg.yakuda.part");
        fs::write(&temp, merged)?;
        fs::rename(temp, path)?;
    }
    Ok(())
}

pub fn folder(appid: &str, id: &str) -> Option<PathBuf> {
    Some(game_dir(appid).join(id)).filter(|dir| dir.join(META).is_file())
}

pub fn remove(appid: &str, id: &str) -> io::Result<()> {
    if !list(appid).iter().any(|backup| backup.id == id) {
        return Err(io::Error::other("unknown backup"));
    }
    fs::remove_dir_all(game_dir(appid).join(id))
}

fn fill(dir: &Path, prefix: &Prefix, reason: Reason, proton: &str) -> io::Result<()> {
    let user = prefix.user();
    let files = sources(prefix)?;
    fs::create_dir_all(dir)?;
    for (file, _) in &files {
        let target = dir.join(FILES).join(file.strip_prefix(&user).map_err(io::Error::other)?);
        copy(file, &target)?;
    }
    let part = game_registry(prefix)?;
    if !part.is_empty() {
        fs::write(dir.join(REGISTRY), &part)?;
    }
    let backup = Backup {
        id: String::new(),
        reason,
        proton: proton.into(),
        files: files.len() + usize::from(!part.is_empty()),
        bytes: files.iter().map(|(_, size)| size).sum::<u64>() + part.len() as u64,
    };
    fs::write(dir.join(META), serde_json::to_string_pretty(&backup)?)
}

fn sources(prefix: &Prefix) -> io::Result<Vec<(PathBuf, u64)>> {
    let mut files = Vec::new();
    for source in SOURCES {
        walk(&prefix.user().join(source), &mut files, &wanted)?;
    }
    Ok(files)
}

fn game_registry(prefix: &Prefix) -> io::Result<Vec<u8>> {
    match fs::read(prefix.registry()) {
        Ok(data) => Ok(registry::game_part(&data)),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(err) => Err(err),
    }
}

fn wanted(name: &str, dir: bool) -> bool {
    if dir {
        !SKIP_DIRS.contains(&name) && !SKIP_PARTS.iter().any(|part| name.contains(part))
    } else {
        !SKIP_ENDINGS.iter().any(|end| name.ends_with(end)) && !SKIP_STARTS.iter().any(|start| name.starts_with(start))
    }
}

fn walk(dir: &Path, files: &mut Vec<(PathBuf, u64)>, wanted: &dyn Fn(&str, bool) -> bool) -> io::Result<()> {
    if !fs::symlink_metadata(dir).is_ok_and(|meta| meta.is_dir()) {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let meta = entry.metadata()?;
        if !wanted(&entry.file_name().to_string_lossy().to_lowercase(), meta.is_dir()) {
            continue;
        }
        if meta.is_dir() {
            walk(&entry.path(), files, wanted)?;
        } else if meta.is_file() {
            files.push((entry.path(), meta.len()));
        }
    }
    Ok(())
}

fn copy(from: &Path, to: &Path) -> io::Result<()> {
    if let Some(dir) = to.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::copy(from, to).map(|_| ())
}

pub fn root() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(BACKUP_DIR)
}

fn game_dir(appid: &str) -> PathBuf {
    root().join(appid)
}
