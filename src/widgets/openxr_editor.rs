use crate::logic::controls::openxr::rules;
use crate::logic::controls::openxr::state::{Action, State};
use crate::logic::controls::profiles::{Controller, Input, Side};
use crate::logic::system::i18n;
use crate::tabs::controls_tab::name;
use crate::tabs::openxr_controls;
use crate::{GameChoice, MainWindow, XrEditorLogic, XrFunction, XrPart};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::cell::RefCell;

struct Editing {
    state: State,
    side: &'static str,
    parts: Vec<&'static str>,
    choices: Vec<Vec<String>>,
}

thread_local! {
    static EDITING: RefCell<Option<Editing>> = const { RefCell::new(None) };
}

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<XrEditorLogic>();

    let weak = ui.as_weak();
    logic.on_search(move |part, text| {
        let Some(ui) = weak.upgrade() else { return; };
        search(&ui, part as usize, &text);
    });

    let weak = ui.as_weak();
    logic.on_assign(move |part, index| {
        let Some(ui) = weak.upgrade() else { return; };
        change(&ui, |editing| {
            let action = editing.choices.get(part as usize).and_then(|list| list.get(index as usize)).cloned();
            if let Some((action, part)) = action.zip(editing.parts.get(part as usize)) {
                rules::assign(&mut editing.state, &action, editing.side, part);
            }
        });
    });

    let weak = ui.as_weak();
    logic.on_unassign(move |part, row| {
        let Some(ui) = weak.upgrade() else { return; };
        change(&ui, |editing| {
            if let Some((action, hand, path)) = function(editing, part, row) {
                rules::unassign(&mut editing.state, &action, &hand, &path);
            }
        });
    });

    let weak = ui.as_weak();
    logic.on_tilt(move |part, row, on| {
        let Some(ui) = weak.upgrade() else { return; };
        change(&ui, |editing| set_tilt(editing, part, row, on.then_some(rules::TILT)));
    });

    logic.on_tilt_value(move |part, row, value| {
        EDITING.with_borrow_mut(|editing| {
            if let Some(editing) = editing {
                set_tilt(editing, part, row, Some(f64::from(value) / 100.0));
            }
        });
    });

    let weak = ui.as_weak();
    logic.on_reset(move || {
        let Some(ui) = weak.upgrade() else { return; };
        change(&ui, |editing| {
            let paths = paths(editing);
            rules::reset(&mut editing.state, &paths);
        });
    });

    let weak = ui.as_weak();
    logic.on_cancel(move || {
        let Some(ui) = weak.upgrade() else { return; };
        close(&ui);
    });

    let weak = ui.as_weak();
    logic.on_apply(move || {
        let Some(ui) = weak.upgrade() else { return; };
        let Some(editing) = EDITING.take() else { return; };
        close(&ui);
        openxr_controls::change(&ui, |state| {
            if state.app == editing.state.app {
                state.mappings = editing.state.mappings;
            }
        });
    });
}

pub fn open(ui: &MainWindow, title: String, subtitle: String, state: State, controller: &Controller, input: &Input, side: Side) {
    let side = rules::hand(side);
    let Some(base) = rules::base(controller.id, input) else { return; };
    EDITING.set(Some(Editing { state, side, parts: rules::parts(controller.id, side, base), choices: Vec::new() }));
    let logic = ui.global::<XrEditorLogic>();
    logic.set_title(title.into());
    logic.set_subtitle(subtitle.into());
    show(ui);
    logic.set_open(true);
}

fn close(ui: &MainWindow) {
    EDITING.set(None);
    ui.global::<XrEditorLogic>().set_open(false);
}

fn change(ui: &MainWindow, action: impl FnOnce(&mut Editing)) {
    EDITING.with_borrow_mut(|editing| editing.as_mut().map(action));
    show(ui);
}

fn paths(editing: &Editing) -> Vec<String> {
    editing.parts.iter().map(|part| rules::path(editing.side, part)).collect()
}

fn function(editing: &Editing, part: i32, row: i32) -> Option<(String, String, String)> {
    let path = rules::path(editing.side, editing.parts.get(part as usize)?);
    let function = rules::on_path(&editing.state, &path).into_iter().nth(row as usize)?;
    Some((function.action.name.clone(), function.hand, path))
}

fn set_tilt(editing: &mut Editing, part: i32, row: i32, value: Option<f64>) {
    if let Some((action, hand, _)) = function(editing, part, row) {
        rules::set_tilt(&mut editing.state, &action, &hand, editing.side, value);
    }
}

fn show(ui: &MainWindow) {
    EDITING.with_borrow_mut(|editing| {
        let Some(editing) = editing else { return; };
        let logic = ui.global::<XrEditorLogic>();
        let state = &editing.state;
        editing.choices = editing.parts.iter().map(|part| choices(state, editing.side, part)).collect();
        let parts: Vec<XrPart> = editing
        .parts
        .iter()
        .zip(&editing.choices)
        .map(|(part, choices)| {
            let functions: Vec<XrFunction> = rules::on_path(state, &rules::path(editing.side, part))
            .into_iter()
            .map(|function| {
                let tilt = rules::tilt(state, &function.action.name, &function.hand);
                XrFunction {
                    name: function.action.label().into(),
                    moved: function.moved,
                    can_tilt: rules::tilt_possible(state, function.action, editing.side, part),
                    tilt: tilt.is_some(),
                    tilt_value: (tilt.unwrap_or(rules::TILT) * 100.0).round() as i32,
                }
            })
            .collect();
            XrPart { name: name("controls_kind_", rules::part_kind(part)).into(), functions: ModelRc::new(VecModel::from(functions)), choices: choices.len() as i32 }
        })
        .collect();
        logic.set_parts(ModelRc::new(VecModel::from(parts)));
        logic.set_can_reset(rules::has_changes(state, &paths(editing)));
    });
}

fn choices(state: &State, side: &str, part: &str) -> Vec<String> {
    let here = rules::path(side, part);
    let mut list: Vec<(bool, String, &Action)> = state
    .actions()
    .filter(|action| action.kind().and_then(|kind| rules::source_for(part, kind)).is_some_and(|source| rules::available(state, &source, side)))
    .filter_map(|action| {
        let now = rules::current_paths(state, &action.name, rules::hand_for(action, side));
        let foreign = now.is_empty() && rules::default_paths(state, &action.name, "").is_empty();
        (!now.contains(&here)).then(|| (foreign, action.label().to_lowercase(), action))
    })
    .collect();
    list.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    list.into_iter().map(|(_, _, action)| action.name.clone()).collect()
}

fn search(ui: &MainWindow, part: usize, text: &str) {
    let words: Vec<String> = text.to_lowercase().split_whitespace().map(str::to_string).collect();
    let found = EDITING.with_borrow(|editing| {
        let editing = editing.as_ref()?;
        let state = &editing.state;
        let choice = |(index, id): (usize, &String)| {
            let action = state.actions().find(|action| action.name == *id)?;
            let label = action.label();
            let text = format!("{label} {id}").to_lowercase();
            let now = rules::current_paths(state, id, rules::hand_for(action, editing.side));
            let tag = if now.is_empty() { i18n::tr("controls_xr_nowhere") } else { now.iter().map(|path| place(path)).collect::<Vec<_>>().join(" / ") };
            words.iter().all(|word| text.contains(word)).then(|| GameChoice { index: index as i32, name: label.into(), tag: tag.into() })
        };
        Some(editing.choices.get(part)?.iter().enumerate().filter_map(choice).collect::<Vec<_>>())
    });
    ui.global::<XrEditorLogic>().set_found(ModelRc::new(VecModel::from(found.unwrap_or_default())));
}

fn place(path: &str) -> String {
    let hand = rules::hand_of(path);
    let part = path.split("/input/").nth(1).unwrap_or_default();
    let key = match part.split('/').next().unwrap_or_default() {
        "squeeze" => "grip",
        "thumbstick" => "joystick",
        key => key,
    };
    format!("{} {}", name("controls_key_", key), i18n::tr(if hand == "right" { "controls_xr_right" } else { "controls_xr_left" }))
}
