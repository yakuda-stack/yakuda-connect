use crate::logic::config::settings;
use crate::logic::install::helpers::PackageHelper;
use crate::logic::system::shell;
use crate::logic::tools::catalog::{self, Tool};
use crate::logic::tools::install::{self, Method};
use crate::logic::tools::launch;
use crate::logic::tools::status::{self, Source};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

pub const KEY: &str = "linuxvr-viewshot";
const PROCESS_NAME: &str = "viewshot";
const FLAG: &str = "--mirror";
const HIDDEN_KEY: &str = "mirror_hidden";
const LAYER_MANIFEST: &str = "openxr/1/api_layers/implicit.d/linuxvr_viewshot.json";
const LAYER_VERSION: &str = ".local/lib/linuxvr-viewshot/VERSION";
const FIRST_VERSION: [u32; 3] = [1, 2, 9];
const RECHECK: Duration = Duration::from_secs(15);
const WAIT: Duration = Duration::from_secs(8);
const POLL: Duration = Duration::from_millis(250);

static FOUND: Mutex<Option<Found>> = Mutex::new(None);

#[derive(Clone)]
struct Found {
    at: Instant,
    cached: Option<Source>,
    source: Source,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Missing,
    Old,
    Ready,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub program: Part,
    pub layer: Part,
    pub open: bool,
}

impl State {
    pub fn ready(self) -> bool {
        self.program == Part::Ready && self.layer == Part::Ready
    }
}

pub fn state() -> State {
    let program = match source() {
        None => Part::Missing,
        Some((_, source)) if too_old(&source) => Part::Old,
        Some(_) => Part::Ready,
    };
    State { program, layer: layer(&data_dir().join(LAYER_MANIFEST), &home().join(LAYER_VERSION)), open: program != Part::Missing && !pids().is_empty() }
}

#[derive(Clone, Copy)]
pub struct Way {
    pub index: usize,
    pub method: Method,
}

pub fn install_ways() -> Vec<Way> {
    catalog::find(KEY).map(|tool| ways(&install::methods(tool))).unwrap_or_default()
}

fn ways(methods: &[Method]) -> Vec<Way> {
    let find = |wanted: &dyn Fn(&Method) -> bool| methods.iter().position(wanted).map(|index| Way { index, method: methods[index] });
    let aur = find(&|method| *method == Method::Aur(PackageHelper::Paru)).or_else(|| find(&|method| matches!(method, Method::Aur(_))));
    aur.into_iter().chain(find(&|method| *method == Method::AppImage)).collect()
}

pub fn hidden() -> bool {
    settings::get(HIDDEN_KEY).as_deref() == Some("true")
}

pub fn hide() {
    settings::set(HIDDEN_KEY, "true");
}

pub fn open_viewshot() -> Result<(), &'static str> {
    let (tool, source) = source().ok_or("mirror_failed")?;
    launch::start(tool, &source).map_err(|_| "mirror_failed")
}

pub fn open() -> Result<(), &'static str> {
    let (tool, source) = source().ok_or("mirror_failed")?;
    if !pids().is_empty() {
        return Ok(());
    }
    launch::start_with(tool, &source, &[FLAG]).map_err(|_| "mirror_failed")?;
    if wait_until(|| !pids().is_empty()) { Ok(()) } else { Err("mirror_failed") }
}

pub fn close() -> Result<(), &'static str> {
    for pid in pids() {
        shell::send_signal(pid, "TERM");
    }
    if wait_until(|| pids().is_empty()) { Ok(()) } else { Err("mirror_close_failed") }
}

fn source() -> Option<(&'static Tool, Source)> {
    let tool = catalog::find(KEY)?;
    let cached = status::cached(KEY);
    let known = lock_found().clone().filter(|found| found.cached == cached && found.at.elapsed() < RECHECK);
    let source = known.map(|found| found.source).unwrap_or_else(|| {
        let source = status::detect(tool);
        *lock_found() = Some(Found { at: Instant::now(), cached, source: source.clone() });
        source
    });
    source.installed().then_some((tool, source))
}

fn layer(manifest: &Path, version: &Path) -> Part {
    let library = fs::read_to_string(manifest)
    .ok()
    .and_then(|text| serde_json::from_str::<Value>(&text).ok())
    .and_then(|data| data["api_layer"]["library_path"].as_str().map(PathBuf::from));
    if !library.is_some_and(|path| path.is_file()) {
        return Part::Missing;
    }
    let version = fs::read_to_string(version).ok().and_then(|text| numbers(text.trim()));
    if version.is_some_and(|found| found >= FIRST_VERSION) { Part::Ready } else { Part::Old }
}

fn data_dir() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|path| path.is_absolute()).unwrap_or_else(|| home().join(".local/share"))
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

fn too_old(source: &Source) -> bool {
    let version = match source {
        Source::Aur(version) | Source::AppImage(version) | Source::Native(_, version) => version,
        _ => return false,
    };
    numbers(version).is_some_and(|found| found < FIRST_VERSION)
}

fn numbers(version: &str) -> Option<[u32; 3]> {
    let version = version.rsplit(':').next()?.trim_start_matches('v');
    let mut parts = version.split(['.', '-', '+', '_']).map(|part| part.parse::<u32>().ok());
    Some([parts.next()??, parts.next()??, parts.next().flatten().unwrap_or(0)])
}

fn pids() -> Vec<u32> {
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    entries
    .flatten()
    .filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok())
    .filter(|pid| fs::read(format!("/proc/{pid}/cmdline")).is_ok_and(|raw| is_mirror(&raw)))
    .collect()
}

fn is_mirror(cmdline: &[u8]) -> bool {
    let text = String::from_utf8_lossy(cmdline);
    let mut args = text.split('\0');
    let program = args.next().unwrap_or_default().rsplit('/').next().unwrap_or_default().to_lowercase();
    program.contains(PROCESS_NAME) && args.any(|arg| arg == FLAG)
}

fn wait_until(done: impl Fn() -> bool) -> bool {
    let deadline = Instant::now() + WAIT;
    while !done() {
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(POLL);
    }
    true
}

fn lock_found() -> MutexGuard<'static, Option<Found>> {
    FOUND.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arch_gets_paru_first_and_others_the_appimage() {
        let names = |methods: &[Method]| ways(methods).iter().map(|way| (way.index, way.method.label())).collect::<Vec<_>>();
        let (yay, paru) = (Method::Aur(PackageHelper::Yay), Method::Aur(PackageHelper::Paru));
        assert_eq!(names(&[Method::AppImage, yay, paru, Method::Script]), [(2, "paru"), (0, "AppImage")]);
        assert_eq!(names(&[Method::AppImage, yay]), [(1, "yay"), (0, "AppImage")]);
        assert_eq!(names(&[Method::AppImage, Method::Script]), [(0, "AppImage")]);
        assert!(names(&[Method::Script]).is_empty());
    }

    #[test]
    fn only_versions_before_the_mirror_are_too_old() {
        assert!(too_old(&Source::Aur("1.2.8-1".into())));
        assert!(too_old(&Source::AppImage("v1.1.10".into())));
        assert!(!too_old(&Source::Aur("1.2.9-1".into())));
        assert!(!too_old(&Source::AppImage("v1.3".into())));
        assert!(!too_old(&Source::AppImage(String::new())));
        assert!(!too_old(&Source::Path));
    }

    #[test]
    fn layer_needs_library_and_new_enough_version() -> std::io::Result<()> {
        let dir = std::env::temp_dir().join(format!("yakuda-mirror-{}", std::process::id()));
        fs::create_dir_all(&dir)?;
        let (manifest, library, version) = (dir.join("layer.json"), dir.join("layer.so"), dir.join("VERSION"));
        assert_eq!(layer(&manifest, &version), Part::Missing);
        fs::write(&manifest, serde_json::json!({"api_layer": {"library_path": library}}).to_string())?;
        assert_eq!(layer(&manifest, &version), Part::Missing);
        fs::write(&library, "")?;
        assert_eq!(layer(&manifest, &version), Part::Old);
        fs::write(&version, "1.2.8\n")?;
        assert_eq!(layer(&manifest, &version), Part::Old);
        fs::write(&version, "1.2.9\n")?;
        assert_eq!(layer(&manifest, &version), Part::Ready);
        fs::remove_dir_all(dir)
    }

    #[test]
    fn recognizes_only_the_mirror_window() {
        assert!(is_mirror(b"/usr/bin/linuxvr-viewshot\0--mirror\0"));
        assert!(!is_mirror(b"/usr/bin/linuxvr-viewshot\0"));
        assert!(!is_mirror(b"grep\0linuxvr-viewshot\0--mirror\0"));
    }
}
