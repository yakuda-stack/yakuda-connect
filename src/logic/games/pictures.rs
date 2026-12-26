use crate::logic::games::prefix::Prefix;
use crate::logic::games::vrchat;
use crate::logic::system::shell;
use std::fs;
use std::io;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

const TARGET: &str = "Backup_VRchat";
const LINK: &str = "VRChat";
const KEPT: &str = "VRChat_backup";

pub fn count(appid: &str, prefix: &Prefix) -> usize {
    source(appid, prefix).map_or(0, |dir| files(&dir).len())
}

pub fn rescue(appid: &str, prefix: &Prefix) -> io::Result<()> {
    let Some(dir) = source(appid, prefix) else { return Ok(()); };
    let stamp = shell::run("date", &["+%d.%m.%y"]);
    let target = pictures_dir().join(TARGET).join(format!("VRchat_{}", stamp.trim()));
    for file in files(&dir) {
        let to = target.join(file.strip_prefix(&dir).map_err(io::Error::other)?);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        move_file(&file, &free_name(&to))?;
    }
    Ok(())
}

pub fn linked(prefix: &Prefix) -> bool {
    vrchat::pictures(prefix).is_some_and(|dir| same(&dir, &pictures_dir().join(LINK)))
}

pub fn link(prefix: &Prefix) -> io::Result<()> {
    let dir = vrchat::pictures(prefix).ok_or_else(|| io::Error::other("unknown folder"))?;
    fs::create_dir_all(&dir)?;
    let home = pictures_dir();
    fs::create_dir_all(&home)?;
    link_to(&dir, &home)
}

fn link_to(dir: &Path, home: &Path) -> io::Result<()> {
    let link = home.join(LINK);
    if same(dir, &link) {
        return Ok(());
    }
    match fs::symlink_metadata(&link) {
        Ok(meta) if meta.is_symlink() => fs::remove_file(&link)?,
        Ok(_) => {
            let kept = free_name(&home.join(KEPT));
            fs::rename(&link, &kept)?;
            return symlink(dir, &link).inspect_err(|_| {
                let _ = fs::rename(&kept, &link);
            });
        }
        Err(_) => {}
    }
    symlink(dir, link)
}

fn same(one: &Path, other: &Path) -> bool {
    matches!((one.canonicalize(), other.canonicalize()), (Ok(one), Ok(other)) if one == other)
}

pub fn target_dir() -> PathBuf {
    pictures_dir().join(TARGET)
}

pub fn target_name() -> String {
    let dir = pictures_dir();
    let name = dir.file_name().unwrap_or_default().to_string_lossy();
    format!("{name}/{TARGET}")
}

fn source(appid: &str, prefix: &Prefix) -> Option<PathBuf> {
    let pictures = prefix.user().join("Pictures");
    let dir = pictures.join("VRChat");
    let real = |path: &Path| fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir());
    (appid == vrchat::APPID && real(&pictures) && real(&dir)).then_some(dir)
}

fn files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new(); };
    entries
    .flatten()
    .flat_map(|entry| match entry.file_type() {
        Ok(kind) if kind.is_dir() => files(&entry.path()),
        Ok(kind) if kind.is_file() => vec![entry.path()],
        _ => Vec::new(),
    })
    .collect()
}

fn move_file(from: &Path, to: &Path) -> io::Result<()> {
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    fs::copy(from, to)?;
    fs::remove_file(from)
}

fn free_name(path: &Path) -> PathBuf {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
    let ending = path.extension().map(|ext| format!(".{}", ext.to_string_lossy())).unwrap_or_default();
    let mut free = path.to_path_buf();
    let mut count = 2;
    while free.exists() {
        free = path.with_file_name(format!("{stem} ({count}){ending}"));
        count += 1;
    }
    free
}

fn pictures_dir() -> PathBuf {
    let home = PathBuf::from(std::env::var("HOME").unwrap_or_default());
    let xdg = PathBuf::from(shell::run("xdg-user-dir", &["PICTURES"]).trim());
    if xdg.is_absolute() && xdg != home {
        return xdg;
    }
    ["Bilder", "Pictures"].map(|name| home.join(name)).into_iter().find(|dir| dir.is_dir()).unwrap_or_else(|| home.join("Pictures"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_keeps_old_folder() {
        let root = std::env::temp_dir().join(format!("yc-pictures-{}", std::process::id()));
        let (dir, home) = (root.join("prefix/VRChat"), root.join("home"));
        fs::create_dir_all(&dir).unwrap();
        fs::create_dir_all(home.join(LINK)).unwrap();
        fs::write(home.join(LINK).join("old.png"), "old").unwrap();
        link_to(&dir, &home).unwrap();
        link_to(&dir, &home).unwrap();
        fs::write(dir.join("new.png"), "new").unwrap();
        assert!(home.join(LINK).join("new.png").is_file() && home.join(KEPT).join("old.png").is_file());
        assert_eq!(fs::read_dir(&home).unwrap().count(), 2);
        fs::remove_dir_all(root).unwrap();
    }
}
