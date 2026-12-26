use crate::logic::config::settings;
use crate::logic::system::shell::{TERMINALS, find_in_path};
use serde::{Deserialize, Serialize};

const FAVOURITE_KEY: &str = "terminal_favourite";
const OWN_KEY: &str = "terminal_own";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Terminal {
    pub name: String,
    pub options: String,
    #[serde(skip)]
    pub own: bool,
}

impl Terminal {
    pub fn found(&self) -> bool {
        find_in_path(&self.name)
    }
}

pub fn known() -> Vec<Terminal> {
    TERMINALS.iter().map(|(name, flags)| Terminal { name: name.to_string(), options: flags.join(" "), own: false }).collect()
}

pub fn own() -> Vec<Terminal> {
    parse(&settings::get(OWN_KEY).unwrap_or_default())
}

pub fn list() -> Vec<Terminal> {
    let own = own();
    let mut list = known();
    list.retain(|terminal| own.iter().all(|other| other.name != terminal.name));
    list.extend(own);
    list
}

pub fn favourite() -> String {
    settings::get(FAVOURITE_KEY).unwrap_or_default()
}

pub fn choose(name: &str) {
    settings::set(FAVOURITE_KEY, name);
}

pub fn automatic() -> Option<Terminal> {
    pick(list().into_iter().filter(Terminal::found).collect(), "")
}

pub fn active() -> Option<Terminal> {
    pick(list().into_iter().filter(Terminal::found).collect(), &favourite())
}

pub fn add(name: &str, options: &str) {
    let mut own = own();
    own.retain(|terminal| terminal.name != name);
    own.push(Terminal { name: name.to_string(), options: options.to_string(), own: true });
    save(&own);
}

pub fn remove(name: &str) {
    let mut own = own();
    own.retain(|terminal| terminal.name != name);
    save(&own);
    if favourite() == name {
        choose("");
    }
}

fn save(own: &[Terminal]) {
    if let Ok(text) = serde_json::to_string(own) {
        settings::set(OWN_KEY, &text);
    }
}

fn parse(text: &str) -> Vec<Terminal> {
    let list: Vec<Terminal> = serde_json::from_str(text).unwrap_or_default();
    list.into_iter().map(|terminal| Terminal { own: true, ..terminal }).collect()
}

fn pick(found: Vec<Terminal>, favourite: &str) -> Option<Terminal> {
    let index = found.iter().position(|terminal| terminal.name == favourite).unwrap_or(0);
    found.into_iter().nth(index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn favourite_wins_and_a_missing_one_falls_back() {
        let found: Vec<Terminal> = known().into_iter().filter(|terminal| ["konsole", "kitty"].contains(&terminal.name.as_str())).collect();
        let name = |favourite: &str| pick(found.clone(), favourite).map(|terminal| terminal.name);
        assert_eq!(name("").as_deref(), Some("konsole"));
        assert_eq!(name("kitty").as_deref(), Some("kitty"));
        assert_eq!(name("ghostty").as_deref(), Some("konsole"));
        assert_eq!(pick(Vec::new(), "kitty"), None);
    }

    #[test]
    fn own_terminals_survive_saving() {
        let own = Terminal { name: "ghostty".into(), options: "-e".into(), own: true };
        let text = serde_json::to_string(std::slice::from_ref(&own)).unwrap_or_default();
        assert_eq!(parse(&text), [own]);
        assert!(parse("").is_empty());
    }
}
