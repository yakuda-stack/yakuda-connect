use crate::logic::autostart::apps::{self, App, Rule};
use crate::logic::autostart::{process_watch, runner, watcher};
use crate::logic::autostart::trigger_picker::{self, TriggerCandidate, TriggerOrigin};
use crate::logic::system::i18n;
use crate::widgets::autostart_card;
use crate::{AutostartRow, DashboardLogic, MainWindow, RuleRow, TriggerGroup, TriggerRow};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

static DRAFT: Mutex<Option<Rule>> = Mutex::new(None);
static TRIGGERS: Mutex<Vec<TriggerCandidate>> = Mutex::new(Vec::new());
static ICONS: Mutex<Vec<(String, Option<PathBuf>)>> = Mutex::new(Vec::new());
static OPEN_GROUPS: Mutex<[bool; 3]> = Mutex::new([false; 3]);

fn lock_draft() -> MutexGuard<'static, Option<Rule>> {
    DRAFT.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn lock_triggers() -> MutexGuard<'static, Vec<TriggerCandidate>> {
    TRIGGERS.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn lock_icons() -> MutexGuard<'static, Vec<(String, Option<PathBuf>)>> {
    ICONS.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn lock_groups() -> MutexGuard<'static, [bool; 3]> {
    OPEN_GROUPS.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<DashboardLogic>();
    show_rules(ui);

    let weak = ui.as_weak();
    logic.on_autostart_rule_new(move || {
        let Some(ui) = weak.upgrade() else { return; };
        open_draft(&ui, Rule::new(), apps::load_rules().len());
    });

    let weak = ui.as_weak();
    logic.on_autostart_rule_edit(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        if let Some(rule) = apps::load_rules().get(index as usize) {
            open_draft(&ui, rule.clone(), index as usize);
        }
    });

    let weak = ui.as_weak();
    logic.on_autostart_rule_remove(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        let mut rules = apps::load_rules();
        if (index as usize) < rules.len() {
            rules.remove(index as usize);
            save(&ui, &rules);
        }
        show_rules(&ui);
    });

    let weak = ui.as_weak();
    logic.on_autostart_rule_run(move |index| {
        let Some(rule) = apps::load_rules().into_iter().nth(index as usize) else { return; };
        let weak = weak.clone();
        std::thread::spawn(move || {
            let group = watcher::rule_group(rule.id);
            if runner::group_running(&group) {
                runner::stop_group(&group);
            } else {
                runner::start_group(&group, &rule.apps);
            }
            let _ = weak.upgrade_in_event_loop(|ui| show_rules(&ui));
        });
    });

    let weak = ui.as_weak();
    logic.on_autostart_rule_toggled(move |index, on| {
        let Some(ui) = weak.upgrade() else { return; };
        let mut rules = apps::load_rules();
        if let Some(rule) = rules.get_mut(index as usize) {
            rule.enabled = on;
            save(&ui, &rules);
        }
        show_rules(&ui);
    });

    let weak = ui.as_weak();
    logic.on_autostart_rule_trigger_add(move || {
        let Some(ui) = weak.upgrade() else { return; };
        change_draft(&ui, |rule| rule.triggers.push(String::new()));
    });

    let weak = ui.as_weak();
    logic.on_autostart_rule_trigger_picked(move |trigger| {
        let Some(ui) = weak.upgrade() else { return; };
        change_draft(&ui, |rule| {
            if !rule.triggers.iter().any(|old| *old == trigger.as_str()) {
                rule.triggers.push(trigger.to_string());
            }
        });
    });

    let weak = ui.as_weak();
    logic.on_autostart_rule_trigger_picked(move |trigger| {
        let Some(ui) = weak.upgrade() else { return; };
        change_draft(&ui, |rule| {
            if !rule.triggers.iter().any(|old| *old == trigger.as_str()) {
                rule.triggers.push(trigger.to_string());
            }
        });
    });

    logic.on_autostart_rule_trigger_edited(|index, text| {
        if let Some(rule) = lock_draft().as_mut()
            && let Some(trigger) = rule.triggers.get_mut(index as usize)
            {
                *trigger = text.to_string();
            }
    });

    let weak = ui.as_weak();
    logic.on_autostart_rule_trigger_remove(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        change_draft(&ui, |rule| {
            if (index as usize) < rule.triggers.len() {
                rule.triggers.remove(index as usize);
            }
        });
    });

    let weak = ui.as_weak();
    logic.on_autostart_rule_app_picked(move |name, cmd, debug, icon| {
        let Some(ui) = weak.upgrade() else { return; };
        let mut app = App::default();
        app.set_all(&name, &cmd, debug, "");
        app.icon = if icon.is_empty() { autostart_card::auto_icon(&app.cmd) } else { icon.to_string() };
        change_draft(&ui, |rule| rule.apps.push(app));
    });

    let weak = ui.as_weak();
    logic.on_autostart_rule_app_remove(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        change_draft(&ui, |rule| {
            if (index as usize) < rule.apps.len() {
                rule.apps.remove(index as usize);
            }
        });
    });

    let weak = ui.as_weak();
    logic.on_autostart_rule_app_save(move |index, name, cmd, debug, kill, icon| {
        let Some(ui) = weak.upgrade() else { return; };
        let instant = ui.global::<DashboardLogic>().get_autostart_edit_instant();
        change_draft(&ui, |rule| {
            let slot = (index.max(0) as usize).min(rule.apps.len());
            if slot == rule.apps.len() {
                rule.apps.push(App::default());
            }
            let app = &mut rule.apps[slot];
            app.set_all(&name, &cmd, debug, &kill);
            app.instant = instant;
            app.icon = if icon.is_empty() { autostart_card::auto_icon(&app.cmd) } else { icon.to_string() };
        });
    });

    let weak = ui.as_weak();
    logic.on_autostart_rule_save(move |name, stop_with| {
        let Some(ui) = weak.upgrade() else { return; };
        save_draft(&ui, &name, stop_with);
    });

    let weak = ui.as_weak();
    logic.on_autostart_trigger_picker_opened(move || {
        let Some(ui) = weak.upgrade() else { return; };
        *lock_groups() = [false; 3];
        load_triggers(&ui);
    });

    let weak = ui.as_weak();
    logic.on_autostart_trigger_group_toggled(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        if let Some(open) = lock_groups().get_mut(index as usize) {
            *open = !*open;
        }
        let search = ui.global::<DashboardLogic>().get_autostart_trigger_picker_search();
        show_triggers(&ui, &search);
    });

    let weak = ui.as_weak();
    logic.on_autostart_custom_trigger_add(move |text| {
        let Some(ui) = weak.upgrade() else { return; };
        let Some(trigger) = custom_trigger(&text) else { return; };
        change_draft(&ui, |rule| {
            if !rule.triggers.contains(&trigger) {
                rule.triggers.push(trigger);
            }
        });
    });

    let weak = ui.as_weak();
    logic.on_autostart_custom_trigger_browse(move || {
        let weak = weak.clone();
        std::thread::spawn(move || {
            let Some(path) = rfd::FileDialog::new().pick_file() else { return; };
            let Some(name) = path.file_name().map(|name| name.to_string_lossy().to_string()) else { return; };
            let _ = weak.upgrade_in_event_loop(move |ui| {
                ui.global::<DashboardLogic>().set_autostart_custom_trigger_text(name.into());
            });
        });
    });

    let weak = ui.as_weak();
    logic.on_autostart_trigger_picker_search_changed(move |text| {
        let Some(ui) = weak.upgrade() else { return; };
        show_triggers(&ui, &text);
    });

    let weak = ui.as_weak();
    logic.on_autostart_trigger_pick_file(move || {
        let weak = weak.clone();
        std::thread::spawn(move || {
            let Some(path) = rfd::FileDialog::new().pick_file() else { return; };
            let Some(name) = path.file_name().map(|name| name.to_string_lossy().to_string()) else { return; };
            let _ = weak.upgrade_in_event_loop(move |ui| {
                change_draft(&ui, |rule| {
                    if !rule.triggers.contains(&name) {
                        rule.triggers.push(name);
                    }
                });
            });
        });
    });
}

fn open_draft(ui: &MainWindow, rule: Rule, index: usize) {
    let logic = ui.global::<DashboardLogic>();
    logic.set_autostart_rule_edit_name(rule.name.clone().into());
    logic.set_autostart_rule_edit_stop_with(rule.stop_with);
    *lock_draft() = Some(rule);
    show_draft(ui);
    logic.set_autostart_rule_edit_index(index as i32);
}

fn change_draft(ui: &MainWindow, change: impl FnOnce(&mut Rule)) {
    if let Some(rule) = lock_draft().as_mut() {
        change(rule);
    }
    show_draft(ui);
}

fn show_draft(ui: &MainWindow) {
    let (triggers, rows) = match lock_draft().as_ref() {
        Some(rule) => (
            rule.triggers.iter().map(|trigger| trigger_row(trigger)).collect(),
                       rule.apps.iter().map(app_row).collect(),
        ),
        None => (Vec::new(), Vec::new()),
    };
    let auto_name = lock_draft()
    .as_ref()
    .map(|rule| rule.triggers.iter().map(|trigger| process_watch::label(trigger)).collect::<Vec<_>>().join(" + "))
    .unwrap_or_default();
    let logic = ui.global::<DashboardLogic>();
    logic.set_autostart_rule_edit_triggers(ModelRc::new(VecModel::from(triggers)));
    logic.set_autostart_rule_edit_apps(ModelRc::new(VecModel::from(rows)));
    logic.set_autostart_rule_edit_auto_name(auto_name.into());
}

fn trigger_row(trigger: &str) -> TriggerRow {
    let icon = autostart_card::load_icon(trigger_icon(trigger).as_deref());
    let editable = trigger.trim().is_empty();
    TriggerRow {
        name: process_watch::label(trigger).into(),
        trigger: trigger.into(),
        detail: trigger_detail(trigger).into(),
        header: Default::default(),
        editable,
        has_icon: icon.is_some(),
        icon: icon.unwrap_or_default(),
    }
}

fn trigger_detail(trigger: &str) -> String {
    if process_watch::command_text(trigger).is_some() {
        return i18n::tr("dashboard_autostart_trigger_cmdline");
    }
    let key = process_watch::match_key(trigger);
    if let Some(appid) = key.strip_prefix("AppId=") {
        return format!("Steam · AppId {appid}");
    }
    if key == trigger {
        return String::new();
    }
    key.to_string()
}

fn custom_trigger(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let plain = process_watch::command_text(text).is_some() || !(text.contains(' ') || text.contains('/'));
    Some(if plain { text.to_string() } else { format!("{} {text}", process_watch::COMMAND_PREFIX) })
}

fn trigger_icon(trigger: &str) -> Option<PathBuf> {
    if let Some((_, icon)) = lock_icons().iter().find(|(known, _)| known == trigger) {
        return icon.clone();
    }
    let icon = lock_triggers()
    .iter()
    .find(|candidate| candidate.trigger == trigger)
    .map(|candidate| candidate.icon.clone())
    .unwrap_or_else(|| trigger_picker::icon_for(trigger));
    lock_icons().push((trigger.to_string(), icon.clone()));
    icon
}

fn save_draft(ui: &MainWindow, name: &str, stop_with: bool) {
    let Some(mut rule) = lock_draft().take() else { return; };
    rule.triggers = rule
    .triggers
    .iter()
    .map(|trigger| trigger.trim().to_string())
    .filter(|trigger| !trigger.is_empty())
    .filter(|trigger| !trigger.starts_with(process_watch::COMMAND_PREFIX) || process_watch::command_text(trigger).is_some())
    .collect();
    rule.name = name.trim().to_string();
    rule.stop_with = stop_with;
    let mut rules = apps::load_rules();
    match rules.iter_mut().find(|old| old.id == rule.id) {
        Some(old) => *old = rule,
        None => rules.push(rule),
    }
    save(ui, &rules);
    ui.global::<DashboardLogic>().set_autostart_rule_edit_index(-1);
    show_rules(ui);
}

fn load_triggers(ui: &MainWindow) {
    ui.global::<DashboardLogic>().set_autostart_trigger_picker_loading(true);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        *lock_triggers() = trigger_picker::all();
        let _ = weak.upgrade_in_event_loop(|ui| {
            let logic = ui.global::<DashboardLogic>();
            logic.set_autostart_trigger_picker_loading(false);
            let search = logic.get_autostart_trigger_picker_search();
            show_triggers(&ui, &search);
        });
    });
}

fn show_triggers(ui: &MainWindow, search: &str) {
    let needle = search.trim().to_lowercase();
    let open = *lock_groups();
    let candidates = lock_triggers();
    let groups: Vec<TriggerGroup> = TriggerOrigin::ALL
    .iter()
    .map(|origin| {
        let hits: Vec<&TriggerCandidate> = candidates
        .iter()
        .filter(|c| c.origin == *origin)
        .filter(|c| needle.is_empty() || c.name.to_lowercase().contains(&needle) || c.trigger.to_lowercase().contains(&needle))
        .collect();
        let is_open = if needle.is_empty() { open[origin.index()] } else { !hits.is_empty() };
        let rows: Vec<TriggerRow> = if is_open { hits.iter().map(|c| candidate_row(c)).collect() } else { Vec::new() };
        TriggerGroup {
            title: i18n::tr(origin.key()).into(),
         count: hits.len() as i32,
         open: is_open,
         index: origin.index() as i32,
         rows: ModelRc::new(VecModel::from(rows)),
        }
    })
    .collect();
    drop(candidates);
    ui.global::<DashboardLogic>().set_autostart_trigger_groups(ModelRc::new(VecModel::from(groups)));
}

fn candidate_row(candidate: &TriggerCandidate) -> TriggerRow {
    let icon = autostart_card::load_icon(candidate.icon.as_deref());
    TriggerRow {
        name: candidate.name.clone().into(),
        trigger: candidate.trigger.clone().into(),
        detail: trigger_detail(&candidate.trigger).into(),
        header: Default::default(),
        editable: false,
        has_icon: icon.is_some(),
        icon: icon.unwrap_or_default(),
    }
}

pub fn refresh(ui: &MainWindow) {
    show_rules(ui);
}

fn show_rules(ui: &MainWindow) {
    let rows: Vec<RuleRow> = apps::load_rules().iter().map(rule_row).collect();
    ui.global::<DashboardLogic>().set_autostart_rules(ModelRc::new(VecModel::from(rows)));
}

fn rule_row(rule: &Rule) -> RuleRow {
    let labels: Vec<&str> = rule.triggers.iter().map(|trigger| process_watch::label(trigger)).collect();
    let triggers = labels.join(" + ");
    let names: Vec<&str> = rule.apps.iter().map(|app| app.name.as_str()).collect();
    let icon = rule
    .apps
    .iter()
    .find_map(|app| autostart_card::load_icon((!app.icon.is_empty()).then(|| Path::new(&app.icon))));
    RuleRow {
        name: if rule.name.is_empty() { triggers.clone().into() } else { rule.name.clone().into() },
        summary: format!("{} → {}", or_dash(&triggers), or_dash(&names.join(", "))).into(),
        enabled: rule.enabled,
        armed: rule.armed(),
        running: runner::group_running(&watcher::rule_group(rule.id)),
        has_icon: icon.is_some(),
        icon: icon.unwrap_or_default(),
    }
}

fn app_row(app: &App) -> AutostartRow {
    let icon = autostart_card::load_icon((!app.icon.is_empty()).then(|| Path::new(&app.icon)));
    AutostartRow {
        enabled: app.enabled,
        running: false,
        instant: app.instant,
        name: app.name.clone().into(),
        cmd: app.cmd.clone().into(),
        debug: app.debug,
        kill: app.kill.clone().into(),
        has_icon: icon.is_some(),
        icon: icon.unwrap_or_default(),
        icon_path: app.icon.clone().into(),
    }
}

fn or_dash(text: &str) -> &str {
    if text.is_empty() { "–" } else { text }
}

fn save(ui: &MainWindow, rules: &[Rule]) {
    let status = match apps::save_rules(rules) {
        Ok(()) => String::new(),
        Err(err) => i18n::tr("dashboard_autostart_save_failed").replace("{err}", &err),
    };
    ui.global::<DashboardLogic>().set_autostart_status(status.into());
}
