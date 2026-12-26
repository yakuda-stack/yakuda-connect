use crate::logic::games::shortcuts;
use crate::logic::system::i18n;
use crate::logic::system::shell::find_in_path;
use crate::logic::tools::catalog::Tool;
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const SHORTCUT_FLAG: u64 = 0x0200_0000;
const FLATPAK_ID: &str = "com.valvesoftware.Steam";
const TOOL_APPIDS: [&str; 6] = ["250820", "228980", "1493710", "1070560", "1391110", "1628350"];
const TOOL_PREFIXES: [&str; 5] = ["proton ", "steam linux runtime", "legacy steam runtime", "steamworks common", "steamvr"];
const SYSTEM_COMPAT_DIR: &str = "/usr/share/steam/compatibilitytools.d";

pub struct SteamApp {
    pub appid: String,
    pub name: String,
    pub dir: PathBuf,
}

pub fn available(tool: &Tool) -> bool {
    tool.has_method("steam") && !tool.steam_appid.is_empty() && client().is_some()
}

pub fn installed(tool: &Tool) -> bool {
    if !tool.has_method("steam") || tool.steam_appid.is_empty() {
        return false;
    }
    let manifest = format!("appmanifest_{}.acf", tool.steam_appid);
    steamapps_dirs().iter().any(|dir| dir.join(&manifest).is_file())
}

pub fn install(tool: &Tool) -> Result<(), String> {
    install_app(&tool.steam_appid)
}

pub fn install_app(appid: &str) -> Result<(), String> {
    open(&format!("steam://install/{appid}"))
}

pub fn uninstall(tool: &Tool) -> Result<(), String> {
    open(&format!("steam://uninstall/{}", tool.steam_appid))
}

pub fn launch_command(tool: &Tool) -> Option<Vec<String>> {
    let mut argv = client()?;
    argv.push("-applaunch".into());
    argv.push(tool.steam_appid.clone());
    Some(argv)
}

pub fn start_game(appid: &str) -> Result<(), String> {
    if let Some(id) = appid.parse::<u64>().ok().filter(|_| shortcuts::is_shortcut(appid)) {
        return open(&format!("steam://rungameid/{}", (id << 32) | SHORTCUT_FLAG));
    }
    run(&["-applaunch", appid])
}

pub fn running() -> bool {
    fs::read_dir("/proc")
    .is_ok_and(|list| list.flatten().any(|entry| fs::read_to_string(entry.path().join("comm")).is_ok_and(|name| name.trim() == "steam")))
}

pub fn start() -> Result<(), String> {
    run(&[])
}

pub fn shutdown() -> Result<(), String> {
    run(&["-shutdown"])
}

pub fn installed_games() -> Vec<(String, String)> {
    installed_apps().into_iter().map(|app| (app.appid, app.name)).collect()
}

pub fn installed_apps() -> Vec<SteamApp> {
    let mut games: Vec<SteamApp> = Vec::new();
    for dir in steamapps_dirs() {
        let Ok(entries) = fs::read_dir(&dir) else { continue; };
        for entry in entries.flatten() {
            let file_name = entry.file_name().to_string_lossy().to_string();
            if !file_name.starts_with("appmanifest_") || !file_name.ends_with(".acf") {
                continue;
            }
            let text = fs::read_to_string(entry.path()).unwrap_or_default();
            let (Some(appid), Some(name)) = (acf_value(&text, "appid"), acf_value(&text, "name")) else {
                continue;
            };
            let install = dir.join("common").join(acf_value(&text, "installdir").unwrap_or_default());
            if is_tool(&appid, &name) || is_tool_dir(&install) || games.iter().any(|app| app.appid == appid) {
                continue;
            }
            games.push(SteamApp { appid, name, dir: install });
        }
    }
    games.sort_by_key(|app| app.name.to_lowercase());
    games
}

fn acf_value(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let mut parts = line.split('"').filter(|part| !part.trim().is_empty());
        (parts.next()? == key).then(|| parts.next().map(str::to_string)).flatten()
    })
}

pub fn game_icon(appid: &str) -> Option<PathBuf> {
    roots().into_iter().find_map(|root| {
        let cache = root.join("appcache/librarycache");
        let entries = fs::read_dir(cache.join(appid)).ok()?;
        let hashed = entries.flatten().map(|entry| entry.path()).find(|path| {
            let stem = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or_default();
            let jpg = path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("jpg"));
            jpg && path.is_file() && stem.len() == 40 && stem.bytes().all(|byte| byte.is_ascii_hexdigit())
        });
        hashed.or_else(|| Some(cache.join(format!("{appid}_icon.jpg"))).filter(|path| path.is_file()))
    })
}

pub fn tool_dirs() -> Vec<PathBuf> {
    let mut parents: Vec<PathBuf> = roots().into_iter().map(|root| root.join("compatibilitytools.d")).collect();
    parents.push(PathBuf::from(SYSTEM_COMPAT_DIR));
    parents.extend(steamapps_dirs().into_iter().map(|dir| dir.join("common")));
    let mut dirs = Vec::new();
    for parent in parents {
        let Ok(entries) = fs::read_dir(&parent) else { continue; };
        for path in entries.flatten().map(|entry| entry.path()) {
            let real = fs::canonicalize(&path).unwrap_or(path);
            if is_tool_dir(&real) && !dirs.contains(&real) {
                dirs.push(real);
            }
        }
    }
    dirs
}

fn is_tool_dir(dir: &Path) -> bool {
    dir.join("toolmanifest.vdf").is_file() || dir.join("compatibilitytool.vdf").is_file()
}

pub fn is_tool(appid: &str, name: &str) -> bool {
    let lower = name.to_lowercase();
    TOOL_APPIDS.contains(&appid) || TOOL_PREFIXES.iter().any(|prefix| lower.starts_with(prefix))
}

fn client() -> Option<Vec<String>> {
    if find_in_path("steam") {
        return Some(vec!["steam".into()]);
    }
    if flatpak_dir().is_dir() && find_in_path("flatpak") {
        return Some(vec!["flatpak".into(), "run".into(), FLATPAK_ID.into()]);
    }
    None
}

fn open(url: &str) -> Result<(), String> {
    run(&[url])
}

fn run(args: &[&str]) -> Result<(), String> {
    let argv = client().ok_or_else(|| i18n::tr("tools_steam_failed"))?;
    let mut child = Command::new(&argv[0])
    .args(&argv[1..])
    .args(args)
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .process_group(0)
    .spawn()
    .map_err(|_| i18n::tr("tools_steam_failed"))?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

pub fn roots() -> [PathBuf; 5] {
    let home = home();
    let flatpak = flatpak_dir();
    [
        flatpak.join(".local/share/Steam"),
        flatpak.join(".steam/steam"),
        home.join(".local/share/Steam"),
        home.join(".steam/steam"),
        home.join(".steam/root"),
    ]
}

pub fn steamapps_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for root in roots() {
        let steamapps = root.join("steamapps");
        let vdf = fs::read_to_string(steamapps.join("libraryfolders.vdf")).unwrap_or_default();
        dirs.extend(library_paths(&vdf).map(|path| Path::new(path).join("steamapps")));
        dirs.push(steamapps);
    }
    dirs
}

pub fn missing_library() -> Option<String> {
    roots().iter().find_map(|root| {
        let vdf = fs::read_to_string(root.join("steamapps/libraryfolders.vdf")).ok()?;
        library_paths(&vdf).find(|path| !Path::new(path).join("steamapps").is_dir()).map(str::to_string)
    })
}

pub fn library_paths(vdf: &str) -> impl Iterator<Item = &str> {
    vdf.lines().filter_map(|line| {
        let mut parts = line.split('"').filter(|part| !part.trim().is_empty());
        (parts.next()? == "path").then(|| parts.next()).flatten()
    })
}

fn flatpak_dir() -> PathBuf {
    home().join(".var/app").join(FLATPAK_ID)
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}
