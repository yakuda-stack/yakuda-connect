use crate::logic::system::i18n;
use crate::logic::system::relay::{self, Sender, Submission};
use crate::{MainWindow, SubmitLogic};
use slint::ComponentHandle;
use std::cell::RefCell;

thread_local! {
    static LAST: RefCell<Option<(String, Submission)>> = const { RefCell::new(None) };
}

pub fn setup(ui: &MainWindow) {
    let weak = ui.as_weak();
    ui.global::<SubmitLogic>().on_again(move || {
        let Some(ui) = weak.upgrade() else { return; };
        if let Some((before, submission)) = LAST.with_borrow(Clone::clone) {
            send(&ui, before, submission);
        }
    });
}

pub fn reset(ui: &MainWindow) {
    LAST.set(None);
    let logic = ui.global::<SubmitLogic>();
    logic.set_note(Default::default());
    logic.set_finished(false);
    logic.set_failed(false);
    logic.set_result(Default::default());
}

pub fn problem(ui: &MainWindow, text: String) {
    let logic = ui.global::<SubmitLogic>();
    logic.set_failed(true);
    logic.set_result(text.into());
}

pub fn finish(ui: &MainWindow, text: String) {
    let logic = ui.global::<SubmitLogic>();
    logic.set_failed(false);
    logic.set_result(text.into());
    logic.set_finished(true);
}

pub fn send(ui: &MainWindow, before: String, submission: Submission) {
    LAST.set(Some((before.clone(), submission.clone())));
    let line = move |text: String| format!("{before} {text}").trim().to_string();
    finish(ui, line(i18n::tr("own_tool_sending")));
    let logic = ui.global::<SubmitLogic>();
    logic.set_sending(true);
    let sender = Sender { contact_type: logic.get_contact_type() as usize, contact: logic.get_contact().into(), note: logic.get_note().into() };
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let result = relay::submit(&submission, &sender);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            ui.global::<SubmitLogic>().set_sending(false);
            match result {
                Ok(()) => finish(&ui, line(i18n::tr("own_tool_submitted"))),
                Err(err) => problem(&ui, line(err)),
            }
        });
    });
}
