use crate::logic::system::i18n;
use crate::logic::install::WIVRN_FLATPAK_ID;
use crate::logic::system::shell::{program, run, run_long, which};
use serde_json::Value;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const RELEASES_BASE: &str = "https://api.github.com/repos/WiVRn/WiVRn/releases";
const RELEASES_API: &str = "https://api.github.com/repos/WiVRn/WiVRn/releases?per_page=30";
const ASSET_SUFFIX: &str = "-release.apk";
const CACHE_TTL: Duration = Duration::from_secs(15 * 60);
const HEADSET_ATTEMPTS: u32 = 3;
const HEADSET_DELAY: Duration = Duration::from_millis(2500);

static CANCEL: AtomicBool = AtomicBool::new(false);
static RELEASE_CACHE: Mutex<Option<(Instant, Vec<Value>)>> = Mutex::new(None);

#[derive(Clone)]
pub struct Release {
    pub tag: String,
    pub url: String,
    pub size: u64,
}

#[derive(PartialEq)]
pub enum Match { //WIVRN SERVER = APK version (sorry caps cutis)
    Yes,
    No,
    Unknown,
}

pub fn cancel() {
    CANCEL.store(true, Ordering::Relaxed);
}

pub fn reset_cancel() {
    CANCEL.store(false, Ordering::Relaxed);
}

pub fn cancelled() -> bool {
    CANCEL.load(Ordering::Relaxed)
}

fn wait(time: Duration) -> bool {
    let end = Instant::now() + time;
    while Instant::now() < end {
        if cancelled() {
            return false;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    true
}

pub fn adb_available() -> bool {
    which("adb").is_some()
}

pub fn ready_serial() -> Option<String> { //device typ
    run("adb", &["devices"])
    .lines()
    .filter_map(|line| {
        let mut parts = line.split_whitespace();
        Some((parts.next()?, parts.next()?))
    })
    .find(|(_, state)| *state == "device")
    .map(|(serial, _)| serial.to_string())
}

pub fn wait_for_serial(on_retry: &dyn Fn(u32, u32)) -> Option<String> {
    for attempt in 1..=HEADSET_ATTEMPTS {
        if let Some(serial) = ready_serial() {
            return Some(serial);
        }
        if attempt == HEADSET_ATTEMPTS || cancelled() {
            break;
        }
        on_retry(attempt + 1, HEADSET_ATTEMPTS);
        if !wait(HEADSET_DELAY) {
            break;
        }
    }
    None
}

pub fn version_key(text: &str) -> Option<(u32, u32)> { // V key
    for token in text.split(|c: char| !c.is_ascii_digit() && c != '.') {
        let mut parts = token.split('.');
        let major = parts.next().and_then(|p| p.parse().ok());
        let minor = parts.next().and_then(|p| p.parse().ok());
        if let (Some(a), Some(b)) = (major, minor) {
            return Some((a, b));
        }
    }
    None
}

pub fn server_version() -> Option<(u32, u32)> {
    if let Some(v) = version_key(&run("wivrn-server", &["--version"])) {
        return Some(v);
    }

    run("flatpak", &["list", "--app", "--columns=application,version"])
    .lines()
    .find(|line| line.starts_with(WIVRN_FLATPAK_ID))
    .and_then(version_key_after_id)
}

fn version_key_after_id(line: &str) -> Option<(u32, u32)> {
    version_key(line.split_whitespace().nth(1)?)
}

fn fetch_json(url: &str) -> Option<Value> {
    let text = run_long("curl", &[
        "-sL",
        "-A", "yakuda-connect",
        "--retry", "3",
        "--retry-delay", "2",
        "--connect-timeout", "10",
        "-H", "Accept: application/vnd.github+json",
        url,
    ]);
    serde_json::from_str(&text).ok()
}

fn cached_releases() -> Option<Vec<Value>> {
    let cache = RELEASE_CACHE.lock().ok()?;
    let (time, list) = cache.as_ref()?;
    (time.elapsed() < CACHE_TTL).then(|| list.clone())
}

fn store_releases(list: &[Value]) {
    if let Ok(mut cache) = RELEASE_CACHE.lock() {
        *cache = Some((Instant::now(), list.to_vec()));
    }
}

fn fetch_releases(server: Option<(u32, u32)>) -> Vec<Value> {
    if let Some(list) = cached_releases() {
        return list;
    }
    if let Some(Value::Array(list)) = fetch_json(RELEASES_API)
        && list.iter().any(|r| apk_of(r).is_some()) {
            store_releases(&list);
            return list;
        }

    let mut list = Vec::new();
    if let Some((a, b)) = server
        && let Some(rel @ Value::Object(_)) = fetch_json(&format!("{}/tags/v{}.{}", RELEASES_BASE, a, b)) {
            list.push(rel);
        }
    if let Some(rel @ Value::Object(_)) = fetch_json(&format!("{}/latest", RELEASES_BASE)) {
        list.push(rel);
    }
    list
}

fn apk_of(release: &Value) -> Option<Release> {
    let tag = release["tag_name"].as_str()?.to_string();
    let asset = release["assets"].as_array()?.iter().find(|a| {
        let name = a["name"].as_str().unwrap_or("");
        name.ends_with(ASSET_SUFFIX) && !name.to_lowercase().contains("source")
    })?;
    let url = asset["browser_download_url"].as_str()?.to_string();
    let size = asset["size"].as_u64().unwrap_or(0);
    Some(Release { tag, url, size })
}

pub fn pick_release(server: Option<(u32, u32)>) -> Option<(Release, Match)> {
    let list: Vec<(bool, Release)> = fetch_releases(server)
    .iter()
    .filter(|r| !r["draft"].as_bool().unwrap_or(false))
    .filter_map(|r| Some((r["prerelease"].as_bool().unwrap_or(false), apk_of(r)?)))
    .collect();

    if let Some(key) = server
        && let Some((_, rel)) = list.iter().find(|(_, r)| version_key(&r.tag) == Some(key)) {
            return Some((rel.clone(), Match::Yes));
        }

    let newest = list.iter().find(|(pre, _)| !pre).or(list.first())?.1.clone();
    let matched = if server.is_some() { Match::No } else { Match::Unknown };
    Some((newest, matched))
}

fn is_apk(path: &Path) -> bool { //Ark zip tar.gz etc
    let mut magic = [0u8; 4];
    File::open(path)
    .and_then(|mut f| f.read_exact(&mut magic))
    .map(|_| &magic == b"PK\x03\x04")
    .unwrap_or(false)
}

pub fn download(rel: &Release, status: &dyn Fn(String)) -> Result<PathBuf, String> {
    let home = std::env::var("HOME").unwrap_or_default();
    let dir = PathBuf::from(format!("{}/.cache/yakuda-connect-rust", home));
    download_to(rel, &dir, status)
}

pub fn download_to(rel: &Release, dir: &Path, status: &dyn Fn(String)) -> Result<PathBuf, String> {
    let bad_file = || i18n::tr("apk_status_bad_file");
    std::fs::create_dir_all(dir).map_err(|_| bad_file())?;

    let dest = dir.join(format!("wivrn-{}.apk", rel.tag.trim_start_matches('v')));
    let part = dir.join("download.part");

    let mut child = Command::new("curl")
    .args(["-fsSL", "-A", "yakuda-connect", "--retry", "3", "--retry-delay", "2", "-o"])
    .arg(&part)
    .arg(&rel.url)
    .spawn()
    .map_err(|_| bad_file())?;

    let ok = loop {
        if cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(&part);
            return Err(i18n::tr("apk_status_cancelled"));
        }
        let done = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        status(progress_text(done, rel.size));

        match child.try_wait() {
            Ok(Some(exit)) => break exit.success(),
            Ok(None) => std::thread::sleep(Duration::from_millis(250)),
            Err(_) => break false,
        }
    };

    if !ok || !is_apk(&part) {
        let _ = std::fs::remove_file(&part);
        return Err(bad_file());
    }
    std::fs::rename(&part, &dest).map_err(|_| bad_file())?;
    Ok(dest)
}

fn progress_text(done: u64, total: u64) -> String {
    let mb = |bytes: u64| format!("{:.1}", bytes as f64 / 1_000_000.0);
    if total == 0 {
        return i18n::tr("apk_status_downloading_nototal").replace("{done}", &mb(done));
    }
    let percent = (done * 100 / total).min(100);
    i18n::tr("apk_status_downloading")
    .replace("{done}", &mb(done))
    .replace("{total}", &mb(total))
    .replace("{percent}", &percent.to_string())
}

pub fn install(serial: &str, apk: &Path) -> Result<(), String> {
    let out = Command::new(program("adb"))
    .args(["-s", serial, "install", "-r"])
    .arg(apk)
    .output()
    .map_err(|e| e.to_string())?;

    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
                       String::from_utf8_lossy(&out.stderr)
    );
    if out.status.success() && text.contains("Success") {
        Ok(())
    } else {
        Err(text.trim().to_string())
    }
}
