use crate::logic::controls::uinput;
use crate::logic::controls::xrbinder::{build, layer};
use crate::logic::system::log as app_log;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const BASE: &str = ".var/app/com.valvesoftware.Steam";
const DATA: &str = ".local/share";
const CONFIG: &str = ".config";
const LIBRARY: &str = "yakuda-xrbinder/libxrBinder_module.so";

pub fn sync() {
    if let Some(base) = base() {
        note(copy_all(&base, &build::library(), &layer::config_home().join(layer::CONFIG_DIR)));
    }
}

pub fn write_config(name: &str, text: &str) {
    if let Some(base) = base().filter(|base| manifest(base).is_file()) {
        note(put_config(&base, name, text));
    }
}

pub fn remove() {
    note(remove_from(&home().join(BASE)));
}

pub fn log() -> Option<PathBuf> {
    Some(home().join(BASE).join(CONFIG).join(layer::DEBUG_LOG)).filter(|path| path.is_file())
}

fn copy_all(base: &Path, library: &Path, configs: &Path) -> io::Result<()> {
    for entry in fs::read_dir(configs)?.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|ending| ending != "ini") {
            continue;
        }
        let text = fs::read_to_string(&path)?;
        if text.lines().next().is_some_and(|line| line.trim() == layer::MANAGED) {
            put_config(base, &entry.file_name().to_string_lossy(), &text)?;
        }
    }
    let target = copied_library(base);
    let fresh = fs::read(library)?;
    if fs::read(&target).ok().as_ref() != Some(&fresh) {
        layer::write(&target, &fresh)?;
    }
    layer::write(&manifest(base), layer::manifest_text(&target).as_bytes())
}

fn put_config(base: &Path, name: &str, text: &str) -> io::Result<()> {
    let path = base.join(CONFIG).join(layer::CONFIG_DIR).join(name);
    layer::keep_foreign(&path)?;
    layer::write(&path, text.as_bytes())
}

fn remove_from(base: &Path) -> io::Result<()> {
    let library = copied_library(base);
    for file in [manifest(base), library.clone()] {
        match fs::remove_file(file) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(err),
            _ => {}
        }
    }
    if let Some(folder) = library.parent() {
        let _ = fs::remove_dir(folder);
    }
    Ok(())
}

fn note(result: io::Result<()>) {
    if let Err(err) = result {
        app_log::warn(format!("xrBinder for the Steam Flatpak: {err}"));
    }
}

fn manifest(base: &Path) -> PathBuf {
    base.join(DATA).join(layer::MANIFEST)
}

fn copied_library(base: &Path) -> PathBuf {
    base.join(DATA).join(LIBRARY)
}

fn base() -> Option<PathBuf> {
    Some(home().join(BASE)).filter(|base| uinput::steam_is_flatpak() && base.is_dir())
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn everything_stays_inside_the_steam_folder() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("yakuda-steam-flatpak-{}", std::process::id()));
        let (base, configs, library) = (root.join("steam"), root.join("configs"), root.join("own.so"));
        fs::create_dir_all(&configs)?;
        fs::write(&library, "new")?;
        fs::write(configs.join("app_Game.ini"), format!("{}\na = 1\n", layer::MANAGED))?;
        fs::write(configs.join("app_Mine.ini"), "a = 1\n")?;

        copy_all(&base, &library, &configs)?;
        let data: Value = serde_json::from_str(&fs::read_to_string(manifest(&base))?)?;
        let target = PathBuf::from(data["api_layer"]["library_path"].as_str().unwrap_or_default());
        assert!(target.starts_with(&base) && fs::read(&target)? == b"new");
        assert!(!fs::symlink_metadata(&target)?.file_type().is_symlink());
        let folder = base.join(CONFIG).join(layer::CONFIG_DIR);
        assert!(folder.join("app_Game.ini").is_file() && !folder.join("app_Mine.ini").exists());

        fs::write(&library, "newer")?;
        copy_all(&base, &library, &configs)?;
        assert_eq!(fs::read(&target)?, b"newer");

        remove_from(&base)?;
        remove_from(&base)?;
        assert!(!manifest(&base).exists() && !target.exists() && folder.join("app_Game.ini").is_file());
        fs::remove_dir_all(root)
    }
}
