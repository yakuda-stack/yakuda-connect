use crate::logic::config::settings;
use crate::logic::games::prefix::Prefix;
use crate::logic::games::video_check::{self, Finding, Options, State};
use crate::logic::games::{pictures, steam_config, vrchat};
use crate::logic::system::{gpu, i18n, shell};
use crate::tabs::streaming_tab::GPU_KEY;
use crate::widgets::game_backup;
use crate::widgets::game_settings::{self, Mood, set_status};
use crate::{CheckRow, MainWindow, VrchatLogic};
use slint::{ComponentHandle, Model, ModelRc, VecModel};

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<VrchatLogic>();

    let weak = ui.as_weak();
    logic.on_opened(move || {
        let Some(ui) = weak.upgrade() else { return; };
        show_used(&ui);
    });

    let weak = ui.as_weak();
    logic.on_cache_picked(move |size| {
        let Some(ui) = weak.upgrade() else { return; };
        save_cache(&ui, size);
    });

    let weak = ui.as_weak();
    logic.on_link_pictures(move || {
        let Some(ui) = weak.upgrade() else { return; };
        link_pictures(&ui);
    });

    let weak = ui.as_weak();
    logic.on_open_pictures(move || {
        let Some(ui) = weak.upgrade() else { return; };
        let folder = prefix().and_then(|prefix| vrchat::pictures(&prefix)).filter(|dir| dir.is_dir());
        if !folder.is_some_and(|dir| shell::open_url(&dir.to_string_lossy())) {
            set_status(&ui, "games_vrc_no_pictures", Mood::Bad);
        }
    });

    let weak = ui.as_weak();
    logic.on_check(move || {
        let Some(ui) = weak.upgrade() else { return; };
        check(&ui);
    });

    let weak = ui.as_weak();
    logic.on_fix(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        fix(&ui, index as usize);
    });
}

pub fn show(ui: &MainWindow, appid: &str) {
    let logic = ui.global::<VrchatLogic>();
    let prefix = (appid == vrchat::APPID).then(prefix).flatten();
    logic.set_shown(appid == vrchat::APPID);
    logic.set_open(false);
    logic.set_check_open(false);
    logic.set_ready(prefix.is_some());
    logic.set_cache_used("".into());
    if let Some(prefix) = prefix {
        let size = vrchat::cache_size(&prefix);
        logic.set_cache_max(size.max(vrchat::CACHE_MAX));
        logic.set_cache_size(size as f32);
        logic.set_linked(pictures::linked(&prefix));
    }
}

fn prefix() -> Option<Prefix> {
    Prefix::find(vrchat::APPID).filter(Prefix::ready)
}

fn show_used(ui: &MainWindow) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let used = prefix().and_then(|prefix| vrchat::cache_used(&prefix)).map(game_backup::size).unwrap_or_default();
        let _ = weak.upgrade_in_event_loop(move |ui| ui.global::<VrchatLogic>().set_cache_used(used.into()));
    });
}

fn save_cache(ui: &MainWindow, size: i32) {
    let saved = prefix().is_some_and(|prefix| vrchat::cache_size(&prefix) == size || vrchat::set_cache_size(&prefix, size).is_ok());
    if saved {
        set_status(ui, "games_vrc_cache_saved", Mood::Good);
    } else {
        set_status(ui, "games_vrc_cache_failed", Mood::Bad);
    }
}

fn link_pictures(ui: &MainWindow) {
    let Some(prefix) = prefix() else { return; };
    let linked = pictures::link(&prefix).is_ok();
    ui.global::<VrchatLogic>().set_linked(pictures::linked(&prefix));
    if linked {
        set_status(ui, "games_vrc_linked", Mood::Good);
    } else {
        set_status(ui, "games_vrc_link_failed", Mood::Bad);
    }
}

fn check(ui: &MainWindow) {
    let logic = ui.global::<VrchatLogic>();
    if logic.get_checking() {
        return;
    }
    logic.set_checking(true);
    logic.set_copied(false);
    logic.set_check_open(true);
    logic.set_checks(ModelRc::default());
    let options = Options {
        saved: steam_config::launch_options(vrchat::APPID).unwrap_or_default(),
        pending: game_settings::options(ui),
        vendor: gpu::vendor(&settings::get(GPU_KEY).unwrap_or_default()),
    };
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let findings = prefix().map(|prefix| video_check::run(&prefix, &options)).unwrap_or_default();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<VrchatLogic>();
            logic.set_problems(video_check::problems(&findings) as i32);
            logic.set_checks(ModelRc::new(VecModel::from(findings.iter().map(row).collect::<Vec<_>>())));
            logic.set_checking(false);
            show_report(&ui);
        });
    });
}

fn row(finding: &Finding) -> CheckRow {
    let state = match finding.state {
        State::Info => 0,
        State::Good => 1,
        State::Bad => 2,
        State::Warn => 3,
    };
    CheckRow { title: i18n::tr(finding.title).into(), detail: finding.detail.as_str().into(), state, fix: finding.fix.into() }
}

fn show_report(ui: &MainWindow) {
    let logic = ui.global::<VrchatLogic>();
    let lines: Vec<String> = logic
    .get_checks()
    .iter()
    .map(|row| format!("{} {}: {}", ["ℹ", "✔", "✖", "⚠"][row.state as usize], row.title, row.detail))
    .collect();
    logic.set_report(format!("{} (yakuda-connect)\n{}", i18n::tr("vrccheck_title"), lines.join("\n")).into());
}

fn fix(ui: &MainWindow, index: usize) {
    let checks = ui.global::<VrchatLogic>().get_checks();
    let Some(mut row) = checks.row_data(index) else { return; };
    game_settings::switch_on(ui, &row.fix);
    row.fix = "".into();
    row.state = 3;
    row.detail = i18n::tr("vrccheck_pending").into();
    checks.set_row_data(index, row);
    show_report(ui);
}
