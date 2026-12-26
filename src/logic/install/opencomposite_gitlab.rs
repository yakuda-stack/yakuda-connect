use crate::logic::install::xrizer_github::{self, Layer};
use crate::logic::system::{download, i18n, shell};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const NAME: &str = "OpenComposite";
const FOLDER: &str = "opencomposite";
const MARKER_FILE: &str = ".yakuda-opencomposite.json";
const REPO: &str = "https://gitlab.com/znixian/OpenOVR";
const API_BRANCH: &str = "https://gitlab.com/api/v4/projects/znixian%2Fopenovr/repository/branches/openxr";
const BUILD: &str = "https://gitlab.com/api/v4/projects/znixian%2Fopenovr/jobs/artifacts/openxr/download?job=ubuntu-build";
const MEGABYTE: u64 = 1_000_000;

static LATEST: OnceLock<Option<String>> = OnceLock::new();

pub fn install_dir() -> PathBuf {
    xrizer_github::install_dir().with_file_name(FOLDER)
}

pub fn is_installed() -> bool {
    xrizer_github::looks_like_runtime(&install_dir())
}

pub fn installed_version() -> Option<String> {
    let text = fs::read_to_string(install_dir().join(MARKER_FILE)).ok()?;
    Some(serde_json::from_str::<Value>(&text).ok()?["tag"].as_str()?.to_string())
}

pub fn new_version() -> Option<String> {
    let installed = installed_version()?;
    latest().filter(|latest| *latest != installed)
}

pub fn install(status: &dyn Fn(String)) -> Result<(PathBuf, String), String> {
    if !xrizer_github::supported_platform() {
        return Err(i18n::tr("xrizer_err_platform").replace("{arch}", std::env::consts::ARCH));
    }
    let version = latest().unwrap_or_else(|| "?".into());
    let layer = Layer { target: install_dir(), marker_file: MARKER_FILE, marker: json!({ "tag": version, "url": BUILD, "repo": REPO }) };
    let path = xrizer_github::put_in_place(&layer, status, &|archive| load(archive, status)).map_err(|err| format!("{NAME}: {err}"))?;
    Ok((path, version))
}

pub fn uninstall() -> bool {
    installed_version().is_some() && fs::remove_dir_all(install_dir()).is_ok()
}

fn load(archive: &Path, status: &dyn Fn(String)) -> Result<(), String> {
    let progress = |bytes: u64| status(i18n::tr("opencomposite_status_download").replace("{mb}", &(bytes / MEGABYTE).to_string()));
    if download::download(BUILD, archive, &progress) { Ok(()) } else { Err(i18n::tr("xrizer_err_download")) }
}

fn latest() -> Option<String> {
    LATEST.get_or_init(|| version(&shell::run("curl", &["-fsSL", "-A", "yakuda-connect", "--max-time", "10", API_BRANCH]))).clone()
}

fn version(answer: &str) -> Option<String> {
    let data: Value = serde_json::from_str(answer).ok()?;
    let commit = &data["commit"];
    let day = commit["committed_date"].as_str()?.get(..10)?;
    Some(format!("{day} ({})", commit["short_id"].as_str()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_is_the_day_of_the_commit() {
        let answer = r#"{"name":"openxr","commit":{"short_id":"bc79a84d","committed_date":"2025-04-23T10:11:12.000+00:00"}}"#;
        assert_eq!(version(answer).as_deref(), Some("2025-04-23 (bc79a84d)"));
        assert_eq!(version("{\"message\":\"404\"}"), None);
        assert_eq!(version(""), None);
    }
}
