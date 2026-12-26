use crate::logic::config::settings;
use crate::logic::games::backup::{self, Backup, Reason};
use crate::logic::games::pictures;
use crate::logic::games::prefix::{self, Prefix};
use crate::logic::games::vrchat;
use crate::logic::mods::snapshot::{self, Snapshot};
use crate::logic::system::{i18n, shell};
use crate::logic::tools::steam;
use crate::widgets::game_settings::{self, Mood, set_status};
use crate::widgets::mod_setup;
use crate::{BackupRow, GameBackupLogic, GameSettingsLogic, MainWindow};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::path::PathBuf;

const SAVE_BEFORE_RESTORE: &str = "games_backup_before_restore";
const NONE: i32 = 0;
const CHANGE: i32 = 1;
const DELETE: i32 = 2;

type Outcome = Result<(), &'static str>;

struct Plan {
    files: usize,
    bytes: u64,
    pictures: usize,
}

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<GameBackupLogic>();
    logic.set_save_before_restore(settings::get(SAVE_BEFORE_RESTORE).as_deref() == Some("true"));
    logic.on_save_before_restore_changed(|on| settings::set(SAVE_BEFORE_RESTORE, &on.to_string()));

    logic.set_clean_old(backup::automatic(backup::CLEAN_OLD));
    logic.on_clean_old_changed(|on| settings::set(backup::CLEAN_OLD, &on.to_string()));

    logic.set_ask_gone(backup::automatic(backup::ASK_GONE));
    logic.on_ask_gone_changed(|on| settings::set(backup::ASK_GONE, &on.to_string()));

    logic.set_auto_optimize(backup::automatic(backup::AUTO_OPTIMIZE));
    logic.set_auto_proton(backup::automatic(backup::AUTO_PROTON));
    logic.set_auto_mods(backup::automatic(backup::AUTO_MODS));
    let weak = ui.as_weak();
    logic.on_auto_changed(move || {
        let Some(ui) = weak.upgrade() else { return; };
        let logic = ui.global::<GameBackupLogic>();
        for (key, on) in [(backup::AUTO_OPTIMIZE, logic.get_auto_optimize()), (backup::AUTO_PROTON, logic.get_auto_proton()), (backup::AUTO_MODS, logic.get_auto_mods())] {
            settings::set(key, &on.to_string());
        }
    });

    let weak = ui.as_weak();
    logic.on_create(move || {
        let Some(ui) = weak.upgrade() else { return; };
        create(&ui);
    });

    let weak = ui.as_weak();
    logic.on_ask_restore(move |id| {
        let Some(ui) = weak.upgrade() else { return; };
        ask_restore(&ui, id);
    });

    let weak = ui.as_weak();
    logic.on_restore(move |id| {
        let Some(ui) = weak.upgrade() else { return; };
        restore(&ui, id.into());
    });

    let weak = ui.as_weak();
    logic.on_remove(move |id| {
        let Some(ui) = weak.upgrade() else { return; };
        let removed = if native(&ui) { snapshot::delete(&appid(&ui), &id).is_ok() } else { backup::remove(&appid(&ui), &id).is_ok() };
        show_list(&ui);
        finish(&ui, if removed { Ok(()) } else { Err("games_backup_remove_failed") }, "games_backup_removed");
    });

    let weak = ui.as_weak();
    logic.on_open_folder(move |id| {
        let Some(ui) = weak.upgrade() else { return; };
        if appid(&ui) == vrchat::APPID {
            let logic = ui.global::<GameBackupLogic>();
            logic.set_has_pictures(pictures::target_dir().is_dir());
            logic.set_folder(id);
        } else if native(&ui) {
            open_folder(&ui, snapshot::folder(&appid(&ui), &id));
        } else {
            open_folder(&ui, backup::folder(&appid(&ui), &id));
        }
    });

    let weak = ui.as_weak();
    logic.on_folder_answer(move |images| {
        let Some(ui) = weak.upgrade() else { return; };
        let logic = ui.global::<GameBackupLogic>();
        let id = logic.get_folder();
        logic.set_folder("".into());
        open_folder(&ui, if images { Some(pictures::target_dir()) } else { backup::folder(&appid(&ui), &id) });
    });

    let weak = ui.as_weak();
    logic.on_ask_delete(move || {
        let Some(ui) = weak.upgrade() else { return; };
        if !blocked(&ui) {
            ask(&ui, DELETE);
        }
    });

    let weak = ui.as_weak();
    logic.on_answer(move |yes| {
        let Some(ui) = weak.upgrade() else { return; };
        let logic = ui.global::<GameBackupLogic>();
        let asked = logic.get_ask();
        logic.set_ask(NONE);
        if yes {
            run(&ui, asked);
        } else {
            set_status(&ui, "games_backup_cancelled", Mood::Info);
        }
    });
}

pub fn show(ui: &MainWindow) {
    let logic = ui.global::<GameBackupLogic>();
    logic.set_open(false);
    logic.set_settings_open(false);
    logic.set_start_first(false);
    logic.set_folder("".into());
    logic.set_ask(NONE);
    show_list(ui);
}

pub fn offer_change(ui: &MainWindow) {
    ask(ui, CHANGE);
}

pub fn blocked(ui: &MainWindow) -> bool {
    let running = prefix::game_running(&appid(ui));
    if running {
        set_status(ui, "games_still_running", Mood::Bad);
    }
    running
}

fn open_folder(ui: &MainWindow, dir: Option<PathBuf>) {
    if !dir.is_some_and(|dir| dir.is_dir() && shell::open_url(&dir.to_string_lossy())) {
        set_status(ui, "games_folder_failed", Mood::Bad);
    }
}

fn show_list(ui: &MainWindow) {
    let logic = ui.global::<GameBackupLogic>();
    let appid = appid(ui);
    if native(ui) {
        show_snapshots(ui, &appid);
        return;
    }
    let list = backup::list(&appid);
    logic.set_total(if list.is_empty() { "".into() } else { size(list.iter().map(|backup| backup.bytes).sum()).into() });
    logic.set_backups(ModelRc::new(VecModel::from(list.iter().map(row).collect::<Vec<_>>())));
    logic.set_confirm("".into());
    logic.set_has_prefix(Prefix::find(&appid).is_some());
}

fn show_snapshots(ui: &MainWindow, appid: &str) {
    let logic = ui.global::<GameBackupLogic>();
    let (list, before) = (snapshot::list(appid), snapshot::before(appid));
    let rows: Vec<BackupRow> = list.iter().map(|snapshot| snapshot_row(snapshot, before.as_ref() == Some(&snapshot.id))).collect();
    logic.set_total(if list.is_empty() { "".into() } else { size(list.iter().map(|snapshot| snapshot.bytes).sum()).into() });
    logic.set_backups(ModelRc::new(VecModel::from(rows)));
    logic.set_confirm("".into());
    logic.set_has_prefix(Prefix::find(appid).is_some());
}

fn snapshot_row(snapshot: &Snapshot, locked: bool) -> BackupRow {
    let info = format!("{} · {}", i18n::tr(mod_setup::reason_key(snapshot.reason)), amount(snapshot.files, snapshot.bytes));
    BackupRow { id: snapshot.id.as_str().into(), date: date(&snapshot.id).into(), info: info.into(), locked }
}

fn native(ui: &MainWindow) -> bool {
    ui.global::<GameSettingsLogic>().get_mod_native()
}

fn row(backup: &Backup) -> BackupRow {
    let info = format!("{} · {} · {}", amount(backup.files, backup.bytes), i18n::tr(reason_key(backup.reason)), backup.proton);
    BackupRow { id: backup.id.as_str().into(), date: date(&backup.id).into(), info: info.into(), locked: false }
}

pub fn reason_key(reason: Reason) -> &'static str {
    match reason {
        Reason::Manual => "games_backup_reason_manual",
        Reason::Change => "games_backup_reason_change",
        Reason::Delete => "games_backup_reason_delete",
        Reason::Restore => "games_backup_reason_restore",
    }
}

fn create(ui: &MainWindow) {
    if blocked(ui) {
        return;
    }
    let (appid, proton, native) = (appid(ui), proton(ui), native(ui));
    let job = move || {
        if native { snapshot::create(&appid, snapshot::Reason::Manual).map(|_| ()).map_err(mod_setup::backup_error) } else { save(&appid, Reason::Manual, &proton) }
    };
    work(ui, "games_backup_running", job, |ui, result| {
        show_list(ui);
        finish(ui, result, "games_backup_done");
    });
}

fn ask_restore(ui: &MainWindow, id: SharedString) {
    if blocked(ui) {
        return;
    }
    if native(ui) {
        ui.global::<GameSettingsLogic>().set_open(false);
        mod_setup::show_restore(ui, &appid(ui), &id);
        return;
    }
    let logic = ui.global::<GameBackupLogic>();
    if !Prefix::find(&appid(ui)).is_some_and(|prefix| prefix.ready()) {
        logic.set_start_first(true);
    } else if logic.get_save_before_restore() {
        restore(ui, id.into());
    } else {
        logic.set_confirm_restore(true);
        logic.set_confirm(id);
    }
}

fn restore(ui: &MainWindow, id: String) {
    if blocked(ui) {
        return;
    }
    let (appid, proton) = (appid(ui), proton(ui));
    let save_first = ui.global::<GameBackupLogic>().get_save_before_restore();
    let done = if save_first { "games_restore_done_saved" } else { "games_restore_done" };
    let job = move || {
        let prefix = Prefix::find(&appid).filter(Prefix::ready).ok_or("games_restore_no_prefix")?;
        if save_first && backup::estimate(&prefix).map_err(|_| "games_backup_failed")?.0 > 0 {
            backup::create(&appid, &prefix, Reason::Restore, &proton).map_err(|_| "games_backup_failed")?;
        }
        backup::restore(&appid, &id, &prefix).map_err(|_| "games_restore_failed")
    };
    work(ui, "games_restore_running", job, move |ui, result| {
        show_list(ui);
        finish(ui, result, done);
    });
}

fn ask(ui: &MainWindow, asked: i32) {
    let appid = appid(ui);
    let older = if asked == CHANGE { game_settings::older(ui) } else { None };
    let job = move || {
        let Some(prefix) = Prefix::find(&appid) else {
            return Ok(Plan { files: 0, bytes: 0, pictures: 0 });
        };
        let (files, bytes) = backup::estimate(&prefix)?;
        Ok(Plan { files, bytes, pictures: pictures::count(&appid, &prefix) })
    };
    work(ui, "games_backup_checking", job, move |ui, plan: std::io::Result<Plan>| {
        let Ok(plan) = plan else {
            set_status(ui, "games_backup_failed", Mood::Bad);
            return;
        };
        ui.global::<GameSettingsLogic>().set_status("".into());
        if asked == CHANGE && plan.files == 0 && plan.pictures == 0 && older.is_none() {
            game_settings::proceed(ui);
            return;
        }
        let logic = ui.global::<GameBackupLogic>();
        let pictures = i18n::tr(if asked == DELETE { "games_backup_pictures_delete" } else { "games_backup_pictures_info" })
        .replace("{n}", &plan.pictures.to_string())
        .replace("{dir}", &pictures::target_name());
        logic.set_files_info(if plan.files > 0 { amount(plan.files, plan.bytes).into() } else { "".into() });
        logic.set_pictures_info(if plan.pictures > 0 { pictures.into() } else { "".into() });
        logic.set_save_files(plan.files > 0);
        logic.set_save_pictures(plan.pictures > 0);
        let warning = older.map(|(now, wanted)| i18n::tr("games_older_text").replace("{now}", &now.to_string()).replace("{wanted}", &wanted.to_string()));
        logic.set_older_info(warning.unwrap_or_default().into());
        logic.set_recreate(false);
        logic.set_steam_running(steam::running());
        logic.set_ask(asked);
    });
}

fn run(ui: &MainWindow, asked: i32) {
    if blocked(ui) {
        return;
    }
    let logic = ui.global::<GameBackupLogic>();
    let (files, images) = (logic.get_save_files(), logic.get_save_pictures());
    let delete = asked == DELETE || (logic.get_older_info() != "" && logic.get_recreate());
    let (appid, proton) = (appid(ui), proton(ui));
    let job = move || {
        if files {
            save(&appid, if asked == DELETE { Reason::Delete } else { Reason::Change }, &proton)?;
        }
        let prefix = Prefix::find(&appid).ok_or("games_backup_failed")?;
        if images {
            pictures::rescue(&appid, &prefix).map_err(|_| "games_pictures_failed")?;
        }
        if delete {
            prefix.delete().map_err(|_| "games_prefix_failed")?;
        }
        Ok(())
    };
    work(ui, "games_backup_running", job, move |ui, result| {
        show_list(ui);
        if asked == CHANGE && result.is_ok() {
            game_settings::write(ui);
        } else {
            finish(ui, result, "games_prefix_deleted");
        }
    });
}

fn save(appid: &str, reason: Reason, proton: &str) -> Outcome {
    let prefix = Prefix::find(appid).ok_or("games_backup_nothing")?;
    if backup::estimate(&prefix).map_err(|_| "games_backup_failed")?.0 == 0 {
        return Err("games_backup_nothing");
    }
    backup::create(appid, &prefix, reason, proton).map_err(|_| "games_backup_failed")
}

fn work<T: Send + 'static>(ui: &MainWindow, status: &str, job: impl FnOnce() -> T + Send + 'static, done: impl FnOnce(&MainWindow, T) + Send + 'static) {
    ui.global::<GameSettingsLogic>().set_busy(true);
    set_status(ui, status, Mood::Info);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let result = job();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            ui.global::<GameSettingsLogic>().set_busy(false);
            done(&ui, result);
        });
    });
}

fn finish(ui: &MainWindow, result: Outcome, done: &str) {
    match result {
        Ok(()) => set_status(ui, done, Mood::Good),
        Err(key) => set_status(ui, key, Mood::Bad),
    }
}

fn appid(ui: &MainWindow) -> String {
    ui.global::<GameSettingsLogic>().get_appid().into()
}

fn proton(ui: &MainWindow) -> String {
    let logic = ui.global::<GameSettingsLogic>();
    logic.get_protons().row_data(logic.get_proton_active() as usize).map(|row| row.name.into()).unwrap_or_default()
}

pub fn amount(files: usize, bytes: u64) -> String {
    let key = if files == 1 { "games_backup_file" } else { "games_backup_files" };
    format!("{}, {}", i18n::tr(key).replace("{n}", &files.to_string()), size(bytes))
}

pub fn size(bytes: u64) -> String {
    match bytes {
        0..1_000_000 => format!("{} KB", bytes.div_ceil(1000)),
        1_000_000..1_000_000_000 => format!("{} MB", bytes / 1_000_000),
        _ => format!("{}.{} GB", bytes / 1_000_000_000, bytes % 1_000_000_000 / 100_000_000),
    }
}

pub fn date(id: &str) -> String {
    let parts: Vec<&str> = id.split(['-', '_']).collect();
    let [year, month, day, hour, minute, ..] = parts[..] else {
        return id.into();
    };
    match i18n::current() {
        "de" => format!("{day}.{month}.{year}, {hour}:{minute}"),
        "fr" => format!("{day}/{month}/{year}, {hour}:{minute}"),
        _ => format!("{year}-{month}-{day}, {hour}:{minute}"),
    }
}
