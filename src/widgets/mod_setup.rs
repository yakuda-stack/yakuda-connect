use crate::logic::games::scan::{self, Game};
use crate::logic::autostart::process_watch;
use crate::logic::games::{backup, dead_space, my_games, prefix, steam_config};
use crate::logic::mods::list::{self, State, Step};
use crate::logic::mods::snapshot::{self, Reason, Snapshot};
use crate::logic::mods::{addons as extras, cpp_runtime, jedi, mod_updates, rearview, zip_mod};
use crate::logic::system::{i18n, shell};
use crate::logic::tools::{status, steam};
use crate::tabs::games_tab;
use crate::widgets::game_settings::{self, Mood};
use crate::widgets::{addons, game_backup, mods, vr_check};
use crate::{GameSettingsLogic, MainWindow, ModAction, ModSetupLogic, ModStep, OptimizeLogic, SnapshotRow};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::io;

const BEAT_SABER_EXE: &str = "Beat Saber.exe";
const OPTIONS: &str = "options";
const REMOVE: &str = "remove";
const RESTORE: &str = "restore";
const DELETE: &str = "delete";
const UNINSTALL: &str = "uninstall";

type Outcome = Result<String, &'static str>;

thread_local! {
    static CHOSEN: RefCell<String> = const { RefCell::new(String::new()) };
    static TASK: RefCell<Option<Task>> = const { RefCell::new(None) };
}

#[derive(Clone)]
struct Task {
    appid: String,
    kind: &'static str,
    id: String,
}

struct View {
    program: Option<String>,
    steps: Vec<Step>,
    ready: bool,
    removable: bool,
    old_exe: bool,
    before: Option<String>,
    snapshots: Vec<Snapshot>,
    version: String,
    update: Option<String>,
}

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<ModSetupLogic>();

    let weak = ui.as_weak();
    logic.on_show(move |appid| {
        let Some(ui) = weak.upgrade() else { return; };
        show(&ui, &appid);
    });

    let weak = ui.as_weak();
    logic.on_refresh(move || {
        let Some(ui) = weak.upgrade() else { return; };
        refresh(&ui);
    });

    let weak = ui.as_weak();
    logic.on_run(move |action| {
        let Some(ui) = weak.upgrade() else { return; };
        run(&ui, &action);
    });

    let weak = ui.as_weak();
    logic.on_ask_restore(move |id| {
        let Some(ui) = weak.upgrade() else { return; };
        CHOSEN.set(id.into());
        ask(&ui, RESTORE);
    });

    let weak = ui.as_weak();
    logic.on_ask_delete(move |id| {
        let Some(ui) = weak.upgrade() else { return; };
        CHOSEN.set(id.into());
        ask(&ui, DELETE);
    });

    let weak = ui.as_weak();
    logic.on_open_folder(move |id| {
        let Some(ui) = weak.upgrade() else { return; };
        if !snapshot::folder(&appid(&ui), &id).is_some_and(|dir| shell::open_url(&dir.to_string_lossy())) {
            mods::set_status(&ui, i18n::tr("games_folder_failed"), Mood::Bad);
        }
    });

    let weak = ui.as_weak();
    logic.on_answer(move |yes| {
        let Some(ui) = weak.upgrade() else { return; };
        answer(&ui, yes);
    });
}

pub fn show(ui: &MainWindow, appid: &str) {
    let Some(entry) = list::find(appid) else { return; };
    let logic = ui.global::<ModSetupLogic>();
    logic.set_appid(appid.into());
    let program = list::program(appid).map(|tool| tool.name.as_str()).unwrap_or_default();
    logic.set_name(if list::is_launcher(appid) { program.into() } else if entry.flat { i18n::tr("mods_popup_title").replace("{name}", &entry.name).into() } else { entry.name.as_str().into() });
    logic.set_program(program.into());
    logic.set_program_info("".into());
    logic.set_program_installed(false);
    logic.set_guided(entry.tool.is_none());
    logic.set_play_text(if entry.tool.is_some() { format!("▶ {program}").into() } else { i18n::tr("mods_play_btn").into() });
    logic.set_author(i18n::tr("mods_by").replace("{name}", &entry.author).into());
    logic.set_backups(!list::is_launcher(appid));
    logic.set_backup_info(i18n::tr(backup_info(appid)).into());
    logic.set_loaded(false);
    logic.set_ready(false);
    logic.set_differs(false);
    logic.set_optimizable(false);
    logic.set_removable(false);
    logic.set_old_exe(false);
    logic.set_proton_open(false);
    logic.set_settings(zip_mod::is(appid) || jedi::is(appid) || [dead_space::APPID, list::BEAT_SABER].contains(&appid));
    logic.set_updatable(zip_mod::is(appid));
    logic.set_version("".into());
    logic.set_update("".into());
    logic.set_cancellable(false);
    logic.set_steps(ModelRc::default());
    logic.set_snapshots(ModelRc::default());
    logic.set_status("".into());
    logic.set_ask("".into());
    logic.set_open(true);
    refresh(ui);
    addons::show(ui, appid);
}

pub fn update(ui: &MainWindow, appid: &str) {
    show(ui, appid);
    run(ui, "zip");
}

pub fn optimize(ui: &MainWindow, appid: &str) {
    let name = list::find(appid).map(|entry| entry.name.as_str()).unwrap_or_default();
    ui.global::<OptimizeLogic>().invoke_show(appid.into(), name.into());
}

pub fn show_restore(ui: &MainWindow, appid: &str, id: &str) {
    show(ui, appid);
    if snapshot::before(appid).as_deref() == Some(id) {
        ask(ui, REMOVE);
    } else {
        CHOSEN.set(id.into());
        ask(ui, RESTORE);
    }
}

pub fn refresh(ui: &MainWindow) {
    let appid = appid(ui);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let steps = list::steps(&appid);
        let program = list::program(&appid).map(status::detect).filter(|source| source.installed()).map(|source| source.label());
        let guided = list::has_setup(&appid);
        let ready = if guided { list::done(&steps) } else { program.is_some() };
        if ready && guided {
            let _ = snapshot::note_added(&appid);
        }
        let before = snapshot::before(&appid);
        let version = zip_mod::version(&appid);
        let view = View {
            update: mod_updates::of(&appid, &version).filter(|_| zip_mod::installed(&appid)),
            version,
            program,
            ready,
            removable: before.is_some(),
            old_exe: before.is_none() && appid == dead_space::APPID && dead_space::status().can_undo(),
            snapshots: snapshot::list(&appid),
            before,
            steps,
        };
        let _ = weak.upgrade_in_event_loop(move |ui| {
            if self::appid(&ui) == appid {
                show_view(&ui, &appid, view);
            }
        });
    });
}

fn show_view(ui: &MainWindow, appid: &str, view: View) {
    let logic = ui.global::<ModSetupLogic>();
    let changed = !logic.get_loaded() || logic.get_ready() != view.ready;
    let current = view.steps.iter().position(Step::blocks);
    let steps: Vec<ModStep> = view.steps.iter().enumerate().map(|(index, step)| step_row(step, current == Some(index))).collect();
    let snapshots: Vec<SnapshotRow> = view.snapshots.iter().map(|snapshot| snapshot_row(snapshot, view.before.as_ref() == Some(&snapshot.id))).collect();
    logic.set_steps(ModelRc::new(VecModel::from(steps)));
    logic.set_snapshots(ModelRc::new(VecModel::from(snapshots)));
    if let Some(entry) = list::find(appid) {
        let unknown = view.version.is_empty() && view.ready && zip_mod::is(appid);
        let version = if unknown { i18n::tr("mods_version_unknown") } else { view.version.clone() };
        let by = i18n::tr("mods_by").replace("{name}", &entry.author);
        logic.set_author(if version.is_empty() { by.into() } else { format!("{by} · {version}").into() });
    }
    logic.set_version(view.version.as_str().into());
    logic.set_update(view.update.unwrap_or_default().into());
    let shared = if jedi::is(appid) { i18n::tr("mods_program_shared") } else { String::new() };
    let info: Vec<String> = [view.program.clone().unwrap_or_default(), shared].into_iter().filter(|text| !text.is_empty()).collect();
    logic.set_program_installed(view.program.is_some());
    logic.set_program_info(if view.program.is_some() { info.join(" · ").into() } else { i18n::tr("mods_program_missing").into() });
    logic.set_ready(view.ready);
    logic.set_differs(list::differs(&view.steps));
    logic.set_optimizable(list::optimizable(&view.steps));
    logic.set_removable(view.removable);
    logic.set_old_exe(view.old_exe);
    logic.set_loaded(true);
    if changed {
        show_in_games(ui, appid, view.ready);
        mods::refresh_rows(ui);
    }
}

fn show_in_games(ui: &MainWindow, appid: &str, ready: bool) {
    let Some(entry) = list::find(appid) else { return; };
    if entry.tool.is_some() {
        games_tab::check_states(ui);
        return;
    }
    let own = my_games::from_steam().iter().any(|known| known == appid);
    if ready && !games_tab::has(appid) {
        let game = Game { appid: appid.into(), name: entry.name.clone() };
        scan::remember(&game);
        games_tab::add(ui, game);
    } else if !ready && !own && games_tab::has(appid) {
        scan::forget(appid);
        games_tab::remove(ui, appid);
    } else {
        games_tab::check_states(ui);
    }
}

fn step_row(step: &Step, current: bool) -> ModStep {
    let actions: Vec<ModAction> = step.actions.iter().map(|action| ModAction { key: (*action).into(), text: i18n::tr(&format!("mods_do_{}", action.replace([':', '-'], "_"))).into() }).collect();
    let detail = format!("{}_info", step.key);
    let text = i18n::tr(&detail);
    ModStep {
        text: i18n::tr(step.key).into(),
        detail: if text == detail { "".into() } else { text.into() },
        state: step.state as i32,
        current,
        actions: ModelRc::new(VecModel::from(actions)),
    }
}

fn snapshot_row(snapshot: &Snapshot, original: bool) -> SnapshotRow {
    let info = format!("{} · {}", game_backup::date(&snapshot.id), game_backup::amount(snapshot.files, snapshot.bytes));
    SnapshotRow { id: snapshot.id.as_str().into(), title: i18n::tr(reason_key(snapshot.reason)).into(), info: info.into(), original }
}

pub fn reason_key(reason: Reason) -> &'static str {
    match reason {
        Reason::Before => "mods_reason_before",
        Reason::Manual => "mods_reason_manual",
        Reason::Restore => "mods_reason_restore",
    }
}

fn run(ui: &MainWindow, action: &str) {
    let appid = appid(ui);
    let Some(entry) = list::find(&appid) else { return; };
    match action {
        "site" => {
            shell::open_url(&entry.site);
        }
        "guide" => {
            shell::open_url(&entry.guide);
        }
        "news" => {
            if let Some(page) = zip_mod::news_page(&appid) {
                shell::open_url(&page);
            }
        }
        "mod-page" => {
            shell::open_url(dead_space::MOD_PAGE);
        }
        "verify" => {
            ui.global::<ModSetupLogic>().set_ask("".into());
            shell::open_url(&format!("steam://validate/{appid}"));
        }
        "library" => {
            shell::open_url(&format!("steam://nav/games/details/{appid}"));
        }
        "cancel" => zip_mod::cancel(),
        "settings" => show_settings(ui, &appid, &entry.name, true),
        "settings-toggle" => show_settings(ui, &appid, &entry.name, !ui.global::<ModSetupLogic>().get_proton_open()),
        "play" if entry.tool.is_some() => mods::start_tool(ui, entry.tool.as_deref().unwrap_or_default()),
        "play" => vr_check::before_start(ui, &appid.clone(), &entry.name, move |ui| start(ui, &appid, &entry.name)),
        "start" => start(ui, &appid, &entry.name),
        "install" => {
            if let Some(tool) = list::program(&appid) {
                mods::install_tool(ui, &tool.key);
            }
        }
        UNINSTALL => ask(ui, UNINSTALL),
        "backup" => work(ui, "mods_backup_running", move || snapshot::create(&appid, Reason::Manual).map(|_| i18n::tr("mods_backup_done")).map_err(backup_error)),
        REMOVE => ask(ui, REMOVE),
        "undo-exe" => work_on_files(ui, "games_ds_undoing", || dead_space::undo().map(|()| i18n::tr("games_ds_undone"))),
        _ => first_backup(ui, &appid, action),
    }
}

fn show_settings(ui: &MainWindow, appid: &str, name: &str, open: bool) {
    if open {
        ui.global::<GameSettingsLogic>().invoke_load_game(appid.into(), name.into());
    }
    ui.global::<ModSetupLogic>().set_proton_open(open);
}

fn backup_info(appid: &str) -> &'static str {
    match appid {
        list::BEAT_SABER => "mods_backup_info_beat_saber",
        list::X4 => "mods_backup_info_x4",
        _ => "mods_backup_info",
    }
}

pub fn backup_error(err: io::Error) -> &'static str {
    if err.kind() == io::ErrorKind::NotFound { "mods_backup_empty" } else { "mods_backup_failed" }
}

fn start(ui: &MainWindow, appid: &str, name: &str) {
    match steam::start_game(appid) {
        Ok(()) => mods::set_status(ui, i18n::tr("games_starting").replace("{name}", name), Mood::Good),
        Err(err) => mods::set_status(ui, err, Mood::Bad),
    }
}

fn first_backup(ui: &MainWindow, appid: &str, action: &str) {
    if blocked(ui) {
        return;
    }
    let (appid, action) = (appid.to_string(), action.to_string());
    if !backup::automatic(backup::AUTO_MODS) {
        act(ui, &appid, &action);
        return;
    }
    mods::set_busy(ui, true);
    mods::set_status(ui, i18n::tr("mods_backup_running"), Mood::Info);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let saved = changed_already(&appid) || snapshot::begin(&appid).is_ok();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            mods::set_busy(&ui, false);
            if saved {
                mods::set_status(&ui, String::new(), Mood::Info);
                act(&ui, &appid, &action);
            } else {
                mods::set_status(&ui, i18n::tr("mods_backup_failed"), Mood::Bad);
            }
        });
    });
}

fn changed_already(appid: &str) -> bool {
    if snapshot::before(appid).is_some() {
        return false;
    }
    if zip_mod::is(appid) {
        return zip_mod::installed(appid);
    }
    if appid == dead_space::APPID {
        let status = dead_space::status();
        return status.mod_installed || status.exe == dead_space::Exe::Prepared;
    }
    jedi::steps(appid).last().is_some_and(|step| step.state == State::Done)
}

fn act(ui: &MainWindow, appid: &str, action: &str) {
    match action {
        OPTIONS => ask(ui, OPTIONS),
        list::OPTIMIZE => optimize(ui, appid),
        "setup-file" => pick_setup(ui),
        "zip" => install_zip(ui, appid),
        "mono" => install_mono(ui),
        "runtime" => install_runtime(ui, appid),
        "prepare" => {
            if terminal_ready(ui) {
                work_on_files(ui, "games_ds_running", || dead_space::prepare().map(|()| i18n::tr("games_ds_prepared")));
            }
        }
        _ => {
            if let Some(key) = action.strip_prefix("tool:") {
                mods::install_tool(ui, key);
            }
        }
    }
}

fn install_zip(ui: &MainWindow, appid: &str) {
    let appid = appid.to_string();
    let weak = ui.as_weak();
    let again = zip_mod::installed(&appid);
    let tip = appid == zip_mod::CYBERPUNK && !again;
    ui.global::<ModSetupLogic>().set_cancellable(true);
    work_on_files(ui, "mods_zip_searching", move || {
        let report = |percent: u64| {
            let _ = weak.upgrade_in_event_loop(move |ui| mods::set_status(&ui, i18n::tr("mods_zip_loading").replace("{n}", &percent.to_string()), Mood::Info));
        };
        let result = zip_mod::install(&appid, &report);
        let show_tip = tip && result.is_ok();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<ModSetupLogic>();
            logic.set_cancellable(false);
            logic.set_cyberpunk_tip(show_tip);
        });
        if again {
            return result.map(|()| i18n::tr("mods_update_done").replace("{version}", &zip_mod::version(&appid)));
        }
        result.map(|()| i18n::tr(if appid == zip_mod::CYBERPUNK { "mods_zip_done_cyberpunk" } else { "mods_zip_done" }))
    });
}

fn pick_setup(ui: &MainWindow) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let Some(file) = rfd::FileDialog::new().add_filter("Setup (.exe)", &["exe"]).pick_file() else { return; };
        let _ = weak.upgrade_in_event_loop(move |ui| {
            work_on_files(&ui, "mods_setup_running", move || dead_space::run_setup(&file).map(|()| i18n::tr("mods_setup_done")));
        });
    });
}

fn install_mono(ui: &MainWindow) {
    let Some(command) = dead_space::mono_command() else { return; };
    if terminal_ready(ui) {
        work(ui, "games_ds_mono_running", move || {
            shell::run_in_terminal(&command);
            if dead_space::status().mono { Ok(i18n::tr("games_ds_mono_done")) } else { Err("games_ds_mono_failed") }
        });
    }
}

fn install_runtime(ui: &MainWindow, appid: &str) {
    let appid = appid.to_string();
    if terminal_ready(ui) {
        work_on_files(ui, "mods_runtime_running", move || cpp_runtime::install(&appid).map(|()| i18n::tr("mods_runtime_done")));
    }
}

fn ask(ui: &MainWindow, kind: &'static str) {
    if kind != DELETE && blocked(ui) {
        return;
    }
    let appid = appid(ui);
    let name = list::find(&appid).map(|entry| entry.name.as_str()).unwrap_or_default();
    let mut text = i18n::tr(&format!("mods_ask_{kind}"));
    if kind == REMOVE {
        let added = snapshot::added(&appid);
        text = match text.split_once('\n') {
            Some((_, rest)) if added == 0 => rest.into(),
            _ => text.replace("{n}", &added.to_string()),
        };
    }
    if kind == REMOVE && jedi::is(&appid) {
        text = format!("{text}\n\n{}", i18n::tr("mods_ask_remove_jkxrl"));
    }
    let program = list::program(&appid).map(|tool| tool.name.as_str()).unwrap_or_default();
    if kind == UNINSTALL {
        text = [i18n::tr("mods_ask_uninstall"), uninstall_note(&appid)].join("\n\n").trim_end().replace("{name}", program);
    }
    if kind == DELETE && snapshot::before(&appid) == Some(CHOSEN.with_borrow(String::clone)) {
        text = i18n::tr("mods_ask_delete_original");
    }
    if kind == RESTORE && !list::has_setup(&appid) {
        text = i18n::tr("mods_ask_restore_saves");
    }
    if changes_steam(kind, &appid) && steam::running() {
        text = format!("{text}\n\n{}", i18n::tr("mods_ask_steam"));
    }
    let logic = ui.global::<ModSetupLogic>();
    logic.set_ask_title(i18n::tr(&format!("mods_ask_{kind}_title")).replace("{name}", if kind == UNINSTALL { program } else { name }).into());
    logic.set_ask_text(text.into());
    logic.set_ask_button(i18n::tr(&format!("mods_ask_{kind}_btn")).into());
    logic.set_ask(kind.into());
}

fn changes_steam(kind: &str, appid: &str) -> bool {
    kind != DELETE && kind != UNINSTALL && list::has_setup(appid)
}

fn uninstall_note(appid: &str) -> String {
    if appid == list::BEAT_SABER {
        return i18n::tr("mods_ask_uninstall_beat_saber");
    }
    if appid == list::X4 {
        return i18n::tr("mods_ask_uninstall_x4");
    }
    let games: Vec<&str> = jedi::in_use().into_iter().filter_map(list::find).map(|entry| entry.name.as_str()).collect();
    if games.is_empty() { String::new() } else { i18n::tr("mods_ask_uninstall_jedi").replace("{games}", &games.join(", ")) }
}

fn answer(ui: &MainWindow, yes: bool) {
    let logic = ui.global::<ModSetupLogic>();
    let asked = logic.get_ask();
    logic.set_ask("".into());
    let Some(kind) = [OPTIONS, REMOVE, RESTORE, DELETE, UNINSTALL].into_iter().find(|kind| asked == *kind).filter(|_| yes) else { return; };
    let task = Task { appid: appid(ui), kind, id: CHOSEN.with_borrow(String::clone) };
    if kind == DELETE {
        work(ui, "mods_deleting", move || snapshot::delete_original(&task.appid, &task.id).map(|()| i18n::tr("games_backup_removed")).map_err(|_| "games_backup_remove_failed"));
        return;
    }
    if blocked(ui) {
        return;
    }
    if kind == UNINSTALL {
        if let Some(tool) = list::program(&task.appid) {
            mods::remove_tool(ui, &tool.key);
        }
        return;
    }
    if !changes_steam(kind, &task.appid) || !steam::running() {
        work(ui, "mods_working", move || change(&task));
        return;
    }
    TASK.set(Some(task));
    mods::set_busy(ui, true);
    mods::set_status(ui, i18n::tr("games_steam_closing"), Mood::Info);
    game_settings::when_steam_closed(ui, |ui, closed| {
        mods::set_busy(ui, false);
        let Some(task) = TASK.take() else { return; };
        if closed {
            work(ui, "mods_working", move || {
                let result = change(&task);
                let restart = if steam::start().is_ok() { "games_steam_restarting" } else { "games_steam_restart_failed" };
                result.map(|text| format!("{text} {}", i18n::tr(restart)))
            });
        } else {
            mods::set_status(ui, i18n::tr("games_steam_not_closed"), Mood::Bad);
        }
    });
}

fn change(task: &Task) -> Outcome {
    let appid = &task.appid;
    match task.kind {
        OPTIONS => {
            let options = jedi::options(appid).ok_or("mods_options_failed")?;
            if steam_config::set_launch_options(appid, &options) { Ok(i18n::tr("mods_options_done")) } else { Err("mods_options_failed") }
        }
        RESTORE => {
            if backup::automatic(backup::AUTO_MODS)
                && let Err(err) = snapshot::create(appid, Reason::Restore)
                && err.kind() != io::ErrorKind::NotFound
            {
                return Err("mods_backup_failed");
            }
            snapshot::restore(appid, &task.id).map_err(|_| "mods_restore_failed")?;
            if !list::has_setup(appid) || snapshot::restore_settings(appid, &task.id) { Ok(i18n::tr("mods_restore_done")) } else { Err("mods_settings_failed") }
        }
        _ => {
            let before = snapshot::before(appid).ok_or("mods_remove_failed")?;
            if extras::known(appid, rearview::KEY) {
                extras::remove(appid, rearview::KEY)?;
            }
            let changed = snapshot::remove_mod(appid).map_err(|_| "mods_remove_failed")?;
            if !snapshot::restore_settings(appid, &before) {
                return Err("mods_settings_failed");
            }
            snapshot::forget_mod(appid);
            Ok(i18n::tr(if changed == 0 { "mods_remove_done" } else { "mods_remove_check" }).replace("{n}", &changed.to_string()))
        }
    }
}

fn work_on_files(ui: &MainWindow, running: &str, job: impl FnOnce() -> Outcome + Send + 'static) {
    if !blocked(ui) {
        work(ui, running, job);
    }
}

fn work(ui: &MainWindow, running: &str, job: impl FnOnce() -> Outcome + Send + 'static) {
    mods::set_busy(ui, true);
    mods::set_status(ui, i18n::tr(running), Mood::Info);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let result = job();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            mods::set_busy(&ui, false);
            match result {
                Ok(text) => mods::set_status(&ui, text, Mood::Good),
                Err(key) => mods::set_status(&ui, i18n::tr(key), Mood::Bad),
            }
            mods::refresh(&ui);
        });
    });
}

fn terminal_ready(ui: &MainWindow) -> bool {
    let ready = shell::terminal_available();
    if !ready {
        mods::set_status(ui, i18n::tr("tools_no_terminal"), Mood::Bad);
    }
    ready
}

fn blocked(ui: &MainWindow) -> bool {
    let appid = appid(ui);
    let running = prefix::game_running(&appid) || (appid == list::BEAT_SABER && process_watch::command_lines().iter().any(|line| line.contains(BEAT_SABER_EXE)));
    if running {
        let name = list::find(&appid).map(|entry| entry.name.as_str()).unwrap_or_default();
        mods::set_status(ui, i18n::tr("games_still_running").replace("{name}", name), Mood::Bad);
    }
    running
}

fn appid(ui: &MainWindow) -> String {
    let appid: SharedString = ui.global::<ModSetupLogic>().get_appid();
    appid.into()
}
