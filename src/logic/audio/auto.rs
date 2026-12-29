use crate::logic::audio::devices::{self, Kind};
use crate::logic::config::settings;
use crate::logic::dashboard::{self, session::{self, Link}};
use crate::logic::system::log;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const HEADSET: &str = "headset";
pub const RETURN_KEY: &str = "audio_return_on_disconnect";
const STATE_FILE: &str = ".cache/yakuda-connect-rust/audio.json";
const TICK: Duration = Duration::from_secs(2);
const GRACE: Duration = Duration::from_secs(10);
const SETTLE: Duration = Duration::from_secs(16);
const REMEMBER: Duration = Duration::from_secs(10);

static STATUS: Mutex<Status> = Mutex::new(Status { connected: false, missing: Vec::new() });
static CHANGED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    pub connected: bool,
    pub missing: Vec<Kind>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct State {
    pc: HashMap<String, String>,
    applied: HashMap<String, String>,
    returned: HashMap<String, String>,
}

struct Worker {
    connected: bool,
    gone_since: Option<Instant>,
    settle_until: Option<Instant>,
    checked: Option<Instant>,
}

pub fn choice(kind: Kind) -> String {
    chosen_or_headset(settings::get(&choice_key(kind)))
}

fn chosen_or_headset(saved: Option<String>) -> String {
    saved.unwrap_or_else(|| HEADSET.into())
}

pub fn choice_text(kind: Kind) -> String {
    settings::get(&text_key(kind)).unwrap_or_default()
}

pub fn set_choice(kind: Kind, name: &str, text: &str) {
    settings::set(&choice_key(kind), name);
    settings::set(&text_key(kind), text);
    CHANGED.store(true, Ordering::SeqCst);
}

pub fn return_enabled() -> bool {
    settings::get(RETURN_KEY).as_deref() != Some("false")
}

pub fn set_return_enabled(on: bool) {
    settings::set(RETURN_KEY, if on { "true" } else { "false" });
}

pub fn status() -> Status {
    lock_status().clone()
}

pub fn spawn(on_change: impl Fn() + Send + 'static) {
    spawn_when(|| true, on_change);
}

pub fn spawn_when(active: impl Fn() -> bool + Send + 'static, on_change: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        if !devices::available() {
            return;
        }
        let mut worker = Worker { connected: false, gone_since: None, settle_until: None, checked: None };
        if active() && !headset_there() {
            leave();
        }
        loop {
            if active() && worker.step() {
                on_change();
            }
            std::thread::sleep(TICK);
        }
    });
}

pub fn release() {
    if devices::available() && !dashboard::is_running() {
        leave();
    }
}

impl Worker {
    fn step(&mut self) -> bool {
        let running = dashboard::is_running();
        let there = running && session::link() != Link::None;
        if there {
            self.gone_since = None;
            if !self.connected {
                self.connected = true;
                log::info("Headset connected");
                self.settle_until = Some(Instant::now() + SETTLE);
                remember();
            } else if CHANGED.swap(false, Ordering::SeqCst) {
                self.settle_until = Some(Instant::now() + SETTLE);
            }
            if self.settle_until.is_none() && self.due() {
                watch();
            }
            return self.settle();
        }
        CHANGED.store(false, Ordering::SeqCst);
        if self.connected {
            let since = *self.gone_since.get_or_insert_with(Instant::now);
            if running && since.elapsed() < GRACE {
                return false;
            }
            self.connected = false;
            log::info("Headset disconnected");
            self.settle_until = None;
            leave();
            set_status(false, Vec::new());
            return true;
        }
        if running && self.due() {
            remember();
        }
        false
    }

    fn due(&mut self) -> bool {
        let due = self.checked.is_none_or(|last| last.elapsed() >= REMEMBER);
        if due {
            self.checked = Some(Instant::now());
        }
        due
    }

    fn settle(&mut self) -> bool {
        let Some(until) = self.settle_until else {
            return false;
        };
        let last = Instant::now() >= until;
        if last {
            self.settle_until = None;
        }
        let mut state = load();
        let mut moved = false;
        let mut missing = Vec::new();
        for kind in Kind::ALL {
            let word = kind.word();
            let current = devices::default(kind);
            let chosen = target(kind, &choice(kind));
            let back = chosen.is_none() && state.returned.get(word) == Some(&current);
            let Some(target) = chosen.or_else(|| back.then(|| kind.headset().to_string())) else {
                continue;
            };
            if !names(kind).contains(&target) {
                if !back {
                    missing.push(kind);
                }
            } else if current != target && devices::set_default(kind, &target) {
                state.applied.insert(word.to_string(), target);
                moved = true;
            }
        }
        if last {
            state.returned.clear();
        }
        if moved || last {
            save(&state);
        }
        let news = set_status(true, if last { missing } else { Vec::new() });
        moved || news || last
    }
}

fn headset_there() -> bool {
    dashboard::is_running() && session::link() != Link::None
}

fn remember() {
    let mut state = load();
    let mut changed = false;
    for kind in Kind::ALL {
        let current = devices::default(kind);
        if devices::is_pc(&current) && state.pc.get(kind.word()) != Some(&current) {
            state.pc.insert(kind.word().to_string(), current);
            changed = true;
        }
    }
    if changed {
        save(&state);
    }
}

fn watch() {
    let mut state = load();
    let before = state.applied.clone();
    for kind in Kind::ALL {
        let word = kind.word();
        let current = devices::default(kind);
        if devices::is_headset(&current) {
            state.applied.insert(word.to_string(), current);
        } else if state.applied.get(word).is_some_and(|applied| *applied != current && names(kind).contains(applied)) {
            state.applied.remove(word);
        }
    }
    if state.applied != before {
        save(&state);
    }
}

fn leave() {
    let mut state = load();
    let applied = std::mem::take(&mut state.applied);
    state.returned.clear();
    if return_enabled() {
        for kind in Kind::ALL {
            let word = kind.word();
            let current = devices::default(kind);
            let Some(target) = after_vr(&current, applied.get(word), state.pc.get(word), &names(kind)) else {
                continue;
            };
            if devices::set_default(kind, &target) && (devices::is_headset(&current) || applied.get(word).is_some_and(|name| devices::is_headset(name))) {
                state.returned.insert(word.to_string(), target);
            }
        }
    }
    save(&state);
}

fn target(kind: Kind, choice: &str) -> Option<String> {
    match choice {
        "" => None,
        HEADSET => Some(kind.headset().to_string()),
        name => Some(name.to_string()),
    }
}

fn after_vr(current: &str, applied: Option<&String>, pc: Option<&String>, names: &[String]) -> Option<String> {
    let vanished = applied.is_some_and(|name| !names.contains(name));
    if !devices::is_headset(current) && !vanished && applied.map(String::as_str) != Some(current) {
        return None;
    }
    let before = pc.filter(|name| names.contains(name) && *name != current);
    let first = || names.iter().find(|name| devices::is_pc(name));
    let target = if devices::is_headset(current) { before.or_else(first) } else { before };
    target.cloned()
}

fn names(kind: Kind) -> Vec<String> {
    devices::list(kind).into_iter().map(|device| device.name).collect()
}

fn set_status(connected: bool, missing: Vec<Kind>) -> bool {
    let mut status = lock_status();
    let next = Status { connected, missing };
    let changed = *status != next;
    *status = next;
    changed
}

fn lock_status() -> MutexGuard<'static, Status> {
    STATUS.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn choice_key(kind: Kind) -> String {
    format!("audio_vr_{}", kind.word())
}

fn text_key(kind: Kind) -> String {
    format!("audio_vr_{}_text", kind.word())
}

fn load() -> State {
    fs::read_to_string(state_file()).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

fn save(state: &State) {
    let path = state_file();
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string_pretty(state) {
        let _ = fs::write(path, text);
    }
}

fn state_file() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(STATE_FILE)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<String> {
        ["wivrn.sink", "speakers", "headphones"].map(String::from).to_vec()
    }

    #[test]
    fn goes_back_to_the_device_from_before() {
        let (headphones, speakers) = ("headphones".to_string(), "speakers".to_string());
        assert_eq!(after_vr("wivrn.sink", None, Some(&headphones), &all()), Some(headphones.clone()));
        assert_eq!(after_vr("headphones", Some(&headphones), Some(&speakers), &all()), Some(speakers));
    }

    #[test]
    fn leaves_your_own_choice_alone() {
        let (headphones, speakers) = ("headphones".to_string(), "speakers".to_string());
        assert_eq!(after_vr("speakers", Some(&headphones), Some(&headphones), &all()), None);
        assert_eq!(after_vr("headphones", None, Some(&speakers), &all()), None);
        assert_eq!(after_vr("headphones", Some(&headphones), Some(&headphones), &all()), None);
    }

    #[test]
    fn finds_another_device_when_the_old_one_is_unplugged() {
        let unplugged = "usb".to_string();
        assert_eq!(after_vr("wivrn.sink", None, Some(&unplugged), &all()), Some("speakers".to_string()));
        assert_eq!(after_vr("wivrn.sink", None, None, &["wivrn.sink".to_string()]), None);
    }

    #[test]
    fn corrects_the_fallback_when_the_headset_device_vanished() {
        let (headset, headphones) = ("wivrn.sink".to_string(), "headphones".to_string());
        let names = ["speakers", "headphones"].map(String::from);
        assert_eq!(after_vr("speakers", Some(&headset), Some(&headphones), &names), Some(headphones.clone()));
        assert_eq!(after_vr("headphones", Some(&headset), Some(&headphones), &names), None);
    }

    #[test]
    fn the_headset_is_the_default() {
        assert_eq!(chosen_or_headset(None), HEADSET);
        assert_eq!(chosen_or_headset(Some(String::new())), "");
        assert_eq!(chosen_or_headset(Some("speakers".into())), "speakers");
    }

    #[test]
    fn nothing_chosen_means_nothing_changes() {
        assert_eq!(target(Kind::Sink, ""), None);
        assert_eq!(target(Kind::Source, HEADSET).as_deref(), Some("wivrn.source"));
        assert_eq!(target(Kind::Sink, "speakers").as_deref(), Some("speakers"));
    }
}
