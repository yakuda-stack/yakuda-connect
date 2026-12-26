use crate::logic::config::online;
use crate::logic::install::distro::{self, Distro};
use crate::logic::install::{self, Action, PackageHelper};
use crate::logic::system::download::download;
use crate::logic::system::{i18n, log, restart, shell};
use crate::logic::tools::appimage;
use serde_json::Value;
use std::fs;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};

const LATEST: &str = "https://api.github.com/repos/yakuda-stack/yakuda-connect/releases/latest";
const PAGE: &str = "https://github.com/yakuda-stack/yakuda-connect/releases/latest";
const SCRIPT: &str = "https://raw.githubusercontent.com/yakuda-stack/yakuda-connect";
const SCRIPT_MARK: &str = "YAKUDA_CONNECT_INSTALLER=rust";
const INSTALLED: &str = "/usr/local/bin/yakuda-connect";
const FIRST_RUST_VERSION: &str = "2.0.0";
const APPIMAGE_START: [u8; 4] = [0x7f, b'E', b'L', b'F'];
const MIN_BYTES: u64 = 1_000_000;
const MAX_NOTES: usize = 8;
const LANGUAGES: [(&str, [&str; 2]); 3] = [("de", ["deutsch", "🇩🇪"]), ("en", ["english", "🇬🇧"]), ("fr", ["français", "🇫🇷"])];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Release {
    pub version: String,
    pub notes: Vec<String>,
    file: Option<Download>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Download {
    url: String,
    size: u64,
    sha256: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Way {
    AppImage(PathBuf),
    Aur(PackageHelper, String),
    Build,
    ByHand,
}

impl Way {
    pub fn key(&self) -> &'static str {
        match self {
            Way::AppImage(_) => "app_update_how_appimage",
            Way::Aur(..) => "app_update_how_aur",
            Way::Build => "app_update_how_build",
            Way::ByHand => "app_update_how_hand",
        }
    }
}

pub fn current() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub fn page() -> &'static str {
    PAGE
}

pub fn check() -> Result<Option<Release>, String> {
    let data = appimage::github(LATEST)?;
    if data["tag_name"].as_str().is_none() {
        return Err(i18n::tr("tools_err_github"));
    }
    Ok(release(&data, current(), i18n::current()))
}

fn release(data: &Value, current: &str, language: &str) -> Option<Release> {
    let version = data["tag_name"].as_str()?.trim_start_matches(['v', 'V']).to_string();
    let wanted = !online::newer(FIRST_RUST_VERSION, &version) && online::newer(&version, current);
    if !wanted || data["draft"] == true || data["prerelease"] == true {
        return None;
    }
    let file = data["assets"].as_array().into_iter().flatten().find(|asset| {
        let name = asset["name"].as_str().unwrap_or_default().to_lowercase();
        name.ends_with(".appimage") && !["aarch64", "arm64"].iter().any(|other| name.contains(other))
    });
    let file = file.map(|asset| Download {
        url: asset["browser_download_url"].as_str().unwrap_or_default().into(),
        size: asset["size"].as_u64().unwrap_or_default(),
        sha256: asset["digest"].as_str().and_then(|digest| digest.strip_prefix("sha256:")).unwrap_or_default().into(),
    });
    Some(Release { version, notes: notes(data["body"].as_str().unwrap_or_default(), language), file })
}

fn notes(body: &str, language: &str) -> Vec<String> {
    let of_line = |line: &str| {
        let line = line.to_lowercase();
        line.trim_start().starts_with('#').then(|| LANGUAGES.iter().find(|(_, names)| names.iter().any(|name| line.contains(name)))).flatten().map(|(key, _)| *key)
    };
    let known: Vec<&str> = body.lines().filter_map(of_line).collect();
    let wanted = known.iter().find(|key| **key == language).or(known.first()).copied();
    let mut section = None;
    let mut found = Vec::new();
    for line in body.lines() {
        section = of_line(line).or(section);
        let text = line.trim();
        if section == wanted && let Some(text) = text.strip_prefix("* ").or_else(|| text.strip_prefix("- ")) {
            found.push(text.replace("**", "").replace('`', ""));
        }
    }
    found.truncate(MAX_NOTES);
    found
}

pub fn way(release: &Release) -> Way {
    let Some(program) = restart::program() else { return Way::ByHand; };
    let owner = shell::run("pacman", &["-Qqo", &program.to_string_lossy()]);
    if let Some(package) = owner.split_whitespace().next() {
        let helper = install::available_helpers().into_iter().find(PackageHelper::is_aur);
        return helper.map_or(Way::ByHand, |helper| Way::Aur(helper, package.into()));
    }
    let is_image = std::env::var_os("APPIMAGE").is_some_and(|image| program == Path::new(&image));
    if !is_image {
        return if distro::detect() == Distro::SteamOs { Way::ByHand } else { Way::Build };
    }
    if release.file.is_some() && replaceable(&program) { Way::AppImage(program) } else { Way::ByHand }
}

fn replaceable(program: &Path) -> bool {
    let probe = program.with_extension("yakuda-test");
    let possible = fs::write(&probe, "").is_ok();
    let _ = fs::remove_file(probe);
    possible
}

pub fn install(release: &Release, way: &Way, progress: &dyn Fn(f32)) -> Result<(), String> {
    let result = match way {
        Way::AppImage(target) => replace(release, target, progress),
        Way::Aur(helper, package) => upgrade(*helper, package),
        Way::Build => build(&release.version),
        Way::ByHand => Err(i18n::tr("app_update_failed")),
    };
    match &result {
        Ok(()) => log::info(format!("app update: {} -> {}", current(), release.version)),
        Err(err) => log::warn(format!("app update: {err}")),
    }
    result
}

fn replace(release: &Release, target: &Path, progress: &dyn Fn(f32)) -> Result<(), String> {
    let failed = || i18n::tr("app_update_failed");
    let file = release.file.as_ref().ok_or_else(failed)?;
    let part = target.with_extension("AppImage.part");
    let share = |done: u64| progress(if file.size == 0 { -1.0 } else { done as f32 / file.size as f32 });
    let loaded = download(&file.url, &part, &share);
    let result = if loaded && is_complete(&part, file) { swap(&part, target).map_err(appimage::write_err) } else { Err(failed()) };
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result
}

fn is_complete(part: &Path, file: &Download) -> bool {
    let size = part.metadata().map_or(0, |meta| meta.len());
    let program = fs::File::open(part).is_ok_and(|mut file| {
        let mut start = [0; 4];
        std::io::Read::read_exact(&mut file, &mut start).is_ok() && start == APPIMAGE_START
    });
    let sum = || shell::run_long("sha256sum", &[&part.to_string_lossy()]);
    program && size >= MIN_BYTES && (file.size == 0 || size == file.size) && (file.sha256.is_empty() || sum().split_whitespace().next() == Some(file.sha256.as_str()))
}

fn swap(part: &Path, target: &Path) -> std::io::Result<()> {
    fs::set_permissions(part, fs::Permissions::from_mode(0o755))?;
    fs::rename(part, target)
}

fn upgrade(helper: PackageHelper, package: &str) -> Result<(), String> {
    if !shell::terminal_available() {
        return Err(i18n::tr("tools_no_terminal"));
    }
    let version = || shell::run("pacman", &["-Q", package]);
    let before = version();
    let command = install::command_for(helper, Action::Update, &[package]).ok_or_else(|| i18n::tr("app_update_failed"))?;
    shell::run_in_terminal(&command);
    if version() == before { Err(i18n::tr("app_update_not_yet")) } else { Ok(()) }
}

pub fn restart(way: &Way) {
    if *way == Way::Build {
        restart::ask_for(INSTALLED.into());
    } else {
        restart::ask();
    }
}

fn build(version: &str) -> Result<(), String> {
    if !shell::terminal_available() {
        return Err(i18n::tr("tools_no_terminal"));
    }
    let failed = || i18n::tr("app_update_failed");
    let script = shell::run_long("curl", &["-fsSL", "--proto", "=https", "--max-time", "30", &format!("{SCRIPT}/v{version}/install.sh")]);
    if !script.lines().take(5).any(|line| line == SCRIPT_MARK) {
        return Err(failed());
    }
    let dir = std::env::temp_dir().join(format!("yakuda-connect-update-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::DirBuilder::new().mode(0o700).create(&dir).map_err(appimage::write_err)?;
    let (file, done) = (dir.join("install.sh"), dir.join("done"));
    let result = fs::write(&file, script).map_err(appimage::write_err).and_then(|()| {
        shell::run_in_terminal(&format!("YC_DONE_FILE={} bash {} v{version}", shell::quote(&done.to_string_lossy()), shell::quote(&file.to_string_lossy())));
        if done.exists() { Ok(()) } else { Err(failed()) }
    });
    let _ = fs::remove_dir_all(dir);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn data(tag: &str) -> Value {
        json!({"tag_name": tag, "body": "", "assets": [
            {"name": "yakuda-connect-aarch64.AppImage", "browser_download_url": "arm"},
            {"name": "yakuda-connect-x86_64.AppImage", "browser_download_url": "pc", "size": 5, "digest": "sha256:ab"}
        ]})
    }

    #[test]
    fn the_old_python_version_is_never_an_update() {
        for tag in ["v1.6.3", "v1.9.9", "quatsch", ""] {
            assert_eq!(release(&data(tag), "0.1.0", "de"), None, "{tag}");
        }
        assert_eq!(release(&data("v2.0.0"), "2.0.0", "de"), None);
        let found = release(&data("v2.0.0"), "0.1.0", "de").unwrap();
        assert_eq!((found.version.as_str(), found.file.unwrap().url.as_str()), ("2.0.0", "pc"));
        let mut early = data("v2.1.0");
        early["prerelease"] = true.into();
        assert_eq!(release(&early, "2.0.0", "de"), None);
    }

    #[test]
    fn our_installer_carries_the_mark() {
        let script = include_str!("../../../install.sh");
        assert!(script.lines().take(5).any(|line| line == SCRIPT_MARK) && script.contains(INSTALLED));
    }

    #[test]
    fn shows_the_notes_in_the_right_language() {
        let body = "Hallo\n#### 🇩🇪 Deutsch\n* **Neu:** `A`\n- B\n#### 🇬🇧 English\n* C\n";
        assert_eq!(notes(body, "de"), ["Neu: A", "B"]);
        assert_eq!(notes(body, "en"), ["C"]);
        assert_eq!(notes(body, "fr"), ["Neu: A", "B"]);
        assert_eq!(notes("* X\ntext\n* Y", "de"), ["X", "Y"]);
    }

    #[test]
    fn refuses_broken_downloads() {
        let dir = std::env::temp_dir().join(format!("yakuda-update-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let part = dir.join("x.part");
        let mut bytes = vec![0u8; MIN_BYTES as usize];
        bytes[..4].copy_from_slice(&APPIMAGE_START);
        fs::write(&part, &bytes).unwrap();
        let file = |size: u64, sha256: &str| Download { url: String::new(), size, sha256: sha256.into() };
        assert!(is_complete(&part, &file(MIN_BYTES, "")) && is_complete(&part, &file(0, "")));
        assert!(!is_complete(&part, &file(MIN_BYTES + 1, "")) && !is_complete(&part, &file(MIN_BYTES, "00")));
        fs::write(&part, "404: Not Found").unwrap();
        assert!(!is_complete(&part, &file(0, "")));
        let _ = fs::remove_dir_all(dir);
    }
}
