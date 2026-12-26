use crate::logic::autostart::process_watch;
use crate::logic::config::settings;
use crate::logic::games::recommended::{self, Build};
use crate::logic::games::steam_config;
use crate::logic::system::download::download_until;
use crate::logic::system::shell;
use crate::logic::tools::appimage;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const API: &str = "https://api.github.com/repos";
const TOOLS_DIR: &str = "compatibilitytools.d";
const TOOL_FILE: &str = "compatibilitytool.vdf";
const MARKER: &str = ".yakuda-version";
const ENDINGS: [&str; 4] = [".tar.gz", ".tar.xz", ".tar.zst", ".tgz"];
const V3_FLAGS: [&str; 9] = ["avx", "avx2", "bmi1", "bmi2", "f16c", "fma", "abm", "movbe", "xsave"];
const CHECKED: &str = "proton_checked";
const UPDATES: &str = "proton_updates";
const DAY: u64 = 24 * 60 * 60;

static CANCEL: AtomicBool = AtomicBool::new(false);

pub enum Step {
    Lookup,
    Download(u64),
    Check,
    Unpack,
}

struct Release {
    version: String,
    url: String,
    size: u64,
    sha256: String,
}

pub fn cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}

pub fn cancelled() -> bool {
    CANCEL.load(Ordering::SeqCst)
}

pub fn install(build: &Build, report: &dyn Fn(Step)) -> Result<(), &'static str> {
    CANCEL.store(false, Ordering::SeqCst);
    let dir = steam_config::root().ok_or("games_config_missing")?.join(TOOLS_DIR);
    let target = dir.join(build.id());
    if in_use(&target) {
        return Err("games_proton_in_use");
    }
    report(Step::Lookup);
    let release = latest(build)?;
    let work = dir.join(format!(".{}.part", build.id()));
    clear(&work);
    fs::create_dir_all(work.join("unpacked")).map_err(|_| "games_proton_failed")?;
    let result = prepare(build, &release, &work, report).and_then(|root| swap(&root, &target, &work));
    clear(&work);
    result
}

pub fn updates() -> HashMap<String, String> {
    let saved = settings::get(UPDATES).and_then(|text| serde_json::from_str::<HashMap<String, String>>(&text).ok()).unwrap_or_default();
    saved
    .into_iter()
    .filter(|(key, version)| {
        recommended::builds().into_iter().find(|build| build.key == *key).and_then(version_of).is_some_and(|have| have != *version)
    })
    .collect()
}

pub fn check_daily() {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs());
    let last = settings::get(CHECKED).and_then(|text| text.parse().ok()).unwrap_or(0);
    if now.abs_diff(last) < DAY {
        return;
    }
    let mut found = HashMap::new();
    let mut answered = true;
    for build in recommended::builds() {
        let Some(have) = version_of(build) else { continue; };
        match latest(build) {
            Ok(release) if release.version != have => {
                found.insert(&build.key, release.version);
            }
            Ok(_) => {}
            Err(_) => answered = false,
        }
    }
    if answered {
        settings::set(UPDATES, &serde_json::to_string(&found).unwrap_or_default());
        settings::set(CHECKED, &now.to_string());
    }
}

fn version_of(build: &Build) -> Option<String> {
    let dir = steam_config::root()?.join(TOOLS_DIR).join(build.id());
    fs::read_to_string(dir.join(MARKER)).ok()
}

fn latest(build: &Build) -> Result<Release, &'static str> {
    let data = appimage::github(&format!("{API}/{}/releases?per_page=30", build.repo)).map_err(|_| "games_proton_no_answer")?;
    let v3 = has_v3(&fs::read_to_string("/proc/cpuinfo").unwrap_or_default());
    data
    .as_array()
    .ok_or("games_proton_no_answer")?
    .iter()
    .filter(|release| release["draft"] != true && release["prerelease"] != true)
    .find_map(|release| pick(release, std::env::consts::ARCH, v3))
    .ok_or("games_proton_no_file")
}

fn pick(release: &Value, arch: &str, v3: bool) -> Option<Release> {
    let (_, asset) = release["assets"]
    .as_array()?
    .iter()
    .filter_map(|asset| Some((rank(&asset["name"].as_str()?.to_lowercase(), arch, v3)?, asset)))
    .max_by_key(|(rank, _)| *rank)?;
    Some(Release {
        version: release["tag_name"].as_str()?.into(),
        url: asset["browser_download_url"].as_str()?.into(),
        size: asset["size"].as_u64().unwrap_or(0),
        sha256: asset["digest"].as_str()?.strip_prefix("sha256:")?.into(),
    })
}

fn rank(name: &str, arch: &str, v3: bool) -> Option<u8> {
    if !ENDINGS.iter().any(|end| name.ends_with(end)) || name.contains("-source") || name.contains("-llvm") {
        return None;
    }
    let arm = name.contains("arm64") || name.contains("aarch64");
    if arm || arch == "aarch64" {
        return (arm && arch == "aarch64").then_some(1);
    }
    if name.contains("x86_64_v") {
        return (v3 && name.contains("x86_64_v3")).then_some(2);
    }
    Some(1)
}

fn has_v3(cpuinfo: &str) -> bool {
    let flags: HashSet<&str> = cpuinfo.lines().find(|line| line.starts_with("flags")).map(|line| line.split_whitespace().collect()).unwrap_or_default();
    V3_FLAGS.iter().all(|flag| flags.contains(flag))
}

fn prepare(build: &Build, release: &Release, work: &Path, report: &dyn Fn(Step)) -> Result<PathBuf, &'static str> {
    let archive = work.join("archive");
    let loaded = download_until(&release.url, &archive, &|done| report(Step::Download((done * 100).checked_div(release.size).unwrap_or(0).min(100))), &cancelled);
    if cancelled() {
        return Err("games_proton_cancelled");
    }
    if !loaded {
        return Err("games_proton_download_failed");
    }

    report(Step::Check);
    let sum = shell::run_long("sha256sum", &[&archive.to_string_lossy()]);
    if sum.split_whitespace().next() != Some(release.sha256.as_str()) {
        return Err("games_proton_bad_sum");
    }

    report(Step::Unpack);
    let unpacked = work.join("unpacked");
    let done = Command::new("tar").arg("xf").arg(&archive).arg("-C").arg(&unpacked)
    .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
    .status().is_ok_and(|exit| exit.success());
    let _ = fs::remove_file(archive);
    if !done {
        return Err("games_proton_failed");
    }
    let root = fs::read_dir(&unpacked)
    .map_err(|_| "games_proton_failed")?
    .flatten()
    .map(|entry| entry.path())
    .find(|path| path.join(TOOL_FILE).is_file() && path.join("proton").is_file())
    .ok_or("games_proton_failed")?;
    fs::write(root.join(TOOL_FILE), tool_file(build)).map_err(|_| "games_proton_failed")?;
    fs::write(root.join(MARKER), &release.version).map_err(|_| "games_proton_failed")?;
    if cancelled() { Err("games_proton_cancelled") } else { Ok(root) }
}

fn swap(root: &Path, target: &Path, work: &Path) -> Result<(), &'static str> {
    if in_use(target) {
        return Err("games_proton_in_use");
    }
    let old = work.join("old");
    let had_old = target.exists();
    if had_old {
        fs::rename(target, &old).map_err(|_| "games_proton_failed")?;
    }
    if fs::rename(root, target).is_err() {
        if had_old {
            let _ = fs::rename(&old, target);
        }
        return Err("games_proton_failed");
    }
    Ok(())
}

fn clear(dir: &Path) {
    if dir.exists() && fs::remove_dir_all(dir).is_err() {
        shell::run_long("chmod", &["-R", "u+rwX", &dir.to_string_lossy()]);
        let _ = fs::remove_dir_all(dir);
    }
}

fn in_use(target: &Path) -> bool {
    let path = format!("{}/", target.to_string_lossy().to_lowercase());
    process_watch::command_lines().iter().any(|line| line.contains(&path))
}

fn tool_file(build: &Build) -> String {
    format!(
        "\"compatibilitytools\"\n{{\n  \"compat_tools\"\n  {{\n    \"{}\"\n    {{\n      \"install_path\" \".\"\n      \"display_name\" \"{} (Yakuda Connect)\"\n      \"from_oslist\" \"windows\"\n      \"to_oslist\" \"linux\"\n    }}\n  }}\n}}\n",
        build.id(),
        build.name
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_right_file() {
        let best = |names: &[&'static str], arch, v3| names.iter().filter_map(|name| Some((rank(name, arch, v3)?, *name))).max_by_key(|(rank, _)| *rank).map(|(_, name)| name);
        let cachyos = ["proton-cachyos-slr-arm64.tar.xz", "proton-cachyos-slr-x86_64-llvm.tar.xz", "proton-cachyos-slr-x86_64.sha512sum", "proton-cachyos-slr-x86_64.tar.xz", "proton-cachyos-slr-x86_64_v3-llvm.tar.xz", "proton-cachyos-slr-x86_64_v3.tar.xz"];
        assert_eq!(best(&cachyos, "x86_64", true), Some("proton-cachyos-slr-x86_64_v3.tar.xz"));
        assert_eq!(best(&cachyos, "x86_64", false), Some("proton-cachyos-slr-x86_64.tar.xz"));
        assert_eq!(best(&cachyos, "aarch64", false), Some("proton-cachyos-slr-arm64.tar.xz"));
        assert_eq!(best(&["ge-aarch64.tar.gz", "ge-x86_64.tar.gz"], "x86_64", true), Some("ge-x86_64.tar.gz"));
        assert_eq!(best(&["dsvr-patch-exe.sh", "proton-renegade.tar.xz"], "x86_64", true), Some("proton-renegade.tar.xz"));
        assert_eq!(best(&["proton-rtsp.tar.gz.sha512sum", "proton-rtsp.tar.gz"], "x86_64", true), Some("proton-rtsp.tar.gz"));
    }
}
