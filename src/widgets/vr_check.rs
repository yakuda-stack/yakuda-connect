use crate::logic::games::vr_check;
use crate::logic::system::i18n;
use crate::{MainWindow, VrCheckLogic};
use slint::ComponentHandle;
use std::cell::RefCell;

const STREAMING_TAB: i32 = 2;

type Start = Box<dyn FnOnce(&MainWindow)>;

thread_local! {
    static WAITING: RefCell<Option<Start>> = const { RefCell::new(None) };
}

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<VrCheckLogic>();

    let weak = ui.as_weak();
    logic.on_answer(move |start| {
        let Some(ui) = weak.upgrade() else { return; };
        close(&ui);
        let waiting = WAITING.take();
        if let Some(go) = waiting.filter(|_| start) {
            go(&ui);
        }
    });

    let weak = ui.as_weak();
    logic.on_open_streaming(move || {
        let Some(ui) = weak.upgrade() else { return; };
        close(&ui);
        WAITING.set(None);
        ui.set_active_tab(STREAMING_TAB);
    });
}

pub fn before_start(ui: &MainWindow, appid: &str, name: &str, go: impl FnOnce(&MainWindow) + 'static) {
    WAITING.set(Some(Box::new(go)));
    let (appid, name) = (appid.to_string(), name.to_string());
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let problem = vr_check::problem(&appid);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            if let Some(problem) = problem {
                let logic = ui.global::<VrCheckLogic>();
                logic.set_text(i18n::tr(problem.key()).replace("{name}", &name).into());
                logic.set_never(false);
                logic.set_open(true);
            } else if let Some(go) = WAITING.take() {
                go(&ui);
            }
        });
    });
}

fn close(ui: &MainWindow) {
    let logic = ui.global::<VrCheckLogic>();
    logic.set_open(false);
    if logic.get_never() {
        vr_check::switch_off();
    }
}
