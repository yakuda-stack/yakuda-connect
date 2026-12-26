use crate::logic::controls::editor;
use crate::logic::controls::manifest::Manifest;
use crate::logic::controls::profiles::{Controller, Input, Side};
use crate::logic::system::i18n;
use crate::tabs::controls_tab::{self, name};
use crate::{BindingEditorLogic, EditorDraft, EditorInput, EditorParam, MainWindow};
use serde_json::Value;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;

struct Editing {
    set: String,
    controller: &'static Controller,
    input: &'static Input,
    side: Side,
    drafts: Vec<Value>,
    selected: usize,
    actions: Vec<Vec<String>>,
}

thread_local! {
    static EDITING: RefCell<Option<Editing>> = const { RefCell::new(None) };
}

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<BindingEditorLogic>();

    let weak = ui.as_weak();
    logic.on_select(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        change(&ui, |editing| editing.selected = index as usize);
    });

    let weak = ui.as_weak();
    logic.on_add(move || {
        let Some(ui) = weak.upgrade() else { return; };
        change(&ui, add);
    });

    let weak = ui.as_weak();
    logic.on_remove(move || {
        let Some(ui) = weak.upgrade() else { return; };
        change(&ui, |editing| {
            if editing.selected < editing.drafts.len() {
                editing.drafts.remove(editing.selected);
                editing.selected = editing.selected.saturating_sub(1);
            }
        });
    });

    let weak = ui.as_weak();
    logic.on_mode_picked(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        change(&ui, |editing| {
            let input = editing.input;
            let Some(draft) = editing.drafts.get_mut(editing.selected) else { return; };
            if let Some(mode) = modes(input, draft).get(index as usize) {
                editor::set_mode(input, draft, mode);
            }
        });
    });

    let weak = ui.as_weak();
    logic.on_action_picked(move |row, index| {
        let Some(ui) = weak.upgrade() else { return; };
        change(&ui, |editing| {
            let action = editing.actions.get(row as usize).and_then(|list| list.get(index as usize)).cloned().unwrap_or_default();
            let input = editing.input;
            let Some(draft) = editing.drafts.get_mut(editing.selected) else { return; };
            if let Some(name) = editor::inputs(input, draft).get(row as usize) {
                editor::set_action(draft, name, &action);
            }
        });
    });

    let weak = ui.as_weak();
    logic.on_param_edited(move |id, text| {
        let Some(ui) = weak.upgrade() else { return; };
        let result = with_draft(|draft| editor::set_param(draft, &id, &text)).unwrap_or(Ok(()));
        ui.global::<BindingEditorLogic>().set_error(result.err().unwrap_or_default().into());
    });

    let weak = ui.as_weak();
    logic.on_param_removed(move |id| {
        let Some(ui) = weak.upgrade() else { return; };
        with_draft(|draft| editor::remove_param(draft, &id));
        show(&ui);
    });

    let weak = ui.as_weak();
    logic.on_param_added(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        change(&ui, |editing| {
            let input = editing.input;
            let Some(draft) = editing.drafts.get_mut(editing.selected) else { return; };
            if let Some(param) = addable(input, draft).get(index as usize) {
                let _ = editor::set_param(draft, param.name, param.default);
            }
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
        let drafts = editing.drafts.into_iter().filter(editor::has_action).collect();
        controls_tab::edit(&ui, |binding| editor::apply(binding, &editing.set, editing.input, editing.side, drafts));
    });
}

pub fn open(ui: &MainWindow, title: String, subtitle: String, set: String, controller: &'static Controller, input: &'static Input, side: Side) {
    let drafts = controls_tab::read(|_, binding| editor::drafts(binding, &set, input, side)).unwrap_or_default();
    let mut editing = Editing { set, controller, input, side, drafts, selected: 0, actions: Vec::new() };
    if editing.drafts.is_empty() {
        add(&mut editing);
    }
    if editing.drafts.is_empty() {
        return;
    }
    EDITING.set(Some(editing));
    let logic = ui.global::<BindingEditorLogic>();
    logic.set_title(title.into());
    logic.set_subtitle(subtitle.into());
    show(ui);
    logic.set_open(true);
}

fn close(ui: &MainWindow) {
    EDITING.set(None);
    ui.global::<BindingEditorLogic>().set_open(false);
}

fn add(editing: &mut Editing) {
    let draft = controls_tab::read(|_, binding| editor::new_draft(binding, editing.controller, editing.input, editing.side)).flatten();
    if let Some(draft) = draft {
        editing.drafts.push(draft);
        editing.selected = editing.drafts.len() - 1;
    }
}

fn change(ui: &MainWindow, action: impl FnOnce(&mut Editing)) {
    EDITING.with_borrow_mut(|editing| editing.as_mut().map(action));
    show(ui);
}

fn with_draft<T>(action: impl FnOnce(&mut Value) -> T) -> Option<T> {
    EDITING.with_borrow_mut(|editing| {
        let editing = editing.as_mut()?;
        editing.drafts.get_mut(editing.selected).map(action)
    })
}

fn modes(input: &Input, draft: &Value) -> Vec<String> {
    let mut modes: Vec<String> = editor::modes(input).into_iter().map(str::to_string).collect();
    let current = editor::mode(draft);
    if !modes.contains(&current) {
        modes.push(current);
    }
    modes
}

fn addable(input: &Input, draft: &Value) -> Vec<editor::Param> {
    let given = editor::params(draft);
    editor::known_params(input, &editor::mode(draft)).into_iter().filter(|param| given.iter().all(|(name, _)| name != param.name)).collect()
}

fn show(ui: &MainWindow) {
    EDITING.with_borrow_mut(|editing| {
        let Some(editing) = editing else { return; };
        controls_tab::read(|manifest, _| fill(ui, editing, manifest));
    });
}

fn fill(ui: &MainWindow, editing: &mut Editing, manifest: &Manifest) {
    let logic = ui.global::<BindingEditorLogic>();
    let input = editing.input;
    let lang = i18n::current();
    logic.set_error(SharedString::new());
    logic.set_selected(editing.selected as i32);
    logic.set_drafts(model(editing.drafts.iter().map(|draft| {
        let names = editor::inputs(input, draft);
        let actions: Vec<String> = names.iter().map(|name| editor::action(draft, name)).filter(|action| !action.is_empty()).map(|action| manifest.action_label(action, lang)).collect();
        let text = if actions.is_empty() { i18n::tr("controls_unbound") } else { actions.join("\n") };
        EditorDraft { mode: name("controls_mode_", &editor::mode(draft)).into(), actions: text.into(), bound: !actions.is_empty() }
    })));
    let Some(draft) = editing.drafts.get(editing.selected) else {
        logic.set_modes(model(std::iter::empty()));
        logic.set_inputs(model(std::iter::empty()));
        logic.set_params(model(std::iter::empty()));
        logic.set_addable(model(std::iter::empty()));
        return;
    };

    let modes = modes(input, draft);
    let mode = editor::mode(draft);
    logic.set_modes(model(modes.iter().map(|mode| name("controls_mode_", mode).into())));
    logic.set_mode(modes.iter().position(|other| *other == mode).unwrap_or(0) as i32);

    let mut rows = Vec::new();
    editing.actions.clear();
    for part in editor::inputs(input, draft) {
        let (ids, labels) = choices(manifest, &editing.set, draft, &part, lang);
        let current = editor::action(draft, &part);
        let choice = ids.iter().position(|id| id.eq_ignore_ascii_case(current)).unwrap_or(0) as i32;
        rows.push(EditorInput { name: name("controls_input_", &part).into(), choices: model(labels.into_iter().map(SharedString::from)), choice });
        editing.actions.push(ids);
    }
    logic.set_inputs(model(rows.into_iter()));

    let known = editor::known_params(input, &mode);
    logic.set_params(model(editor::params(draft).into_iter().map(|(id, value)| {
        let values = known.iter().find(|param| param.name == id).map(|param| param.choices.clone()).unwrap_or_default();
        EditorParam {
            name: name("controls_param_", &id).into(),
            choice: values.iter().position(|other| *other == value).map_or(-1, |index| index as i32),
            labels: model(values.iter().map(|value| name("controls_choice_", value).into())),
            values: model(values.iter().map(|value| (*value).into())),
            value: value.into(),
            id: id.into(),
        }
    })));
    let addable = addable(input, draft);
    let hint = (!addable.is_empty()).then(|| i18n::tr("controls_editor_param_add"));
    logic.set_addable(model(hint.into_iter().chain(addable.iter().map(|param| name("controls_param_", param.name))).map(SharedString::from)));
}

fn choices(manifest: &Manifest, set: &str, draft: &Value, part: &str, lang: &str) -> (Vec<String>, Vec<String>) {
    let mut list: Vec<(String, String)> = editor::choices(manifest, set, draft, part).into_iter().map(|id| (manifest.action_label(&id, lang), id)).collect();
    list.sort_by_key(|(label, _)| label.to_lowercase());
    let twice = |label: &str| list.iter().filter(|(other, _)| other == label).count() > 1;
    let labels: Vec<String> = list
    .iter()
    .map(|(label, id)| if twice(label) { format!("{label} ({})", id.rsplit('/').next().unwrap_or(id)) } else { label.clone() })
    .collect();
    let ids = std::iter::once(String::new()).chain(list.iter().map(|(_, id)| id.clone())).collect();
    (ids, std::iter::once(i18n::tr("controls_unbound")).chain(labels).collect())
}

fn model<T: Clone + 'static>(list: impl Iterator<Item = T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(list.collect::<Vec<_>>()))
}
