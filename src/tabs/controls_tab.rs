use crate::logic::config::settings;
use crate::logic::controls::games::{self, ControlGame};
use crate::logic::controls::manifest::{self, Manifest};
use crate::logic::controls::profiles::{self, Controller, Input, Side};
use crate::logic::controls::sources::{self, Source};
use crate::logic::controls::{bindings, drawing, editor, extras, openxr, xrbinder};
use crate::logic::system::i18n;
use crate::tabs::{controls_layout, controls_profiles, openxr_controls};
use crate::widgets::{binding_editor, deadzone, extra_editor, turning};
use crate::{ControlCard, ControlLine, ControlsLogic, GameChoice, MainWindow};
use serde_json::Value;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

const GAME_KEY: &str = "controls_game";
const CONTROLLER_KEY: &str = "controls_controller";
const FIRST_GAME: &str = "VRChat";
const CONTROLS_TAB: i32 = 5;
const TARGETS: [Source; 3] = [Source::Xrizer, Source::Vapor, Source::OpenComposite];

enum Step {
    Game(i32),
    Controller(i32),
    Source(i32),
    Scan,
    ChooseFile,
    ForgetFile,
    Profile(SharedString),
    Quit,
}

#[derive(Default)]
struct State {
    games: Vec<ControlGame>,
    sources: Vec<Source>,
    wanted: Option<Source>,
    manifest: Option<Manifest>,
    binding: Value,
    clean: Value,
    left: Vec<&'static Input>,
    right: Vec<&'static Input>,
    controller: i32,
    source: i32,
    waiting: Option<Step>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

pub fn setup(ui: &MainWindow) {
    std::thread::spawn(xrbinder::layer::on_app_start);
    let logic = ui.global::<ControlsLogic>();
    logic.set_controllers(texts(profiles::ALL.iter().map(|controller| controller.label.to_string())));
    logic.set_controller(saved_controller());

    let weak = ui.as_weak();
    logic.on_show(move || {
        let Some(ui) = weak.upgrade() else { return; };
        let logic = ui.global::<ControlsLogic>();
        let locked = !xrbinder::ready();
        logic.set_locked(locked);
        if locked {
            return;
        }
        openxr_controls::listen(&ui);
        if logic.get_scanned() {
            if unsaved() == 0 { show_games(&ui) } else { show_cards(&ui) }
        } else {
            scan(&ui);
        }
    });

    let weak = ui.as_weak();
    logic.on_scan(move || {
        let Some(ui) = weak.upgrade() else { return; };
        ask_or_run(&ui, Step::Scan);
    });

    let weak = ui.as_weak();
    logic.on_game_search(move |text| {
        let Some(ui) = weak.upgrade() else { return; };
        search(&ui, &text);
    });

    let weak = ui.as_weak();
    logic.on_game_picked(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        ask_or_run(&ui, Step::Game(index));
    });

    let weak = ui.as_weak();
    logic.on_controller_picked(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        ask_or_run(&ui, Step::Controller(index));
    });

    let weak = ui.as_weak();
    logic.on_source_picked(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        ask_or_run(&ui, Step::Source(index));
    });

    let weak = ui.as_weak();
    logic.on_profile_picked(move |name| {
        let Some(ui) = weak.upgrade() else { return; };
        ask_or_run(&ui, Step::Profile(name));
    });

    let weak = ui.as_weak();
    logic.on_set_picked(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        ui.global::<ControlsLogic>().set_set(index);
        show_cards(&ui);
    });

    let weak = ui.as_weak();
    logic.on_choose_file(move || {
        let Some(ui) = weak.upgrade() else { return; };
        ask_or_run(&ui, Step::ChooseFile);
    });

    let weak = ui.as_weak();
    logic.on_forget_file(move || {
        let Some(ui) = weak.upgrade() else { return; };
        ask_or_run(&ui, Step::ForgetFile);
    });

    let weak = ui.as_weak();
    logic.on_key_clicked(move |right, index| {
        let Some(ui) = weak.upgrade() else { return; };
        edit_key(&ui, right, index as usize);
    });

    let weak = ui.as_weak();
    logic.on_deadzone_clicked(move || {
        let Some(ui) = weak.upgrade() else { return; };
        deadzone::open(&ui, stick_state(&ui));
    });

    let weak = ui.as_weak();
    logic.on_turning_clicked(move || {
        let Some(ui) = weak.upgrade() else { return; };
        if let Some(game) = current_game(&ui) {
            turning::open(&ui, game);
        }
    });

    let weak = ui.as_weak();
    logic.on_save(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        if let Some(target) = TARGETS.get(index as usize) {
            save(&ui, *target);
        }
    });

    let weak = ui.as_weak();
    logic.on_discard(move || {
        let Some(ui) = weak.upgrade() else { return; };
        discard(&ui);
    });

    let weak = ui.as_weak();
    logic.on_ask_save(move || {
        let Some(ui) = weak.upgrade() else { return; };
        ui.global::<ControlsLogic>().set_ask(false);
        if save(&ui, target(&ui)) {
            run_waiting(&ui);
        }
    });

    let weak = ui.as_weak();
    logic.on_ask_discard(move || {
        let Some(ui) = weak.upgrade() else { return; };
        ui.global::<ControlsLogic>().set_ask(false);
        discard(&ui);
        run_waiting(&ui);
    });
}

pub fn read<T>(action: impl FnOnce(&Manifest, &Value) -> T) -> Option<T> {
    STATE.with_borrow(|state| state.manifest.as_ref().map(|manifest| action(manifest, &state.binding)))
}

pub fn edit(ui: &MainWindow, action: impl FnOnce(&mut Value)) {
    STATE.with_borrow_mut(|state| action(&mut state.binding));
    show_cards(ui);
}

pub fn may_quit(ui: &MainWindow) -> bool {
    if unsaved() == 0 {
        return true;
    }
    ui.set_active_tab(CONTROLS_TAB);
    ask_or_run(ui, Step::Quit);
    false
}

pub fn games() -> Vec<ControlGame> {
    STATE.with_borrow(|state| state.games.clone())
}

pub fn set_games(ui: &MainWindow, games: Vec<ControlGame>) {
    let old = current_game(ui);
    let index = STATE.with_borrow_mut(|state| {
        state.games = games;
        let old = old.as_ref()?;
        state.games.iter().position(|game| game.id == old.id).or_else(|| state.games.iter().position(|game| game.app.is_some() && game.app == old.app))
    });
    let logic = ui.global::<ControlsLogic>();
    search(ui, "");
    let Some(index) = index else {
        show_games(ui);
        return;
    };
    logic.set_game(index as i32);
    let new = current_game(ui);
    if new.as_ref().map(|game| &game.app) != old.as_ref().map(|game| &game.app) && unsaved() == 0 {
        show_game(ui);
    } else if let Some(game) = new {
        logic.set_game_tag(tag(&game).into());
    }
}

pub fn unsaved() -> usize {
    if openxr_controls::active() {
        return openxr_controls::unsaved();
    }
    STATE.with_borrow(|state| match (&state.manifest, profiles::ALL.get(state.controller as usize)) {
        (Some(manifest), Some(controller)) => editor::changed(&state.binding, &state.clean, manifest, controller) + extras::changed(&state.binding, &state.clean, manifest),
        _ => 0,
    })
}

fn ask_or_run(ui: &MainWindow, step: Step) {
    if unsaved() == 0 {
        run(ui, step);
        return;
    }
    let logic = ui.global::<ControlsLogic>();
    let (controller, source) = STATE.with_borrow_mut(|state| {
        state.waiting = Some(step);
        (state.controller, state.source)
    });
    logic.set_controller(controller);
    logic.set_source(source);
    logic.set_ask(true);
}

fn run_waiting(ui: &MainWindow) {
    if let Some(step) = STATE.with_borrow_mut(|state| state.waiting.take()) {
        run(ui, step);
    }
}

fn run(ui: &MainWindow, step: Step) {
    let logic = ui.global::<ControlsLogic>();
    match step {
        Step::Game(index) => {
            logic.set_game(index);
            if let Some(game) = current_game(ui) {
                settings::set(GAME_KEY, &game.id);
            }
            show_game(ui);
        }
        Step::Controller(index) => {
            logic.set_controller(index);
            settings::set(CONTROLLER_KEY, controller(ui).id);
            show_sources(ui);
        }
        Step::Source(index) => {
            logic.set_source(index);
            STATE.with_borrow_mut(|state| state.wanted = state.sources.get(index as usize).copied());
            load(ui);
        }
        Step::Scan => scan(ui),
        Step::ChooseFile => choose_file(ui),
        Step::ForgetFile if current_game(ui).is_some_and(|game| games::forget_choice(&game.id)) => scan(ui),
        Step::ForgetFile => show_file(ui, i18n::tr("controls_file_not_saved"), true),
        Step::Profile(name) => controls_profiles::load(ui, &name),
        Step::Quit => {
            let _ = slint::quit_event_loop();
        }
    }
}

fn target(ui: &MainWindow) -> Source {
    let index = ui.global::<ControlsLogic>().get_source() as usize;
    STATE.with_borrow(|state| state.sources.get(index).copied()).unwrap_or(Source::Xrizer).target()
}

fn save(ui: &MainWindow, target: Source) -> bool {
    if openxr_controls::active() {
        return openxr_controls::save(ui);
    }
    let Some(game) = current_game(ui) else { return false; };
    let result = STATE.with_borrow(|state| sources::save(&game, controller(ui).id, target, &state.binding));
    match result {
        Ok(path) => {
            STATE.with_borrow_mut(|state| state.wanted = Some(target));
            show_sources(ui);
            show_file(ui, i18n::tr("controls_saved").replace("{path}", &short(&path)), false);
            true
        }
        Err(err) => {
            show_file(ui, i18n::tr("controls_save_failed").replace("{err}", &err.to_string()), true);
            false
        }
    }
}

fn discard(ui: &MainWindow) {
    openxr_controls::discard();
    STATE.with_borrow_mut(|state| state.binding = state.clean.clone());
    show_cards(ui);
}

fn edit_key(ui: &MainWindow, right: bool, index: usize) {
    let logic = ui.global::<ControlsLogic>();
    let controller = controller(ui);
    let side = if !controller.handed { Side::Single } else if right { Side::Right } else { Side::Left };
    if openxr_controls::active() {
        let Some(input) = STATE.with_borrow(|state| if right { &state.right } else { &state.left }.get(index).copied()) else { return; };
        openxr_controls::edit_key(ui, key_title(input, controller, side), logic.get_game_name().into(), controller, input, side);
        return;
    }
    let found = STATE.with_borrow(|state| {
        let input = *if right { &state.right } else { &state.left }.get(index)?;
        let manifest = state.manifest.as_ref()?;
        let set = manifest.sets.get(logic.get_set() as usize)?;
        Some((input, set.name.clone()))
    });
    let Some((input, set)) = found else { return; };
    binding_editor::open(ui, key_title(input, controller, side), subtitle(ui), set, controller, input, side);
}

fn key_title(input: &Input, controller: &Controller, side: Side) -> String {
    let side = match side {
        Side::Left => i18n::tr("controls_left"),
        Side::Right => i18n::tr("controls_right"),
        Side::Single => return key_name(input, controller),
    };
    format!("{} · {side}", key_name(input, controller))
}

fn search(ui: &MainWindow, text: &str) {
    let words: Vec<String> = text.to_lowercase().split_whitespace().map(str::to_string).collect();
    let found: Vec<GameChoice> = STATE.with_borrow(|state| {
        let fits = |game: &ControlGame| words.iter().all(|word| game.name.to_lowercase().contains(word));
        let choice = |(index, game): (usize, &ControlGame)| GameChoice { index: index as i32, name: game.name.as_str().into(), tag: tag(game).into() };
        state.games.iter().enumerate().filter(|(_, game)| fits(game)).map(choice).collect()
    });
    ui.global::<ControlsLogic>().set_found(ModelRc::new(VecModel::from(found)));
}

fn saved_controller() -> i32 {
    let known = |id: &str| profiles::ALL.iter().position(|controller| controller.id == id);
    settings::get(CONTROLLER_KEY).as_deref().and_then(known).or_else(|| known(profiles::DEFAULT)).unwrap_or(0) as i32
}

fn scan(ui: &MainWindow) {
    let logic = ui.global::<ControlsLogic>();
    if logic.get_scanning() {
        return;
    }
    logic.set_scanning(true);
    logic.set_ready(false);
    logic.set_manual(false);
    logic.set_note(i18n::tr("controls_scanning").into());
    show_file(ui, String::new(), false);
    let weak = ui.as_weak();
    let running = openxr_controls::running();
    std::thread::spawn(move || {
        let games = games::all(&running);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            STATE.with_borrow_mut(|state| state.games = games);
            let logic = ui.global::<ControlsLogic>();
            logic.set_scanning(false);
            logic.set_scanned(true);
            show_games(&ui);
        });
    });
}

fn show_games(ui: &MainWindow) {
    let logic = ui.global::<ControlsLogic>();
    let saved = settings::get(GAME_KEY);
    let index = STATE.with_borrow(|state| {
        let first = || state.games.iter().position(|game| game.name == FIRST_GAME && game.actions.is_some());
        let index = state.games.iter().position(|game| Some(&game.id) == saved.as_ref()).or_else(first).unwrap_or(0);
        if state.games.is_empty() { -1 } else { index as i32 }
    });
    search(ui, "");
    logic.set_game(index);
    show_game(ui);
}

fn tag(game: &ControlGame) -> String {
    let state = match (&game.app, &game.actions) {
        (_, Some(_)) => "OpenVR".into(),
        (Some(app), None) if openxr_controls::is_running(app) => i18n::tr("controls_tag_running"),
        (Some(_), None) => "OpenXR".into(),
        (None, None) => i18n::tr("controls_tag_unknown"),
    };
    if game.modded { format!("MOD · {state}") } else { state }
}

fn show_game(ui: &MainWindow) {
    let logic = ui.global::<ControlsLogic>();
    logic.set_ready(false);
    logic.set_set(0);
    show_file(ui, String::new(), false);
    if openxr_controls::active() {
        openxr_controls::leave(ui);
        logic.set_controller(saved_controller());
    }
    STATE.with_borrow_mut(|state| {
        state.manifest = None;
        state.binding = Value::Null;
        state.clean = Value::Null;
    });
    let Some(game) = current_game(ui) else {
        logic.set_game_name(SharedString::new());
        logic.set_game_tag(SharedString::new());
        logic.set_manual(false);
        logic.set_note(i18n::tr("controls_no_games").into());
        return;
    };
    logic.set_game_name(game.name.as_str().into());
    logic.set_game_tag(tag(&game).into());
    logic.set_manual(game.manual);
    turning::show(ui, &game);
    if let (Some(app), None) = (&game.app, &game.actions) {
        openxr_controls::enter(ui, app);
        STATE.with_borrow_mut(|state| {
            state.controller = logic.get_controller();
            state.source = 0;
        });
        logic.set_ready(true);
        controls_profiles::show(ui);
        show_cards(ui);
        return;
    }
    let Some(actions) = &game.actions else {
        logic.set_note(i18n::tr("controls_no_file").replace("{name}", &game.name).into());
        return;
    };
    match manifest::load(actions) {
        Ok(manifest) => {
            let sets = texts(manifest.sets.iter().map(|set| manifest.set_label(set, i18n::current())));
            STATE.with_borrow_mut(|state| state.manifest = Some(manifest));
            logic.set_sets(sets);
            logic.set_ready(true);
            show_sources(ui);
        }
        Err(err) => logic.set_note(i18n::tr("controls_file_broken").replace("{path}", &short(actions)).replace("{err}", &err).into()),
    }
}

fn show_sources(ui: &MainWindow) {
    let Some(game) = current_game(ui) else { return; };
    let found = sources::available(&game, controller(ui).id);
    let index = STATE.with_borrow_mut(|state| {
        let place = |wanted: Source| found.iter().position(|source| *source == wanted);
        let index = state.wanted.and_then(place).or_else(|| place(Source::Xrizer)).unwrap_or(0);
        state.sources.clone_from(&found);
        index
    });
    let logic = ui.global::<ControlsLogic>();
    logic.set_sources(texts(found.iter().map(|source| i18n::tr(source.key()))));
    logic.set_source(index as i32);
    load(ui);
}

fn load(ui: &MainWindow) {
    let Some(game) = current_game(ui) else { return; };
    let index = ui.global::<ControlsLogic>().get_source() as usize;
    let source = STATE.with_borrow(|state| state.sources.get(index).copied()).unwrap_or(Source::Empty);
    let file = sources::file(&game, controller(ui).id, source);
    let (binding, text, bad) = match &file {
        None => (sources::empty(&game, controller(ui).id), i18n::tr("controls_file_empty"), false),
        Some(path) if !path.is_file() => (Value::Null, i18n::tr("controls_file_missing").replace("{path}", &short(path)), true),
        Some(path) => match manifest::read_json(path) {
            Ok(binding) => (binding, i18n::tr("controls_file_loaded").replace("{path}", &short(path)), false),
            Err(err) => (Value::Null, i18n::tr("controls_file_broken").replace("{path}", &short(path)).replace("{err}", &err), true),
        },
    };
    let logic = ui.global::<ControlsLogic>();
    let in_use = Source::in_use();
    logic.set_target_in_use(in_use.and_then(|source| TARGETS.iter().position(|target| *target == source)).map_or(-1, |index| index as i32));
    STATE.with_borrow_mut(|state| {
        state.clean = binding.clone();
        state.binding = binding;
        state.controller = logic.get_controller();
        state.source = index as i32;
    });
    show_file(ui, text, bad);
    controls_profiles::show(ui);
    show_cards(ui);
}

pub fn show_cards(ui: &MainWindow) {
    let logic = ui.global::<ControlsLogic>();
    let controller = controller(ui);
    let mut bound = 0;
    let mut total = 0;
    logic.set_controller_id(controller.id.into());
    logic.set_handed(controller.handed);
    for &side in controller.sides() {
        let from_file = || STATE.with_borrow(|state| {
            let manifest = state.manifest.as_ref()?;
            let set = manifest.sets.get(logic.get_set() as usize)?;
            let cards = bindings::cards(manifest, &state.binding, controller, &set.name, side, i18n::current());
            Some(cards)
        });
        let cards = if openxr_controls::active() { openxr_controls::cards(controller, side) } else { from_file().unwrap_or_default() };
        let placed = controls_layout::place(cards, controller, side, logic.get_wide());
        total += placed.len();
        bound += placed.iter().filter(|placed| !placed.card.uses.is_empty()).count();
        let (height, full) = (drawing::height(&placed), drawing::full_height(&placed));
        let inputs = placed.iter().map(|placed| placed.card.input).collect();
        let cards = ModelRc::new(VecModel::from(placed.iter().map(|placed| card(placed, controller)).collect::<Vec<_>>()));
        STATE.with_borrow_mut(|state| if side == Side::Right { state.right = inputs } else { state.left = inputs });
        if side == Side::Right {
            logic.set_right(cards);
            logic.set_right_height(height);
            logic.set_right_full(full);
        } else {
            logic.set_left(cards);
            logic.set_left_height(height);
            logic.set_left_full(full);
        }
        controls_layout::keep(side, placed);
    }
    controls_layout::show(ui, controller);
    extra_editor::show_rows(ui);
    logic.set_deadzone(deadzone::summary(stick_state(ui).as_ref()).into());
    let changed = unsaved();
    logic.set_unsaved(changed > 0);
    let text = if changed > 0 {
        i18n::tr("controls_unsaved").replace("{count}", &changed.to_string())
    } else {
        i18n::tr("controls_count").replace("{bound}", &bound.to_string()).replace("{total}", &total.to_string())
    };
    logic.set_status(text.into());
}

fn card(placed: &drawing::Placed, controller: &Controller) -> ControlCard {
    let input = placed.card.input;
    let mut lines = Vec::new();
    let group = if openxr_controls::active() { "controls_kind_" } else { "controls_mode_" };
    for entry in &placed.card.uses {
        lines.push(ControlLine { head: true, left: name(group, &entry.mode).into(), right: SharedString::new(), moved: false });
        let left = |input: &str| if input.is_empty() { SharedString::new() } else { name("controls_input_", input).into() };
        lines.extend(entry.rows.iter().map(|row| ControlLine { head: false, left: left(&row.input), right: row.action.as_str().into(), moved: row.moved }));
    }
    ControlCard {
        name: key_name(input, controller).into(),
        kind: input.kind.name().into(),
        y: placed.y,
        height: placed.height,
        point_x: placed.point.0,
        point_y: placed.point.1,
        bound: !lines.is_empty(),
        compact: placed.compact,
        outer: placed.outer,
        lane: placed.lane,
        lines: ModelRc::new(VecModel::from(lines)),
    }
}

pub fn key_name(input: &Input, controller: &Controller) -> String {
    let menu = input.name() == "system" && ["oculus_touch", "vive_focus3_controller"].contains(&controller.id);
    name("controls_key_", if menu { "menu" } else { input.name() })
}

pub fn name(group: &str, id: &str) -> String {
    let key = format!("{group}{id}");
    let text = i18n::tr(&key);
    if text != key {
        return text;
    }
    let mut letters = id.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect::<String>().replace('_', " ")).unwrap_or_default()
}

fn choose_file(ui: &MainWindow) {
    let Some(mut game) = current_game(ui) else { return; };
    let start = game.actions.as_deref().and_then(Path::parent).unwrap_or(&game.folder);
    let mut dialog = rfd::FileDialog::new().add_filter("JSON", &["json"]);
    if start.is_dir() {
        dialog = dialog.set_directory(start);
    }
    let Some(path) = dialog.pick_file() else { return; };
    if !manifest::is_manifest(&path) {
        show_file(ui, i18n::tr("controls_file_wrong").replace("{path}", &short(&path)), true);
        return;
    }
    if !games::choose(&mut game, path) {
        show_file(ui, i18n::tr("controls_file_not_saved"), true);
        return;
    }
    settings::set(GAME_KEY, &game.id);
    STATE.with_borrow_mut(|state| {
        if let Some(old) = state.games.iter_mut().find(|old| old.id == game.id) {
            *old = game;
        }
    });
    show_games(ui);
}

pub fn current_set(ui: &MainWindow) -> String {
    let index = ui.global::<ControlsLogic>().get_set() as usize;
    read(|manifest, _| manifest.sets.get(index).map(|set| set.name.clone())).flatten().unwrap_or_default()
}

pub fn subtitle(ui: &MainWindow) -> String {
    let logic = ui.global::<ControlsLogic>();
    let index = logic.get_set() as usize;
    let set = read(|manifest, _| manifest.sets.get(index).map(|set| manifest.set_label(set, i18n::current()))).flatten().unwrap_or_default();
    format!("{} · {set}", logic.get_game_name())
}

fn stick_state(ui: &MainWindow) -> Option<openxr::state::State> {
    if openxr_controls::active() {
        return openxr_controls::read(Clone::clone);
    }
    let mut state = openxr::link::state_of(&current_game(ui)?)?;
    STATE.with_borrow(|open| openxr::link::add_sticks(&mut state, &open.clean));
    Some(state)
}

fn current_game(ui: &MainWindow) -> Option<ControlGame> {
    let index = usize::try_from(ui.global::<ControlsLogic>().get_game()).ok()?;
    STATE.with_borrow(|state| state.games.get(index).cloned())
}

pub fn controller(ui: &MainWindow) -> &'static Controller {
    profiles::ALL.get(ui.global::<ControlsLogic>().get_controller() as usize).unwrap_or(&profiles::ALL[0])
}

pub fn show_file(ui: &MainWindow, text: String, missing: bool) {
    let logic = ui.global::<ControlsLogic>();
    logic.set_file(text.into());
    logic.set_file_missing(missing);
}

fn short(path: &Path) -> String {
    let home = PathBuf::from(std::env::var("HOME").unwrap_or_default());
    path.strip_prefix(&home).map_or_else(|_| path.display().to_string(), |rest| format!("~/{}", rest.display()))
}

fn texts(list: impl Iterator<Item = String>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(list.map(SharedString::from).collect::<Vec<_>>()))
}
