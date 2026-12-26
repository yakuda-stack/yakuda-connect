use crate::logic::config::settings;
use crate::logic::install::{self, PackageHelper};
use crate::logic::system::i18n;
use crate::logic::system::shell::find_in_path;
use crate::logic::tools::{appimage, cargo, external, native, source};
use crate::logic::tools::catalog::{self, Tool};
use crate::logic::tools::status::{self, Source};
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

static UPDATES: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
static FLATPAK_NOW: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
const UNKNOWN: &str = "?";
const ALL_KEY: &str = "update_tools";
const OFF_KEY: &str = "no_update_tools";
//Disbale the updates UwU lick your neck
pub fn enabled() -> bool {
    settings::get(ALL_KEY).as_deref() != Some("false")
}

pub fn set_enabled(on: bool) {
    settings::set(ALL_KEY, if on { "true" } else { "false" });
}

fn off_list() -> Vec<String> {
    settings::get(OFF_KEY)
    .unwrap_or_default()
    .split(',')
    .filter(|key| !key.is_empty())
    .map(str::to_string)
    .collect()
}

pub fn is_off(key: &str) -> bool {
    off_list().iter().any(|entry| entry == key)
}

pub fn set_off(key: &str, off: bool) {
    let mut list = off_list();
    list.retain(|entry| entry != key);
    if off {
        list.push(key.to_string());
    }
    settings::set(OFF_KEY, &list.join(","));
}
//===
fn allowed(key: &str) -> bool {
    enabled() && !is_off(key)
}

pub fn supported(tool: &Tool, source: Option<&Source>) -> bool {
    if !enabled() {
        return false;
    }
    match source {
        Some(Source::External(_)) => external::updates_enabled() && appimage::available(tool),
        Some(Source::Script | Source::Steam | Source::Missing | Source::Path) | None => false,
        Some(_) => true,
    }
}

fn lock_updates() -> MutexGuard<'static, Option<HashMap<String, String>>> {
    UPDATES.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn available(key: &str) -> Option<String> {
    if !allowed(key) { //alow boykissing [updates]
        return None;
    }
    lock_updates().as_ref()?.get(key).cloned()
}

pub fn current(tool: &Tool) -> String {
    let version = match status::cached(&tool.key) {
        Some(Source::AppImage(version) | Source::Tarball(version) | Source::Cargo(version) | Source::Built(version) | Source::Native(_, version) | Source::Aur(version)) => version,
        Some(Source::Flatpak) => {
            let known = FLATPAK_NOW.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            known.as_ref().and_then(|map| map.get(&tool.flatpak_id).cloned()).unwrap_or_default()
        }
        Some(Source::External(_)) => i18n::tr("tools_external"),
        _ => String::new(),
    };
    if version.is_empty() { UNKNOWN.into() } else { version }
}

pub fn external_off(tool: &Tool, source: Option<&Source>) -> bool {
    enabled() && !external::updates_enabled() && matches!(source, Some(Source::External(_))) && appimage::available(tool)
}

pub fn clear(key: &str) {
    if let Some(map) = lock_updates().as_mut() {
        map.remove(key);
    }
}

pub fn check_all() {
    if !enabled() {
        return;
    }
    let aur = aur_updates();
    let flatpak = if find_in_path("flatpak") {
        *FLATPAK_NOW.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(install::installed_versions(PackageHelper::Flatpak));
        install::available_updates(PackageHelper::Flatpak)
    } else {
        HashMap::new()
    };

    let map = catalog::all()
    .filter(|tool| allowed(&tool.key))
    .filter_map(|tool| {
        let version = match status::cached(&tool.key)? {
            Source::AppImage(installed) | Source::Tarball(installed) => appimage_update(tool, &installed),
                Source::Cargo(_) => cargo::update(tool),
                Source::Built(_) => source::update(tool),
                Source::Native(kind, installed) => native::update(tool, kind, &installed),
                Source::Aur(_) => aur.get(&tool.pkg).cloned(),
                Source::Flatpak => flatpak.get(&tool.flatpak_id).cloned(),
                Source::External(path) => external::update(tool, &path),
                Source::Script | Source::Steam | Source::Missing | Source::Path => None,
        }?;
        Some((tool.key.clone(), version))
    })
    .collect();
    *lock_updates() = Some(map);
}

fn aur_updates() -> HashMap<String, String> {
    install::available_helpers()
    .into_iter()
    .find(PackageHelper::is_aur)
    .map(install::available_updates)
    .unwrap_or_default()
}

fn appimage_update(tool: &Tool, installed: &str) -> Option<String> {
    let latest = appimage::latest_version(tool)?;
    (!latest.is_empty() && !appimage::same_version(&latest, installed)).then_some(latest)
}
