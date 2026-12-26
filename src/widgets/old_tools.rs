use crate::logic::first_run::progress::{self, Progress};
use crate::logic::system::{i18n, log};
use crate::logic::tools::old_version::{self, Old};
use crate::tabs::dashboard_tab;
use crate::widgets::first_run;
use crate::{MainWindow, OldTool, OldToolsLogic, ToolsLogic};
use slint::{ComponentHandle, Model, ModelRc, Timer, TimerMode, VecModel};
use std::cell::{Cell, RefCell};
use std::time::Duration;

const LOOK: Duration = Duration::from_secs(1);

thread_local! {
    static TIMER: RefCell<Option<Timer>> = const { RefCell::new(None) };
    static LOOKING: Cell<bool> = const { Cell::new(false) };
    static FOUND: RefCell<Vec<Old>> = const { RefCell::new(Vec::new()) };
}

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<OldToolsLogic>();

    let weak = ui.as_weak();
    logic.on_choose(move |index, on| {
        let Some(ui) = weak.upgrade() else { return; };
        let tools = ui.global::<OldToolsLogic>().get_tools();
        if let Some(tool) = tools.row_data(index as usize) {
            tools.set_row_data(index as usize, OldTool { checked: on, ..tool });
        }
    });

    let weak = ui.as_weak();
    logic.on_later(move || {
        let Some(ui) = weak.upgrade() else { return; };
        ui.global::<OldToolsLogic>().set_open(false);
    });

    let weak = ui.as_weak();
    logic.on_never(move || {
        let Some(ui) = weak.upgrade() else { return; };
        old_version::finish();
        ui.global::<OldToolsLogic>().set_open(false);
    });

    let weak = ui.as_weak();
    logic.on_take_over(move || {
        let Some(ui) = weak.upgrade() else { return; };
        take_over(&ui);
    });

    if !old_version::is_done() {
        wait_for_dashboard(ui);
    }
}

pub fn ask(ui: &MainWindow, nothing: fn(&MainWindow)) {
    look(ui, true, nothing);
}

fn wait_for_dashboard(ui: &MainWindow) {
    let timer = Timer::default();
    let weak = ui.as_weak();
    timer.start(TimerMode::Repeated, LOOK, move || {
        let Some(ui) = weak.upgrade() else { return; };
        if may_ask(&ui) {
            stop_waiting();
            look(&ui, false, |_| {});
        }
    });
    TIMER.set(Some(timer));
}

fn stop_waiting() {
    TIMER.with_borrow(|timer| {
        if let Some(timer) = timer {
            timer.stop();
        }
    });
}

fn may_ask(ui: &MainWindow) -> bool {
    progress::load() == Progress::Done && first_run::may_start(ui)
}

fn look(ui: &MainWindow, by_hand: bool, nothing: fn(&MainWindow)) {
    if LOOKING.replace(true) {
        return;
    }
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let found = old_version::find();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            LOOKING.set(false);
            if found.is_empty() {
                nothing(&ui);
            } else if by_hand || may_ask(&ui) {
                open(&ui, found);
            } else {
                wait_for_dashboard(&ui);
            }
        });
    });
}

fn open(ui: &MainWindow, found: Vec<Old>) {
    let rows: Vec<OldTool> = found.iter().map(|old| OldTool { name: old.tool.name.as_str().into(), info: old.info.as_str().into(), checked: true }).collect();
    let logic = ui.global::<OldToolsLogic>();
    logic.set_tools(ModelRc::new(VecModel::from(rows)));
    logic.set_status("".into());
    logic.set_failed(false);
    logic.set_finished(false);
    logic.set_open(true);
    FOUND.set(found);
}

fn take_over(ui: &MainWindow) {
    let logic = ui.global::<OldToolsLogic>();
    let checked: Vec<bool> = logic.get_tools().iter().map(|tool| tool.checked).collect();
    let chosen: Vec<Old> = FOUND.with_borrow(|found| found.iter().zip(checked).filter(|(_, on)| *on).map(|(old, _)| old.clone()).collect());
    logic.set_busy(true);
    logic.set_failed(false);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let mut errors = Vec::new();
        for old in &chosen {
            let text = i18n::tr("old_tools_running").replace("{name}", &old.tool.name);
            let _ = weak.upgrade_in_event_loop(move |ui| ui.global::<OldToolsLogic>().set_status(text.into()));
            if let Err(err) = old_version::take_over(old) {
                log::warn(format!("old version, {}: {err}", old.tool.key));
                errors.push(format!("{}: {err}", old.tool.name));
            }
        }
        if errors.is_empty() {
            old_version::finish();
        }
        let count = chosen.len() - errors.len();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<OldToolsLogic>();
            logic.set_busy(false);
            logic.set_failed(!errors.is_empty());
            logic.set_finished(errors.is_empty());
            let done = i18n::tr("old_tools_done").replace("{n}", &count.to_string());
            logic.set_status(if errors.is_empty() { done } else { errors.join("\n") }.into());
            ui.global::<ToolsLogic>().invoke_refresh_tools();
            dashboard_tab::show_settings(&ui);
        });
    });
}
