use crate::logic::games::{shortcuts, vdf};
use crate::logic::tools::steam;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const GLOBAL: [&str; 4] = ["InstallConfigStore", "Software", "Valve", "Steam"];
const USER: [&str; 4] = ["UserLocalConfigStore", "Software", "Valve", "Steam"];
const MAPPING: &str = "CompatToolMapping";
const OPTIONS: &str = "LaunchOptions";
const PRIORITY: &str = "250";

pub fn proton(appid: &str) -> Option<String> {
    let data = fs::read(files()?.0).ok()?;
    vdf::get(&data, &[&GLOBAL[..], &[MAPPING, appid, "name"]].concat()).filter(|id| !id.is_empty())
}

pub fn set_proton(appid: &str, id: Option<&str>) -> bool {
    let Some((path, _)) = files() else { return false; };
    let changed = change(&path, |data| {
        let Some(id) = id else {
            return Some(vdf::remove(data, &[&GLOBAL[..], &[MAPPING, appid]].concat()));
        };
        let mut data = data.to_vec();
        for (key, value) in [("priority", PRIORITY), ("config", ""), ("name", id)] {
            data = vdf::set(&data, &GLOBAL, &[MAPPING, appid, key], value)?;
        }
        Some(data)
    });
    changed && proton(appid).as_deref() == id
}

pub fn launch_options(appid: &str) -> Option<String> {
    if shortcuts::is_shortcut(appid) {
        return shortcuts::launch_options(appid);
    }
    let data = fs::read(files()?.1).ok()?;
    Some(vdf::get(&data, &[&USER[..], &["apps", appid, OPTIONS]].concat()).unwrap_or_default())
}

pub fn set_launch_options(appid: &str, options: &str) -> bool {
    if shortcuts::is_shortcut(appid) {
        return shortcuts::set_launch_options(appid, options) && launch_options(appid).as_deref() == Some(options);
    }
    let Some((_, path)) = files() else { return false; };
    change(&path, |data| vdf::set(data, &USER, &["apps", appid, OPTIONS], options))
    && launch_options(appid).as_deref() == Some(options)
}

pub fn root() -> Option<PathBuf> {
    files().and_then(|(global, _)| Some(global.parent()?.parent()?.to_path_buf()))
}

pub fn user_dir() -> Option<PathBuf> {
    files().and_then(|(_, user)| Some(user.parent()?.to_path_buf()))
}

fn files() -> Option<(PathBuf, PathBuf)> {
    steam::roots()
    .into_iter()
    .filter_map(|root| {
        let root = fs::canonicalize(root).ok()?;
        let user = newest(&root.join("userdata"))?;
        let global = root.join("config/config.vdf");
        global.is_file().then_some((user.1, global, user.0))
    })
    .max_by_key(|(changed, _, _)| *changed)
    .map(|(_, global, user)| (global, user))
}

fn newest(userdata: &Path) -> Option<(PathBuf, std::time::SystemTime)> {
    fs::read_dir(userdata)
    .ok()?
    .flatten()
    .filter(|user| user.file_name() != "0")
    .filter_map(|user| {
        let path = user.path().join("config/localconfig.vdf");
        let changed = fs::metadata(&path).ok()?.modified().ok()?;
        Some((path, changed))
    })
    .max_by_key(|(_, changed)| *changed)
}

fn change(path: &Path, edit: impl Fn(&[u8]) -> Option<Vec<u8>>) -> bool {
    let Ok(old) = fs::read(path) else { return false; };
    let Some(new) = edit(&old) else { return false; };
    new == old || replace(path, &new).is_ok()
}

pub fn replace(path: &Path, data: &[u8]) -> io::Result<()> {
    let part = path.with_extension("vdf.yakuda.part");
    if path.exists() {
        fs::copy(path, path.with_extension("vdf.yakuda.bak"))?;
        fs::copy(path, &part)?;
    }
    fs::write(&part, data)?;
    fs::File::open(&part)?.sync_all()?;
    fs::rename(part, path)
}
