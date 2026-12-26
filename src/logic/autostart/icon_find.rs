use crate::logic::autostart::{icon_size, kill_suggest, tool_match};
use crate::logic::tools::catalog::Tool;
use crate::logic::tools::icons;
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

pub const PICK_TYPES: [&str; 4] = ["png", "svg", "jpg", "jpeg"];
pub const OWN_ICON: &str = "custom-";
const STORE_DIR: &str = ".config/yakuda-connect-rust/icons/autostart";
const MAX_ICON_BYTES: usize = 5 * 1024 * 1024;
const DESKTOP_DIRS: [&str; 4] = [
    ".local/share/applications",
"/usr/share/applications",
".local/share/flatpak/exports/share/applications",
"/var/lib/flatpak/exports/share/applications",
];
const THEME_ROOTS: [&str; 5] = [
    ".local/share/icons",
".icons",
"/usr/share/icons",
".local/share/flatpak/exports/share/icons",
"/var/lib/flatpak/exports/share/icons",
];
const FALLBACK_THEME: &str = "hicolor";
const PIXMAPS: &str = "/usr/share/pixmaps";
const ICON_SIZES: [&str; 6] = ["scalable", "256x256", "128x128", "512x512", "64x64", "48x48"];
const ICON_EXTENSIONS: [&str; 2] = ["svg", "png"];

pub fn for_command(cmd: &str) -> Option<PathBuf> {
    if let Some(tool) = tool_match::find_tool(cmd)
        && let Some(icon) = from_tool(tool)
        {
            return Some(icon);
        }
        let program = kill_suggest::program(cmd);
    if program.is_empty() {
        return None;
    }
    let short = program.split('.').next().unwrap_or(&program).to_lowercase();
    from_desktop(&program)
    .or_else(|| theme_icon(&program))
    .or_else(|| theme_icon(&short))
}

pub fn store(path: &Path) -> Result<PathBuf, String> {
    let data = fs::read(path).map_err(|e| e.to_string())?;
    if data.len() > MAX_ICON_BYTES {
        return Err(format!("{} > {MAX_ICON_BYTES} bytes", path.display()));
    }
    let small = icon_size::shrink(&data);
    let is_small = small.is_some();
    let data = small.unwrap_or(data);
    let mut hasher = DefaultHasher::new();
    data.hash(&mut hasher);
    let ext = path.extension().filter(|_| !is_small).map(|ext| ext.to_string_lossy().to_lowercase()).unwrap_or_else(|| "png".to_string());
    let dir = home().join(STORE_DIR);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let target = dir.join(format!("{OWN_ICON}{:016x}.{ext}", hasher.finish()));
    if !target.is_file() {
        fs::write(&target, &data).map_err(|e| e.to_string())?;
    }
    Ok(target)
}

fn from_tool(tool: &Tool) -> Option<PathBuf> {
    icons::cached(tool).or_else(|| {
        [tool.pkg.clone(), tool.key.clone(), kill_suggest::program(&tool.start_cmd), tool.flatpak_id.clone()]
        .iter()
        .filter(|name| !name.is_empty())
        .find_map(|name| theme_icon(name))
    })
}

fn from_desktop(program: &str) -> Option<PathBuf> {
    let home = home();
    for dir in DESKTOP_DIRS {
        let Ok(entries) = fs::read_dir(home.join(dir)) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|ext| ext != "desktop") {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let stem = path.file_stem().map(|stem| stem.to_string_lossy().to_string()).unwrap_or_default();
            let exec_matches = desktop_value(&text, "Exec").is_some_and(|exec| kill_suggest::program(&exec).eq_ignore_ascii_case(program));
            if !stem.eq_ignore_ascii_case(program) && !exec_matches {
                continue;
            }
            if let Some(icon) = desktop_value(&text, "Icon").and_then(|icon| resolve_icon(&icon)) {
                return Some(icon);
            }
        }
    }
    None
}

pub fn desktop_value(text: &str, key: &str) -> Option<String> {
    ini_value(text, "Desktop Entry", key)
}

pub fn resolve_icon(name: &str) -> Option<PathBuf> {
    let path = Path::new(name);
    if path.is_absolute() {
        return path.is_file().then(|| path.to_path_buf());
    }
    theme_icon(name)
}

fn theme_icon(name: &str) -> Option<PathBuf> {
    themes()
    .iter()
    .find_map(|theme| in_theme(theme, name))
    .or_else(|| {
        ICON_EXTENSIONS
        .iter()
        .map(|ext| Path::new(PIXMAPS).join(format!("{name}.{ext}")))
        .find(|path| path.is_file())
    })
}

fn themes() -> Vec<PathBuf> {
    let home = home();
    let roots: Vec<PathBuf> = THEME_ROOTS.iter().map(|root| home.join(root)).collect();
    let mut names = Vec::new();
    if let Some(current) = current_theme() {
        add_theme(&roots, &current, &mut names);
    }
    add_theme(&roots, FALLBACK_THEME, &mut names);
    for root in &roots {
        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            if entry.path().is_dir() {
                add_theme(&roots, &entry.file_name().to_string_lossy(), &mut names);
            }
        }
    }
    names
    .iter()
    .flat_map(|name| roots.iter().map(move |root| root.join(name)))
    .filter(|dir| dir.is_dir())
    .collect()
}

fn add_theme(roots: &[PathBuf], name: &str, names: &mut Vec<String>) {
    let name = name.trim();
    if name.is_empty() || names.iter().any(|known| known == name) {
        return;
    }
    names.push(name.to_string());
    let inherits = roots
    .iter()
    .find_map(|root| fs::read_to_string(root.join(name).join("index.theme")).ok())
    .and_then(|text| ini_value(&text, "Icon Theme", "Inherits"))
    .unwrap_or_default();
    for parent in inherits.split(',') {
        add_theme(roots, parent, names);
    }
}

fn current_theme() -> Option<String> {
    let home = home();
    fs::read_to_string(home.join(".config/kdeglobals"))
    .ok()
    .and_then(|text| ini_value(&text, "Icons", "Theme"))
    .or_else(|| {
        fs::read_to_string(home.join(".config/gtk-3.0/settings.ini"))
        .ok()
        .and_then(|text| ini_value(&text, "Settings", "gtk-icon-theme-name"))
    })
}

fn in_theme(theme: &Path, name: &str) -> Option<PathBuf> {
    let mut dirs: Vec<String> = fs::read_to_string(theme.join("index.theme"))
    .ok()
    .and_then(|text| ini_value(&text, "Icon Theme", "Directories"))
    .map(|list| {
        list.split(',')
        .map(|dir| dir.trim().to_string())
        .filter(|dir| dir.to_lowercase().contains("apps"))
        .collect()
    })
    .unwrap_or_else(|| ICON_SIZES.iter().map(|size| format!("{size}/apps")).collect());
    dirs.sort_by_key(|dir| size_rank(dir));
    dirs
    .iter()
    .flat_map(|dir| ICON_EXTENSIONS.iter().map(move |ext| theme.join(dir).join(format!("{name}.{ext}"))))
    .find(|path| path.is_file())
}

fn size_rank(dir: &str) -> u32 {
    if dir.contains("scalable") {
        return 0;
    }
    let size = dir
    .split(|c: char| !c.is_ascii_digit())
    .filter_map(|part| part.parse::<u32>().ok())
    .max()
    .unwrap_or(0);
    100_000 - size.min(99_999)
}

fn ini_value(text: &str, section: &str, key: &str) -> Option<String> {
    let header = format!("[{section}]");
    let mut inside = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            inside = line == header;
            continue;
        }
        if inside
            && let Some((found, value)) = line.split_once('=')
            && found.trim() == key
            {
                return Some(value.trim().to_string());
            }
    }
    None
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}
