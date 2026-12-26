use crate::logic::system::vr_backup::copy_tree;
use crate::logic::system::{download, i18n, shell};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const TOOL: &str = "wayvr";
pub const SITE: &str = "https://github.com/cubee-cb/linux-vr-compat/tree/master/dotfiles/wayvr";
const TARBALL: &str = "https://codeload.github.com/cubee-cb/linux-vr-compat/tar.gz/refs/heads/master";
const DESIGN: &str = "dotfiles/wayvr";
const MARKER: &str = "theme/gui/watch.xml";
const CONFIG: &str = ".config/wayvr";
const BACKUPS: &str = ".config/yakuda-connect-rust/backups/wayvr";

pub fn is_installed() -> bool {
    config_dir().join(MARKER).is_file()
}

pub fn install() -> Result<(), String> {
    let tmp = std::env::temp_dir().join(format!("yakuda-wayvr-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).map_err(|err| err.to_string())?;
    let result = fetch(&tmp).and_then(|design| {
        backup(&config_dir(), &backup_dir())?;
        replace(&design, &config_dir())
    });
    let _ = fs::remove_dir_all(&tmp);
    result
}

pub fn remove() -> Result<Option<PathBuf>, String> {
    let saved = backup(&config_dir(), &backup_dir())?;
    if saved.is_some() {
        fs::remove_dir_all(config_dir()).map_err(|err| err.to_string())?;
    }
    Ok(saved)
}

fn fetch(tmp: &Path) -> Result<PathBuf, String> {
    let tarball = tmp.join("design.tar.gz");
    if !download::download(TARBALL, &tarball, &|_| {}) {
        return Err(i18n::tr("wayvr_download_failed"));
    }
    let unpacked = Command::new("tar")
        .arg("-xzf")
        .arg(&tarball)
        .arg("-C")
        .arg(tmp)
        .args(["--strip-components=1", "--no-same-owner"])
        .status()
        .is_ok_and(|status| status.success());
    let design = tmp.join(DESIGN);
    if unpacked && design.join(MARKER).is_file() { Ok(design) } else { Err(i18n::tr("wayvr_not_in_download")) }
}

fn backup(config: &Path, backups: &Path) -> Result<Option<PathBuf>, String> {
    if !config.is_dir() {
        return Ok(None);
    }
    let stamp = shell::run("date", &["+%Y%m%d_%H%M%S"]).trim().to_string();
    let names = std::iter::once(stamp.clone()).chain((2..).map(|number| format!("{stamp}_{number}")));
    let target = names.map(|name| backups.join(name)).find(|path| !path.exists()).unwrap_or_else(|| backups.join(&stamp));
    copy_tree(config, &target).map_err(|err| err.to_string())?;
    Ok(Some(target))
}

fn replace(design: &Path, config: &Path) -> Result<(), String> {
    let fresh = config.with_extension("part");
    let _ = fs::remove_dir_all(&fresh);
    copy_tree(design, &fresh).map_err(|err| err.to_string())?;
    if config.exists() {
        fs::remove_dir_all(config).map_err(|err| err.to_string())?;
    }
    fs::rename(&fresh, config).map_err(|err| err.to_string())
}

fn config_dir() -> PathBuf {
    home().join(CONFIG)
}

fn backup_dir() -> PathBuf {
    home().join(BACKUPS)
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_design_replaces_everything_and_the_old_state_is_saved() {
        let dir = std::env::temp_dir().join(format!("yc-wayvr-{}", std::process::id()));
        let (design, config, backups) = (dir.join("design"), dir.join("wayvr"), dir.join("backups"));
        fs::create_dir_all(design.join("theme")).unwrap();
        fs::write(design.join("theme/new"), "new").unwrap();
        assert_eq!(backup(&config, &backups).unwrap(), None);
        fs::create_dir_all(&config).unwrap();
        fs::write(config.join("mine"), "old").unwrap();
        let first = backup(&config, &backups).unwrap().unwrap();
        let second = backup(&config, &backups).unwrap().unwrap();
        assert_ne!(first, second);
        replace(&design, &config).unwrap();
        assert!(!config.join("mine").exists());
        assert_eq!(fs::read_to_string(config.join("theme/new")).unwrap(), "new");
        assert_eq!(fs::read_to_string(first.join("mine")).unwrap(), "old");
        let _ = fs::remove_dir_all(dir);
    }
}
