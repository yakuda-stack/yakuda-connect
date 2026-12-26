use crate::logic::mods::own_links::{self, Draft};
use crate::logic::profiles::lock;
use crate::logic::system::i18n;
use crate::logic::tools::steam;
use crate::tabs::games_tab;
use crate::widgets::{mods, submit};
use crate::{AddModLogic, MainWindow};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;

thread_local! {
    static GAMES: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
}

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<AddModLogic>();

    let weak = ui.as_weak();
    logic.on_show(move || {
        let Some(ui) = weak.upgrade() else { return; };
        show(&ui);
    });

    let weak = ui.as_weak();
    logic.on_link_edited(move || {
        let Some(ui) = weak.upgrade() else { return; };
        let logic = ui.global::<AddModLogic>();
        logic.set_link_ok(own_links::is_link(&logic.get_link()));
    });

    let weak = ui.as_weak();
    logic.on_add(move |submit_too| {
        let Some(ui) = weak.upgrade() else { return; };
        add(&ui, submit_too);
    });
}

fn show(ui: &MainWindow) {
    submit::reset(ui);
    let logic = ui.global::<AddModLogic>();
    logic.set_name(Default::default());
    logic.set_link(Default::default());
    logic.set_link_ok(false);
    logic.set_info(Default::default());
    logic.set_options(Default::default());
    let games = steam::installed_games();
    let names: Vec<SharedString> = games.iter().map(|(_, name)| name.as_str().into()).collect();
    if games.is_empty() {
        submit::problem(ui, i18n::tr("own_mod_no_games"));
    }
    logic.set_games(ModelRc::new(VecModel::from(names)));
    logic.set_game(0);
    GAMES.set(games);
    logic.set_open(true);
}

fn add(ui: &MainWindow, submit_too: bool) {
    if lock::active() {
        return;
    }
    let logic = ui.global::<AddModLogic>();
    let Some((appid, game)) = GAMES.with_borrow(|games| games.get(logic.get_game() as usize).cloned()) else { return; };
    let entry = own_links::entry(&Draft {
        appid: &appid,
        game: &game,
        flat: !games_tab::has(&appid),
        name: &logic.get_name(),
        link: &logic.get_link(),
        info: &logic.get_info(),
        options: &logic.get_options(),
    });
    if let Err(err) = own_links::add(&entry) {
        submit::problem(ui, err);
        return;
    }
    mods::refresh(ui);
    let added = i18n::tr("own_tool_added").replace("{name}", &logic.get_name());
    if submit_too {
        submit::send(ui, added, own_links::submission(&entry));
    } else {
        submit::finish(ui, added);
    }
}
