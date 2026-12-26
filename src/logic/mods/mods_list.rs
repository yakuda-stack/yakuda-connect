use crate::logic::config::lists;
use crate::logic::config::online::{self, Info, Shared};
use crate::logic::games::dead_space;
use crate::logic::games::games_list::Rules;
use crate::logic::games::launch_options;
use crate::logic::mods::jedi;
use crate::logic::mods::zip_mod::ZipMod;
use serde::Deserialize;

pub const NAME: &str = "modding.json";
const BUNDLED: &str = include_str!("../../../assets/config/modding.json");

static LIST: Shared<ModsList> = Shared::new();

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct ModsList {
    info: Info,
    pub mods: Vec<Mod>,
    pub launchers: Vec<Mod>,
    pub links: Vec<Mod>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Mod {
    pub appid: String,
    pub name: String,
    pub mod_name: String,
    pub info: String,
    pub flat: bool,
    pub paused: bool,
    pub tool: Option<String>,
    pub guide: String,
    pub author: String,
    pub site: String,
    pub zip: Option<ZipMod>,
    app_version: String,
    #[serde(flatten)]
    pub rules: Rules,
}

pub fn list() -> &'static ModsList {
    LIST.get(load)
}

pub fn reload() {
    LIST.set(load());
}

pub fn update() -> bool {
    let changed = online::update(NAME, &list().info.version, read, |list| &list.info);
    if changed {
        reload();
    }
    changed
}

fn load() -> ModsList {
    let mut list: ModsList = lists::bundled(NAME, BUNDLED);
    if let Some(online) = online::saved(NAME, &list.info.version, read, |list| &list.info) {
        list = online;
    }
    list.links.clear();
    if let Some(own) = lists::own::<ModsList>(NAME) {
        lists::merge(&mut list.mods, own.mods, |entry| &entry.appid);
        lists::merge(&mut list.launchers, own.launchers, |entry| &entry.appid);
        list.links = own.links;
    }
    list.mods.retain(|entry| online::supported(&entry.name, &entry.app_version, env!("CARGO_PKG_VERSION")) && entry.is_valid());
    let mods = &list.mods;
    list.links.retain(|link| link.site.starts_with("https://") && !mods.iter().any(|entry| entry.appid == link.appid && entry.site == link.site));
    list.launchers.retain(|entry| entry.tool.is_some());
    list
}

fn read(text: &str) -> Result<ModsList, String> {
    let list: ModsList = serde_json::from_str(text).map_err(|err| err.to_string())?;
    if text.len() > online::MAX_BYTES || online::numbers(&list.info.version).is_none() {
        return Err("info.version".into());
    }
    if list.mods.is_empty() {
        return Err("incomplete".into());
    }
    match list.mods.iter().flat_map(|entry| &entry.rules.launch_options).find(|toggle| !launch_options::is_safe(&toggle.arg)) {
        Some(toggle) => Err(format!("launch option \"{}\"", toggle.arg)),
        None => Ok(list),
    }
}

impl Mod {
    fn is_valid(&self) -> bool {
        let special = self.appid == dead_space::APPID || jedi::is(&self.appid);
        let number = !self.appid.is_empty() && self.appid.bytes().all(|byte| byte.is_ascii_digit());
        let valid = number && !self.name.is_empty() && (self.tool.is_some() || special || self.zip.is_some()) && self.zip.as_ref().is_none_or(ZipMod::is_valid);
        if !valid {
            eprintln!("{NAME}: {} {}", self.appid, self.name);
        }
        valid
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_file_is_complete() {
        let list: ModsList = serde_json::from_str(BUNDLED).expect(NAME);
        assert!(!list.mods.is_empty() && list.mods.iter().all(Mod::is_valid));
        assert!(!list.launchers.is_empty() && list.launchers.iter().all(|entry| entry.tool.is_some()));
        for entry in list.mods.iter().chain(&list.launchers) {
            assert!([&entry.info, &entry.guide, &entry.author, &entry.site].iter().all(|text| !text.is_empty()), "{}", entry.name);
        }
    }

    #[test]
    fn our_own_list_would_be_accepted() {
        assert!(read(BUNDLED).is_ok());
        assert!(read(&BUNDLED.replacen("\"arg\": \"", "\"arg\": \"/tmp/x.sh ", 1)).is_err());
        assert!(read("{}").is_err() && read("404: Not Found").is_err());
    }

    #[test]
    fn unsafe_entries_are_refused() {
        let entry = |zip: &str| serde_json::from_str::<Mod>(&format!(r#"{{"appid": "5", "name": "Test", "zip": {zip}}}"#)).unwrap();
        let good = r#"{"github_repo": "a/b", "asset_start": "x", "exe": "a.exe", "files": [["mod.dll"]], "own_dirs": ["VR"]}"#;
        assert!(entry(good).is_valid());
        for (from, to) in [("\"VR\"", "\"\""), ("\"VR\"", "\"../VR\""), ("mod.dll", "/mod.dll"), ("a/b", "a"), ("[\"mod.dll\"]", ""), ("a.exe", "")] {
            assert!(!entry(&good.replace(from, to)).is_valid(), "{to}");
        }
        assert!(!serde_json::from_str::<Mod>(r#"{"appid": "5", "name": "Test"}"#).unwrap().is_valid());
    }
}
