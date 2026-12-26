use crate::logic::performance::priority;
use crate::logic::performance::root::Failure;
use crate::logic::performance::setup::{self, State, Status, Step};
use crate::logic::performance::wifi;
use crate::logic::system::{i18n, log};
use crate::{MainWindow, PerformanceLogic, PerformanceRow};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::cell::RefCell;

const GREY: i32 = 0;
const YELLOW: i32 = 1;
const GREEN: i32 = 2;
const RED: i32 = 3;
const BLUE: i32 = 4;

thread_local! {
    static OPEN: RefCell<Vec<Step>> = const { RefCell::new(Vec::new()) };
    static STATES: RefCell<Vec<Status>> = const { RefCell::new(Vec::new()) };
}

struct Wifi {
    connected: bool,
    persistent: bool,
    card: bool,
    powersave: Option<bool>,
}

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<PerformanceLogic>();

    let weak = ui.as_weak();
    logic.on_refresh(move || {
        let Some(ui) = weak.upgrade() else { return; };
        if start(&ui, false) {
            ui.global::<PerformanceLogic>().set_message("".into());
            scan(&ui, Vec::new());
        }
    });

    let weak = ui.as_weak();
    logic.on_ask_setup(move || {
        let Some(ui) = weak.upgrade() else { return; };
        ask_setup(&ui);
    });

    let weak = ui.as_weak();
    logic.on_run_setup(move || {
        let Some(ui) = weak.upgrade() else { return; };
        run_setup(&ui);
    });

    let weak = ui.as_weak();
    logic.on_ask_wifi(move || {
        let Some(ui) = weak.upgrade() else { return; };
        ask_wifi(&ui);
    });

    let weak = ui.as_weak();
    logic.on_run_wifi(move || {
        let Some(ui) = weak.upgrade() else { return; };
        run_wifi(&ui);
    });
}

pub fn states() -> Vec<Status> {
    STATES.with_borrow(Clone::clone)
}

pub fn prepare(ui: &MainWindow, list: &[Status]) {
    show(ui, list, &[]);
    let open = OPEN.with_borrow(Clone::clone);
    let logic = ui.global::<PerformanceLogic>();
    logic.set_message("".into());
    logic.set_done(false);
    logic.set_ask_realtime(open.contains(&Step::Realtime));
    logic.set_realtime(open.contains(&Step::Realtime) && priority::well_tested());
}

fn start(ui: &MainWindow, working: bool) -> bool {
    let logic = ui.global::<PerformanceLogic>();
    if logic.get_busy() {
        return false;
    }
    logic.set_busy(true);
    logic.set_working(working);
    true
}

fn scan(ui: &MainWindow, errors: Vec<(Step, String)>) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let (list, state) = (setup::scan(), wifi_state());
        let _ = weak.upgrade_in_event_loop(move |ui| {
            show(&ui, &list, &errors);
            show_wifi(&ui, &state);
            let logic = ui.global::<PerformanceLogic>();
            logic.set_working(false);
            logic.set_busy(false);
        });
    });
}

fn show(ui: &MainWindow, list: &[Status], errors: &[(Step, String)]) {
    let open: Vec<Step> = list.iter().filter(|status| status.state == State::Open).map(|status| status.step).collect();
    let rows: Vec<PerformanceRow> = list.iter().map(|status| row(status, errors)).collect();
    let logic = ui.global::<PerformanceLogic>();
    logic.set_open_count(open.len() as i32);
    logic.set_rows(ModelRc::new(VecModel::from(rows)));
    OPEN.set(open);
    STATES.set(list.to_vec());
}

fn row(status: &Status, errors: &[(Step, String)]) -> PerformanceRow {
    let name = i18n::tr(&format!("perf_name_{}", status.step.key())).into();
    if let Some((_, err)) = errors.iter().find(|(step, _)| *step == status.step) {
        return PerformanceRow { name, info: err.into(), state: i18n::tr("perf_state_failed").into(), level: RED };
    }
    let info = match (status.step, status.state) {
        (Step::Firewall, State::NoFirewall) => "perf_info_firewall_none".to_string(),
        (Step::Firewall, State::ByHand) => "perf_info_firewall_hand".to_string(),
        (Step::Realtime, State::Unsupported) => "perf_info_rtsetup_unsupported".to_string(),
        (Step::OpenXr, State::SteamVr) => "perf_info_runtime_steamvr".to_string(),
        (Step::OpenXr, State::ByWivrn) => "perf_info_runtime_flatpak".to_string(),
        (Step::Realtime, State::Ignored) => "perf_info_rtsetup_ignored".to_string(),
        (step, _) => format!("perf_info_{}", step.key()),
    };
    let level = match status.state {
        State::Done | State::ByWivrn => GREEN,
        State::Open | State::Relogin | State::Ignored | State::ByHand => YELLOW,
        State::SteamVr => BLUE,
        _ => GREY,
    };
    PerformanceRow {
        name,
        info: i18n::tr(&info).replace("{fw}", status.firewall).into(),
        state: i18n::tr(status.state.key()).into(),
        level,
    }
}

fn ask_setup(ui: &MainWindow) {
    let open = OPEN.with_borrow(Clone::clone);
    let items: Vec<String> = open
        .iter()
        .filter(|step| **step != Step::Realtime)
        .map(|step| format!("•  {}", i18n::tr(&format!("perf_item_{}", step.key()))))
        .collect();
    let logic = ui.global::<PerformanceLogic>();
    logic.set_ask_items(items.join("\n").into());
    logic.set_ask_realtime(open.contains(&Step::Realtime));
    let well_tested = priority::well_tested();
    logic.set_realtime(open.contains(&Step::Realtime) && well_tested);
    logic.set_ask_risk(!well_tested && (open.contains(&Step::Realtime) || open.contains(&Step::Priority)));
    logic.set_ask(!open.is_empty());
}

fn run_setup(ui: &MainWindow) {
    let logic = ui.global::<PerformanceLogic>();
    logic.set_ask(false);
    run_open(ui);
}

pub fn run_open(ui: &MainWindow) {
    let realtime = ui.global::<PerformanceLogic>().get_realtime();
    let steps: Vec<Step> = OPEN.with_borrow(Clone::clone).into_iter().filter(|step| *step != Step::Realtime || realtime).collect();
    run_steps(ui, steps);
}

pub fn run_steps(ui: &MainWindow, steps: Vec<Step>) {
    let logic = ui.global::<PerformanceLogic>();
    if steps.is_empty() || !start(ui, true) {
        return;
    }
    logic.set_message("".into());
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let results = setup::apply(&steps);
        let _ = weak.upgrade_in_event_loop(move |ui| finish(&ui, results));
    });
}

fn finish(ui: &MainWindow, results: Vec<(Step, Result<(), Failure>)>) {
    let relogin = results.iter().any(|(step, result)| *step == Step::Realtime && result.is_ok());
    let mut errors = Vec::new();
    let (mut key, mut level) = if relogin { ("perf_done_relogin", YELLOW) } else { ("perf_done", GREEN) };
    for (step, result) in results {
        match &result {
            Ok(()) => log::info(format!("Performance setup, {step:?}: done")),
            Err(Failure::Message(err)) => log::warn(format!("Performance setup, {step:?}: {err}")),
            Err(_) => log::info(format!("Performance setup, {step:?}: cancelled")),
        }
        match result {
            Ok(()) => {}
            Err(Failure::Cancelled) => (key, level) = ("perf_cancelled", YELLOW),
            Err(Failure::NoPkexec) => (key, level) = ("perf_no_pkexec", RED),
            Err(Failure::Message(err)) => errors.push((step, err)),
        }
    }
    if !errors.is_empty() {
        (key, level) = ("perf_partial", RED);
    }
    let logic = ui.global::<PerformanceLogic>();
    logic.set_message(i18n::tr(key).into());
    logic.set_message_level(level);
    logic.set_done(level == GREEN || relogin && errors.is_empty());
    scan(ui, errors);
}

fn wifi_state() -> Wifi {
    Wifi {
        connected: wifi::connected(),
        persistent: wifi::is_persistent(),
        card: !wifi::interfaces().is_empty(),
        powersave: wifi::powersave_on(),
    }
}

fn show_wifi(ui: &MainWindow, state: &Wifi) {
    let (key, level) = match state {
        Wifi { persistent: true, .. } => ("perf_wifi_state_off", GREEN),
        Wifi { card: false, .. } => ("perf_wifi_state_no_card", GREY),
        Wifi { powersave: Some(true), .. } => ("perf_wifi_state_on", YELLOW),
        Wifi { powersave: Some(false), .. } => ("perf_wifi_state_session", GREY),
        _ => ("perf_wifi_state_unknown", GREY),
    };
    let logic = ui.global::<PerformanceLogic>();
    logic.set_wifi_connected(state.connected);
    logic.set_wifi_off(state.persistent);
    logic.set_wifi_state(i18n::tr(key).into());
    logic.set_wifi_level(level);
}

fn ask_wifi(ui: &MainWindow) {
    let logic = ui.global::<PerformanceLogic>();
    let off = !logic.get_wifi_off();
    if !wifi::networkmanager_active() {
        show_commands(ui, i18n::tr("perf_wifi_no_nm"), off);
        return;
    }
    let mut text = i18n::tr(if off { "perf_wifi_ask_off" } else { "perf_wifi_ask_on" }).replace("{path}", wifi::CONF_FILE);
    if off && !logic.get_wifi_connected() {
        text = format!("{text}\n\n{}", i18n::tr("perf_wifi_ask_lan"));
    }
    logic.set_wifi_ask(text.into());
}

fn run_wifi(ui: &MainWindow) {
    let logic = ui.global::<PerformanceLogic>();
    logic.set_wifi_ask("".into());
    let off = !logic.get_wifi_off();
    if !start(ui, false) {
        return;
    }
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let result = wifi::apply(off);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let err = match result {
                Ok(()) | Err(Failure::Cancelled) => None,
                Err(Failure::NoPkexec) => Some(i18n::tr("perf_no_pkexec")),
                Err(Failure::Message(err)) => Some(err),
            };
            if let Some(err) = err {
                show_commands(&ui, i18n::tr("perf_wifi_failed").replace("{err}", &err), off);
            }
            scan(&ui, Vec::new());
        });
    });
}

fn show_commands(ui: &MainWindow, text: String, off: bool) {
    let logic = ui.global::<PerformanceLogic>();
    logic.set_wifi_commands(wifi::manual_commands(off).into());
    logic.set_wifi_problem(text.into());
}
