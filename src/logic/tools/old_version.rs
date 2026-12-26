use crate::logic::autostart::apps::{self, App};
use crate::logic::config::settings;
use crate::logic::tools::appimage;
use crate::logic::tools::catalog::{self, Tool};
use crate::logic::tools::status::{self, Source};
use crate::logic::tools::{cargo, icons, script, source};
use serde_json::Value;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const ROOT: &str = ".config/yakuda-connect/tools";
const KEY: &str = "old_tools";
const DONE: &str = "done";
const MARKER: &str = ".installed.json";
const REVISION: &str = ".revision";
const SCRIPT_MARKER: &str = ".installed";
const CRATES: [&str; 2] = [".crates.toml", ".crates2.json"];
const STARTER: &str = "# Automatisch erzeugt von yakuda-connect";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    AppImage,
    Cargo,
    Built,
    Script,
}

#[derive(Clone)]
pub struct Old {
    pub tool: &'static Tool,
    pub info: String,
    kind: Kind,
    files: Vec<(PathBuf, PathBuf)>,
}

pub fn is_done() -> bool {
    settings::get(KEY).as_deref() == Some(DONE)
}

pub fn finish() {
    settings::set(KEY, DONE);
}

pub fn find() -> Vec<Old> {
    let root = home().join(ROOT);
    if !root.is_dir() {
        return Vec::new();
    }
    catalog::all().filter(|tool| matches!(status::detect(tool), Source::Missing | Source::Path | Source::External(_))).filter_map(|tool| look(&root, tool)).collect()
}

pub fn is_starter(path: &Path) -> bool {
    let link = fs::read_link(path).is_ok_and(|target| target.starts_with(home().join(ROOT)));
    let small = fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.len() < 64 * 1024);
    link || small && fs::read_to_string(path).is_ok_and(|text| text.lines().nth(1).is_some_and(|line| line.starts_with(STARTER)))
}

pub fn take_over(old: &Old) -> Result<(), String> {
    copy_files(&old.files).map_err(appimage::write_err)?;
    match old.kind {
        Kind::AppImage => {
            let target = status::appimage_path(old.tool);
            appimage::link_binary(old.tool, &target);
            appimage::write_desktop_file(old.tool, &target, icons::fetch(old.tool).as_deref());
        }
        Kind::Cargo => appimage::link_binary(old.tool, &cargo::binary_path(old.tool)),
        Kind::Built => appimage::link_binary(old.tool, &source::binary_path(old.tool)),
        Kind::Script => script::mark(old.tool).map_err(appimage::write_err)?,
    }
    fix_autostart(&old.files)
}

fn look(root: &Path, tool: &'static Tool) -> Option<Old> {
    let old = |kind, label: &str, version: String, files| Some(Old { tool, info: format!("{label} {version}").trim().to_string(), kind, files });

    let folder = root.join(&tool.key);
    if !tool.github_repo.is_empty() || !tool.appimage_url.is_empty() {
        let version = version_in(&folder);
        if let (Some(file), Some(version)) = (appimage_in(&folder, tool), version) {
            let target = status::appimage_path(tool);
            let marker = target.with_file_name(MARKER);
            return old(Kind::AppImage, "AppImage", version, vec![(file, target), (folder.join(MARKER), marker)]);
        }
    }

    let folder = root.join("cargo").join(&tool.key);
    let binary = cargo::binary_path(tool);
    let target = status::tool_dir(tool);
    let program = binary.strip_prefix(&target).ok().map(|path| folder.join(path)).filter(|path| path.is_file());
    if let Some(program) = program.filter(|_| tool.has_method("cargo")) {
        let version = cargo::version_in(tool, &folder);
        let mut files = vec![(program, binary)];
        files.extend(CRATES.map(|name| (folder.join(name), target.join(name))).into_iter().filter(|(file, _)| file.is_file()));
        return old(Kind::Cargo, "cargo", version, files);
    }

    let folder = root.join("source").join(&tool.key);
    let binary = source::binary_path(tool);
    let target = source::root(tool);
    let program = binary.strip_prefix(&target).ok().map(|path| folder.join(path)).filter(|path| path.is_file());
    if let Some(program) = program.filter(|_| tool.has_method("source")) {
        let revision = fs::read_to_string(folder.join(REVISION)).unwrap_or_default();
        let files = [(program, binary), (folder.join(REVISION), target.join(REVISION))];
        return old(Kind::Built, "source", revision.trim().chars().take(7).collect(), files.into_iter().filter(|(file, _)| file.is_file()).collect());
    }

    let marked = root.join("script").join(&tool.key).join(SCRIPT_MARKER).is_file();
    if marked && tool.has_method("script") && status::binary(tool).is_some() {
        return old(Kind::Script, "curl", String::new(), Vec::new());
    }
    None
}

fn version_in(folder: &Path) -> Option<String> {
    let data: Value = serde_json::from_str(&fs::read_to_string(folder.join(MARKER)).ok()?).ok()?;
    Some(data["version"].as_str().unwrap_or_default().to_string())
}

fn appimage_in(folder: &Path, tool: &Tool) -> Option<PathBuf> {
    let own = format!("{}.appimage", tool.key.to_lowercase());
    let lower = |path: &PathBuf| path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    let files = fs::read_dir(folder).ok()?.flatten().map(|entry| entry.path());
    let mut files: Vec<PathBuf> = files.filter(|path| path.is_file() && lower(path).ends_with(".appimage")).collect();
    files.sort_by_key(|path| (lower(path) != own, std::cmp::Reverse(fs::metadata(path).and_then(|meta| meta.modified()).ok())));
    files.into_iter().next()
}

fn copy_files(files: &[(PathBuf, PathBuf)]) -> io::Result<()> {
    for (from, to) in files {
        let mut part = to.as_os_str().to_owned();
        part.push(".part");
        fs::create_dir_all(to.parent().unwrap_or(Path::new("/")))?;
        let copied = fs::copy(from, &part).and_then(|_| fs::rename(&part, to));
        if copied.is_err() {
            let _ = fs::remove_file(&part);
        }
        copied?;
    }
    Ok(())
}

fn fix_autostart(files: &[(PathBuf, PathBuf)]) -> Result<(), String> {
    let Some((from, to)) = files.first().map(|(from, to)| (from.display().to_string(), to.display().to_string())) else { return Ok(()); };
    let change = |list: &mut Vec<App>| {
        let mut changed = false;
        for app in list {
            changed |= app.cmd.contains(&from);
            app.cmd = app.cmd.replace(&from, &to);
        }
        changed
    };
    let mut list = apps::load();
    if change(&mut list) {
        apps::save(&list)?;
    }
    let mut rules = apps::load_rules();
    let mut changed = false;
    for rule in &mut rules {
        changed |= change(&mut rule.apps);
    }
    if changed { apps::save_rules(&rules) } else { Ok(()) }
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_programs_of_the_old_version() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("yakuda-old-tools-{}", std::process::id()));
        let (Some(alcom), Some(obah)) = (catalog::find("alcom"), catalog::find("obah")) else { panic!("catalog") };
        assert!(look(&root, alcom).is_none() && look(&root, obah).is_none());

        let folder = root.join("alcom");
        fs::create_dir_all(&folder)?;
        fs::write(folder.join(MARKER), r#"{"version":"1.1.6"}"#)?;
        assert!(look(&root, alcom).is_none());
        fs::write(folder.join("alcom-1.1.6-x86_64.AppImage"), "x")?;
        let Some(old) = look(&root, alcom) else { panic!("alcom") };
        assert_eq!((old.kind, old.info.as_str()), (Kind::AppImage, "AppImage 1.1.6"));
        assert_eq!(old.files[0].1, status::appimage_path(alcom));

        fs::create_dir_all(root.join("cargo/obah/bin"))?;
        fs::write(root.join("cargo/obah/bin/obah"), "x")?;
        fs::write(root.join("cargo/obah/.crates2.json"), r#"{"installs":{"obah 0.1.1 (registry+x)":{}}}"#)?;
        let Some(old) = look(&root, obah) else { panic!("obah") };
        assert_eq!((old.kind, old.info.as_str(), old.files.len()), (Kind::Cargo, "cargo 0.1.1", 2));
        fs::remove_dir_all(root)
    }

    #[test]
    fn knows_the_old_starter() -> io::Result<()> {
        let file = std::env::temp_dir().join(format!("yakuda-starter-{}", std::process::id()));
        fs::write(&file, "#!/usr/bin/env bash\n# Automatisch erzeugt von yakuda-connect – AppImage-Starter mit FUSE-Fallback.\n")?;
        assert!(is_starter(&file));
        fs::write(&file, "#!/usr/bin/env bash\necho mine\n")?;
        assert!(!is_starter(&file));
        fs::remove_file(file)
    }
}
