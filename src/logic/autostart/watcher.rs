use crate::logic::audio::devices::{self, Kind};
use crate::logic::autostart::apps::{self, Rule};
use crate::logic::autostart::remote::{self, Role};
use crate::logic::autostart::{process_watch, runner};
use crate::logic::config::settings;
use crate::logic::dashboard::{self, session::{self, Link}};
use crate::logic::system::log;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const POWEROFF_KEY: &str = "dashboard_autostart_poweroff";
pub const RULE_STARTED_KEY: &str = "dashboard_autostart_rule_started";
pub const RULE_STOPPED_KEY: &str = "dashboard_autostart_rule_stopped";

const EXTERNAL_KEY: &str = "autostart_external_server";
const STOP_KEY: &str = "stop_apps_on_disconnect";
const RESTART_KEY: &str = "restart_server_on_poweroff";
const DELAY_KEY: &str = "autostart_start_delay";
const GAP_KEY: &str = "autostart_gap";
const MAX_DELAY: u64 = 300;
const MAX_GAP: u64 = 60;
const DEFAULT_DELAY: u64 = 5;
const DEFAULT_GAP: u64 = 3;
const TICK: Duration = Duration::from_secs(1);
#[allow(dead_code)]
const AUDIO_LIMIT: Duration = Duration::from_secs(10);
const DISCONNECT_GRACE: Duration = Duration::from_secs(15);
const TRIGGER_GRACE: Duration = Duration::from_secs(3);
const OVERLAYS: [&str; 2] = ["wayvr", "wlx-overlay-s"];
const EARLY_EXIT: Duration = Duration::from_secs(20);
const RETRY_WAIT: Duration = Duration::from_secs(1);
const MAX_RETRIES: u32 = 15;

static LAUNCHED: AtomicBool = AtomicBool::new(false);
static VR_INSTANT: AtomicBool = AtomicBool::new(false);
static PAUSED: AtomicBool = AtomicBool::new(false);
static HOST: AtomicBool = AtomicBool::new(false);
static GONE_SINCE: Mutex<Option<Instant>> = Mutex::new(None);
static VR_READY_SINCE: Mutex<Option<Instant>> = Mutex::new(None);
static RULES: Mutex<BTreeMap<u64, RuleState>> = Mutex::new(BTreeMap::new());
static RETRIES: Mutex<Vec<Retry>> = Mutex::new(Vec::new());

#[derive(Default)]
struct RuleState {
    launched: bool,
    instant_done: bool,
    off_since: Option<Instant>,
    ready_since: Option<Instant>,
}

struct Retry {
    app: apps::App,
    started: Instant,
    gone_since: Option<Instant>,
    tries: u32,
}

#[allow(dead_code)]
#[derive(Clone, Copy)]
enum VrAudio {
    Both,
    SoundOnly,
    Missing,
    Unknown,
}

impl VrAudio {
    #[allow(dead_code)]
    fn now() -> VrAudio {
        if !devices::available() {
            return VrAudio::Unknown;
        }
        match (devices::headset_has(Kind::Sink), devices::headset_has(Kind::Source)) {
            (true, true) => VrAudio::Both,
            (true, false) => VrAudio::SoundOnly,
            _ => VrAudio::Missing,
        }
    }
}

fn lock_gone() -> MutexGuard<'static, Option<Instant>> {
    GONE_SINCE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn lock_rules() -> MutexGuard<'static, BTreeMap<u64, RuleState>> {
    RULES.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn lock_vr_ready() -> MutexGuard<'static, Option<Instant>> {
    VR_READY_SINCE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn lock_retries() -> MutexGuard<'static, Vec<Retry>> {
    RETRIES.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn external_enabled() -> bool {
    settings::get(EXTERNAL_KEY).as_deref() != Some("false")
}

pub fn set_external_enabled(on: bool) {
    settings::set(EXTERNAL_KEY, if on { "true" } else { "false" });
}

pub fn stop_on_disconnect_enabled() -> bool {
    settings::get(STOP_KEY).as_deref() != Some("false")
}

pub fn set_stop_on_disconnect_enabled(on: bool) {
    settings::set(STOP_KEY, if on { "true" } else { "false" });
}

pub fn restart_on_poweroff_enabled() -> bool {
    settings::get(RESTART_KEY).as_deref() != Some("false")
}

pub fn set_restart_on_poweroff_enabled(on: bool) {
    settings::set(RESTART_KEY, if on { "true" } else { "false" });
}

pub fn start_delay() -> u64 {
    seconds(DELAY_KEY, DEFAULT_DELAY, MAX_DELAY)
}

pub fn set_start_delay(secs: u64) {
    settings::set(DELAY_KEY, &secs.min(MAX_DELAY).to_string());
}

pub fn gap() -> u64 {
    seconds(GAP_KEY, DEFAULT_GAP, MAX_GAP)
}

pub fn set_gap(secs: u64) {
    settings::set(GAP_KEY, &secs.min(MAX_GAP).to_string());
}

pub fn reset_timing() {
    set_start_delay(DEFAULT_DELAY);
    set_gap(DEFAULT_GAP);
}

fn seconds(key: &str, default: u64, max: u64) -> u64 {
    settings::get(key).and_then(|value| value.parse().ok()).unwrap_or(default).min(max)
}

pub fn set_paused(on: bool) {
    PAUSED.store(on, Ordering::SeqCst);
}

pub fn set_host() {
    HOST.store(true, Ordering::SeqCst);
}

pub fn close_programs() -> usize {
    lock_retries().clear();
    let count = runner::count();
    runner::stop_everything();
    count
}

pub fn rearm() -> usize {
    let count = close_programs();
    *lock_gone() = None;
    *lock_vr_ready() = None;
    reset_rules();
    VR_INSTANT.store(false, Ordering::SeqCst);
    LAUNCHED.store(false, Ordering::SeqCst);
    count
}

pub fn spawn(on_change: impl Fn(&'static str) + Send + 'static) {
    std::thread::spawn(move || loop {
        std::thread::sleep(TICK);
        if let Some(key) = step() {
            on_change(key);
        }
    });
}

pub fn step() -> Option<&'static str> {
    if !dashboard::is_running() {
        *lock_gone() = None;
        lock_retries().clear();
        let rules = reset_rules();
        let vr = LAUNCHED.swap(false, Ordering::SeqCst) | VR_INSTANT.swap(false, Ordering::SeqCst);
        return (vr || rules).then(|| {
            runner::stop_everything();
            "dashboard_autostart_auto_stopped"
        });
    }
    let rule_key = step_rules();
    retry_overlays();
    step_vr().or(rule_key)
}

fn step_vr() -> Option<&'static str> {
    if LAUNCHED.load(Ordering::SeqCst) || VR_INSTANT.load(Ordering::SeqCst) {
        if !gone_too_long() {
            if LAUNCHED.load(Ordering::SeqCst) {
                return None;
            }
            return start_vr();
        }
        VR_INSTANT.store(false, Ordering::SeqCst);
        lock_retries().clear();
        if switched_off() {
            LAUNCHED.store(false, Ordering::SeqCst);
            reset_rules();
            runner::stop_everything();
            return Some(POWEROFF_KEY);
        }
        let running = runner::any_running();
        if running && !stop_on_disconnect_enabled() {
            return None;
        }
        LAUNCHED.store(false, Ordering::SeqCst);
        if !running {
            return None;
        }
        runner::stop_all();
        return Some("dashboard_autostart_disconnected");
    }
    start_vr()
}

fn start_vr() -> Option<&'static str> {
    if PAUSED.load(Ordering::SeqCst) || !allowed() || session::link() == Link::None {
        *lock_vr_ready() = None;
        return None;
    }
    let list: Vec<apps::App> = apps::load().into_iter().filter(|app| app.enabled).collect();
    if list.iter().all(|app| app.cmd.trim().is_empty()) {
        return None;
    }
    let (instant, timed): (Vec<apps::App>, Vec<apps::App>) = list.into_iter().partition(|app| app.instant);
    let waited = lock_vr_ready().get_or_insert_with(Instant::now).elapsed();
    let delay = Duration::from_secs(start_delay());
    let mut key = None;
    if !instant.is_empty() && !VR_INSTANT.load(Ordering::SeqCst) {
        VR_INSTANT.store(true, Ordering::SeqCst);
        let count = runner::start_all(&instant);
        log::info(format!("Autostart: headset is there, {count} first program(s) started"));
        if count > 0 {
            key = Some("dashboard_autostart_auto_started");
            *lock_retries() = instant.into_iter().filter(is_overlay).map(|app| Retry { app, started: Instant::now(), gone_since: None, tries: 0 }).collect();
        }
    }
    if waited < delay {
        return key;
    }
    *lock_vr_ready() = None;
    LAUNCHED.store(true, Ordering::SeqCst);
    let count = runner::start_all_staggered(&timed, Duration::from_secs(gap()));
    if count > 0 {
        log::info(format!("Autostart: {count} more program(s) started"));
    } else {
        return key;
    }
    Some("dashboard_autostart_auto_started")
}

#[allow(dead_code)]
fn first_ready(waited: Duration, delay: Duration, audio: VrAudio) -> bool {
    match audio {
        VrAudio::Both => true,
        VrAudio::SoundOnly | VrAudio::Unknown => waited >= delay,
        VrAudio::Missing => waited >= delay + AUDIO_LIMIT,
    }
}

fn is_overlay(app: &apps::App) -> bool {
    let cmd = app.cmd.to_lowercase();
    OVERLAYS.iter().any(|name| cmd.contains(name))
}

fn retry_overlays() {
    let mut retries = lock_retries();
    if retries.is_empty() || session::link() == Link::None {
        return;
    }
    retries.retain_mut(|retry| {
        let group = runner::app_group(&retry.app);
        if runner::group_running(&group) {
            return retry.started.elapsed() < EARLY_EXIT;
        }
        let since = *retry.gone_since.get_or_insert_with(Instant::now);
        if since.elapsed() < RETRY_WAIT {
            return true;
        }
        if retry.tries == MAX_RETRIES {
            return false;
        }
        retry.tries += 1;
        log::info(format!("Autostart: {} closed right away, attempt {}", retry.app.name, retry.tries));
        retry.gone_since = None;
        retry.started = Instant::now();
        runner::start_group(&group, std::slice::from_ref(&retry.app));
        true
    });
}

pub fn forget_retry(group: &str) {
    lock_retries().retain(|retry| runner::app_group(&retry.app) != group);
}

fn step_rules() -> Option<&'static str> {
    let rules = apps::load_rules();
    let mut states = lock_rules();
    let mut key = drop_removed(&rules, &mut states);
    if !rules.iter().any(Rule::armed) && !states.values().any(|state| state.launched || state.instant_done) {
        return key;
    }
    let vr = session::link() != Link::None;
    let names = process_watch::snapshot();
    let lines = if rules.iter().any(|rule| rule.armed() && process_watch::needs_lines(&rule.triggers)) {
        process_watch::command_lines()
    } else {
        Vec::new()
    };
    for rule in &rules {
        let group = rule_group(rule.id);
        let state = states.entry(rule.id).or_default();
        let triggers = rule.armed() && process_watch::all_running(&rule.triggers, &names, &lines);
        if triggers && vr {
            state.off_since = None;
            if !state.launched && !PAUSED.load(Ordering::SeqCst) && allowed() {
                if !state.instant_done {
                    state.instant_done = true;
                    if runner::group_running(&group) {
                        state.launched = true;
                        continue;
                    }
                }
                let since = *state.ready_since.get_or_insert_with(Instant::now);
                if since.elapsed() < Duration::from_secs(start_delay()) {
                    continue;
                }
                state.ready_since = None;
                state.launched = true;
                let instant: Vec<apps::App> = rule.apps.iter().filter(|app| app.instant).cloned().collect();
                if !instant.is_empty() {
                    runner::start_group(&group, &instant);
                    key = Some(RULE_STARTED_KEY);
                }
                let timed: Vec<apps::App> = rule.apps.iter().filter(|app| !app.instant).cloned().collect();
                let gap = Duration::from_secs(gap());
                let started = if runner::group_running(&group) {
                    runner::add_group_staggered(&group, &timed, gap)
                } else {
                    runner::start_group_staggered(&group, &timed, gap)
                };
                if started > 0 {
                    key = Some(RULE_STARTED_KEY);
                }
            }
            continue;
        }
        state.ready_since = None;
        if !state.launched && !state.instant_done {
            continue;
        }
        let grace = if !rule.armed() {
            Duration::ZERO
        } else if triggers {
            DISCONNECT_GRACE
        } else {
            TRIGGER_GRACE
        };
        let since = *state.off_since.get_or_insert_with(Instant::now);
        if since.elapsed() < grace {
            continue;
        }
        state.off_since = None;
        let stop = if !rule.armed() {
            true
        } else if triggers {
            stop_on_disconnect_enabled()
        } else {
            rule.stop_with
        };
        let running = runner::group_running(&group);
        if running && !stop {
            continue;
        }
        state.launched = false;
        state.instant_done = false;
        if running {
            runner::stop_group(&group);
            key = Some(RULE_STOPPED_KEY);
        }
    }
    key
}

fn drop_removed(rules: &[Rule], states: &mut BTreeMap<u64, RuleState>) -> Option<&'static str> {
    let removed: Vec<u64> = states
    .keys()
    .copied()
    .filter(|id| !rules.iter().any(|rule| rule.id == *id))
    .collect();
    let mut key = None;
    for id in removed {
        let launched = states.remove(&id).is_some_and(|state| state.launched || state.instant_done);
        let group = rule_group(id);
        if launched && runner::group_running(&group) {
            runner::stop_group(&group);
            key = Some(RULE_STOPPED_KEY);
        }
    }
    key
}

fn reset_rules() -> bool {
    let mut states = lock_rules();
    let any = states.values().any(|state| state.launched || state.instant_done);
    states.clear();
    any
}

pub fn rule_group(id: u64) -> String {
    format!("rule-{id}")
}

fn allowed() -> bool {
    HOST.load(Ordering::SeqCst) || dashboard::is_own() || ((dashboard::is_ours() || external_enabled()) && !remote::alive(Role::Host))
}

fn gone_too_long() -> bool {
    let connected = session::link() != Link::None;
    let mut since = lock_gone();
    if connected {
        *since = None;
        return false;
    }
    let start = *since.get_or_insert_with(Instant::now);
    if start.elapsed() < DISCONNECT_GRACE {
        return false;
    }
    *since = None;
    true
}

fn switched_off() -> bool {
    restart_on_poweroff_enabled() && dashboard::is_ours() && session::stale_session()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_programs_wait_for_the_vr_audio() {
        let secs = Duration::from_secs;
        assert!(first_ready(secs(0), secs(5), VrAudio::Both));
        assert!(!first_ready(secs(4), secs(5), VrAudio::SoundOnly));
        assert!(first_ready(secs(5), secs(5), VrAudio::SoundOnly));
        assert!(first_ready(secs(5), secs(5), VrAudio::Unknown));
        assert!(!first_ready(secs(14), secs(5), VrAudio::Missing));
        assert!(first_ready(secs(15), secs(5), VrAudio::Missing));
    }
}
