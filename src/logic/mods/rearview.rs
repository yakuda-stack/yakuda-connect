use crate::logic::config::settings;
use crate::logic::games::prefix::Prefix;
use crate::logic::mods::zip_mod::{self, CYBERPUNK};
use crate::logic::mods::list;
use std::fs;
use std::path::{Path, PathBuf};

pub const KEY: &str = "vr-rearview";
pub const ARCHIVE: &str = "archive/pc/mod/VR-RearView.archive";
pub const LOADER: &str = "winmm.dll";

const SCRIPTS: &str = "r6/scripts/VRRearView";
const LOADER_PATH: &str = "bin/x64/winmm.dll";
const RED4EXT: &str = "red4ext/RED4ext.dll";
const PLUGINS: &str = "red4ext/plugins";
const OWN_PLUGINS: [&str; 2] = ["archivexl", "mod_settings"];
const ASKED: &str = "rearview_asked";

pub struct Helper {
    pub repo: &'static str,
    pub asset: &'static str,
    marker: &'static str,
}

pub static HELPERS: [Helper; 4] = [
    Helper { repo: "WopsS/RED4ext", asset: "red4ext", marker: RED4EXT },
    Helper { repo: "jac3km4/redscript", asset: "windows", marker: "engine/tools/scc.exe" },
    Helper { repo: "psiberx/cp2077-archive-xl", asset: "archivexl", marker: "red4ext/plugins/ArchiveXL/ArchiveXL.dll" },
    Helper { repo: "jackhumbert/mod_settings", asset: "mod_settings", marker: "red4ext/plugins/mod_settings/mod_settings.dll" },
];

pub fn fits(appid: &str) -> bool {
    appid == CYBERPUNK && zip_mod::installed(appid)
}

pub fn should_ask(appid: &str) -> bool {
    fits(appid)
    && settings::get(ASKED).is_none()
    && Prefix::find(appid).is_some_and(|prefix| prefix.ready())
    && list::game_dir(appid).is_some_and(|game| !there(&game, ARCHIVE))
}

pub fn asked() {
    settings::set(ASKED, "true");
}

pub fn needed(game: &Path, ours: &[PathBuf]) -> Result<Vec<&'static Helper>, &'static str> {
    let needed: Vec<&Helper> = HELPERS.iter().filter(|helper| !there(game, helper.marker) || ours.contains(&zip_mod::real_path(game, helper.marker))).collect();
    let loader = zip_mod::real_path(game, LOADER_PATH);
    if needed.iter().any(|helper| helper.marker == RED4EXT) && loader.is_file() && !ours.contains(&loader) {
        return Err("addons_loader_taken");
    }
    Ok(needed)
}

pub fn complete(game: &Path, unpacked: &Path) -> bool {
    unpacked.join(ARCHIVE).is_file() && HELPERS.iter().all(|helper| unpacked.join(helper.marker).is_file() || there(game, helper.marker))
}

pub fn has_loader(game: &Path, unpacked: &Path) -> bool {
    unpacked.join(LOADER_PATH).is_file() || there(game, LOADER_PATH)
}

pub fn is_own(game: &Path, file: &Path) -> bool {
    file.starts_with(zip_mod::real_path(game, SCRIPTS)) || file.to_string_lossy().starts_with(&*zip_mod::real_path(game, ARCHIVE).to_string_lossy())
}

pub fn remove_old_scripts(game: &Path, current: &[PathBuf]) {
    let dir = zip_mod::real_path(game, SCRIPTS);
    for path in fs::read_dir(dir).into_iter().flatten().flatten().map(|entry| entry.path()) {
        if path.is_file() && !current.contains(&path) {
            let _ = fs::remove_file(path);
        }
    }
}

pub fn others_need_helpers(game: &Path) -> bool {
    let names = |dir: &str| -> Vec<String> { fs::read_dir(zip_mod::real_path(game, dir)).into_iter().flatten().flatten().map(|entry| entry.file_name().to_string_lossy().to_lowercase()).collect() };
    names(PLUGINS).iter().any(|name| !OWN_PLUGINS.contains(&name.as_str()))
    || names("r6/scripts").iter().any(|name| name != "vrrearview")
    || names("archive/pc/mod").iter().any(|name| name.ends_with(".xl") && !name.starts_with("vr-rearview"))
}

fn there(game: &Path, file: &str) -> bool {
    zip_mod::real_path(game, file).is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(game: &Path, file: &str) {
        let path = game.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "x").unwrap();
    }

    #[test]
    fn only_missing_helpers_are_loaded() {
        let game = std::env::temp_dir().join(format!("yc-rearview-{}", std::process::id()));
        let _ = fs::remove_dir_all(&game);
        fs::create_dir_all(&game).unwrap();
        assert_eq!(needed(&game, &[]).unwrap_or_default().len(), 4);

        put(&game, LOADER_PATH);
        assert_eq!(needed(&game, &[]).err(), Some("addons_loader_taken"));
        assert_eq!(needed(&game, &[game.join(LOADER_PATH)]).unwrap_or_default().len(), 4);

        put(&game, "red4ext/red4ext.dll");
        put(&game, "engine/tools/scc.exe");
        let repos: Vec<&str> = needed(&game, &[]).unwrap_or_default().iter().map(|helper| helper.repo).collect();
        assert_eq!(repos, ["psiberx/cp2077-archive-xl", "jackhumbert/mod_settings"]);
        assert_eq!(needed(&game, &[game.join("engine/tools/scc.exe")]).unwrap_or_default().len(), 3);

        put(&game, "red4ext/plugins/ArchiveXL/ArchiveXL.dll");
        put(&game, "r6/scripts/VRRearView/Old.reds");
        put(&game, "r6/scripts/VRRearView/New.reds");
        put(&game, "archive/pc/mod/VR-RearView.archive.xl");
        assert!(!others_need_helpers(&game));
        remove_old_scripts(&game, &[game.join("r6/scripts/VRRearView/New.reds")]);
        assert!(!game.join("r6/scripts/VRRearView/Old.reds").exists() && game.join("r6/scripts/VRRearView/New.reds").exists());
        assert!(is_own(&game, &game.join("archive/pc/mod/VR-RearView.archive.xl")) && !is_own(&game, &game.join("red4ext/red4ext.dll")));
        put(&game, "red4ext/plugins/TweakXL/TweakXL.dll");
        assert!(others_need_helpers(&game));
        fs::remove_dir_all(game).unwrap();
    }
}
