use crate::logic::system::i18n;
use serde_json::{json, Value};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::Duration;

const REPO: &str = "Supreeeme/xrizer";
const API_LATEST: &str = "https://api.github.com/repos/Supreeeme/xrizer/releases/latest";
const MARKER_FILE: &str = ".yakuda-xrizer.json";
const MAX_DOWNLOAD: &str = "200M";

pub(super) struct Layer {
    pub target: PathBuf,
    pub marker_file: &'static str,
    pub marker: Value,
}

static LATEST_TAG: OnceLock<Option<String>> = OnceLock::new();

pub fn install_dir() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
    .map(PathBuf::from)
    .filter(|p| !p.as_os_str().is_empty())
    .unwrap_or_else(|| {
        let home = std::env::var("HOME").unwrap_or_default();
        PathBuf::from(home).join(".local/share")
    });
    base.join("xrizer")
}

fn sibling(target: &Path, suffix: &str) -> PathBuf {
    let mut name = target.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

fn swap_err(e: std::io::Error) -> String {
    i18n::tr("xrizer_err_swap").replace("{err}", &e.to_string())
}

fn extract_err(text: &str) -> String {
    i18n::tr("xrizer_err_extract").replace("{err}", text)
}

pub(super) fn supported_platform() -> bool {
    std::env::consts::ARCH == "x86_64"
}

pub(super) fn looks_like_runtime(folder: &Path) -> bool {
    folder.join("bin/linux64/vrclient.so").exists()
}

fn is_program_asset(name: &str) -> bool {
    let low = name.to_lowercase();
    low.ends_with(".zip")
    && low.starts_with("xrizer")
    && !["dependencies", "source", "debug"].iter().any(|w| low.contains(w))
}

fn latest_release() -> Result<(String, String, u64), String> {
    let out = Command::new("curl")
    .args(["-sL", "-A", "yakuda-connect", "-H", "Accept: application/vnd.github+json", API_LATEST])
    .output()
    .map_err(|_| i18n::tr("xrizer_err_github"))?;

    let data: Value = serde_json::from_slice(&out.stdout)
    .map_err(|_| i18n::tr("xrizer_err_github"))?;

    let limited = data["message"]
    .as_str()
    .map(|m| m.to_lowercase().contains("rate limit"))
    .unwrap_or(false);
    if limited {
        return Err(i18n::tr("xrizer_err_rate_limit"));
    }

    let Some(tag) = data["tag_name"].as_str().map(|t| t.to_string()) else {
        return Err(i18n::tr("xrizer_err_github"));
    };
    let asset = data["assets"]
    .as_array()
    .and_then(|list| list.iter().find(|a| is_program_asset(a["name"].as_str().unwrap_or(""))));

    let url = asset
    .and_then(|a| a["browser_download_url"].as_str())
    .map(|u| u.to_string());
    let size = asset.and_then(|a| a["size"].as_u64()).unwrap_or(0);

    match url {
        Some(u) => Ok((tag, u, size)),
        None => Err(i18n::tr("xrizer_err_no_zip").replace("{tag}", &tag)),
    }
}

fn download(url: &str, dest: &Path, size: u64, tag: &str, status: &dyn Fn(String)) -> Result<(), String> {
    let mut child = Command::new("curl")
    .args(["-fsSL", "-A", "yakuda-connect", "--max-filesize", MAX_DOWNLOAD, "-o"])
    .arg(dest)
    .arg(url)
    .spawn()
    .map_err(|_| i18n::tr("xrizer_err_download"))?;

    let mut last_percent = u64::MAX;
    loop {
        let done = fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
                let percent = (done * 100).checked_div(size).unwrap_or(0).min(100);
        if percent != last_percent {
            last_percent = percent;
            status(
                i18n::tr("xrizer_status_download")
                .replace("{tag}", tag)
                .replace("{percent}", &percent.to_string()),
            );
        }

        match child.try_wait() {
            Ok(Some(exit)) if exit.success() => return Ok(()),
            Ok(Some(_)) | Err(_) => return Err(i18n::tr("xrizer_err_download")),
            Ok(None) => std::thread::sleep(Duration::from_millis(150)),
        }
    }
}

fn extract(zip_path: &Path, target: &Path) -> Result<(), String> {
    let file = File::open(zip_path).map_err(|e| extract_err(&e.to_string()))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| extract_err(&e.to_string()))?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| extract_err(&e.to_string()))?;
        let Some(rel) = entry.enclosed_name() else {
            let name = entry.name().map(|n| n.into_owned()).unwrap_or_default();
            return Err(extract_err(&name));
        };
        let out = target.join(rel);

        if entry.is_dir() {
            fs::create_dir_all(&out).map_err(|e| extract_err(&e.to_string()))?;
            continue;
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| extract_err(&e.to_string()))?;
        }
        let mut dest = File::create(&out).map_err(|e| extract_err(&e.to_string()))?;
        std::io::copy(&mut entry, &mut dest).map_err(|e| extract_err(&e.to_string()))?;
    }
    Ok(())
}

fn find_runtime_root(folder: &Path) -> Result<PathBuf, String> {
    if looks_like_runtime(folder) {
        return Ok(folder.to_path_buf());
    }
    let entries = fs::read_dir(folder).map_err(|e| extract_err(&e.to_string()))?;
    let mut dirs: Vec<PathBuf> = entries
    .filter_map(|e| e.ok())
    .map(|e| e.path())
    .filter(|p| p.is_dir())
    .collect();
    dirs.sort();

    dirs.into_iter()
    .find(|p| looks_like_runtime(p))
    .ok_or_else(|| i18n::tr("xrizer_err_no_runtime"))
}

fn install_from(tmp: &Path, layer: &Layer, status: &dyn Fn(String), load: &dyn Fn(&Path) -> Result<(), String>) -> Result<PathBuf, String> {
    let archive = tmp.join("layer.zip");
    load(&archive)?;

    status(i18n::tr("xrizer_status_unpack"));
    let unpacked = tmp.join("unpacked");
    extract(&archive, &unpacked)?;
    let runtime = find_runtime_root(&unpacked)?;

    let target = layer.target.clone();
    let staging = sibling(&target, ".new");
    let backup = sibling(&target, ".old");

    let _ = fs::remove_dir_all(&staging);
    fs::rename(&runtime, &staging).map_err(swap_err)?;

    let marker_text = serde_json::to_string_pretty(&layer.marker).unwrap_or_default();
    fs::write(staging.join(layer.marker_file), marker_text).map_err(swap_err)?;

    let _ = fs::remove_dir_all(&backup);
    if target.is_dir() {
        fs::rename(&target, &backup).map_err(swap_err)?;
    }
    if let Err(e) = fs::rename(&staging, &target) {
        if backup.is_dir() {
            let _ = fs::rename(&backup, &target);
        }
        return Err(swap_err(e));
    }
    let _ = fs::remove_dir_all(&backup);

    if !looks_like_runtime(&target) {
        return Err(i18n::tr("xrizer_err_no_runtime"));
    }
    Ok(target)
}

pub fn install(status: &dyn Fn(String)) -> Result<(PathBuf, String), String> {
    if !supported_platform() {
        return Err(i18n::tr("xrizer_err_platform").replace("{arch}", std::env::consts::ARCH));
    }

    status(i18n::tr("xrizer_status_lookup"));
        let (tag, url, size) = latest_release()?;

    let layer = Layer { target: install_dir(), marker_file: MARKER_FILE, marker: json!({ "tag": tag, "url": url, "repo": REPO }) };
    let result = put_in_place(&layer, status, &|archive| download(&url, archive, size, &tag, status));
    result.map(|path| (path, tag))
}

pub(super) fn put_in_place(layer: &Layer, status: &dyn Fn(String), load: &dyn Fn(&Path) -> Result<(), String>) -> Result<PathBuf, String> {
    let tmp = sibling(&layer.target, ".tmp");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).map_err(swap_err)?;

    let result = install_from(&tmp, layer, status, load);

    let _ = fs::remove_dir_all(&tmp);
    let _ = fs::remove_dir_all(sibling(&layer.target, ".new"));
    result
}

pub fn installed_tag() -> Option<String> {
    let text = fs::read_to_string(install_dir().join(MARKER_FILE)).ok()?;
    let data: Value = serde_json::from_str(&text).ok()?;
    data["tag"].as_str().map(|t| t.to_string())
}


fn latest_tag() -> Option<String> {
    LATEST_TAG
    .get_or_init(|| latest_release().ok().map(|(tag, _, _)| tag))
    .clone()
}

pub fn update_tag() -> Option<String> {
    let installed = installed_tag()?;
    let latest = latest_tag()?;
    (installed != latest).then_some(latest)
}

pub fn is_installed() -> bool {
    looks_like_runtime(&install_dir())
}

pub fn uninstall() -> bool {
    if installed_tag().is_none() {
        return false;
    }
    fs::remove_dir_all(install_dir()).is_ok()
}
