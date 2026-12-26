use crate::logic::system::terminals::{self, Terminal};
use crate::logic::system::{i18n, shell};
use crate::{MainWindow, SettingsLogic, TerminalItem, TerminalLogic};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

const SECTION: i32 = 4;
const GREY: i32 = 0;
const GREEN: i32 = 2;
const RED: i32 = 3;

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<TerminalLogic>();

    let weak = ui.as_weak();
    logic.on_refresh(move || {
        let Some(ui) = weak.upgrade() else { return; };
        if ui.global::<SettingsLogic>().get_section() == SECTION {
            refresh(&ui);
        }
    });

    let weak = ui.as_weak();
    logic.on_choose(move |name| {
        let Some(ui) = weak.upgrade() else { return; };
        terminals::choose(&name);
        say(&ui, String::new(), GREY);
        refresh(&ui);
    });

    let weak = ui.as_weak();
    logic.on_remove(move |name| {
        let Some(ui) = weak.upgrade() else { return; };
        terminals::remove(&name);
        say(&ui, String::new(), GREY);
        refresh(&ui);
    });

    let weak = ui.as_weak();
    logic.on_add(move || {
        let Some(ui) = weak.upgrade() else { return; };
        add(&ui);
    });

    let weak = ui.as_weak();
    logic.on_test(move || {
        let Some(ui) = weak.upgrade() else { return; };
        test(&ui);
    });
}

fn refresh(ui: &MainWindow) {
    let (shown, others): (Vec<Terminal>, Vec<Terminal>) = terminals::list().into_iter().partition(|terminal| terminal.own || terminal.found());
    let favourite = terminals::favourite();
    let known = shown.iter().any(|terminal| terminal.name == favourite && terminal.found());
    let items: Vec<TerminalItem> = shown.iter().map(item).collect();
    let others: Vec<String> = others.into_iter().map(|terminal| terminal.name).collect();
    let logic = ui.global::<TerminalLogic>();
    logic.set_items(ModelRc::new(VecModel::from(items)));
    logic.set_favourite(if known { favourite.into() } else { SharedString::new() });
    logic.set_automatic(terminals::automatic().map(|terminal| terminal.name).unwrap_or_default().into());
    logic.set_others(others.join(", ").into());
}

fn item(terminal: &Terminal) -> TerminalItem {
    TerminalItem {
        name: terminal.name.as_str().into(),
        options: terminal.options.as_str().into(),
        found: terminal.found(),
        own: terminal.own,
    }
}

fn add(ui: &MainWindow) {
    let logic = ui.global::<TerminalLogic>();
    let name = logic.get_new_name().trim().to_string();
    if name.is_empty() {
        return;
    }
    if !shell::find_in_path(&name) {
        say(ui, i18n::tr("terminal_not_there").replace("{name}", &name), RED);
        return;
    }
    terminals::add(&name, logic.get_new_options().trim());
    logic.set_new_name("".into());
    logic.set_new_options("".into());
    say(ui, i18n::tr("terminal_added").replace("{name}", &name), GREEN);
    refresh(ui);
}

fn test(ui: &MainWindow) {
    let Some(terminal) = terminals::active() else { return; };
    ui.global::<TerminalLogic>().set_testing(true);
    say(ui, i18n::tr("terminal_testing"), GREY);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let works = shell::try_terminal(&terminal, &i18n::tr("terminal_test_text"));
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let (key, level) = if works { ("terminal_works", GREEN) } else { ("terminal_fails", RED) };
            say(&ui, i18n::tr(key).replace("{name}", &terminal.name), level);
            ui.global::<TerminalLogic>().set_testing(false);
        });
    });
}

fn say(ui: &MainWindow, text: String, level: i32) {
    let logic = ui.global::<TerminalLogic>();
    logic.set_message(text.into());
    logic.set_message_level(level);
}
