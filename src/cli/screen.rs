use crate::logic::system::i18n::tr;
use std::fmt::Display;
use std::io::{self, IsTerminal, Write};

pub fn say(text: impl Display) {
    let _ = writeln!(io::stdout(), "{text}");
}

pub fn bold(text: &str) -> String {
    paint(1, text)
}

pub fn dim(text: &str) -> String {
    paint(2, text)
}

pub fn red(text: &str) -> String {
    paint(31, text)
}

pub fn green(text: &str) -> String {
    paint(32, text)
}

pub fn yellow(text: &str) -> String {
    paint(33, text)
}

fn paint(code: u8, text: &str) -> String {
    if io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none() {
        format!("\x1b[{code}m{text}\x1b[0m")
    } else {
        text.to_string()
    }
}

pub fn row(name: &str, text: &str) {
    say(format!("{} {text}", bold(&format!("{name:<14}"))));
}

pub fn interactive() -> bool {
    io::stdin().is_terminal() && io::stdout().is_terminal()
}

pub fn ask(question: &str) -> Option<String> {
    let mut out = io::stdout();
    let _ = write!(out, "{question} ");
    let _ = out.flush();
    let mut answer = String::new();
    match io::stdin().read_line(&mut answer) {
        Ok(0) | Err(_) => {
            say("");
            None
        }
        Ok(_) => Some(answer.trim().to_string()),
    }
}

pub fn yes(question: &str) -> bool {
    ask(&format!("{question} [{}/N]", tr("cli_yes_key"))).is_some_and(|answer| is_yes(&answer))
}

pub fn yes_unless_no(question: &str) -> Option<bool> {
    ask(&format!("{question} [{}/n]", tr("cli_yes_key").to_uppercase())).map(|answer| !is_no(&answer))
}

pub fn is_yes(answer: &str) -> bool {
    ["j", "ja", "y", "yes", "o", "oui"].contains(&answer.to_lowercase().as_str())
}

pub fn is_no(answer: &str) -> bool {
    ["n", "nein", "no", "non"].contains(&answer.to_lowercase().as_str())
}

pub fn pick(entries: &[(String, String)], current: usize, value: Option<&str>) -> Option<usize> {
    let number = |text: &str| text.parse::<usize>().ok().filter(|index| *index < entries.len());
    if let Some(value) = value {
        if let Some(index) = number(value) {
            say(format!("→ {}", entries[index].0));
            return Some(index);
        }
        say(red(&tr("cli_bad_choice").replace("{value}", value)));
    }
    for (index, (text, hint)) in entries.iter().enumerate() {
        let mark = if index == current { green("●") } else { " ".to_string() };
        say(format!("  {mark} {}  {text}", bold(&index.to_string())));
        if !hint.is_empty() {
            say(format!("       {}", dim(hint)));
        }
    }
    if value.is_some() || !interactive() {
        return None;
    }
    say("");
    let answer = ask(&tr("cli_pick_prompt")).filter(|answer| !answer.is_empty())?;
    let index = number(&answer);
    if index.is_none() {
        say(red(&tr("cli_bad_choice").replace("{value}", &answer)));
    }
    index
}
