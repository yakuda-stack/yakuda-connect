use crate::logic::games::all_backups::{self, Entry, Group};
use crate::logic::profiles::lock;
use crate::logic::system::i18n;
use crate::widgets::all_backups::summary;
use crate::widgets::game_backup::date;
use crate::{GoneGame, GoneGamesLogic, MainWindow};
use slint::{ComponentHandle, Model, ModelRc, VecModel, Weak};

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<GoneGamesLogic>();

    let weak = ui.as_weak();
    logic.on_remove(move |appid| {
        let Some(ui) = weak.upgrade() else { return; };
        remove(&ui, appid.into());
    });

    let weak = ui.as_weak();
    logic.on_keep(move |appid| {
        let Some(ui) = weak.upgrade() else { return; };
        close_row(&ui, &appid);
    });

    let weak = ui.as_weak();
    logic.on_stop_asking(move |appid| {
        let Some(ui) = weak.upgrade() else { return; };
        if let Some(game) = ui.global::<GoneGamesLogic>().get_games().iter().find(|game| game.appid == appid) {
            all_backups::stop_asking(&appid, &game.newest);
        }
        close_row(&ui, &appid);
    });
}

pub fn check(weak: &Weak<MainWindow>) {
    let rows: Vec<GoneGame> = all_backups::gone().iter().map(row).collect();
    if rows.is_empty() || lock::active() {
        return;
    }
    let _ = weak.upgrade_in_event_loop(move |ui| {
        let logic = ui.global::<GoneGamesLogic>();
        logic.set_games(ModelRc::new(VecModel::from(rows)));
        logic.set_open(true);
    });
}

fn row(group: &Group) -> GoneGame {
    let bytes = group.entries.iter().map(Entry::bytes).sum();
    let newest = i18n::tr("gone_newest").replace("{date}", &date(group.newest()));
    GoneGame {
        appid: group.appid.as_str().into(),
        name: group.name.clone().unwrap_or_else(|| i18n::tr("all_backups_unknown").replace("{id}", &group.appid)).into(),
        info: format!("{} · {newest}", summary(group.entries.len(), bytes)).into(),
        newest: group.newest().into(),
    }
}

fn remove(ui: &MainWindow, appid: String) {
    let logic = ui.global::<GoneGamesLogic>();
    logic.set_busy(true);
    logic.set_failed(false);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let (_, complete) = all_backups::remove(&appid, None);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<GoneGamesLogic>();
            logic.set_busy(false);
            logic.set_failed(!complete);
            if complete {
                close_row(&ui, &appid);
            }
        });
    });
}

fn close_row(ui: &MainWindow, appid: &str) {
    let logic = ui.global::<GoneGamesLogic>();
    let rows: Vec<GoneGame> = logic.get_games().iter().filter(|game| game.appid != appid).collect();
    logic.set_open(logic.get_open() && !rows.is_empty());
    logic.set_games(ModelRc::new(VecModel::from(rows)));
}
