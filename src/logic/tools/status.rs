use crate::logic::system::i18n;
use crate::logic::system::shell::{find_in_path, run, which};
use crate::logic::tools::{appimage, archive, cargo, external, native, script, source, steam};
use crate::logic::tools::native::Kind;
use crate::logic::tools::catalog::{self, Tool};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

const TOOLS_DIR: &str = ".config/yakuda-connect-rust/tools";
const EXTRA_BIN_DIRS: [&str; 2] = [".local/bin", ".cargo/bin"];
const FLATPAK_SYSTEM_DIR: &str = "/var/lib/flatpak/app";
const FLATPAK_USER_DIR: &str = ".local/share/flatpak/app";

static CACHE: Mutex<Option<HashMap<String, Source>>> = Mutex::new(None);

#[derive(Clone, PartialEq)]
pub enum Source {
    Missing,
    AppImage(String),
    Tarball(String),
    Cargo(String),
    Built(String),
    Native(Kind, String),
    External(PathBuf),
    Script,
    Steam,
    Aur(String),
    Flatpak,
    Path,
}

impl Source {
    pub fn installed(&self) -> bool {
        *self != Source::Missing
    }

    pub fn label(&self) -> String {
        match self {
            Source::AppImage(version) if version.is_empty() => "AppImage".to_string(),
            Source::AppImage(version) => format!("AppImage {version}"),
            Source::Tarball(version) => format!("tar.gz {version}"),
            Source::Cargo(version) => format!("cargo {version}"),
            Source::Built(version) => format!("source {version}"),
            Source::Native(kind, version) => format!("{} {version}", kind.label()),
            Source::External(_) => format!("AppImage · {}", i18n::tr("tools_external")),
            Source::Script => "curl".to_string(),
            Source::Steam => "Steam".to_string(),
            Source::Aur(version) => format!("AUR {version}"),
            Source::Flatpak => "Flatpak".to_string(),
            Source::Missing | Source::Path => String::new(),
        }
    }
}

fn lock_cache() -> MutexGuard<'static, Option<HashMap<String, Source>>> {
    CACHE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn cached(key: &str) -> Option<Source> {
    lock_cache().as_ref()?.get(key).cloned()
}

pub fn scan_all() {
    let external = external::find_all();
    let map = catalog::all()
    .map(|tool| (tool.key.clone(), detect_with(tool, &external)))
    .collect();
    *lock_cache() = Some(map);
}

pub fn detect(tool: &Tool) -> Source {
    detect_with(tool, &external::find_all())
}

fn detect_with(tool: &Tool, external: &HashMap<String, PathBuf>) -> Source {
    if cargo::installed(tool) {
        return Source::Cargo(cargo::installed_version(tool));
    }
    if source::installed(tool) {
        return Source::Built(source::installed_version(tool));
    }
    if let Some((kind, version)) = native::installed(tool) {
        return Source::Native(kind, version);
    }
    if script::installed(tool) {
        return Source::Script;
    }
    if archive::installed(tool) {
        return Source::Tarball(appimage::installed_version(tool).unwrap_or_default());
    }
    if has_appimage(tool) && appimage_path(tool).is_file() {
        return Source::AppImage(appimage::installed_version(tool).unwrap_or_default());
    }
    if steam::installed(tool) {
        return Source::Steam;
    }
    if tool.has_method("aur")
        && !tool.pkg.is_empty()
        && find_in_path("pacman")
        && let Some(version) = pacman_version(&tool.pkg)
        {
            return Source::Aur(version);
        }
        if !tool.flatpak_id.is_empty() && flatpak_installed(&tool.flatpak_id) {
            return Source::Flatpak;
        }
        if let Some(path) = external.get(&tool.key) {
            return Source::External(path.clone());
        }
        if binary(tool).is_some() {
            return Source::Path;
        }
        Source::Missing
}

pub fn tool_dir(tool: &Tool) -> PathBuf {
    home().join(TOOLS_DIR).join(&tool.key)
}

pub fn appimage_path(tool: &Tool) -> PathBuf {
    tool_dir(tool).join(format!("{}.AppImage", tool.key))
}

pub fn binary(tool: &Tool) -> Option<PathBuf> {
    let cmd = if tool.start_cmd.is_empty() { &tool.key } else { &tool.start_cmd };
    if cmd.contains('/') {
        let path = PathBuf::from(cmd);
        return path.is_file().then_some(path);
    }
    EXTRA_BIN_DIRS
    .iter()
    .map(|dir| home().join(dir).join(cmd))
    .find(|path| path.is_file())
    .or_else(|| which(cmd))
    .or_else(|| tool.start_paths.iter().map(PathBuf::from).find(|path| path.is_file()))
}

fn has_appimage(tool: &Tool) -> bool {
    !tool.github_repo.is_empty() || !tool.appimage_url.is_empty()
}

fn pacman_version(pkg: &str) -> Option<String> {
    run("pacman", &["-Q", pkg])
    .split_whitespace()
    .nth(1)
    .map(str::to_string)
}

pub fn flatpak_installed(id: &str) -> bool {
    let active = Path::new(id).join("current/active");
    Path::new(FLATPAK_SYSTEM_DIR).join(&active).exists()
    || home().join(FLATPAK_USER_DIR).join(&active).exists()
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_programs_outside_of_path() {
        let file = std::env::temp_dir().join(format!("yakuda-start-{}", std::process::id()));
        std::fs::write(&file, "").unwrap();
        let mut tool = Tool::default();
        tool.start_cmd = "yakuda-gibt-es-nicht".into();
        assert_eq!(binary(&tool), None);
        tool.start_paths = vec!["/yakuda/fehlt".into(), file.display().to_string()];
        assert_eq!(binary(&tool), Some(file.clone()));
        std::fs::remove_file(file).unwrap();
    }
}
