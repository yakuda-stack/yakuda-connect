use crate::logic::config::settings;
use crate::logic::games::prefix::Prefix;
use crate::logic::games::{optimize, proton, steam_config};
use crate::logic::mods::list::{self, State, Step};
use crate::logic::mods::{cpp_runtime, snapshot};
use crate::logic::system::download::download_until;
use crate::logic::system::{gpu, shell};
use crate::logic::tools::appimage;
use crate::tabs::streaming_tab::GPU_KEY;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use zip::ZipArchive;

pub const PORTAL: &str = "400";
pub const PORTAL_2: &str = "620";
#[cfg(test)]
pub const LEFT_4_DEAD_2: &str = "550";
pub const CYBERPUNK: &str = "1091500";

const API: &str = "https://api.github.com/repos";
const CACHE_DIR: &str = ".cache/yakuda-connect-rust/mods";
const VERSION_DIR: &str = ".config/yakuda-connect-rust/mods";
const PART: &str = "yakuda.part";
#[allow(dead_code)]
const VR_LAUNCHER: &str = "cyberpunkvrport/config/vrport-launcher.ini";
const VR_LAUNCHER_DEFAULTS: &str = "width=2048\nheight=2048\nhmd_type=0\ncustom_res=0\ndebug=0\nshow_launcher=1\nvr_enabled=1\nmonitor_output=0\nmenu_call=0\ncheck_updates=1\nlauncher_delay_ms=1000\n";
const MENU_CALL: &str = "menu_call";
const MENU_CALL_GRIP: &str = "menu_call=3";

static STOP: AtomicBool = AtomicBool::new(false);

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct ZipMod {
    #[serde(rename = "github_repo")]
    repo: String,
    #[serde(rename = "asset_start")]
    asset: String,
    #[serde(rename = "asset_without")]
    without: String,
    exe: String,
    #[serde(rename = "windows_file")]
    windows: String,
    linux_build: bool,
    cpp_runtime: bool,
    install_step: String,
    files: Vec<Vec<String>>,
    own_dirs: Vec<String>,
    #[serde(rename = "settings_file")]
    config: String,
    conflicts: Vec<String>,
    must_have: Vec<String>,
    blocker: String,
    root_marker: String,
    #[serde(rename = "move")]
    moves: BTreeMap<String, String>,
}

impl ZipMod {
    pub fn is_valid(&self) -> bool {
        let optional = |path: &String| path.is_empty() || is_safe(path);
        self.repo.contains('/')
        && !self.asset.is_empty()
        && is_safe(&self.exe)
        && !self.files.is_empty()
        && self.files.iter().all(|any| !any.is_empty() && any.iter().all(|file| is_safe(file)))
        && self.own_dirs.iter().all(|dir| is_safe(dir))
        && [&self.windows, &self.config, &self.blocker].into_iter().all(optional)
        && self.moves.values().all(|to| is_safe(to.trim_end_matches('/')))
    }

    fn has_must(&self, options: &str) -> bool {
        self.must_have.iter().all(|arg| options.split_whitespace().any(|token| token == arg))
    }
}

pub fn is(appid: &str) -> bool {
    find(appid).is_some()
}

pub fn own_dirs(appid: &str) -> &'static [String] {
    find(appid).map_or(&[], |entry| &entry.own_dirs)
}

pub fn steps(appid: &str) -> Vec<Step> {
    let (Some(entry), Some(game)) = (find(appid), list::game_dir(appid)) else { return Vec::new(); };
    let plan = optimize::plan(appid, &gpu::vendor(&settings::get(GPU_KEY).unwrap_or_default()), &proton::installed());
    let options = plan.is_some_and(|plan| plan.missing.is_empty());
    let own = steam_config::launch_options(appid).unwrap_or_default();
    let installed = has_files(entry, &game);
    let free = installed && entry.has_must(&own);

    let mut steps = vec![Step::new(options && (!entry.linux_build || steam_config::proton(appid).is_some()), "mods_step_zip_settings", &[list::OPTIMIZE]).free(free)];
    if own.split_whitespace().any(|token| entry.conflicts.iter().any(|conflict| conflict == token)) {
        steps.push(Step { key: "mods_step_zip_conflict", state: State::Problem, actions: &["settings"] }.free(free));
    }
    if entry.linux_build {
        steps.push(Step::new(has_windows(entry, &game), "mods_step_zip_windows", &["library"]));
    } else {
        steps.push(Step::new(Prefix::find(appid).is_some_and(|prefix| prefix.ready()), "mods_step_zip_start", &["start"]));
    }
    if entry.cpp_runtime {
        let runtime = cpp_runtime::ready(appid);
        if !runtime && !cpp_runtime::has_protontricks() {
            steps.push(Step::new(false, "mods_step_zip_protontricks", &["tool:protontricks"]));
        }
        steps.push(Step::new(runtime, "mods_step_zip_runtime", &["runtime"]));
    }
    if !entry.blocker.is_empty() && real_path(&game, &entry.blocker).is_file() {
        steps.push(Step { key: "mods_step_zip_blocker", state: State::Problem, actions: &[] });
    }
    steps.push(Step::new(installed, if entry.install_step.is_empty() { "mods_step_zip" } else { &entry.install_step }, &["zip"]));
    steps
}

pub fn installed(appid: &str) -> bool {
    find(appid).zip(list::game_dir(appid)).is_some_and(|(entry, game)| has_files(entry, &game))
}

pub fn version(appid: &str) -> String {
    fs::read_to_string(version_file(appid)).unwrap_or_default().trim().into()
}

pub fn forget_version(appid: &str) {
    let _ = fs::remove_file(version_file(appid));
}

pub fn start() {
    STOP.store(false, Ordering::SeqCst);
}

pub fn cancel() {
    STOP.store(true, Ordering::SeqCst);
}

pub fn cancelled() -> bool {
    STOP.load(Ordering::SeqCst)
}

pub fn latest(appid: &str) -> Result<String, &'static str> {
    newest(find(appid).ok_or("mods_zip_no_game")?).map(|release| release.version)
}

pub fn news_page(appid: &str) -> Option<String> {
    find(appid).map(|entry| format!("https://github.com/{}/releases", entry.repo))
}

pub fn install(appid: &str, report: &dyn Fn(u64)) -> Result<(), &'static str> {
    start();
    let entry = find(appid).ok_or("mods_zip_no_game")?;
    let game = list::game_dir(appid).filter(|game| has_windows(entry, game)).ok_or("mods_zip_no_game")?;
    let release = newest(entry)?;

    let dir = home().join(CACHE_DIR);
    let file = dir.join(format!("{appid}.zip"));
    fs::create_dir_all(&dir).map_err(|_| "mods_zip_download_failed")?;
    let result = load(&release, &file, report).and_then(|()| unpack(appid, entry, &file, &game));
    let _ = fs::remove_file(&file);
    result?;
    let version = version_file(appid);
    if let Some(dir) = version.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(version, &release.version);
    if !has_files(entry, &game) {
        return Err("mods_zip_unpack_failed");
    }
    Ok(())
}

#[allow(dead_code)]
fn prefer_grip(file: &Path) -> io::Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let text = fs::read_to_string(file).unwrap_or_else(|_| VR_LAUNCHER_DEFAULTS.into());
    fs::write(file, with_grip(&text))
}

fn with_grip(text: &str) -> String {
    let is_call = |line: &str| line.split_once('=').is_some_and(|(key, _)| key.trim() == MENU_CALL);
    let mut lines: Vec<&str> = text.lines().map(|line| if is_call(line) { MENU_CALL_GRIP } else { line }).collect();
    if !lines.contains(&MENU_CALL_GRIP) {
        lines.push(MENU_CALL_GRIP);
    }
    lines.join("\r\n") + "\r\n"
}

pub struct Release {
    pub version: String,
    url: String,
    size: u64,
    sha256: String,
}

fn newest(entry: &ZipMod) -> Result<Release, &'static str> {
    let releases = appimage::github(&format!("{API}/{}/releases?per_page=30", entry.repo)).map_err(|_| "games_proton_no_answer")?;
    pick(&releases, entry).ok_or("mods_zip_no_release")
}

fn pick(releases: &Value, entry: &ZipMod) -> Option<Release> {
    pick_by(releases, &|name| name.starts_with(&entry.asset) && name.ends_with(".zip") && (entry.without.is_empty() || !name.to_lowercase().contains(&entry.without)))
}

pub fn pick_by(releases: &Value, fits: &dyn Fn(&str) -> bool) -> Option<Release> {
    let releases: Vec<&Value> = releases.as_array()?.iter().filter(|release| release["draft"] != true).collect();
    let stable = releases.iter().filter(|release| release["prerelease"] != true);
    let early = releases.iter().filter(|release| release["prerelease"] == true);
    stable.chain(early).find_map(|release| {
        let asset = release["assets"].as_array()?.iter().find(|asset| fits(asset["name"].as_str().unwrap_or_default()))?;
        Some(Release {
            version: release["tag_name"].as_str()?.into(),
            url: asset["browser_download_url"].as_str()?.into(),
            size: asset["size"].as_u64().unwrap_or_default(),
            sha256: asset["digest"].as_str().and_then(|digest| digest.strip_prefix("sha256:")).unwrap_or_default().into(),
        })
    })
}

pub fn load(release: &Release, file: &Path, report: &dyn Fn(u64)) -> Result<(), &'static str> {
    let percent = |done: u64| report((done * 100).checked_div(release.size).unwrap_or_default().min(100));
    if !download_until(&release.url, file, &percent, &|| STOP.load(Ordering::SeqCst)) {
        return Err(if STOP.load(Ordering::SeqCst) { "mods_zip_cancelled" } else { "mods_zip_download_failed" });
    }
    let sum = shell::run_long("sha256sum", &[&file.to_string_lossy()]);
    let fits = release.sha256.is_empty() || sum.split_whitespace().next() == Some(release.sha256.as_str());
    if fits { Ok(()) } else { Err("mods_zip_bad_sum") }
}

fn unpack(appid: &str, entry: &ZipMod, file: &Path, game: &Path) -> Result<(), &'static str> {
    let failed = |_| "mods_zip_unpack_failed";
    let mut archive = File::open(file).ok().and_then(|file| ZipArchive::new(file).ok()).ok_or("mods_zip_unpack_failed")?;
    let names: Vec<String> = (0..archive.len()).map(|index| name(&mut archive, index)).collect();
    let root = names.iter().find_map(|name| name.strip_suffix(&entry.root_marker)).filter(|_| !entry.root_marker.is_empty()).unwrap_or_default().to_string();
    let targets: Vec<(usize, PathBuf)> = names
    .iter()
    .enumerate()
    .filter_map(|(index, name)| Some((index, relative(game, &target(entry, &root, name)?))))
    .collect();
    let complete = entry.files.iter().all(|any| targets.iter().any(|(_, path)| any.iter().any(|file| path.to_string_lossy().eq_ignore_ascii_case(file))));
    if !complete {
        return Err("mods_zip_wrong_package");
    }

    let paths: Vec<String> = targets.iter().map(|(_, path)| path.to_string_lossy().into()).collect();
    snapshot::protect(appid, &paths).map_err(|_| "mods_backup_failed")?;
    for (index, path) in targets {
        let to = game.join(&path);
        let part = PathBuf::from(format!("{}.{PART}", to.display()));
        if let Some(dir) = to.parent() {
            fs::create_dir_all(dir).map_err(failed)?;
        }
        let mut from = archive.by_index(index).map_err(|_| "mods_zip_unpack_failed")?;
        let mut out = File::create(&part).map_err(failed)?;
        io::copy(&mut from, &mut out).map_err(failed)?;
        drop(out);
        if path.to_string_lossy().eq_ignore_ascii_case(&entry.config) && to.is_file() {
            let merged = merge(&fs::read_to_string(&to).unwrap_or_default(), &fs::read_to_string(&part).unwrap_or_default());
            fs::write(&part, merged).map_err(failed)?;
        }
        fs::rename(part, to).map_err(failed)?;
    }
    Ok(())
}

pub fn name(archive: &mut ZipArchive<File>, index: usize) -> String {
    let Ok(file) = archive.by_index(index) else { return String::new(); };
    if file.is_dir() || file.is_symlink() {
        return String::new();
    }
    file.name().map(|name| name.replace('\\', "/")).unwrap_or_default()
}

pub fn is_safe(name: &str) -> bool {
    !name.is_empty() && !name.ends_with('/') && name.split('/').all(|part| !part.is_empty() && part != "." && part != ".." && !part.contains(':'))
}

fn target(entry: &ZipMod, root: &str, name: &str) -> Option<String> {
    if !is_safe(name) {
        return None;
    }
    let name = name.strip_prefix(root)?;
    if entry.moves.is_empty() {
        return Some(name.into());
    }
    let folder = || entry.moves.iter().filter(|(from, _)| from.ends_with('/')).find_map(|(from, to)| Some(format!("{to}{}", name.strip_prefix(from.as_str())?)));
    entry.moves.get(name).cloned().or_else(folder)
}

fn merge(old: &str, new: &str) -> String {
    let key = |line: &str| line.split_once('=').map(|(key, _)| key.trim().to_string()).filter(|key| !key.is_empty() && key.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_'));
    let known: Vec<String> = old.lines().filter_map(key).collect();
    let missing: Vec<&str> = new.lines().filter(|line| key(line).is_some_and(|key| !known.contains(&key))).collect();
    if missing.is_empty() {
        return old.into();
    }
    let end = if old.contains("\r\n") { "\r\n" } else { "\n" };
    let gap = if old.is_empty() || old.ends_with('\n') { "" } else { end };
    format!("{old}{gap}{}{end}", missing.join(end))
}

fn has_windows(entry: &ZipMod, game: &Path) -> bool {
    [&entry.exe, &entry.windows].into_iter().filter(|file| !file.is_empty()).all(|file| real_path(game, file).is_file())
}

fn has_files(entry: &ZipMod, game: &Path) -> bool {
    entry.files.iter().all(|any| any.iter().any(|file| real_path(game, file).is_file()))
}

pub fn real_path(game: &Path, path: &str) -> PathBuf {
    game.join(relative(game, path))
}

fn relative(game: &Path, path: &str) -> PathBuf {
    let mut found = PathBuf::new();
    for part in path.split('/') {
        let dir = game.join(&found);
        let exact = dir.join(part).exists();
        let other = || fs::read_dir(&dir).ok()?.flatten().map(|entry| entry.file_name()).find(|name| name.to_string_lossy().eq_ignore_ascii_case(part));
        match if exact { None } else { other() } {
            Some(name) => found.push(name),
            None => found.push(part),
        }
    }
    found
}

fn find(appid: &str) -> Option<&'static ZipMod> {
    list::find(appid)?.zip.as_ref()
}

fn version_file(appid: &str) -> PathBuf {
    home().join(VERSION_DIR).join(format!("{appid}.version"))
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn entry(appid: &str) -> &'static ZipMod {
        find(appid).unwrap()
    }

    #[test]
    fn left_4_dead_2_needs_insecure() {
        let game = entry(LEFT_4_DEAD_2);
        assert!(!game.has_must("gamemoderun %command%"));
        assert!(game.has_must("gamemoderun %command% -insecure -novid"));
        assert!(entry(CYBERPUNK).has_must(""));
    }

    #[test]
    fn portal_files_land_where_the_game_looks() {
        let to = |name: &str| target(entry(PORTAL), "Portal1VR/", name);
        assert_eq!(to("Portal1VR/Release/d3d9.dll").as_deref(), Some("bin/d3d9.dll"));
        assert_eq!(to("Portal1VR/L4D2VR/materials/a/b.vmt").as_deref(), Some("portal/custom/portal1vr/materials/a/b.vmt"));
        assert_eq!(to("Portal1VR/Uninstall.ps1"), None);
        assert_eq!(target(entry(PORTAL_2), "", "../x.dll"), None);
        assert_eq!(target(entry(PORTAL_2), "", "C:/x.dll"), None);
        assert_eq!(target(entry(PORTAL_2), "", "bin/d3d9.dll").as_deref(), Some("bin/d3d9.dll"));
    }

    #[test]
    fn settings_survive_an_update() {
        assert_eq!(merge("Scale=5\r\n", "Scale=1\r\nNew=2\r\n# text\r\n"), "Scale=5\r\nNew=2\r\n");
        assert_eq!(merge("Scale=5", "New=2\n"), "Scale=5\nNew=2\n");
        assert_eq!(merge("Scale=5\n", "Scale=1\n"), "Scale=5\n");
    }

    #[test]
    fn cyberpunk_menu_on_grip() {
        assert!(with_grip(VR_LAUNCHER_DEFAULTS).contains("monitor_output=0\r\nmenu_call=3\r\ncheck_updates=1\r\n"));
        assert_eq!(with_grip("width=9\r\nmenu_call = 1\r\n"), "width=9\r\nmenu_call=3\r\n");
        assert_eq!(with_grip("width=9\n"), "width=9\r\nmenu_call=3\r\n");
    }

    #[test]
    fn stable_release_first() {
        let asset = |name: &str| serde_json::json!([{"name": name, "browser_download_url": name, "size": 1, "digest": "sha256:ab"}]);
        let releases = serde_json::json!([
            {"tag_name": "new", "prerelease": true, "assets": asset("Portal2VR.zip")},
            {"tag_name": "debug", "assets": asset("Portal2VR_Debug.zip")},
            {"tag_name": "old", "assets": asset("Portal2VR.zip")},
        ]);
        let release = pick(&releases, entry(PORTAL_2)).unwrap();
        assert_eq!((release.version.as_str(), release.sha256.as_str()), ("old", "ab"));
        assert_eq!(pick(&serde_json::json!([releases[0]]), entry(PORTAL_2)).unwrap().version, "new");
    }

    #[test]
    fn unpacks_into_existing_folders() {
        let root = std::env::temp_dir().join(format!("yakuda-zip-{}", std::process::id()));
        let game = root.join("game");
        fs::create_dir_all(game.join("Bin")).unwrap();
        let file = root.join("mod.zip");
        let mut zip = zip::ZipWriter::new(File::create(&file).unwrap());
        for name in ["bin/d3d9.dll", "bin/openvr_api.dll", "VR/config.txt"] {
            zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(b"A=1\n").unwrap();
        }
        zip.finish().unwrap();
        unpack(PORTAL_2, entry(PORTAL_2), &file, &game).unwrap();
        assert!(game.join("Bin/d3d9.dll").is_file() && !game.join("bin").exists());
        assert!(has_files(entry(PORTAL_2), &game));
        fs::write(game.join("portal2.exe"), "").unwrap();
        assert!(!has_windows(entry(PORTAL_2), &game));
        fs::write(game.join("Bin/engine.dll"), "").unwrap();
        assert!(has_windows(entry(PORTAL_2), &game));
        assert_eq!(unpack(LEFT_4_DEAD_2, entry(LEFT_4_DEAD_2), &file, &game), Err("mods_zip_wrong_package"));
        fs::remove_dir_all(root).unwrap();
    }
}
