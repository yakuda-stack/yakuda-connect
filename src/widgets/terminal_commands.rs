use crate::cli::ARGUMENT;
use crate::cli::shortcuts::{self, State};
use crate::logic::system::{i18n, restart, shell};
use crate::{CommandsLogic, MainWindow};
use slint::ComponentHandle;

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<CommandsLogic>();
    logic.set_names(shortcuts::names().join(" · ").into());

    let weak = ui.as_weak();
    logic.on_refresh(move || {
        let Some(ui) = weak.upgrade() else { return; };
        show(&ui);
    });

    let weak = ui.as_weak();
    logic.on_install(move || {
        let Some(ui) = weak.upgrade() else { return; };
        install(&ui);
    });

    let weak = ui.as_weak();
    logic.on_remove(move || {
        let Some(ui) = weak.upgrade() else { return; };
        shortcuts::uninstall_here();
        say(&ui, String::new());
        show(&ui);
    });

    let weak = ui.as_weak();
    logic.on_open(move || {
        let Some(ui) = weak.upgrade() else { return; };
        open(&ui);
    });
}

fn show(ui: &MainWindow) {
    let state = match shortcuts::state() {
        State::Missing => 0,
        State::Ready => 1,
        State::Outdated => 2,
    };
    let logic = ui.global::<CommandsLogic>();
    let provided = shortcuts::provided();
    logic.set_provided(provided.is_some());
    logic.set_folder(provided.unwrap_or_else(shortcuts::folder).display().to_string().into());
    logic.set_state(state);
}

fn install(ui: &MainWindow) {
    ui.global::<CommandsLogic>().set_busy(true);
    say(ui, String::new());
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let text = match shortcuts::install_here() {
            Ok(report) => shortcuts::warnings(&report).join("\n\n"),
            Err(err) => i18n::tr("cli_setup_failed").replace("{error}", &err.to_string()),
        };
        let _ = weak.upgrade_in_event_loop(move |ui| {
            ui.global::<CommandsLogic>().set_busy(false);
            say(&ui, text);
            show(&ui);
        });
    });
}

fn open(ui: &MainWindow) {
    let Some((mut terminal, program)) = shell::terminal_command().zip(restart::program()) else {
        say(ui, i18n::tr("tools_no_terminal"));
        return;
    };
    match terminal.arg(program).arg(ARGUMENT).spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || child.wait());
            say(ui, String::new());
        }
        Err(err) => say(ui, err.to_string()),
    }
}

fn say(ui: &MainWindow, text: String) {
    ui.global::<CommandsLogic>().set_message(text.into());
}
