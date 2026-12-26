use crate::logic::system::download::download;
use crate::logic::tools::catalog::{self, Tool};
use std::fs;
use std::path::PathBuf;

const ICON_DIR: &str = ".config/yakuda-connect-rust/icons";
const EXTENSIONS: [&str; 2] = ["png", "svg"];

pub fn cached(tool: &Tool) -> Option<PathBuf> {
    EXTENSIONS
    .iter()
    .map(|ext| icon_dir().join(format!("{}.{ext}", tool.key)))
    .find(|path| path.is_file())
}

pub fn forget(tool: &Tool) {
    if let Some(path) = cached(tool) {
        let _ = fs::remove_file(path);
    }
}

pub fn fetch(tool: &Tool) -> Option<PathBuf> {
    if let Some(path) = cached(tool) {
        return Some(path);
    }
    if tool.icon_url.is_empty() {
        return None;
    }
    let url = raw_github(&tool.icon_url);
    let ext = if url.to_lowercase().ends_with(".svg") { "svg" } else { "png" };
    let dir = icon_dir();
    fs::create_dir_all(&dir).ok()?;
    let path = dir.join(format!("{}.{ext}", tool.key));
    let part = dir.join(format!("{}.part", tool.key));
    if download(&url, &part, &|_| {}) && fs::rename(&part, &path).is_ok() {
        return Some(path);
    }
    let _ = fs::remove_file(&part);
    None
}

pub fn fetch_missing() -> bool {
    let missing: Vec<&Tool> = catalog::all()
    .filter(|tool| !tool.icon_url.is_empty() && cached(tool).is_none())
    .collect();
    missing.iter().filter(|tool| fetch(tool).is_some()).count() > 0
}

fn raw_github(url: &str) -> String {
    if url.contains("github.com/") && url.contains("/blob/") {
        url.replace("https://github.com/", "https://raw.githubusercontent.com/").replacen("/blob/", "/", 1)
    } else {
        url.to_string()
    }
}

fn icon_dir() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(ICON_DIR)
}
