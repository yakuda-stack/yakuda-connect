use crate::logic::games::prefix::Prefix;
use serde_json::{Map, Value};
use std::fs;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub const APPID: &str = "438100";
pub const CACHE_DEFAULT: i32 = 30;
pub const CACHE_MAX: i32 = 130;

const DATA: &str = "AppData/LocalLow/VRChat/VRChat";
const CONFIG: &str = "config.json";
const CACHE_KEY: &str = "cache_size";
const CACHE_DIR: &str = "Cache-WindowsPlayer";
const LOG_START: &str = "output_log_";
const LOG_HEAD: u64 = 200_000;
const LOG_TAIL: u64 = 6_000_000;

pub fn data_dir(prefix: &Prefix) -> PathBuf {
    prefix.user().join(DATA)
}

pub fn cache_size(prefix: &Prefix) -> i32 {
    let size = config(prefix).ok().and_then(|config| config.get(CACHE_KEY)?.as_i64()).and_then(|size| i32::try_from(size).ok());
    size.unwrap_or(CACHE_DEFAULT).max(CACHE_DEFAULT)
}

pub fn set_cache_size(prefix: &Prefix, size: i32) -> io::Result<()> {
    let mut config = config(prefix)?;
    if size <= CACHE_DEFAULT {
        if config.shift_remove(CACHE_KEY).is_none() {
            return Ok(());
        }
    } else {
        config.insert(CACHE_KEY.into(), size.into());
    }
    let path = data_dir(prefix).join(CONFIG);
    let part = path.with_extension("json.part");
    fs::create_dir_all(data_dir(prefix))?;
    fs::write(&part, serde_json::to_string_pretty(&config)?)?;
    fs::rename(part, path)
}

pub fn cache_used(prefix: &Prefix) -> Option<u64> {
    let dir = match configured_dir(prefix, "cache_directory") {
        Some(dir) => dir?,
        None => data_dir(prefix),
    };
    Some(folder_size(&dir.join(CACHE_DIR)))
}

pub fn pictures(prefix: &Prefix) -> Option<PathBuf> {
    configured_dir(prefix, "picture_output_folder").unwrap_or_else(|| Some(prefix.user().join("Pictures/VRChat")))
}

pub fn log(prefix: &Prefix) -> Option<(String, String)> {
    let path = fs::read_dir(data_dir(prefix))
    .ok()?
    .flatten()
    .filter(|entry| entry.file_name().to_string_lossy().starts_with(LOG_START))
    .max_by_key(|entry| entry.metadata().and_then(|meta| meta.modified()).ok())?
    .path();
    let size = fs::metadata(&path).ok()?.len();
    Some((read_part(&path, 0, LOG_HEAD)?, read_part(&path, size.saturating_sub(LOG_TAIL), LOG_TAIL)?))
}

fn read_part(path: &Path, start: u64, length: u64) -> Option<String> {
    let mut file = fs::File::open(path).ok()?;
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut data = Vec::new();
    file.take(length).read_to_end(&mut data).ok()?;
    Some(String::from_utf8_lossy(&data).into_owned())
}

fn config(prefix: &Prefix) -> io::Result<Map<String, Value>> {
    match fs::read_to_string(data_dir(prefix).join(CONFIG)) {
        Ok(text) => Ok(serde_json::from_str(text.trim_start_matches('\u{feff}'))?),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Map::new()),
        Err(err) => Err(err),
    }
}

fn configured_dir(prefix: &Prefix, key: &str) -> Option<Option<PathBuf>> {
    let config = config(prefix).ok()?;
    let text = config.get(key)?.as_str()?.trim();
    (!text.is_empty()).then(|| linux_path(text, &prefix.drive_c()))
}

fn linux_path(text: &str, drive_c: &Path) -> Option<PathBuf> {
    let path = text.replace('\\', "/");
    if path.starts_with('/') {
        return Some(path.into());
    }
    let (drive, rest) = path.split_once(":/")?;
    match drive.to_ascii_lowercase().as_str() {
        "z" => Some(Path::new("/").join(rest)),
        "c" => Some(drive_c.join(rest)),
        _ => None,
    }
}

fn folder_size(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else { return 0; };
    entries
    .flatten()
    .filter_map(|entry| Some((entry.path(), entry.metadata().ok()?)))
    .map(|(path, meta)| if meta.is_dir() { folder_size(&path) } else { meta.len() })
    .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_paths() {
        let path = |text| linux_path(text, Path::new("/pfx/c"));
        assert_eq!(path(r"Z:\home\me\Bilder"), Some("/home/me/Bilder".into()));
        assert_eq!(path("c:/users/x"), Some("/pfx/c/users/x".into()));
        assert_eq!(path(r"D:\cache"), None);
    }
}
