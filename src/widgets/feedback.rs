use crate::logic::system::diagnose;
use crate::logic::system::relay::Submission;
use crate::widgets::submit;
use crate::{FeedbackLogic, MainWindow};
use serde_json::Value;
use slint::ComponentHandle;

const KINDS: [&str; 3] = ["bug", "wish", "feedback"];
const BUG: i32 = 0;

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<FeedbackLogic>();

    let weak = ui.as_weak();
    logic.on_show(move |kind| {
        let Some(ui) = weak.upgrade() else { return; };
        submit::reset(&ui);
        let logic = ui.global::<FeedbackLogic>();
        logic.set_kind(kind);
        logic.set_title(Default::default());
        logic.set_text(Default::default());
        logic.set_attach(true);
        logic.set_preview(Default::default());
        logic.set_open(true);
    });

    let weak = ui.as_weak();
    logic.on_look(move || {
        let Some(ui) = weak.upgrade() else { return; };
        with_report(&ui, |ui, report| ui.global::<FeedbackLogic>().set_preview(report.into()));
    });

    let weak = ui.as_weak();
    logic.on_send(move || {
        let Some(ui) = weak.upgrade() else { return; };
        let logic = ui.global::<FeedbackLogic>();
        if logic.get_kind() == BUG && logic.get_attach() {
            with_report(&ui, send);
        } else {
            send(&ui, String::new());
        }
    });
}

fn with_report(ui: &MainWindow, done: fn(&MainWindow, String)) {
    let logic = ui.global::<FeedbackLogic>();
    if logic.get_busy() {
        return;
    }
    logic.set_busy(true);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let report = diagnose::report(true);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            ui.global::<FeedbackLogic>().set_busy(false);
            done(&ui, report);
        });
    });
}

fn send(ui: &MainWindow, logs: String) {
    let logic = ui.global::<FeedbackLogic>();
    let Some(kind) = KINDS.get(logic.get_kind() as usize) else { return; };
    let submission = Submission {
        kind,
        title: logic.get_title().trim().into(),
        text: logic.get_text().trim().into(),
        link: String::new(),
        entry: Value::Null,
        hardware: false,
        logs,
    };
    submit::send(ui, String::new(), submission);
}
