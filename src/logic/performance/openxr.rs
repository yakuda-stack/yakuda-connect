use crate::logic::dashboard::{self, session};
use crate::logic::system::{i18n, shell};
use crate::logic::system::vr_backup::{MONADO_LIB, OPENXR_LIB, elf_class, openxr_dirs, runtime_json, wivrn_libs};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

const ACTIVE: &str = "active_runtime.json";
const WIVRN_LINK: &str = "openxr_wivrn";
const MANIFEST_DIRS: [&str; 4] = ["/usr/share/openxr/1", "/usr/local/share/openxr/1", ".local/share/openxr/1", "/etc/xdg/openxr/1"];
const LIB_DIRS_32: [&str; 6] =
    ["/usr/lib32/wivrn", "/usr/lib/wivrn", "/usr/lib/i386-linux-gnu/wivrn", "/usr/lib32", "/usr/lib", "/usr/lib/i386-linux-gnu"];
const MARKS_32: [&str; 8] = [".i686.", ".i386.", ".x86.", ".32.", "_i686", "_i386", "_32", "32bit"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Done,
    Open,
    Busy,
    Missing,
}

pub fn state() -> State {
    let Some(active) = active_file() else {
        return State::Missing;
    };
    if is_wivrn(&active) {
        State::Done
    } else if wivrn_libs().0.is_none() {
        State::Missing
    } else if session_active(&active) {
        State::Busy
    } else {
        State::Open
    }
}

pub struct Plan {
    dirs: Vec<PathBuf>,
    text: String,
    stamp: String,
}

pub fn plan() -> Result<Plan, String> {
    let (Some(openxr), monado) = wivrn_libs() else {
        return Err(i18n::tr("perf_state_no_wivrn"));
    };
    plan_with(runtime_json(&openxr, monado.as_deref()))
}

pub fn plan_with(text: String) -> Result<Plan, String> {
    if is_session_active() {
        return Err(i18n::tr("perf_state_busy"));
    }
    Ok(Plan { dirs: openxr_dirs(), text, stamp: stamp() })
}

pub fn put_away() -> Result<(), String> {
    if is_session_active() {
        return Err(i18n::tr("perf_state_busy"));
    }
    put_away_in(&openxr_dirs(), &stamp()).map_err(|err| err.to_string())
}

fn put_away_in(dirs: &[PathBuf], stamp: &str) -> std::io::Result<()> {
    for dir in dirs {
        let file = dir.join(ACTIVE);
        if file.is_symlink() {
            fs::remove_file(file)?;
        } else if file.exists() {
            fs::rename(file, dir.join(format!("{ACTIVE}.bak.{stamp}")))?;
        }
    }
    Ok(())
}

pub fn is_session_active() -> bool {
    active_file().is_some_and(|active| session_active(&active))
}

pub fn is_managed() -> bool {
    active_file().is_some_and(|active| managed(&active))
}

pub fn active_text() -> Option<String> {
    fs::read_to_string(active_file()?).ok()
}

fn active_file() -> Option<PathBuf> {
    openxr_dirs().first().map(|dir| dir.join(ACTIVE))
}

impl Plan {
    pub fn root_script(&self) -> Option<String> {
        let dir = self.dirs.first()?;
        let file = dir.join(ACTIVE);
        let blocked = (dir.exists() && !writable(dir)) || (file.exists() && !file.is_symlink() && !writable(&file));
        blocked.then(|| runtime_script(&self.dirs, &self.text, &self.stamp))
    }

    pub fn write(&self) -> Result<(), String> {
        let results: Vec<std::io::Result<()>> = self.dirs.iter().map(|dir| write_runtime(dir, &self.text, &self.stamp)).collect();
        results.into_iter().next().unwrap_or(Ok(())).map_err(|err| err.to_string())
    }
}

pub fn forget_wivrn() -> Result<(), String> {
    if is_session_active() {
        return Ok(());
    }
    remove_wivrn(&openxr_dirs()).map_err(|err| err.to_string())
}

fn remove_wivrn(dirs: &[PathBuf]) -> std::io::Result<()> {
    for active in dirs.iter().map(|dir| dir.join(ACTIVE)) {
        if fs::read_to_string(&active).is_ok_and(|text| text.to_lowercase().contains("wivrn")) {
            fs::remove_file(active)?;
        }
    }
    Ok(())
}

pub fn repair_manifests() -> Option<(String, bool)> {
    let home = PathBuf::from(std::env::var("HOME").unwrap_or_default());
    let dirs: Vec<PathBuf> = MANIFEST_DIRS.iter().map(|dir| home.join(dir)).collect();
    let broken = broken_manifests(&dirs);
    if broken.is_empty() {
        return None;
    }
    let script = repair_script(&broken, &stamp());
    let needs_root = !broken.iter().filter_map(|(path, _)| path.parent()).all(writable);
    Some((script, needs_root))
}

fn writable(path: &Path) -> bool {
    shell::run_ok("test", &["-w", &path.display().to_string()])
}

fn is_wivrn(active: &Path) -> bool {
    if managed(active) {
        return true;
    }
    let text = fs::read_to_string(active).unwrap_or_default();
    let lib = library_path(&text).unwrap_or_default();
    text.to_lowercase().contains("wivrn") && lib.ends_with(".so") && Path::new(&lib).is_absolute() && Path::new(&lib).exists()
}

fn managed(active: &Path) -> bool {
    fs::read_link(active).is_ok_and(|target| target.file_name().is_some_and(|name| name.to_string_lossy().starts_with(WIVRN_LINK)))
}

fn session_active(active: &Path) -> bool {
    session::stale_session() || (managed(active) && dashboard::is_running())
}

fn library_path(text: &str) -> Option<String> {
    let data: Value = serde_json::from_str(text).ok()?;
    data.pointer("/runtime/library_path")?.as_str().map(str::to_string)
}

fn write_runtime(dir: &Path, text: &str, stamp: &str) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let target = dir.join(ACTIVE);
    if target.is_symlink() {
        fs::remove_file(&target)?;
    } else if target.exists() {
        fs::copy(&target, dir.join(format!("{ACTIVE}.bak.{stamp}")))?;
    }
    fs::write(target, text)
}

fn runtime_script(dirs: &[PathBuf], text: &str, stamp: &str) -> String {
    let owner = format!("{}:{}", shell::run("id", &["-u"]).trim(), shell::run("id", &["-g"]).trim());
    let mut lines = vec!["set -e".to_string()];
    for dir in dirs {
        let target = dir.join(ACTIVE).display().to_string();
        let (folder, file, saved) =
            (shell::quote(&dir.display().to_string()), shell::quote(&target), shell::quote(&format!("{target}.bak.{stamp}")));
        lines.push(format!("mkdir -p {folder}"));
        lines.push(format!("if [ -L {file} ]; then rm -f {file}; elif [ -f {file} ]; then cp {file} {saved}; fi"));
        lines.push(write_line(&file, text));
        lines.push(format!("chown -R {owner} {folder}"));
    }
    lines.join("\n")
}

fn broken_manifests(dirs: &[PathBuf]) -> Vec<(PathBuf, u8)> {
    let mut paths: Vec<PathBuf> = dirs
        .iter()
        .filter_map(|dir| fs::read_dir(dir).ok())
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|end| end == "json"))
        .collect();
    paths.sort();
    paths.into_iter().map(|path| (expected_bits(&path), path)).filter(|(bits, path)| !usable(path, *bits)).map(|(bits, path)| (path, bits)).collect()
}

fn expected_bits(path: &Path) -> u8 {
    let name = path.file_name().map(|name| name.to_string_lossy().to_lowercase()).unwrap_or_default();
    if MARKS_32.iter().any(|mark| name.contains(mark)) { 32 } else { 64 }
}

fn usable(path: &Path, bits: u8) -> bool {
    let Some(data) = fs::read_to_string(path).ok().and_then(|text| serde_json::from_str::<Value>(&text).ok()) else {
        return false;
    };
    let Some(runtime) = data.get("runtime").and_then(Value::as_object) else {
        return true;
    };
    match runtime.get("library_path").and_then(Value::as_str) {
        None | Some("") => false,
        Some(lib) if !lib.contains('/') => true,
        Some(lib) => path.parent().is_some_and(|dir| elf_class(&dir.join(lib)) == Some(bits)),
    }
}

fn repair_script(broken: &[(PathBuf, u8)], stamp: &str) -> String {
    let mut lines = vec!["set -e".to_string()];
    for (path, bits) in broken {
        let plain = path.display().to_string();
        let file = shell::quote(&plain);
        lines.push(format!("cp -a {file} {}", shell::quote(&format!("{plain}.bak.{stamp}"))));
        match if *bits == 32 { libs_32() } else { wivrn_libs() } {
            (Some(openxr), monado) => {
                lines.push(write_line(&file, &runtime_json(&openxr, monado.as_deref())));
                lines.push(format!("chmod 644 {file}"));
            }
            _ => lines.push(format!("mv {file} {}", shell::quote(&format!("{plain}.disabled")))),
        }
    }
    lines.join("\n")
}

fn libs_32() -> (Option<String>, Option<String>) {
    let find = |name: &str| {
        LIB_DIRS_32.iter().map(|dir| Path::new(dir).join(name)).find(|path| elf_class(path) == Some(32)).map(|path| path.display().to_string())
    };
    (find(OPENXR_LIB), find(MONADO_LIB))
}

fn write_line(file: &str, text: &str) -> String {
    format!("cat > {file} <<'YKEOF'\n{text}\nYKEOF")
}

fn stamp() -> String {
    shell::run("date", &["+%Y%m%d_%H%M%S"]).trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("yc-openxr-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn manifest(lib: &str) -> String {
        runtime_json(lib, None)
    }

    #[test]
    fn relative_paths_and_other_runtimes_are_not_done() {
        let dir = folder("active");
        let active = dir.join(ACTIVE);
        assert!(!is_wivrn(&active));
        fs::write(&active, manifest("../lib/wivrn/libopenxr_wivrn.so")).unwrap();
        assert!(!is_wivrn(&active));
        let lib = dir.join("libopenxr_wivrn.so");
        fs::write(&lib, b"x").unwrap();
        fs::write(&active, manifest(&lib.display().to_string())).unwrap();
        assert!(is_wivrn(&active));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn never_writes_through_the_link_of_wivrn() {
        let dir = folder("link");
        let original = dir.join("openxr_wivrn.json");
        fs::write(&original, "original").unwrap();
        std::os::unix::fs::symlink(&original, dir.join(ACTIVE)).unwrap();
        assert!(managed(&dir.join(ACTIVE)));
        write_runtime(&dir, "new", "1").unwrap();
        assert_eq!(fs::read_to_string(&original).unwrap(), "original");
        assert_eq!(fs::read_to_string(dir.join(ACTIVE)).unwrap(), "new");
        write_runtime(&dir, "newer", "2").unwrap();
        assert_eq!(fs::read_to_string(dir.join("active_runtime.json.bak.2")).unwrap(), "new");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn finds_only_manifests_that_break_steam() {
        let dir = folder("manifests");
        fs::write(dir.join("lib64.so"), b"\x7fELF\x02").unwrap();
        fs::write(dir.join("good.json"), manifest("./lib64.so")).unwrap();
        fs::write(dir.join("wrong.i686.json"), manifest("./lib64.so")).unwrap();
        fs::write(dir.join("missing.json"), manifest("./nothing.so")).unwrap();
        fs::write(dir.join("by_name.json"), manifest("libopenxr_monado.so")).unwrap();
        fs::write(dir.join("layer.json"), "{\"api_layer\": {}}").unwrap();
        let names: Vec<String> =
            broken_manifests(std::slice::from_ref(&dir)).iter().map(|(path, _)| path.file_name().unwrap().to_string_lossy().to_string()).collect();
        assert_eq!(names, ["missing.json", "wrong.i686.json"]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn root_script_works_with_spaces_and_quotes() {
        let dir = folder("it's a test");
        fs::write(dir.join(ACTIVE), "old").unwrap();
        let script = runtime_script(std::slice::from_ref(&dir), "{\"a\": \"$HOME\"}", "7");
        assert!(shell::run_ok("sh", &["-c", &script]));
        assert_eq!(fs::read_to_string(dir.join(ACTIVE)).unwrap(), "{\"a\": \"$HOME\"}\n");
        assert_eq!(fs::read_to_string(dir.join("active_runtime.json.bak.7")).unwrap(), "old");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn putting_the_runtime_away_keeps_a_copy() {
        let dir = std::env::temp_dir().join(format!("yc-put-away-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(ACTIVE), "steamvr").unwrap();
        let dirs = [dir.clone(), dir.join("missing")];
        assert!(put_away_in(&dirs, "1").is_ok() && put_away_in(&dirs, "2").is_ok());
        assert!(!dir.join(ACTIVE).exists());
        assert_eq!(fs::read_to_string(dir.join(format!("{ACTIVE}.bak.1"))).unwrap(), "steamvr");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn only_wivrn_is_forgotten() {
        let dir = std::env::temp_dir().join(format!("yc-forget-{}", std::process::id()));
        let dirs = [dir.join("a"), dir.join("b"), dir.join("c")];
        for (dir, text) in dirs.iter().zip(["{\"library_path\": \"/usr/lib/wivrn/libopenxr_wivrn.so\"}", "{\"library_path\": \"/x/steamxr_linux64.so\"}"]) {
            fs::create_dir_all(dir).unwrap_or_else(|err| panic!("{err}"));
            fs::write(dir.join(ACTIVE), text).unwrap_or_else(|err| panic!("{err}"));
        }
        assert!(remove_wivrn(&dirs).is_ok());
        assert!(!dirs[0].join(ACTIVE).exists() && dirs[1].join(ACTIVE).exists());
        let _ = fs::remove_dir_all(dir);
    }
}
