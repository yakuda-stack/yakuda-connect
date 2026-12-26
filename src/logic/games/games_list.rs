use crate::logic::config::lists;
use crate::logic::config::online::{self, Info, Shared};
use crate::logic::games::launch_options::{self, Toggle};
use crate::logic::games::recommended::{Build, PickEntry};
use serde::Deserialize;
use std::collections::HashMap;

const NAME: &str = "games.json";
const BUNDLED: &str = include_str!("../../../assets/config/games.json");

static LIST: Shared<GamesList> = Shared::new();

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct GamesList {
    info: Info,
    pub proton_builds: Vec<Build>,
    pub proton_default: Vec<PickEntry>,
    pub launch_options: Vec<Toggle>,
    games: HashMap<String, Rules>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Rules {
    pub proton: Vec<PickEntry>,
    pub launch_options: Vec<Toggle>,
    pub also_recommended: Vec<String>,
}

pub fn list() -> &'static GamesList {
    LIST.get(load)
}

pub fn update() -> bool {
    let changed = online::update(NAME, &list().info.version, read, |list| &list.info);
    if changed {
        LIST.set(load());
    }
    changed
}

pub fn rules(appid: &str) -> Option<&'static Rules> {
    list().games.get(appid)
}

fn load() -> GamesList {
    let mut list: GamesList = lists::bundled(NAME, BUNDLED);
    if let Some(online) = online::saved(NAME, &list.info.version, read, |list| &list.info) {
        list = online;
    }
    if let Some(own) = lists::own::<GamesList>(NAME) {
        lists::merge(&mut list.proton_builds, own.proton_builds, |build| &build.key);
        lists::merge(&mut list.launch_options, own.launch_options, |toggle| &toggle.arg);
        list.games.extend(own.games);
        if !own.proton_default.is_empty() {
            list.proton_default = own.proton_default;
        }
    }
    list.proton_builds.retain(Build::is_valid);
    list
}

fn read(text: &str) -> Result<GamesList, String> {
    let list: GamesList = serde_json::from_str(text).map_err(|err| err.to_string())?;
    if text.len() > online::MAX_BYTES || online::numbers(&list.info.version).is_none() {
        return Err("info.version".into());
    }
    let known = |pick: &PickEntry| list.proton_builds.iter().any(|build| build.key == pick.build);
    if list.games.is_empty() || !list.proton_default.iter().any(known) || !list.proton_builds.iter().all(Build::is_valid) {
        return Err("incomplete".into());
    }
    let rules = list.games.values().flat_map(|rules| &rules.launch_options);
    match list.launch_options.iter().chain(rules).find(|toggle| !launch_options::is_safe(&toggle.arg)) {
        Some(toggle) => Err(format!("launch option \"{}\"", toggle.arg)),
        None => Ok(list),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_file_is_complete() {
        let list: GamesList = serde_json::from_str(BUNDLED).expect(NAME);
        let known = |pick: &PickEntry| list.proton_builds.iter().any(|build| build.key == pick.build);
        assert!(list.proton_builds.iter().all(Build::is_valid));
        assert!(!list.proton_default.is_empty() && list.proton_default.iter().all(known));
        for (appid, rules) in &list.games {
            assert!(appid.bytes().all(|byte| byte.is_ascii_digit()), "{appid}");
            assert!(rules.proton.iter().all(known), "{appid}");
            assert!(rules.launch_options.iter().all(|toggle| !toggle.arg.is_empty() && !toggle.key.is_empty()), "{appid}");
            assert!(rules.also_recommended.iter().all(|arg| list.launch_options.iter().any(|toggle| toggle.arg == *arg)), "{appid}");
        }
    }

    #[test]
    fn our_own_list_would_be_accepted_but_not_a_dangerous_one() {
        assert!(read(BUNDLED).is_ok());
        assert!(read(&BUNDLED.replacen("PROTON_USE_OPTISCALER=1", "/tmp/x.sh", 1)).is_err());
        for text in ["", "404: Not Found", "{}", &BUNDLED.replacen("\"version\"", "\"x\"", 1)] {
            assert!(read(text).is_err());
        }
    }

    #[test]
    fn own_entries_need_few_fields() {
        let list: GamesList = serde_json::from_str(r#"{"games": {"5": {"name": "Test", "launch_options": [{"text": "Mein Schalter", "arg": "FOO=1", "recommended": true}]}}}"#).unwrap();
        let toggle = &list.games["5"].launch_options[0];
        assert_eq!((toggle.key.as_str(), toggle.arg.as_str(), toggle.recommended), ("Mein Schalter", "FOO=1", true));
    }
}
