use crate::logic::config::settings;
use crate::logic::config::wivrn_config::{self, CompatMode};
use crate::logic::install::{wivrn_flatpak_installed, wivrn_flatpak_only};
use crate::logic::performance::openxr::{self, Plan};
use crate::logic::performance::root::{self, Failure};
use crate::logic::system::i18n;
use crate::logic::system::shell::find_in_path;
use crate::logic::system::vr_backup::elf_class;
use crate::logic::tools::steam;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

const CHOICE_KEY: &str = "openxr_runtime_choice";
const COMPAT_KEY: &str = "openvr_compat_before_steamvr";
const COMPAT_DEFAULT: &str = "default";
const STEAMVR: &str = "steamvr";
const STEAMVR_MANIFEST: &str = "common/SteamVR/steamxr_linux64.json";
const STEAMVR_LIB: &str = "bin/linux64/steamxr_linux64.so";
const STEP: &str = "runtime";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Runtime {
    Wivrn,
    SteamVr,
    Other,
    None,
}

pub fn active() -> Runtime {
    if openxr::is_managed() {
        return Runtime::Wivrn;
    }
    openxr::active_text().map_or(Runtime::None, |text| read(&text))
}

pub fn locked() -> bool {
    openxr::is_session_active()
}

pub fn steamvr_installed() -> bool {
    steamvr_lib(&steam::steamapps_dirs()).is_some()
}

pub fn left_behind() -> bool {
    active() == Runtime::Wivrn && !find_in_path("wivrn-server") && !wivrn_flatpak_installed()
}

pub fn steamvr_chosen() -> bool {
    settings::get(CHOICE_KEY).as_deref() == Some(STEAMVR) && active() == Runtime::SteamVr
}

pub fn set_steamvr() -> Result<(), Failure> {
    let lib = steamvr_lib(&steam::steamapps_dirs()).ok_or_else(|| Failure::Message(i18n::tr("runtime_no_steamvr")))?;
    let data = json!({ "file_format_version": "1.0.0", "runtime": { "name": "SteamVR", "library_path": lib.display().to_string() } });
    write(openxr::plan_with(serde_json::to_string_pretty(&data).unwrap_or_default()))?;
    settings::set(CHOICE_KEY, STEAMVR);
    let mode = wivrn_config::compat_mode();
    if let Some(saved) = remember(&mode) {
        settings::set(COMPAT_KEY, &saved);
        wivrn_config::set_compat_mode(&CompatMode::Disabled).map_err(Failure::Message)?;
    }
    Ok(())
}

pub fn set_wivrn() -> Result<(), Failure> {
    if wivrn_flatpak_only() {
        openxr::put_away().map_err(Failure::Message)?;
    } else {
        write(openxr::plan())?;
    }
    forget_steamvr().map_err(Failure::Message)
}

pub fn forget_steamvr() -> Result<(), String> {
    settings::set(CHOICE_KEY, "");
    let saved = settings::get(COMPAT_KEY).unwrap_or_default();
    if let (CompatMode::Disabled, Some(mode)) = (wivrn_config::compat_mode(), recall(&saved)) {
        wivrn_config::set_compat_mode(&mode)?;
    }
    settings::set(COMPAT_KEY, "");
    Ok(())
}

fn write(plan: Result<Plan, String>) -> Result<(), Failure> {
    let plan = plan.map_err(Failure::Message)?;
    match plan.root_script() {
        Some(script) => root::run(&[(STEP, script)]).pop().map_or(Ok(()), |outcome| outcome.result),
        None => plan.write().map_err(Failure::Message),
    }
}

fn read(text: &str) -> Runtime {
    let text = text.to_lowercase();
    if text.contains("wivrn") {
        Runtime::Wivrn
    } else if text.contains("steamvr") || text.contains("steamxr") {
        Runtime::SteamVr
    } else {
        Runtime::Other
    }
}

fn remember(mode: &CompatMode) -> Option<String> {
    match mode {
        CompatMode::Default => Some(COMPAT_DEFAULT.to_string()),
        CompatMode::Path(path) => Some(path.clone()),
        CompatMode::Disabled => None,
    }
}

fn recall(saved: &str) -> Option<CompatMode> {
    match saved {
        "" => None,
        COMPAT_DEFAULT => Some(CompatMode::Default),
        path => Some(CompatMode::Path(path.to_string())),
    }
}

fn steamvr_lib(steamapps: &[PathBuf]) -> Option<PathBuf> {
    steamapps.iter().map(|dir| dir.join(STEAMVR_MANIFEST)).find_map(|manifest| {
        let folder = manifest.parent()?;
        let text = fs::read_to_string(&manifest).ok()?;
        let named = serde_json::from_str::<Value>(&text).ok().and_then(|data| Some(data.pointer("/runtime/library_path")?.as_str()?.to_string()));
        let named = named.map(|lib| folder.join(lib.trim_start_matches("./")));
        named.into_iter().chain([folder.join(STEAMVR_LIB)]).find(|lib: &PathBuf| is_lib(lib))
    })
}

fn is_lib(path: &Path) -> bool {
    elf_class(path) == Some(64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_library_and_never_the_manifest() {
        let dir = std::env::temp_dir().join(format!("yc-steamvr-{}", std::process::id()));
        let steamvr = dir.join("common/SteamVR");
        fs::create_dir_all(steamvr.join("bin/linux64")).unwrap();
        assert!(steamvr_lib(std::slice::from_ref(&dir)).is_none());
        fs::write(steamvr.join("steamxr_linux64.json"), "{\"runtime\": {\"library_path\": \"./bin/linux64/steamxr_linux64.so\"}}").unwrap();
        assert!(steamvr_lib(std::slice::from_ref(&dir)).is_none());
        fs::write(steamvr.join(STEAMVR_LIB), b"\x7fELF\x02").unwrap();
        assert_eq!(steamvr_lib(std::slice::from_ref(&dir)), Some(steamvr.join(STEAMVR_LIB)));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn the_openvr_setting_comes_back_unchanged() {
        assert!(matches!(recall(&remember(&CompatMode::Default).unwrap()), Some(CompatMode::Default)));
        assert!(matches!(recall(&remember(&CompatMode::Path("/opt/xrizer".into())).unwrap()), Some(CompatMode::Path(path)) if path == "/opt/xrizer"));
        assert!(remember(&CompatMode::Disabled).is_none());
        assert!(recall("").is_none());
    }

    #[test]
    fn reads_the_active_runtime() {
        assert_eq!(read("{\"library_path\": \"/usr/lib/wivrn/libopenxr_wivrn.so\"}"), Runtime::Wivrn);
        assert_eq!(read("{\"library_path\": \"/x/SteamVR/bin/linux64/steamxr_linux64.so\"}"), Runtime::SteamVr);
        assert_eq!(read("{\"name\": \"Monado\"}"), Runtime::Other);
    }
}
