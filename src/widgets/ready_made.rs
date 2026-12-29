use crate::logic::first_run::progress::{self, Progress};
use crate::logic::system::ready_made;
use crate::widgets::first_run;
use crate::{MainWindow, ReadyMadeLogic};
use slint::{ComponentHandle, Timer, TimerMode};
use std::cell::RefCell;
use std::time::Duration;

const LOOK: Duration = Duration::from_secs(3);

thread_local! {
    static TIMER: RefCell<Option<Timer>> = const { RefCell::new(None) };
}

pub fn setup(ui: &MainWindow) {
    let weak = ui.as_weak();
    ui.global::<ReadyMadeLogic>().on_close(move || {
        let Some(ui) = weak.upgrade() else { return; };
        ui.global::<ReadyMadeLogic>().set_open(false);
    });

    if ready_made::is_done() {
        return;
    }
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let Some(command) = ready_made::look() else { return; };
        let _ = weak.upgrade_in_event_loop(move |ui| wait_for_dashboard(&ui, command));
    });
}

fn wait_for_dashboard(ui: &MainWindow, command: String) {
    ui.global::<ReadyMadeLogic>().set_command(command.into());
    let timer = Timer::default();
    let weak = ui.as_weak();
    timer.start(TimerMode::Repeated, LOOK, move || {
        let Some(ui) = weak.upgrade() else { return; };
        if may_show(&ui) {
            stop_waiting();
            ready_made::finish();
            ui.global::<ReadyMadeLogic>().set_open(true);
        }
    });
    TIMER.set(Some(timer));
}

fn stop_waiting() {
    TIMER.with_borrow(|timer| {
        if let Some(timer) = timer {
            timer.stop();
        }
    });
}

fn may_show(ui: &MainWindow) -> bool {
    progress::load() == Progress::Done && first_run::may_start(ui)
}
