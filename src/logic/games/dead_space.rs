use crate::logic::config::settings;
use crate::logic::games::prefix::Prefix;
use crate::logic::games::{optimize, proton};
use crate::logic::install::distro::{self, Distro};
use crate::logic::system::download::download_until;
use crate::logic::mods::list::{OPTIMIZE, State, Step};
use crate::logic::system::{gpu, shell};
use crate::logic::tools::{appimage, status, steam};
use crate::tabs::streaming_tab::GPU_KEY;
use serde_json::Value;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

pub const APPID: &str = "17470";
pub const MOD_PAGE: &str = "https://talemann-vr.com/DeadSpace/instructions.html";

const RELEASES: &str = "https://api.github.com/repos/Patola/Proton/releases?per_page=10";
const PROTONTRICKS: &str = "protontricks-launch";
const PROTONTRICKS_FLATPAK: &str = "com.github.Matoking.protontricks";
const SCRIPT: &str = "dsvr-patch-exe.sh";
const SCRIPT_DIR: &str = ".config/yakuda-connect-rust/tools";
const EXE: &str = "Dead Space.exe";
const ORIGINAL: &str = "Dead Space.exe.dsvr_orig";
const PART: &str = "Dead Space.exe.yakuda.part";
const MOD_DIR: &str = "dsvr";
const HEADER: u64 = 4096;
const EA_SECTION: &[u8] = b".ooa";
const STEAM_SECTION: &[u8] = b".bind";
const FOUR_GB: u16 = 0x20;
const TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Exe {
    Missing,
    FromEa,
    Original { protected: bool },
    Prepared,
}

pub struct Status {
    pub settings: bool,
    pub started: bool,
    pub protontricks: bool,
    pub mod_installed: bool,
    pub mono: bool,
    pub exe: Exe,
    pub original: bool,
}

impl Status {
    pub fn needs_mono(&self) -> bool {
        self.exe == Exe::Original { protected: true } && !self.mono
    }

    pub fn can_undo(&self) -> bool {
        self.exe == Exe::Prepared && self.original
    }
}

pub fn status() -> Status {
    let dir = game_dir();
    Status {
        settings: optimize::plan(APPID, &gpu::vendor(&settings::get(GPU_KEY).unwrap_or_default()), &proton::installed()).is_some_and(|plan| plan.done()),
        started: Prefix::find(APPID).is_some_and(|prefix| prefix.ready()),
        protontricks: shell::find_in_path(PROTONTRICKS) || status::flatpak_installed(PROTONTRICKS_FLATPAK),
        mod_installed: dir.as_ref().is_some_and(|dir| dir.join(MOD_DIR).is_dir()),
        mono: shell::find_in_path("mono"),
        exe: dir.as_ref().and_then(|dir| header(&dir.join(EXE)).ok()).map_or(Exe::Missing, |header| inspect(&header)),
        original: dir.is_some_and(|dir| dir.join(ORIGINAL).is_file()),
    }
}

pub fn steps() -> Vec<Step> {
    let status = status();
    let problem = |key| Step { key, state: State::Problem, actions: &[] };
    let mut steps = vec![
        Step::new(status.settings, "mods_step_ds_settings", &[OPTIMIZE]).free(status.mod_installed),
        Step::new(status.started, "mods_step_ds_start", &["start"]),
    ];
    if !status.mod_installed && !status.protontricks {
        steps.push(Step::new(false, "mods_step_ds_protontricks", &["tool:protontricks"]));
    }
    steps.push(Step::new(status.mod_installed, "mods_step_ds_mod", &["mod-page", "setup-file"]));
    if status.needs_mono() {
        steps.push(if mono_command().is_some() { Step::new(false, "mods_step_ds_mono", &["mono"]) } else { problem("mods_step_ds_mono") });
    }
    steps.push(match status.exe {
        Exe::Missing => problem("games_ds_no_game"),
        Exe::FromEa => problem("games_ds_ea"),
        Exe::Original { .. } => Step::new(false, "mods_step_ds_exe", &["prepare"]),
        Exe::Prepared => Step::new(true, "mods_step_ds_exe", &[]),
    });
    steps
}

pub fn run_setup(file: &Path) -> Result<(), &'static str> {
    let dir = game_dir().ok_or("games_ds_no_game")?;
    let version = proton::tricks_name(APPID).map(|name| format!("PROTON_VERSION={name}"));
    let mut command = if shell::find_in_path(PROTONTRICKS) {
        let mut command = Command::new("env");
        command.args(&version).arg(PROTONTRICKS);
        command
    } else {
        let mut command = Command::new("flatpak");
        command.arg("run").args(version.iter().map(|version| format!("--env={version}")));
        for path in [file.parent().unwrap_or(file), &dir] {
            command.arg(format!("--filesystem={}", path.display()));
        }
        command.args([&format!("--command={PROTONTRICKS}"), PROTONTRICKS_FLATPAK]);
        command
    };
    command.args(["--appid", APPID]).arg(file).status().map_err(|_| "mods_setup_failed")?;
    if status().mod_installed { Ok(()) } else { Err("mods_setup_missing") }
}

pub fn mono_command() -> Option<String> {
    let command = match distro::detect() {
        Distro::Arch | Distro::CachyOS => "sudo pacman -S --needed mono",
        Distro::Fedora => "sudo dnf install mono-core",
        Distro::Debian => "sudo apt-get update; sudo apt-get install mono-complete",
        Distro::Gentoo => "sudo emerge --ask dev-lang/mono",
        Distro::Other if shell::find_in_path("zypper") => "sudo zypper install mono-complete",
        Distro::Other | Distro::SteamOs => return None,
    };
    Some(command.into())
}

pub fn prepare() -> Result<(), &'static str> {
    let dir = game_dir().ok_or("games_ds_no_game")?;
    let script = script()?;
    shell::run_in_terminal(&format!("bash {} {}", shell::quote(&script.to_string_lossy()), shell::quote(&dir.to_string_lossy())));
    if status().exe == Exe::Prepared { Ok(()) } else { Err("games_ds_not_prepared") }
}

pub fn undo() -> Result<(), &'static str> {
    let dir = game_dir().ok_or("games_ds_no_game")?;
    put_back(&dir).map_err(|_| "games_ds_undo_failed")
}

fn put_back(dir: &Path) -> io::Result<()> {
    let part = dir.join(PART);
    fs::copy(dir.join(ORIGINAL), &part)?;
    fs::rename(part, dir.join(EXE))
}

fn script() -> Result<PathBuf, &'static str> {
    let releases = appimage::github(RELEASES).map_err(|_| "games_proton_no_answer")?;
    let (url, sum) = find_script(&releases).ok_or("games_ds_no_script")?;
    let dir = PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(SCRIPT_DIR);
    let part = dir.join(format!("{SCRIPT}.part"));
    fs::create_dir_all(&dir).map_err(|_| "games_ds_download_failed")?;
    let start = Instant::now();
    if !download_until(&url, &part, &|_| {}, &|| start.elapsed() > TIMEOUT) {
        return Err("games_ds_download_failed");
    }
    if shell::run("sha256sum", &[&part.to_string_lossy()]).split_whitespace().next() != Some(sum.as_str()) {
        let _ = fs::remove_file(part);
        return Err("games_proton_bad_sum");
    }
    let script = dir.join(SCRIPT);
    fs::rename(part, &script).map_err(|_| "games_ds_download_failed")?;
    Ok(script)
}

fn find_script(releases: &Value) -> Option<(String, String)> {
    releases
    .as_array()?
    .iter()
    .filter(|release| release["draft"] != true && release["prerelease"] != true)
    .find_map(|release| {
        let asset = release["assets"].as_array()?.iter().find(|asset| asset["name"] == SCRIPT)?;
        Some((asset["browser_download_url"].as_str()?.into(), asset["digest"].as_str()?.strip_prefix("sha256:")?.into()))
    })
}

fn game_dir() -> Option<PathBuf> {
    steam::installed_apps().into_iter().find(|app| app.appid == APPID).map(|app| app.dir).filter(|dir| dir.join(EXE).is_file())
}

fn header(path: &Path) -> io::Result<Vec<u8>> {
    let mut header = Vec::new();
    File::open(path)?.take(HEADER).read_to_end(&mut header)?;
    Ok(header)
}

fn inspect(header: &[u8]) -> Exe {
    let has = |section: &[u8]| header.windows(section.len()).any(|part| part == section);
    let Some(flags) = flags(header) else { return Exe::Missing; };
    if has(EA_SECTION) {
        Exe::FromEa
    } else if flags & FOUR_GB != 0 && !has(STEAM_SECTION) {
        Exe::Prepared
    } else {
        Exe::Original { protected: has(STEAM_SECTION) }
    }
}

fn flags(header: &[u8]) -> Option<u16> {
    let start = u32::from_le_bytes(header.get(60..64)?.try_into().ok()?) as usize;
    let at = start.checked_add(22)?;
    Some(u16::from_le_bytes(header.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exe(flags: u16, section: &[u8]) -> Vec<u8> {
        let mut data = vec![0; 512];
        data[60..64].copy_from_slice(&128u32.to_le_bytes());
        data[150..152].copy_from_slice(&flags.to_le_bytes());
        data[300..300 + section.len()].copy_from_slice(section);
        data
    }

    #[test]
    fn reads_exe_state() {
        assert_eq!(inspect(&exe(0x103, b".bind")), Exe::Original { protected: true });
        assert_eq!(inspect(&exe(0x123, b".bind")), Exe::Original { protected: true });
        assert_eq!(inspect(&exe(0x103, b".text")), Exe::Original { protected: false });
        assert_eq!(inspect(&exe(0x123, b".text")), Exe::Prepared);
        assert_eq!(inspect(&exe(0x123, b".ooa")), Exe::FromEa);
        assert_eq!(inspect(b"short"), Exe::Missing);
        let mut broken = exe(0x123, b"");
        broken[60..64].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(inspect(&broken), Exe::Missing);
    }

    #[test]
    fn script_needs_a_checksum() {
        let release = |digest: &str| serde_json::json!([{"assets": []}, {"assets": [{"name": SCRIPT, "browser_download_url": "u", "digest": digest}]}]);
        assert_eq!(find_script(&release("sha256:ab")), Some(("u".into(), "ab".into())));
        assert_eq!(find_script(&release("")), None);
    }
}
