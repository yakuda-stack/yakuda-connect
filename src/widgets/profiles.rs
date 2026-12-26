use crate::logic::config::settings;
use crate::logic::dashboard;
use crate::logic::profiles::pending::{self, Job};
use crate::logic::profiles::{lock, store};
use crate::logic::system::{i18n, log, restart, shell};
use crate::tabs::controls_tab;
use crate::{DashboardLogic, LockLogic, MainWindow, ProfileRow, ProfileWindow, ProfilesLogic};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::cell::RefCell;
use std::fs;
use std::io;
use std::path::PathBuf;

const OPEN_KEY: &str = "settings_open_profiles";
const SETTINGS_TAB: i32 = 6;

#[derive(Clone, Default)]
enum Task {
    #[default]
    Nothing,
    New,
    Rename(String),
    Copy(String),
    Import(PathBuf),
    Load(String),
    Delete(String),
    Reset,
}

thread_local! {
    static TASK: RefCell<Task> = const { RefCell::new(Task::Nothing) };
}

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<ProfilesLogic>();
    logic.set_open(settings::get(OPEN_KEY).as_deref() == Some("true"));
    logic.on_open_changed(|open| settings::set(OPEN_KEY, if open { "true" } else { "false" }));
    logic.set_autosave(store::autosave());
    logic.set_with_rules(store::with_rules());
    logic.on_autosave_changed(store::set_autosave);
    logic.on_with_rules_changed(store::set_with_rules);

    let weak = ui.as_weak();
    logic.on_save_active(move || {
        let Some(ui) = weak.upgrade() else { return; };
        save_active(&ui);
    });

    let weak = ui.as_weak();
    logic.on_pick(move |name| {
        let Some(ui) = weak.upgrade() else { return; };
        if store::active() != name.as_str() {
            ask_load(&ui, &name);
        }
    });

    let weak = ui.as_weak();
    logic.on_pick_none(move || {
        let Some(ui) = weak.upgrade() else { return; };
        store::set_active("");
        refresh(&ui);
    });

    let weak = ui.as_weak();
    logic.on_new_profile(move || {
        let Some(ui) = weak.upgrade() else { return; };
        ask_name(&ui, Task::New, "profiles_new_title", "profiles_new_text", "");
    });

    let weak = ui.as_weak();
    logic.on_rename(move |name| {
        let Some(ui) = weak.upgrade() else { return; };
        ask_name(&ui, Task::Rename(name.to_string()), "profiles_rename", "", &name);
    });

    let weak = ui.as_weak();
    logic.on_copy(move |name| {
        let Some(ui) = weak.upgrade() else { return; };
        ask_name(&ui, Task::Copy(name.to_string()), "profiles_copy", "", &store::free_name(&name));
    });

    let weak = ui.as_weak();
    logic.on_delete(move |name| {
        let Some(ui) = weak.upgrade() else { return; };
        open(&ui, Task::Delete(name.to_string()), ProfileWindow::Delete, &with_name("profiles_delete_title", &name), &i18n::tr("profiles_delete_text"));
    });

    let weak = ui.as_weak();
    logic.on_lock(move |name, on| {
        let Some(ui) = weak.upgrade() else { return; };
        set_lock(&ui, &name, on);
    });

    let weak = ui.as_weak();
    ui.global::<LockLogic>().on_unlock(move || {
        let Some(ui) = weak.upgrade() else { return; };
        set_lock(&ui, &store::active(), false);
    });

    let weak = ui.as_weak();
    logic.on_export(move |name| export(&weak, name.to_string()));

    let weak = ui.as_weak();
    logic.on_import(move || {
        let weak = weak.clone();
        std::thread::spawn(move || {
            let Some(file) = rfd::FileDialog::new().add_filter("JSON", &["json"]).pick_file() else { return; };
            let _ = weak.upgrade_in_event_loop(move |ui| import(&ui, file));
        });
    });

    let weak = ui.as_weak();
    logic.on_open_folder(move || {
        let Some(ui) = weak.upgrade() else { return; };
        let dir = store::dir();
        if fs::create_dir_all(&dir).is_err() || !shell::open_url(&dir.to_string_lossy()) {
            tell(&ui, i18n::tr("profiles_folder_failed"), true);
        }
    });

    let weak = ui.as_weak();
    logic.on_ask_reset(move || {
        let Some(ui) = weak.upgrade() else { return; };
        open(&ui, Task::Reset, ProfileWindow::Reset, &i18n::tr("reset_title"), "");
        let logic = ui.global::<ProfilesLogic>();
        logic.set_save_first(true);
        logic.set_warning(restart_warning(&ui).into());
    });

    let weak = ui.as_weak();
    logic.on_name_edited(move |name| {
        let Some(ui) = weak.upgrade() else { return; };
        ui.global::<ProfilesLogic>().set_name(name);
        check_name(&ui);
    });

    let weak = ui.as_weak();
    logic.on_confirm(move || {
        let Some(ui) = weak.upgrade() else { return; };
        confirm(&ui);
    });

    let weak = ui.as_weak();
    logic.on_cancel(move || {
        let Some(ui) = weak.upgrade() else { return; };
        close(&ui);
    });

    refresh(ui);
    show_outcome(ui);
}

pub fn shutdown() {
    let active = store::active();
    if active.is_empty() || !store::autosave() || lock::is_locked(&active) {
        return;
    }
    if let Err(err) = store::save(&active) {
        log::warn(format!("profile {active}: {err}"));
    }
}

fn refresh(ui: &MainWindow) {
    let logic = ui.global::<ProfilesLogic>();
    let active = store::active();
    let rows: Vec<ProfileRow> = store::all()
    .into_iter()
    .map(|entry| ProfileRow { active: entry.name == active, locked: lock::is_locked(&entry.name), name: entry.name.into(), saved: entry.saved.into() })
    .collect();
    logic.set_rows(ModelRc::new(VecModel::from(rows)));
    let locked = lock::is_locked(&active);
    let cover = ui.global::<LockLogic>();
    cover.set_text(with_name("lock_text", &active).into());
    cover.set_on(locked);
    logic.set_active(active.into());
}

fn set_lock(ui: &MainWindow, name: &str, on: bool) {
    let save = on && store::active() == name && !lock::is_locked(name);
    let result = if save { store::save(name) } else { Ok(()) }.and_then(|()| lock::set(name, on));
    report(ui, result, with_name(if on { "lock_closed" } else { "lock_opened" }, name));
}

fn show_outcome(ui: &MainWindow) {
    let Some(outcome) = pending::outcome() else { return; };
    let text = match (&outcome.job, &outcome.error) {
        (_, Some(err)) => failed(err),
        (Job::Load(name), None) => with_name("profiles_loaded", name),
        (Job::Reset, None) => i18n::tr("reset_done"),
    };
    tell(ui, text, outcome.error.is_some());
    if outcome.error.is_some() {
        ui.set_active_tab(SETTINGS_TAB);
    }
}

fn save_active(ui: &MainWindow) {
    let active = store::active();
    if active.is_empty() {
        ui.global::<ProfilesLogic>().invoke_new_profile();
        return;
    }
    report(ui, store::save(&active), with_name("profiles_saved", &active));
}

fn open(ui: &MainWindow, task: Task, window: ProfileWindow, title: &str, text: &str) {
    TASK.set(task);
    let logic = ui.global::<ProfilesLogic>();
    logic.set_title(title.into());
    logic.set_text(text.into());
    logic.set_warning("".into());
    logic.set_error("".into());
    logic.set_window(window);
}

fn close(ui: &MainWindow) {
    TASK.set(Task::Nothing);
    ui.global::<ProfilesLogic>().set_window(ProfileWindow::None);
}

fn ask_name(ui: &MainWindow, task: Task, title: &str, text: &str, name: &str) {
    ui.global::<ProfilesLogic>().set_name(name.into());
    let text = if text.is_empty() { String::new() } else { i18n::tr(text) };
    open(ui, task, ProfileWindow::Name, &i18n::tr(title), &text);
    check_name(ui);
}

fn check_name(ui: &MainWindow) {
    let logic = ui.global::<ProfilesLogic>();
    let name = logic.get_name().trim().to_string();
    let task = TASK.with_borrow(Task::clone);
    let known = store::exists(&name);
    let same = matches!(&task, Task::Rename(old) if *old == name);
    let overwrite = matches!(task, Task::New) && known;
    let hint = if name.is_empty() || same {
        String::new()
    } else if !store::valid_name(&name) {
        i18n::tr("profiles_name_invalid")
    } else if lock::is_locked(&name) {
        with_name("lock_profile", &name)
    } else if known {
        with_name("profiles_exists", &name)
    } else {
        String::new()
    };
    let button = match task {
        Task::New if known => "profiles_overwrite",
        Task::Rename(_) => "profiles_rename",
        Task::Copy(_) => "profiles_copy",
        Task::Import(_) => "profiles_import",
        _ => "profiles_save",
    };
    logic.set_name_hint(hint.into());
    logic.set_name_button(i18n::tr(button).into());
    logic.set_name_ok(store::valid_name(&name) && !same && (!known || overwrite) && !lock::is_locked(&name));
}

fn ask_load(ui: &MainWindow, name: &str) {
    let active = store::active();
    let mut text = i18n::tr("profiles_load_text");
    let mut warnings = Vec::new();
    let locked = lock::is_locked(&active);
    if !locked && !active.is_empty() && store::autosave() {
        text = format!("{text}\n{}", with_name("profiles_load_saved", &active));
    } else if !locked {
        warnings.push(i18n::tr("profiles_load_unsaved"));
    }
    warnings.push(restart_warning(ui));
    warnings.retain(|warning| !warning.is_empty());
    open(ui, Task::Load(name.into()), ProfileWindow::Load, &with_name("profiles_load_title", name), &text);
    ui.global::<ProfilesLogic>().set_warning(warnings.join("\n\n").into());
}

fn restart_warning(ui: &MainWindow) -> String {
    let mut lines = Vec::new();
    if ui.global::<DashboardLogic>().get_stop_with_app() && dashboard::is_running() {
        lines.push(i18n::tr("profiles_server_warning"));
    }
    if controls_tab::unsaved() > 0 {
        lines.push(i18n::tr("profiles_controls_warning"));
    }
    lines.join("\n\n")
}

fn confirm(ui: &MainWindow) {
    let logic = ui.global::<ProfilesLogic>();
    let name = logic.get_name().trim().to_string();
    match TASK.with_borrow(Task::clone) {
        Task::Nothing => {}
        Task::New => {
            let result = store::save(&name);
            if result.is_ok() {
                store::set_active(&name);
            }
            report(ui, result, with_name("profiles_saved", &name));
        }
        Task::Rename(old) => report(ui, store::rename(&old, &name), with_name("profiles_renamed", &name)),
        Task::Copy(old) => report(ui, store::copy(&old, &name), with_name("profiles_copied", &name)),
        Task::Import(file) => report(ui, store::import(&file, &name), with_name("profiles_imported", &name)),
        Task::Delete(old) => report(ui, store::delete(&old), with_name("profiles_deleted", &old)),
        Task::Load(name) => leave(ui, &Job::Load(name)),
        Task::Reset => {
            if store::active().is_empty() {
                store::set_active("");
            }
            if logic.get_save_first()
                && let Err(err) = store::save_complete(&store::free_name(&i18n::tr("reset_profile_name")))
            {
                logic.set_error(failed(&err.to_string()).into());
                return;
            }
            leave(ui, &Job::Reset);
        }
    }
}

fn leave(ui: &MainWindow, job: &Job) {
    match pending::request(job) {
        Ok(()) => restart::ask(),
        Err(err) => ui.global::<ProfilesLogic>().set_error(failed(&err.to_string()).into()),
    }
}

fn import(ui: &MainWindow, file: PathBuf) {
    let name = match store::name_in(&file) {
        Ok(name) => name,
        Err(err) if matches!(err.kind(), io::ErrorKind::InvalidData) => return tell(ui, i18n::tr("profiles_import_invalid"), true),
        Err(err) => return tell(ui, failed(&err.to_string()), true),
    };
    if store::exists(&name) {
        ask_name(ui, Task::Import(file), "profiles_import", "", &store::free_name(&name));
        return;
    }
    report(ui, store::import(&file, &name), with_name("profiles_imported", &name));
}

fn export(weak: &slint::Weak<MainWindow>, name: String) {
    let weak = weak.clone();
    std::thread::spawn(move || {
        let Some(target) = rfd::FileDialog::new().set_file_name(store::file_name(&name)).add_filter("JSON", &["json"]).save_file() else { return; };
        let result = store::export(&name, &target);
        let done = i18n::tr("profiles_exported").replace("{path}", &target.display().to_string());
        let _ = weak.upgrade_in_event_loop(move |ui| report(&ui, result, done));
    });
}

fn report(ui: &MainWindow, result: io::Result<()>, done: String) {
    close(ui);
    match result {
        Ok(()) => tell(ui, done, false),
        Err(err) => {
            log::warn(format!("profile: {err}"));
            tell(ui, failed(&err.to_string()), true);
        }
    }
    refresh(ui);
}

fn tell(ui: &MainWindow, text: String, bad: bool) {
    let logic = ui.global::<ProfilesLogic>();
    logic.set_status(text.into());
    logic.set_status_bad(bad);
    if bad {
        logic.set_open(true);
    }
}

fn failed(err: &str) -> String {
    i18n::tr("profiles_failed").replace("{err}", err)
}

fn with_name(key: &str, name: &str) -> String {
    i18n::tr(key).replace("{name}", name)
}
