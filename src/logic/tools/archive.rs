use crate::logic::system::download::download;
use crate::logic::system::{i18n, log, shell};
use crate::logic::tools::appimage::{self, Release};
use crate::logic::tools::cargo;
use crate::logic::tools::catalog::Tool;
use crate::logic::tools::icons;
use crate::logic::tools::status;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const ARCHIVE_NAME: &str = "download.tar.gz";
const UNPACK_DIR: &str = "unpacked";

pub fn available(tool: &Tool) -> bool {
    tool.has_method("tarball")
    && !tool.github_repo.is_empty()
    && !tool.start_cmd.is_empty()
    && std::env::consts::ARCH == "x86_64"
}

pub fn installed(tool: &Tool) -> bool {
    tool.has_method("tarball") && start_path(tool).is_file()
}

pub fn start_path(tool: &Tool) -> PathBuf {
    status::tool_dir(tool).join(&tool.start_cmd)
}

pub fn install(tool: &Tool, report: &dyn Fn(String)) -> Result<(), String> {
    if !tool.setup_cmd.is_empty() && !shell::terminal_available() {
        return Err(i18n::tr("tools_no_terminal"));
    }
    let target = status::tool_dir(tool);
    let first_install = !target.exists();
    let can_build = !installed(tool) && cargo::available(tool);
    match fetch(tool, report, &|root| fits(&root.join(&tool.start_cmd))) {
        Err(err) if can_build => return build(tool, &err, report),
        result => result?,
    }

    if tool.terminal {
        appimage::link_binary(tool, &start_path(tool));
    }
    let icon = icons::fetch(tool);
    appimage::write_desktop_file(tool, &start_path(tool), icon.as_deref());

    if first_install && !tool.setup_cmd.is_empty() {
        report(i18n::tr("tools_running").replace("{name}", &tool.name));
        shell::run_in_terminal(&format!("cd '{}' && {}", target.display(), tool.setup_cmd));
    }
    Ok(())
}

pub fn uninstall(tool: &Tool) -> Result<(), String> {
    appimage::unlink_binary(tool, &start_path(tool));
    let _ = fs::remove_file(appimage::desktop_path(tool));
    fs::remove_dir_all(status::tool_dir(tool)).map_err(appimage::write_err)
}

pub fn fetch(tool: &Tool, report: &dyn Fn(String), check: &dyn Fn(&Path) -> bool) -> Result<(), String> {
    report(i18n::tr("tools_status_lookup").replace("{name}", &tool.name));
    let release = appimage::resolve(tool)?;
    put(tool, &release, &status::tool_dir(tool), report, check)
}

pub fn fits(file: &Path) -> bool {
    let answer = Command::new("ldd").arg(file).env("LC_ALL", "C").stdin(Stdio::null()).output();
    answer.map_or(true, |out| ![out.stdout, out.stderr].iter().any(|text| String::from_utf8_lossy(text).contains("not found")))
}

pub fn fallback_text(name: &str, err: &str) -> String {
    log::warn(format!("{name}: finished file not usable, building instead: {err}"));
    i18n::tr("tools_prebuilt_fallback").replace("{err}", err).replace("{name}", name)
}

fn build(tool: &Tool, err: &str, report: &dyn Fn(String)) -> Result<(), String> {
    report(fallback_text(&tool.name, err));
    cargo::install(tool)?;
    if cargo::installed(tool) { Ok(()) } else { Err(i18n::tr("tools_cargo_err_build")) }
}

fn put(tool: &Tool, release: &Release, target: &Path, report: &dyn Fn(String), check: &dyn Fn(&Path) -> bool) -> Result<(), String> {
    let work = sibling(target, ".tmp");
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(work.join(UNPACK_DIR)).map_err(appimage::write_err)?;
    let result = unpack(tool, release, &work, report).and_then(|root| {
        if check(&root) { replace(&root, target) } else { Err(i18n::tr("tools_prebuilt_no_fit").replace("{name}", &tool.name)) }
    });
    let _ = fs::remove_dir_all(&work);
    result?;
    appimage::write_marker(target, release)
}

fn unpack(tool: &Tool, release: &Release, work: &Path, report: &dyn Fn(String)) -> Result<PathBuf, String> {
    let archive = work.join(ARCHIVE_NAME);
    let ok = download(&release.url, &archive, &|done| report(appimage::progress_text(tool, done, release.size)));
    if !ok {
        return Err(i18n::tr("tools_err_download").replace("{name}", &tool.name));
    }
    let sum = shell::run_long("sha256sum", &[&archive.to_string_lossy()]);
    if !release.sha256.is_empty() && sum.split_whitespace().next() != Some(release.sha256.as_str()) {
        return Err(i18n::tr("games_proton_bad_sum").replace("{name}", &tool.name));
    }

    report(i18n::tr("tools_status_unpack").replace("{name}", &tool.name));
    let unpacked = work.join(UNPACK_DIR);
    let extracted = Command::new("tar")
    .arg("xzf")
    .arg(&archive)
    .arg("-C")
    .arg(&unpacked)
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .status()
    .is_ok_and(|exit| exit.success());
    if !extracted {
        return Err(i18n::tr("tools_err_unpack").replace("{name}", &tool.name));
    }

    let entries: Vec<PathBuf> = fs::read_dir(&unpacked)
    .map_err(appimage::write_err)?
    .filter_map(|entry| entry.ok())
    .map(|entry| entry.path())
    .collect();
    match entries.as_slice() {
        [single] if single.is_dir() => Ok(single.clone()),
        _ => Ok(unpacked),
    }
}

fn replace(root: &Path, target: &Path) -> Result<(), String> {
    let _ = fs::remove_dir_all(target);
    fs::rename(root, target).map_err(appimage::write_err)
}

fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bad_file_never_replaces_the_installed_one() {
        let dir = std::env::temp_dir().join(format!("yakuda-archive-{}", std::process::id()));
        let target = dir.join("tools/probe");
        let packed = dir.join("probe.tar.gz");
        fs::create_dir_all(dir.join("probe")).unwrap_or_else(|err| panic!("{err}"));
        fs::create_dir_all(&target).unwrap_or_else(|err| panic!("{err}"));
        fs::write(dir.join("probe/new"), "x").unwrap_or_else(|err| panic!("{err}"));
        fs::write(target.join("old"), "x").unwrap_or_else(|err| panic!("{err}"));
        assert!(Command::new("tar").arg("czf").arg(&packed).arg("-C").arg(&dir).arg("probe").status().is_ok_and(|status| status.success()));

        let tool = Tool::default();
        let release = |sha256: &str| Release { url: format!("file://{}", packed.display()), version: "v1".into(), size: 0, sha256: sha256.into() };
        assert!(put(&tool, &release("ab"), &target, &|_| {}, &|_| true).is_err());
        assert!(put(&tool, &release(""), &target, &|_| {}, &|_| false).is_err());
        assert!(target.join("old").is_file());

        assert_eq!(put(&tool, &release(""), &target, &|_| {}, &|root| root.join("new").is_file()), Ok(()));
        assert!(target.join("new").is_file() && !target.join("old").exists());
        assert!(!sibling(&target, ".tmp").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn only_missing_libraries_count_as_not_fitting() {
        assert!(fits(Path::new("/bin/sh")));
        assert!(fits(Path::new("/etc/os-release")));
    }
}
