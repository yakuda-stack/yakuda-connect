use crate::logic::games::{prefix, steam_config};
use crate::logic::mods::addons::{self, ADDONS, CAS, OPTISCALER, Offer};
use crate::logic::mods::{mod_updates as updates, rearview, zip_mod};
use crate::logic::system::{i18n, shell};
use crate::widgets::game_settings::{self, CACHYOS, Mood};
use crate::widgets::{mod_updates, mods};
use crate::{AddonRow, AddonsLogic, GameSettingsLogic, MainWindow, ModSetupLogic};
use slint::{ComponentHandle, Model, ModelRc, VecModel};

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<AddonsLogic>();

    let weak = ui.as_weak();
    logic.on_run(move |key, action| {
        let Some(ui) = weak.upgrade() else { return; };
        run(&ui, &key, &action);
    });

    let weak = ui.as_weak();
    logic.on_answer(move |yes| {
        let Some(ui) = weak.upgrade() else { return; };
        let logic = ui.global::<AddonsLogic>();
        let key = logic.get_ask();
        logic.set_ask("".into());
        if yes {
            install(&ui, &key);
        }
    });

    let weak = ui.as_weak();
    logic.on_refresh(move || {
        let Some(ui) = weak.upgrade() else { return; };
        refresh(&ui);
    });

    let weak = ui.as_weak();
    logic.on_answer_rearview(move |yes| {
        let Some(ui) = weak.upgrade() else { return; };
        let logic = ui.global::<AddonsLogic>();
        rearview::asked();
        logic.set_rearview_started(yes);
        logic.set_rearview_open(yes);
        if yes {
            install(&ui, rearview::KEY);
        }
    });
}

pub fn show(ui: &MainWindow, appid: &str) {
    let logic = ui.global::<AddonsLogic>();
    if logic.get_busy() {
        return;
    }
    logic.set_appid(appid.into());
    logic.set_open(false);
    logic.set_anti_cheat(false);
    logic.set_upscaler(false);
    logic.set_rows(ModelRc::default());
    logic.set_status("".into());
    logic.set_ask("".into());
    refresh(ui);
}

fn refresh(ui: &MainWindow) {
    let appid = appid(ui);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let offers = addons::offers(&appid);
        let upscaler = addons::has_upscaler(&appid);
        let ask = rearview::should_ask(&appid);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            if self::appid(&ui) != appid {
                return;
            }
            let logic = ui.global::<AddonsLogic>();
            let setup = ui.global::<ModSetupLogic>();
            if ask && setup.get_open() && !setup.get_busy() && !setup.get_cyberpunk_tip() && setup.get_ask().is_empty() {
                logic.set_rearview_started(false);
                logic.set_rearview_open(true);
            }
            let first = logic.get_rows().row_count() == 0;
            let rows: Vec<AddonRow> = offers.list.iter().map(row).collect();
            if first && rows.iter().any(|row| row.update) {
                logic.set_open(true);
            }
            logic.set_rows(ModelRc::new(VecModel::from(rows)));
            logic.set_anti_cheat(offers.anti_cheat);
            logic.set_upscaler(upscaler);
            game_settings::upscaler_known(&ui, &appid);
        });
    });
}

fn row(offer: &Offer) -> AddonRow {
    let addon = offer.addon;
    let by = i18n::tr("mods_by").replace("{name}", addon.author);
    let update = updates::of(addon.key, &offer.version).filter(|_| offer.installed);
    let info = if let Some(version) = &update { format!("{} → {version}", offer.version) } else if offer.installed { offer.version.clone() } else { i18n::tr(&format!("addons_info_{}", addon.key.replace('-', "_"))) };
    AddonRow { key: addon.key.into(), name: addon.name.into(), info: format!("{by} · {info}").into(), installed: offer.installed, update: update.is_some() }
}

fn run(ui: &MainWindow, key: &str, action: &str) {
    match action {
        "cancel" => zip_mod::cancel(),
        "site" => {
            if let Some(addon) = ADDONS.iter().find(|addon| addon.key == key) {
                shell::open_url(addon.site);
            }
        }
        "folder" => {
            if !addons::folder(&appid(ui), key).is_some_and(|dir| shell::open_url(&dir.to_string_lossy())) {
                set_status(ui, i18n::tr("games_folder_failed"), Mood::Bad);
            }
        }
        "remove" => remove(ui, key),
        "install" if key == OPTISCALER => {
            let proton = steam_config::proton(&appid(ui)).unwrap_or_default().to_lowercase();
            let logic = ui.global::<AddonsLogic>();
            logic.set_ask_text(i18n::tr(if proton.contains(CACHYOS) { "addons_ask_cachyos" } else { "addons_ask_optiscaler" }).into());
            logic.set_ask(key.into());
        }
        _ => install(ui, key),
    }
}

fn install(ui: &MainWindow, key: &str) {
    let key = key.to_string();
    let weak = ui.as_weak();
    let done = if key == rearview::KEY { "addons_done_vr_rearview" } else if key == CAS { "addons_done_cas" } else if key == OPTISCALER { "addons_done_optiscaler" } else { "addons_done_vrperfkit" };
    work(ui, "mods_zip_searching", move |appid| {
        let report = |percent: u64| {
            let _ = weak.upgrade_in_event_loop(move |ui| set_status(&ui, i18n::tr("mods_zip_loading").replace("{n}", &percent.to_string()), Mood::Info));
        };
        addons::install(appid, &key, &report).map(|()| i18n::tr(done))
    });
}

fn remove(ui: &MainWindow, key: &str) {
    let key = key.to_string();
    work(ui, "mods_working", move |appid| addons::remove(appid, &key).map(|clean| i18n::tr(if clean { "addons_removed" } else { "addons_removed_partly" })));
}

fn work(ui: &MainWindow, running: &str, job: impl FnOnce(&str) -> Result<String, &'static str> + Send + 'static) {
    let logic = ui.global::<AddonsLogic>();
    if logic.get_busy() || ui.global::<GameSettingsLogic>().get_busy() || ui.global::<ModSetupLogic>().get_busy() {
        return;
    }
    let appid = appid(ui);
    if prefix::game_running(&appid) {
        set_status(ui, i18n::tr("addons_running"), Mood::Bad);
        return;
    }
    logic.set_busy(true);
    set_status(ui, i18n::tr(running), Mood::Info);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let result = job(&appid);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            ui.global::<AddonsLogic>().set_busy(false);
            match result {
                Ok(text) => set_status(&ui, text, Mood::Good),
                Err(key) => set_status(&ui, i18n::tr(key), Mood::Bad),
            }
            refresh(&ui);
            mod_updates::show(&ui);
            mods::refresh_rows(&ui);
        });
    });
}

fn set_status(ui: &MainWindow, text: String, mood: Mood) {
    let logic = ui.global::<AddonsLogic>();
    logic.set_mood(mood as i32);
    logic.set_status(text.into());
}

fn appid(ui: &MainWindow) -> String {
    ui.global::<AddonsLogic>().get_appid().into()
}
