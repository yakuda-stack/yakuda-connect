use crate::logic::autostart::apps::{self, App};
use crate::logic::autostart::file_cmd::{self, FileCmd};
use crate::logic::autostart::{icon_find, tool_match};
use crate::logic::autostart::picker::{self, Candidate, Origin};
use crate::logic::autostart::{kill_suggest, runner, watcher};
use crate::logic::config::settings;
use crate::logic::system::{i18n, shell};
use crate::logic::tools::{catalog, launch, status};
use crate::tabs::dashboard_tab;
use crate::widgets::autostart_rules;
use crate::{AutostartRow, DashboardLogic, MainWindow, PickerGroup, PickerRow};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

const OPEN_KEY: &str = "dashboard_autostart_open";
const PICKER_GROUPS_OPEN: [bool; 3] = [true, false, false];

static CANDIDATES: Mutex<Vec<Candidate>> = Mutex::new(Vec::new());
static PICKER_GROUPS: Mutex<[bool; 3]> = Mutex::new(PICKER_GROUPS_OPEN);

fn lock_candidates() -> MutexGuard<'static, Vec<Candidate>> {
    CANDIDATES.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn lock_picker_groups() -> MutexGuard<'static, [bool; 3]> {
    PICKER_GROUPS.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<DashboardLogic>();
    logic.set_autostart_open(settings::get(OPEN_KEY).as_deref() != Some("false"));
    show_settings(ui);
    logic.set_autostart_start_delay(watcher::start_delay() as i32);
    logic.set_autostart_gap(watcher::gap() as i32);
    watch(ui);
    autostart_rules::setup(ui);

    logic.on_autostart_external_toggled(watcher::set_external_enabled);

    logic.on_autostart_stop_on_disconnect_toggled(watcher::set_stop_on_disconnect_enabled);

    logic.on_autostart_restart_poweroff_toggled(watcher::set_restart_on_poweroff_enabled);

    logic.on_autostart_start_delay_changed(|secs| watcher::set_start_delay(secs.max(0) as u64));

    logic.on_autostart_gap_changed(|secs| watcher::set_gap(secs.max(0) as u64));

    let weak = ui.as_weak();
    logic.on_autostart_timing_reset(move || {
        let Some(ui) = weak.upgrade() else { return; };
        watcher::reset_timing();
        let logic = ui.global::<DashboardLogic>();
        logic.set_autostart_start_delay(watcher::start_delay() as i32);
        logic.set_autostart_gap(watcher::gap() as i32);
    });

    logic.on_autostart_open_changed(|open| {
        settings::set(OPEN_KEY, if open { "true" } else { "false" });
    });

    let weak = ui.as_weak();
    logic.on_autostart_add(move || {
        let Some(ui) = weak.upgrade() else { return; };
        let mut list = apps::load();
        list.push(App::default());
        save(&ui, &list);
        show_apps(&ui);
    });

    let weak = ui.as_weak();
    logic.on_autostart_remove(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        let mut list = apps::load();
        if (index as usize) < list.len() {
            list.remove(index as usize);
            save(&ui, &list);
        }
        show_apps(&ui);
    });

    let weak = ui.as_weak();
    logic.on_autostart_app_toggled(move |index, on| {
        let Some(ui) = weak.upgrade() else { return; };
        let mut list = apps::load();
        if let Some(app) = list.get_mut(index as usize) {
            app.enabled = on;
            save(&ui, &list);
        }
        show_apps(&ui);
    });

    let weak = ui.as_weak();
    logic.on_autostart_app_run(move |index| {
        let Some(app) = apps::load().into_iter().nth(index as usize) else { return; };
        let weak = weak.clone();
        std::thread::spawn(move || {
            let group = runner::app_group(&app);
            watcher::forget_retry(&group);
            if runner::group_running(&group) {
                runner::stop_group(&group);
            } else {
                runner::start_group(&group, std::slice::from_ref(&app));
            }
            let _ = weak.upgrade_in_event_loop(|ui| refresh(&ui));
        });
    });

    let weak = ui.as_weak();
    logic.on_autostart_edited(move |index, cmd| {
        let Some(ui) = weak.upgrade() else { return; };
        let mut list = apps::load();
        if let Some(app) = list.get_mut(index as usize) {
            app.set_cmd(&cmd);
            save(&ui, &list);
        }
    });

    let weak = ui.as_weak();
    logic.on_autostart_save(move |index, name, cmd, debug, kill, icon| {
        let Some(ui) = weak.upgrade() else { return; };
        let mut list = apps::load();
        let slot = (index.max(0) as usize).min(list.len());
        if slot == list.len() {
            list.push(App::default());
        }
        list[slot].set_all(&name, &cmd, debug, &kill);
        list[slot].instant = ui.global::<DashboardLogic>().get_autostart_edit_instant();
        list[slot].icon = if icon.is_empty() { auto_icon(&list[slot].cmd) } else { icon.to_string() };
        save(&ui, &list);
        show_apps(&ui);
    });

    let weak = ui.as_weak();
    logic.on_autostart_add_picked(move |name, cmd, debug, icon| {
        let Some(ui) = weak.upgrade() else { return; };
        let mut list = apps::load();
        let mut app = App::default();
        app.set_all(&name, &cmd, debug, "");
        app.icon = if icon.is_empty() { auto_icon(&app.cmd) } else { icon.to_string() };
        list.push(app);
        save(&ui, &list);
        show_apps(&ui);
    });

    let weak = ui.as_weak();
    logic.on_autostart_pick_icon(move || {
        let weak = weak.clone();
        std::thread::spawn(move || {
            let Some(path) = rfd::FileDialog::new()
            .add_filter(i18n::tr("dashboard_autostart_icon_filter"), &icon_find::PICK_TYPES)
            .pick_file()
            else {
                return;
            };
            let Ok(stored) = icon_find::store(&path) else {
                return;
            };
            let _ = weak.upgrade_in_event_loop(move |ui| show_edit_icon(&ui, Some(&stored)));
        });
    });

    let weak = ui.as_weak();
    logic.on_autostart_auto_icon(move |cmd| {
        let Some(ui) = weak.upgrade() else { return; };
        let path = icon_find::for_command(&cmd);
        show_edit_icon(&ui, path.as_deref());
    });
    logic.on_autostart_kill_suggestion(|cmd| kill_suggest::suggest(&cmd).into());

    let weak = ui.as_weak();
    logic.on_autostart_pick_file(move || {
        let weak = weak.clone();
        std::thread::spawn(move || {
            let Some(path) = rfd::FileDialog::new().pick_file() else { return; };
            let _ = weak.upgrade_in_event_loop(move |ui| use_file(&ui, &path));
        });
    });

    let weak = ui.as_weak();
    logic.on_autostart_make_executable(move |path| {
        let Some(ui) = weak.upgrade() else { return; };
        make_executable(&ui, Path::new(path.as_str()));
    });

    let weak = ui.as_weak();
    logic.on_autostart_picker_opened(move || {
        let Some(ui) = weak.upgrade() else { return; };
        *lock_picker_groups() = PICKER_GROUPS_OPEN;
        load_candidates(&ui);
    });

    let weak = ui.as_weak();
    logic.on_autostart_picker_search_changed(move |text| {
        let Some(ui) = weak.upgrade() else { return; };
        show_candidates(&ui, &text);
    });

    let weak = ui.as_weak();
    logic.on_autostart_picker_group_toggled(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        if let Some(open) = lock_picker_groups().get_mut(index as usize) {
            *open = !*open;
        }
        let search = ui.global::<DashboardLogic>().get_autostart_picker_search();
        show_candidates(&ui, &search);
    });

    let weak = ui.as_weak();
    logic.on_autostart_toggle(move || {
        let Some(ui) = weak.upgrade() else { return; };
        toggle(&ui);
    });
}

pub fn show_settings(ui: &MainWindow) {
    show_apps(ui);
    fill_missing_icons(ui);
    let logic = ui.global::<DashboardLogic>();
    logic.set_autostart_external(watcher::external_enabled());
    logic.set_autostart_stop_on_disconnect(watcher::stop_on_disconnect_enabled());
    logic.set_autostart_restart_poweroff(watcher::restart_on_poweroff_enabled());
}

fn watch(ui: &MainWindow) {
    let weak = ui.as_weak();
    watcher::spawn(move |key| {
        let _ = weak.upgrade_in_event_loop(move |ui| {
            ui.global::<DashboardLogic>().set_autostart_status(i18n::tr(key).into());
            if key == watcher::POWEROFF_KEY {
                dashboard_tab::restart(&ui);
            }
            refresh(&ui);
        });
    });
}

pub fn refresh(ui: &MainWindow) {
    ui.global::<DashboardLogic>().set_autostart_running(runner::any_running());
    show_apps(ui);
    autostart_rules::refresh(ui);
}

pub fn add_tool(ui: &MainWindow, key: &'static str) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let Some(tool) = catalog::find(key) else { return; };
        let Some(cmd) = launch::command_line(tool, &status::detect(tool)) else { return; };
        let icon = auto_icon(&cmd);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let mut list = apps::load();
            if apps::add(&mut list, &tool.name, &cmd, icon) {
                save(&ui, &list);
                show_apps(&ui);
            }
        });
    });
}

pub fn shutdown() {
    runner::stop_everything();
}

fn show_apps(ui: &MainWindow) {
    let rows: Vec<AutostartRow> = apps::load()
    .into_iter()
    .map(|app| {
        let icon = load_icon((!app.icon.is_empty()).then(|| Path::new(&app.icon)));
        let running = runner::group_running(&runner::app_group(&app));
        AutostartRow {
            enabled: app.enabled,
            running,
            instant: app.instant,
            name: app.name.into(),
         cmd: app.cmd.into(),
         debug: app.debug,
         kill: app.kill.into(),
         has_icon: icon.is_some(),
         icon: icon.unwrap_or_default(),
         icon_path: app.icon.into(),
        }
    })
    .collect();
    ui.global::<DashboardLogic>().set_autostart_apps(ModelRc::new(VecModel::from(rows)));
}

fn fill_missing_icons(ui: &MainWindow) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let mut list = apps::load();
        let mut changed = false;
        for app in list.iter_mut().filter(|app| !app.cmd.trim().is_empty() && !Path::new(&app.icon).is_file()) {
            let icon = auto_icon(&app.cmd);
            if icon != app.icon {
                app.icon = icon;
                changed = true;
            }
        }
        if !changed {
            return;
        }
        let _ = weak.upgrade_in_event_loop(move |ui| {
            save(&ui, &list);
            show_apps(&ui);
        });
    });
}

pub fn auto_icon(cmd: &str) -> String {
    icon_find::for_command(cmd).map(|path| path.display().to_string()).unwrap_or_default()
}

fn show_edit_icon(ui: &MainWindow, path: Option<&Path>) {
    let logic = ui.global::<DashboardLogic>();
    let image = load_icon(path);
    logic.set_autostart_edit_icon(path.map(|path| path.display().to_string()).unwrap_or_default().into());
    logic.set_autostart_edit_has_icon(image.is_some());
    logic.set_autostart_edit_icon_image(image.unwrap_or_default());
}

fn load_candidates(ui: &MainWindow) {
    ui.global::<DashboardLogic>().set_autostart_picker_loading(true);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        *lock_candidates() = picker::all();
        let _ = weak.upgrade_in_event_loop(|ui| {
            let logic = ui.global::<DashboardLogic>();
            logic.set_autostart_picker_loading(false);
            let search = logic.get_autostart_picker_search();
            show_candidates(&ui, &search);
        });
    });
}

fn show_candidates(ui: &MainWindow, search: &str) {
    let needle = search.trim().to_lowercase();
    let open = *lock_picker_groups();
    let candidates = lock_candidates();
    let hits: Vec<&Candidate> = candidates
    .iter()
    .filter(|c| needle.is_empty() || c.name.to_lowercase().contains(&needle) || c.cmd.to_lowercase().contains(&needle))
    .collect();
    let groups: Vec<PickerGroup> = Origin::ALL
    .iter()
    .filter_map(|origin| {
        let in_group: Vec<&Candidate> = hits.iter().copied().filter(|c| c.origin == *origin).collect();
        if in_group.is_empty() {
            return None;
        }
        let is_open = if needle.is_empty() { open[origin.index()] } else { true };
        let rows: Vec<PickerRow> = if is_open { in_group.iter().map(|c| picker_row(c)).collect() } else { Vec::new() };
        Some(PickerGroup {
            title: i18n::tr(origin.key()).into(),
             count: in_group.len() as i32,
             open: is_open,
             index: origin.index() as i32,
             rows: ModelRc::new(VecModel::from(rows)),
        })
    })
    .collect();
    let found = hits.len();
    drop(candidates);
    let logic = ui.global::<DashboardLogic>();
    logic.set_autostart_picker_count(found as i32);
    logic.set_autostart_picker_groups(ModelRc::new(VecModel::from(groups)));
}

fn picker_row(c: &Candidate) -> PickerRow {
    let icon = load_icon(c.icon.as_deref());
    PickerRow {
        name: c.name.clone().into(),
        cmd: c.cmd.clone().into(),
        icon_path: c.icon.as_ref().map(|path| path.display().to_string()).unwrap_or_default().into(),
        has_icon: icon.is_some(),
        icon: icon.unwrap_or_default(),
        terminal: c.terminal,
        header: Default::default(),
    }
}

pub fn load_icon(path: Option<&Path>) -> Option<slint::Image> {
    path.and_then(|path| slint::Image::load_from_path(path).ok())
}

fn use_file(ui: &MainWindow, path: &Path) {
    let logic = ui.global::<DashboardLogic>();
    if logic.get_autostart_edit_name().is_empty() {
        let name = tool_match::display_name(&shell::quote_if_needed(&path.display().to_string()));
        logic.set_autostart_edit_name(name.into());
    }
    logic.set_autostart_edit_chmod_error(Default::default());
    match file_cmd::for_file(path) {
        FileCmd::Ready(cmd) => {
            logic.set_autostart_edit_cmd(cmd.into());
            logic.set_autostart_edit_chmod(Default::default());
        }
        FileCmd::NeedsExec => {
            let text = path.display().to_string();
            logic.set_autostart_edit_cmd(shell::quote_if_needed(&text).into());
            logic.set_autostart_edit_chmod(text.into());
        }
    }
}

fn make_executable(ui: &MainWindow, path: &Path) {
    let logic = ui.global::<DashboardLogic>();
    match file_cmd::make_executable(path) {
        Ok(()) => logic.set_autostart_edit_chmod(Default::default()),
        Err(err) => logic.set_autostart_edit_chmod_error(i18n::tr("dashboard_autostart_chmod_failed").replace("{err}", &err).into()),
    }
}

fn save(ui: &MainWindow, list: &[App]) {
    let status = match apps::save(list) {
        Ok(()) => String::new(),
        Err(err) => i18n::tr("dashboard_autostart_save_failed").replace("{err}", &err),
    };
    ui.global::<DashboardLogic>().set_autostart_status(status.into());
}

fn toggle(ui: &MainWindow) {
    let logic = ui.global::<DashboardLogic>();
    let starting = !logic.get_autostart_running();
    logic.set_autostart_busy(true);

    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let text = if starting {
            let count = runner::start_all(&apps::load());
            i18n::tr("dashboard_autostart_started").replace("{n}", &count.to_string())
        } else {
            runner::stop_all();
            i18n::tr("dashboard_autostart_stopped")
        };
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<DashboardLogic>();
            logic.set_autostart_busy(false);
            logic.set_autostart_status(text.into());
            refresh(&ui);
        });
    });
}
