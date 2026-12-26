use crate::logic::config::settings;
use crate::logic::config::wivrn_config::{self, CompatMode};
use crate::logic::dashboard::{self, session::{self, Link}};
use crate::logic::games::my_games;
use crate::logic::mods::{jedi, zip_mod};
use crate::logic::system::openvr_compat;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

const FILE: &str = ".config/openvr/openvrpaths.vrpath";
const OFF_KEY: &str = "games_vr_check_off";
const STEAMVR: &str = "steamvr";
const OPEN_COMPOSITE: &str = "opencomposite";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Problem {
    Off,
    Missing,
    Broken,
    SteamVr,
    OpenComposite,
}

impl Problem {
    pub fn key(self) -> &'static str {
        match self {
            Problem::Off => "games_vr_check_layer_off",
            Problem::Missing => "games_vr_check_layer_missing",
            Problem::Broken => "games_vr_check_layer_broken",
            Problem::SteamVr => "games_vr_check_layer_steamvr",
            Problem::OpenComposite => "games_vr_check_layer_opencomposite",
        }
    }
}

pub fn problem(appid: &str) -> Option<Problem> {
    if switched_off() || my_games::is_own(appid) || jedi::is(appid) || !dashboard::is_running() {
        return None;
    }
    let active = (session::link() != Link::None).then(active).flatten();
    judge(&wivrn_config::compat_mode(), active.as_deref(), &openvr_compat::autodetect_path(), dashboard::is_own(), zip_mod::is(appid), &|path| openvr_compat::looks_like(Path::new(path)))
}

pub fn switch_off() {
    settings::set(OFF_KEY, "true");
}

fn switched_off() -> bool {
    settings::get(OFF_KEY).as_deref() == Some("true")
}

fn active() -> Option<String> {
    let text = fs::read_to_string(PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(FILE)).ok()?;
    first_runtime(&text)
}

fn first_runtime(text: &str) -> Option<String> {
    let data: Value = serde_json::from_str(text).ok()?;
    data["runtime"].get(0)?.as_str().map(str::to_string)
}

fn judge(mode: &CompatMode, active: Option<&str>, auto: &str, own_server: bool, only_xrizer: bool, works: &dyn Fn(&str) -> bool) -> Option<Problem> {
    let path = match (mode, active) {
        (CompatMode::Disabled, _) => return Some(Problem::Off),
        (_, Some(active)) => active,
        (CompatMode::Path(path), None) => path,
        (CompatMode::Default, None) if auto.is_empty() => return own_server.then_some(Problem::Missing),
        (CompatMode::Default, None) => auto,
    };
    let name = path.to_lowercase();
    if name.trim_end_matches('/').ends_with(STEAMVR) {
        Some(Problem::SteamVr)
    } else if !works(path) {
        Some(Problem::Broken)
    } else if only_xrizer && name.contains(OPEN_COMPOSITE) {
        Some(Problem::OpenComposite)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_wrong_layers() {
        let works = |path: &str| !path.contains("kaputt");
        let check = |mode, active, auto, mod_game| judge(&mode, active, auto, true, mod_game, &works);
        let xrizer = "/opt/xrizer";
        assert_eq!(check(CompatMode::Default, Some(xrizer), "", true), None);
        assert_eq!(check(CompatMode::Default, None, xrizer, true), None);
        assert_eq!(check(CompatMode::Default, None, "", false), Some(Problem::Missing));
        assert_eq!(check(CompatMode::Disabled, Some(xrizer), xrizer, false), Some(Problem::Off));
        assert_eq!(check(CompatMode::Path("/opt/kaputt".into()), None, xrizer, false), Some(Problem::Broken));
        assert_eq!(check(CompatMode::Default, Some("/home/a/.local/share/Steam/steamapps/common/SteamVR"), xrizer, false), Some(Problem::SteamVr));
        assert_eq!(check(CompatMode::Path("/opt/opencomposite".into()), None, "", false), None);
        assert_eq!(check(CompatMode::Path("/opt/opencomposite".into()), None, "", true), Some(Problem::OpenComposite));
        assert_eq!(first_runtime(r#"{"runtime":["/opt/xrizer"],"version":1}"#).as_deref(), Some(xrizer));
        assert_eq!(first_runtime(r#"{"runtime":[]}"#), None);
    }
}
