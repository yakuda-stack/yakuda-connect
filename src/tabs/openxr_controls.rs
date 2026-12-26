use crate::logic::controls::bindings::Card;
use crate::logic::controls::openxr::ipc::{self, News, Outcome};
use crate::logic::controls::openxr::state::{self, Mapping, State};
use crate::logic::controls::openxr::{link, rules, template};
use crate::logic::controls::profiles::{self, Controller, Input, Side};
use crate::logic::system::i18n;
use crate::tabs::controls_tab;
use crate::widgets::openxr_editor;
use crate::{ControlsLogic, MainWindow};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel, Weak};
use std::cell::RefCell;
use std::collections::HashMap;

struct Open {
    state: State,
    clean: Vec<Mapping>,
}

thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
    static RUNNING: RefCell<HashMap<i32, String>> = RefCell::new(HashMap::new());
}

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<ControlsLogic>();

    let weak = ui.as_weak();
    logic.on_xr_reset(move || {
        let Some(ui) = weak.upgrade() else { return; };
        change(&ui, |state| state.mappings.clear());
    });

    let weak = ui.as_weak();
    logic.on_xr_template(move || {
        let Some(ui) = weak.upgrade() else { return; };
        let mut matched = 0;
        change(&ui, |state| matched = template::apply(state));
        let key = if matched > 0 { "controls_xr_template_done" } else { "controls_xr_template_none" };
        controls_tab::show_file(&ui, i18n::tr(key).replace("{count}", &matched.to_string()), matched == 0);
    });
}

pub fn listen(ui: &MainWindow) {
    let weak = ui.as_weak();
    ipc::start(move |news| on_news(&weak, news));
}

pub fn running() -> HashMap<i32, String> {
    RUNNING.with_borrow(Clone::clone)
}

pub fn is_running(app: &str) -> bool {
    RUNNING.with_borrow(|running| running.values().any(|name| name == app))
}

pub fn active() -> bool {
    OPEN.with_borrow(Option::is_some)
}

pub fn unsaved() -> usize {
    OPEN.with_borrow(|open| open.as_ref().map_or(0, |open| rules::changed(&open.state.mappings, &open.clean)))
}

pub fn enter(ui: &MainWindow, app: &str) {
    let state = state::load(app);
    let controller = state.controller();
    let logic = ui.global::<ControlsLogic>();
    logic.set_controller(profiles::ALL.iter().position(|other| other.id == controller).unwrap_or(0) as i32);
    logic.set_sources(ModelRc::new(VecModel::from(vec![SharedString::from(i18n::tr("controls_source_default"))])));
    logic.set_source(0);
    logic.set_xr(true);
    OPEN.set(Some(Open { clean: state.mappings.clone(), state }));
    show_hint(ui);
    ipc::learn(app);
}

pub fn leave(ui: &MainWindow) {
    OPEN.set(None);
    ui.global::<ControlsLogic>().set_xr(false);
}

pub fn cards(controller: &Controller, side: Side) -> Vec<Card> {
    OPEN.with_borrow(|open| open.as_ref().map(|open| rules::cards(&open.state, controller, side, &i18n::tr("controls_xr_tilt"))).unwrap_or_default())
}

pub fn read<T>(action: impl FnOnce(&State) -> T) -> Option<T> {
    OPEN.with_borrow(|open| open.as_ref().map(|open| action(&open.state)))
}

pub fn change(ui: &MainWindow, action: impl FnOnce(&mut State)) {
    OPEN.with_borrow_mut(|open| open.as_mut().map(|open| action(&mut open.state)));
    show_hint(ui);
    controls_tab::show_cards(ui);
}

pub fn discard() {
    OPEN.with_borrow_mut(|open| {
        if let Some(open) = open {
            open.state.mappings.clone_from(&open.clean);
        }
    });
}

pub fn save(ui: &MainWindow) -> bool {
    let Some((app, mappings)) = read(|state| (state.app.clone(), state.mappings.clone())) else { return false; };
    match ipc::save(&app, &mappings, is_running(&app)) {
        Ok(outcome) => {
            OPEN.with_borrow_mut(|open| {
                if let Some(open) = open {
                    open.clean = mappings;
                }
            });
            show_hint(ui);
            controls_tab::show_cards(ui);
            show_outcome(ui, outcome);
            true
        }
        Err(err) => {
            controls_tab::show_file(ui, i18n::tr("controls_save_failed").replace("{err}", &err.to_string()), true);
            false
        }
    }
}

pub fn save_other(ui: &MainWindow, app: &str, mappings: &[Mapping]) {
    let running = is_running(app);
    match ipc::save(app, mappings, running) {
        Ok(_) => controls_tab::show_file(ui, i18n::tr(if running { "controls_dz_restart" } else { "controls_dz_saved" }), running),
        Err(err) => controls_tab::show_file(ui, i18n::tr("controls_save_failed").replace("{err}", &err.to_string()), true),
    }
}

pub fn edit_key(ui: &MainWindow, title: String, subtitle: String, controller: &'static Controller, input: &'static Input, side: Side) {
    if let Some(state) = read(State::clone) {
        openxr_editor::open(ui, title, subtitle, state, controller, input, side);
    }
}

fn on_news(weak: &Weak<MainWindow>, news: News) {
    let _ = weak.upgrade_in_event_loop(move |ui| match news {
        News::Running(games) => {
            RUNNING.set(games);
            relink(&ui);
            show_hint(&ui);
        }
        News::Learned(app) => {
            if read(|state| state.app == app) == Some(true) {
                learned(&ui, &app);
            } else {
                relink(&ui);
            }
        }
        News::Saved(app, outcome) => {
            if read(|state| state.app == app) == Some(true) && unsaved() == 0 {
                show_outcome(&ui, Some(outcome));
            }
        }
    });
}

fn learned(ui: &MainWindow, app: &str) {
    let fresh = state::load(app);
    let new_controller = OPEN.with_borrow_mut(|open| {
        let open = open.as_mut()?;
        let old = open.state.controller();
        open.state = State { mappings: std::mem::take(&mut open.state.mappings), ..fresh };
        Some(open.state.controller()).filter(|new| *new != old)
    });
    if let Some(id) = new_controller {
        ui.global::<ControlsLogic>().set_controller(profiles::ALL.iter().position(|other| other.id == id).unwrap_or(0) as i32);
    }
    show_hint(ui);
    controls_tab::show_cards(ui);
}

fn relink(ui: &MainWindow) {
    if !ui.global::<ControlsLogic>().get_scanned() {
        return;
    }
    let mut games = controls_tab::games();
    let running = running();
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        link::attach(&mut games, &running);
        let _ = weak.upgrade_in_event_loop(move |ui| controls_tab::set_games(&ui, games));
    });
}

fn show_outcome(ui: &MainWindow, outcome: Option<Outcome>) {
    let key = match outcome {
        None => "controls_xr_applying",
        Some(Outcome::Live) => "controls_xr_live",
        Some(Outcome::Restart) => "controls_xr_restart",
        Some(Outcome::RestartAxis) => "controls_xr_restart_axis",
        Some(Outcome::NextStart) => "controls_xr_next_start",
    };
    let warn = matches!(outcome, Some(Outcome::Restart | Outcome::RestartAxis));
    controls_tab::show_file(ui, i18n::tr(key), warn);
}

fn show_hint(ui: &MainWindow) {
    let Some((key, offered, changed, app)) = read(|state| {
        let offered = template::offered(state);
        let key = if offered {
            "controls_xr_hint_template"
        } else if state.is_legacy() {
            "controls_xr_hint_old"
        } else {
            "controls_xr_hint"
        };
        (key, offered, !state.mappings.is_empty(), state.app.clone())
    }) else {
        return;
    };
    let logic = ui.global::<ControlsLogic>();
    let mut text = i18n::tr(key);
    if is_running(&app) {
        text = format!("{}  {text}", i18n::tr("controls_xr_running"));
    }
    logic.set_xr_hint(text.into());
    logic.set_xr_can_template(offered);
    logic.set_xr_can_reset(changed);
}
