use crate::logic::games::prefix;
use crate::logic::mods::mod_updates::{self, ModUpdate};
use crate::logic::mods::{addons, zip_mod};
use crate::logic::system::i18n;
use crate::widgets::mods;
use crate::{AddonsLogic, GameSettingsLogic, MainWindow, ModSetupLogic, ModUpdateRow, ModUpdatesLogic, ModsLogic, ProtonLogic};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::time::Duration;

const WAITS: [u64; 3] = [0, 60, 600];

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<ModUpdatesLogic>();

    let weak = ui.as_weak();
    logic.on_run(move |all| {
        let Some(ui) = weak.upgrade() else { return; };
        let ids = ui.global::<ModUpdatesLogic>().get_rows().iter().filter(|row| all || row.selected).map(|row| row.id.into()).collect();
        run(&ui, ids);
    });

    logic.on_cancel(zip_mod::cancel);

    look(ui);
}

pub fn look(ui: &MainWindow) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        for wait in WAITS {
            std::thread::sleep(Duration::from_secs(wait));
            let answered = mod_updates::check();
            let _ = weak.upgrade_in_event_loop(|ui| {
                show(&ui);
                mods::refresh_rows(&ui);
            });
            if answered {
                break;
            }
        }
    });
}

pub fn show(ui: &MainWindow) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let updates = mod_updates::available();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let rows: Vec<ModUpdateRow> = updates.iter().map(row).collect();
            ui.global::<ModUpdatesLogic>().set_rows(ModelRc::new(VecModel::from(rows)));
        });
    });
}

pub fn update_game(ui: &MainWindow, appid: &str) -> bool {
    let logic = ui.global::<ModUpdatesLogic>();
    let addon = format!("{appid}/");
    let ids: Vec<String> = logic.get_rows().iter().map(|row| row.id.into()).filter(|id: &String| id == appid || id.starts_with(&addon)).collect();
    if !ids.iter().any(|id| id.starts_with(&addon)) {
        return false;
    }
    let proton = ui.global::<ProtonLogic>();
    if !proton.get_busy() {
        proton.set_status("".into());
        proton.set_finished(false);
    }
    proton.set_open(true);
    run(ui, ids);
    true
}

fn row(update: &ModUpdate) -> ModUpdateRow {
    ModUpdateRow { id: update.id().into(), name: update.name.as_str().into(), change: format!("{} → {}", update.have, update.version).into(), selected: true }
}

fn run(ui: &MainWindow, ids: Vec<String>) {
    let logic = ui.global::<ModUpdatesLogic>();
    let busy = logic.get_busy() || ui.global::<ModsLogic>().get_busy() || ui.global::<ModSetupLogic>().get_busy() || ui.global::<AddonsLogic>().get_busy() || ui.global::<GameSettingsLogic>().get_busy();
    if ids.is_empty() || busy {
        return;
    }
    logic.set_busy(true);
    logic.set_finished(false);
    logic.set_progress(0.0);
    logic.set_status(i18n::tr("mods_zip_searching").into());
    mods::set_busy(ui, true);
    zip_mod::start();
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let updates: Vec<ModUpdate> = mod_updates::available().into_iter().filter(|update| ids.contains(&update.id())).collect();
        let mut problems = Vec::new();
        let mut done = 0;
        for update in &updates {
            let name = update.name.clone();
            let report = |percent: u64| {
                let text = format!("{name}: {percent} %");
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    let logic = ui.global::<ModUpdatesLogic>();
                    logic.set_progress(percent as f32 / 100.0);
                    logic.set_status(text.into());
                });
            };
            match install(update, &report) {
                Ok(()) => done += 1,
                Err(key) => problems.push(format!("{name}: {}", i18n::tr(key).replace("{name}", &name))),
            }
            if zip_mod::cancelled() {
                break;
            }
        }
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<ModUpdatesLogic>();
            let summary = (done > 0).then(|| i18n::tr("mods_updates_done").replace("{n}", &done.to_string()));
            logic.set_busy(false);
            logic.set_finished(true);
            logic.set_ok(problems.is_empty());
            logic.set_status(summary.into_iter().chain(problems).collect::<Vec<_>>().join("\n").into());
            mods::set_busy(&ui, false);
            mods::refresh(&ui);
        });
    });
}

fn install(update: &ModUpdate, report: &dyn Fn(u64)) -> Result<(), &'static str> {
    if prefix::game_running(&update.appid) {
        return Err("addons_running");
    }
    if update.addon.is_empty() { zip_mod::install(&update.appid, report) } else { addons::install(&update.appid, &update.addon, report) }
}
