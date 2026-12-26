use crate::logic::games::prefix::Prefix;
use crate::logic::games::proton;
use crate::logic::system::shell;
use crate::logic::tools::status;
use std::fs;
use std::path::PathBuf;

const PROTONTRICKS: &str = "protontricks";
const PROTONTRICKS_FLATPAK: &str = "com.github.Matoking.protontricks";
const PACKAGE: &str = "vcrun2022";
const LIBRARY: &str = "windows/system32/msvcp140.dll";
const VERSION_START: [u8; 8] = [0xbd, 0x04, 0xef, 0xfe, 0, 0, 1, 0];
const NEEDED: (u16, u16) = (14, 40);

pub fn ready(appid: &str) -> bool {
    library(appid).and_then(|file| fs::read(file).ok()).and_then(|data| version(&data)).is_some_and(|version| version >= NEEDED)
}

pub fn has_protontricks() -> bool {
    shell::find_in_path(PROTONTRICKS) || status::flatpak_installed(PROTONTRICKS_FLATPAK)
}

pub fn install(appid: &str) -> Result<(), &'static str> {
    let prefix = Prefix::find(appid).ok_or("mods_runtime_failed")?;
    let version = proton::tricks_name(appid).map(|name| shell::quote(&format!("PROTON_VERSION={name}")));
    let program = if shell::find_in_path(PROTONTRICKS) {
        version.map(|version| format!("env {version} {PROTONTRICKS}")).unwrap_or(PROTONTRICKS.into())
    } else {
        let version = version.map(|version| format!("--env={version} ")).unwrap_or_default();
        format!("flatpak run {version}--filesystem={} {PROTONTRICKS_FLATPAK}", shell::quote(&prefix.drive_c().to_string_lossy()))
    };
    shell::run_in_terminal(&format!("{program} {appid} -q --force {PACKAGE}"));
    if ready(appid) { Ok(()) } else { Err("mods_runtime_failed") }
}

fn library(appid: &str) -> Option<PathBuf> {
    Some(Prefix::find(appid)?.drive_c().join(LIBRARY))
}

fn version(data: &[u8]) -> Option<(u16, u16)> {
    let at = data.windows(VERSION_START.len()).position(|part| part == VERSION_START)? + VERSION_START.len();
    let number = |at: usize| Some(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?));
    Some((number(at + 2)?, number(at)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_library_version() {
        let file = |minor: u16| [&[1, 2, 3][..], &VERSION_START, &minor.to_le_bytes(), &14u16.to_le_bytes(), &[0; 4]].concat();
        assert_eq!(version(&file(28)), Some((14, 28)));
        assert!(version(&file(28)) < Some(NEEDED));
        assert!(version(&file(44)) >= Some(NEEDED));
        assert_eq!(version(b"no library"), None);
        assert_eq!(version(&VERSION_START), None);
    }
}
