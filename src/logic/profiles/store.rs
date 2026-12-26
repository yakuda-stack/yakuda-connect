use crate::logic::config::settings;
use crate::logic::profiles::snapshot::{self, ACTIVE_KEY, Profile};
use crate::logic::profiles::{lock, openxr, root, write};
use crate::logic::system::i18n;
use crate::logic::system::log;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const FOLDER: &str = "profiles";
const ENDING: &str = ".json";
const AUTOSAVE_KEY: &str = "app_profile_autosave";
const RULES_KEY: &str = "app_profile_rules";
const NAME_MAX: usize = 40;

pub struct Entry {
    pub name: String,
    pub saved: String,
}

pub fn dir() -> PathBuf {
    root().join(FOLDER)
}

pub fn file_name(name: &str) -> String {
    format!("{name}{ENDING}")
}

pub fn all() -> Vec<Entry> {
    let files = fs::read_dir(dir()).into_iter().flatten().flatten();
    let mut entries: Vec<Entry> = files
    .filter_map(|file| {
        let name = file.file_name().into_string().ok()?.strip_suffix(ENDING)?.to_string();
        let time = file.metadata().and_then(|data| data.modified()).unwrap_or(UNIX_EPOCH);
        valid_name(&name).then(|| Entry { name, saved: log::date(time) })
    })
    .collect();
    entries.sort_by_key(|entry| entry.name.to_lowercase());
    entries
}

pub fn valid_name(name: &str) -> bool {
    let length = name.chars().count();
    name == name.trim() && (1..=NAME_MAX).contains(&length) && !name.starts_with('.') && !name.contains(|letter: char| "/\\".contains(letter) || letter.is_control())
}

pub fn exists(name: &str) -> bool {
    path(name).is_file()
}

pub fn free_name(name: &str) -> String {
    first_free(name, exists)
}

pub fn active() -> String {
    settings::get(ACTIVE_KEY).filter(|name| valid_name(name) && exists(name)).unwrap_or_default()
}

pub fn set_active(name: &str) {
    settings::set(ACTIVE_KEY, name);
}

pub fn autosave() -> bool {
    settings::get(AUTOSAVE_KEY).as_deref() != Some("false")
}

pub fn set_autosave(on: bool) {
    settings::set(AUTOSAVE_KEY, if on { "true" } else { "false" });
}

pub fn with_rules() -> bool {
    settings::get(RULES_KEY).as_deref() == Some("true")
}

pub fn set_with_rules(on: bool) {
    settings::set(RULES_KEY, if on { "true" } else { "false" });
}

pub fn save(name: &str) -> io::Result<()> {
    write_state(name, false)
}

pub fn save_complete(name: &str) -> io::Result<()> {
    write_state(name, true)
}

fn refuse_locked(name: &str) -> io::Result<()> {
    if lock::is_locked(name) { Err(io::Error::new(io::ErrorKind::PermissionDenied, i18n::tr("lock_profile").replace("{name}", name))) } else { Ok(()) }
}

fn write_state(name: &str, complete: bool) -> io::Result<()> {
    refuse_locked(name)?;
    let state = snapshot::take(&root(), complete || with_rules())?;
    store(name, Profile { complete, openxr: openxr::take(), ..state })?;
    log::info(format!("profile saved: {name}"));
    Ok(())
}

pub fn load(name: &str) -> io::Result<()> {
    let profile = read(&path(name))?;
    snapshot::apply(&root(), &profile, name, with_rules())?;
    openxr::apply(&profile.openxr)?;
    log::info(format!("profile loaded: {name}"));
    Ok(())
}

pub fn delete(name: &str) -> io::Result<()> {
    refuse_locked(name)?;
    fs::remove_file(path(name))?;
    if settings::get(ACTIVE_KEY).as_deref() == Some(name) {
        set_active("");
    }
    Ok(())
}

pub fn rename(old: &str, new: &str) -> io::Result<()> {
    refuse_locked(old)?;
    let was_active = active() == old;
    copy(old, new)?;
    fs::remove_file(path(old))?;
    if was_active {
        set_active(new);
    }
    Ok(())
}

pub fn copy(old: &str, new: &str) -> io::Result<()> {
    import(&path(old), new)
}

pub fn export(name: &str, target: &Path) -> io::Result<()> {
    let text = serde_json::to_string_pretty(&read(&path(name))?)?;
    write(target, text.as_bytes())
}

pub fn import(file: &Path, name: &str) -> io::Result<()> {
    if exists(name) {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    store(name, read(file)?)
}

pub fn name_in(file: &Path) -> io::Result<String> {
    let profile = read(file)?;
    let stem = file.file_stem().unwrap_or_default().to_string_lossy().trim().to_string();
    let names = [profile.name.trim().to_string(), stem];
    Ok(names.into_iter().find(|name| valid_name(name)).unwrap_or_else(|| "Import".into()))
}

fn store(name: &str, profile: Profile) -> io::Result<()> {
    if !valid_name(name) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let text = serde_json::to_string_pretty(&Profile { name: name.into(), ..profile })?;
    write(&path(name), text.as_bytes())
}

fn read(file: &Path) -> io::Result<Profile> {
    Profile::parse(&fs::read_to_string(file)?).ok_or_else(|| {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        io::Error::new(io::ErrorKind::InvalidData, format!("{name}: {}", io::ErrorKind::InvalidData))
    })
}

fn path(name: &str) -> PathBuf {
    dir().join(file_name(name))
}

fn first_free(name: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(name) {
        return name.into();
    }
    let short: String = name.chars().take(NAME_MAX - 4).collect();
    (2..).map(|number| format!("{} {number}", short.trim_end())).find(|name| !taken(name)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_safe_file_names() {
        assert!(["VRChat", "Beat Saber (Kopie)", "ä.b"].iter().all(|name| valid_name(name)));
        assert!(["", " x", "x ", ".x", "../x", "a/b", "a\\b", "a\nb"].iter().all(|name| !valid_name(name)));
        assert!(valid_name(&"ä".repeat(40)) && !valid_name(&"a".repeat(41)));
    }

    #[test]
    fn finds_a_free_name() {
        assert_eq!(first_free("A", |_| false), "A");
        assert_eq!(first_free("A", |name| ["A", "A 2"].contains(&name)), "A 3");
        let long = "x".repeat(40);
        assert!(valid_name(&first_free(&long, |name| name == long)));
    }
}
