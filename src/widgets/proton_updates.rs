use crate::logic::games::proton_install::{self, Step};
use crate::logic::games::recommended::{self, Build};
use crate::logic::system::i18n;
use crate::widgets::{game_settings, proton_changed};
use crate::{MainWindow, ProtonLogic, ProtonUpdate};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<ProtonLogic>();

    let weak = ui.as_weak();
    logic.on_update_all(move || {
        let Some(ui) = weak.upgrade() else { return; };
        let keys = ui.global::<ProtonLogic>().get_updates().iter().map(|row| row.key).collect();
        run(&ui, keys);
    });

    let weak = ui.as_weak();
    logic.on_update_selected(move || {
        let Some(ui) = weak.upgrade() else { return; };
        let keys = ui.global::<ProtonLogic>().get_updates().iter().filter(|row| row.selected).map(|row| row.key).collect();
        run(&ui, keys);
    });

    logic.on_cancel(proton_install::cancel);

    show_updates(ui);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        proton_install::check_daily();
        let _ = weak.upgrade_in_event_loop(|ui| {
            if !ui.global::<ProtonLogic>().get_busy() {
                show_updates(&ui);
            }
        });
    });
}

pub fn run(ui: &MainWindow, keys: Vec<SharedString>) {
    let before = proton_changed::majors(&keys);
    run_then(ui, keys, move |ui, _| proton_changed::after_update(ui, before));
}

pub fn run_then(ui: &MainWindow, keys: Vec<SharedString>, done: impl FnOnce(&MainWindow, bool) + Send + 'static) {
    let logic = ui.global::<ProtonLogic>();
    let builds: Vec<&'static Build> = recommended::builds().into_iter().filter(|build| keys.iter().any(|key| key == build.key.as_str())).collect();
    if builds.is_empty() || logic.get_busy() {
        return;
    }
    logic.set_busy(true);
    logic.set_finished(false);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let mut result = Ok(());
        let mut name = "";
        for build in builds {
            name = &build.name;
            let report = |step| {
                let _ = weak.upgrade_in_event_loop(move |ui| show_step(&ui, name, step));
            };
            result = proton_install::install(build, &report);
            if result.is_err() {
                break;
            }
        }
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<ProtonLogic>();
            logic.set_busy(false);
            logic.set_finished(true);
            let ok = result.is_ok();
            logic.set_ok(ok);
            logic.set_status(text(result.err().unwrap_or("games_proton_installed"), name).into());
            show_updates(&ui);
            game_settings::refresh_protons(&ui);
            done(&ui, ok);
        });
    });
}

fn show_updates(ui: &MainWindow) {
    let logic = ui.global::<ProtonLogic>();
    let updates = proton_install::updates();
    let rows: Vec<ProtonUpdate> = recommended::builds()
    .into_iter()
    .filter_map(|build| {
        let version = updates.get(&build.key)?;
        Some(ProtonUpdate { key: build.key.as_str().into(), name: build.name.as_str().into(), version: version.into(), selected: true })
    })
    .collect();
    logic.set_updates(ModelRc::new(VecModel::from(rows)));
}

fn show_step(ui: &MainWindow, name: &str, step: Step) {
    let logic = ui.global::<ProtonLogic>();
    let (key, percent) = match step {
        Step::Lookup => ("games_proton_lookup", 0),
        Step::Download(percent) => ("games_proton_download", percent),
        Step::Check => ("games_proton_check", 100),
        Step::Unpack => ("games_proton_unpack", 100),
    };
    logic.set_ok(true);
    logic.set_progress(percent as f32 / 100.0);
    logic.set_status(text(key, name).replace("{percent}", &percent.to_string()).into());
}

fn text(key: &str, name: &str) -> String {
    i18n::tr(key).replace("{name}", name)
}
