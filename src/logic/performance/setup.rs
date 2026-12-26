use crate::logic::install::wivrn_flatpak_only;
use crate::logic::performance::firewall::{self, Kind};
use crate::logic::performance::priority::{self, Realtime};
use crate::logic::performance::root::{self, Failure, Outcome};
use crate::logic::performance::{netbuffers, openxr, runtime, wifi};
use crate::logic::system::shell;

const MANIFESTS: &str = "manifests";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Firewall,
    Netbuffers,
    Wifi,
    OpenXr,
    Realtime,
    Priority,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Done,
    Open,
    Relogin,
    Ignored,
    Waiting,
    Busy,
    NoFirewall,
    ByHand,
    NoWivrn,
    ByWivrn,
    SteamVr,
    Unsupported,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    pub step: Step,
    pub state: State,
    pub firewall: &'static str,
}

impl Step {
    pub fn key(self) -> &'static str {
        match self {
            Step::Firewall => "firewall",
            Step::Netbuffers => "netbuffers",
            Step::Wifi => "wifipower",
            Step::OpenXr => "runtime",
            Step::Realtime => "rtsetup",
            Step::Priority => "priority",
        }
    }
}

impl State {
    pub fn key(self) -> &'static str {
        match self {
            State::Done => "perf_state_done",
            State::Open => "perf_state_open",
            State::Relogin => "perf_state_relogin",
            State::Ignored => "perf_state_ignored",
            State::Waiting => "perf_state_waiting",
            State::Busy => "perf_state_busy",
            State::NoFirewall => "perf_state_no_firewall",
            State::ByHand => "perf_state_by_hand",
            State::NoWivrn => "perf_state_no_wivrn",
            State::ByWivrn => "perf_state_by_wivrn",
            State::SteamVr => "perf_state_steamvr",
            State::Unsupported => "perf_state_unsupported",
        }
    }
}

pub fn scan() -> Vec<Status> {
    let kind = firewall::detect();
    let mut list = vec![
        Status { step: Step::Firewall, state: firewall_state(kind), firewall: kind.name() },
        status(Step::Netbuffers, done_or_open(netbuffers::is_done())),
    ];
    if wifi::connected() && wifi::networkmanager_active() {
        list.push(status(Step::Wifi, done_or_open(wifi::is_persistent() || wifi::powersave_on() == Some(false))));
    }
    list.push(status(Step::OpenXr, if runtime::steamvr_chosen() { State::SteamVr } else if wivrn_flatpak_only() { State::ByWivrn } else { openxr_state(openxr::state()) }));
    match priority::binary() {
        Some(binary) => {
            let realtime = priority::realtime();
            list.push(status(Step::Realtime, realtime_state(realtime)));
            list.push(status(Step::Priority, priority_state(priority::is_set(&binary), realtime)));
        }
        None => list.push(status(Step::Priority, State::Unsupported)),
    }
    list
}

pub fn apply(steps: &[Step]) -> Vec<(Step, Result<(), Failure>)> {
    let kind = firewall::detect();
    let mut results = Vec::new();
    let mut scripts = Vec::new();
    let mut runtime = None;
    let mut repair = None;
    for step in steps {
        let script = match step {
            Step::Firewall => firewall::script(kind),
            Step::Netbuffers => Some(netbuffers::script()),
            Step::Wifi => Some(wifi::script(true)),
            Step::Realtime => priority::realtime_script(),
            Step::Priority => priority::binary().and_then(|binary| priority::script(&binary)),
            Step::OpenXr => match openxr::plan() {
                Ok(plan) => {
                    repair = openxr::repair_manifests();
                    let script = plan.root_script();
                    runtime = script.is_none().then_some(plan);
                    script
                }
                Err(err) => {
                    results.push((*step, Err(Failure::Message(err))));
                    None
                }
            },
        };
        scripts.extend(script.map(|script| (step.key(), script)));
    }
    if let Some((script, true)) = &repair {
        scripts.insert(0, (MANIFESTS, script.clone()));
    }

    let mut cancelled = false;
    for Outcome { name, result } in root::run(&scripts) {
        cancelled |= matches!(result, Err(Failure::Cancelled));
        if let Some(step) = steps.iter().find(|step| step.key() == name) {
            if *step == Step::Firewall && !cancelled {
                firewall::remember(kind, result.is_ok());
            }
            results.push((*step, result));
        }
    }

    if let Some(plan) = runtime.filter(|_| !cancelled) {
        if let Some((script, false)) = &repair {
            shell::run("sh", &["-c", script]);
        }
        results.push((Step::OpenXr, plan.write().map_err(Failure::Message)));
    }
    if let Some((_, result)) = results.iter_mut().find(|(step, result)| *step == Step::OpenXr && result.is_ok()) {
        *result = runtime::forget_steamvr().map_err(Failure::Message);
    }
    results
}

fn status(step: Step, state: State) -> Status {
    Status { step, state, firewall: "" }
}

fn done_or_open(done: bool) -> State {
    if done { State::Done } else { State::Open }
}

fn firewall_state(kind: Kind) -> State {
    match kind {
        Kind::None => State::NoFirewall,
        Kind::Nftables | Kind::Iptables => State::ByHand,
        Kind::Ufw | Kind::Firewalld => done_or_open(firewall::is_done(kind)),
    }
}

fn openxr_state(state: openxr::State) -> State {
    match state {
        openxr::State::Done => State::Done,
        openxr::State::Open => State::Open,
        openxr::State::Busy => State::Busy,
        openxr::State::Missing => State::NoWivrn,
    }
}

fn realtime_state(realtime: Realtime) -> State {
    match realtime {
        Realtime::Ok => State::Done,
        Realtime::Setup => State::Open,
        Realtime::Relogin => State::Relogin,
        Realtime::Ignored => State::Ignored,
        Realtime::Unsupported => State::Unsupported,
    }
}

fn priority_state(is_set: bool, realtime: Realtime) -> State {
    match realtime {
        _ if is_set => State::Done,
        Realtime::Ok => State::Open,
        Realtime::Setup | Realtime::Relogin => State::Waiting,
        Realtime::Ignored | Realtime::Unsupported => State::Unsupported,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn priority_waits_for_realtime_rights() {
        assert_eq!(priority_state(false, Realtime::Setup), State::Waiting);
        assert_eq!(priority_state(false, Realtime::Relogin), State::Waiting);
        assert_eq!(priority_state(false, Realtime::Unsupported), State::Unsupported);
        assert_eq!(priority_state(false, Realtime::Ok), State::Open);
        assert_eq!(priority_state(true, Realtime::Setup), State::Done);
    }

    #[test]
    fn unknown_firewalls_are_left_alone() {
        assert_eq!(firewall_state(Kind::None), State::NoFirewall);
        assert_eq!(firewall_state(Kind::Nftables), State::ByHand);
    }
}
