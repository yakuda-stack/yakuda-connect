use crate::logic::autostart::{desktop_apps, kill_suggest, process_watch, trigger_picker};
use crate::logic::system::shell;
use crate::logic::tools::{catalog, icons, launch, status};
use std::path::PathBuf;

const FLATPAK_ICON_ROOTS: [&str; 2] = [
    ".local/share/flatpak/exports/share/icons/hicolor",
"/var/lib/flatpak/exports/share/icons/hicolor",
];
const ICON_SIZES: [&str; 6] = ["scalable", "256x256", "128x128", "512x512", "64x64", "48x48"];
const ICON_EXTENSIONS: [&str; 2] = ["svg", "png"];
const SKIP_FLATPAKS: [&str; 1] = ["io.github.wivrn.wivrn"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Tool,
    Flatpak,
    Desktop,
}

impl Origin {
    pub const ALL: [Origin; 3] = [Origin::Tool, Origin::Flatpak, Origin::Desktop];

    pub fn index(self) -> usize {
        match self {
            Origin::Tool => 0,
            Origin::Flatpak => 1,
            Origin::Desktop => 2,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Origin::Tool => "dashboard_autostart_from_tools",
            Origin::Flatpak => "dashboard_autostart_from_flatpak",
            Origin::Desktop => "dashboard_autostart_from_desktop",
        }
    }
}

#[derive(Clone)]
pub struct Candidate {
    pub name: String,
    pub cmd: String,
    pub icon: Option<PathBuf>,
    pub terminal: bool,
    pub origin: Origin,
}

pub fn all() -> Vec<Candidate> {
    let mut list = tools();
    let mut found = flatpaks();
    found.retain(|flat| !list.iter().any(|tool| tool.cmd == flat.cmd));
    list.append(&mut found);
    let keys: Vec<String> = list.iter().map(|known| same_key(&known.cmd)).collect();
    list.append(&mut desktop(&keys));
    list
}

pub fn tools() -> Vec<Candidate> {
    if catalog::all().any(|tool| status::cached(&tool.key).is_none()) {
        status::scan_all();
    }
    let mut list: Vec<Candidate> = catalog::all()
    .filter_map(|tool| {
        let source = status::cached(&tool.key)?;
        if !source.installed() {
            return None;
        }
        Some(Candidate {
            name: tool.name.clone(),
             cmd: launch::command_line(tool, &source)?,
             icon: icons::cached(tool),
             terminal: tool.terminal,
             origin: Origin::Tool,
        })
    })
    .collect();
    list.sort_by_key(|candidate| (candidate.icon.is_none(), candidate.name.to_lowercase()));
    list
}

pub fn flatpaks() -> Vec<Candidate> {
    if !shell::find_in_path("flatpak") {
        return Vec::new();
    }
    let mut list: Vec<Candidate> = shell::run("flatpak", &["list", "--app", "--columns=application,name"])
    .lines()
    .filter_map(|line| {
        let (id, name) = line.split_once('\t')?;
        let id = id.trim();
        if id.is_empty() || SKIP_FLATPAKS.contains(&id) {
            return None;
        }
        let name = if name.trim().is_empty() { id } else { name.trim() };
        Some(Candidate {
            name: name.to_string(),
             cmd: format!("flatpak run {id}"),
             icon: flatpak_icon(id),
             terminal: false,
             origin: Origin::Flatpak,
        })
    })
    .collect();
    list.sort_by_key(|candidate| candidate.name.to_lowercase());
    list
}

pub fn desktop(keys: &[String]) -> Vec<Candidate> {
    let mut cmds: Vec<String> = Vec::new();
    let mut list: Vec<Candidate> = Vec::new();
    for app in desktop_apps::all() {
        let key = same_key(&app.cmd);
        if key.is_empty() || keys.contains(&key) || SKIP_FLATPAKS.contains(&key.as_str()) || cmds.contains(&app.cmd) {
            continue;
        }
        cmds.push(app.cmd.clone());
        list.push(Candidate {
            name: app.name,
             cmd: app.cmd,
             icon: app.icon,
             terminal: app.terminal,
             origin: Origin::Desktop,
        });
    }
    list.sort_by_key(|candidate| (candidate.icon.is_none(), candidate.name.to_lowercase()));
    list
}

fn same_key(cmd: &str) -> String {
    if let Some(appid) = trigger_picker::steam_appid(cmd) {
        return format!("appid={appid}");
    }
    process_watch::norm(&kill_suggest::program(cmd))
}

fn flatpak_icon(id: &str) -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var("HOME").unwrap_or_default());
    for root in FLATPAK_ICON_ROOTS {
        let root = home.join(root);
        for size in ICON_SIZES {
            for ext in ICON_EXTENSIONS {
                let path = root.join(size).join("apps").join(format!("{id}.{ext}"));
                if path.is_file() {
                    return Some(path);
                }
            }
        }
    }
    None
}
