use crate::logic::autostart::icon_find;
use crate::logic::controls::layout;
use crate::logic::games::my_games;
use crate::logic::profiles::{remove_file, write};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

const CONTROLS: &str = "controls";
const COVERS: &str = "covers";
const ICONS: &str = "icons/autostart";
const FOLDERS: [&str; 3] = [CONTROLS, COVERS, ICONS];

pub type Pictures = BTreeMap<String, BTreeMap<String, String>>;
pub type Files = BTreeMap<String, Value>;

pub fn take(root: &Path, data: &Files) -> io::Result<Pictures> {
    let mut pictures = Pictures::new();
    for folder in FOLDERS {
        let mut files = BTreeMap::new();
        for name in names(&root.join(folder)).into_iter().filter(|name| is_used(folder, name, data)) {
            files.insert(name.clone(), STANDARD.encode(fs::read(root.join(folder).join(name))?));
        }
        if !files.is_empty() {
            pictures.insert(folder.into(), files);
        }
    }
    Ok(pictures)
}

pub fn check(pictures: &Pictures) -> bool {
    pictures.values().flatten().all(|(name, data)| is_plain(name) && STANDARD.decode(data).is_ok())
}

pub fn drop_unused(pictures: &mut Pictures, data: &Files) {
    for (folder, files) in pictures.iter_mut() {
        files.retain(|name, _| is_used(folder, name, data));
    }
    pictures.retain(|_, files| !files.is_empty());
}

pub fn apply(root: &Path, pictures: &Pictures) -> io::Result<()> {
    for folder in FOLDERS {
        let dir = root.join(folder);
        let files = pictures.get(folder);
        for (name, data) in files.into_iter().flatten().filter(|(name, _)| is_plain(name)) {
            write(&dir.join(name), &STANDARD.decode(data).map_err(io::Error::other)?)?;
        }
        if folder == CONTROLS {
            for name in names(&dir).into_iter().filter(|name| layout::is_picture(name) && !files.is_some_and(|files| files.contains_key(name))) {
                remove_file(&dir.join(name))?;
            }
        }
    }
    Ok(())
}

pub fn remove_own(root: &Path) -> io::Result<()> {
    for folder in FOLDERS {
        let dir = root.join(folder);
        for name in names(&dir).into_iter().filter(|name| is_own(folder, name)) {
            remove_file(&dir.join(name))?;
        }
    }
    Ok(())
}

fn is_own(folder: &str, name: &str) -> bool {
    match folder {
        CONTROLS => layout::is_picture(name),
        COVERS => my_games::is_own(name),
        ICONS => name.starts_with(icon_find::OWN_ICON),
        _ => false,
    }
}

fn is_used(folder: &str, name: &str, data: &Files) -> bool {
    match folder {
        CONTROLS => layout::is_picture(name),
        COVERS | ICONS => data.values().any(|value| names_file(value, folder, name)),
        _ => false,
    }
}

fn names_file(value: &Value, folder: &str, name: &str) -> bool {
    match value {
        Value::String(text) => Path::new(text).ends_with(Path::new(folder).join(name)),
        Value::Array(list) => list.iter().any(|value| names_file(value, folder, name)),
        Value::Object(entries) => entries.values().any(|value| names_file(value, folder, name)),
        _ => false,
    }
}

fn names(dir: &Path) -> Vec<String> {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    entries.filter(|entry| entry.path().is_file()).filter_map(|entry| entry.file_name().into_string().ok()).collect()
}

fn is_plain(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\', '\0'])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn file_names_stay_in_the_folder() {
        let with = |name: &str, data: &str| Pictures::from([(CONTROLS.into(), BTreeMap::from([(name.into(), data.into())]))]);
        assert!(check(&with("knuckles_left-1.png", "AAAA")));
        assert!(!check(&with("../settings.json", "AAAA")) && !check(&with("", "AAAA")) && !check(&with("a.png", "???")));
    }

    #[test]
    fn only_used_pictures_belong_to_a_profile() {
        let data = Files::from([
            ("autostart.json".into(), json!({"apps": [{"icon": "/home/x/.config/yakuda-connect-rust/icons/autostart/custom-1.png"}]})),
            ("my_games.json".into(), json!({"own": [{"cover": "/home/x/.config/yakuda-connect-rust/covers/own-1.jpg"}]})),
        ]);
        let list = |names: &[&str]| names.iter().map(|name| (name.to_string(), "AAAA".to_string())).collect::<BTreeMap<_, _>>();
        let mut pictures = Pictures::from([
            (ICONS.into(), list(&["custom-1.png", "custom-2.png", "private.jpg"])),
            (COVERS.into(), list(&["own-1.jpg", "private.jpg"])),
            (CONTROLS.into(), list(&["knuckles_left-1.png", "private.jpg"])),
            ("other".into(), list(&["private.jpg"])),
        ]);
        drop_unused(&mut pictures, &data);
        assert_eq!(pictures, Pictures::from([(ICONS.into(), list(&["custom-1.png"])), (COVERS.into(), list(&["own-1.jpg"])), (CONTROLS.into(), list(&["knuckles_left-1.png"]))]));
    }
}
