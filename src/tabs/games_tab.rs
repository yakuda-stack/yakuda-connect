use crate::logic::config::settings;
use crate::logic::games::{covers, games_list, my_games, optimize, proton};
use crate::logic::games::scan::{self, Game};
use crate::logic::mods::list;
use crate::logic::system::{gpu, i18n};
use crate::logic::tools::steam;
use crate::tabs::streaming_tab::GPU_KEY;
use crate::widgets::{add_game, addons, all_backups, game_settings, mods, vr_check};
use crate::{AddGameLogic, AddRow, GameSettingsLogic, GameRow, GamesLogic, MainWindow};
use slint::{ComponentHandle, Image, Model, ModelRc, VecModel, Weak};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

const NO_STATE: i32 = 0;
const DONE: i32 = 1;
const TODO: i32 = 2;
const ALL: i32 = 0;
const FAVORITES: i32 = 1;
const VR: i32 = 2;

static SCANNING: AtomicBool = AtomicBool::new(false);
static TRIED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

thread_local! {
    static GAMES: RefCell<Vec<Game>> = const { RefCell::new(Vec::new()) };
    static COVERS: RefCell<HashMap<String, Image>> = RefCell::new(HashMap::new());
    static MODDED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static STATES: RefCell<HashMap<String, i32>> = RefCell::new(HashMap::new());
}

pub fn setup(ui: &MainWindow) {
    GAMES.set(with_own(scan::saved()));
    game_settings::setup(ui);
    add_game::setup(ui);
    mods::setup(ui);
    all_backups::setup(ui);
    addons::setup(ui);
    vr_check::setup(ui);

    let weak = ui.as_weak();
    ui.global::<GamesLogic>().on_show_games(move || {
        let Some(ui) = weak.upgrade() else { return; };
        ui.global::<GamesLogic>().set_status("".into());
        show_games(&ui);
        if ui.global::<GamesLogic>().get_scanned() {
            check_states(&ui);
        } else {
            scan_games(&ui);
        }
    });

    let weak = ui.as_weak();
    ui.global::<GamesLogic>().on_scan_games(move || {
        let Some(ui) = weak.upgrade() else { return; };
        scan_games(&ui);
    });

    let weak = ui.as_weak();
    ui.global::<GamesLogic>().on_filter_changed(move || {
        let Some(ui) = weak.upgrade() else { return; };
        show_games(&ui);
    });

    let weak = ui.as_weak();
    ui.global::<GamesLogic>().on_start_game(move |appid| {
        let Some(ui) = weak.upgrade() else { return; };
        let name = GAMES.with_borrow(|games| games.iter().find(|game| game.appid == appid.as_str()).map(|game| game.name.clone())).unwrap_or_default();
        vr_check::before_start(&ui, &appid.clone(), &name, move |ui| start_game(ui, &appid));
    });

    let weak = ui.as_weak();
    ui.global::<GamesLogic>().on_toggle_favorite(move |appid| {
        let Some(ui) = weak.upgrade() else { return; };
        if my_games::toggle_favorite(&appid) {
            show_games(&ui);
        } else {
            set_status(&ui, i18n::tr("games_add_not_saved"), false);
        }
    });
}

pub fn has(appid: &str) -> bool {
    GAMES.with_borrow(|games| games.iter().any(|game| game.appid == appid))
}

pub fn modded(appid: &str) -> bool {
    MODDED.with_borrow(|modded| modded.contains(appid))
}

pub fn scanning() -> bool {
    SCANNING.load(Ordering::SeqCst)
}

pub fn add(ui: &MainWindow, game: Game) {
    let appid = game.appid.clone();
    if !has(&appid) {
        GAMES.with_borrow_mut(|games| {
            games.push(game);
            sort(games);
        });
    }
    show_games(ui);
    check_states(ui);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        if !load_cover(&weak, appid.clone()) {
            fetch_cover(&weak, appid);
        }
    });
}

pub fn hide(ui: &MainWindow, appid: &str, hide: bool) -> bool {
    let saved = my_games::set_hidden(appid, hide);
    show_games(ui);
    saved
}

pub fn remove(ui: &MainWindow, appid: &str) {
    GAMES.with_borrow_mut(|games| games.retain(|game| game.appid != appid));
    COVERS.with_borrow_mut(|covers| covers.remove(appid));
    show_games(ui);
}

fn with_own(mut games: Vec<Game>) -> Vec<Game> {
    games.extend(my_games::own().into_iter().map(|game| Game { appid: game.id, name: game.name }));
    sort(&mut games);
    games
}

fn sort(games: &mut [Game]) {
    games.sort_by_key(|game| game.name.to_lowercase());
}

pub fn check_states(ui: &MainWindow) {
    let games: Vec<String> = GAMES.with_borrow(|games| games.iter().map(|game| game.appid.clone()).collect());
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let vendor = gpu::vendor(&settings::get(GPU_KEY).unwrap_or_default());
        let installed = proton::installed();
        let state = |appid: &str| optimize::plan(appid, &vendor, &installed).map_or(NO_STATE, |plan| if plan.done() { DONE } else { TODO });
        let modded: HashSet<String> = games.iter().filter(|appid| list::ready(appid)).cloned().collect();
        let states = games.into_iter().map(|appid| (appid.clone(), state(&appid))).collect();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            STATES.set(states);
            if MODDED.with_borrow(|known| *known != modded) {
                MODDED.set(modded);
                show_games(&ui);
                return;
            }
            show_open(&ui);
            let logic = ui.global::<GamesLogic>();
            for rows in [logic.get_favorites(), logic.get_games()] {
                for (index, mut row) in rows.iter().enumerate() {
                    row.state = state_of(&row.appid);
                    rows.set_row_data(index, row);
                }
            }
        });
    });
}

pub fn all_games() -> Vec<(String, String)> {
    GAMES.with_borrow(|games| games.iter().map(|game| (game.appid.clone(), game.name.clone())).collect())
}

pub fn open_games() -> Vec<(String, String)> {
    let hidden = my_games::hidden();
    GAMES.with_borrow(|games| games.iter().filter(|game| state_of(&game.appid) == TODO && !hidden.contains(&game.appid)).map(|game| (game.appid.clone(), game.name.clone())).collect())
}

fn show_open(ui: &MainWindow) {
    ui.global::<GamesLogic>().set_open_count(open_games().len() as i32);
    let settings = ui.global::<GameSettingsLogic>();
    settings.set_optimizable(state_of(&settings.get_appid()) == TODO);
}

fn state_of(appid: &str) -> i32 {
    STATES.with_borrow(|states| states.get(appid).copied().unwrap_or(NO_STATE))
}

pub fn lists_changed(ui: &MainWindow) {
    show_games(ui);
    check_states(ui);
    mods::refresh(ui);
}

pub fn refresh(ui: &MainWindow) {
    if ui.global::<GamesLogic>().get_scanned() {
        scan_games(ui);
    }
}

fn show_games(ui: &MainWindow) {
    let logic = ui.global::<GamesLogic>();
    let search = logic.get_search().trim().to_lowercase();
    let favorites = my_games::favorites();
    let hidden = my_games::hidden();
    let filter = logic.get_filter();
    let (counts, favorites, rows) = GAMES.with_borrow(|games| {
        let (away, games): (Vec<&Game>, Vec<&Game>) = games.iter().partition(|game| hidden.contains(&game.appid));
        let away: Vec<AddRow> = away.into_iter().map(|game| AddRow { appid: game.appid.as_str().into(), name: game.name.as_str().into(), ..AddRow::default() }).collect();
        ui.global::<AddGameLogic>().set_hidden(ModelRc::new(VecModel::from(away)));
        let rows: Vec<GameRow> = games.iter().map(|game| row(game, favorites.contains(&game.appid))).collect();
        let counts: Vec<i32> = (0..4).map(|filter| rows.iter().filter(|row| fits(row, filter)).count() as i32).collect();
        let rows = rows.into_iter().filter(|row| fits(row, filter) && row.name.to_lowercase().contains(&search));
        let (favorites, rows) = rows.partition::<Vec<GameRow>, _>(|row| row.favorite && filter == ALL);
        (counts, favorites, rows)
    });
    show_open(ui);
    logic.set_total(counts[ALL as usize]);
    logic.set_counts(ModelRc::new(VecModel::from(counts)));
    logic.set_favorites(ModelRc::new(VecModel::from(favorites)));
    logic.set_games(ModelRc::new(VecModel::from(rows)));
}

fn fits(row: &GameRow, filter: i32) -> bool {
    match filter {
        ALL => true,
        FAVORITES => row.favorite,
        VR => !row.flat,
        _ => row.modded,
    }
}

fn row(game: &Game, favorite: bool) -> GameRow {
    GameRow {
        appid: game.appid.as_str().into(),
        name: game.name.as_str().into(),
        initial: game.name.chars().next().map(|first| first.to_uppercase().to_string()).unwrap_or_default().into(),
        cover: COVERS.with_borrow(|covers| covers.get(&game.appid).cloned()).unwrap_or_default(),
        favorite,
        state: state_of(&game.appid),
        own: my_games::is_own(&game.appid),
        tested: games_list::rules(&game.appid).is_some() || list::find(&game.appid).is_some_and(|entry| !entry.paused),
        modded: MODDED.with_borrow(|modded| modded.contains(&game.appid)),
        flat: list::is_flat(&game.appid),
        setup: list::has_setup(&game.appid),
    }
}

fn scan_games(ui: &MainWindow) {
    if SCANNING.swap(true, Ordering::SeqCst) {
        return;
    }
    ui.global::<GamesLogic>().set_scanning(true);
    let loaded: Vec<String> = COVERS.with_borrow(|covers| covers.keys().cloned().collect());
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let games = with_own(scan::scan());
        let missing: Vec<String> = games.iter().map(|game| game.appid.clone()).filter(|appid| !loaded.contains(appid)).collect();
        let _ = weak.upgrade_in_event_loop(|ui| {
            GAMES.set(games);
            show_games(&ui);
        });

        let mut unknown = missing;
        unknown.retain(|appid| !load_cover(&weak, appid.clone()));
        SCANNING.store(false, Ordering::SeqCst);
        let _ = weak.upgrade_in_event_loop(|ui| {
            ui.global::<GamesLogic>().set_scanning(false);
            ui.global::<GamesLogic>().set_scanned(true);
            check_states(&ui);
        });
        for appid in unknown {
            fetch_cover(&weak, appid);
        }
    });
}

fn load_cover(weak: &Weak<MainWindow>, appid: String) -> bool {
    let Some(pixels) = covers::load(&appid) else { return false; };
    weak.upgrade_in_event_loop(move |ui| set_cover(&ui, appid, Image::from_rgba8(pixels))).is_ok()
}

fn fetch_cover(weak: &Weak<MainWindow>, appid: String) {
    let first = TRIED.lock().is_ok_and(|mut tried| tried.get_or_insert_default().insert(appid.clone()));
    if first && covers::download(&appid) {
        load_cover(weak, appid);
    }
}

fn start_game(ui: &MainWindow, appid: &str) {
    let Some(name) = GAMES.with_borrow(|games| games.iter().find(|game| game.appid == appid).map(|game| game.name.clone())) else {
        return;
    };
    let (result, key) = if my_games::is_own(appid) {
        (my_games::start(appid).map_err(i18n::tr), "games_own_starting")
    } else {
        (steam::start_game(appid), "games_starting")
    };
    let good = result.is_ok();
    set_status(ui, result.map_or_else(|err| err, |()| i18n::tr(key).replace("{name}", &name)), good);
}

pub fn set_status(ui: &MainWindow, text: String, good: bool) {
    let logic = ui.global::<GamesLogic>();
    logic.set_status_ok(good);
    logic.set_status(text.into());
}

fn set_cover(ui: &MainWindow, appid: String, cover: Image) {
    let logic = ui.global::<GamesLogic>();
    for rows in [logic.get_favorites(), logic.get_games()] {
        if let Some((index, mut row)) = rows.iter().enumerate().find(|(_, row)| row.appid == appid.as_str()) {
            row.cover = cover.clone();
            rows.set_row_data(index, row);
        }
    }
    COVERS.with_borrow_mut(|covers| covers.insert(appid, cover));
}
