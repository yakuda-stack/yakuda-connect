use crate::logic::controls::openxr::state::State;
use crate::logic::profiles::pictures::{self, Pictures};
use crate::logic::profiles::{remove_file, write};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

const FORMAT: u32 = 1;
const SETTINGS: &str = "settings.json";
const AUTOSTART: &str = "autostart.json";
const APPS: &str = "apps";
const RULES: &str = "rules";
const FILES: [&str; 5] = ["my_games.json", "controls_profiles.json", "controls_layout.json", "controls_manifests.json", "turning.json"];
pub const ACTIVE_KEY: &str = "app_profile_active";
const GLOBAL_KEYS: [&str; 24] = [
    "first_run",
    "old_tools",
    "xrizer_question",
    "xrizer_vr_starts",
    "language",
    "renderer",
    "ui_scale",
    "ready_made_hint",
    "all_installed",
    "aur_popup_hidden",
    "arch_flatpak",
    "vr_backup_created",
    "performance_ufw_failed",
    "performance_firewalld_done",
    "openxr_runtime_choice",
    "openvr_compat_before_steamvr",
    "audio_mic_original",
    "obsolete_pkgs_declined",
    "backup_gone_silent",
    "proton_checked",
    "proton_updates",
    "tools_list_online",
    "unpair_old_headsets",
    "unpair_old_headsets_days",
];
const GLOBAL_STARTS: [&str; 5] = ["app_profile_", "card_open_", "optional_", "settings_open_", "terminal_"];

type Settings = BTreeMap<String, String>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub format: u32,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub complete: bool,
    pub settings: Settings,
    #[serde(default)]
    pub files: BTreeMap<String, Value>,
    #[serde(default)]
    pub openxr: Vec<State>,
    #[serde(default)]
    pub pictures: Pictures,
}

impl Profile {
    pub fn parse(text: &str) -> Option<Profile> {
        let mut profile: Profile = serde_json::from_str(text).ok()?;
        pictures::drop_unused(&mut profile.pictures, &profile.files);
        (profile.format == FORMAT && pictures::check(&profile.pictures)).then_some(profile)
    }
}

pub fn take(root: &Path, with_rules: bool) -> io::Result<Profile> {
    let mut settings: Settings = read(root, SETTINGS)?.map(serde_json::from_value).transpose()?.unwrap_or_default();
    settings.retain(|key, _| !is_global(key));
    let mut files = BTreeMap::new();
    for name in FILES {
        if let Some(data) = read(root, name)? {
            files.insert(name.to_string(), data);
        }
    }
    if let Some(mut data) = read(root, AUTOSTART)? {
        if let Some(entries) = data.as_object_mut().filter(|_| !with_rules) {
            entries.remove(RULES);
        }
        files.insert(AUTOSTART.into(), data);
    }
    let pictures = pictures::take(root, &files)?;
    Ok(Profile { format: FORMAT, name: String::new(), complete: false, settings, files, openxr: Vec::new(), pictures })
}

pub fn apply(root: &Path, profile: &Profile, name: &str, with_rules: bool) -> io::Result<()> {
    let mut settings: Settings = read(root, SETTINGS)?.map(serde_json::from_value).transpose()?.unwrap_or_default();
    settings.retain(|key, _| is_global(key));
    settings.extend(profile.settings.iter().filter(|(key, _)| !is_global(key)).map(|(key, value)| (key.clone(), value.clone())));
    settings.insert(ACTIVE_KEY.into(), name.into());

    pictures::apply(root, &profile.pictures)?;
    for file in FILES {
        match profile.files.get(file) {
            Some(data) => save(root, file, data)?,
            None => remove_file(&root.join(file))?,
        }
    }
    let current = read(root, AUTOSTART)?.unwrap_or_default();
    save(root, AUTOSTART, &autostart(&current, profile.files.get(AUTOSTART), with_rules || profile.complete))?;
    save(root, SETTINGS, &json!(settings))
}

fn autostart(current: &Value, saved: Option<&Value>, with_rules: bool) -> Value {
    let list = |data: Option<&Value>, key: &str| data.and_then(|data| data.get(key)).filter(|list| list.is_array()).cloned();
    let own_rules = list(saved, RULES).filter(|_| with_rules);
    json!({
        APPS: list(saved, APPS).unwrap_or(json!([])),
        RULES: own_rules.or_else(|| list(Some(current), RULES)).unwrap_or(json!([])),
    })
}

fn is_global(key: &str) -> bool {
    GLOBAL_KEYS.contains(&key) || GLOBAL_STARTS.iter().any(|start| key.starts_with(start))
}

fn read(root: &Path, name: &str) -> io::Result<Option<Value>> {
    match fs::read_to_string(root.join(name)) {
        Ok(text) => serde_json::from_str(&text).map(Some).map_err(|err| io::Error::other(format!("{name}: {err}"))),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err),
    }
}

fn save(root: &Path, name: &str, data: &Value) -> io::Result<()> {
    write(&root.join(name), serde_json::to_string_pretty(data)?.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("yakuda-profile-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn goes_back_to_the_saved_state() -> io::Result<()> {
        let root = folder("back");
        save(&root, SETTINGS, &json!({"language": "de", "design_theme": "nord", "optional_xrbinder": "true"}))?;
        save(&root, AUTOSTART, &json!({"apps": [{"cmd": "wayvr"}], "rules": [{"id": 1}]}))?;
        save(&root, "turning.json", &json!({"1": {}}))?;
        write(&root.join("controls/knuckles_left-1.png"), b"old")?;
        write(&root.join("icons/autostart/private.jpg"), b"private")?;
        let text = serde_json::to_string(&take(&root, false)?)?;
        let profile = Profile::parse(&text).ok_or(io::Error::other("not readable"))?;
        assert_eq!(profile.settings, Settings::from([("design_theme".into(), "nord".into())]));
        assert!(profile.files[AUTOSTART].get(RULES).is_none());
        assert!(!text.contains("private"));

        save(&root, SETTINGS, &json!({"language": "fr", "design_theme": "pink", "tray_close": "true", "settings_open_app": "true"}))?;
        save(&root, AUTOSTART, &json!({"apps": [], "rules": [{"id": 2}]}))?;
        save(&root, "my_games.json", &json!({}))?;
        write(&root.join("controls/knuckles_left-1.png"), b"new")?;
        write(&root.join("controls/knuckles_left-2.png"), b"new")?;
        apply(&root, &profile, "VRChat", true)?;
        assert_eq!(read(&root, SETTINGS)?, Some(json!({"app_profile_active": "VRChat", "design_theme": "nord", "language": "fr", "settings_open_app": "true"})));
        assert_eq!(read(&root, AUTOSTART)?, Some(json!({"apps": [{"cmd": "wayvr"}], "rules": [{"id": 2}]})));
        let complete = Profile { complete: true, ..take(&root, true)? };
        save(&root, AUTOSTART, &json!({"apps": [], "rules": []}))?;
        apply(&root, &complete, "VRChat", false)?;
        assert_eq!(read(&root, AUTOSTART)?, Some(json!({"apps": [{"cmd": "wayvr"}], "rules": [{"id": 2}]})));
        assert!(root.join("turning.json").exists() && !root.join("my_games.json").exists());
        assert_eq!(fs::read(root.join("controls/knuckles_left-1.png"))?, b"old");
        assert!(!root.join("controls/knuckles_left-2.png").exists());
        fs::remove_dir_all(root)
    }

    #[test]
    fn rules_only_change_when_they_belong_to_the_profile() {
        let current = json!({"apps": [1], "rules": [2]});
        let saved = json!({"apps": [3], "rules": [4]});
        assert_eq!(autostart(&current, Some(&saved), true), json!({"apps": [3], "rules": [4]}));
        assert_eq!(autostart(&current, Some(&saved), false), json!({"apps": [3], "rules": [2]}));
        assert_eq!(autostart(&current, None, true), json!({"apps": [], "rules": [2]}));
    }

    #[test]
    fn other_files_are_no_profile() {
        assert!(Profile::parse("{}").is_none() && Profile::parse("x").is_none());
        assert!(Profile::parse(r#"{"format": 1, "settings": {"tray": true}}"#).is_none());
        assert!(Profile::parse(r#"{"format": 2, "settings": {}}"#).is_none());
        assert!(Profile::parse(r#"{"format": 1, "settings": {}}"#).is_some());
    }

    #[test]
    fn a_broken_file_is_not_lost() -> io::Result<()> {
        let root = folder("broken");
        write(&root.join("turning.json"), b"{ broken")?;
        assert!(take(&root, true).is_err());
        fs::remove_dir_all(root)
    }
}
