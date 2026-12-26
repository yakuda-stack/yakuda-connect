use crate::logic::games::all_backups::{self, Entry, Group};
use crate::logic::games::backup;
use crate::logic::system::{i18n, shell};
use crate::logic::tools::steam;
use crate::widgets::game_backup::{self, date, size};
use crate::widgets::game_settings::Mood;
use crate::widgets::{gone_games, mod_setup};
use crate::{AllBackupsLogic, BackupGroup, BackupItem, GameSettingsLogic, MainWindow, ModSetupLogic, ModsLogic};
use slint::{ComponentHandle, Model, ModelRc, VecModel};

const GAME: &str = "game";
const MOD: &str = "mod";

pub fn setup(ui: &MainWindow) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        if backup::automatic(backup::CLEAN_OLD) {
            all_backups::remove_old();
        }
        if backup::automatic(backup::ASK_GONE) {
            gone_games::check(&weak);
        }
    });
    gone_games::setup(ui);

    let logic = ui.global::<AllBackupsLogic>();

    let weak = ui.as_weak();
    logic.on_show(move || {
        let Some(ui) = weak.upgrade() else { return; };
        let logic = ui.global::<AllBackupsLogic>();
        logic.set_groups(ModelRc::default());
        logic.set_total("".into());
        logic.set_drive("".into());
        logic.set_status("".into());
        logic.set_loaded(false);
        logic.set_open(true);
        refresh(&ui);
    });

    let weak = ui.as_weak();
    logic.on_toggle(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        let groups = ui.global::<AllBackupsLogic>().get_groups();
        if let Some(mut group) = groups.row_data(index as usize) {
            group.open = !group.open;
            groups.set_row_data(index as usize, group);
        }
    });

    let weak = ui.as_weak();
    logic.on_remove(move |appid, kind, id| {
        let Some(ui) = weak.upgrade() else { return; };
        remove(&ui, appid.into(), kind.into(), id.into());
    });

    let weak = ui.as_weak();
    logic.on_open_folder(move |appid, kind, id| {
        let Some(ui) = weak.upgrade() else { return; };
        let opened = all_backups::folder(&appid, kind == MOD, &id).is_some_and(|dir| shell::open_url(&dir.to_string_lossy()));
        if !opened {
            set_status(&ui, i18n::tr("games_folder_failed"), Mood::Bad);
        }
    });
}

fn refresh(ui: &MainWindow) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let (groups, drive) = (all_backups::all(), steam::missing_library());
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<AllBackupsLogic>();
            let open: Vec<String> = logic.get_groups().iter().filter(|group| group.open).map(|group| group.appid.into()).collect();
            let entries = || groups.iter().flat_map(|group| &group.entries);
            let total = if groups.is_empty() { String::new() } else { summary(entries().count(), entries().map(Entry::bytes).sum()) };
            let gone = groups.iter().any(|group| !group.installed);
            let rows: Vec<BackupGroup> = groups.iter().map(|group| row(group, open.contains(&group.appid))).collect();
            logic.set_total(total.into());
            logic.set_drive(drive.filter(|_| gone).map(|dir| i18n::tr("all_backups_drive").replace("{dir}", &dir)).unwrap_or_default().into());
            logic.set_groups(ModelRc::new(VecModel::from(rows)));
            logic.set_loaded(true);
            logic.set_busy(false);
        });
    });
}

fn row(group: &Group, open: bool) -> BackupGroup {
    let free = group.entries.iter().filter(|entry| !entry.locked()).count();
    BackupGroup {
        appid: group.appid.as_str().into(),
        name: group.name.clone().unwrap_or_else(|| i18n::tr("all_backups_unknown").replace("{id}", &group.appid)).into(),
        info: summary(group.entries.len(), group.entries.iter().map(Entry::bytes).sum()).into(),
        question: counted("all_backups_ask", free).into(),
        installed: group.installed,
        has_game: group.entries.iter().any(|entry| !entry.is_mod()),
        has_mod: group.entries.iter().any(Entry::is_mod),
        removable: free > 0,
        open,
        items: ModelRc::new(VecModel::from(group.entries.iter().map(item).collect::<Vec<_>>())),
    }
}

fn item(entry: &Entry) -> BackupItem {
    let reason = i18n::tr(match entry {
        Entry::Game(backup) => game_backup::reason_key(backup.reason),
        Entry::Mod { snapshot, .. } => mod_setup::reason_key(snapshot.reason),
    });
    let (when, size) = (date(entry.id()), size(entry.bytes()));
    let kind = i18n::tr(if entry.is_mod() { "all_backups_mod" } else { "all_backups_game" });
    let (title, info) = if entry.locked() {
        (reason, format!("{when} · {size} · {}", i18n::tr("all_backups_needed")))
    } else {
        (when, format!("{kind} · {reason} · {size}"))
    };
    BackupItem { kind: if entry.is_mod() { MOD } else { GAME }.into(), id: entry.id().into(), title: title.into(), info: info.into(), locked: entry.locked() }
}

fn remove(ui: &MainWindow, appid: String, kind: String, id: String) {
    let logic = ui.global::<AllBackupsLogic>();
    if ui.global::<GameSettingsLogic>().get_busy() || ui.global::<ModSetupLogic>().get_busy() || ui.global::<ModsLogic>().get_busy() {
        set_status(ui, i18n::tr("games_backup_running"), Mood::Info);
        return;
    }
    logic.set_busy(true);
    logic.set_status("".into());
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let (count, complete) = all_backups::remove(&appid, (!id.is_empty()).then_some((kind == MOD, id.as_str())));
        let _ = weak.upgrade_in_event_loop(move |ui| {
            if complete {
                set_status(&ui, i18n::tr("all_backups_done").replace("{n}", &count.to_string()), Mood::Good);
            } else {
                set_status(&ui, i18n::tr("games_backup_remove_failed"), Mood::Bad);
            }
            refresh(&ui);
        });
    });
}

pub fn summary(count: usize, bytes: u64) -> String {
    format!("{} · {}", counted("all_backups", count), size(bytes))
}

fn counted(key: &str, count: usize) -> String {
    i18n::tr(&format!("{key}_{}", if count == 1 { "one" } else { "many" })).replace("{n}", &count.to_string())
}

fn set_status(ui: &MainWindow, text: String, mood: Mood) {
    let logic = ui.global::<AllBackupsLogic>();
    logic.set_mood(mood as i32);
    logic.set_status(text.into());
}
