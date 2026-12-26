use crate::logic::system::{i18n, shell};
use crate::logic::tools::{catalog, status, wayvr_design};
use crate::tabs::tools_tab;
use crate::widgets::autostart_card;
use crate::{MainWindow, WayvrLogic};
use slint::{ComponentHandle, ModelRc, VecModel};

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<WayvrLogic>();

    let weak = ui.as_weak();
    logic.on_refresh(move || {
        let Some(ui) = weak.upgrade() else { return; };
        let logic = ui.global::<WayvrLogic>();
        if !logic.get_busy() {
            logic.set_status("".into());
            logic.set_failed(false);
            logic.set_installed(wayvr_design::is_installed());
        }
    });

    let weak = ui.as_weak();
    logic.on_install(move || {
        let Some(ui) = weak.upgrade() else { return; };
        check_program(&ui);
    });

    let weak = ui.as_weak();
    logic.on_install_design(move || {
        let Some(ui) = weak.upgrade() else { return; };
        install_design(&ui);
    });

    let weak = ui.as_weak();
    logic.on_install_program(move || {
        let Some(ui) = weak.upgrade() else { return; };
        install_program(&ui);
    });

    let weak = ui.as_weak();
    logic.on_remove(move || {
        let Some(ui) = weak.upgrade() else { return; };
        remove(&ui);
    });

    logic.on_open_site(|| {
        shell::open_url(wayvr_design::SITE);
    });
}

pub fn prepare(ui: &MainWindow) {
    let (methods, preferred) = tools_tab::install_choices(wayvr_design::TOOL);
    let logic = ui.global::<WayvrLogic>();
    logic.set_methods(ModelRc::new(VecModel::from(methods)));
    logic.set_method_index(preferred);
    logic.invoke_refresh();
}

fn check_program(ui: &MainWindow) {
    working(ui, "wayvr_checking");
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let there = catalog::find(wayvr_design::TOOL).is_none_or(|tool| status::detect(tool).installed());
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let (methods, preferred) = tools_tab::install_choices(wayvr_design::TOOL);
            if there || methods.is_empty() {
                install_design(&ui);
                return;
            }
            let logic = ui.global::<WayvrLogic>();
            logic.set_busy(false);
            logic.set_status("".into());
            logic.set_methods(ModelRc::new(VecModel::from(methods)));
            logic.set_method_index(preferred);
            logic.set_ask_program(true);
        });
    });
}

pub fn install_program(ui: &MainWindow) {
    let logic = ui.global::<WayvrLogic>();
    logic.set_ask_program(false);
    working(ui, "wayvr_program_installing");
    let started = tools_tab::install_for(
        ui,
        wayvr_design::TOOL,
        logic.get_method_index(),
        |ui, text| ui.global::<WayvrLogic>().set_status(text.into()),
        |ui, result| match result {
            Ok(()) => {
                if ui.global::<WayvrLogic>().get_autostart() {
                    autostart_card::add_tool(ui, wayvr_design::TOOL);
                }
                install_design(ui);
            }
            Err(err) => finish(ui, Err(err)),
        },
    );
    if let Err(err) = started {
        finish(ui, Err(err));
    }
}

pub fn install_design(ui: &MainWindow) {
    ui.global::<WayvrLogic>().set_ask_program(false);
    working(ui, "wayvr_design_installing");
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let result = wayvr_design::install().map(|()| i18n::tr("wayvr_install_done"));
        let _ = weak.upgrade_in_event_loop(move |ui| finish(&ui, result));
    });
}

fn remove(ui: &MainWindow) {
    ui.global::<WayvrLogic>().set_ask_remove(false);
    let result = wayvr_design::remove().map(|saved| {
        let path = saved.map(|path| path.display().to_string()).unwrap_or_default();
        i18n::tr("wayvr_remove_done").replace("{path}", &path)
    });
    finish(ui, result);
}

fn working(ui: &MainWindow, key: &str) {
    let logic = ui.global::<WayvrLogic>();
    logic.set_busy(true);
    logic.set_failed(false);
    logic.set_status(i18n::tr(key).into());
}

fn finish(ui: &MainWindow, result: Result<String, String>) {
    let logic = ui.global::<WayvrLogic>();
    logic.set_busy(false);
    logic.set_failed(result.is_err());
    logic.set_installed(wayvr_design::is_installed());
    logic.set_status(result.unwrap_or_else(|err| i18n::tr("wayvr_failed").replace("{err}", &err)).into());
}
