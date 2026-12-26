use crate::logic::config::wivrn_config;
use crate::logic::controls::openxr::rules;
use crate::logic::controls::openxr::state::State;
use crate::logic::controls::openxr::template;
use crate::logic::system::i18n;
use crate::tabs::{controls_tab, dashboard_tab, openxr_controls};
use crate::{ControlsLogic, DeadzoneLogic, MainWindow};
use slint::ComponentHandle;
use std::cell::RefCell;

const HANDS: [&str; 2] = ["left", "right"];
const LH_STEP: f64 = 0.05;
const LH_START: f32 = 3.0;

struct Editing {
    state: State,
    before: State,
}

thread_local! {
    static EDITING: RefCell<Option<Editing>> = const { RefCell::new(None) };
}

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<DeadzoneLogic>();

    let weak = ui.as_weak();
    logic.on_moved(move |stick, value| {
        let Some(ui) = weak.upgrade() else { return; };
        change(&ui, |state| {
            for (index, hand) in HANDS.iter().enumerate() {
                if stick == 2 || stick == index as i32 {
                    rules::set_deadzone(state, hand, f64::from(value) / 100.0);
                }
            }
        });
    });

    let weak = ui.as_weak();
    logic.on_template(move || {
        let Some(ui) = weak.upgrade() else { return; };
        change(&ui, |state| {
            template::apply(state);
        });
    });

    let weak = ui.as_weak();
    logic.on_lighthouse_toggled(move |on| {
        let Some(ui) = weak.upgrade() else { return; };
        if on && !wivrn_config::steamvr_lh() {
            let logic = ui.global::<DeadzoneLogic>();
            logic.set_lighthouse(false);
            logic.set_ask(true);
        } else if on {
            lighthouse_on(&ui);
        }
    });

    let weak = ui.as_weak();
    logic.on_ask_yes(move || {
        let Some(ui) = weak.upgrade() else { return; };
        ui.global::<DeadzoneLogic>().set_ask(false);
        let result = wivrn_config::set_steamvr_lh(true);
        let failed = result.as_ref().err().cloned();
        dashboard_tab::wivrn_option_saved(&ui, result);
        match failed {
            None => lighthouse_on(&ui),
            Some(err) => save_failed(&ui, &err),
        }
    });

    let weak = ui.as_weak();
    logic.on_cancel(move || {
        let Some(ui) = weak.upgrade() else { return; };
        close(&ui);
    });

    let weak = ui.as_weak();
    logic.on_apply(move || {
        let Some(ui) = weak.upgrade() else { return; };
        let editing = EDITING.take();
        close(&ui);
        controls_tab::show_file(&ui, String::new(), false);
        if let Some(Editing { state, before }) = editing.filter(|editing| editing.state != editing.before) {
            if openxr_controls::active() {
                openxr_controls::change(&ui, |open| {
                    if open.app == before.app {
                        open.mappings = state.mappings;
                    }
                });
            } else {
                openxr_controls::save_other(&ui, &state.app, &state.mappings);
                controls_tab::show_cards(&ui);
            }
        }
        save_lighthouse(&ui);
    });
}

pub fn open(ui: &MainWindow, state: Option<State>) {
    let logic = ui.global::<DeadzoneLogic>();
    let lighthouse = if wivrn_config::steamvr_lh() { wivrn_config::lh_stick_deadzone() } else { 0.0 };
    logic.set_game(ui.global::<ControlsLogic>().get_game_name());
    logic.set_lighthouse(lighthouse > 0.0);
    logic.set_lighthouse_value((lighthouse / LH_STEP).round() as f32);
    EDITING.set(state.map(|state| Editing { before: state.clone(), state }));
    show(ui);
    logic.set_open(true);
}

pub fn summary(state: Option<&State>) -> String {
    let title = i18n::tr("controls_dz_title");
    let values: Vec<(&str, f64)> = ["controls_dz_l", "controls_dz_r"].into_iter().zip(HANDS).filter_map(|(key, hand)| Some((key, rules::deadzone(state?, hand)?))).collect();
    if values.is_empty() {
        return title;
    }
    if values.iter().all(|(_, value)| *value == 0.0) {
        return format!("{title}: {}", i18n::tr("controls_dz_off"));
    }
    let texts: Vec<String> = values.iter().map(|(key, value)| format!("{} {:.0} %", i18n::tr(key), value * 100.0)).collect();
    format!("{title}: {}", texts.join(" · "))
}

fn change(ui: &MainWindow, action: impl FnOnce(&mut State)) {
    EDITING.with_borrow_mut(|editing| editing.as_mut().map(|editing| action(&mut editing.state)));
    show(ui);
}

fn close(ui: &MainWindow) {
    EDITING.set(None);
    ui.global::<DeadzoneLogic>().set_open(false);
}

fn show(ui: &MainWindow) {
    let logic = ui.global::<DeadzoneLogic>();
    let found = EDITING.with_borrow(|editing| editing.as_ref().map(|Editing { state, .. }| (HANDS.map(|hand| rules::deadzone(state, hand)), openxr_controls::active() && template::offered(state))));
    let ([left, right], offered) = found.unwrap_or_default();
    let percent = |value: Option<f64>| (value.unwrap_or(0.0) * 100.0).round() as f32;
    let same = left.is_none() || right.is_none() || left == right;
    logic.set_has_left(left.is_some());
    logic.set_has_right(right.is_some());
    logic.set_left(percent(left));
    logic.set_right(percent(right));
    logic.set_both(if same { percent(left.or(right)) } else { 0.0 });
    logic.set_differs(!same);
    logic.set_can_template(offered);
    let usable = left.or(right).is_some();
    let key = match found {
        None => "controls_dz_start_once",
        Some(_) if offered => "controls_dz_need_template",
        Some(_) if !usable => "controls_dz_nothing",
        Some(_) => "controls_dz_hint",
    };
    logic.set_hint(i18n::tr(key).replace("{name}", &logic.get_game()).into());
    logic.set_warn(!usable);
}

fn lighthouse_on(ui: &MainWindow) {
    let logic = ui.global::<DeadzoneLogic>();
    let saved = (wivrn_config::lh_stick_deadzone() / LH_STEP).round() as f32;
    logic.set_lighthouse(true);
    logic.set_lighthouse_value(if saved > 0.0 { saved } else { LH_START });
}

fn save_lighthouse(ui: &MainWindow) {
    let logic = ui.global::<DeadzoneLogic>();
    let value = if logic.get_lighthouse() { f64::from(logic.get_lighthouse_value()) * LH_STEP } else { 0.0 };
    if (value - wivrn_config::lh_stick_deadzone()).abs() < LH_STEP / 2.0 {
        return;
    }
    let result = wivrn_config::set_lh_stick_deadzone(value);
    let failed = result.as_ref().err().cloned();
    dashboard_tab::wivrn_option_saved(ui, result);
    match failed {
        None => {
            let before = ui.global::<ControlsLogic>().get_file();
            let text = format!("{before}  {}", i18n::tr("controls_dz_lh_saved").replace("{value}", &format!("{value:.2}")));
            controls_tab::show_file(ui, text.trim().into(), false);
        }
        Some(err) => save_failed(ui, &err),
    }
}

fn save_failed(ui: &MainWindow, err: &str) {
    controls_tab::show_file(ui, i18n::tr("controls_save_failed").replace("{err}", err), true);
}
