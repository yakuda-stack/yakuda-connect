use crate::logic::config::settings;
use crate::logic::system::download::download;
use crate::logic::system::{i18n, shell};
use crate::logic::tools::appimage::{self, Release};
use crate::logic::tools::catalog::{self, Tool};
use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const APPIMAGE_DIRS: [&str; 4] = [".local/bin", "Applications", "AppImages", ".local/share/AppImages"];
const DESKTOP_DIR: &str = ".local/share/applications";
const OWN_TOOLS_DIR: &str = ".config/yakuda-connect-rust/tools";
const MIN_NAME_LEN: usize = 3;
const UPDATE_KEY: &str = "update_external_appimages";

pub fn find_all() -> HashMap<String, PathBuf> {
    let names: Vec<(&Tool, Vec<String>)> = catalog::all().map(|tool| (tool, match_names(tool))).collect();
    appimage_files()
    .into_iter()
    .filter_map(|path| {
        let file = normalize(path.file_name()?.to_str()?);
        let owner = names
        .iter()
        .filter_map(|(tool, list)| {
            list.iter()
            .filter(|name| file.starts_with(name.as_str()))
            .map(String::len)
            .max()
            .map(|len| (len, tool.key.clone()))
        })
        .max_by_key(|(len, _)| *len)?;
        Some((owner.1, path))
    })
    .collect()
}
pub fn updates_enabled() -> bool {
    settings::get(UPDATE_KEY).as_deref() == Some("true")
}

pub fn set_updates_enabled(on: bool) {
    settings::set(UPDATE_KEY, if on { "true" } else { "false" });
}

pub fn update(tool: &Tool, path: &Path) -> Option<String> {
    if !updates_enabled() || !appimage::available(tool) {
        return None;
    }
    let release = appimage::resolve(tool).ok()?;
    (!is_same(path, &release)).then_some(release.version)
}

pub fn install(tool: &Tool, path: &Path, report: &dyn Fn(String)) -> Result<(), String> {
    report(i18n::tr("tools_status_lookup").replace("{name}", &tool.name));
    let release = appimage::resolve(tool)?;

    let target = fs::canonicalize(path).map_err(appimage::write_err)?;
    let mut part = target.clone().into_os_string();
    part.push(".part");
    let part = PathBuf::from(part);

    let ok = download(&release.url, &part, &|done| report(appimage::progress_text(tool, done, release.size)));
    if !ok || !is_same(&part, &release) {
        let _ = fs::remove_file(&part);
        return Err(i18n::tr("tools_err_download").replace("{name}", &tool.name));
    }

    fs::set_permissions(&part, fs::Permissions::from_mode(0o755)).map_err(appimage::write_err)?;
    fs::rename(&part, &target).map_err(appimage::write_err)
}

fn is_same(path: &Path, release: &Release) -> bool {
    if !release.sha256.is_empty() {
        let output = shell::run_long("sha256sum", &[&path.to_string_lossy()]);
        return output.split_whitespace().next().is_none_or(|hash| hash == release.sha256);
    }
    release.size == 0 || fs::metadata(path).map_or(true, |meta| meta.len() == release.size)
}

fn match_names(tool: &Tool) -> Vec<String> {
    let name = tool.name.split(" (").next().unwrap_or_default();
    let repo = tool.github_repo.rsplit('/').next().unwrap_or_default();
    let mut list: Vec<String> = [tool.key.as_str(), name, tool.start_cmd.as_str(), repo]
    .iter()
    .map(|text| normalize(text))
    .filter(|text| text.len() >= MIN_NAME_LEN)
    .collect();
    list.sort();
    list.dedup();
    list
}

fn appimage_files() -> Vec<PathBuf> {
    let home = home();
    let own = home.join(OWN_TOOLS_DIR);
    let mut files: Vec<PathBuf> = APPIMAGE_DIRS
    .iter()
    .filter_map(|dir| fs::read_dir(home.join(dir)).ok())
    .flatten()
    .flatten()
    .map(|entry| entry.path())
    .filter(|path| is_appimage(path))
    .collect();
    files.extend(desktop_appimages(&home.join(DESKTOP_DIR)));
    files.retain(|path| !path.starts_with(&own));
    files.sort();
    files.dedup();
    files
}

fn desktop_appimages(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
    .flatten()
    .filter_map(|entry| fs::read_to_string(entry.path()).ok())
    .flat_map(|text| {
        text.lines()
        .filter_map(|line| line.strip_prefix("Exec="))
        .flat_map(|exec| exec.split_whitespace().map(|word| PathBuf::from(word.trim_matches('"'))))
        .filter(|path| is_appimage(path))
        .collect::<Vec<_>>()
    })
    .collect()
}

fn is_appimage(path: &Path) -> bool {
    path.to_string_lossy().to_lowercase().ends_with(".appimage") && path.is_file()
}

fn normalize(text: &str) -> String {
    text.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).collect()
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}
