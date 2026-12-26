use crate::logic::autostart::icon_find;
use std::fs;
use std::path::PathBuf;

const DESKTOP_DIRS: [&str; 6] = [
    ".local/share/applications",
".local/share/flatpak/exports/share/applications",
"/var/lib/flatpak/exports/share/applications",
"/usr/local/share/applications",
"/usr/share/applications",
"/var/lib/snapd/desktop/applications",
];
const FIELD_CODES: [&str; 13] = ["%f", "%F", "%u", "%U", "%d", "%D", "%n", "%N", "%i", "%c", "%k", "%v", "%m"];

#[derive(Clone)]
pub struct DesktopApp {
    pub name: String,
    pub cmd: String,
    pub icon: Option<PathBuf>,
    pub terminal: bool,
}

pub fn all() -> Vec<DesktopApp> {
    let home = PathBuf::from(std::env::var("HOME").unwrap_or_default());
    let mut seen: Vec<String> = Vec::new();
    let mut list = Vec::new();
    for dir in DESKTOP_DIRS {
        let Ok(entries) = fs::read_dir(home.join(dir)) else { continue; };
        for path in entries.flatten().map(|entry| entry.path()) {
            if path.extension().is_none_or(|ext| ext != "desktop") {
                continue;
            }
            let file = path.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
            if seen.contains(&file) {
                continue;
            }
            seen.push(file);
            let Ok(text) = fs::read_to_string(&path) else { continue; };
            if let Some(app) = parse(&text) {
                list.push(app);
            }
        }
    }
    list
}

fn parse(text: &str) -> Option<DesktopApp> {
    let value = |key: &str| icon_find::desktop_value(text, key);
    if value("Type").as_deref() != Some("Application") || is_true(value("NoDisplay")) || is_true(value("Hidden")) {
        return None;
    }
    let name = value("Name").filter(|name| !name.is_empty())?;
    let cmd = clean_exec(&value("Exec")?);
    if cmd.is_empty() {
        return None;
    }
    Some(DesktopApp {
        name,
         cmd,
         icon: value("Icon").and_then(|icon| icon_find::resolve_icon(&icon)),
         terminal: is_true(value("Terminal")),
    })
}

fn clean_exec(exec: &str) -> String {
    exec.split_whitespace()
    .filter(|token| !FIELD_CODES.contains(token))
    .collect::<Vec<_>>()
    .join(" ")
}

fn is_true(value: Option<String>) -> bool {
    value.is_some_and(|value| value.eq_ignore_ascii_case("true"))
}
