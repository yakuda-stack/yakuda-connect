use crate::logic::dashboard;
use crate::logic::dashboard::known_errors::{self, Found};
use crate::logic::dashboard::repair::{self, Plan};
use crate::logic::system::{i18n, shell};
use crate::tabs::dashboard_tab;
use crate::{DashboardLogic, FixLogic, MainWindow};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};

static CHECKING: AtomicBool = AtomicBool::new(false);

thread_local! {
    static PLAN: RefCell<Option<Plan>> = const { RefCell::new(None) };
}

pub struct Problem {
    found: Option<Found>,
    plan: Option<Plan>,
}

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<FixLogic>();
    logic.on_open_log(|| {
        if let Some(path) = dashboard::log_path() {
            shell::open_url(&path);
        }
    });

    let weak = ui.as_weak();
    logic.on_ask(move || {
        let Some(ui) = weak.upgrade() else { return; };
        ask(&ui);
    });

    let weak = ui.as_weak();
    logic.on_repair(move || {
        let Some(ui) = weak.upgrade() else { return; };
        start(&ui);
    });
}

pub fn after_crash() -> Problem {
    examine(known_errors::after_crash())
}

pub fn show_crash(ui: &MainWindow, problem: Problem) {
    let path = dashboard::log_path().unwrap_or_default();
    let text = problem.found.as_ref().map_or_else(|| i18n::tr("dashboard_start_crashed").replace("{path}", &path), |found| found.text.clone());
    show(ui, problem, text, false);
}

pub fn clear(ui: &MainWindow) {
    let logic = ui.global::<FixLogic>();
    if !logic.get_busy() {
        PLAN.take();
        logic.set_shown(false);
        logic.set_fixable(false);
        logic.set_open(false);
    }
}

pub fn forget(ui: &MainWindow) {
    clear(ui);
    ui.global::<FixLogic>().set_done("".into());
}

pub fn watch(ui: &MainWindow) {
    let logic = ui.global::<FixLogic>();
    let connected = !ui.global::<DashboardLogic>().get_link_key().is_empty();
    if connected && logic.get_from_running() && logic.get_shown() {
        ui.global::<DashboardLogic>().set_status("".into());
        clear(ui);
    }
    if connected || logic.get_shown() || logic.get_busy() || !dashboard::is_own() || CHECKING.swap(true, Ordering::SeqCst) {
        return;
    }
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let problem = known_errors::while_running().map(|found| examine(Some(found)));
        CHECKING.store(false, Ordering::SeqCst);
        let Some(problem) = problem else { return; };
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let text = problem.found.as_ref().map(|found| found.text.clone()).unwrap_or_default();
            show(&ui, problem, text, true);
        });
    });
}

fn examine(found: Option<Found>) -> Problem {
    let plan = found.as_ref().and_then(|found| repair::plan(found.fix));
    Problem { found, plan }
}

fn show(ui: &MainWindow, problem: Problem, text: String, running: bool) {
    ui.global::<DashboardLogic>().set_status(text.into());
    let logic = ui.global::<FixLogic>();
    logic.set_done("".into());
    logic.set_shown(true);
    logic.set_from_running(running);
    logic.set_fixable(problem.plan.is_some());
    PLAN.set(problem.plan);
}

fn ask(ui: &MainWindow) {
    let logic = ui.global::<FixLogic>();
    if logic.get_busy() {
        logic.set_open(true);
        return;
    }
    let Some(plan) = PLAN.with_borrow(Clone::clone) else { return; };
    let name = if let Plan::Stop { name, .. } = &plan { name.as_str() } else { "" };
    let text = |part: &str| i18n::tr(&format!("fix_{}_{part}", kind(&plan))).replace("{name}", name);
    logic.set_title(text("title").into());
    logic.set_text(text("text").into());
    logic.set_button(text("btn").into());
    logic.set_command(if let Plan::Terminal { command, .. } = &plan { command.as_str() } else { "" }.into());
    logic.set_failed("".into());
    logic.set_open(true);
}

fn kind(plan: &Plan) -> &'static str {
    match plan {
        Plan::Terminal { builds: true, .. } => "rebuild",
        Plan::Terminal { .. } => "reinstall",
        Plan::Stop { .. } => "port",
        Plan::AutoEncoder => "encoder",
        Plan::NoTenBit => "bits",
    }
}

fn start(ui: &MainWindow) {
    let Some(plan) = PLAN.with_borrow(Clone::clone) else { return; };
    let logic = ui.global::<FixLogic>();
    if matches!(plan, Plan::Terminal { .. }) && !shell::terminal_available() {
        logic.set_failed(i18n::tr("tools_no_terminal").into());
        return;
    }
    logic.set_failed("".into());
    logic.set_busy(true);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let fixed = repair::run(&plan);
        let _ = weak.upgrade_in_event_loop(move |ui| finish(&ui, &plan, fixed));
    });
}

fn finish(ui: &MainWindow, plan: &Plan, fixed: bool) {
    let logic = ui.global::<FixLogic>();
    logic.set_busy(false);
    if !fixed {
        logic.set_failed(i18n::tr("fix_failed").into());
        return;
    }
    let done = i18n::tr(&format!("fix_{}_done", kind(plan)));
    dashboard_tab::restart(ui);
    logic.set_done(done.into());
}
