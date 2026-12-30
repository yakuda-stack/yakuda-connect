use crate::logic::mods::addons::{self, ADDONS};
use crate::logic::mods::{list, zip_mod};
use crate::logic::tools::{appimage, steam, updates};
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

static LATEST: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

pub struct ModUpdate {
    pub appid: String,
    pub addon: String,
    pub name: String,
    pub have: String,
    pub version: String,
}

impl ModUpdate {
    pub fn id(&self) -> String {
        if self.addon.is_empty() { self.appid.clone() } else { format!("{}/{}", self.appid, self.addon) }
    }

    pub fn change(&self) -> String {
        let change = format!("{} → {}", self.have, self.version);
        ADDONS.iter().find(|addon| addon.key == self.addon).map_or(change.clone(), |addon| format!("{} {change}", addon.name))
    }
}

pub fn check() -> bool {
    if !updates::enabled() {
        return true;
    }
    let mut latest = HashMap::new();
    let mut answered = true;
    for entry in list::mods().iter().filter(|entry| !zip_mod::version(&entry.appid).is_empty() && zip_mod::installed(&entry.appid)) {
        match zip_mod::latest(&entry.appid) {
            Ok(version) => {
                latest.insert(entry.appid.clone(), version);
            }
            Err(err) => answered &= !is_offline(err),
        }
    }
    let used = addons::used();
    for addon in ADDONS.iter().filter(|addon| used.iter().any(|(_, key, _)| *key == addon.key)) {
        match addons::latest(addon.key) {
            Ok(version) => {
                latest.insert(addon.key.into(), version);
            }
            Err(err) => answered &= !is_offline(err),
        }
    }
    lock().get_or_insert_default().extend(latest);
    answered
}

pub fn available() -> Vec<ModUpdate> {
    if lock().as_ref().is_none_or(HashMap::is_empty) {
        return Vec::new();
    }
    let mods = list::mods().iter().filter_map(|entry| {
        let have = zip_mod::version(&entry.appid);
        let version = of(&entry.appid, &have).filter(|_| zip_mod::installed(&entry.appid))?;
        let name = if entry.mod_name.is_empty() { &entry.name } else { &entry.mod_name };
        Some(ModUpdate { appid: entry.appid.clone(), addon: String::new(), name: name.clone(), have, version })
    });
    let apps = steam::installed_apps();
    let extras = addons::used().into_iter().filter_map(|(appid, key, have)| {
        let version = of(key, &have)?;
        let addon = ADDONS.iter().find(|addon| addon.key == key)?;
        let game = apps.iter().find(|app| app.appid == appid).map(|app| app.name.as_str())?;
        Some(ModUpdate { name: format!("{} · {game}", addon.name), appid, addon: key.into(), have, version })
    });
    mods.chain(extras).collect()
}

pub fn of(key: &str, have: &str) -> Option<String> {
    if !updates::enabled() {
        return None;
    }
    newer(have, lock().as_ref()?.get(key)?)
}

fn newer(have: &str, latest: &str) -> Option<String> {
    (!have.is_empty() && !latest.is_empty() && !appimage::same_version(have, latest)).then(|| latest.into())
}

fn is_offline(err: &str) -> bool {
    err == "games_proton_no_answer"
}

fn lock() -> MutexGuard<'static, Option<HashMap<String, String>>> {
    LATEST.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_different_known_version_is_an_update() {
        assert_eq!(newer("v0.1.6", "v0.1.7").as_deref(), Some("v0.1.7"));
        assert_eq!(newer("0.1.7", "v0.1.7"), None);
        assert_eq!(newer("", "v0.1.7"), None);
        assert_eq!(newer("v0.1.6", ""), None);
    }

    #[test]
    fn mods_and_addons_of_a_game_stay_apart() {
        let update = |addon: &str| ModUpdate { appid: "5".into(), addon: addon.into(), name: "Test".into(), have: "1".into(), version: "2".into() };
        assert_eq!((update("").id().as_str(), update("optiscaler").id().as_str()), ("5", "5/optiscaler"));
    }
}
