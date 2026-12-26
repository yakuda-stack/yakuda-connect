use crate::logic::system::i18n;
use crate::{InstallLogic, MainWindow, SettingsLogic, TourLogic};
use slint::{ComponentHandle, StyledText};

const INSTALL: i32 = 0;
const DASHBOARD: i32 = 1;
const STREAMING: i32 = 2;
const TOOLS: i32 = 3;
const GAMES: i32 = 4;
const CONTROLS: i32 = 5;
const SETTINGS: i32 = 6;

struct Step {
    id: &'static str,
    tab: Option<i32>,
    section: i32,
    target: &'static str,
}

const fn step(id: &'static str, tab: i32, target: &'static str) -> Step {
    Step { id, tab: Some(tab), section: 0, target }
}

const fn setting(id: &'static str, section: i32, target: &'static str) -> Step {
    Step { id, tab: Some(SETTINGS), section, target }
}

const STEPS: &[Step] = &[
    Step { id: "intro", tab: None, section: 0, target: "" },
    step("install", INSTALL, "install"),
    step("server", DASHBOARD, "server"),
    step("headset", DASHBOARD, "headset"),
    step("headsets", DASHBOARD, "headsets"),
    step("autostart", DASHBOARD, "autostart"),
    step("compat", STREAMING, "compat"),
    step("encoder", STREAMING, "encoder"),
    step("tools", TOOLS, "page"),
    step("games", GAMES, "page"),
    step("controls", CONTROLS, "page"),
    setting("perf", 1, "performance"),
    setting("audio", 2, "audio"),
    setting("design", 3, "design"),
    setting("again", 0, "setup"),
    Step { id: "done", tab: None, section: 0, target: "" },
];

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<TourLogic>();
    logic.set_total(STEPS.len() as i32);

    let weak = ui.as_weak();
    logic.on_start(move || {
        let Some(ui) = weak.upgrade() else { return; };
        ui.global::<TourLogic>().set_active(true);
        show(&ui, 0);
    });

    let weak = ui.as_weak();
    logic.on_next(move || {
        let Some(ui) = weak.upgrade() else { return; };
        go(&ui, 1);
    });

    let weak = ui.as_weak();
    logic.on_back(move || {
        let Some(ui) = weak.upgrade() else { return; };
        go(&ui, -1);
    });

    let weak = ui.as_weak();
    logic.on_stop(move || {
        let Some(ui) = weak.upgrade() else { return; };
        ui.global::<TourLogic>().set_active(false);
    });

    let weak = ui.as_weak();
    logic.on_language(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        let settings = ui.global::<SettingsLogic>();
        settings.set_language_index(index);
        settings.invoke_language_changed(index);
        show(&ui, 0);
    });
}

fn go(ui: &MainWindow, by: i32) {
    let logic = ui.global::<TourLogic>();
    let index = logic.get_number() - 1 + by;
    if index < 0 || index >= STEPS.len() as i32 {
        logic.set_active(false);
        return;
    }
    show(ui, index as usize);
}

fn show(ui: &MainWindow, index: usize) {
    let Some(step) = STEPS.get(index) else { return; };
    let logic = ui.global::<TourLogic>();
    let locked = !ui.global::<InstallLogic>().get_all_installed();
    let mut text = i18n::tr(&format!("tour_{}_text", step.id));
    if let Some(tab) = step.tab {
        if locked && tab != INSTALL && tab != SETTINGS {
            ui.set_active_tab(INSTALL);
            text = format!("{text}\n\n**{}**", i18n::tr("tour_locked"));
        } else {
            ui.set_active_tab(tab);
        }
        if tab == SETTINGS {
            ui.global::<SettingsLogic>().set_section(step.section);
        }
    }
    logic.set_number(index as i32 + 1);
    logic.set_target(step.target.into());
    logic.set_title(i18n::tr(&format!("tour_{}_title", step.id)).into());
    logic.set_text(StyledText::from_markdown(&text).unwrap_or_else(|_| StyledText::from_plain_text(&text.replace("**", ""))));
    logic.set_choose_language(index == 0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_has_texts() {
        for step in STEPS {
            for part in ["title", "text"] {
                let key = format!("tour_{}_{part}", step.id);
                assert_ne!(i18n::tr(&key), key);
            }
        }
    }
}
