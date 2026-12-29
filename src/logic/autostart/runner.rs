use crate::logic::autostart::apps::App;
use crate::logic::system::{i18n, scale};
use crate::logic::system::shell::{self, run_ok};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const VR_GROUP: &str = "vr";

const STOP_WAIT: Duration = Duration::from_secs(3);
const TICK: Duration = Duration::from_millis(100);

static RUNNING: Mutex<Vec<(String, Child)>> = Mutex::new(Vec::new());
static KILLS: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
static PENDING: Mutex<Vec<(String, u64)>> = Mutex::new(Vec::new());
static NEXT_TOKEN: AtomicU64 = AtomicU64::new(1);

fn lock_running() -> MutexGuard<'static, Vec<(String, Child)>> {
    RUNNING.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn lock_kills() -> MutexGuard<'static, Vec<(String, String)>> {
    KILLS.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn lock_pending() -> MutexGuard<'static, Vec<(String, u64)>> {
    PENDING.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn start_all(apps: &[App]) -> usize {
    apps.iter()
    .filter(|app| !app.cmd.trim().is_empty())
    .filter(|app| !group_running(&app_group(app)))
    .map(|app| start_group(&app_group(app), std::slice::from_ref(app)))
    .sum()
}

pub fn app_group(app: &App) -> String {
    format!("{VR_GROUP}:{}", app.cmd.trim())
}

pub fn start_group(group: &str, apps: &[App]) -> usize {
    stop_group(group);
    let children: Vec<(String, Child)> = apps
    .iter()
    .filter_map(spawn)
    .map(|child| (group.to_string(), child))
    .collect();
    let count = children.len();
    lock_running().extend(children);
    lock_kills().extend(
        apps.iter()
        .filter(|app| !app.cmd.trim().is_empty())
        .map(|app| app.kill.trim().to_string())
        .filter(|kill| !kill.is_empty())
        .map(|kill| (group.to_string(), kill)),
    );
    count
}

pub fn start_all_staggered(apps: &[App], gap: Duration) -> usize {
    if gap.is_zero() {
        return start_all(apps);
    }
    let jobs: Vec<(String, App)> = apps
    .iter()
    .filter(|app| !app.cmd.trim().is_empty())
    .filter(|app| !group_running(&app_group(app)))
    .map(|app| (app_group(app), app.clone()))
    .collect();
    start_staggered(VR_GROUP, jobs, gap)
}

pub fn start_group_staggered(group: &str, apps: &[App], gap: Duration) -> usize {
    if gap.is_zero() {
        return start_group(group, apps);
    }
    stop_group(group);
    let jobs: Vec<(String, App)> = apps
    .iter()
    .filter(|app| !app.cmd.trim().is_empty())
    .map(|app| (group.to_string(), app.clone()))
    .collect();
    start_staggered(group, jobs, gap)
}

pub fn add_group_staggered(group: &str, apps: &[App], gap: Duration) -> usize {
    let jobs: Vec<(String, App)> = apps
    .iter()
    .filter(|app| !app.cmd.trim().is_empty())
    .map(|app| (group.to_string(), app.clone()))
    .collect();
    if !gap.is_zero() {
        return start_staggered(group, jobs, gap);
    }
    for (group, app) in &jobs {
        add_started(group, app);
    }
    jobs.len()
}

fn start_staggered(key: &str, jobs: Vec<(String, App)>, gap: Duration) -> usize {
    let count = jobs.len();
    if count == 0 {
        return 0;
    }
    let token = NEXT_TOKEN.fetch_add(1, Ordering::SeqCst);
    let key = key.to_string();
    lock_pending().push((key.clone(), token));
    std::thread::spawn(move || {
        for (index, (group, app)) in jobs.iter().enumerate() {
            if index > 0 && !wait_pending(&key, token, gap) {
                return;
            }
            let pending = lock_pending();
            if !pending.iter().any(|(name, id)| *name == key && *id == token) {
                return;
            }
            add_started(group, app);
            drop(pending);
        }
        lock_pending().retain(|(name, id)| !(*name == key && *id == token));
    });
    count
}

fn wait_pending(key: &str, token: u64, gap: Duration) -> bool {
    let deadline = Instant::now() + gap;
    while Instant::now() < deadline {
        if !lock_pending().iter().any(|(name, id)| name == key && *id == token) {
            return false;
        }
        std::thread::sleep(TICK);
    }
    true
}

fn add_started(group: &str, app: &App) {
    let Some(child) = spawn(app) else { return; };
    lock_running().push((group.to_string(), child));
    let kill = app.kill.trim();
    if !kill.is_empty() {
        lock_kills().push((group.to_string(), kill.to_string()));
    }
}

pub fn stop_all() {
    stop_where(|name| name.starts_with(VR_GROUP));
}

pub fn stop_group(group: &str) {
    stop_where(|name| name == group);
}

pub fn stop_everything() {
    stop_where(|_| true);
}

fn stop_where(hit: impl Fn(&str) -> bool) {
    take_where(&mut lock_pending(), &hit);
    run_kills(&hit);
    let mut children = take_where(&mut lock_running(), &hit);
    if children.is_empty() {
        return;
    }
    for child in &children {
        signal_group(child.id(), "TERM");
    }
    let deadline = Instant::now() + STOP_WAIT;
    while Instant::now() < deadline && children.iter_mut().any(alive) {
        std::thread::sleep(TICK);
    }
    for child in &mut children {
        if alive(child) {
            signal_group(child.id(), "KILL");
        }
        let _ = child.try_wait();
    }
}

fn run_kills(hit: &impl Fn(&str) -> bool) {
    let kills = take_where(&mut lock_kills(), hit);
    for kill in kills {
        run_ok("bash", &["-c", &kill]);
    }
}

fn take_where<T>(list: &mut Vec<(String, T)>, hit: &impl Fn(&str) -> bool) -> Vec<T> {
    let (taken, kept): (Vec<_>, Vec<_>) = std::mem::take(list).into_iter().partition(|(group, _)| hit(group));
    *list = kept;
    taken.into_iter().map(|(_, item)| item).collect()
}

pub fn any_running() -> bool {
    let mut running = lock_running();
    running.retain_mut(|(_, child)| alive(child));
    running.iter().any(|(name, _)| name.starts_with(VR_GROUP))
}

pub fn group_running(group: &str) -> bool {
    let mut running = lock_running();
    running.retain_mut(|(_, child)| alive(child));
    running.iter().any(|(name, _)| name == group)
}

pub fn count() -> usize {
    let mut running = lock_running();
    running.retain_mut(|(_, child)| alive(child));
    running.len()
}

pub fn guard_targets() -> (Vec<u32>, Vec<String>) {
    let mut running = lock_running();
    running.retain_mut(|(_, child)| alive(child));
    let groups = running.iter().map(|(_, child)| child.id()).collect();
    drop(running);
    let kills = lock_kills().iter().map(|(_, kill)| kill.clone()).collect();
    (groups, kills)
}

fn spawn(app: &App) -> Option<Child> {
    let cmd = app.cmd.trim();
    if cmd.is_empty() {
        return None;
    }
    if app.debug
        && let Some(child) = spawn_debug(cmd)
        {
            return Some(child);
        }
        scale::keep_from(&mut Command::new("bash"))
        .args(["-c", cmd])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .ok()
}

fn spawn_debug(cmd: &str) -> Option<Child> {
    let mut terminal = shell::terminal_command()?;
    let end = shell::quote(&i18n::tr("dashboard_autostart_debug_end"));
    let script = format!("{cmd}; echo; echo {end}; read");
    terminal
    .args(["bash", "-c", &script])
    .process_group(0)
    .spawn()
    .ok()
}

fn alive(child: &mut Child) -> bool {
    let _ = child.try_wait();
    run_ok("kill", &["-0", "--", &format!("-{}", child.id())])
}

fn signal_group(pid: u32, signal: &str) {
    run_ok("kill", &["-s", signal, "--", &format!("-{pid}")]);
}
