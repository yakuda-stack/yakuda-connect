use crate::logic::controls::extras::{self, CHORD_KINDS, LISTS, List, Source};
use crate::logic::controls::profiles::{Controller, Side};
use crate::logic::system::i18n;
use crate::tabs::controls_tab::{self, name};
use crate::{ControlsLogic, ExtraInput, ExtraLogic, ExtraRow, MainWindow};
use serde_json::Value;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;

struct Editing {
    set: String,
    list: List,
    index: Option<usize>,
    entry: Value,
    paths: Vec<String>,
    actions: Vec<String>,
}

thread_local! {
    static EDITING: RefCell<Option<Editing>> = const { RefCell::new(None) };
}

pub fn setup(ui: &MainWindow) {
    let weak = ui.as_weak();
    ui.global::<ControlsLogic>().on_extra_clicked(move |list, index| {
        let Some(ui) = weak.upgrade() else { return; };
        if let Some(list) = LISTS.get(list as usize) {
            open(&ui, *list, usize::try_from(index).ok());
        }
    });
    let logic = ui.global::<ExtraLogic>();

    let weak = ui.as_weak();
    logic.on_source_picked(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        change(&ui, |editing| {
            if let Some(path) = editing.paths.get(index as usize) {
                editing.entry["path"] = path.as_str().into();
            }
        });
    });

    let weak = ui.as_weak();
    logic.on_action_picked(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        change(&ui, |editing| {
            if let Some(action) = editing.actions.get(index as usize) {
                editing.entry["output"] = action.as_str().into();
            }
        });
    });

    let weak = ui.as_weak();
    logic.on_input_picked(move |row, index| {
        let Some(ui) = weak.upgrade() else { return; };
        change(&ui, |editing| {
            let path = editing.paths.get(index as usize).cloned();
            chord(editing, |inputs| {
                if let Some((input, path)) = inputs.get_mut(row as usize).zip(path) {
                    input.0 = path;
                }
            });
        });
    });

    let weak = ui.as_weak();
    logic.on_kind_picked(move |row, index| {
        let Some(ui) = weak.upgrade() else { return; };
        change(&ui, |editing| {
            chord(editing, |inputs| {
                if let Some((input, kind)) = inputs.get_mut(row as usize).zip(CHORD_KINDS.get(index as usize)) {
                    input.1 = (*kind).into();
                }
            });
        });
    });

    let weak = ui.as_weak();
    logic.on_input_added(move || {
        let Some(ui) = weak.upgrade() else { return; };
        change(&ui, |editing| {
            let used = extras::chord(&editing.entry);
            let next = editing.paths.iter().find(|path| used.iter().all(|(other, _)| other != *path)).cloned();
            chord(editing, |inputs| inputs.extend(next.map(|path| (path, CHORD_KINDS[0].to_string()))));
        });
    });

    let weak = ui.as_weak();
    logic.on_input_removed(move |row| {
        let Some(ui) = weak.upgrade() else { return; };
        change(&ui, |editing| {
            chord(editing, |inputs| {
                if inputs.len() > 1 && (row as usize) < inputs.len() {
                    inputs.remove(row as usize);
                }
            });
        });
    });

    let weak = ui.as_weak();
    logic.on_cancel(move || {
        let Some(ui) = weak.upgrade() else { return; };
        close(&ui);
    });

    let weak = ui.as_weak();
    logic.on_finish(move |delete| {
        let Some(ui) = weak.upgrade() else { return; };
        let Some(editing) = EDITING.take() else { return; };
        close(&ui);
        controls_tab::edit(&ui, |binding| extras::put(binding, &editing.set, editing.list, editing.index, (!delete).then_some(editing.entry)));
    });
}

pub fn show_rows(ui: &MainWindow) {
    let logic = ui.global::<ControlsLogic>();
    let controller = controls_tab::controller(ui);
    let set = controls_tab::current_set(ui);
    let lang = i18n::current();
    let mut rows = Vec::new();
    let mut counts = Vec::new();
    controls_tab::read(|manifest, binding| {
        for (place, list) in LISTS.into_iter().enumerate() {
            let sources = extras::sources(controller, binding, list);
            let entries = extras::entries(binding, &set, list);
            for (index, entry) in entries.iter().enumerate() {
                let action = manifest.action_label(entry["output"].as_str().unwrap_or_default(), lang);
                let from = if list == List::Chords {
                    let inputs = extras::chord(entry);
                    inputs.iter().map(|(path, kind)| format!("{} ({})", path_label(&sources, controller, list, path), name("controls_chord_", kind))).collect::<Vec<_>>().join(" + ")
                } else {
                    path_label(&sources, controller, list, entry["path"].as_str().unwrap_or_default())
                };
                rows.push(ExtraRow { list: place as i32, index: index as i32, title: i18n::tr(&format!("controls_extra_{}", list.key())).into(), left: from.into(), right: action.into() });
            }
            if !sources.is_empty() && !extras::actions(manifest, &set, list, "").is_empty() {
                rows.push(ExtraRow { list: place as i32, index: -1, title: i18n::tr(&format!("controls_extra_add_{}", list.key())).into(), left: SharedString::new(), right: SharedString::new() });
            }
            if !entries.is_empty() {
                counts.push(i18n::tr(&format!("controls_extra_count_{}", list.key())).replace("{count}", &entries.len().to_string()));
            }
        }
    });
    logic.set_extras(ModelRc::new(VecModel::from(rows)));
    logic.set_extras_summary(counts.join(" · ").into());
}

fn open(ui: &MainWindow, list: List, index: Option<usize>) {
    let controller = controls_tab::controller(ui);
    let set = controls_tab::current_set(ui);
    let entry = controls_tab::read(|manifest, binding| match index {
        Some(index) => extras::entries(binding, &set, list).get(index).cloned(),
        None => extras::new_entry(manifest, binding, controller, &set, list),
    });
    let Some(entry) = entry.flatten() else { return; };
    EDITING.set(Some(Editing { set, list, index, entry, paths: Vec::new(), actions: Vec::new() }));
    let logic = ui.global::<ExtraLogic>();
    logic.set_title(i18n::tr(&format!("controls_extra_{}", list.key())).into());
    logic.set_subtitle(controls_tab::subtitle(ui).into());
    logic.set_chord(list == List::Chords);
    logic.set_can_delete(index.is_some());
    logic.set_kinds(model(CHORD_KINDS.iter().map(|kind| name("controls_chord_", kind))));
    show(ui);
    logic.set_open(true);
}

fn close(ui: &MainWindow) {
    EDITING.set(None);
    ui.global::<ExtraLogic>().set_open(false);
}

fn change(ui: &MainWindow, action: impl FnOnce(&mut Editing)) {
    EDITING.with_borrow_mut(|editing| editing.as_mut().map(action));
    show(ui);
}

fn chord(editing: &mut Editing, action: impl FnOnce(&mut Vec<(String, String)>)) {
    let mut inputs = extras::chord(&editing.entry);
    action(&mut inputs);
    extras::set_chord(&mut editing.entry, &inputs);
}

fn show(ui: &MainWindow) {
    let logic = ui.global::<ExtraLogic>();
    let controller = controls_tab::controller(ui);
    EDITING.with_borrow_mut(|editing| {
        let Some(editing) = editing else { return; };
        controls_tab::read(|manifest, binding| {
            let sources = extras::sources(controller, binding, editing.list);
            let inputs = extras::chord(&editing.entry);
            let current = editing.entry["path"].as_str().unwrap_or_default().to_string();
            let output = editing.entry["output"].as_str().unwrap_or_default().to_string();
            editing.paths = sources.iter().map(|source| source.path.clone()).collect();
            for path in inputs.iter().map(|(path, _)| path).chain(Some(&current)).filter(|path| !path.is_empty()) {
                if !editing.paths.iter().any(|other| other.eq_ignore_ascii_case(path)) {
                    editing.paths.push(path.clone());
                }
            }
            editing.actions = extras::actions(manifest, &editing.set, editing.list, &output);
            let place = |list: &[String], text: &str| list.iter().position(|other| other.eq_ignore_ascii_case(text)).map_or(-1, |index| index as i32);
            logic.set_sources(model(editing.paths.iter().map(|path| path_label(&sources, controller, editing.list, path))));
            logic.set_source(place(&editing.paths, &current));
            logic.set_actions(model(editing.actions.iter().map(|action| manifest.action_label(action, i18n::current()))));
            logic.set_action(place(&editing.actions, &output));
            let kind = |kind: &str| CHORD_KINDS.iter().position(|other| *other == kind).map_or(-1, |index| index as i32);
            let rows: Vec<ExtraInput> = inputs.iter().map(|(path, how)| ExtraInput { source: place(&editing.paths, path), kind: kind(how) }).collect();
            logic.set_can_add(rows.len() < editing.paths.len());
            logic.set_inputs(ModelRc::new(VecModel::from(rows)));
        });
    });
}

fn path_label(sources: &[Source], controller: &Controller, list: List, path: &str) -> String {
    let Some(source) = sources.iter().find(|source| source.path.eq_ignore_ascii_case(path)) else { return path.into(); };
    let text = match list {
        List::Poses => name("controls_pose_", source.input.name()),
        List::Skeleton => i18n::tr("controls_extra_skeleton"),
        List::Haptics => i18n::tr("controls_extra_haptics"),
        List::Chords => controls_tab::key_name(source.input, controller),
    };
    match source.side {
        Side::Left => format!("{text} {}", i18n::tr("controls_xr_left")),
        Side::Right => format!("{text} {}", i18n::tr("controls_xr_right")),
        Side::Single => text,
    }
}

fn model(list: impl Iterator<Item = String>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(list.map(SharedString::from).collect::<Vec<_>>()))
}
