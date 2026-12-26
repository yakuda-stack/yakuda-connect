use crate::logic::games::my_games::{self, Entry};
use crate::logic::games::scan::{self, Game};
use crate::logic::games::{launch_options, proton, recommended, shortcuts, steam_config};
use crate::logic::system::i18n;
use crate::logic::tools::steam;
use crate::tabs::games_tab;
use crate::widgets::game_settings;
use crate::{AddGameLogic, AddRow, GameSettingsLogic, MainWindow};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::path::PathBuf;

thread_local! {
    static CANDIDATES: RefCell<Vec<Game>> = const { RefCell::new(Vec::new()) };
}

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<AddGameLogic>();

    let weak = ui.as_weak();
    logic.on_show(move || {
        let Some(ui) = weak.upgrade() else { return; };
        show(&ui);
    });

    let weak = ui.as_weak();
    logic.on_filter_changed(move || {
        let Some(ui) = weak.upgrade() else { return; };
        show_rows(&ui);
    });

    let weak = ui.as_weak();
    logic.on_add_from_steam(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        add_from_steam(&ui, index as usize);
    });

    let weak = ui.as_weak();
    logic.on_pick_exe(move || {
        let Some(ui) = weak.upgrade() else { return; };
        pick(&ui, &[], |logic, path| {
            if logic.get_name().is_empty() {
                logic.set_name(path.file_stem().unwrap_or_default().to_string_lossy().as_ref().into());
            }
            logic.set_exe(path.to_string_lossy().as_ref().into());
        });
    });

    let weak = ui.as_weak();
    logic.on_pick_cover(move || {
        let Some(ui) = weak.upgrade() else { return; };
        pick(&ui, &my_games::COVER_TYPES, |logic, path| logic.set_cover(path.to_string_lossy().as_ref().into()));
    });

    let weak = ui.as_weak();
    logic.on_add_own(move || {
        let Some(ui) = weak.upgrade() else { return; };
        add_own(&ui);
    });

    let weak = ui.as_weak();
    logic.on_register(move || {
        let Some(ui) = weak.upgrade() else { return; };
        if entry(&ui).is_none() {
            return;
        }
        if steam::running() {
            ui.global::<AddGameLogic>().set_ask_steam(true);
        } else {
            register(&ui);
        }
    });

    let weak = ui.as_weak();
    logic.on_steam_answer(move |close| {
        let Some(ui) = weak.upgrade() else { return; };
        ui.global::<AddGameLogic>().set_ask_steam(false);
        if close {
            close_steam(&ui);
        } else {
            set_status(&ui, "games_steam_kept", false);
        }
    });

    let weak = ui.as_weak();
    logic.on_show_own(move |id| {
        let Some(ui) = weak.upgrade() else { return; };
        show_own(&ui, &id);
    });

    let weak = ui.as_weak();
    logic.on_hide(move |id, away| {
        let Some(ui) = weak.upgrade() else { return; };
        hide(&ui, &id, away);
    });

    let weak = ui.as_weak();
    logic.on_remove(move |id| {
        let Some(ui) = weak.upgrade() else { return; };
        remove(&ui, &id);
    });
}

fn hide(ui: &MainWindow, id: &str, hide: bool) {
    if !games_tab::hide(ui, id, hide) {
        games_tab::set_status(ui, i18n::tr("games_add_not_saved"), false);
    } else if hide {
        ui.global::<GameSettingsLogic>().set_open(false);
        games_tab::set_status(ui, i18n::tr("games_hidden_done"), true);
    } else {
        games_tab::set_status(ui, String::new(), true);
    }
    let logic = ui.global::<AddGameLogic>();
    if logic.get_hidden().row_count() == 0 {
        logic.set_hidden_open(false);
    }
}

fn show(ui: &MainWindow) {
    let logic = ui.global::<AddGameLogic>();
    for clear in [AddGameLogic::set_search, AddGameLogic::set_status, AddGameLogic::set_name, AddGameLogic::set_exe, AddGameLogic::set_options, AddGameLogic::set_cover] {
        clear(&logic, "".into());
    }
    logic.set_tab(0);
    logic.set_loading(true);
    logic.set_rows(ModelRc::default());
    logic.set_open(true);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let candidates = scan::candidates();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            CANDIDATES.set(candidates.into_iter().filter(|game| !games_tab::has(&game.appid)).collect());
            ui.global::<AddGameLogic>().set_loading(false);
            show_rows(&ui);
        });
    });
}

fn show_rows(ui: &MainWindow) {
    let logic = ui.global::<AddGameLogic>();
    let search = logic.get_search().trim().to_lowercase();
    let rows: Vec<AddRow> = CANDIDATES.with_borrow(|games| {
        games
        .iter()
        .filter(|game| game.name.to_lowercase().contains(&search))
        .map(|game| AddRow {
            appid: game.appid.as_str().into(),
            name: game.name.as_str().into(),
            shortcut: shortcuts::is_shortcut(&game.appid),
            added: games_tab::has(&game.appid),
        })
        .collect()
    });
    logic.set_rows(ModelRc::new(VecModel::from(rows)));
}

fn add_from_steam(ui: &MainWindow, index: usize) {
    let rows = ui.global::<AddGameLogic>().get_rows();
    let Some(mut row) = rows.row_data(index) else { return; };
    let game = Game { appid: row.appid.to_string(), name: row.name.to_string() };
    if !my_games::add_from_steam(&game.appid) {
        set_status(ui, "games_add_not_saved", false);
        return;
    }
    scan::remember(&game);
    games_tab::add(ui, game);
    row.added = true;
    rows.set_row_data(index, row);
    set_status(ui, "", true);
}

fn pick(ui: &MainWindow, types: &'static [&'static str], done: fn(&AddGameLogic, PathBuf)) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let mut dialog = rfd::FileDialog::new();
        if !types.is_empty() {
            dialog = dialog.add_filter(i18n::tr("games_add_cover_types"), types);
        }
        let Some(path) = dialog.pick_file() else { return; };
        let _ = weak.upgrade_in_event_loop(move |ui| done(&ui.global::<AddGameLogic>(), path));
    });
}

fn entry(ui: &MainWindow) -> Option<Entry> {
    let logic = ui.global::<AddGameLogic>();
    Entry::check(&logic.get_name(), &logic.get_exe(), &logic.get_options(), &logic.get_cover()).map_err(|err| set_status(ui, err, false)).ok()
}

fn add_own(ui: &MainWindow) {
    let Some(entry) = entry(ui) else { return; };
    if entry.is_windows() {
        set_status(ui, "games_add_needs_steam", false);
    } else if !entry.is_runnable() {
        set_status(ui, "games_add_not_runnable", false);
    } else if let Ok(game) = my_games::add_own(&entry) {
        done(ui, game, "games_add_done", "");
    } else {
        set_status(ui, "games_add_not_saved", false);
    }
}

fn done(ui: &MainWindow, game: Game, key: &str, extra: &str) {
    let text = i18n::tr(key).replace("{name}", &game.name);
    games_tab::add(ui, game);
    games_tab::set_status(ui, format!("{text} {extra}").trim_end().into(), true);
    ui.global::<AddGameLogic>().set_open(false);
}

fn close_steam(ui: &MainWindow) {
    set_status(ui, "games_steam_closing", true);
    ui.global::<AddGameLogic>().set_busy(true);
    game_settings::when_steam_closed(ui, |ui, closed| {
        ui.global::<AddGameLogic>().set_busy(false);
        if closed {
            register(ui);
            let _ = steam::start();
        } else {
            set_status(ui, "games_steam_not_closed", false);
        }
    });
}

fn register(ui: &MainWindow) {
    let Some(entry) = entry(ui) else { return; };
    let Ok(added) = shortcuts::add(&entry.name, &entry.exe, &start_options(&entry)) else {
        set_status(ui, "games_add_steam_failed", false);
        return;
    };
    let cover = entry.cover.as_deref().is_none_or(|cover| shortcuts::set_cover(&added.appid, cover).is_ok());
    let proton = if entry.is_windows() { choose_proton(&added.appid) } else { String::new() };
    let game = Game { appid: added.appid.clone(), name: entry.name };
    if !my_games::add_from_steam(&added.appid) {
        set_status(ui, "games_add_not_saved", false);
        return;
    }
    scan::remember(&game);
    let mut extra = proton;
    if !cover {
        extra = format!("{extra} {}", i18n::tr("games_add_cover_failed"));
    }
    done(ui, game, if added.existed { "games_add_steam_known" } else { "games_add_steam_done" }, extra.trim());
}

fn start_options(entry: &Entry) -> String {
    let mut choices = if entry.is_windows() { launch_options::choices("", "") } else { Vec::new() };
    let custom = launch_options::parse(&entry.options, &mut choices);
    for choice in &mut choices {
        choice.on |= choice.recommended;
    }
    launch_options::compose(&choices, &custom)
}

fn choose_proton(appid: &str) -> String {
    if steam_config::proton(appid).is_some() {
        return String::new();
    }
    let installed = proton::installed();
    recommended::picks(appid)
    .iter()
    .find_map(|pick| Some((pick.build.name.as_str(), pick.build.find(&installed)?)))
    .filter(|(_, proton)| steam_config::set_proton(appid, Some(&proton.id)))
    .map_or_else(|| i18n::tr("games_add_choose_proton"), |(name, _)| i18n::tr("games_add_with_proton").replace("{name}", name))
}

fn show_own(ui: &MainWindow, id: &str) {
    let Some(game) = my_games::own().into_iter().find(|game| game.id == id) else { return; };
    let logic = ui.global::<AddGameLogic>();
    logic.set_own_id(id.into());
    logic.set_own_name(game.name.into());
    logic.set_own_path(game.exe.to_string_lossy().as_ref().into());
    logic.set_own_options(game.options.into());
}

fn remove(ui: &MainWindow, id: &SharedString) {
    if games_tab::scanning() {
        games_tab::set_status(ui, i18n::tr("games_remove_wait"), false);
    } else if my_games::remove(id) {
        scan::forget(id);
        games_tab::remove(ui, id);
        games_tab::set_status(ui, i18n::tr("games_removed"), true);
    } else {
        games_tab::set_status(ui, i18n::tr("games_add_not_saved"), false);
    }
    ui.global::<AddGameLogic>().set_own_id("".into());
    ui.global::<GameSettingsLogic>().set_open(false);
}

fn set_status(ui: &MainWindow, key: &str, good: bool) {
    let logic = ui.global::<AddGameLogic>();
    logic.set_status(if key.is_empty() { SharedString::default() } else { i18n::tr(key).into() });
    logic.set_status_ok(good);
}
