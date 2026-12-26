use crate::logic::controls::setups::{self, Setup};
use crate::logic::system::i18n;
use crate::tabs::{controls_layout, controls_tab, openxr_controls};
use crate::{ControlsLogic, MainWindow};
use serde_json::Value;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<ControlsLogic>();

    let weak = ui.as_weak();
    logic.on_profile_save(move |name| {
        let Some(ui) = weak.upgrade() else { return; };
        save(&ui, name.trim());
    });

    let weak = ui.as_weak();
    logic.on_profile_delete(move |name| {
        let Some(ui) = weak.upgrade() else { return; };
        let mut all = setups::load();
        all.remove(name.as_str());
        write(&ui, &all, "controls_profile_deleted", &name);
        if ui.global::<ControlsLogic>().get_profile() == name {
            ui.global::<ControlsLogic>().set_profile(SharedString::new());
        }
    });
}

pub fn show(ui: &MainWindow) {
    let logic = ui.global::<ControlsLogic>();
    logic.set_profile(SharedString::new());
    refresh(ui);
}

pub fn load(ui: &MainWindow, name: &str) {
    let Some(setup) = setups::load().remove(name) else { return; };
    match setup.mappings {
        Some(mappings) => openxr_controls::change(ui, |state| state.mappings = mappings),
        None => controls_tab::edit(ui, |binding| *binding = setup.binding),
    }
    controls_layout::apply(ui, setup.layout);
    ui.global::<ControlsLogic>().set_profile(name.into());
    controls_tab::show_file(ui, i18n::tr("controls_profile_loaded").replace("{name}", name), false);
}

fn save(ui: &MainWindow, name: &str) {
    if name.is_empty() {
        return;
    }
    let controller = controls_tab::controller(ui);
    let mappings = openxr_controls::read(|state| state.mappings.clone());
    let setup = Setup {
        game: ui.global::<ControlsLogic>().get_game_name().into(),
        controller: controller.id.into(),
        binding: if mappings.is_some() { Value::Null } else { controls_tab::read(|_, binding| binding.clone()).unwrap_or_default() },
        mappings,
        layout: controls_layout::current(controller),
    };
    let mut all = setups::load();
    all.insert(name.into(), setup);
    if write(ui, &all, "controls_profile_saved", name) {
        ui.global::<ControlsLogic>().set_profile(name.into());
    }
}

fn write(ui: &MainWindow, all: &std::collections::BTreeMap<String, Setup>, done: &str, name: &str) -> bool {
    let result = setups::save(all);
    match &result {
        Ok(()) => controls_tab::show_file(ui, i18n::tr(done).replace("{name}", name), false),
        Err(err) => controls_tab::show_file(ui, i18n::tr("controls_save_failed").replace("{err}", &err.to_string()), true),
    }
    refresh(ui);
    result.is_ok()
}

fn refresh(ui: &MainWindow) {
    let logic = ui.global::<ControlsLogic>();
    let game = logic.get_game_name();
    let controller = controls_tab::controller(ui).id;
    let openxr = openxr_controls::active();
    let all = setups::load();
    let names: Vec<SharedString> = all.iter().filter(|(_, setup)| setups::fits(setup, &game, controller, openxr)).map(|(name, _)| name.into()).collect();
    let taken: Vec<SharedString> = all.keys().map(SharedString::from).collect();
    logic.set_profiles(ModelRc::new(VecModel::from(names)));
    logic.on_profile_known(move |name| taken.iter().any(|other| other.as_str() == name.trim()));
}
