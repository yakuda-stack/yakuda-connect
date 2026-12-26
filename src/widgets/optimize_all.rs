use crate::logic::config::settings;
use crate::logic::games::backup::{self, Reason};
use crate::logic::games::prefix::{self, Prefix};
use crate::logic::games::proton::Proton;
use crate::logic::games::{optimize, pictures, proton, recommended, steam_config, vrchat};
use crate::logic::system::{gpu, i18n};
use crate::logic::tools::steam;
use crate::tabs::games_tab;
use crate::tabs::streaming_tab::GPU_KEY;
use crate::widgets::optimize::{CACHE_SIZE, vrchat_prefix};
use crate::widgets::proton_changed::{self, Change};
use crate::widgets::{game_settings, proton_updates};
use crate::{MainWindow, OptimizeAllLogic, OptimizeRow, ProtonLogic};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::{Cell, RefCell};

type Outcome = Result<Option<Change>, &'static str>;

#[derive(Clone)]
struct Job {
    appid: String,
    name: String,
    running: bool,
}

#[derive(Clone, Copy)]
struct Wishes {
    backup: bool,
    cache: i32,
}

thread_local! {
    static MAY_CLOSE_STEAM: Cell<bool> = const { Cell::new(false) };
    static RUNNING: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<OptimizeAllLogic>();

    let weak = ui.as_weak();
    logic.on_show(move || {
        let Some(ui) = weak.upgrade() else { return; };
        show(&ui);
    });

    let weak = ui.as_weak();
    logic.on_select(move |index, selected| {
        let Some(ui) = weak.upgrade() else { return; };
        let rows = ui.global::<OptimizeAllLogic>().get_rows();
        if let Some(mut row) = rows.row_data(index as usize) {
            row.selected = selected;
            rows.set_row_data(index as usize, row);
        }
        count(&ui);
    });

    let weak = ui.as_weak();
    logic.on_apply(move || {
        let Some(ui) = weak.upgrade() else { return; };
        MAY_CLOSE_STEAM.set(false);
        next_step(&ui, false);
    });

    let weak = ui.as_weak();
    logic.on_steam_answer(move |close| {
        let Some(ui) = weak.upgrade() else { return; };
        ui.global::<OptimizeAllLogic>().set_ask_steam(false);
        if close {
            MAY_CLOSE_STEAM.set(true);
            next_step(&ui, false);
        } else {
            set_status(&ui, &i18n::tr("games_steam_kept"), false);
        }
    });
}

fn show(ui: &MainWindow) {
    let logic = ui.global::<OptimizeAllLogic>();
    logic.set_rows(ModelRc::default());
    logic.set_backup(backup::automatic(backup::AUTO_OPTIMIZE));
    logic.set_cache_size(CACHE_SIZE as f32);
    logic.set_cache_max(vrchat::CACHE_MAX);
    logic.set_loading(true);
    set_status(ui, "", true);
    count(ui);
    logic.set_open(true);
    let games = games_tab::open_games();
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let (vendor, installed) = basics();
        let rows: Vec<OptimizeRow> = games.into_iter().filter_map(|(appid, name)| row(&appid, &name, &vendor, &installed)).collect();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<OptimizeAllLogic>();
            logic.set_rows(ModelRc::new(VecModel::from(rows)));
            logic.set_loading(false);
            count(&ui);
        });
    });
}

fn basics() -> (String, Vec<Proton>) {
    (gpu::vendor(&settings::get(GPU_KEY).unwrap_or_default()), proton::installed())
}

fn row(appid: &str, name: &str, vendor: &str, installed: &[Proton]) -> Option<OptimizeRow> {
    let plan = optimize::plan(appid, vendor, installed).filter(|plan| !plan.done())?;
    let mut parts = Vec::new();
    if !plan.proton_set {
        parts.push(if plan.proton_installed { plan.proton.into() } else { i18n::tr("games_optimize_will_install").replace("{name}", plan.proton) });
    }
    if !plan.missing.is_empty() {
        parts.push(i18n::tr("games_optimize_options"));
    }
    let prefix = vrchat_prefix(appid);
    if prefix.as_ref().is_some_and(|prefix| !pictures::linked(prefix)) {
        parts.push(i18n::tr("games_optimize_pictures"));
    }
    let cache = prefix.is_some_and(|prefix| vrchat::cache_size(&prefix) <= vrchat::CACHE_DEFAULT);
    if cache {
        parts.push(i18n::tr("games_optimize_cache"));
    }
    Some(OptimizeRow { appid: appid.into(), name: name.into(), detail: parts.join(" · ").into(), selected: true, cache })
}

fn count(ui: &MainWindow) {
    let logic = ui.global::<OptimizeAllLogic>();
    logic.set_selected(logic.get_rows().iter().filter(|row| row.selected).count() as i32);
}

fn chosen(ui: &MainWindow) -> Vec<Job> {
    let logic = ui.global::<OptimizeAllLogic>();
    logic
    .get_rows()
    .iter()
    .filter(|row| row.selected)
    .map(|row| Job { running: prefix::game_running(&row.appid), appid: row.appid.into(), name: row.name.into() })
    .collect()
}

fn next_step(ui: &MainWindow, installed: bool) {
    let logic = ui.global::<OptimizeAllLogic>();
    if steam::running() && !MAY_CLOSE_STEAM.get() {
        logic.set_ask_steam(true);
        return;
    }
    if ui.global::<ProtonLogic>().get_busy() {
        set_status(ui, &i18n::tr("games_optimize_wait"), false);
        return;
    }
    let missing = missing_builds(ui);
    if missing.is_empty() {
        close_steam(ui);
    } else if installed {
        set_status(ui, &i18n::tr("games_optimize_no_proton"), false);
    } else {
        logic.set_busy(true);
        set_status(ui, "", true);
        proton_updates::run_then(ui, missing, |ui, ok| {
            ui.global::<OptimizeAllLogic>().set_busy(false);
            if ok {
                next_step(ui, true);
            } else {
                let reason = ui.global::<ProtonLogic>().get_status();
                set_status(ui, &reason, false);
            }
        });
    }
}

fn missing_builds(ui: &MainWindow) -> Vec<SharedString> {
    let (vendor, installed) = basics();
    let mut keys: Vec<SharedString> = Vec::new();
    for job in chosen(ui).iter().filter(|job| !job.running) {
        let needed = optimize::plan(&job.appid, &vendor, &installed).is_some_and(|plan| !plan.proton_installed);
        let key = recommended::picks(&job.appid).first().map(|pick| pick.build.key.as_str().into());
        if let Some(key) = key.filter(|key| needed && !keys.contains(key)) {
            keys.push(key);
        }
    }
    keys
}

fn close_steam(ui: &MainWindow) {
    let logic = ui.global::<OptimizeAllLogic>();
    let jobs = chosen(ui);
    if jobs.iter().all(|job| job.running) {
        let names: Vec<&str> = jobs.iter().map(|job| job.name.as_str()).collect();
        set_status(ui, &i18n::tr("games_still_running").replace("{name}", &names.join(", ")), false);
        return;
    }
    logic.set_busy(true);
    if !steam::running() {
        work(ui, false);
        return;
    }
    RUNNING.set(jobs.into_iter().filter(|job| job.running).map(|job| job.appid).collect());
    set_status(ui, &i18n::tr("games_steam_closing"), true);
    game_settings::when_steam_closed(ui, |ui, closed| {
        if closed {
            work(ui, true);
        } else {
            ui.global::<OptimizeAllLogic>().set_busy(false);
            set_status(ui, &i18n::tr("games_steam_not_closed"), false);
        }
    });
}

fn work(ui: &MainWindow, restart: bool) {
    let logic = ui.global::<OptimizeAllLogic>();
    let ran = RUNNING.take();
    let mut jobs = chosen(ui);
    for job in &mut jobs {
        job.running |= ran.contains(&job.appid);
    }
    let wishes = Wishes { backup: logic.get_backup(), cache: logic.get_cache_size().round() as i32 };
    set_status(ui, &i18n::tr("games_optimize_running"), true);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let (vendor, installed) = basics();
        let results: Vec<(String, Outcome)> = jobs.into_iter().map(|job| (job.name.clone(), one(&job, wishes, &vendor, &installed))).collect();
        let restarted = !restart || steam::start().is_ok();
        let _ = weak.upgrade_in_event_loop(move |ui| finish(&ui, results, restarted));
    });
}

fn one(job: &Job, wishes: Wishes, vendor: &str, installed: &[Proton]) -> Outcome {
    if job.running {
        return Err("games_optimize_is_running");
    }
    let plan = optimize::plan(&job.appid, vendor, installed).ok_or("games_config_missing")?;
    if !plan.proton_set && optimize::is_older(&job.appid, installed) {
        return Err("games_optimize_older");
    }
    if let Some(prefix) = Prefix::find(&job.appid).filter(|_| wishes.backup && !plan.proton_set) {
        if backup::estimate(&prefix).map_err(|_| "games_backup_failed")?.0 > 0 {
            backup::create(&job.appid, &prefix, Reason::Change, &proton_name(&job.appid, installed)).map_err(|_| "games_backup_failed")?;
        }
        pictures::rescue(&job.appid, &prefix).map_err(|_| "games_pictures_failed")?;
    }
    if let Some(prefix) = vrchat_prefix(&job.appid) {
        if !pictures::linked(&prefix) {
            pictures::link(&prefix).map_err(|_| "games_vrc_link_failed")?;
        }
        if vrchat::cache_size(&prefix) <= vrchat::CACHE_DEFAULT {
            vrchat::set_cache_size(&prefix, wishes.cache).map_err(|_| "games_vrc_cache_failed")?;
        }
    }
    let from = proton_name(&job.appid, installed);
    if !optimize::apply(&job.appid, vendor, installed) {
        return Err("games_save_failed");
    }
    let change = || Change { appid: job.appid.clone(), name: job.name.clone(), from, to: proton_name(&job.appid, installed) };
    Ok((!plan.proton_set).then(change))
}

fn proton_name(appid: &str, installed: &[Proton]) -> String {
    match steam_config::proton(appid) {
        Some(id) => installed.iter().find(|proton| proton.id == id).map_or(id, |proton| proton.name.clone()),
        None => i18n::tr("games_proton_default"),
    }
}

fn finish(ui: &MainWindow, results: Vec<(String, Outcome)>, restarted: bool) {
    let logic = ui.global::<OptimizeAllLogic>();
    logic.set_busy(false);
    games_tab::check_states(ui);
    let good = results.iter().filter(|(_, result)| result.is_ok()).count();
    let mut lines = vec![i18n::tr(if good == 1 { "games_optimize_all_one" } else { "games_optimize_all_done" }).replace("{n}", &good.to_string())];
    lines.extend(results.iter().filter_map(|(name, result)| Some(format!("{name}: {}", i18n::tr(result.as_ref().err()?)))));
    if !restarted {
        lines.push(i18n::tr("games_steam_restart_failed"));
    }
    if lines.len() == 1 {
        logic.set_open(false);
        games_tab::set_status(ui, lines.remove(0), true);
    } else {
        show(ui);
        set_status(ui, &lines.join("\n"), false);
    }
    proton_changed::show(ui, results.into_iter().filter_map(|(_, result)| result.ok().flatten()).collect());
}

fn set_status(ui: &MainWindow, text: &str, good: bool) {
    let logic = ui.global::<OptimizeAllLogic>();
    logic.set_status(text.into());
    logic.set_status_ok(good);
}
