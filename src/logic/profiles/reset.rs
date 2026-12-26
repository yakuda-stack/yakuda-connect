use crate::logic::profiles::{openxr, pictures, remove_file, root, write};
use crate::logic::system::log;
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

const SETTINGS: &str = "settings.json";
const FILES: [&str; 5] = ["autostart.json", "my_games.json", "controls_manifests.json", "openxr_links.json", "turning.json"];
const EMPTY: [(&str, &str); 2] = [("controls_layout.json", "{}"), ("controls_profiles.json", r#"{"profiles":{}}"#)];
const KEPT: [&str; 6] = ["vr_backup_created", "openxr_runtime_choice", "openvr_compat_before_steamvr", "audio_mic_original", "performance_ufw_failed", "performance_firewalld_done"];

pub fn run() -> io::Result<()> {
    openxr::apply(&[])?;
    clear(&root())?;
    log::info("app reset");
    Ok(())
}

fn clear(root: &Path) -> io::Result<()> {
    pictures::remove_own(root)?;
    for file in FILES {
        remove_file(&root.join(file))?;
    }
    for (file, text) in EMPTY {
        write(&root.join(file), text.as_bytes())?;
    }
    let mut settings: BTreeMap<String, String> = fs::read_to_string(root.join(SETTINGS)).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
    settings.retain(|key, _| KEPT.contains(&key.as_str()));
    write(&root.join(SETTINGS), json!(settings).to_string().as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_is_not_a_setting() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("yakuda-reset-{}", std::process::id()));
        let kept = ["profiles/A.json", "backup/x", "backups/games/1/x", "tools/x", "mods/x", "config/games.json", "games.json", "tools.json", "icons/tool.png", "icons/autostart/private.jpg", "covers/private.jpg", "controls/private.jpg"];
        let gone = ["autostart.json", "my_games.json", "covers/own-1.png", "controls/knuckles_left-1.png", "icons/autostart/custom-1.png"];
        for file in kept.iter().chain(&gone) {
            write(&root.join(file), b"x")?;
        }
        write(&root.join(SETTINGS), br#"{"language":"de","openxr_runtime_choice":"steamvr"}"#)?;
        clear(&root)?;
        assert!(kept.iter().all(|file| root.join(file).exists()));
        assert!(gone.iter().all(|file| !root.join(file).exists()));
        assert_eq!(fs::read_to_string(root.join(SETTINGS))?, r#"{"openxr_runtime_choice":"steamvr"}"#);
        fs::remove_dir_all(root)
    }
}
