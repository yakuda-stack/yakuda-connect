use crate::logic::install::{WIVRN_FLATPAK_ID, wivrn_flatpak_only};
use crate::logic::system::exit_guard::start_time;
use crate::logic::system::{log, shell};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

pub const PROC_NAME: &str = "wivrn-server";
pub const SERVICE_UNIT: &str = "wivrn-server.service";
const TERM_TIMEOUT: Duration = Duration::from_secs(4);
const KILL_TIMEOUT: Duration = Duration::from_secs(3);
const TICK: Duration = Duration::from_millis(250);
const START_GRACE: Duration = Duration::from_millis(1500);
const STARTED_FILE: &str = ".cache/yakuda-connect-rust/server.started";

static CHILD: Mutex<Option<Child>> = Mutex::new(None);
static LAST_EXIT: Mutex<Option<ExitStatus>> = Mutex::new(None);
static STOP_REQUESTED: AtomicBool = AtomicBool::new(false);

fn lock_child() -> MutexGuard<'static, Option<Child>> {
    CHILD.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn lock_exit() -> MutexGuard<'static, Option<ExitStatus>> {
    LAST_EXIT.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn comm(pid: u32) -> String {
    fs::read_to_string(format!("/proc/{pid}/comm"))
    .map(|text| text.trim().to_string())
    .unwrap_or_default()
}

fn state(pid: u32) -> char {
    let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) else {
        return 'Z';
    };
    stat.rsplit_once(')')
    .and_then(|(_, rest)| rest.trim_start().chars().next())
    .unwrap_or('Z')
}

fn server_pids() -> Vec<u32> {
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    entries
    .filter_map(|entry| entry.ok())
    .filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok())
    .filter(|pid| comm(*pid) == PROC_NAME && state(*pid) != 'Z')
    .collect()
}

fn own_child_alive() -> bool {
    let mut guard = lock_child();
    let Some(child) = guard.as_mut() else {
        return false;
    };
    match child.try_wait() {
        Ok(None) => true,
        Ok(Some(status)) => {
            *lock_exit() = Some(status);
            *guard = None;
            false
        }
        Err(_) => {
            *guard = None;
            false
        }
    }
}

pub fn is_own() -> bool {
    own_child_alive()
}

pub fn is_ours() -> bool {
    own_child_alive() || started_path().and_then(|path| fs::read_to_string(path).ok()).is_some_and(|saved| still_there(&saved, start_time))
}

fn still_there(saved: &str, start_time: impl Fn(u32) -> Option<u64>) -> bool {
    let Some((pid, started)) = saved.trim().split_once(' ') else { return false; };
    let (Ok(pid), Ok(started)) = (pid.parse(), started.parse()) else { return false; };
    start_time(pid) == Some(started)
}

fn started_path() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var("HOME").ok()?).join(STARTED_FILE))
}

fn remember(pid: u32) {
    if let (Some(path), Some(started)) = (started_path(), start_time(pid)) {
        let _ = fs::write(path, format!("{pid} {started}"));
    }
}

pub fn is_running() -> bool {
    own_child_alive() || !server_pids().is_empty()
}

fn server_command(env: &[(String, String)]) -> Command {
    if wivrn_flatpak_only() {
        let mut cmd = Command::new("flatpak");
        cmd.arg("run");
        cmd.args(env.iter().map(|(key, value)| format!("--env={key}={value}")));
        cmd.args(["--command=wivrn-server", WIVRN_FLATPAK_ID]);
        cmd
    } else {
        let mut cmd = Command::new("wivrn-server");
        cmd.envs(env.iter().cloned());
        cmd
    }
}

pub fn log_path() -> Option<String> {
    let home = std::env::var("HOME").ok()?;
    Some(format!("{home}/.cache/yakuda-connect-rust/wivrn-server.log"))
}

fn log_file() -> Option<File> {
    let path = log_path()?;
    fs::create_dir_all(Path::new(&path).parent()?).ok()?;
    File::create(path).ok()
}

pub fn start(env: &[(String, String)]) -> Result<(), String> {
    let running = is_running();
    *lock_exit() = None;
    if running {
        return Ok(());
    }

    let mut cmd = server_command(env);
    cmd.stdin(Stdio::null());
    match log_file() {
        Some(file) => {
            let err = file.try_clone().map(Stdio::from).unwrap_or_else(|_| Stdio::null());
            cmd.stdout(file).stderr(err);
        }
        None => {
            cmd.stdout(Stdio::null()).stderr(Stdio::null());
        }
    }

    let child = cmd.spawn().map_err(|err| {
        log::warn(format!("WiVRn server did not start: {err}"));
        err.to_string()
    })?;
    log::info(format!("WiVRn server started (pid {})", child.id()));
    remember(child.id());
    STOP_REQUESTED.store(false, Ordering::SeqCst);
    *lock_child() = Some(child);
    Ok(())
}

pub fn exited_early() -> bool {
    thread::sleep(START_GRACE);
    own_child_alive();
    if STOP_REQUESTED.load(Ordering::SeqCst) {
        return false;
    }
    lock_exit().take().is_some_and(|status| !status.success())
}

fn signal_all(signal: &str) {
    STOP_REQUESTED.store(true, Ordering::SeqCst);
    own_child_alive();
    let mut pids = server_pids();
    pids.extend(lock_child().as_ref().map(Child::id));
    pids.sort_unstable();
    pids.dedup();
    for pid in pids {
        shell::send_signal(pid, signal);
    }
}

fn wait_gone(timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if !is_running() {
            return true;
        }
        thread::sleep(TICK);
    }
    !is_running()
}

fn stop_user_service() -> bool {
    shell::find_in_path("systemctl")
    && shell::run_ok("systemctl", &["--user", "is-active", "--quiet", SERVICE_UNIT])
    && shell::run_ok("systemctl", &["--user", "stop", SERVICE_UNIT])
}

pub fn stop() -> bool {
    if !is_running() {
        return true;
    }

    log::info("WiVRn server is being stopped");
    signal_all("TERM");
    if wait_gone(TERM_TIMEOUT) {
        return true;
    }

    stop_user_service();
    signal_all("KILL");
    wait_gone(KILL_TIMEOUT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_its_server_after_a_restart_of_the_app() {
        assert!(still_there("5761 4200\n", |pid| (pid == 5761).then_some(4200)));
        assert!(!still_there("5761 4200", |_| Some(9900)));
        assert!(!still_there("5761 4200", |_| None));
        assert!(!still_there("", |_| Some(0)));
    }
}
