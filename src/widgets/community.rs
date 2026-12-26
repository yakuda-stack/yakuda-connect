use crate::logic::system::release_notes::{self, Kind, Notes};
use crate::logic::system::{diagnose, i18n, log, shell};
use crate::widgets::{app_update, feedback, slint_extras};
use crate::{CommunityLogic, MainWindow, NoteLine};
use slint::{ComponentHandle, ModelRc, StyledText, VecModel};
use std::fs;

const DISCORD: &str = "https://discord.gg/ShNKvvZu74";
const DONATE: &str = "https://ko-fi.com/yakuda_";
const GITHUB: &str = "https://github.com/yakuda-stack/yakuda-connect";
const REPORT_NAME: &str = "yakuda-connect-diagnose.txt";

pub fn setup(ui: &MainWindow) {
    app_update::setup(ui);
    feedback::setup(ui);
    let logic = ui.global::<CommunityLogic>();
    logic.set_version(format!("v{} (Rust)", env!("CARGO_PKG_VERSION")).into());

    logic.on_discord(|| {
        shell::open_url(DISCORD);
    });

    logic.on_donate(|| {
        shell::open_url(DONATE);
    });

    logic.on_github(|| {
        shell::open_url(GITHUB);
    });

    let weak = ui.as_weak();
    logic.on_changelog(move || {
        let Some(ui) = weak.upgrade() else { return; };
        show_notes(&ui, Notes::Changelog, "changelog_title");
    });

    let weak = ui.as_weak();
    logic.on_highlights(move || {
        let Some(ui) = weak.upgrade() else { return; };
        show_notes(&ui, Notes::Highlights, "highlights_title");
    });

    let weak = ui.as_weak();
    logic.on_log_open(move || {
        let Some(ui) = weak.upgrade() else { return; };
        let path = log::path();
        if path.is_file() && shell::open_url(&path.display().to_string()) {
            tell(&ui, "", false);
        } else {
            tell(&ui, &i18n::tr("diag_no_log"), true);
        }
    });

    let weak = ui.as_weak();
    logic.on_log_copy(move || {
        let Some(ui) = weak.upgrade() else { return; };
        copy(&ui, &diagnose::redact(&log::tail()), "diag_copied");
    });

    let weak = ui.as_weak();
    logic.on_report_copy(move || {
        let Some(ui) = weak.upgrade() else { return; };
        with_report(&ui, false, |ui, report| copy(ui, &report, "diag_report_copied"));
    });

    let weak = ui.as_weak();
    logic.on_report_save(move || {
        let Some(ui) = weak.upgrade() else { return; };
        with_report(&ui, true, save);
    });
}

fn show_notes(ui: &MainWindow, notes: Notes, title: &str) {
    let lines: Vec<NoteLine> = release_notes::lines(notes)
    .into_iter()
    .map(|line| NoteLine {
        kind: match line.kind {
            Kind::Version => 0,
            Kind::Bullet => 1,
            Kind::Text => 2,
        },
        text: styled(&if line.kind == Kind::Version { format!("**{}**", line.text) } else { line.text }),
    })
    .collect();
    let logic = ui.global::<CommunityLogic>();
    logic.set_notes_title(i18n::tr(title).into());
    logic.set_notes(ModelRc::new(VecModel::from(lines)));
    logic.set_notes_open(true);
}

fn styled(text: &str) -> StyledText {
    StyledText::from_markdown(text).unwrap_or_else(|_| StyledText::from_plain_text(&text.replace("**", "").replace('`', "")))
}

fn with_report(ui: &MainWindow, with_log: bool, done: fn(&MainWindow, String)) {
    let logic = ui.global::<CommunityLogic>();
    if logic.get_busy() {
        return;
    }
    logic.set_busy(true);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let report = diagnose::report(with_log);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            ui.global::<CommunityLogic>().set_busy(false);
            done(&ui, report);
        });
    });
}

fn copy(ui: &MainWindow, text: &str, key: &str) {
    if text.is_empty() {
        tell(ui, &i18n::tr("diag_no_log"), true);
        return;
    }
    slint_extras::copy(ui, text);
    tell(ui, &i18n::tr(key).replace("{lines}", &text.lines().count().to_string()), false);
}

fn save(ui: &MainWindow, report: String) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let Some(path) = rfd::FileDialog::new().set_file_name(REPORT_NAME).add_filter("Text", &["txt"]).save_file() else { return; };
        let result = fs::write(&path, report);
        let _ = weak.upgrade_in_event_loop(move |ui| match result {
            Ok(()) => tell(&ui, &i18n::tr("diag_saved").replace("{path}", &path.display().to_string()), false),
            Err(err) => tell(&ui, &i18n::tr("diag_save_failed").replace("{err}", &err.to_string()), true),
        });
    });
}

fn tell(ui: &MainWindow, text: &str, bad: bool) {
    let logic = ui.global::<CommunityLogic>();
    logic.set_message(text.into());
    logic.set_message_bad(bad);
}
