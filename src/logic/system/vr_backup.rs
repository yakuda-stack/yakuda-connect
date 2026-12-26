use crate::logic::config::{settings, wivrn_config};
use crate::logic::system::{download, i18n, net, shell};
use serde_json::{Map, Value, json};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

const BACKUP_DIR: &str = ".config/yakuda-connect-rust/backup";
const PREVIOUS_DIR: &str = ".config/yakuda-connect-rust/backup-previous";
const PART_DIR: &str = ".config/yakuda-connect-rust/backup.part";
const META_FILE: &str = "backup_meta.json";
const CREATED_KEY: &str = "vr_backup_created";
const OS_RELEASE: &str = "/etc/os-release";
const STEAM_FLATPAK_BASE: &str = ".var/app/com.valvesoftware.Steam";
const USER_DIRS: [&str; 2] = [".config/openvr", ".config/openxr"];
const SYSTEM_OPENXR: &str = "/usr/share/openxr";
const SYSTEM_OPENXR_1: &str = "/usr/share/openxr/1";
const OPT_DIRS: [&str; 2] = ["/opt/xrizer", "/opt/opencomposite"];
const MANIFEST_CANDIDATES: [&str; 3] = [
    "/usr/share/openxr/1/openxr_wivrn.json",
    ".local/share/openxr/1/openxr_wivrn.json",
    "/usr/local/share/openxr/1/openxr_wivrn.json",
];
const LIB_DIRS: [&str; 8] = [
    "/usr/lib64/wivrn",
    "/usr/lib/wivrn",
    "/usr/lib/x86_64-linux-gnu/wivrn",
    "/usr/lib64",
    "/usr/lib",
    "/usr/lib/x86_64-linux-gnu",
    "/usr/local/lib64/wivrn",
    "/usr/local/lib/wivrn",
];
pub const OPENXR_LIB: &str = "libopenxr_wivrn.so";
pub const MONADO_LIB: &str = "libmonado_wivrn.so";
const MARKS_32: [&str; 3] = [".i686.", ".i386.", ".x86."];
pub const GITHUB_REPO: &str = "https://github.com/yakuda-stack/openXR-VR-linux-backup";
const GITHUB_TARBALL: &str = "https://codeload.github.com/yakuda-stack/openXR-VR-linux-backup/tar.gz/refs/heads/main";
const SYNC_DIRS: [&str; 3] = ["config", "usr", "opt"];

pub fn has_backup() -> bool {
    backup_dir().read_dir().is_ok_and(|mut entries| entries.next().is_some())
}

pub fn last_backup() -> String {
    with_origin(&backup_dir(), shown(&settings::get(CREATED_KEY).unwrap_or_default()))
}

pub fn previous_backup() -> String {
    let previous = home().join(PREVIOUS_DIR);
    let stamp = read_meta(&previous).and_then(|meta| Some(meta.get("created")?.as_str()?.to_string())).unwrap_or_default();
    with_origin(&previous, shown(&stamp))
}

fn with_origin(root: &Path, date: String) -> String {
    let from_github = read_meta(root).is_some_and(|meta| meta.get("origin").and_then(Value::as_str) == Some("github"));
    if from_github && !date.is_empty() { format!("{date} (GitHub)") } else { date }
}

fn read_meta(root: &Path) -> Option<Map<String, Value>> {
    serde_json::from_str(&fs::read_to_string(root.join(META_FILE)).ok()?).ok()
}

fn shown(stamp: &str) -> String {
    let stamp = stamp.to_string();
    let Some((date, time)) = stamp.split_once('T') else {
        return stamp;
    };
    let parts: Vec<&str> = date.split('-').collect();
    match parts.as_slice() {
        [year, month, day] => format!("{day}.{month}.{year}, {}", time.get(..5).unwrap_or(time)),
        _ => stamp,
    }
}

pub fn auto_on_start() -> bool {
    if settings::get(CREATED_KEY).is_some_and(|stamp| !stamp.is_empty()) {
        return false;
    }
    if has_backup() {
        mark_created();
        return false;
    }
    let home = home();
    let mut candidates: Vec<PathBuf> = USER_DIRS.iter().map(|dir| home.join(dir)).collect();
    candidates.extend(USER_DIRS.iter().map(|dir| home.join(STEAM_FLATPAK_BASE).join(dir)));
    candidates.push(wivrn_dir());
    candidates.iter().any(|dir| dir.is_dir()) && create().is_ok()
}

pub fn create() -> Result<(), String> {
    let root = fresh_part()?;
    let home = home();
    let mut sources: Vec<(PathBuf, PathBuf)> = USER_DIRS.iter().map(|dir| (home.join(dir), root.join("config"))).collect();
    sources.push((wivrn_dir(), root.join("config")));
    sources.push((PathBuf::from(SYSTEM_OPENXR), root.join("usr")));
    sources.extend(OPT_DIRS.iter().map(|dir| (PathBuf::from(dir), root.join("opt"))));
    if home.join(STEAM_FLATPAK_BASE).is_dir() {
        sources.extend(USER_DIRS.iter().map(|dir| (home.join(STEAM_FLATPAK_BASE).join(dir), root.join("steamflatpak"))));
    }
    for (src, dest_folder) in sources {
        if !src.exists() {
            continue;
        }
        let name = src.file_name().map(|name| name.to_os_string()).unwrap_or_default();
        let target = dest_folder.join(name);
        copy_tree(&src, &target).map_err(|err| format!("{}: {err}", src.display()))?;
    }
    write_meta(&root, "local", fingerprint())?;
    rotate(&root, &backup_dir(), &home.join(PREVIOUS_DIR)).map_err(|err| err.to_string())?;
    mark_created();
    Ok(())
}

fn fresh_part() -> Result<PathBuf, String> {
    let part = home().join(PART_DIR);
    if part.exists() {
        fs::remove_dir_all(&part).map_err(|err| err.to_string())?;
    }
    fs::create_dir_all(&part).map_err(|err| err.to_string())?;
    Ok(part)
}

fn rotate(part: &Path, last: &Path, previous: &Path) -> std::io::Result<()> {
    if last.exists() {
        if same_content(part, last) {
            fs::remove_dir_all(last)?;
        } else {
            if previous.exists() {
                fs::remove_dir_all(previous)?;
            }
            fs::rename(last, previous)?;
        }
    }
    fs::rename(part, last)
}

fn same_content(one: &Path, other: &Path) -> bool {
    let list = |root: &Path| -> Vec<PathBuf> {
        let names = files_below(root).into_iter().filter_map(|path| Some(path.strip_prefix(root).ok()?.to_path_buf()));
        names.filter(|name| name != Path::new(META_FILE)).collect()
    };
    let files = list(one);
    files == list(other) && files.iter().all(|name| fs::read(one.join(name)).is_ok_and(|bytes| fs::read(other.join(name)).is_ok_and(|others| bytes == others)))
}

pub fn restore(previous: bool) -> Result<Vec<String>, String> {
    let root = if previous { home().join(PREVIOUS_DIR) } else { backup_dir() };
    let home = home();
    let mut notes = Vec::new();
    let mut pairs: Vec<(PathBuf, PathBuf)> = vec![
        (root.join("config/openvr"), home.join(USER_DIRS[0])),
        (root.join("config/openxr"), home.join(USER_DIRS[1])),
    ];
    pairs.push((root.join("config").join(wivrn_dir().file_name().unwrap_or_default()), wivrn_dir()));
    let steam = root.join("steamflatpak");
    if steam.is_dir() {
        for name in ["openxr", "openvr"] {
            pairs.push((steam.join(name), home.join(STEAM_FLATPAK_BASE).join(".config").join(name)));
        }
    }
    for (src, dest) in pairs {
        if !src.exists() {
            continue;
        }
        if dest.exists() {
            fs::remove_dir_all(&dest).map_err(|err| err.to_string())?;
        }
        copy_tree(&src, &dest).map_err(|err| format!("{}: {err}", dest.display()))?;
    }
    notes.extend(heal_user_manifests());
    if let Err(reason) = may_restore_system(&root) {
        notes.push(i18n::tr(reason));
        return Ok(notes);
    }
    let usr = root.join("usr/openxr");
    if usr.is_dir() {
        notes.extend(restore_system_openxr(&usr)?);
    }
    for dest in OPT_DIRS {
        let src = root.join("opt").join(Path::new(dest).file_name().unwrap_or_default());
        if !src.exists() {
            continue;
        }
        let script = format!("rm -rf {dest} && cp -r {} {dest}", shell::quote(&src.display().to_string()));
        if !pkexec(&script) {
            return Err(dest.to_string());
        }
    }
    Ok(notes)
}

pub fn github_sync() -> Result<(), String> {
    let tmp = std::env::temp_dir().join(format!("yakuda-ghbackup-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).map_err(|err| err.to_string())?;
    let result = sync_into(&tmp);
    let _ = fs::remove_dir_all(&tmp);
    result
}

fn sync_into(tmp: &Path) -> Result<(), String> {
    let tarball = tmp.join("backup.tar.gz");
    if !download::download(GITHUB_TARBALL, &tarball, &|_| {}) {
        return Err(GITHUB_TARBALL.to_string());
    }
    let unpacked = Command::new("tar")
    .arg("-xzf")
    .arg(&tarball)
    .arg("-C")
    .arg(tmp)
    .arg("--no-same-owner")
    .status()
    .is_ok_and(|status| status.success());
    if !unpacked {
        return Err(i18n::tr("bak_gh_empty"));
    }
    let source = fs::read_dir(tmp)
    .map_err(|err| err.to_string())?
    .flatten()
    .map(|entry| entry.path())
    .find(|path| path.is_dir() && path.file_name().is_some_and(|name| name != "__MACOSX"))
    .ok_or_else(|| i18n::tr("bak_gh_empty"))?;
    let root = fresh_part()?;
    let mut copied = 0;
    for sub in SYNC_DIRS {
        let src = source.join(sub);
        if !src.is_dir() {
            continue;
        }
        let dest = root.join(sub);
        copy_tree(&src, &dest).map_err(|err| err.to_string())?;
        copied += 1;
    }
    if copied == 0 {
        return Err(i18n::tr("bak_gh_no_dirs"));
    }
    let fingerprint = json!({
        "hostname": "yakuda-stack/openXR-VR-linux-backup",
        "distro_id": "arch",
        "distro_like": "arch",
        "lib_layout": "lib",
    });
    write_meta(&root, "github", fingerprint)?;
    rotate(&root, &backup_dir(), &home().join(PREVIOUS_DIR)).map_err(|err| err.to_string())?;
    mark_created();
    Ok(())
}

fn may_restore_system(root: &Path) -> Result<(), &'static str> {
    let meta = read_meta(root).ok_or("bak_note_no_meta")?;
    if meta.get("origin").and_then(Value::as_str) != Some("local") {
        return Err("bak_note_foreign");
    }
    let saved = meta.get("system").cloned().unwrap_or_default();
    let now = fingerprint();
    if saved.get("distro_id") != now.get("distro_id") {
        return Err("bak_note_distro");
    }
    if saved.get("lib_layout") != now.get("lib_layout") {
        return Err("bak_note_layout");
    }
    Ok(())
}

fn restore_system_openxr(usr: &Path) -> Result<Vec<String>, String> {
    let mut notes = Vec::new();
    let staging = std::env::temp_dir().join(format!("yakuda-usrxr-{}", std::process::id()));
    let _ = fs::remove_dir_all(&staging);
    let mut copied_any = false;
    for file in files_below(usr) {
        let rel = file.strip_prefix(usr).unwrap_or(&file).to_path_buf();
        let name = file.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
        if name.ends_with(".json") && !manifest_usable(&file, &name) {
            notes.push(i18n::tr("bak_note_skipped").replace("{rel}", &rel.display().to_string()));
            continue;
        }
        let dest = staging.join(&rel);
        if let Some(dir) = dest.parent() {
            let _ = fs::create_dir_all(dir);
        }
        if fs::copy(&file, &dest).is_ok() {
            copied_any = true;
        }
    }
    if !copied_any {
        let _ = fs::remove_dir_all(&staging);
        notes.push(i18n::tr("bak_note_none_valid"));
        return Ok(notes);
    }
    let stamp = shell::run("date", &["+%Y%m%d_%H%M%S"]).trim().to_string();
    let saved = format!("{SYSTEM_OPENXR}.bak.{stamp}");
    let script = format!(
        "cp -a {SYSTEM_OPENXR} {saved} 2>/dev/null; mkdir -p {SYSTEM_OPENXR} && cp -a {}/. {SYSTEM_OPENXR}/ && chmod -R a+rX {SYSTEM_OPENXR}",
        shell::quote(&staging.display().to_string())
    );
    let ok = pkexec(&script);
    let _ = fs::remove_dir_all(&staging);
    if !ok {
        return Err(SYSTEM_OPENXR.to_string());
    }
    notes.push(i18n::tr("bak_note_usr_updated").replace("{path}", &saved));
    Ok(notes)
}

fn heal_user_manifests() -> Vec<String> {
    let (openxr, monado) = wivrn_libs();
    let mut notes = Vec::new();
    for dir in openxr_dirs() {
        let target = dir.join("active_runtime.json");
        if !target.is_file() {
            continue;
        }
        let lib = fs::read_to_string(&target)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|data| data.pointer("/runtime/library_path")?.as_str().map(str::to_string))
        .unwrap_or_default();
        let absolute = if Path::new(&lib).is_absolute() { PathBuf::from(&lib) } else { dir.join(&lib) };
        if !lib.is_empty() && elf_class(&absolute) == Some(64) {
            continue;
        }
        let shown = target.display().to_string();
        let Some(openxr) = &openxr else {
            notes.push(i18n::tr("bak_note_no_lib").replace("{target}", &shown));
            continue;
        };
        match fs::write(&target, runtime_json(openxr, monado.as_deref())) {
            Ok(()) => notes.push(i18n::tr("bak_note_path_fixed").replace("{target}", &shown).replace("{lib}", openxr)),
            Err(err) => notes.push(i18n::tr("bak_note_fix_failed").replace("{target}", &shown).replace("{err}", &err.to_string())),
        }
    }
    notes
}

pub fn openxr_dirs() -> Vec<PathBuf> {
    let home = home();
    let mut dirs = vec![home.join(".config/openxr/1")];
    if home.join(STEAM_FLATPAK_BASE).is_dir() {
        dirs.push(home.join(STEAM_FLATPAK_BASE).join(".config/openxr/1"));
    }
    dirs
}

pub fn runtime_json(openxr: &str, monado: Option<&str>) -> String {
    let mut runtime = json!({ "name": "Monado", "library_path": openxr });
    if let Some(monado) = monado {
        runtime["MND_libmonado_path"] = json!(monado);
    }
    let data = json!({ "file_format_version": "1.0.0", "runtime": runtime });
    serde_json::to_string_pretty(&data).unwrap_or_default()
}

fn manifest_usable(path: &Path, name: &str) -> bool {
    let Some(data) = fs::read_to_string(path).ok().and_then(|text| serde_json::from_str::<Value>(&text).ok()) else {
        return false;
    };
    let Some(runtime) = data.get("runtime").and_then(Value::as_object) else {
        return true;
    };
    let lib = runtime.get("library_path").and_then(Value::as_str).unwrap_or_default();
    if lib.is_empty() {
        return false;
    }
    let resolved = if Path::new(lib).is_absolute() { PathBuf::from(lib) } else { Path::new(SYSTEM_OPENXR_1).join(lib) };
    let expected = if MARKS_32.iter().any(|mark| name.to_lowercase().contains(mark)) { 32 } else { 64 };
    elf_class(&resolved) == Some(expected)
}

pub fn manifest() -> Option<PathBuf> {
    let home = home();
    MANIFEST_CANDIDATES
    .iter()
    .map(|path| if path.starts_with('/') { PathBuf::from(path) } else { home.join(path) })
    .find(|path| path.exists())
}

pub fn wivrn_libs() -> (Option<String>, Option<String>) {
    if let Some(manifest) = manifest()
        && let Some(found) = libs_from_manifest(&manifest)
        {
            return found;
        }
        let mut openxr = None;
    let mut monado = None;
    for dir in LIB_DIRS.iter().map(Path::new).filter(|dir| dir.is_dir()) {
        if openxr.is_none() && elf_class(&dir.join(OPENXR_LIB)) == Some(64) {
            openxr = Some(dir.join(OPENXR_LIB).display().to_string());
        }
        if monado.is_none() && elf_class(&dir.join(MONADO_LIB)) == Some(64) {
            monado = Some(dir.join(MONADO_LIB).display().to_string());
        }
        if openxr.is_some() && monado.is_some() {
            break;
        }
    }
    (openxr, monado)
}

fn libs_from_manifest(manifest: &Path) -> Option<(Option<String>, Option<String>)> {
    let data: Value = serde_json::from_str(&fs::read_to_string(manifest).ok()?).ok()?;
    let base = manifest.parent()?;
    let lib = base.join(data.pointer("/runtime/library_path")?.as_str()?);
    if elf_class(&lib) != Some(64) {
        return None;
    }
    let monado = data
    .pointer("/runtime/MND_libmonado_path")
    .and_then(Value::as_str)
    .map(|path| base.join(path))
    .filter(|path| elf_class(path) == Some(64))
    .or_else(|| Some(lib.with_file_name(MONADO_LIB)).filter(|path| path.exists()));
    Some((Some(clean(&lib)), monado.map(|path| clean(&path))))
}

fn clean(path: &Path) -> String {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf()).display().to_string()
}

pub fn elf_class(path: &Path) -> Option<u8> {
    let mut head = [0u8; 5];
    fs::File::open(path).ok()?.read_exact(&mut head).ok()?;
    if &head[..4] != b"\x7fELF" {
        return None;
    }
    match head[4] {
        1 => Some(32),
        2 => Some(64),
        _ => None,
    }
}

fn fingerprint() -> Value {
    let text = fs::read_to_string(OS_RELEASE).unwrap_or_default();
    let value = |key: &str| {
        text.lines()
        .find_map(|line| line.strip_prefix(&format!("{key}=")))
        .map(|value| value.trim_matches('"').to_string())
        .unwrap_or_default()
    };
    let id = value("ID");
    json!({
        "hostname": net::hostname(),
        "distro_id": if id.is_empty() { "unknown".to_string() } else { id },
        "distro_like": value("ID_LIKE"),
        "lib_layout": lib_layout(),
    })
}

fn lib_layout() -> &'static str {
    let lib64 = Path::new("/usr/lib64");
    if lib64.is_dir() && !lib64.is_symlink() {
        "lib64"
    } else if Path::new("/usr/lib/x86_64-linux-gnu").is_dir() {
        "multiarch"
    } else {
        "lib"
    }
}

fn write_meta(root: &Path, origin: &str, system: Value) -> Result<(), String> {
    let meta = json!({ "origin": origin, "created": now(), "system": system });
    fs::create_dir_all(root).map_err(|err| err.to_string())?;
    fs::write(root.join(META_FILE), serde_json::to_string_pretty(&meta).unwrap_or_default()).map_err(|err| err.to_string())
}

fn mark_created() {
    settings::set(CREATED_KEY, &now());
}

fn now() -> String {
    shell::run("date", &["+%Y-%m-%dT%H:%M:%S"]).trim().to_string()
}

fn pkexec(script: &str) -> bool {
    Command::new("pkexec")
    .args(["bash", "-c", script])
    .status()
    .is_ok_and(|status| status.success())
}

pub fn copy_tree(src: &Path, dest: &Path) -> std::io::Result<()> {
    if src.is_dir() {
        fs::create_dir_all(dest)?;
        for entry in fs::read_dir(src)?.flatten() {
            copy_tree(&entry.path(), &dest.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        if let Some(dir) = dest.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::copy(src, dest).map(|_| ())
    }
}

fn files_below(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files = Vec::new();
    for path in entries.flatten().map(|entry| entry.path()) {
        if path.is_dir() {
            files.extend(files_below(&path));
        } else {
            files.push(path);
        }
    }
    files.sort();
    files
}

fn wivrn_dir() -> PathBuf {
    wivrn_config::config_file().parent().map(Path::to_path_buf).unwrap_or_else(|| home().join(".config/wivrn"))
}

fn backup_dir() -> PathBuf {
    home().join(BACKUP_DIR)
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_last_two_backups() {
        let dir = std::env::temp_dir().join(format!("yc-backup-{}", std::process::id()));
        let (part, last, previous) = (dir.join("part"), dir.join("last"), dir.join("previous"));
        let save = |text: &str| {
            fs::create_dir_all(part.join("config")).unwrap();
            fs::write(part.join("config/file"), text).unwrap();
            write_meta(&part, "local", json!({})).unwrap();
            rotate(&part, &last, &previous).unwrap();
        };
        let read = |root: &Path| fs::read_to_string(root.join("config/file")).unwrap_or_default();
        save("1");
        assert_eq!((read(&last), read(&previous)), ("1".into(), "".into()));
        save("2");
        save("2");
        assert_eq!((read(&last), read(&previous)), ("2".into(), "1".into()));
        save("3");
        assert_eq!((read(&last), read(&previous)), ("3".into(), "2".into()));
        let _ = fs::remove_dir_all(dir);
    }
}
