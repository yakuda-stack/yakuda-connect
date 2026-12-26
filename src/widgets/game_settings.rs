use crate::logic::config::settings;
use crate::logic::games::backup;
use crate::logic::games::gamemode;
use crate::logic::games::launch_options::{self, Choice, Group, GAMEMODE, MULLVAD, OPTISCALER};
use crate::logic::games::prefix::Prefix;
use crate::logic::games::suggestion::Settings;
use crate::logic::games::recommended::{self, Build};
use crate::logic::games::{my_games, optimize, proton, proton_install, steam_config};
use crate::logic::mods::{jedi, list};
use crate::logic::system::{gpu, i18n, shell};
use crate::logic::tools::steam;
use crate::tabs::games_tab;
use crate::tabs::streaming_tab::GPU_KEY;
use crate::widgets::{addons, game_backup, mod_setup, mods, optimize as optimize_popup, proton_changed, proton_updates, submit_game, vr_check, vrchat_extras};
use crate::widgets::proton_changed::Change;
use crate::{AddonsLogic, GameSettingsLogic, MainWindow, ModSetupLogic, ProtonLogic, ProtonRow, ToggleGroup, ToggleRow};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::time::Duration;

const STEAM_POLL: Duration = Duration::from_millis(500);
const STEAM_TRIES: u32 = 60;
const STEAM_GONE: u32 = 2;
pub const CACHYOS: &str = "cachyos";

#[derive(Clone, Copy)]
pub enum Mood {
    Info,
    Good,
    Bad,
}

#[derive(Clone)]
struct Slot {
    id: Option<String>,
    build: Option<&'static Build>,
    missing: bool,
}

#[derive(Default)]
struct Current {
    appid: String,
    protons: Vec<Slot>,
    options: String,
    choices: Vec<Choice>,
    save_after_install: bool,
    from_mod: bool,
    native: bool,
    from_optimize: bool,
}

thread_local! {
    static CURRENT: RefCell<Current> = RefCell::default();
}

pub fn setup(ui: &MainWindow) {
    game_backup::setup(ui);
    proton_updates::setup(ui);
    proton_changed::setup(ui);
    vrchat_extras::setup(ui);
    optimize_popup::setup(ui);
    submit_game::setup(ui);
    let logic = ui.global::<GameSettingsLogic>();

    let weak = ui.as_weak();
    logic.on_show_game(move |appid, name| {
        let Some(ui) = weak.upgrade() else { return; };
        show_game(&ui, &appid, name);
        addons::show(&ui, &appid);
    });

    let weak = ui.as_weak();
    logic.on_load_game(move |appid, name| {
        let Some(ui) = weak.upgrade() else { return; };
        load_game(&ui, &appid, name);
        ui.global::<GameSettingsLogic>().set_options_open(true);
    });

    let weak = ui.as_weak();
    logic.on_options_changed(move || {
        let Some(ui) = weak.upgrade() else { return; };
        ui.global::<GameSettingsLogic>().set_status("".into());
        show_toggles(&ui);
        show_final(&ui);
    });

    let weak = ui.as_weak();
    logic.on_manage_mod(move || {
        let Some(ui) = weak.upgrade() else { return; };
        manage_mod(&ui);
    });

    let weak = ui.as_weak();
    logic.on_open_mod_site(move || {
        let Some(ui) = weak.upgrade() else { return; };
        if let Some(entry) = list::find(&ui.global::<GameSettingsLogic>().get_appid()) {
            shell::open_url(&entry.site);
        }
    });

    let weak = ui.as_weak();
    logic.on_toggled(move |key, on| {
        let Some(ui) = weak.upgrade() else { return; };
        toggled(&ui, &key, on);
    });

    let weak = ui.as_weak();
    logic.on_recommend(move || {
        let Some(ui) = weak.upgrade() else { return; };
        CURRENT.with_borrow_mut(|current| recommend(&mut current.choices));
        refresh_options(&ui);
    });

    let weak = ui.as_weak();
    logic.on_gamemode_answer(move |install| {
        let Some(ui) = weak.upgrade() else { return; };
        ui.global::<GameSettingsLogic>().set_ask_gamemode(false);
        if install {
            install_gamemode(&ui);
        }
    });

    let weak = ui.as_weak();
    logic.on_install_proton(move || {
        let Some(ui) = weak.upgrade() else { return; };
        install_proton(&ui);
    });

    let weak = ui.as_weak();
    logic.on_update_protons(move || {
        let Some(ui) = weak.upgrade() else { return; };
        update_protons(&ui);
    });

    let weak = ui.as_weak();
    logic.on_save(move || {
        let Some(ui) = weak.upgrade() else { return; };
        save(&ui);
    });

    let weak = ui.as_weak();
    logic.on_steam_answer(move |close| {
        let Some(ui) = weak.upgrade() else { return; };
        ui.global::<GameSettingsLogic>().set_ask_steam(false);
        if close {
            close_steam(&ui);
        } else {
            set_status(&ui, "games_steam_kept", Mood::Info);
        }
    });

    let weak = ui.as_weak();
    logic.on_start(move || {
        let Some(ui) = weak.upgrade() else { return; };
        let logic = ui.global::<GameSettingsLogic>();
        let appid = logic.get_appid();
        vr_check::before_start(&ui, &appid.clone(), &logic.get_name(), move |ui| {
            let started = steam::start_game(&appid).is_ok();
            let (key, mood) = if started { ("games_starting", Mood::Good) } else { ("tools_steam_failed", Mood::Bad) };
            set_status(ui, key, mood);
        });
    });
}

fn show_game(ui: &MainWindow, appid: &str, name: SharedString) {
    load_game(ui, appid, name);
    ui.global::<GameSettingsLogic>().set_open(true);
}

fn load_game(ui: &MainWindow, appid: &str, name: SharedString) {
    let logic = ui.global::<GameSettingsLogic>();
    let options = steam_config::launch_options(appid);
    let mut choices = launch_options::choices(appid, &gpu::vendor(&settings::get(GPU_KEY).unwrap_or_default()));
    let native = jedi::runs_mod(appid, options.as_deref().unwrap_or_default());
    let custom = if native {
        let (gamemode, rest) = jedi::split_gamemode(appid, options.as_deref().unwrap_or_default());
        choices.retain(|choice| choice.toggle.arg == GAMEMODE);
        choices.iter_mut().for_each(|choice| choice.on = gamemode);
        rest
    } else {
        launch_options::parse(options.as_deref().unwrap_or_default(), &mut choices)
    };
    choices.retain(|choice| choice.on || available(&choice.toggle.arg));
    if options.as_deref().unwrap_or_default().trim().is_empty() {
        recommend(&mut choices);
    }

    CURRENT.set(Current { appid: appid.into(), options: options.clone().unwrap_or_default(), protons: Vec::new(), choices, save_after_install: false, from_mod: false, native, from_optimize: false });
    logic.set_appid(appid.into());
    logic.set_optimizable(games_tab::open_games().iter().any(|(open, _)| open == appid));
    logic.set_name(name);
    logic.set_custom(custom.into());
    logic.set_status("".into());
    logic.set_options_open(false);
    logic.set_by_hand(my_games::from_steam().iter().any(|added| added == appid));
    show_mod(ui, appid, native);
    if options.is_none() {
        set_status(ui, "games_config_missing", Mood::Bad);
    }
    show_protons(ui);
    show_toggles(ui);
    show_final(ui);
    game_backup::show(ui);
    vrchat_extras::show(ui, appid);
}

pub fn upscaler_known(ui: &MainWindow, appid: &str) {
    if CURRENT.with_borrow(|current| current.appid == appid) {
        show_toggles(ui);
    }
}

fn show_mod(ui: &MainWindow, appid: &str, native: bool) {
    let logic = ui.global::<GameSettingsLogic>();
    let entry = list::find(appid);
    logic.set_mod_name(list::title(appid).unwrap_or_default().into());
    logic.set_mod_author(entry.map(|entry| i18n::tr("mods_by").replace("{name}", &entry.author)).unwrap_or_default().into());
    logic.set_mod_ready(games_tab::modded(appid));
    logic.set_mod_flat(list::is_flat(appid));
    logic.set_mod_native(native);
}

fn manage_mod(ui: &MainWindow) {
    let logic = ui.global::<GameSettingsLogic>();
    logic.set_open(false);
    if !ui.global::<ModSetupLogic>().get_open() {
        mod_setup::show(ui, &logic.get_appid());
    }
}

pub fn optimize(ui: &MainWindow, appid: &str, name: SharedString, proton: bool, options: bool) {
    show_game(ui, appid, name);
    CURRENT.with_borrow_mut(|current| {
        current.from_mod = ui.global::<ModSetupLogic>().get_open();
        current.from_optimize = true;
    });
    let logic = ui.global::<GameSettingsLogic>();
    if options {
        CURRENT.with_borrow_mut(|current| current.choices.iter_mut().for_each(|choice| choice.on |= optimize::wanted(choice)));
        show_toggles(ui);
    }
    if proton {
        logic.set_proton_index(0);
    }
    show_final(ui);
    if !logic.get_proton_missing() {
        save(ui);
    } else if ui.global::<ProtonLogic>().get_busy() {
        set_status(ui, "games_proton_install_first", Mood::Bad);
    } else {
        CURRENT.with_borrow_mut(|current| current.save_after_install = true);
        install_proton(ui);
    }
}

fn available(arg: &str) -> bool {
    match arg {
        GAMEMODE => gamemode::installed() || !gamemode::ways().is_empty(),
        MULLVAD => shell::find_in_path(MULLVAD),
        _ => true,
    }
}

fn recommend(choices: &mut [Choice]) {
    for choice in choices {
        choice.on = optimize::wanted(choice);
    }
}

fn show_toggles(ui: &MainWindow) {
    let logic = ui.global::<GameSettingsLogic>();
    let optiscaler = has_optiscaler(ui);
    let groups = CURRENT.with_borrow(|current| {
        logic.set_toggles_on(current.choices.iter().filter(|choice| choice.on).count() as i32);
        [Group::Game, Group::Video, Group::General]
        .into_iter()
        .map(|group| {
            let rows: Vec<ToggleRow> = current.choices
            .iter()
            .filter(|choice| choice.toggle.group == group && (choice.toggle.arg != OPTISCALER || choice.on || optiscaler))
            .map(|choice| ToggleRow { key: choice.toggle.key.as_str().into(), on: choice.on, star: choice.recommended })
            .collect();
            let title = match group {
                Group::Game => logic.get_name(),
                Group::Video => i18n::tr("games_group_video").into(),
                Group::General => i18n::tr("games_group_general").into(),
            };
            ToggleGroup { title, rows: ModelRc::new(VecModel::from(rows)) }
        })
        .filter(|group| group.rows.row_count() > 0)
        .collect::<Vec<_>>()
    });
    logic.set_groups(ModelRc::new(VecModel::from(groups)));
}

fn refresh_options(ui: &MainWindow) {
    ui.global::<GameSettingsLogic>().set_status("".into());
    show_toggles(ui);
    show_final(ui);
}

fn toggled(ui: &MainWindow, key: &str, on: bool) {
    if on && CURRENT.with_borrow(|current| current.choices.iter().any(|choice| choice.toggle.key == key && choice.toggle.arg == GAMEMODE)) && !gamemode::installed() {
        ask_gamemode(ui);
    } else {
        set_choice(key, on);
    }
    refresh_options(ui);
}

pub fn switch_on(ui: &MainWindow, arg: &str) {
    set_choice(arg, true);
    refresh_options(ui);
}

fn set_choice(key: &str, on: bool) {
    CURRENT.with_borrow_mut(|current| {
        for choice in current.choices.iter_mut().filter(|choice| choice.toggle.key == key || choice.toggle.arg == key) {
            choice.on = on;
        }
    });
}

fn ask_gamemode(ui: &MainWindow) {
    let logic = ui.global::<GameSettingsLogic>();
    let (names, commands): (Vec<SharedString>, Vec<SharedString>) = gamemode::ways().into_iter().map(|way| (way.name.into(), way.command.into())).unzip();
    logic.set_gamemode_ways(ModelRc::new(VecModel::from(names)));
    logic.set_gamemode_commands(ModelRc::new(VecModel::from(commands)));
    logic.set_gamemode_index(0);
    logic.set_ask_gamemode(true);
}

fn install_gamemode(ui: &MainWindow) {
    let logic = ui.global::<GameSettingsLogic>();
    let Some(command) = logic.get_gamemode_commands().row_data(logic.get_gamemode_index() as usize) else { return; };
    if !shell::terminal_available() {
        set_status(ui, "tools_no_terminal", Mood::Bad);
        return;
    }
    logic.set_busy(true);
    set_status(ui, "games_gamemode_running", Mood::Info);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        shell::run_in_terminal(&command);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            ui.global::<GameSettingsLogic>().set_busy(false);
            let installed = gamemode::installed();
            if installed {
                set_choice(GAMEMODE, true);
            }
            refresh_options(&ui);
            if installed {
                set_status(&ui, "games_gamemode_done", Mood::Good);
                if command.contains(gamemode::GROUP_COMMAND) {
                    append_status(&ui, "games_gamemode_relog");
                }
            } else {
                set_status(&ui, "games_gamemode_failed", Mood::Bad);
            }
        });
    });
}

pub fn refresh_protons(ui: &MainWindow) {
    games_tab::check_states(ui);
    let logic = ui.global::<GameSettingsLogic>();
    let save_now = CURRENT.with_borrow_mut(|current| std::mem::take(&mut current.save_after_install));
    let embedded = ui.global::<ModSetupLogic>();
    if !logic.get_open() && !(embedded.get_open() && embedded.get_proton_open()) {
        return;
    }
    let key = chosen(ui).and_then(|slot| slot.build).map(|build| build.key.as_str());
    let index = logic.get_proton_index();
    show_protons(ui);
    let kept = CURRENT.with_borrow(|current| current.protons.iter().position(|slot| key.is_some() && slot.build.map(|build| build.key.as_str()) == key));
    if index != logic.get_proton_index() && let Some(kept) = kept {
        logic.set_proton_index(kept as i32);
    }
    show_final(ui);
    if save_now && ui.global::<ProtonLogic>().get_ok() && !logic.get_proton_missing() {
        save(ui);
    }
}

fn show_protons(ui: &MainWindow) {
    let logic = ui.global::<GameSettingsLogic>();
    let appid: String = logic.get_appid().into();
    let active = steam_config::proton(&appid);
    let mut installed = proton::installed();
    let mut slots = Vec::new();
    let mut rows = Vec::new();
    for (index, pick) in recommended::picks(&appid).iter().enumerate() {
        let found = pick.build.find(&installed).map(|proton| proton.id.clone());
        installed.retain(|proton| Some(&proton.id) != found.as_ref());
        rows.push(ProtonRow {
            name: pick.build.name.as_str().into(),
            tag: i18n::tr(pick.tag).into(),
            desc: i18n::tr(pick.desc).into(),
            star: index == 0,
            installed: found.is_some(),
        });
        slots.push(Slot { missing: found.is_none(), id: found, build: Some(pick.build) });
    }
    logic.set_proton_others(rows.len() as i32);

    let mut others = vec![(None, i18n::tr("games_proton_default"), true)];
    others.extend(installed.into_iter().map(|proton| (Some(proton.id), proton.name, true)));
    if let Some(id) = &active
        && !slots.iter().any(|slot| slot.id == active)
        && !others.iter().any(|(id, _, _)| *id == active)
    {
        others.push((active.clone(), id.clone(), false));
    }
    for (id, name, installed) in others {
        rows.push(ProtonRow { name: name.into(), installed, ..ProtonRow::default() });
        slots.push(Slot { missing: false, id, build: None });
    }

    let index = slots.iter().position(|slot| !slot.missing && slot.id == active).unwrap_or(0) as i32;
    let updates = proton_install::updates();
    let names: Vec<&str> = recommended::picks(&appid).iter().map(|pick| pick.build).filter(|build| updates.contains_key(&build.key)).map(|build| build.name.as_str()).collect();
    logic.set_proton_updates(names.join(", ").into());
    CURRENT.with_borrow_mut(|current| current.protons = slots);
    logic.set_protons(ModelRc::new(VecModel::from(rows)));
    logic.set_proton_active(index);
    logic.set_proton_index(index);
}

fn chosen(ui: &MainWindow) -> Option<Slot> {
    let index = ui.global::<GameSettingsLogic>().get_proton_index() as usize;
    CURRENT.with_borrow(|current| current.protons.get(index).cloned())
}

fn has_optiscaler(ui: &MainWindow) -> bool {
    let fits = ui.global::<AddonsLogic>();
    let known = CURRENT.with_borrow(|current| fits.get_appid() == current.appid.as_str() && fits.get_upscaler());
    known && chosen(ui).is_some_and(|slot| slot.build.is_some_and(|build| build.key == CACHYOS) || slot.id.is_some_and(|id| id.to_lowercase().contains(CACHYOS)))
}

fn install_proton(ui: &MainWindow) {
    let Some(build) = chosen(ui).filter(|slot| slot.missing).and_then(|slot| slot.build) else { return; };
    ui.global::<GameSettingsLogic>().set_status("".into());
    if !build.is_from_steam() {
        proton_updates::run(ui, vec![build.key.as_str().into()]);
    } else if steam::install_app(recommended::VALVE_APPID).is_ok() {
        set_status(ui, "games_proton_steam", Mood::Info);
    } else {
        set_status(ui, "tools_steam_failed", Mood::Bad);
    }
}

fn update_protons(ui: &MainWindow) {
    let appid = ui.global::<GameSettingsLogic>().get_appid();
    let updates = proton_install::updates();
    let keys = recommended::picks(&appid).iter().map(|pick| pick.build.key.as_str()).filter(|key| updates.contains_key(*key)).map(SharedString::from).collect();
    proton_updates::run(ui, keys);
}

fn show_final(ui: &MainWindow) {
    let logic = ui.global::<GameSettingsLogic>();
    let options = options(ui);
    logic.set_proton_missing(chosen(ui).is_some_and(|slot| slot.missing));
    logic.set_changed(proton_changed(ui) || CURRENT.with_borrow(|current| current.options != options));
    logic.set_final_options(options.into());
}

pub fn older(ui: &MainWindow) -> Option<(u32, u32)> {
    let id = chosen(ui)?.id?;
    let proton = proton::installed().into_iter().find(|proton| proton.id == id)?;
    let prefix = Prefix::find(&CURRENT.with_borrow(|current| current.appid.clone()))?;
    prefix.is_newer_than(&proton).then(|| (prefix.major(), proton.major))
}

fn proton_changed(ui: &MainWindow) -> bool {
    let logic = ui.global::<GameSettingsLogic>();
    logic.get_proton_index() != logic.get_proton_active()
}

pub fn options(ui: &MainWindow) -> String {
    let custom = ui.global::<GameSettingsLogic>().get_custom();
    CURRENT.with_borrow(|current| {
        if current.native && jedi::runs_mod(&current.appid, &custom) {
            let gamemode = current.choices.iter().any(|choice| choice.on);
            return if gamemode { jedi::add_gamemode(&current.appid, &custom) } else { custom.into() };
        }
        launch_options::compose(&current.choices, &custom)
    })
}

pub fn with_saved<T>(ui: &MainWindow, use_it: impl FnOnce(&Settings) -> T) -> T {
    let logic = ui.global::<GameSettingsLogic>();
    let index = logic.get_proton_active() as usize;
    let proton = logic.get_protons().row_data(index).map(|row| row.name).unwrap_or_default();
    let (appid, name, custom) = (logic.get_appid(), logic.get_name(), logic.get_custom());
    CURRENT.with_borrow(|current| {
        use_it(&Settings {
            appid: &appid,
            name: &name,
            proton: &proton,
            build: current.protons.get(index).and_then(|slot| slot.build),
            options: &current.options,
            choices: &current.choices,
            custom: &custom,
        })
    })
}

fn save(ui: &MainWindow) {
    if chosen(ui).is_some_and(|slot| slot.missing) {
        set_status(ui, "games_proton_install_first", Mood::Bad);
        return;
    }
    if game_backup::blocked(ui) {
        return;
    }
    let key = if CURRENT.with_borrow(|current| current.from_optimize) { backup::AUTO_OPTIMIZE } else { backup::AUTO_PROTON };
    if proton_changed(ui) && (backup::automatic(key) || older(ui).is_some()) {
        game_backup::offer_change(ui);
    } else {
        proceed(ui);
    }
}

pub fn write(ui: &MainWindow) {
    if steam::running() {
        close_steam(ui);
    } else {
        apply(ui);
        back_to_mod(ui);
    }
}

pub fn proceed(ui: &MainWindow) {
    if steam::running() {
        ui.global::<GameSettingsLogic>().set_ask_steam(true);
    } else {
        apply(ui);
        back_to_mod(ui);
    }
}

fn close_steam(ui: &MainWindow) {
    ui.global::<GameSettingsLogic>().set_busy(true);
    set_status(ui, "games_steam_closing", Mood::Info);
    when_steam_closed(ui, |ui, closed| {
        ui.global::<GameSettingsLogic>().set_busy(false);
        if closed {
            apply(ui);
            restart_steam(ui);
            back_to_mod(ui);
        } else {
            set_status(ui, "games_steam_not_closed", Mood::Bad);
        }
    });
}

pub fn when_steam_closed(ui: &MainWindow, done: fn(&MainWindow, bool)) {
    if steam::shutdown().is_err() {
        done(ui, false);
        return;
    }
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let mut gone = 0;
        let closed = (0..STEAM_TRIES).any(|_| {
            std::thread::sleep(STEAM_POLL);
            gone = if steam::running() { 0 } else { gone + 1 };
            gone == STEAM_GONE
        });
        let _ = weak.upgrade_in_event_loop(move |ui| done(&ui, closed));
    });
}

fn restart_steam(ui: &MainWindow) {
    let key = if steam::start().is_ok() { "games_steam_restarting" } else { "games_steam_restart_failed" };
    append_status(ui, key);
}

fn back_to_mod(ui: &MainWindow) {
    let logic = ui.global::<GameSettingsLogic>();
    let good = logic.get_status_mood() == Mood::Good as i32;
    if good && CURRENT.with_borrow_mut(|current| std::mem::take(&mut current.from_mod)) {
        logic.set_open(false);
        mods::set_status(ui, logic.get_status().into(), Mood::Good);
    }
}

fn append_status(ui: &MainWindow, key: &str) {
    let logic = ui.global::<GameSettingsLogic>();
    logic.set_status(format!("{} {}", logic.get_status(), i18n::tr(key)).into());
}

fn apply(ui: &MainWindow) {
    let change = optimized_proton(ui);
    let proton_saved = !proton_changed(ui) || apply_proton(ui);
    let options_saved = apply_options(ui);
    if proton_saved && options_saved {
        set_status(ui, "games_saved", Mood::Good);
    } else {
        set_status(ui, "games_save_failed", Mood::Bad);
    }
    games_tab::check_states(ui);
    mods::refresh(ui);
    if proton_saved {
        proton_changed::show(ui, change.into_iter().collect());
    }
}

fn optimized_proton(ui: &MainWindow) -> Option<Change> {
    if !proton_changed(ui) || !CURRENT.with_borrow(|current| current.from_optimize) {
        return None;
    }
    let logic = ui.global::<GameSettingsLogic>();
    let name = |index: i32| logic.get_protons().row_data(index as usize).map(|row| row.name.to_string());
    Some(Change { appid: logic.get_appid().into(), name: logic.get_name().into(), from: name(logic.get_proton_active())?, to: name(logic.get_proton_index())? })
}

fn apply_proton(ui: &MainWindow) -> bool {
    let index = ui.global::<GameSettingsLogic>().get_proton_index();
    let saved = CURRENT.with_borrow(|current| {
        current.protons.get(index as usize).is_some_and(|slot| !slot.missing && steam_config::set_proton(&current.appid, slot.id.as_deref()))
    });
    if saved {
        show_protons(ui);
    }
    saved
}

fn apply_options(ui: &MainWindow) -> bool {
    let options = options(ui);
    let saved = CURRENT.with_borrow_mut(|current| {
        let saved = current.options == options || steam_config::set_launch_options(&current.appid, &options);
        if saved {
            current.options = options;
        }
        saved
    });
    show_final(ui);
    saved
}

pub fn set_status(ui: &MainWindow, key: &str, mood: Mood) {
    let logic = ui.global::<GameSettingsLogic>();
    logic.set_status(i18n::tr(key).replace("{name}", &logic.get_name()).into());
    logic.set_status_mood(mood as i32);
}
