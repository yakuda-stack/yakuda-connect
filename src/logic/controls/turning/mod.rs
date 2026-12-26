pub mod manager;
pub mod math;
pub mod monado;
pub mod turn;
pub mod worker;

use crate::logic::controls::games::ControlGame;
use crate::logic::controls::openxr::link;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const FILE: &str = ".config/yakuda-connect-rust/turning.json";
const SPEED: (f32, f32) = (30.0, 360.0);
pub const ANGLES: [f32; 6] = [15.0, 22.5, 30.0, 45.0, 60.0, 90.0];

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Smooth,
    Snap,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub enabled: bool,
    pub mode: Mode,
    pub speed: f32,
    pub angle: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub name: String,
    pub folder: PathBuf,
    pub profile: Profile,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Report {
    Ready,
    Game(Option<String>),
    Error(String),
}

pub type Entries = BTreeMap<String, Entry>;

impl Default for Profile {
    fn default() -> Self {
        Self { enabled: false, mode: Mode::Smooth, speed: 90.0, angle: 45.0 }
    }
}

impl Profile {
    fn checked(mut self) -> Self {
        self.speed = if self.speed.is_finite() { self.speed.clamp(SPEED.0, SPEED.1) } else { Self::default().speed };
        self.angle = if ANGLES.contains(&self.angle) { self.angle } else { Self::default().angle };
        self
    }
}

pub fn load() -> Entries {
    let entries: Entries = fs::read_to_string(path()).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
    entries.into_iter().map(|(id, entry)| (id, Entry { profile: entry.profile.checked(), ..entry })).collect()
}

pub fn of(game: &ControlGame) -> Profile {
    load().remove(&game.id).map(|entry| entry.profile).unwrap_or_default()
}

pub fn save(game: &ControlGame, profile: Profile) -> io::Result<()> {
    let mut entries = load();
    entries.insert(game.id.clone(), Entry { name: game.name.clone(), folder: game.folder.clone(), profile: profile.checked() });
    let path = path();
    let part = path.with_extension("json.part");
    fs::create_dir_all(path.parent().unwrap_or(Path::new("/")))?;
    fs::write(&part, serde_json::to_string_pretty(&entries)?)?;
    fs::rename(part, path)?;
    manager::reload();
    Ok(())
}

pub fn find(entries: &Entries, app: &str) -> Option<Profile> {
    let links = link::read_links();
    let linked = || entries.iter().find(|(id, _)| links.get(*id).is_some_and(|name| name == app));
    let guessed = || entries.iter().find(|(id, entry)| !links.contains_key(*id) && link::belongs(id, &entry.name, &entry.folder, app));
    linked().or_else(guessed).map(|(_, entry)| entry.profile).filter(|profile| profile.enabled)
}

fn path() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(FILE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_game_and_repairs_values() {
        let entry = |name: &str, enabled: bool| Entry { name: name.into(), folder: PathBuf::new(), profile: Profile { enabled, ..Profile::default() } };
        let entries = Entries::from([("test-1".into(), entry("Doom VFR", true)), ("test-2".into(), entry("Other", false)), ("openxr:Foo/Bin/Foo-Win64-Shipping".into(), entry("x", true))]);
        assert!(find(&entries, "DOOM VFR").is_some());
        assert!(find(&entries, "Other").is_none() && find(&entries, "Unknown").is_none());
        assert!(find(&entries, "Foo/Bin/Foo-Win64-Shipping").is_some());
        let odd = Profile { speed: f32::NAN, angle: 7.0, ..Profile::default() }.checked();
        assert_eq!((odd.speed, odd.angle), (90.0, 45.0));
        assert_eq!(Profile { speed: 9000.0, ..Profile::default() }.checked().speed, 360.0);
    }

    #[test]
    fn worker_lines_are_readable() {
        for report in [Report::Ready, Report::Game(None), Report::Game(Some("VRChat".into())), Report::Error("x".into())] {
            let text = serde_json::to_string(&report).unwrap_or_default();
            assert_eq!(serde_json::from_str::<Report>(&text).ok(), Some(report));
        }
    }
}
