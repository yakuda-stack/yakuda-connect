use crate::logic::games::dead_space;
use crate::logic::mods::mods_list::{self, Mod};
use crate::logic::mods::{jedi, zip_mod};
use crate::logic::system::shell;
use crate::logic::tools::catalog::{self, Tool};
use crate::logic::tools::{status, steam};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

pub const BEAT_SABER: &str = "620980";
pub const X4: &str = "392160";
const BS_DIR: &str = "BSManager";
const BS_INSTANCES: &str = "BSInstances";
const BS_SETTINGS: [&str; 2] = [".config/bs-manager/config.json", ".config/BSManager/config.json"];
const BS_FOLDER: &str = "installation-folder";
const PLUGINS: &str = "Plugins";
pub const OPTIMIZE: &str = "optimize";

pub fn mods() -> &'static [Mod] {
    &mods_list::list().mods
}

pub fn links(appid: &str) -> impl Iterator<Item = &'static Mod> {
    mods_list::list().links.iter().filter(move |entry| entry.appid == appid)
}

pub fn launchers() -> &'static [Mod] {
    &mods_list::list().launchers
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Open,
    Done,
    Problem,
    Optional,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Step {
    pub key: &'static str,
    pub state: State,
    pub actions: &'static [&'static str],
}

impl Step {
    pub fn new(done: bool, key: &'static str, actions: &'static [&'static str]) -> Step {
        Step { key, state: if done { State::Done } else { State::Open }, actions }
    }

    pub fn free(self, free: bool) -> Step {
        Step { state: if free && self.blocks() { State::Optional } else { self.state }, ..self }
    }

    pub fn blocks(&self) -> bool {
        matches!(self.state, State::Open | State::Problem)
    }
}

pub fn find(appid: &str) -> Option<&'static Mod> {
    mods().iter().chain(launchers()).find(|entry| entry.appid == appid)
}

pub fn listed(appid: &str) -> bool {
    shown(appid, zip_mod::installed(appid))
}

fn shown(appid: &str, modded: bool) -> bool {
    modded || !find(appid).is_some_and(|entry| entry.paused)
}

pub fn is_launcher(appid: &str) -> bool {
    launchers().iter().any(|entry| entry.appid == appid)
}

pub fn is_flat(appid: &str) -> bool {
    find(appid).is_some_and(|entry| entry.flat)
}

pub fn has_setup(appid: &str) -> bool {
    find(appid).is_some_and(|entry| entry.tool.is_none())
}

pub fn program(appid: &str) -> Option<&'static Tool> {
    let key = find(appid)?.tool.as_deref().or_else(|| jedi::is(appid).then_some(jedi::TOOL))?;
    catalog::find(key)
}

pub fn title(appid: &str) -> Option<&'static str> {
    let named = find(appid).map(|entry| entry.mod_name.as_str()).filter(|name| !name.is_empty());
    named.or_else(|| program(appid).filter(|_| !is_launcher(appid)).map(|tool| tool.name.as_str()))
}

pub fn steps(appid: &str) -> Vec<Step> {
    match appid {
        dead_space::APPID => dead_space::steps(),
        jedi::ACADEMY | jedi::OUTCAST => jedi::steps(appid),
        _ if zip_mod::is(appid) => zip_mod::steps(appid),
        _ => Vec::new(),
    }
}

pub fn done(steps: &[Step]) -> bool {
    !steps.is_empty() && !steps.iter().any(Step::blocks)
}

pub fn differs(steps: &[Step]) -> bool {
    done(steps) && steps.iter().any(|step| step.state == State::Optional)
}

pub fn optimizable(steps: &[Step]) -> bool {
    done(steps) && steps.iter().any(|step| step.state == State::Optional && step.actions.contains(&OPTIMIZE))
}

pub fn ready(appid: &str) -> bool {
    let Some(entry) = find(appid) else { return false; };
    let Some(dir) = game_dir(appid) else { return false; };
    match &entry.tool {
        Some(_) if appid == BEAT_SABER => has_plugins(&dir) || instances().iter().any(|dir| has_plugins(dir)),
        Some(key) => tool_installed(key),
        None => done(&steps(appid)),
    }
}

pub fn tool_installed(key: &str) -> bool {
    catalog::find(key).is_some_and(|tool| status::cached(key).unwrap_or_else(|| status::detect(tool)).installed())
}

pub fn game_dir(appid: &str) -> Option<PathBuf> {
    steam::installed_apps().into_iter().find(|app| app.appid == appid).map(|app| app.dir).filter(|dir| dir.is_dir())
}

fn has_plugins(dir: &Path) -> bool {
    fs::read_dir(dir.join(PLUGINS)).is_ok_and(|mut entries| entries.next().is_some())
}

pub fn instances() -> Vec<PathBuf> {
    bs_dirs()
    .into_iter()
    .filter_map(|dir| fs::read_dir(dir.join(BS_INSTANCES)).ok())
    .flat_map(|entries| entries.flatten().map(|entry| entry.path()))
    .collect()
}

pub fn bs_dirs() -> Vec<PathBuf> {
    let home = PathBuf::from(std::env::var("HOME").unwrap_or_default());
    let data = std::env::var("XDG_DATA_HOME").ok().filter(|dir| !dir.is_empty()).map_or_else(|| home.join(".local/share"), PathBuf::from);
    let documents = PathBuf::from(shell::run("xdg-user-dir", &["DOCUMENTS"]).trim());
    let chosen = BS_SETTINGS.iter().find_map(|file| bs_folder(&fs::read_to_string(home.join(file)).ok()?));
    let parents = chosen.map_or_else(|| vec![documents, data], |dir| vec![dir]);
    parents
    .into_iter()
    .filter(|dir| dir.is_absolute())
    .map(|dir| dir.join(BS_DIR))
    .filter(|dir| dir.is_dir())
    .collect()
}

fn bs_folder(settings: &str) -> Option<PathBuf> {
    let settings: Value = serde_json::from_str(settings).ok()?;
    settings[BS_FOLDER].as_str().map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paused_mods_can_still_be_removed() {
        assert!(!shown(zip_mod::PORTAL, false));
        assert!(shown(zip_mod::PORTAL, true));
        assert!(shown(zip_mod::PORTAL_2, false));
    }

    #[test]
    fn own_launch_options_do_not_block_the_game() {
        let settings = Step::new(false, "settings", &[OPTIMIZE]);
        let conflict = Step { key: "conflict", state: State::Problem, actions: &["settings"] };
        let mod_there = Step::new(true, "mod", &[]);
        assert!(!done(&[settings, mod_there]));
        assert!(!optimizable(&[settings.free(false), mod_there]));
        assert!(done(&[settings.free(true), mod_there]) && optimizable(&[settings.free(true), mod_there]));
        assert!(differs(&[conflict.free(true), mod_there]) && !optimizable(&[conflict.free(true), mod_there]));
        assert!(!done(&[settings.free(true), Step::new(false, "mod", &[])]));
        assert!(!differs(&[Step::new(true, "settings", &[OPTIMIZE]).free(true), mod_there]));
    }

    #[test]
    fn reads_folder_from_bsmanager() {
        assert_eq!(bs_folder(r#"{"installation-folder": "/mnt/spiele"}"#), Some("/mnt/spiele".into()));
        assert_eq!(bs_folder("{}"), None);
        assert_eq!(bs_folder("kaputt"), None);
    }
}
