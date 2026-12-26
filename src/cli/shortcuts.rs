use crate::cli::screen::{bold, green, red, say, yellow};
use crate::cli::{ARGUMENT, COMMANDS};
use crate::logic::system::i18n::tr;
use crate::logic::system::restart;
use crate::logic::system::shell::{self, quote};
use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

pub const PREFIX: &str = "yc-";
const MARKER: &str = "# yakuda-connect cli shim";
const FOLDER: &str = ".local/bin";
const FISH: &str = "fish";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Missing,
    Ready,
    Outdated,
}

#[derive(Default)]
pub struct Report {
    pub written: Vec<String>,
    pub skipped: Vec<String>,
}

pub fn set_up() -> i32 {
    let dir = folder();
    let report = match install_here() {
        Ok(report) => report,
        Err(err) => {
            say(red(&tr("cli_setup_failed").replace("{error}", &err.to_string())));
            return 1;
        }
    };
    say(green(&tr("cli_setup_done").replace("{dir}", &dir.display().to_string()).replace("{names}", &report.written.join("\n"))));
    if !report.skipped.is_empty() {
        say(yellow(&tr("cli_setup_skipped").replace("{names}", &report.skipped.join(", "))));
    }
    if !in_path(&dir) {
        say("");
        say(yellow(&path_hint(&dir)));
    }
    if let Some(old) = other_version(&dir) {
        say("");
        say(yellow(&tr("cli_setup_old").replace("{path}", &old.display().to_string())));
    }
    if std::env::var_os("APPIMAGE").is_some() {
        say(tr("cli_setup_appimage"));
    }
    0
}

pub fn install_here() -> io::Result<Report> {
    let program = restart::program().ok_or_else(|| io::Error::other("?"))?;
    install(&folder(), &program)
}

pub fn uninstall_here() -> usize {
    uninstall(&folder())
}

pub fn state() -> State {
    if provided().is_some() {
        return State::Ready;
    }
    restart::program().map_or(State::Missing, |program| state_in(&folder(), &program))
}

pub fn provided() -> Option<PathBuf> {
    let program = restart::program()?;
    let dir = program.parent()?;
    (dir != folder() && state_in(dir, &program) == State::Ready).then(|| dir.to_path_buf())
}

fn starts_us(file: &Path) -> bool {
    let program = restart::program().map(|program| program.display().to_string());
    program.is_some_and(|program| fs::read_to_string(file).is_ok_and(|text| text.contains(&program)))
}

fn state_in(dir: &Path, program: &Path) -> State {
    let file = dir.join(format!("{PREFIX}help"));
    if !ours(&file) {
        State::Missing
    } else if fs::read_to_string(file).is_ok_and(|text| text == script(program, "help")) {
        State::Ready
    } else {
        State::Outdated
    }
}

pub fn warnings(report: &Report) -> Vec<String> {
    let dir = folder();
    let mut list = Vec::new();
    if !report.skipped.is_empty() {
        list.push(tr("cli_setup_skipped").replace("{names}", &report.skipped.join(", ")));
    }
    if seen_by_shell("yc-help").is_none() {
        list.push(path_hint(&dir));
    }
    if let Some(old) = seen_by_shell("YC-help").filter(|path| path.parent() != Some(&dir) && !starts_us(path)) {
        list.push(tr("cli_setup_old").replace("{path}", &old.display().to_string()));
    }
    list
}

fn seen_by_shell(name: &str) -> Option<PathBuf> {
    let user_shell = std::env::var("SHELL").unwrap_or_else(|_| "bash".into());
    let answer = shell::run("setsid", &[&user_shell, "-ic", &format!("command -v {name}")]);
    answer.lines().map(|line| PathBuf::from(line.trim())).find(|path| path.is_absolute() && path.ends_with(name))
}

pub fn remove() -> i32 {
    let removed = uninstall_here();
    say(tr("cli_removed").replace("{count}", &bold(&removed.to_string())));
    0
}

pub fn install(dir: &Path, program: &Path) -> io::Result<Report> {
    fs::create_dir_all(dir)?;
    let mut report = Report::default();
    for command in &COMMANDS {
        let name = format!("{PREFIX}{}", command.name);
        let file = dir.join(&name);
        if taken(&file) {
            report.skipped.push(name);
            continue;
        }
        let text = script(program, command.name);
        replace(&file, |part| fs::write(part, &text).and_then(|()| fs::set_permissions(part, fs::Permissions::from_mode(0o755))))?;
        for other in spellings(&name) {
            let link = dir.join(&other);
            if taken(&link) {
                report.skipped.push(other);
            } else {
                replace(&link, |part| symlink(&name, part))?;
            }
        }
        report.written.push(name);
    }
    Ok(report)
}

pub fn uninstall(dir: &Path) -> usize {
    let mut count = 0;
    for command in &COMMANDS {
        let name = format!("{PREFIX}{}", command.name);
        for file in spellings(&name).into_iter().chain([name.clone()]).map(|name| dir.join(name)) {
            if ours(&file) && fs::remove_file(&file).is_ok() {
                count += usize::from(file.ends_with(&name));
            }
        }
    }
    count
}

fn script(program: &Path, command: &str) -> String {
    format!("#!/bin/sh\n{MARKER}\nexec {} {ARGUMENT} {command} \"$@\"\n", quote(&program.to_string_lossy()))
}

fn spellings(name: &str) -> BTreeSet<String> {
    let rest = name.strip_prefix(PREFIX).unwrap_or(name);
    BTreeSet::from([format!("YC-{rest}"), format!("Yc-{rest}"), name.to_uppercase()])
}

fn replace(file: &Path, write: impl Fn(&Path) -> io::Result<()>) -> io::Result<()> {
    let mut part = file.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let _ = fs::remove_file(&part);
    write(&part)?;
    fs::rename(part, file)
}

fn taken(file: &Path) -> bool {
    fs::symlink_metadata(file).is_ok() && !ours(file)
}

fn ours(file: &Path) -> bool {
    fs::read(file).is_ok_and(|data| String::from_utf8_lossy(&data[..data.len().min(512)]).contains(MARKER))
}

fn in_path(dir: &Path) -> bool {
    let paths = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&paths).any(|path| path == dir)
}

fn other_version(dir: &Path) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&paths).take_while(|path| path != dir).map(|path| path.join("YC-help")).find(|file| file.is_file() && !starts_us(file))
}

fn path_hint(dir: &Path) -> String {
    let fish = std::env::var("SHELL").is_ok_and(|shell| shell.ends_with(FISH));
    let key = if fish { "cli_setup_path_fish" } else { "cli_setup_path" };
    tr(key).replace("{dir}", &dir.display().to_string())
}

pub fn names() -> Vec<String> {
    COMMANDS.iter().map(|command| format!("{PREFIX}{}", command.name)).collect()
}

pub fn folder() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(FOLDER)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_every_spelling_and_leaves_other_programs_alone() -> io::Result<()> {
        let dir = std::env::temp_dir().join(format!("yakuda-shortcuts-{}", std::process::id()));
        fs::create_dir_all(&dir)?;
        fs::write(dir.join("yc-status"), "someone else")?;
        fs::write(dir.join("YC-GPU"), format!("#!/bin/sh\n{MARKER}\nold version"))?;
        let report = install(&dir, Path::new("/opt/it's here/yakuda-connect"))?;
        assert_eq!(report.skipped, ["yc-status"]);
        assert_eq!(report.written.len(), COMMANDS.len() - 1);
        for name in ["yc-gpu", "YC-gpu", "Yc-gpu", "YC-GPU"] {
            assert!(fs::read_to_string(dir.join(name))?.contains("--cli gpu"));
        }
        assert_eq!(state_in(&dir, Path::new("/new/place")), State::Outdated);
        install(&dir, Path::new("/new/place"))?;
        assert_eq!(state_in(&dir, Path::new("/new/place")), State::Ready);
        assert!(fs::read_to_string(dir.join("YC-help"))?.contains("/new/place"));
        assert_eq!(uninstall(&dir), COMMANDS.len() - 1);
        assert_eq!(state_in(&dir, Path::new("/new/place")), State::Missing);
        assert_eq!(fs::read_dir(&dir)?.count(), 1);
        fs::remove_dir_all(dir)
    }

    #[test]
    fn the_packages_bring_the_same_commands() -> io::Result<()> {
        let dir = std::env::temp_dir().join(format!("yakuda-package-{}", std::process::id()));
        let program = Path::new("/usr/bin/yakuda-connect");
        let done = std::process::Command::new("sh").arg("packaging/commands.sh").arg(&dir).arg(program).status()?;
        assert!(done.success());
        assert_eq!(state_in(&dir, program), State::Ready);
        for command in &COMMANDS {
            let name = format!("{PREFIX}{}", command.name);
            for file in spellings(&name).into_iter().chain([name.clone()]) {
                assert_eq!(fs::read_to_string(dir.join(file))?, script(program, command.name));
            }
        }
        assert_eq!(uninstall(&dir), COMMANDS.len());
        assert_eq!(fs::read_dir(&dir)?.count(), 0);
        fs::remove_dir_all(dir)
    }
}
