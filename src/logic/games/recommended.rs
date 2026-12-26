use crate::logic::games::games_list::{self, Rules};
use crate::logic::games::proton::Proton;
use crate::logic::mods::list;
use serde::Deserialize;

pub const VALVE_APPID: &str = "4628710";
const VALVE_ID: &str = "proton_11";

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Build {
    pub key: String,
    pub name: String,
    #[serde(rename = "github_repo")]
    pub repo: String,
    words: Vec<String>,
    without: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct PickEntry {
    pub build: String,
    pub tag: String,
    pub desc: String,
}

pub struct Pick {
    pub build: &'static Build,
    pub tag: &'static str,
    pub desc: &'static str,
}

pub fn builds() -> Vec<&'static Build> {
    games_list::list().proton_builds.iter().filter(|build| !build.is_from_steam()).collect()
}

pub fn picks(appid: &str) -> Vec<Pick> {
    let own = |rules: &'static Rules| Some(resolve(&rules.proton)).filter(|picks| !picks.is_empty());
    games_list::rules(appid)
    .and_then(own)
    .or_else(|| list::find(appid).and_then(|entry| own(&entry.rules)))
    .unwrap_or_else(|| resolve(&games_list::list().proton_default))
}

fn resolve(entries: &'static [PickEntry]) -> Vec<Pick> {
    entries
    .iter()
    .filter_map(|entry| Some(Pick { build: find(&entry.build)?, tag: &entry.tag, desc: &entry.desc }))
    .collect()
}

fn find(key: &str) -> Option<&'static Build> {
    games_list::list().proton_builds.iter().find(|build| build.key == key)
}

impl Build {
    pub fn is_valid(&self) -> bool {
        let safe = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
        !self.key.is_empty() && self.key.bytes().all(safe) && !self.name.is_empty() && !self.name.contains(['"', '\n']) && (self.repo.is_empty() || self.repo.contains('/'))
    }

    pub fn id(&self) -> String {
        if self.is_from_steam() { VALVE_ID.into() } else { format!("yakuda-{}-latest", self.key) }
    }

    pub fn is_from_steam(&self) -> bool {
        self.repo.is_empty()
    }

    pub fn find<'a>(&self, installed: &'a [Proton]) -> Option<&'a Proton> {
        let id = self.id();
        installed.iter().find(|proton| proton.id == id).or_else(|| installed.iter().filter(|proton| self.is_other_latest(proton)).max_by_key(|proton| (proton.name == self.name, proton.built)))
    }

    fn is_other_latest(&self, proton: &Proton) -> bool {
        let text = format!("{} {}", proton.id, proton.name).to_lowercase();
        let has = |word: &String| text.contains(word.as_str());
        (proton.system || text.contains("latest")) && self.words.iter().any(has) && !self.without.iter().any(has)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proton(id: &str, system: bool) -> Proton {
        Proton { id: id.into(), name: id.into(), system, built: 0, major: 0 }
    }

    #[test]
    fn finds_the_right_build() {
        let list = [
            proton("GE-Proton11-3", false),
            proton("Proton-GE RTSP Latest", false),
            proton("Proton-RTSP-Wayland-GE Latest", false),
            proton("proton-cachyos-slr", true),
            proton("proton_11", false),
        ];
        let found = |key: &str| find(key).unwrap().find(&list).map(|proton| proton.id.as_str());
        assert_eq!(found("ge"), None);
        assert_eq!(found("rtsp"), Some("Proton-GE RTSP Latest"));
        assert_eq!(found("cachyos"), Some("proton-cachyos-slr"));
        assert_eq!(found("valve"), Some("proton_11"));
        let own = [proton("Proton-CachyOS Latest", false), proton("yakuda-cachyos-latest", false)];
        assert_eq!(find("cachyos").unwrap().find(&own).map(|proton| proton.id.as_str()), Some("yakuda-cachyos-latest"));
    }

    #[test]
    fn prefers_the_newest_build() {
        let old = Proton { built: 1776458577, ..proton("Proton-GE-RTSP", true) };
        let new = Proton { built: 1788930027, ..proton("Proton-RTSP Latest", false) };
        let other = Proton { built: 1788930027, ..proton("Anderes RTSP Latest", false) };
        let rtsp = find("rtsp").unwrap();
        assert_eq!(rtsp.find(&[old.clone(), new.clone()]), Some(&new));
        assert_eq!(rtsp.find(&[other.clone(), old.clone()]), Some(&other));
        assert_eq!(rtsp.find(std::slice::from_ref(&old)), Some(&old));
    }

    #[test]
    fn picks_per_game() {
        let keys = |appid| picks(appid).iter().map(|pick| pick.build.key.as_str()).collect::<Vec<_>>();
        assert_eq!(keys("620980"), ["cachyos", "ge", "valve"]);
        assert_eq!(keys("438100"), ["rtsp", "cachyos", "valve"]);
        assert_eq!(keys("2482940"), ["renegade"]);
        assert_eq!(keys("17470"), ["renegade", "valve"]);
    }
}
