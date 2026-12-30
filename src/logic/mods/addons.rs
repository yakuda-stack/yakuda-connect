use crate::logic::games::prefix::Prefix;
use crate::logic::games::registry;
use crate::logic::mods::game_files::{self, GameFiles};
use crate::logic::mods::zip_mod::{self, CYBERPUNK, Release};
use crate::logic::mods::{jedi, list, rearview};
use crate::logic::tools::appimage;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use zip::ZipArchive;

pub const CAS: &str = "openxr-cas";
pub const TOOLKIT: &str = "vrperfkit";
pub const OPTISCALER: &str = "optiscaler";

const STORE: &str = ".config/yakuda-connect-rust/addons";
const CACHE: &str = ".cache/yakuda-connect-rust/addons";
const RECORD: &str = "record.json";
const ORIGINALS: &str = "originals";
const PART: &str = "yakuda.part";
const LAYER_DIR: &str = "yakuda-connect/OpenXR-CAS";
const LAYER_DLL: &str = "XR_APILAYER_OPENXR_SHARPENER.dll";
const LAYER_JSON: &str = "openxr-api-layer.json";
const LAYER_SHADERS: &str = "shaders/";
const LAYER_KEY: &str = "Software\\\\Khronos\\\\OpenXR\\\\1\\\\ApiLayers\\\\Implicit";
const LAYER_VALUE: &str = "C:\\\\yakuda-connect\\\\OpenXR-CAS\\\\openxr-api-layer.json";
const OVERRIDES: &str = "Software\\\\Wine\\\\DllOverrides";
const NATIVE: &str = "\"native,builtin\"";
const OPTISCALER_DLL: &str = "OptiScaler.dll";
const OPTISCALER_NAMES: [&str; 3] = ["winmm.dll", "version.dll", "wininet.dll"];
const TOOLKIT_DLL: &str = "dxgi.dll";
const TOOLKIT_CONFIG: &str = "vrperfkit.yml";
const NOT_NEEDED: [&str; 6] = ["bat", "sh", "txt", "md", "reg", "pdf"];
const CONFIGS: [&str; 3] = ["ini", "yml", "cfg"];

pub struct Addon {
    pub key: &'static str,
    pub name: &'static str,
    pub author: &'static str,
    pub site: &'static str,
    repo: &'static str,
    asset: &'static str,
    ending: &'static str,
}

pub static ADDONS: [Addon; 4] = [
    Addon { key: rearview::KEY, name: "VR-RearView", author: "yakuda-stack", site: "https://github.com/yakuda-stack/VR-RearView", repo: "yakuda-stack/VR-RearView", asset: "vr-rearview", ending: ".zip" },
    Addon { key: CAS, name: "OpenXR CAS", author: "elliotttate", site: "https://github.com/elliotttate/OpenXR-CAS", repo: "elliotttate/OpenXR-CAS", asset: "win64", ending: ".zip" },
    Addon { key: TOOLKIT, name: "VR Performance Toolkit", author: "fholger", site: "https://github.com/fholger/vrperfkit", repo: "fholger/vrperfkit", asset: "vrperfkit", ending: ".zip" },
    Addon { key: OPTISCALER, name: "OptiScaler", author: "OptiScaler-Team", site: "https://github.com/optiscaler/OptiScaler", repo: "optiscaler/OptiScaler", asset: "optiscaler", ending: ".7z" },
];

#[derive(Serialize, Deserialize, Default)]
struct Record {
    version: String,
    base: PathBuf,
    files: Vec<Placed>,
    dll: String,
}

#[derive(Serialize, Deserialize, Clone)]
struct Placed {
    path: PathBuf,
    size: u64,
    original: Option<String>,
}

pub struct Offer {
    pub addon: &'static Addon,
    pub installed: bool,
    pub version: String,
}

#[derive(Default)]
pub struct Offers {
    pub list: Vec<Offer>,
    pub anti_cheat: bool,
}

pub fn offers(appid: &str) -> Offers {
    let files = game_files::inspect(appid);
    let fitting = |addon: &Addon| files.as_ref().is_some_and(|files| fits(appid, addon.key, files));
    let anti_cheat = files.as_ref().is_some_and(|files| files.anti_cheat);
    let list: Vec<Offer> = ADDONS
    .iter()
    .filter_map(|addon| {
        let record = load(appid, addon.key);
        let wanted = record.is_some() || (fitting(addon) && !anti_cheat);
        wanted.then(|| Offer { addon, installed: installed(appid, addon.key), version: record.map(|record| record.version).unwrap_or_default() })
    })
    .collect();
    Offers { anti_cheat: anti_cheat && ADDONS.iter().any(fitting), list }
}

pub fn has_upscaler(appid: &str) -> bool {
    game_files::inspect(appid).is_some_and(|files| !files.anti_cheat && fits(appid, OPTISCALER, &files))
}

fn fits(appid: &str, key: &str, files: &GameFiles) -> bool {
    if key == rearview::KEY {
        return rearview::fits(appid);
    }
    if jedi::is(appid) {
        return false;
    }
    let flat = list::is_flat(appid);
    match key {
        CAS => !flat && files.x64 && files.openxr && !files.d3d12,
        TOOLKIT => !flat && files.openvr && !files.d3d12,
        _ => files.x64 && files.upscaler,
    }
}

pub fn installed(appid: &str, key: &str) -> bool {
    let Some(record) = load(appid, key) else { return false; };
    let Some(prefix) = Prefix::find(appid) else { return false; };
    let there = record.files.first().is_some_and(|file| file.path.is_file());
    let read = |path: PathBuf| fs::read(path).unwrap_or_default();
    there && if key == CAS {
        registry::value(&read(prefix.machine_registry()), LAYER_KEY, LAYER_VALUE).is_some()
    } else {
        record.dll.is_empty() || registry::value(&read(prefix.registry()), OVERRIDES, stem(&record.dll)).is_some()
    }
}

pub fn used() -> Vec<(String, &'static str, String)> {
    let games = fs::read_dir(home().join(STORE)).into_iter().flatten().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned());
    games
    .flat_map(|appid| ADDONS.iter().map(move |addon| (appid.clone(), addon.key)))
    .filter(|(appid, key)| installed(appid, key))
    .filter_map(|(appid, key)| load(&appid, key).map(|record| (appid, key, record.version)))
    .collect()
}

pub fn latest(key: &str) -> Result<String, &'static str> {
    let addon = ADDONS.iter().find(|addon| addon.key == key).ok_or("addons_failed")?;
    newest(addon.repo, addon.asset, addon.ending).map(|release| release.version)
}

pub fn known(appid: &str, key: &str) -> bool {
    load(appid, key).is_some()
}

pub fn folder(appid: &str, key: &str) -> Option<PathBuf> {
    if key == CAS {
        let config = Prefix::find(appid)?.user().join("AppData/Local/XR_APILAYER_OPENXR_SHARPENER");
        if config.is_dir() {
            return Some(config);
        }
    }
    load(appid, key).map(|record| record.base).filter(|dir| dir.is_dir())
}

pub fn install(appid: &str, key: &str, report: &dyn Fn(u64)) -> Result<(), &'static str> {
    let addon = ADDONS.iter().find(|addon| addon.key == key).ok_or("addons_failed")?;
    let files = game_files::inspect(appid).filter(|files| !files.anti_cheat && fits(appid, key, files)).ok_or("addons_not_fitting")?;
    let prefix = Prefix::find(appid).filter(Prefix::ready).ok_or("addons_start_first")?;
    let old = load(appid, key).unwrap_or_default();
    let mut releases = vec![newest(addon.repo, addon.asset, addon.ending)?];
    if key == rearview::KEY {
        let game = list::game_dir(appid).ok_or("addons_not_fitting")?;
        let ours: Vec<PathBuf> = old.files.iter().map(|file| file.path.clone()).collect();
        for helper in rearview::needed(&game, &ours)? {
            releases.push(newest(helper.repo, helper.asset, addon.ending)?);
        }
    }

    let work = home().join(CACHE).join(format!("{appid}-{key}"));
    let _ = fs::remove_dir_all(&work);
    let unpacked = work.join("files");
    fs::create_dir_all(&unpacked).map_err(|_| "mods_zip_download_failed")?;
    let archive = work.join("archive");
    zip_mod::start();
    let count = releases.len() as u64;
    let result = releases
    .iter()
    .zip(0u64..)
    .try_for_each(|(release, index)| {
        zip_mod::load(release, &archive, &|percent| report((index * 100 + percent) / count))?;
        unpack(&archive, addon.ending, &unpacked)
    })
    .and_then(|()| {
        let (base, dll, plan) = plan(appid, key, &files, &prefix, &unpacked, &old)?;
        put(appid, key, Record { version: releases[0].version.clone(), base: base.clone(), dll, files: Vec::new() }, &old, &plan)?;
        if key == rearview::KEY {
            rearview::remove_old_scripts(&base, &plan.iter().map(|(_, to)| to.clone()).collect::<Vec<_>>());
        }
        switch(key, &prefix, &load(appid, key).unwrap_or_default().dll, true).map_err(|_| "addons_registry_failed")
    });
    let _ = fs::remove_dir_all(work);
    result
}

fn newest(repo: &str, asset: &str, ending: &str) -> Result<Release, &'static str> {
    let releases = appimage::github(&format!("https://api.github.com/repos/{repo}/releases?per_page=30")).map_err(|_| "games_proton_no_answer")?;
    zip_mod::pick_by(&releases, &|name| {
        let name = name.to_lowercase();
        name.contains(asset) && name.ends_with(ending) && !["pdb", "symbol", "debug", "source"].iter().any(|word| name.contains(word))
    })
    .ok_or("mods_zip_no_release")
}

pub fn remove(appid: &str, key: &str) -> Result<bool, &'static str> {
    let mut record = load(appid, key).ok_or("addons_failed")?;
    if key == rearview::KEY && rearview::others_need_helpers(&record.base) {
        let base = record.base.clone();
        record.files.retain(|file| rearview::is_own(&base, &file.path));
        record.dll = String::new();
    }
    if let Some(prefix) = Prefix::find(appid).filter(Prefix::ready) {
        switch(key, &prefix, &record.dll, false).map_err(|_| "addons_registry_failed")?;
    }
    let store = store(appid, key);
    let clean = take_back(&record, &store).map_err(|_| "addons_remove_failed")?;
    fs::remove_dir_all(&store).map_err(|_| "addons_remove_failed")?;
    let _ = store.parent().map(fs::remove_dir);
    Ok(clean)
}

type Plan = Vec<(PathBuf, PathBuf)>;

fn plan(appid: &str, key: &str, files: &GameFiles, prefix: &Prefix, unpacked: &Path, old: &Record) -> Result<(PathBuf, String, Plan), &'static str> {
    let all = walk(unpacked);
    let relative = |path: &Path| path.strip_prefix(unpacked).map(Path::to_path_buf).unwrap_or_default();
    let find = |name: &str| all.iter().find(|path| file_name(path).eq_ignore_ascii_case(name)).cloned().ok_or("mods_zip_wrong_package");
    match key {
        rearview::KEY => {
            let game = list::game_dir(appid).ok_or("addons_not_fitting")?;
            if !rearview::complete(&game, unpacked) {
                return Err("mods_zip_wrong_package");
            }
            let mut plan: Plan = all.iter().map(|path| (path.clone(), zip_mod::real_path(&game, &relative(path).to_string_lossy()))).collect();
            plan.sort_by_key(|(from, _)| *from != unpacked.join(rearview::ARCHIVE));
            let registry = fs::read(prefix.registry()).unwrap_or_default();
            let set = !old.dll.is_empty() || registry::value(&registry, OVERRIDES, stem(rearview::LOADER)).is_none();
            let dll = if set && rearview::has_loader(&game, unpacked) { rearview::LOADER.into() } else { String::new() };
            Ok((game, dll, plan))
        }
        CAS => {
            let base = prefix.drive_c().join(LAYER_DIR);
            let mut plan = vec![(find(LAYER_DLL)?, base.join(LAYER_DLL)), (find(LAYER_JSON)?, base.join(LAYER_JSON))];
            let shaders: Plan = all
            .iter()
            .filter_map(|path| {
                let text = relative(path).to_string_lossy().into_owned();
                let at = text.find(LAYER_SHADERS)?;
                Some((path.clone(), base.join(&text[at..])))
            })
            .collect();
            if shaders.is_empty() {
                return Err("mods_zip_wrong_package");
            }
            plan.extend(shaders);
            Ok((base, String::new(), plan))
        }
        TOOLKIT => {
            let wanted = if files.x64 { TOOLKIT_DLL.to_string() } else { format!("x86/{TOOLKIT_DLL}") };
            let dll = all
            .iter()
            .find(|path| {
                let text = relative(path).to_string_lossy().to_lowercase();
                if files.x64 { text.ends_with(&wanted) && !text.contains("x86/") } else { text.ends_with(&wanted) }
            })
            .cloned()
            .ok_or("mods_zip_wrong_package")?;
            if old.dll.is_empty() && !game_files::is_free(&files.dir, TOOLKIT_DLL) {
                return Err("addons_dll_taken");
            }
            let to = |name: &str| zip_mod::real_path(&files.dir, name);
            Ok((files.dir.clone(), TOOLKIT_DLL.into(), vec![(dll, to(TOOLKIT_DLL)), (find(TOOLKIT_CONFIG)?, to(TOOLKIT_CONFIG))]))
        }
        _ => {
            let dll = find(OPTISCALER_DLL)?;
            let root = dll.parent().unwrap_or(unpacked).to_path_buf();
            let name = if old.dll.is_empty() { OPTISCALER_NAMES.into_iter().find(|name| game_files::is_free(&files.dir, name)).ok_or("addons_dll_taken")? } else { &old.dll };
            let mut plan = vec![(dll.clone(), zip_mod::real_path(&files.dir, name))];
            for path in all.iter().filter(|path| **path != dll) {
                let Ok(inner) = path.strip_prefix(&root) else { continue; };
                let ending = path.extension().map(|ending| ending.to_string_lossy().to_lowercase()).unwrap_or_default();
                let blocked = appid == CYBERPUNK && inner.as_os_str().eq_ignore_ascii_case(TOOLKIT_DLL);
                if !NOT_NEEDED.contains(&ending.as_str()) && !file_name(path).starts_with('!') && !blocked {
                    plan.push((path.clone(), zip_mod::real_path(&files.dir, &inner.to_string_lossy())));
                }
            }
            Ok((files.dir.clone(), name.into(), plan))
        }
    }
}

fn put(appid: &str, key: &str, mut record: Record, old: &Record, plan: &Plan) -> Result<(), &'static str> {
    let store = store(appid, key);
    let originals = store.join(ORIGINALS);
    let failed = |_: io::Error| "mods_zip_unpack_failed";
    fs::create_dir_all(&originals).map_err(failed)?;
    let mut copies = Vec::new();
    for (index, (from, to)) in plan.iter().enumerate() {
        let known = old.files.iter().find(|file| file.path == *to);
        let there = to.is_file();
        if there && known.is_none() && is_config(to) {
            continue;
        }
        let original = match known {
            Some(file) => file.original.clone(),
            None if there && !(key == rearview::KEY && rearview::is_own(&record.base, to)) => {
                let name = format!("{index}-{}", file_name(to));
                fs::copy(to, originals.join(&name)).map_err(failed)?;
                Some(name)
            }
            _ => None,
        };
        let keep = there && is_config(to);
        let size = fs::metadata(if keep { to } else { from }).map_err(failed)?.len();
        record.files.push(Placed { path: to.clone(), size, original });
        if !keep {
            copies.push((from, to));
        }
    }
    let gone = old.files.iter().filter(|file| !record.files.iter().any(|new| new.path == file.path)).cloned().collect();
    save(&store, &record).map_err(failed)?;
    let copied = copies.iter().try_for_each(|(from, to)| place(from, to));
    if copied.is_err() {
        if old.files.is_empty() && take_back(&record, &store).is_ok() {
            let _ = fs::remove_dir_all(&store);
        }
        return Err("mods_zip_unpack_failed");
    }
    let _ = take_back(&Record { files: gone, base: old.base.clone(), ..Record::default() }, &store);
    Ok(())
}

fn place(from: &Path, to: &Path) -> io::Result<()> {
    if let Some(dir) = to.parent() {
        fs::create_dir_all(dir)?;
    }
    let part = PathBuf::from(format!("{}.{PART}", to.display()));
    fs::copy(from, &part)?;
    fs::rename(part, to)
}

fn take_back(record: &Record, store: &Path) -> io::Result<bool> {
    let mut clean = true;
    for file in &record.files {
        let size = fs::metadata(&file.path).ok().map(|meta| meta.len());
        let ours = size.is_none_or(|size| size == file.size || (is_config(&file.path) && file.original.is_none()));
        if !ours {
            clean = false;
            continue;
        }
        match &file.original {
            Some(name) => place(&store.join(ORIGINALS).join(name), &file.path)?,
            None if size.is_some() => fs::remove_file(&file.path)?,
            None => {}
        }
        let mut dir = file.path.parent();
        while let Some(parent) = dir.filter(|parent| parent.starts_with(&record.base) && *parent != record.base) {
            if fs::remove_dir(parent).is_err() {
                break;
            }
            dir = parent.parent();
        }
    }
    if record.base.ends_with(LAYER_DIR) {
        let _ = fs::remove_dir(&record.base);
        let _ = record.base.parent().map(fs::remove_dir);
    }
    Ok(clean)
}

fn switch(key: &str, prefix: &Prefix, dll: &str, on: bool) -> io::Result<()> {
    if key != CAS && dll.is_empty() {
        return Ok(());
    }
    let (path, section, name, value) = if key == CAS {
        (prefix.machine_registry(), LAYER_KEY, LAYER_VALUE, "dword:00000000")
    } else {
        (prefix.registry(), OVERRIDES, stem(dll), NATIVE)
    };
    let changed = registry::set_value(&fs::read(&path)?, section, name, on.then_some(value));
    let part = path.with_extension("reg.yakuda.part");
    fs::write(&part, changed)?;
    fs::rename(part, path)
}

fn unpack(archive: &Path, ending: &str, target: &Path) -> Result<(), &'static str> {
    if ending == ".zip" { unzip(archive, target) } else { un7z(archive, target) }.map_err(|_| "mods_zip_unpack_failed")
}

fn unzip(archive: &Path, target: &Path) -> io::Result<()> {
    let mut archive = ZipArchive::new(File::open(archive)?).map_err(io::Error::other)?;
    for index in 0..archive.len() {
        let name = zip_mod::name(&mut archive, index);
        if zip_mod::is_safe(&name) {
            write(&mut archive.by_index(index).map_err(io::Error::other)?, &target.join(name))?;
        }
    }
    Ok(())
}

fn un7z(archive: &Path, target: &Path) -> io::Result<()> {
    let mut reader = sevenz_rust2::ArchiveReader::open(archive, sevenz_rust2::Password::empty()).map_err(io::Error::other)?;
    reader
    .for_each_entries(|entry, data| {
        let name = entry.name().replace('\\', "/");
        if !entry.is_directory() && zip_mod::is_safe(&name) {
            write(data, &target.join(name))?;
        } else {
            io::copy(data, &mut io::sink())?;
        }
        Ok(true)
    })
    .map_err(io::Error::other)
}

fn write(from: &mut (impl io::Read + ?Sized), to: &Path) -> io::Result<()> {
    if let Some(dir) = to.parent() {
        fs::create_dir_all(dir)?;
    }
    io::copy(from, &mut File::create(to)?).map(|_| ())
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut open = vec![dir.to_path_buf()];
    while let Some(dir) = open.pop() {
        for path in fs::read_dir(dir).into_iter().flatten().flatten().map(|entry| entry.path()) {
            if path.is_dir() {
                open.push(path);
            } else {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

fn is_config(path: &Path) -> bool {
    path.extension().is_some_and(|ending| CONFIGS.iter().any(|config| ending.eq_ignore_ascii_case(config)))
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

fn stem(dll: &str) -> &str {
    dll.strip_suffix(".dll").unwrap_or(dll)
}

fn load(appid: &str, key: &str) -> Option<Record> {
    serde_json::from_str(&fs::read_to_string(store(appid, key).join(RECORD)).ok()?).ok()
}

fn save(store: &Path, record: &Record) -> io::Result<()> {
    fs::write(store.join(RECORD), serde_json::to_string_pretty(record)?)
}

fn store(appid: &str, key: &str) -> PathBuf {
    home().join(STORE).join(appid).join(key)
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn originals_come_back() {
        let root = std::env::temp_dir().join(format!("yc-addons-{}", std::process::id()));
        let (game, store, new) = (root.join("game"), root.join("store"), root.join("new"));
        for dir in [&game, &store.join(ORIGINALS), &new] {
            fs::create_dir_all(dir).unwrap();
        }
        fs::write(game.join("libxess.dll"), "alt").unwrap();
        fs::write(game.join("spiel.dll"), "bleibt").unwrap();
        fs::copy(game.join("libxess.dll"), store.join(ORIGINALS).join("0-libxess.dll")).unwrap();
        for (name, text) in [("libxess.dll", "neu!"), ("sub/a.dll", "a"), ("OptiScaler.ini", "x=1"), ("fremd.dll", "von uns")] {
            fs::create_dir_all(new.join(name).parent().unwrap()).unwrap();
            fs::write(new.join(name), text).unwrap();
            place(&new.join(name), &game.join(name)).unwrap();
        }
        let placed = |name: &str, size, original: Option<&str>| Placed { path: game.join(name), size, original: original.map(String::from) };
        fs::write(game.join("OptiScaler.ini"), "x=2 geändert").unwrap();
        fs::write(game.join("fremd.dll"), "vom Update").unwrap();
        let record = Record {
            base: game.clone(),
            files: vec![placed("libxess.dll", 4, Some("0-libxess.dll")), placed("sub/a.dll", 1, None), placed("OptiScaler.ini", 3, None), placed("fremd.dll", 7, None)],
            ..Record::default()
        };
        assert!(!take_back(&record, &store).unwrap());
        assert_eq!(fs::read_to_string(game.join("libxess.dll")).unwrap(), "alt");
        assert_eq!(fs::read_to_string(game.join("fremd.dll")).unwrap(), "vom Update");
        assert!(game.join("spiel.dll").is_file() && !game.join("sub").exists() && !game.join("OptiScaler.ini").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn only_fitting_addons() {
        let files = |openxr, openvr, upscaler, d3d12| GameFiles { x64: true, openxr, openvr, upscaler, d3d12, ..GameFiles::default() };
        assert!(fits("1", CAS, &files(true, false, false, false)));
        assert!(!fits("1", CAS, &files(true, false, false, true)));
        assert!(fits("1", TOOLKIT, &files(false, true, false, false)));
        assert!(!fits(zip_mod::PORTAL_2, TOOLKIT, &files(false, true, false, false)));
        assert!(fits(CYBERPUNK, OPTISCALER, &files(false, false, true, true)));
        assert!(!fits(jedi::ACADEMY, OPTISCALER, &files(false, false, true, false)));
    }
}
