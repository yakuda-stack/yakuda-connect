use crate::logic::controls::xrbinder::layer;
use serde_json::Value;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const LAYERS: &str = "openxr/1/api_layers/implicit.d";
const BACKUP: &str = ".config/yakuda-connect-rust/xrbinder-backup";
const FILES: [&str; 4] = ["libxrBinder_module.so", "ipc_server", "client_gui", "client_simple"];

pub fn find() -> Vec<PathBuf> {
    in_folders(&folders(), &layer::manifest())
}

pub fn clean(manifest: &Path) -> io::Result<Option<PathBuf>> {
    let home = home();
    let time = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    move_away(manifest, &home, &home.join(BACKUP).join(time.to_string()))
}

fn in_folders(folders: &[PathBuf], own: &Path) -> Vec<PathBuf> {
    let own = fs::canonicalize(own).unwrap_or_else(|_| own.into());
    let mut seen = vec![own];
    let mut found = Vec::new();
    for entry in folders.iter().flat_map(fs::read_dir).flatten().flatten() {
        let path = entry.path();
        let real = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        if path.extension().is_some_and(|ending| ending == "json") && !seen.contains(&real) && is_binder(&path) {
            seen.push(real);
            found.push(path);
        }
    }
    found.sort();
    found
}

fn is_binder(path: &Path) -> bool {
    let data: Value = fs::read_to_string(path).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
    data["api_layer"]["name"] == layer::LAYER
}

fn move_away(manifest: &Path, home: &Path, target: &Path) -> io::Result<Option<PathBuf>> {
    let (Some(folder), Some(name)) = (manifest.parent(), manifest.file_name()) else { return Ok(None); };
    if !fs::canonicalize(folder)?.starts_with(fs::canonicalize(home)?) {
        return Ok(None);
    }
    let mut target = target.to_path_buf();
    while target.exists() {
        target.as_mut_os_string().push("-1");
    }
    fs::create_dir_all(&target)?;
    fs::rename(manifest, target.join(name))?;
    for file in FILES.iter().filter(|file| folder.join(file).symlink_metadata().is_ok()) {
        fs::rename(folder.join(file), target.join(file))?;
    }
    Ok(Some(target))
}

fn folders() -> Vec<PathBuf> {
    let one = |name: &str, default: &str| std::env::var_os(name).map(PathBuf::from).filter(|path| path.is_absolute()).unwrap_or_else(|| home().join(default));
    let many = |name: &str, default: &str| {
        let text = std::env::var(name).ok().filter(|text| !text.is_empty()).unwrap_or_else(|| default.into());
        text.split(':').filter(|part| !part.is_empty()).map(PathBuf::from).collect::<Vec<_>>()
    };
    let mut all = vec![one("XDG_DATA_HOME", ".local/share"), one("XDG_CONFIG_HOME", ".config")];
    all.extend(many("XDG_CONFIG_DIRS", "/etc/xdg"));
    all.push("/etc".into());
    all.extend(many("XDG_DATA_DIRS", "/usr/local/share:/usr/share"));
    all.into_iter().map(|path| path.join(LAYERS)).collect()
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn finds_and_moves_a_copied_binder() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("yakuda-foreign-{}", std::process::id()));
        let (home, system) = (root.join("home"), root.join("system"));
        let folder = home.join(LAYERS);
        fs::create_dir_all(&folder)?;
        fs::create_dir_all(&system)?;
        let text = json!({"api_layer": {"name": layer::LAYER}}).to_string();
        for file in [folder.join("own.json"), folder.join("copy.json"), system.join("package.json")] {
            fs::write(file, &text)?;
        }
        fs::write(folder.join("other.json"), "{\"api_layer\": {\"name\": \"x\"}}")?;
        fs::write(folder.join(FILES[0]), "x")?;
        let folders = [folder.clone(), system.clone(), folder.clone()];
        let find = || in_folders(&folders, &folder.join("own.json"));
        assert_eq!(find(), [folder.join("copy.json"), system.join("package.json")]);
        assert_eq!(move_away(&system.join("package.json"), &home, &root.join("backup"))?, None);
        let target = move_away(&folder.join("copy.json"), &home, &root.join("backup"))?;
        assert_eq!(target, Some(root.join("backup")));
        assert!(root.join("backup/copy.json").is_file() && root.join("backup").join(FILES[0]).is_file());
        assert_eq!(find(), [system.join("package.json")]);
        assert!(folder.join("own.json").is_file() && folder.join("other.json").is_file());
        fs::remove_dir_all(root)
    }
}
