use crate::logic::first_run::progress::{self, Progress};
use crate::logic::system::xrizer_ask::{self, Question};
use crate::logic::system::{i18n, log, vr_backup};
use crate::tabs::streaming_tab;
use crate::widgets::first_run;
use crate::{DashboardLogic, MainWindow, XrizerLogic};
use slint::{ComponentHandle, Model, Timer, TimerMode};
use std::cell::{Cell, RefCell};
use std::time::Duration;

const LOOK: Duration = Duration::from_secs(2);

thread_local! {
    static TIMER: RefCell<Option<Timer>> = const { RefCell::new(None) };
    static LOOKED: Cell<bool> = const { Cell::new(false) };
    static COUNTED: Cell<bool> = const { Cell::new(false) };
    static QUESTION: RefCell<Option<Question>> = const { RefCell::new(None) };
}

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<XrizerLogic>();

    let weak = ui.as_weak();
    logic.on_close(move || {
        let Some(ui) = weak.upgrade() else { return; };
        xrizer_ask::close();
        ui.global::<XrizerLogic>().set_open(false);
    });

    let weak = ui.as_weak();
    logic.on_keep(move || {
        let Some(ui) = weak.upgrade() else { return; };
        xrizer_ask::finish();
        ui.global::<XrizerLogic>().set_open(false);
    });

    let weak = ui.as_weak();
    logic.on_switch(move || {
        let Some(ui) = weak.upgrade() else { return; };
        switch(&ui);
    });

    if !xrizer_ask::is_done() {
        wait_for_dashboard(ui);
    }
}

fn wait_for_dashboard(ui: &MainWindow) {
    let timer = Timer::default();
    let weak = ui.as_weak();
    timer.start(TimerMode::Repeated, LOOK, move || {
        let Some(ui) = weak.upgrade() else { return; };
        if xrizer_ask::is_done() {
            stop_waiting();
        } else if ui.global::<DashboardLogic>().get_server_running() {
            LOOKED.set(false);
            if !COUNTED.get() && ui.global::<DashboardLogic>().get_headsets().iter().any(|headset| headset.connected) {
                COUNTED.set(true);
                xrizer_ask::count_vr_start();
            }
        } else {
            COUNTED.set(false);
            if !LOOKED.get() && may_ask(&ui) {
                LOOKED.set(true);
                look(&ui);
            }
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

fn look(ui: &MainWindow) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let Some(question) = xrizer_ask::look() else { return; };
        let saved = vr_backup::has_backup();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            if may_ask(&ui) && !ui.global::<DashboardLogic>().get_server_running() {
                stop_waiting();
                open(&ui, question, saved);
            } else {
                LOOKED.set(false);
            }
        });
    });
}

fn open(ui: &MainWindow, question: Question, saved: bool) {
    let logic = ui.global::<XrizerLogic>();
    logic.set_name(question.name.as_str().into());
    logic.set_text(i18n::tr("xrizer_ask_text").replace("{name}", &question.name).into());
    logic.set_keep_text(i18n::tr("xrizer_ask_keep").replace("{name}", &question.name).into());
    logic.set_path(short(&question.path).into());
    logic.set_xrizer(short(&question.xrizer).into());
    logic.set_saved(saved);
    logic.set_error("".into());
    logic.set_open(true);
    QUESTION.set(Some(question));
}

fn switch(ui: &MainWindow) {
    let Some(question) = QUESTION.with_borrow(Clone::clone) else { return; };
    ui.global::<XrizerLogic>().set_busy(true);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let result = xrizer_ask::switch(&question);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<XrizerLogic>();
            logic.set_busy(false);
            match result {
                Ok(()) => {
                    log::info(format!("OpenVR compatibility set to {}", question.xrizer));
                    logic.set_open(false);
                    streaming_tab::scan_openvr(&ui);
                }
                Err(err) => {
                    log::warn(format!("OpenVR compatibility: {err}"));
                    logic.set_error(i18n::tr("profiles_failed").replace("{err}", &err).into());
                }
            }
        });
    });
}

fn short(path: &str) -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    match path.strip_prefix(&home) {
        Some(rest) if !home.is_empty() && rest.starts_with('/') => format!("~{rest}"),
        _ => path.to_string(),
    }
}
