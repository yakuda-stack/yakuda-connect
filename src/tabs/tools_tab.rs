use crate::logic::config::online;
use crate::logic::games::games_list;
use crate::logic::mods::mods_list;
use crate::logic::profiles::lock;
use crate::logic::system::{i18n, shell};
use crate::logic::tools::catalog::{self, Tool};
use crate::logic::tools::icons;
use crate::logic::tools::install::{self, Job, Method};
use crate::logic::tools::launch;
use crate::logic::tools::obsolete::{self, Found};
use crate::logic::tools::status::{self, Source};
use crate::logic::tools::{external, online_list, updates};
use crate::tabs::games_tab;
use crate::widgets::{add_tool, submit};
use crate::{MainWindow, SettingsLogic, ToolRow, ToolsLogic, UpdateRow};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
const TOOLS_TAB: i32 = 3;
const LIST_WAIT: Duration = Duration::from_millis(200);

static SCANNING: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);
static UPDATES_CHECKED: AtomicBool = AtomicBool::new(false);
static ICONS_FETCHED: AtomicBool = AtomicBool::new(false);
static PENDING: Mutex<Option<Pending>> = Mutex::new(None);
static OBSOLETE: Mutex<Vec<Found>> = Mutex::new(Vec::new());

enum Pending {
    Install(String, i32),
    Replace(String, i32),
}

#[derive(Clone, Copy)]
enum Task {
    Install,
    Update,
    Remove,
}

impl Task {
    fn result_key(self, installed: bool) -> &'static str {
        match (self, installed) {
            (Task::Install, true) => "tools_install_done",
            (Task::Install, false) => "tools_install_failed",
            (Task::Update, true) => "tools_update_done",
            (Task::Update, false) => "tools_update_failed",
            (Task::Remove, false) => "tools_remove_done",
            (Task::Remove, true) => "tools_remove_failed",
        }
    }
}

//filter and search
struct Filter {
    search: String,
    category: Option<String>,
    status: i32,
}

impl Filter {
    fn from_ui(ui: &MainWindow) -> Filter {
        let logic = ui.global::<ToolsLogic>();
        let index = logic.get_category_index();
        Filter {
            search: logic.get_search().trim().to_lowercase(),
            category: (index > 0).then(|| category_keys().get(index as usize - 1).cloned()).flatten(),
            status: logic.get_status_index(),
        }
    }

    fn matches(&self, tool: &Tool) -> bool {
        if self.category.as_ref().is_some_and(|category| *category != tool.category) {
            return false;
        }
        let source = status::cached(&tool.key);
        let installed = source.as_ref().is_some_and(Source::installed);
        let status_ok = match self.status {
            1 => installed,
            2 => source.is_some() && !installed,
            3 => updates::available(&tool.key).is_some(),
            _ => true,
        };
        if !status_ok {
            return false;
        }
        if self.search.is_empty() {
            return true;
        }
        [tool.name.as_str(), tool.key.as_str(), tool.pkg.as_str(), tool.desc(), &category_label(&tool.category)]
        .iter()
        .any(|text| text.to_lowercase().contains(&self.search))
    }
}
//Seach end

pub fn setup(ui: &MainWindow) {
    check_obsolete(ui);
    check_list(ui);
    add_tool::setup(ui);
    submit::setup(ui);

    let weak = ui.as_weak();
    ui.global::<ToolsLogic>().on_obsolete_answer(move |answer| {
        let Some(ui) = weak.upgrade() else { return; };
        obsolete_answer(&ui, answer);
    });

    let weak = ui.as_weak();
    ui.global::<ToolsLogic>().on_show_tools(move || {
        let Some(ui) = weak.upgrade() else { return; };
        show_tools(&ui);
        scan_status(&ui);
    });

    let weak = ui.as_weak();
    ui.global::<ToolsLogic>().on_refresh_tools(move || {
        let Some(ui) = weak.upgrade() else { return; };
        UPDATES_CHECKED.store(false, Ordering::SeqCst);
        scan_status(&ui);
    });

    let weak = ui.as_weak();
    ui.global::<ToolsLogic>().on_filter_changed(move || {
        let Some(ui) = weak.upgrade() else { return; };
        show_tools(&ui);
    });

    let weak = ui.as_weak();
    ui.global::<ToolsLogic>().on_start_tool(move |key| {
        let Some(ui) = weak.upgrade() else { return; };
        start_tool(&ui, &key);
    });

    ui.global::<ToolsLogic>().on_open_link(|key| {
        if let Some(tool) = catalog::find(&key) {
            shell::open_url(&tool.link);
        }
    });

    let weak = ui.as_weak();
    ui.global::<ToolsLogic>().on_install_tool(move |key, index| {
        let Some(ui) = weak.upgrade() else { return; };
        install_tool(&ui, &key, index, false);
    });

    let weak = ui.as_weak();
    ui.global::<ToolsLogic>().on_notice_accepted(move || {
        let Some(ui) = weak.upgrade() else { return; };
        let pending = PENDING.lock().unwrap_or_else(|p| p.into_inner()).take();
        match pending {
            Some(Pending::Install(key, index)) => install_tool(&ui, &key, index, true),
                                                 Some(Pending::Replace(key, index)) => replace_tool(&ui, &key, index),
                                                 None => {}
        }
    });

    let weak = ui.as_weak();
    ui.global::<ToolsLogic>().on_replace_tool(move |key, index| {
        let Some(ui) = weak.upgrade() else { return; };
        ask_replace(&ui, &key, index);
    });

    let weak = ui.as_weak();
    ui.global::<ToolsLogic>().on_update_tool(move |key| {
        let Some(ui) = weak.upgrade() else { return; };
        update_tool(&ui, &key);
    });

    let weak = ui.as_weak();
    ui.global::<ToolsLogic>().on_remove_tool(move |key| {
        let Some(ui) = weak.upgrade() else { return; };
        remove_tool(&ui, &key);
    });

    let weak = ui.as_weak();
    ui.global::<ToolsLogic>().on_auto_update_changed(move |key, on| {
        let Some(ui) = weak.upgrade() else { return; };
        updates::set_off(&key, !on);
        show_tools(&ui);
        if on {
            UPDATES_CHECKED.store(false, Ordering::SeqCst);
            scan_status(&ui);
        }
    });

    let weak = ui.as_weak();
    ui.global::<ToolsLogic>().on_external_updates_on(move || {
        let Some(ui) = weak.upgrade() else { return; };
        external::set_updates_enabled(true);
        ui.global::<SettingsLogic>().set_external_updates(true);
        ui.global::<ToolsLogic>().invoke_refresh_tools();
    });

    let weak = ui.as_weak();
    ui.global::<ToolsLogic>().on_update_all(move || {
        let Some(ui) = weak.upgrade() else { return; };
        let keys = ui.global::<ToolsLogic>().get_update_list().iter().map(|row| row.key.to_string()).collect();
        update_many(&ui, keys);
    });

    let weak = ui.as_weak();
    ui.global::<ToolsLogic>().on_update_selected(move || {
        let Some(ui) = weak.upgrade() else { return; };
        let keys = ui.global::<ToolsLogic>().get_update_list().iter().filter(|row| row.selected).map(|row| row.key.to_string()).collect();
        update_many(&ui, keys);
    });

    scan_status(ui);
}

fn show_tools(ui: &MainWindow) {
    let logic = ui.global::<ToolsLogic>();
    let filter = Filter::from_ui(ui);
    let catalog = catalog::catalog();
    logic.set_categories(category_labels());
    logic.set_apps(rows(&catalog.apps, &filter));
    logic.set_system(rows(&catalog.system, &filter));
    logic.set_osc(rows(&catalog.osc, &filter));
    let results = if filter.search.is_empty() {
        ModelRc::default()
    } else {
        rows(catalog::all(), &filter)
    };
    logic.set_searching(!filter.search.is_empty());
    logic.set_results(results);
    show_updates(ui);
}

pub fn reload(ui: &MainWindow) {
    ICONS_FETCHED.store(false, Ordering::SeqCst);
    show_tools(ui);
    scan_status(ui);
}

pub fn set_status(ui: &MainWindow, text: String) {
    ui.global::<ToolsLogic>().set_status(text.into());
}

pub fn show_tool(ui: &MainWindow, key: &str) {
    let Some(tool) = catalog::find(key) else { return; };
    let logic = ui.global::<ToolsLogic>();
    logic.set_search(tool.name.as_str().into());
    logic.set_category_index(0);
    logic.set_status_index(0);
    show_tools(ui);
    ui.set_active_tab(TOOLS_TAB);
}

fn show_updates(ui: &MainWindow) {
    let logic = ui.global::<ToolsLogic>();
    let unselected: Vec<SharedString> = logic.get_update_list().iter().filter(|row| !row.selected).map(|row| row.key).collect();
    let rows: Vec<UpdateRow> = catalog::all()
    .filter_map(|tool| {
        let version = updates::available(&tool.key)?;
        let key = SharedString::from(tool.key.as_str());
        Some(UpdateRow {
            selected: !unselected.contains(&key),
             key,
             name: tool.name.clone().into(),
             current: updates::current(tool).into(),
             version: version.into(),
        })
    })
    .collect();
    logic.set_update_count(rows.len() as i32);
    logic.set_update_list(ModelRc::new(VecModel::from(rows)));
}

fn scan_status(ui: &MainWindow) {
    if SCANNING.swap(true, Ordering::SeqCst) {
        return;
    }
    ui.global::<ToolsLogic>().set_scanning(true);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        status::scan_all();
        SCANNING.store(false, Ordering::SeqCst);
        let _ = weak.upgrade_in_event_loop(|ui| {
            ui.global::<ToolsLogic>().set_scanning(false);
            show_tools(&ui);
        });

        if !ICONS_FETCHED.swap(true, Ordering::SeqCst) && icons::fetch_missing() {
            let _ = weak.upgrade_in_event_loop(|ui| show_tools(&ui));
        }

        if UPDATES_CHECKED.swap(true, Ordering::SeqCst) {
            return;
        }
        let _ = weak.upgrade_in_event_loop(|ui| ui.global::<ToolsLogic>().set_checking_updates(true));
        updates::check_all();
        let _ = weak.upgrade_in_event_loop(|ui| {
            ui.global::<ToolsLogic>().set_checking_updates(false);
            show_tools(&ui);
        });
    });
}

fn start_tool(ui: &MainWindow, key: &str) {
    let logic = ui.global::<ToolsLogic>();
    let Some(tool) = catalog::find(key) else { return; };
    let source = status::cached(key).unwrap_or(Source::Missing);
    let text = match launch::start(tool, &source) {
        Ok(()) => i18n::tr("tools_started"),
        Err(err) => i18n::tr(err),
    };
    let cmd = if tool.start_cmd.is_empty() { &tool.key } else { &tool.start_cmd };
    logic.set_status(text.replace("{name}", &tool.name).replace("{cmd}", cmd).into());
}

fn install_tool(ui: &MainWindow, key: &str, index: i32, confirmed: bool) {
    let Some(tool) = catalog::find(key) else { return; };
    let Some(method) = install::methods(tool).get(index as usize).copied() else { return; };
    if !confirmed && needs_notice(tool, method) {
        ask_install_notice(ui, tool, method, index);
        return;
    }
    run_job(ui, tool, install::install_job(tool, method), Task::Install);
}

fn needs_notice(tool: &Tool, method: Method) -> bool {
    let steam = method == Method::Steam && (!tool.steam_beta.is_empty() || !tool.steam_compat.is_empty());
    steam || !tool.install_notice().is_empty()
}

fn ask_install_notice(ui: &MainWindow, tool: &Tool, method: Method, index: i32) {
    *PENDING.lock().unwrap_or_else(|p| p.into_inner()) = Some(Pending::Install(tool.key.clone(), index));
    let steam = method == Method::Steam;
    let beta = steam && !tool.steam_beta.is_empty();
    let compat = steam && !tool.steam_compat.is_empty();
    let mut parts = Vec::new();
    if !tool.install_notice().is_empty() {
        parts.push(tool.install_notice().to_string());
    }
    if beta {
        parts.push(i18n::tr("tools_steam_beta_text").replace("{beta}", &tool.steam_beta));
    }
    if compat {
        parts.push(i18n::tr("tools_steam_compat_text").replace("{compat}", &tool.steam_compat));
    }
    let text = parts.join("\n\n").replace("{name}", &tool.name);
    let button = if steam { "tools_steam_open_btn" } else { "tools_install_btn" };
    let logic = ui.global::<ToolsLogic>();
    logic.set_notice_title(tool.name.clone().into());
    logic.set_notice_text(text.into());
    logic.set_notice_button(i18n::tr(button).into());
    logic.set_notice_steam_beta(beta);
    logic.set_notice_steam_compat(compat);
    logic.set_notice_open(true);
}


fn ask_replace(ui: &MainWindow, key: &str, index: i32) {
    let Some(new) = catalog::find(key) else { return; };
    let Some(old) = catalog::find(&new.replaces) else { return; };
    *PENDING.lock().unwrap_or_else(|p| p.into_inner()) = Some(Pending::Replace(new.key.clone(), index));
    let mut text = i18n::tr("tools_replace_text");
    if !new.replace_note().is_empty() {
        text = format!("{text}\n\n{}", new.replace_note());
    }
    let logic = ui.global::<ToolsLogic>();
    logic.set_notice_title(with_names(&i18n::tr("tools_replace_title"), old, new).into());
    logic.set_notice_text(with_names(&text, old, new).into());
    logic.set_notice_button(i18n::tr("tools_replace_ok").into());
    logic.set_notice_steam_beta(false);
    logic.set_notice_steam_compat(false);
    logic.set_notice_open(true);
}

fn replace_tool(ui: &MainWindow, key: &str, index: i32) {
    let logic = ui.global::<ToolsLogic>();
    let Some(new) = catalog::find(key) else { return; };
    let Some(old) = catalog::find(&new.replaces) else { return; };
    let needs_install = !status::cached(&new.key).is_some_and(|s| s.installed());
    let install_job = needs_install
    .then(|| install::methods(new).get(index as usize).copied())
    .flatten()
    .and_then(|method| install::install_job(new, method));
    if needs_install && install_job.is_none() {
        return;
    }
    let old_source = status::cached(&old.key).unwrap_or(Source::Missing);
    let remove_job = install::remove_job(old, &old_source);
    let in_terminal = [&install_job, &remove_job].iter().any(|job| matches!(job, Some(Job::Terminal(_))));
    if in_terminal && !shell::terminal_available() {
        logic.set_status(i18n::tr("tools_no_terminal").into());
        return;
    }
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    logic.set_busy(true);
    logic.set_status(with_names(&i18n::tr("tools_replace_running"), old, new).into());

    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let report = |text: String| {
            let _ = weak.upgrade_in_event_loop(move |ui| ui.global::<ToolsLogic>().set_status(text.into()));
        };
        let text = replace_steps(old, new, install_job, remove_job, &report);
        status::scan_all();
        BUSY.store(false, Ordering::SeqCst);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<ToolsLogic>();
            logic.set_busy(false);
            logic.set_status(text.into());
            show_tools(&ui);
        });
    });
}

fn replace_steps(old: &Tool, new: &Tool, install_job: Option<Job>, remove_job: Option<Job>, report: &dyn Fn(String)) -> String {
    if let Some(job) = install_job {
        if let Err(err) = install::run(job, new, report) {
            return err;
        }
        if !status::detect(new).installed() {
            return i18n::tr("tools_install_failed").replace("{name}", &new.name);
        }
    }
    let Some(job) = remove_job else {
        return with_names(&i18n::tr("tools_replace_manual"), old, new);
    };
    if let Err(err) = install::run(job, old, report) {
        return err;
    }
    if status::detect(old).installed() {
        return i18n::tr("tools_remove_failed").replace("{name}", &old.name);
    }
    updates::clear(&old.key);
    with_names(&i18n::tr("tools_replace_done"), old, new)
}

fn with_names(text: &str, old: &Tool, new: &Tool) -> String {
    text.replace("{old}", &old.name).replace("{new}", &new.name)
}


pub fn install_choices(key: &str) -> (Vec<SharedString>, i32) {
    let methods = catalog::find(key).map(install::methods).unwrap_or_default();
    let preferred = methods.iter().position(|m| matches!(m, Method::Aur(_))).unwrap_or(0);
    let labels = methods.iter().map(|m| m.label().into()).collect();
    (labels, preferred as i32)
}

type Report = fn(&MainWindow, String);
type Finished = fn(&MainWindow, Result<(), String>);

pub fn install_for(ui: &MainWindow, key: &str, index: i32, report: Report, finished: Finished) -> Result<(), String> {
    let failed = || i18n::tr("apk_adb_failed");
    let tool = catalog::find(key).ok_or_else(failed)?;
    let job = install::methods(tool)
    .get(index as usize)
    .copied()
    .and_then(|method| install::install_job(tool, method))
    .ok_or_else(failed)?;
    run_for(ui, tool, job, report, finished)
}

pub fn update_for(ui: &MainWindow, key: &str, report: Report, finished: Finished) -> Result<(), String> {
    let failed = || i18n::tr("apk_adb_failed");
    let tool = catalog::find(key).ok_or_else(failed)?;
    let job = install::update_job(tool, &status::detect(tool)).ok_or_else(failed)?;
    run_for(ui, tool, job, report, finished)
}

pub fn remove_for(ui: &MainWindow, key: &str, report: Report, finished: Finished) -> Result<(), String> {
    let failed = || i18n::tr("mods_program_no_way");
    let tool = catalog::find(key).ok_or_else(failed)?;
    let job = install::remove_any(tool, &status::detect(tool)).ok_or_else(failed)?;
    run_for(ui, tool, job, report, finished)
}

fn run_for(ui: &MainWindow, tool: &'static Tool, job: Job, report: Report, finished: Finished) -> Result<(), String> {
    if lock::active() {
        return Err(i18n::tr("lock_blocked"));
    }
    if matches!(job, Job::Terminal(_)) && !shell::terminal_available() {
        return Err(i18n::tr("tools_no_terminal"));
    }
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err(i18n::tr("apk_adb_busy"));
    }
    ui.global::<ToolsLogic>().set_busy(true);

    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let progress = |text: String| {
            let _ = weak.upgrade_in_event_loop(move |ui| report(&ui, text));
        };
        let result = install::run(job, tool, &progress);
        if result.is_ok() {
            updates::clear(&tool.key);
        }
        status::scan_all();
        BUSY.store(false, Ordering::SeqCst);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            ui.global::<ToolsLogic>().set_busy(false);
            show_tools(&ui);
            finished(&ui, result);
        });
    });
    Ok(())
}

fn update_tool(ui: &MainWindow, key: &str) {
    let Some(tool) = catalog::find(key) else { return; };
    let source = status::cached(key).unwrap_or(Source::Missing);
    run_job(ui, tool, install::update_job(tool, &source), Task::Update);
}

fn remove_tool(ui: &MainWindow, key: &str) {
    let Some(tool) = catalog::find(key) else { return; };
    let source = status::cached(key).unwrap_or(Source::Missing);
    run_job(ui, tool, install::remove_job(tool, &source), Task::Remove);
}

fn update_many(ui: &MainWindow, keys: Vec<String>) {
    let logic = ui.global::<ToolsLogic>();
    let tools: Vec<&'static Tool> = keys.iter().filter_map(|key| catalog::find(key)).collect();
    let jobs = update_groups(&tools);
    if lock::active() {
        logic.set_updates_status(i18n::tr("lock_blocked").into());
        return;
    }
    if jobs.is_empty() {
        logic.set_updates_status(i18n::tr("tools_updates_none_selected").into());
        return;
    }
    if jobs.iter().any(|(_, job)| matches!(job, Job::Terminal(_))) && !shell::terminal_available() {
        logic.set_updates_status(i18n::tr("tools_no_terminal").into());
        return;
    }
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    logic.set_busy(true);

    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let report = |text: String| {
            let _ = weak.upgrade_in_event_loop(move |ui| ui.global::<ToolsLogic>().set_updates_status(text.into()));
        };
        let steps = jobs.len();
        let total: usize = jobs.iter().map(|(group, _)| group.len()).sum();
        let mut done = 0;
        for (step, (group, job)) in jobs.into_iter().enumerate() {
            let names = group.iter().map(|tool| tool.name.as_str()).collect::<Vec<_>>().join(", ");
            report(i18n::tr("tools_updates_running")
            .replace("{name}", &names)
            .replace("{n}", &(step + 1).to_string())
            .replace("{total}", &steps.to_string()));
            if install::run(job, group[0], &report).is_ok() {
                done += group.len();
                for tool in &group {
                    updates::clear(&tool.key);
                }
            }
        }
        status::scan_all();
        BUSY.store(false, Ordering::SeqCst);
        let text = i18n::tr("tools_updates_done")
        .replace("{n}", &done.to_string())
        .replace("{total}", &total.to_string());
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<ToolsLogic>();
            logic.set_busy(false);
            logic.set_updates_status(text.into());
            logic.set_updates_finished(true);
            show_tools(&ui);
        });
    });
}

fn update_groups(tools: &[&'static Tool]) -> Vec<(Vec<&'static Tool>, Job)> {
    let mut aur = Vec::new();
    let mut flatpak = Vec::new();
    let mut single = Vec::new();
    for &tool in tools {
        match status::cached(&tool.key) {
            Some(Source::Aur(_)) => aur.push(tool),
            Some(Source::Flatpak) => flatpak.push(tool),
            Some(source) => {
                if let Some(job) = install::update_job(tool, &source) {
                    single.push((vec![tool], job));
                }
            }
            None => {}
        }
    }
    let mut groups = Vec::new();
    if let Some(job) = install::aur_update_job(&aur) {
        groups.push((aur, job));
    }
    if let Some(job) = install::flatpak_update_job(&flatpak) {
        groups.push((flatpak, job));
    }
    groups.extend(single);
    groups
}

fn lock_obsolete() -> std::sync::MutexGuard<'static, Vec<Found>> {
    OBSOLETE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn check_list(ui: &MainWindow) {
    if !online::allowed() {
        return;
    }
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let tools = online_list::update();
        let games = games_list::update();
        let mods = mods_list::update();
        if games || mods {
            let _ = weak.upgrade_in_event_loop(|ui| games_tab::lists_changed(&ui));
        }
        if !tools {
            return;
        }
        while SCANNING.load(Ordering::SeqCst) {
            std::thread::sleep(LIST_WAIT);
        }
        ICONS_FETCHED.store(false, Ordering::SeqCst);
        UPDATES_CHECKED.store(false, Ordering::SeqCst);
        let _ = weak.upgrade_in_event_loop(|ui| {
            show_tools(&ui);
            scan_status(&ui);
        });
    });
}

fn check_obsolete(ui: &MainWindow) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let found = obsolete::find();
        if found.is_empty() || lock::active() {
            return;
        }
        let _ = weak.upgrade_in_event_loop(move |ui| {
            *lock_obsolete() = found;
            show_obsolete(&ui);
        });
    });
}

fn show_obsolete(ui: &MainWindow) {
    let logic = ui.global::<ToolsLogic>();
    let Some(found) = lock_obsolete().first().cloned() else {
        logic.set_obsolete_open(false);
        return;
    };
    logic.set_obsolete_result(false);
    logic.set_obsolete_busy(false);
    logic.set_obsolete_text(obsolete_text("obsolete_pkg_text", &found).into());
    logic.set_obsolete_open(true);
}

fn obsolete_text(key: &str, found: &Found) -> String {
    i18n::tr(key)
    .replace("{old}", &found.old)
    .replace("{new}", &found.new)
    .replace("{name}", &found.name)
}

fn obsolete_answer(ui: &MainWindow, answer: i32) {
    let logic = ui.global::<ToolsLogic>();
    let Some(found) = lock_obsolete().first().cloned() else {
        logic.set_obsolete_open(false);
        return;
    };
    if logic.get_obsolete_busy() {
        return;
    }
    if answer == 0 || answer == 3 {
        if answer == 0 && !logic.get_obsolete_result() {
            obsolete::decline(&found.old);
        }
        lock_obsolete().remove(0);
        show_obsolete(ui);
        return;
    }
    if !shell::terminal_available() {
        logic.set_status(i18n::tr("tools_no_terminal").into());
        return;
    }
    logic.set_obsolete_busy(true);
    let replace = answer == 2;
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let (ok, key) = if !obsolete::remove(&found.old) {
            (false, "obsolete_pkg_remove_failed")
        } else if !replace {
            (true, "obsolete_pkg_removed")
        } else if obsolete::reinstall(&found.new) {
            (true, "obsolete_pkg_replaced")
        } else {
            (false, "obsolete_pkg_install_failed")
        };
        status::scan_all();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<ToolsLogic>();
            logic.set_obsolete_busy(false);
            logic.set_obsolete_result(true);
            logic.set_obsolete_ok(ok);
            logic.set_obsolete_text(obsolete_text(key, &found).into());
            show_tools(&ui);
        });
    });
}

fn run_job(ui: &MainWindow, tool: &'static Tool, job: Option<Job>, task: Task) {
    let logic = ui.global::<ToolsLogic>();
    let Some(job) = job else { return; };
    if lock::active() {
        logic.set_status(i18n::tr("lock_blocked").into());
        return;
    }
    let in_terminal = matches!(job, Job::Terminal(_));
    let in_steam = matches!(job, Job::SteamInstall | Job::SteamRemove);
    if in_terminal && !shell::terminal_available() {
        logic.set_status(i18n::tr("tools_no_terminal").into());
        return;
    }
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    logic.set_busy(true);
    if in_terminal {
        logic.set_status(i18n::tr("tools_running").replace("{name}", &tool.name).into());
    }

    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let report = |text: String| {
            let _ = weak.upgrade_in_event_loop(move |ui| ui.global::<ToolsLogic>().set_status(text.into()));
        };
        let result = install::run(job, tool, &report);
        let installed = status::detect(tool).installed();
        status::scan_all();
        if result.is_ok() && !matches!(task, Task::Install) {
            updates::clear(&tool.key);
        }
        BUSY.store(false, Ordering::SeqCst);
        let text = match result {
            Err(err) => err,
                       Ok(()) if in_steam => i18n::tr("tools_steam_opened").replace("{name}", &tool.name),
                       Ok(()) => i18n::tr(task.result_key(installed)).replace("{name}", &tool.name),
        };
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<ToolsLogic>();
            logic.set_busy(false);
            logic.set_status(text.into());
            show_tools(&ui);
        });
    });
}

fn rows<'a>(tools: impl IntoIterator<Item = &'a Tool>, filter: &Filter) -> ModelRc<ToolRow> {
    let rows: Vec<ToolRow> = tools.into_iter().filter(|tool| filter.matches(tool)).map(row).collect();
    ModelRc::new(VecModel::from(rows))
}

fn row(tool: &Tool) -> ToolRow {
    let source = status::cached(&tool.key);
    let methods: Vec<SharedString> = install::methods(tool).iter().map(|m| m.label().into()).collect();
    ToolRow {
        key: tool.key.clone().into(),
        name: tool.name.clone().into(),
        desc: tool.desc().into(),
        note: tool.note().into(),
        category: category_label(&tool.category).into(),
        section: section_label(tool).into(),
        icon: load_icon(tool),
        has_link: !tool.link.is_empty(),
        installed: source.as_ref().is_some_and(Source::installed),
        checked: source.is_some(),
        state: state_text(source.as_ref()).into(),
        update: updates::available(&tool.key).unwrap_or_default().into(),
        methods: ModelRc::new(VecModel::from(methods)),
        removable: source.as_ref().is_some_and(|s| install::remove_job(tool, s).is_some()),
        replace: replace_label(tool, source.as_ref().is_some_and(Source::installed)).into(),
        can_update: updates::supported(tool, source.as_ref()),
        auto_update: !updates::is_off(&tool.key),
        external_off: updates::external_off(tool, source.as_ref()),
        own: tool.added,
    }
}

fn replace_label(tool: &Tool, installed: bool) -> String {
    let Some(old) = catalog::find(&tool.replaces) else {
        return String::new();
    };
    let old_installed = status::cached(&old.key).is_some_and(|s| s.installed());
    if old_installed && (installed || !install::methods(tool).is_empty()) {
        i18n::tr("tools_replace_btn").replace("{name}", &old.name)
    } else {
        String::new()
    }
}

fn load_icon(tool: &Tool) -> slint::Image {
    let Some(path) = icons::cached(tool) else {
        return slint::Image::default();
    };
    slint::Image::load_from_path(&path).unwrap_or_else(|_| {
        icons::forget(tool);
        ICONS_FETCHED.store(false, Ordering::SeqCst);
        slint::Image::default()
    })
}

fn state_text(source: Option<&Source>) -> String {
    match source {
        None => i18n::tr("tools_state_checking"),
        Some(Source::Missing) => i18n::tr("tools_not_installed"),
        Some(source) => match source.label() {
            label if label.is_empty() => i18n::tr("tools_installed"),
            label => format!("{} · {label}", i18n::tr("tools_installed")),
        },
    }
}

fn section_label(tool: &Tool) -> String {
    let catalog = catalog::catalog();
    let key = if catalog.system.iter().any(|t| t.key == tool.key) {
        "tools_system"
    } else if catalog.osc.iter().any(|t| t.key == tool.key) {
        "tools_osc"
    } else {
        "tools_apps"
    };
    i18n::tr(key)
}

fn category_keys() -> Vec<String> {
    let mut keys: Vec<String> = catalog::all().map(|tool| tool.category.clone()).collect();
    keys.sort_by_key(|key| category_label(key).to_lowercase());
    keys.dedup();
    keys
}

pub fn category_choices() -> (Vec<String>, ModelRc<SharedString>) {
    let keys = category_keys();
    let labels: Vec<SharedString> = keys.iter().map(|key| category_label(key).into()).collect();
    (keys, ModelRc::new(VecModel::from(labels)))
}

fn category_labels() -> ModelRc<SharedString> {
    let labels: Vec<SharedString> = std::iter::once(i18n::tr("tools_cat_all"))
    .chain(category_keys().iter().map(|key| category_label(key)))
    .map(SharedString::from)
    .collect();
    ModelRc::new(VecModel::from(labels))
}

fn category_label(category: &str) -> String {
    let key = format!("tools_cat_{category}");
    let label = i18n::tr(&key);
    if label == key {
        category.to_string()
    } else {
        label
    }
}
