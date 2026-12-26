use crate::logic::system::shell;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const STATE_FILE: &str = ".cache/yakuda-connect-rust/adb_state.json";
const MTP_BACKENDS: [&str; 5] = ["gvfsd-mtp", "kiod5", "mtpfs", "jmtpfs", "simple-mtpfs"];
const UDEV_RELOAD: &str = "udevadm control --reload-rules && udevadm trigger";
const SERVER_SETTLE: Duration = Duration::from_millis(1500);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AdbState {
    Ok,
    NoAdb,
    Mismatch,
    Unauthorized,
    NoPermission,
    Offline,
    NoDevice,
}

pub struct Probe {
    pub state: AdbState,
    pub updated: Option<(String, String)>,
    pub mtp_busy: bool,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct Remembered {
    package: String,
    client: String,
    time: u64,
}

pub fn probe() -> Probe {
    Probe {
        state: probe_state(),
        updated: updated_since_success(),
        mtp_busy: mtp_busy(),
    }
}

pub fn probe_state() -> AdbState {
    if shell::which("adb").is_none() {
        return AdbState::NoAdb;
    }
    let adb = shell::quote(&shell::program("adb").display().to_string());
    let text = shell::run("sh", &["-c", &format!("{adb} devices 2>&1")]);
    let low = text.to_lowercase();
    if low.contains("doesn't match this client") || low.contains("killing...") {
        return AdbState::Mismatch;
    }
    if low.contains("no permissions") || low.contains("insufficient permissions") {
        return AdbState::NoPermission;
    }
    let mut state = AdbState::NoDevice;
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.to_lowercase().starts_with("list of devices") {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        let Some(device) = parts.get(1) else { continue; };
        match *device {
            "device" => return AdbState::Ok,
            "unauthorized" => state = AdbState::Unauthorized,
            "offline" | "recovery" | "bootloader" if state == AdbState::NoDevice => state = AdbState::Offline,
            _ => {}
        }
    }
    state
}

pub fn remember_success() {
    let state = Remembered {
        package: package_version(),
        client: client_version(),
        time: SystemTime::now().duration_since(UNIX_EPOCH).map(|time| time.as_secs()).unwrap_or_default(),
    };
    let Some(path) = state_path() else { return; };
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string(&state) {
        let _ = fs::write(path, text);
    }
}

pub fn repair(state: AdbState, with_udev: bool) -> (bool, Vec<&'static str>) {
    if state == AdbState::NoAdb {
        return (false, vec!["adb_fix_step_install"]);
    }
    let mut steps = Vec::new();
    if with_udev || state == AdbState::NoPermission {
        steps.push("adb_fix_step_udev");
        if !reload_udev() {
            steps.push("adb_fix_step_udev_failed");
            return (false, steps);
        }
    }
    steps.push("adb_fix_step_restart");
    if !restart_server() {
        steps.push("adb_fix_step_restart_failed");
        return (false, steps);
    }
    thread::sleep(SERVER_SETTLE);
    match probe_state() {
        AdbState::Ok => {
            remember_success();
            steps.push("adb_fix_step_ok");
            (true, steps)
        }
        AdbState::Unauthorized => {
            steps.push("adb_fix_step_confirm");
            (false, steps)
        }
        _ => {
            steps.push("adb_fix_step_still_broken");
            (false, steps)
        }
    }
}

fn updated_since_success() -> Option<(String, String)> {
    let old = load_state().package;
    let new = package_version();
    (!old.is_empty() && !new.is_empty() && old != new).then_some((old, new))
}

fn mtp_busy() -> bool {
    MTP_BACKENDS.iter().any(|name| shell::run_ok("pgrep", &["-x", name]))
}

fn restart_server() -> bool {
    shell::run_ok("adb", &["kill-server"]);
    shell::run_ok("adb", &["start-server"])
}

fn reload_udev() -> bool {
    Command::new("pkexec")
    .args(["sh", "-c", UDEV_RELOAD])
    .status()
    .is_ok_and(|status| status.success())
}

fn client_version() -> String {
    let text = shell::run("adb", &["version"]);
    text.lines()
    .find_map(|line| line.trim().strip_prefix("Version "))
    .and_then(|rest| rest.split_whitespace().next())
    .map(str::to_string)
    .unwrap_or_default()
}

fn package_version() -> String {
    if shell::find_in_path("pacman")
        && let Some(version) = shell::run("pacman", &["-Q", "android-tools"]).split_whitespace().nth(1)
        {
            return version.to_string();
        }
        if shell::find_in_path("rpm") {
            let text = shell::run("rpm", &["-q", "--qf", "%{VERSION}-%{RELEASE}", "android-tools"]);
            if !text.is_empty() && !text.contains(' ') {
                return text.trim().to_string();
            }
        }
        if shell::find_in_path("dpkg-query") {
            return shell::run("dpkg-query", &["-W", "-f=${Version}", "adb"]).trim().to_string();
        }
        String::new()
}

fn load_state() -> Remembered {
    state_path()
    .and_then(|path| fs::read_to_string(path).ok())
    .and_then(|text| serde_json::from_str(&text).ok())
    .unwrap_or_default()
}

fn state_path() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    Some(PathBuf::from(home).join(STATE_FILE))
}
