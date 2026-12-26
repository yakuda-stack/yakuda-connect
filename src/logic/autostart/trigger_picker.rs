use crate::logic::autostart::{desktop_apps, icon_find, kill_suggest, picker, process_watch};
use crate::logic::tools::steam;
use std::path::PathBuf;

const STEAM_RUN: &str = "steam://rungameid/";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TriggerOrigin {
    Steam,
    Installed,
    Running,
}

impl TriggerOrigin {
    pub const ALL: [TriggerOrigin; 3] = [TriggerOrigin::Steam, TriggerOrigin::Installed, TriggerOrigin::Running];

    pub fn index(self) -> usize {
        match self {
            TriggerOrigin::Steam => 0,
            TriggerOrigin::Installed => 1,
            TriggerOrigin::Running => 2,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            TriggerOrigin::Steam => "dashboard_autostart_trigger_steam",
            TriggerOrigin::Installed => "dashboard_autostart_trigger_installed",
            TriggerOrigin::Running => "dashboard_autostart_trigger_running",
        }
    }
}

#[derive(Clone)]
pub struct TriggerCandidate {
    pub name: String,
    pub trigger: String,
    pub icon: Option<PathBuf>,
    pub origin: TriggerOrigin,
}

pub fn all() -> Vec<TriggerCandidate> {
    let mut list = games();
    let mut keys: Vec<String> = list.iter().map(|found| key_of(&found.trigger)).collect();
    let installed = installed(&mut keys);
    let running = running(&keys);
    list.extend(installed);
    list.extend(running);
    list
}

pub fn icon_for(trigger: &str) -> Option<PathBuf> {
    if process_watch::command_text(trigger).is_some() {
        return None;
    }
    let key = process_watch::match_key(trigger).trim();
    if key.is_empty() {
        return None;
    }
    if let Some(appid) = key.strip_prefix("AppId=") {
        return steam::game_icon(appid);
    }
    icon_find::for_command(key).or_else(|| {
        (key.matches('.').count() >= 2).then(|| icon_find::for_command(&format!("flatpak run {key}"))).flatten()
    })
}

fn games() -> Vec<TriggerCandidate> {
    steam::installed_games()
    .into_iter()
    .map(|(appid, name)| TriggerCandidate {
        trigger: format!("{name} [AppId={appid}]"),
         icon: steam::game_icon(&appid),
         name,
         origin: TriggerOrigin::Steam,
    })
    .collect()
}

fn installed(keys: &mut Vec<String>) -> Vec<TriggerCandidate> {
    let tools = picker::tools().into_iter().filter_map(|tool| candidate(tool.name, &tool.cmd, tool.icon));
    let desktop = desktop_apps::all().into_iter().filter_map(|app| candidate(app.name, &app.cmd, app.icon));
    let mut list: Vec<TriggerCandidate> = Vec::new();
    for found in tools.chain(flatpaks()).chain(desktop) {
        let key = key_of(&found.trigger);
        if keys.contains(&key) {
            continue;
        }
        keys.push(key);
        list.push(found);
    }
    list.sort_by_key(|found| (found.icon.is_none(), found.name.to_lowercase()));
    list
}

fn flatpaks() -> Vec<TriggerCandidate> {
    picker::flatpaks()
    .into_iter()
    .filter_map(|flat| {
        let id = kill_suggest::flatpak(&flat.cmd)?;
        Some(TriggerCandidate {
            trigger: format!("{} [{id}]", flat.name),
             name: flat.name,
             icon: flat.icon,
             origin: TriggerOrigin::Installed,
        })
    })
    .collect()
}

fn running(keys: &[String]) -> Vec<TriggerCandidate> {
    let mut list: Vec<TriggerCandidate> = process_watch::list_programs(&steam::tool_dirs())
    .into_iter()
    .filter(|name| {
        let key = process_watch::norm(name);
        !keys.iter().any(|known| *known == key || (key.chars().count() == 15 && known.starts_with(&key)))
    })
    .map(|name| TriggerCandidate {
        trigger: name.clone(),
         icon: icon_find::for_command(&name),
         name,
         origin: TriggerOrigin::Running,
    })
    .collect();
    list.sort_by_key(|candidate| (candidate.icon.is_none(), candidate.name.to_lowercase()));
    list
}

fn candidate(name: String, cmd: &str, icon: Option<PathBuf>) -> Option<TriggerCandidate> {
    let trigger = trigger_for(&name, cmd)?;
    Some(TriggerCandidate { name, trigger, icon, origin: TriggerOrigin::Installed })
}

fn trigger_for(name: &str, cmd: &str) -> Option<String> {
    if let Some(appid) = steam_appid(cmd) {
        return Some(format!("{name} [AppId={appid}]"));
    }
    let program = kill_suggest::program(cmd);
    if program.is_empty() {
        return None;
    }
    if process_watch::norm(&program) == process_watch::norm(name) {
        return Some(program);
    }
    Some(format!("{name} [{program}]"))
}

pub fn steam_appid(cmd: &str) -> Option<String> {
    let tokens: Vec<&str> = cmd.split_whitespace().collect();
    if let Some(index) = tokens.iter().position(|token| *token == "-applaunch") {
        return tokens.get(index + 1).map(|id| id.to_string());
    }
    let rest = cmd.split(STEAM_RUN).nth(1)?;
    let id: String = rest.chars().take_while(char::is_ascii_digit).collect();
    (!id.is_empty()).then_some(id)
}

fn key_of(trigger: &str) -> String {
    process_watch::norm(process_watch::match_key(trigger))
}
