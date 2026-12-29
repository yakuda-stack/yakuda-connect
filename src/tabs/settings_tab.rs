use crate::logic::system::{i18n, renderer, scale, vr_backup};
use crate::logic::config::{online, settings as app_settings};
use crate::logic::tools::{external, updates};
use crate::tabs::tools_tab;
use crate::widgets::{design, mod_updates, tray};
use crate::{Lang, LangItem, MainWindow, SettingsLogic, ToolsLogic};
use slint::{ComponentHandle, ModelRc, VecModel};

const APP_OPEN_KEY: &str = "settings_open_app";

pub fn setup(ui: &MainWindow) {
    let lang = ui.global::<Lang>();
    lang.on_tr(|key, _revision| i18n::tr(&key).into());
    lang.on_tr_md(|key, _revision| {
        let text = i18n::tr(&key);
        slint::StyledText::from_markdown(&text)
        .unwrap_or_else(|_| slint::StyledText::from_plain_text(&text))
    });

    let settings = ui.global::<SettingsLogic>();
    let codes = i18n::codes();

    let items: Vec<LangItem> = codes
        .iter()
        .map(|c| LangItem {
            code: (*c).into(),
            name: i18n::display_name(c).into(),
        })
        .collect();
    settings.set_languages(ModelRc::new(VecModel::from(items)));

    let index = codes.iter().position(|c| *c == i18n::current()).unwrap_or(0);
    settings.set_language_index(index as i32);

    let weak = ui.as_weak();
    settings.on_language_changed(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        if let Some(code) = i18n::codes().get(index as usize) {
            i18n::set_current(code);
            i18n::save();

            let lang = ui.global::<Lang>();
            lang.set_revision(lang.get_revision() + 1);
            tray::apply(&ui);
            design::retranslate(&ui);
        }
    });

    settings.set_app_open(app_settings::get(APP_OPEN_KEY).as_deref() == Some("true"));
    settings.on_app_open_changed(|open| app_settings::set(APP_OPEN_KEY, if open { "true" } else { "false" }));

    settings.set_tool_updates(updates::enabled());

    let weak = ui.as_weak();
    settings.on_tool_updates_changed(move |on| {
        updates::set_enabled(on);
        if let Some(ui) = weak.upgrade() {
            ui.global::<ToolsLogic>().invoke_refresh_tools();
            mod_updates::look(&ui);
        }
    });

    settings.set_tray_minimize(tray::enabled(tray::MINIMIZE_KEY));
    settings.set_tray_close(tray::enabled(tray::CLOSE_KEY));
    settings.set_tray_start(tray::enabled(tray::START_KEY));

    let weak = ui.as_weak();
    settings.on_tray_option_changed(move |key, on| {
        app_settings::set(&key, if on { "true" } else { "false" });
        if let Some(ui) = weak.upgrade() {
            tray::apply(&ui);
        }
    });

    settings.set_external_updates(external::updates_enabled());

    let weak = ui.as_weak();
    settings.on_external_updates_changed(move |on| {
        external::set_updates_enabled(on);
        if let Some(ui) = weak.upgrade() {
            ui.global::<ToolsLogic>().invoke_refresh_tools();
        }
    });

    settings.set_online_list(online::allowed());

    let weak = ui.as_weak();
    settings.on_online_list_changed(move |on| {
        let Some(ui) = weak.upgrade() else { return; };
        set_online_list(&ui, on);
    });

    settings.set_renderer_index(renderer::index());

    let weak = ui.as_weak();
    settings.on_renderer_changed(move |index| {
        renderer::save_index(index);
        if let Some(ui) = weak.upgrade() {
            ui.global::<SettingsLogic>().set_restart_needed(true);
        }
    });

    settings.set_scales(ModelRc::new(VecModel::from(scale::PERCENT.to_vec())));
    settings.set_scale_index(scale::index());

    let weak = ui.as_weak();
    settings.on_scale_changed(move |index| {
        scale::save_index(index);
        if let Some(ui) = weak.upgrade() {
            ui.global::<SettingsLogic>().set_restart_needed(true);
        }
    });

    setup_backup(ui);
}

pub fn set_online_list(ui: &MainWindow, on: bool) {
    online::set_allowed(on);
    ui.global::<SettingsLogic>().set_online_list(on);
    tools_tab::check_list(ui);
}

fn setup_backup(ui: &MainWindow) {
    let logic = ui.global::<SettingsLogic>();
    logic.set_backup_last(vr_backup::last_backup().into());
    logic.set_backup_previous(vr_backup::previous_backup().into());

    let weak = ui.as_weak();
    logic.on_backup_create(move || {
        let Some(ui) = weak.upgrade() else { return; };
        run_backup(&ui, BackupJob::Create);
    });

    let weak = ui.as_weak();
    logic.on_backup_restore(move || {
        let Some(ui) = weak.upgrade() else { return; };
        if !vr_backup::has_backup() {
            run_backup(&ui, BackupJob::First);
            return;
        }
        let logic = ui.global::<SettingsLogic>();
        logic.set_backup_ask_text(i18n::tr("bak_restore_ask").into());
        logic.set_backup_choice(0);
        logic.set_backup_ask(1);
    });

    let weak = ui.as_weak();
    logic.on_backup_github(move || {
        let Some(ui) = weak.upgrade() else { return; };
        let key = if vr_backup::has_backup() { "bak_gh_overwrite" } else { "bak_gh_download" };
        let text = i18n::tr("bak_gh_body").replace("{msg}", &i18n::tr(key)).replace("{repo}", vr_backup::GITHUB_REPO);
        let logic = ui.global::<SettingsLogic>();
        logic.set_backup_ask_text(text.into());
        logic.set_backup_ask(2);
    });

    let weak = ui.as_weak();
    logic.on_backup_confirm(move |yes| {
        let Some(ui) = weak.upgrade() else { return; };
        let logic = ui.global::<SettingsLogic>();
        let ask = logic.get_backup_ask();
        logic.set_backup_ask(0);
        match (yes, ask) {
            (true, 1) => run_backup(&ui, BackupJob::Restore { previous: logic.get_backup_choice() == 1 }),
            (true, 2) => run_backup(&ui, BackupJob::Github),
            _ => {}
        }
    });

    let weak = ui.as_weak();
    std::thread::spawn(move || {
        if vr_backup::auto_on_start() {
            let _ = weak.upgrade_in_event_loop(|ui| {
                ui.global::<SettingsLogic>().set_backup_last(vr_backup::last_backup().into());
                ui.global::<SettingsLogic>().set_backup_previous(vr_backup::previous_backup().into());
            });
        }
    });
}

#[derive(Clone, Copy)]
enum BackupJob {
    Create,
    First,
    Restore { previous: bool },
    Github,
}

fn run_backup(ui: &MainWindow, job: BackupJob) {
    let logic = ui.global::<SettingsLogic>();
    if logic.get_backup_busy() {
        return;
    }
    logic.set_backup_busy(true);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let (ok, title, text) = match job {
            BackupJob::Create => match vr_backup::create() {
                Ok(()) => (true, i18n::tr("backup_ok_title"), i18n::tr("backup_ok_text")),
                Err(err) => (false, i18n::tr("backup_title"), format!("{}\n\n{err}", i18n::tr("backup_fail_text"))),
            },
            BackupJob::First => match vr_backup::create() {
                Ok(()) => (true, i18n::tr("bak_created_title"), i18n::tr("bak_created_text")),
                Err(err) => (false, i18n::tr("backup_title"), format!("{}\n\n{err}", i18n::tr("bak_create_fail"))),
            },
            BackupJob::Restore { previous } => match vr_backup::restore(previous) {
                Ok(notes) if notes.is_empty() => (true, i18n::tr("bak_restore_title"), i18n::tr("bak_restore_ok")),
                Ok(notes) => {
                    let list: Vec<String> = notes.iter().map(|note| format!("• {note}")).collect();
                    let text = format!("{}\n\n{}\n{}", i18n::tr("bak_restore_ok"), i18n::tr("bak_notes_head"), list.join("\n"));
                    (true, i18n::tr("bak_restore_title"), text)
                }
                Err(err) => (false, i18n::tr("bak_restore_title"), i18n::tr("bak_restore_fail").replace("{err}", &err)),
            },
            BackupJob::Github => match vr_backup::github_sync() {
                Ok(()) => (true, i18n::tr("bak_gh_done_title"), i18n::tr("bak_gh_done_text")),
                Err(err) => (false, i18n::tr("bak_gh_title"), i18n::tr("bak_gh_fail").replace("{err}", &err)),
            },
        };
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<SettingsLogic>();
            logic.set_backup_busy(false);
            logic.set_backup_last(vr_backup::last_backup().into());
            logic.set_backup_previous(vr_backup::previous_backup().into());
            logic.set_backup_result_ok(ok);
            logic.set_backup_result_title(title.into());
            logic.set_backup_result_text(text.into());
            logic.set_backup_result_open(true);
        });
    });
}

