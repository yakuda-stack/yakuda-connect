use crate::logic::config::online;
use crate::logic::first_run::progress::{self, Page, Progress};
use crate::logic::first_run::python::{self, Offer, Part};
use crate::logic::performance::priority;
use crate::logic::performance::setup::{self, State, Status, Step};
use crate::logic::profiles::lock;
use crate::logic::system::{i18n, log};
use crate::logic::tools::{catalog, status, wayvr_design};
use crate::tabs::{dashboard_tab, games_tab, settings_tab};
use crate::widgets::{audio, design, old_tools, performance, tray, wayvr_design as wayvr};
use crate::{DashboardLogic, FirstRunChoice, FirstRunLogic, GoneGamesLogic, InstallLogic, MainWindow, OldToolsLogic, PerformanceLogic, PerformanceRow, ProfileWindow, ProfilesLogic, ProtonChangedLogic, ProtonLogic, ReadyMadeLogic, ToolsLogic, TourLogic, WayvrLogic, XrizerLogic};
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::{Cell, RefCell};
use std::time::Duration;

const LOOK: Duration = Duration::from_millis(700);
const DASHBOARD_TAB: i32 = 1;
const GREY: i32 = 0;
const YELLOW: i32 = 1;
const GREEN: i32 = 2;

thread_local! {
    static TIMER: RefCell<Option<Timer>> = const { RefCell::new(None) };
    static LOADING: Cell<bool> = const { Cell::new(false) };
    static PAGES: RefCell<Vec<Page>> = const { RefCell::new(Vec::new()) };
    static IMPORT_ONLY: Cell<bool> = const { Cell::new(false) };
    static OFFER: RefCell<Offer> = RefCell::new(Offer::default());
}

struct Found {
    offer: Offer,
    performance: Vec<Status>,
    program: bool,
    design: bool,
    untested: bool,
    choices: Vec<FirstRunChoice>,
    set_up: bool,
}

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<FirstRunLogic>();

    let weak = ui.as_weak();
    logic.on_start(move || {
        let Some(ui) = weak.upgrade() else { return; };
        IMPORT_ONLY.set(false);
        look_around(&ui, true);
    });

    let weak = ui.as_weak();
    logic.on_start_import(move || {
        let Some(ui) = weak.upgrade() else { return; };
        start_import(&ui);
    });

    let weak = ui.as_weak();
    logic.on_close(move || {
        let Some(ui) = weak.upgrade() else { return; };
        if !IMPORT_ONLY.replace(false) {
            progress::close();
        }
        ui.global::<FirstRunLogic>().set_open(false);
    });

    let weak = ui.as_weak();
    logic.on_next(move || {
        let Some(ui) = weak.upgrade() else { return; };
        next(&ui);
    });

    logic.on_choose({
        let weak = ui.as_weak();
        move |index, on| {
            let Some(ui) = weak.upgrade() else { return; };
            let choices = ui.global::<FirstRunLogic>().get_choices();
            if let Some(choice) = choices.row_data(index as usize) {
                choices.set_row_data(index as usize, FirstRunChoice { checked: on, ..choice });
            }
        }
    });

    let weak = ui.as_weak();
    logic.on_take_over(move || {
        let Some(ui) = weak.upgrade() else { return; };
        take_over(&ui);
    });

    let weak = ui.as_weak();
    logic.on_set_up_all(move || {
        let Some(ui) = weak.upgrade() else { return; };
        performance::run_open(&ui);
    });

    let weak = ui.as_weak();
    logic.on_set_up_firewall(move || {
        let Some(ui) = weak.upgrade() else { return; };
        performance::run_steps(&ui, vec![Step::Firewall]);
    });

    let weak = ui.as_weak();
    logic.on_install_wayvr(move || {
        let Some(ui) = weak.upgrade() else { return; };
        if ui.global::<FirstRunLogic>().get_wayvr_there() {
            wayvr::install_design(&ui);
        } else {
            wayvr::install_program(&ui);
        }
    });

    let weak = ui.as_weak();
    logic.on_keep_list(move |on| {
        let Some(ui) = weak.upgrade() else { return; };
        settings_tab::set_online_list(&ui, on);
        next(&ui);
    });

    let weak = ui.as_weak();
    logic.on_finish(move |tour| {
        let Some(ui) = weak.upgrade() else { return; };
        progress::finish();
        ui.global::<FirstRunLogic>().set_open(false);
        if tour {
            ui.global::<TourLogic>().invoke_start();
        } else {
            ui.set_active_tab(DASHBOARD_TAB);
        }
    });

    if progress::load() != Progress::Done {
        wait_for_dashboard(ui);
    }
}

fn wait_for_dashboard(ui: &MainWindow) {
    let timer = Timer::default();
    let weak = ui.as_weak();
    timer.start(TimerMode::Repeated, LOOK, move || {
        let Some(ui) = weak.upgrade() else { return; };
        if progress::load() == Progress::Done {
            stop_waiting();
        } else if may_start(&ui) {
            IMPORT_ONLY.set(false);
            look_around(&ui, false);
        }
    });
    TIMER.set(Some(timer));
}

fn start_import(ui: &MainWindow) {
    let offer = python::offer();
    let logic = ui.global::<FirstRunLogic>();
    logic.set_import_message("".into());
    if offer.parts().is_empty() {
        old_tools::ask(ui, |ui| {
            let logic = ui.global::<FirstRunLogic>();
            logic.set_import_message(i18n::tr("setup_import_nothing").into());
            logic.set_import_bad(true);
        });
        return;
    }
    logic.set_pages(ModelRc::new(VecModel::from(vec![SharedString::from(i18n::tr("first_run_page_import"))])));
    logic.set_choices(ModelRc::new(VecModel::from(choices(&offer))));
    logic.set_error("".into());
    logic.set_set_up(true);
    logic.set_index(0);
    logic.set_page(Page::Import.key().into());
    IMPORT_ONLY.set(true);
    OFFER.set(offer);
    logic.set_open(true);
}

fn stop_waiting() {
    TIMER.with_borrow(|timer| {
        if let Some(timer) = timer {
            timer.stop();
        }
    });
}

pub fn may_start(ui: &MainWindow) -> bool {
    let install = ui.global::<InstallLogic>();
    let tools = ui.global::<ToolsLogic>();
    let ready = ui.get_active_tab() == DASHBOARD_TAB && tray::is_visible() && install.get_all_installed() && !install.get_busy() && !tools.get_busy();
    let covered = ui.global::<TourLogic>().get_active()
    || ui.global::<FirstRunLogic>().get_open()
    || ui.global::<XrizerLogic>().get_open()
    || ui.global::<OldToolsLogic>().get_open()
    || ui.global::<ReadyMadeLogic>().get_open()
    || install.get_aur_missing_popup()
    || tools.get_updates_open()
    || tools.get_obsolete_open()
    || ui.global::<GoneGamesLogic>().get_open()
    || ui.global::<ProtonLogic>().get_open()
    || ui.global::<ProtonChangedLogic>().get_open()
    || ui.global::<DashboardLogic>().get_pairing_open()
    || ui.global::<ProfilesLogic>().get_window() != ProfileWindow::None;
    ready && !covered && !lock::active()
}

fn look_around(ui: &MainWindow, by_hand: bool) {
    if LOADING.replace(true) {
        return;
    }
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let offer = python::offer();
        let found = Found {
            choices: choices(&offer),
            set_up: python::is_set_up(),
            offer,
            performance: setup::scan(),
            program: catalog::find(wayvr_design::TOOL).is_none_or(|tool| status::detect(tool).installed()),
            design: wayvr_design::is_installed(),
            untested: !priority::well_tested(),
        };
        let _ = weak.upgrade_in_event_loop(move |ui| {
            LOADING.set(false);
            if by_hand || may_start(&ui) {
                open(&ui, found, by_hand);
            }
        });
    });
}

fn open(ui: &MainWindow, found: Found, by_hand: bool) {
    stop_waiting();
    let mut pages = Vec::new();
    if !found.offer.parts().is_empty() {
        pages.push(Page::Import);
    }
    if found.performance.iter().any(|status| status.state == State::Open) {
        pages.push(Page::Performance);
    }
    if !found.program || !found.design {
        pages.push(Page::Wayvr);
    }
    if !online::allowed() {
        pages.push(Page::Tools);
    }
    pages.push(Page::Finish);

    let logic = ui.global::<FirstRunLogic>();
    let names: Vec<SharedString> = pages.iter().map(|page| i18n::tr(&format!("first_run_page_{}", page.key())).into()).collect();
    logic.set_pages(ModelRc::new(VecModel::from(names)));
    logic.set_choices(ModelRc::new(VecModel::from(found.choices)));
    logic.set_error("".into());
    logic.set_set_up(found.set_up);
    logic.set_untested(found.untested);
    logic.set_firewall_open(found.performance.iter().any(|status| status.step == Step::Firewall && status.state == State::Open));
    logic.set_wayvr_there(found.program);
    performance::prepare(ui, &found.performance);
    wayvr::prepare(ui);

    let start = match progress::load() {
        Progress::Open { page, .. } if !by_hand => pages.iter().position(|known| *known >= page).unwrap_or(0),
        _ => 0,
    };
    OFFER.set(found.offer);
    PAGES.set(pages);
    show(ui, start);
    logic.set_open(true);
}

fn choices(offer: &Offer) -> Vec<FirstRunChoice> {
    offer
    .parts()
    .into_iter()
    .map(|(part, _, wanted)| FirstRunChoice {
        text: i18n::tr(part_key(part)).into(),
        info: offer.details(part).into(),
        checked: wanted,
    })
    .collect()
}

fn part_key(part: Part) -> &'static str {
    match part {
        Part::Apps => "first_run_import_apps",
        Part::Rules => "first_run_import_rules",
        Part::Design => "first_run_import_design",
        Part::Games => "first_run_import_games",
        Part::Switches => "first_run_import_switches",
    }
}

fn show(ui: &MainWindow, index: usize) {
    let Some(page) = PAGES.with_borrow(|pages| pages.get(index).copied()) else { return; };
    if page == Page::Finish {
        let rows = summary(ui);
        ui.global::<FirstRunLogic>().set_summary(ModelRc::new(VecModel::from(rows)));
    }
    progress::on_page(page);
    let logic = ui.global::<FirstRunLogic>();
    logic.set_index(index as i32);
    logic.set_page(page.key().into());
}

fn next(ui: &MainWindow) {
    if IMPORT_ONLY.replace(false) {
        ui.global::<FirstRunLogic>().set_open(false);
        old_tools::ask(ui, |_| {});
        return;
    }
    show(ui, ui.global::<FirstRunLogic>().get_index() as usize + 1);
}

fn take_over(ui: &MainWindow) {
    let logic = ui.global::<FirstRunLogic>();
    let chosen: Vec<bool> = logic.get_choices().iter().map(|choice| choice.checked).collect();
    let result = OFFER.with_borrow(|offer| {
        let parts: Vec<Part> = offer.parts().into_iter().zip(chosen).filter(|(_, on)| *on).map(|((part, _, _), _)| part).collect();
        offer.take_over(&parts)
    });
    design::refresh(ui);
    dashboard_tab::show_settings(ui);
    games_tab::refresh(ui);
    audio::refresh(ui);
    if let Err(err) = result {
        log::warn(format!("first run, import: {err}"));
        logic.set_error(i18n::tr("profiles_failed").replace("{err}", &err).into());
        return;
    }
    log::info("first run: settings of the Python version taken over");
    if IMPORT_ONLY.get() {
        logic.set_import_message(i18n::tr("setup_import_done").into());
        logic.set_import_bad(false);
    }
    next(ui);
}

fn summary(ui: &MainWindow) -> Vec<PerformanceRow> {
    let states = performance::states();
    let row = |name: &str, info: &str, state: &str, level: i32| PerformanceRow {
        name: i18n::tr(name).into(),
        info: if info.is_empty() { SharedString::new() } else { i18n::tr(info).into() },
        state: i18n::tr(state).into(),
        level,
    };
    let mut rows = Vec::new();
    rows.push(if ui.global::<PerformanceLogic>().get_busy() {
        row("perf_title", "", "first_run_state_running", YELLOW)
    } else if states.iter().any(|status| status.state == State::Open && status.step != Step::Realtime) {
        row("perf_title", "first_run_later", "perf_state_open", YELLOW)
    } else {
        row("perf_title", "", "perf_state_done", GREEN)
    });
    let wayvr = ui.global::<WayvrLogic>();
    rows.push(if wayvr.get_busy() {
        row("first_run_page_wayvr", "", "first_run_state_running", YELLOW)
    } else if wayvr.get_installed() {
        row("first_run_page_wayvr", "", "wayvr_installed", GREEN)
    } else {
        row("first_run_page_wayvr", "first_run_later", "wayvr_not_installed", GREY)
    });
    if states.iter().any(|status| status.state == State::Relogin) {
        rows.push(row("perf_name_priority", "first_run_relogin", "first_run_state_waiting", YELLOW));
    }
    rows
}
