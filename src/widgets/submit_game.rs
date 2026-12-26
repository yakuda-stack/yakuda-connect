use crate::logic::games::suggestion;
use crate::logic::system::{diagnose, relay};
use crate::widgets::{game_settings, submit};
use crate::{GameSettingsLogic, MainWindow, SubmitGameLogic};
use slint::ComponentHandle;

const NOT_CHOSEN: i32 = -1;

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<SubmitGameLogic>();

    let weak = ui.as_weak();
    logic.on_show(move || {
        let Some(ui) = weak.upgrade() else { return; };
        show(&ui);
    });

    let weak = ui.as_weak();
    logic.on_submit(move || {
        let Some(ui) = weak.upgrade() else { return; };
        let rating = ui.global::<SubmitGameLogic>().get_rating() as usize;
        let submission = game_settings::with_saved(&ui, |settings| suggestion::submission(settings, rating));
        submit::send(&ui, String::new(), submission);
    });
}

fn show(ui: &MainWindow) {
    submit::reset(ui);
    let logic = ui.global::<SubmitGameLogic>();
    logic.set_name(ui.global::<GameSettingsLogic>().get_name());
    game_settings::with_saved(ui, |settings| {
        logic.set_proton(settings.proton.into());
        logic.set_options(diagnose::redact(settings.options).into());
    });
    logic.set_rating(NOT_CHOSEN);
    logic.set_system("…".into());
    logic.set_open(true);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let mut parts = vec![diagnose::distro()];
        parts.extend(relay::hardware().into_iter().map(|(name, value)| format!("{name}: {value}")));
        let _ = weak.upgrade_in_event_loop(move |ui| ui.global::<SubmitGameLogic>().set_system(parts.join(" · ").into()));
    });
}
