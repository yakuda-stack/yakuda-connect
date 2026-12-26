use crate::logic::games::backup::{self, Reason};
use crate::logic::games::prefix::Prefix;
use crate::logic::games::recommended;
use crate::logic::games::{pictures, proton, steam_config, vrchat};
use crate::logic::system::i18n;
use crate::tabs::games_tab;
use crate::widgets::game_backup::date;
use crate::{ChangedGame, GameBackupLogic, GameSettingsLogic, MainWindow, OptimizeAllLogic, ProtonChangedLogic, ProtonLogic};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::collections::HashMap;

const GAMES_TAB: i32 = 4;
const OWN: &str = " (Yakuda Connect)";

pub struct Change {
    pub appid: String,
    pub name: String,
    pub from: String,
    pub to: String,
}

pub fn setup(ui: &MainWindow) {
    let weak = ui.as_weak();
    ui.global::<ProtonChangedLogic>().on_show_backups(move |appid, name| {
        let Some(ui) = weak.upgrade() else { return; };
        ui.global::<ProtonChangedLogic>().set_open(false);
        ui.global::<OptimizeAllLogic>().set_open(false);
        ui.global::<ProtonLogic>().set_open(false);
        ui.set_active_tab(GAMES_TAB);
        ui.global::<GameSettingsLogic>().invoke_show_game(appid, name);
        ui.global::<GameBackupLogic>().set_open(true);
    });
}

pub fn show(ui: &MainWindow, changes: Vec<Change>) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let rows: Vec<ChangedGame> = changes.iter().filter_map(row).collect();
        let pictures = changes.iter().any(|change| change.appid == vrchat::APPID && pictures_safe());
        if rows.is_empty() {
            return;
        }
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<ProtonChangedLogic>();
            let text = i18n::tr("proton_changed_pictures").replace("{dir}", &pictures::target_name());
            logic.set_pictures(if pictures { text.into() } else { "".into() });
            logic.set_games(ModelRc::new(VecModel::from(rows)));
            logic.set_open(true);
        });
    });
}

fn row(change: &Change) -> Option<ChangedGame> {
    Prefix::find(&change.appid)?;
    let newest = backup::list(&change.appid).into_iter().next();
    let info = match &newest {
        Some(backup) => i18n::tr("proton_changed_backup").replace("{date}", &date(&backup.id)),
        None => i18n::tr("proton_changed_no_backup"),
    };
    Some(ChangedGame {
        appid: change.appid.as_str().into(),
        name: change.name.as_str().into(),
        change: format!("{} → {}", change.from, change.to).replace(OWN, "").into(),
        info: info.into(),
        saved: newest.is_some(),
    })
}

fn pictures_safe() -> bool {
    Prefix::find(vrchat::APPID).is_some_and(|prefix| pictures::linked(&prefix) || (pictures::target_dir().is_dir() && pictures::count(vrchat::APPID, &prefix) == 0))
}

pub fn majors(keys: &[SharedString]) -> HashMap<String, u32> {
    let ids: Vec<String> = recommended::builds().into_iter().filter(|build| keys.iter().any(|key| key == build.key.as_str())).map(|build| build.id()).collect();
    proton::installed().into_iter().filter(|proton| ids.contains(&proton.id)).map(|proton| (proton.id, proton.major)).collect()
}

pub fn after_update(ui: &MainWindow, before: HashMap<String, u32>) {
    let games = games_tab::all_games();
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let installed = proton::installed();
        let mut changes = Vec::new();
        for (appid, name) in games {
            let Some(id) = steam_config::proton(&appid) else { continue; };
            let Some(proton) = installed.iter().find(|proton| proton.id == id) else { continue; };
            let Some(prefix) = Prefix::find(&appid) else { continue; };
            let old = before.get(&id).copied().unwrap_or(0);
            if !is_jump(old, proton.major, prefix.major()) {
                continue;
            }
            let from = format!("Proton {old}");
            if backup::automatic(backup::AUTO_PROTON) && backup::estimate(&prefix).is_ok_and(|(files, _)| files > 0) {
                let _ = backup::create(&appid, &prefix, Reason::Change, &from);
            }
            changes.push(Change { appid, name, from, to: format!("Proton {} ({})", proton.major, proton.name) });
        }
        let _ = weak.upgrade_in_event_loop(move |ui| show(&ui, changes));
    });
}

fn is_jump(before: u32, now: u32, prefix: u32) -> bool {
    before > 0 && now > before && prefix > 0 && prefix < now
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_big_jumps_count() {
        assert!(is_jump(10, 11, 10));
        assert!(!is_jump(11, 11, 11));
        assert!(!is_jump(0, 11, 10));
        assert!(!is_jump(10, 11, 11));
        assert!(!is_jump(10, 11, 0));
    }
}
