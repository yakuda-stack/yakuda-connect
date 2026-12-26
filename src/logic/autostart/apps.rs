use crate::logic::autostart::tool_match;
use crate::logic::system::shell;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const FILE: &str = ".config/yakuda-connect-rust/autostart.json";

#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct App {
    pub name: String,
    pub cmd: String,
    pub debug: bool,
    pub kill: String,
    pub icon: String,
    pub enabled: bool,
    pub instant: bool,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Rule {
    pub id: u64,
    pub name: String,
    pub enabled: bool,
    pub triggers: Vec<String>,
    pub apps: Vec<App>,
    pub stop_with: bool,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct AutostartFile {
    apps: Vec<App>,
    rules: Vec<Rule>,
}

impl Default for App {
    fn default() -> Self {
        Self {
            name: String::new(),
            cmd: String::new(),
            debug: false,
            kill: String::new(),
            icon: String::new(),
            enabled: true,
            instant: false,
        }
    }
}

impl Default for Rule {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            enabled: true,
            triggers: Vec::new(),
            apps: Vec::new(),
            stop_with: true,
        }
    }
}

impl App {
    pub fn set_cmd(&mut self, cmd: &str) {
        self.name = name_for(cmd);
        self.cmd = cmd.trim().to_string();
    }

    pub fn set_all(&mut self, name: &str, cmd: &str, debug: bool, kill: &str) {
        let old_cmd = self.cmd.clone();
        let trimmed = cmd.trim();
        let path = Path::new(trimmed);
        if path.is_file() {
            self.set_cmd(&shell::quote_if_needed(trimmed));
        } else {
            self.set_cmd(trimmed);
        }
        if !name.trim().is_empty() {
            self.name = name.trim().to_string();
        }
        self.debug = debug;
        self.kill = kill.trim().to_string();
        if self.cmd != old_cmd {
            self.icon.clear();
        }
    }
}

impl Rule {
    pub fn new() -> Self {
        let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|time| time.as_millis() as u64)
        .unwrap_or(1);
        Self { id, ..Self::default() }
    }

    pub fn armed(&self) -> bool {
        self.enabled
        && self.triggers.iter().any(|trigger| !trigger.trim().is_empty())
        && self.apps.iter().any(|app| !app.cmd.trim().is_empty())
    }
}

pub fn load() -> Vec<App> {
    read().apps
}

pub fn load_rules() -> Vec<Rule> {
    let mut rules = read().rules;
    for (index, rule) in rules.iter_mut().enumerate() {
        if rule.id == 0 {
            rule.id = index as u64 + 1;
        }
    }
    rules
}

pub fn add(list: &mut Vec<App>, name: &str, cmd: &str, icon: String) -> bool {
    if list.iter().any(|app| tool_match::same_program(&app.cmd, cmd)) {
        return false;
    }
    list.push(App { name: name.into(), cmd: cmd.into(), icon, ..App::default() });
    true
}

pub fn save(apps: &[App]) -> Result<(), String> {
    let mut file = read();
    file.apps = apps.to_vec();
    write(&file)
}

pub fn save_rules(rules: &[Rule]) -> Result<(), String> {
    let mut file = read();
    file.rules = rules.to_vec();
    write(&file)
}

fn read() -> AutostartFile {
    fs::read_to_string(path())
    .ok()
    .and_then(|text| serde_json::from_str::<AutostartFile>(&text).ok())
    .unwrap_or_default()
}

fn write(file: &AutostartFile) -> Result<(), String> {
    let path = path();
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(file).map_err(|e| e.to_string())?;
    fs::write(path, text).map_err(|e| e.to_string())
}

fn name_for(cmd: &str) -> String {
    tool_match::display_name(cmd)
}

fn path() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(FILE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_is_added_only_once_and_switched_on() {
        let mut list = Vec::new();
        assert!(add(&mut list, "WayVR", "/home/x/tools/wayvr/wayvr.AppImage", String::new()));
        assert!(list[0].enabled && list[0].name == "WayVR");
        list[0].enabled = false;
        assert!(!add(&mut list, "WayVR", "wayvr", String::new()));
        assert!(list.len() == 1 && !list[0].enabled);
    }
}
