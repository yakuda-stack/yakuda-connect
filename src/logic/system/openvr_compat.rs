use std::fs;
use std::path::{Path, PathBuf};

const WIVRN_SEARCH: [&str; 7] = [
    "/opt/xrizer",
    "/usr/local/lib/OpenComposite",
    "/usr/lib/OpenComposite",
    "/opt/OpenComposite",
    "/opt/opencomposite",
    "/opt/VapoR",
    "/usr/local/lib/VapoR",
];
const EXTRA_PATHS: [&str; 7] = [
    "/usr/lib64/xrizer/runtime",
    "/usr/lib64/xrizer",
    "/usr/lib/xrizer",
    "/usr/lib64/opencomposite/runtime",
    "/usr/lib64/opencomposite",
    "/usr/lib/opencomposite",
    "/usr/lib64/OpenComposite",
];
const HOME_PATHS: [&str; 2] = [".local/share/xrizer", ".local/share/opencomposite"];
const SCAN_ROOTS: [&str; 5] = ["/opt", "/usr/lib", "/usr/lib64", "/usr/local/lib", "/usr/local/share"];
const HOME_SCAN_ROOTS: [&str; 2] = [".local/share", ".local/lib"];
const SKIP_NAMES: [&str; 2] = ["steam", "steamvr"];
const NESTED: [&str; 1] = ["runtime"];
const LIB_FILE: &str = "bin/linux64/vrclient.so";
const OTHER_LIBS: [&str; 2] = ["bin/vrclient.so", "bin/linux32/vrclient.so"];

#[derive(Clone)]
pub struct Layer {
    pub path: String,
    pub label: String,
    pub autodetect: bool,
    pub complete: bool,
}

pub fn lib_file() -> &'static str {
    LIB_FILE
}

pub fn candidates() -> Vec<Layer> {
    let home = home();
    let known = WIVRN_SEARCH
    .iter()
    .map(|path| (PathBuf::from(path), true))
    .chain(EXTRA_PATHS.iter().map(|path| (PathBuf::from(path), false)))
    .chain(HOME_PATHS.iter().map(|path| (home.join(path), false)));
    let mut seen: Vec<PathBuf> = Vec::new();
    let mut list = Vec::new();
    for (path, in_search) in known {
        if path.is_dir() {
            add(&mut list, &mut seen, &path, in_search, true);
        }
    }
    for root in scan_roots(&home) {
        let Ok(entries) = fs::read_dir(&root) else { continue; };
        let mut dirs: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).filter(|path| path.is_dir()).collect();
        dirs.sort();
        for dir in dirs {
            if skipped(&dir) {
                continue;
            }
            if looks_like(&dir) || NESTED.iter().any(|sub| looks_like(&dir.join(sub))) {
                add(&mut list, &mut seen, &dir, false, false);
            }
        }
    }
    list
}

pub fn opencomposite() -> Option<PathBuf> {
    pick_opencomposite(candidates())
}

fn pick_opencomposite(layers: Vec<Layer>) -> Option<PathBuf> {
    layers.into_iter().find(|layer| layer.complete && layer.path.to_lowercase().contains("opencomposite")).map(|layer| PathBuf::from(layer.path))
}

pub fn autodetect_path() -> String {
    WIVRN_SEARCH
    .iter()
    .find(|path| Path::new(path).exists())
    .map(|path| path.to_string())
    .unwrap_or_default()
}

pub fn looks_like(path: &Path) -> bool {
    path.is_dir() && (path.join(LIB_FILE).exists() || OTHER_LIBS.iter().any(|rel| path.join(rel).exists()))
}

pub fn normalize(path: &Path) -> PathBuf {
    let mut text = path.display().to_string().trim_end_matches('/').to_string();
    for suffix in ["/linux64", "/linux32", "/bin"] {
        if let Some(short) = text.strip_suffix(suffix) {
            text = short.to_string();
        }
    }
    resolve_root(Path::new(&text))
}

fn add(list: &mut Vec<Layer>, seen: &mut Vec<PathBuf>, path: &Path, in_search: bool, deep: bool) {
    let resolved = if deep { resolve_root(path) } else { shallow_root(path) };
    let real = fs::canonicalize(&resolved).unwrap_or_else(|_| resolved.clone());
    if seen.contains(&real) {
        return;
    }
    seen.push(real);
    list.push(Layer {
        label: label(path),
        autodetect: in_search && resolved == path,
        complete: looks_like(&resolved),
        path: resolved.display().to_string(),
    });
}

fn resolve_root(path: &Path) -> PathBuf {
    if !path.is_dir() || looks_like(path) {
        return path.to_path_buf();
    }
    if let Some(found) = NESTED.iter().map(|sub| path.join(sub)).find(|candidate| looks_like(candidate)) {
        return found;
    }
    let Ok(entries) = fs::read_dir(path) else {
        return path.to_path_buf();
    };
    let mut dirs: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).filter(|dir| dir.is_dir()).collect();
    dirs.sort();
    dirs.into_iter().find(|dir| looks_like(dir)).unwrap_or_else(|| path.to_path_buf())
}

fn shallow_root(path: &Path) -> PathBuf {
    if looks_like(path) {
        return path.to_path_buf();
    }
    NESTED.iter().map(|sub| path.join(sub)).find(|candidate| looks_like(candidate)).unwrap_or_else(|| path.to_path_buf())
}

pub fn label(path: &Path) -> String {
    let base = path.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
    let low = base.to_lowercase();
    if low.contains("xrizer") {
        "xrizer".to_string()
    } else if low.contains("opencomposite") {
        "OpenComposite".to_string()
    } else if low.contains("vapor") {
        "VapoR".to_string()
    } else if base.is_empty() {
        path.display().to_string()
    } else {
        base
    }
}

fn skipped(dir: &Path) -> bool {
    let name = dir.file_name().map(|name| name.to_string_lossy().to_lowercase()).unwrap_or_default();
    SKIP_NAMES.contains(&name.as_str())
}

fn scan_roots(home: &Path) -> Vec<PathBuf> {
    SCAN_ROOTS
    .iter()
    .map(PathBuf::from)
    .chain(HOME_SCAN_ROOTS.iter().map(|root| home.join(root)))
    .collect()
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_opencomposite_of_fedora() {
        let layer = |path: &str, complete: bool| Layer { path: path.into(), label: String::new(), autodetect: false, complete };
        let layers = vec![layer("/home/a/.local/share/xrizer", true), layer("/usr/lib64/OpenComposite", false), layer("/usr/lib64/opencomposite/runtime", true)];
        assert_eq!(pick_opencomposite(layers), Some(PathBuf::from("/usr/lib64/opencomposite/runtime")));
    }
}
