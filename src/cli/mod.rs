mod choices;
mod cleanup;
mod host;
mod pairing;
mod screen;
mod server;
pub mod shortcuts;

use crate::cli::screen::{bold, dim, red, say};
use crate::logic::system::{i18n::{self, tr}, log};

pub const ARGUMENT: &str = "--cli";
const VERSION: &str = "--version";
const UNKNOWN: i32 = 2;
const STATUS: &str = "status";
const NAME_WIDTH: usize = 22;

struct Command {
    name: &'static str,
    value: &'static str,
    help: &'static str,
    run: fn(Option<&str>) -> i32,
}

const COMMANDS: [Command; 10] = [
    Command { name: "help", value: "", help: "cli_help_help", run: help },
    Command { name: STATUS, value: "", help: "cli_help_status", run: server::status },
    Command { name: "wivrn-toggle", value: "", help: "cli_help_toggle", run: server::toggle },
    Command { name: "openvr", value: "[nr]", help: "cli_help_openvr", run: choices::openvr },
    Command { name: "encoder", value: "[nr|name]", help: "cli_help_encoder", run: choices::encoder },
    Command { name: "gpu", value: "[nr]", help: "cli_help_gpu", run: choices::gpu },
    Command { name: "killapps", value: "", help: "cli_help_killapps", run: server::close_programs },
    Command { name: "autostart-reset", value: "", help: "cli_help_autostart_reset", run: server::rearm },
    Command { name: "pairing", value: "", help: "cli_help_pairing", run: pairing::run },
    Command { name: "cleanup", value: "[list]", help: "cli_help_cleanup", run: cleanup::run },
];

pub fn run_if_asked() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (first, rest) = args.split_first()?;
    if first == VERSION {
        say(concat!("yakuda-connect ", env!("CARGO_PKG_VERSION")));
        return Some(0);
    }
    if !first.eq_ignore_ascii_case(ARGUMENT) {
        return None;
    }
    i18n::load_saved();
    let Some(asked) = rest.first() else {
        return Some(menu());
    };
    let value = rest.get(1).map(String::as_str);
    Some(match asked.to_lowercase().as_str() {
        host::COMMAND => {
            log::start();
            host::run(value)
        }
        "setup" => shortcuts::set_up(),
        "remove" => shortcuts::remove(),
        _ => match find(asked) {
            Some(command) => (command.run)(value),
            None => {
                say(red(&tr("cli_unknown").replace("{name}", asked)));
                help(None);
                UNKNOWN
            }
        },
    })
}

fn find(asked: &str) -> Option<&'static Command> {
    let asked = asked.to_lowercase();
    let name = asked.strip_prefix(shortcuts::PREFIX).unwrap_or(&asked);
    COMMANDS.iter().find(|command| command.name == name)
}

fn help(_: Option<&str>) -> i32 {
    title();
    say("");
    for command in &COMMANDS {
        let name = format!("{}{} {}", shortcuts::PREFIX, command.name, command.value);
        say(format!("  {} {}", bold(&format!("{:<NAME_WIDTH$}", name.trim())), tr(command.help)));
    }
    say("");
    say(dim(&tr("cli_help_footer")));
    say(dim(&tr("cli_help_case")));
    0
}

fn menu() -> i32 {
    title();
    let mut chosen = String::new();
    loop {
        if chosen != STATUS {
            say("");
            server::status(None);
        }
        say("");
        for (index, command) in COMMANDS.iter().enumerate().skip(1) {
            say(format!("  {}  {}", bold(&index.to_string()), tr(command.help)));
        }
        say(format!("  {}  {}", bold("q"), tr("cli_quit")));
        say("");
        let Some(answer) = screen::ask(&tr("cli_pick_prompt")).filter(|answer| !answer.is_empty() && !answer.eq_ignore_ascii_case("q")) else {
            return 0;
        };
        if let Some(command) = answer.parse().ok().and_then(|index: usize| COMMANDS.get(index)) {
            say("");
            (command.run)(None);
            chosen = command.name.to_string();
        }
    }
}

fn title() {
    say(bold(&format!("Yakuda Connect {} — {}", env!("CARGO_PKG_VERSION"), tr("cli_title"))));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upper_and_lower_case_do_not_matter() {
        for asked in ["yc-gpu", "YC-GPU", "Yc-Gpu", "gpu", "GPU"] {
            assert_eq!(find(asked).map(|command| command.name), Some("gpu"));
        }
        assert!(find("yc-nothing").is_none());
    }
}
