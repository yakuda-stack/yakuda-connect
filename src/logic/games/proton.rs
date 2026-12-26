use crate::logic::games::{steam_config, vdf};
use crate::logic::tools::steam;
use std::fs;
use std::path::Path;

const SYSTEM: &str = "/usr";
const PREFIX_VERSION: &str = "CURRENT_PREFIX_VERSION";
const TOOLS: [&str; 2] = ["compatibilitytools", "compat_tools"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proton {
    pub id: String,
    pub name: String,
    pub system: bool,
    pub built: u64,
    pub major: u32,
}

pub fn installed() -> Vec<Proton> {
    let mut list: Vec<Proton> = Vec::new();
    for dir in steam::tool_dirs() {
        for proton in read(&dir) {
            let proton = Proton { system: dir.starts_with(SYSTEM), built: built(&dir), major: major(&dir), ..proton };
            if list.iter().all(|known| known.id != proton.id) {
                list.push(proton);
            }
        }
    }
    list.sort_by_key(|proton| proton.name.to_lowercase());
    list
}

pub fn tricks_name(appid: &str) -> Option<String> {
    let id = steam_config::proton(appid)?;
    installed().iter().find(|proton| proton.id == id).map(name_for_tricks)
}

fn name_for_tricks(proton: &Proton) -> String {
    if !proton.id.starts_with("proton_") {
        return proton.id.clone();
    }
    proton.name.replace(" - ", " ").replace(" (Beta)", "")
}

fn built(dir: &Path) -> u64 {
    fs::read_to_string(dir.join("version")).ok().and_then(|text| text.split_whitespace().next()?.parse().ok()).unwrap_or(0)
}

fn major(dir: &Path) -> u32 {
    let script = fs::read_to_string(dir.join("proton")).unwrap_or_default();
    script.lines().find_map(|line| line.trim().strip_prefix(PREFIX_VERSION)).map_or(0, major_of)
}

pub fn major_of(version: &str) -> u32 {
    let digits = version.trim_start_matches(|letter: char| !letter.is_ascii_digit());
    let end = digits.find(|letter: char| !letter.is_ascii_digit()).unwrap_or(digits.len());
    digits[..end].parse().unwrap_or(0)
}

fn read(dir: &Path) -> Vec<Proton> {
    match fs::read(dir.join("compatibilitytool.vdf")) {
        Ok(data) => custom(&data),
        Err(_) => dir.file_name().and_then(|name| valve(&name.to_string_lossy())).into_iter().collect(),
    }
}

fn custom(data: &[u8]) -> Vec<Proton> {
    vdf::blocks(data, &TOOLS)
    .into_iter()
    .filter_map(|id| {
        let field = |key| vdf::get(data, &[TOOLS[0], TOOLS[1], &id, key]);
        if field("from_oslist").is_some_and(|os| os != "windows") {
            return None;
        }
        let name = field("display_name").filter(|name| !name.is_empty()).unwrap_or_else(|| id.clone());
        Some(Proton { id, name, system: false, built: 0, major: 0 })
    })
    .collect()
}

fn valve(folder: &str) -> Option<Proton> {
    let lower = folder.trim().to_lowercase();
    let version = lower.trim_end_matches("(beta)").trim().strip_prefix("proton")?.trim_start_matches([' ', '-']);
    let id = match version {
        "experimental" | "hotfix" => format!("proton_{version}"),
        _ => {
            let (major, minor) = version.split_once('.')?;
            if major.is_empty() || !(major.to_string() + minor).bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            format!("proton_{major}{}", if minor == "0" { "" } else { minor })
        }
    };
    Some(Proton { id, name: folder.trim().into(), system: false, built: 0, major: 0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_major_version() {
        for (text, number) in [("11.0-100", 11), ("GE-Proton10-33\n", 10), ("CachyOS-11.0-100", 11), ("=\"GE-Proton8-32\"", 8), ("", 0), ("unbekannt", 0)] {
            assert_eq!(major_of(text), number);
        }
    }

    #[test]
    fn names() {
        let id = |folder| valve(folder).map(|proton| proton.id);
        assert_eq!(id("Proton 10.0").as_deref(), Some("proton_10"));
        assert_eq!(id("Proton 9.0 (Beta)").as_deref(), Some("proton_9"));
        assert_eq!(id("Proton 5.13").as_deref(), Some("proton_513"));
        assert_eq!(id("Proton - Experimental").as_deref(), Some("proton_experimental"));
        assert_eq!(id("Proton Hotfix").as_deref(), Some("proton_hotfix"));
        assert_eq!(id("SteamLinuxRuntime_sniper"), None);
        let tricks = |folder| valve(folder).map(|proton| name_for_tricks(&proton));
        assert_eq!(tricks("Proton - Experimental").as_deref(), Some("Proton Experimental"));
        assert_eq!(tricks("Proton 9.0 (Beta)").as_deref(), Some("Proton 9.0"));
        assert_eq!(name_for_tricks(&Proton { id: "GE-Proton10-26".into(), name: "GE 10".into(), system: false, built: 0, major: 0 }), "GE-Proton10-26");
        let data = b"\"compatibilitytools\"\n{\n\"compat_tools\"\n{\n\"GE-Proton10-26\" // Internal name\n{\n\"install_path\" \".\"\n\"display_name\" \"GE 10\"\n\"from_oslist\" \"windows\"\n}\n\"native\"\n{\n\"from_oslist\" \"linux\"\n}\n}\n}\n";
        assert_eq!(custom(data), [Proton { id: "GE-Proton10-26".into(), name: "GE 10".into(), system: false, built: 0, major: 0 }]);
    }
}
