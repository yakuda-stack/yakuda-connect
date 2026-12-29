use crate::logic::system::{scale, shell};
use crate::logic::tools::{archive, cargo, source, steam};
use crate::logic::tools::catalog::Tool;
use crate::logic::tools::status::{self, Source};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

pub fn start(tool: &Tool, source: &Source) -> Result<(), &'static str> {
    start_with(tool, source, &[])
}

pub fn start_with(tool: &Tool, source: &Source, extra: &[&str]) -> Result<(), &'static str> {
    let Some(mut argv) = command(tool, source) else {
        return Err("tools_start_missing");
    };
    argv.extend(extra.iter().map(|arg| arg.to_string()));
    if tool.terminal {
        if !shell::terminal_available() {
            return Err("tools_start_no_terminal");
        }
        let line = argv.iter().map(|arg| shell::quote(arg)).collect::<Vec<_>>().join(" ");
        std::thread::spawn(move || shell::run_in_terminal(&line));
        return Ok(());
    }
    let mut command = Command::new(&argv[0]);
    if matches!(source, Source::Tarball(_)) {
        command.current_dir(status::tool_dir(tool));
    }
    let mut child = scale::keep_from(&mut command)
    .args(&argv[1..])
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .process_group(0)
    .spawn()
    .map_err(|_| "tools_start_failed")?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

pub fn command_line(tool: &Tool, source: &Source) -> Option<String> {
    let argv = command(tool, source)?;
    let line = argv.iter().map(|arg| shell::quote_if_needed(arg)).collect::<Vec<_>>().join(" ");
    if matches!(source, Source::Tarball(_)) {
        let dir = status::tool_dir(tool).display().to_string();
        return Some(format!("cd {} && {line}", shell::quote_if_needed(&dir)));
    }
    Some(line)
}

fn command(tool: &Tool, source: &Source) -> Option<Vec<String>> {
    match source {
        Source::AppImage(_) => {
            let mut argv = vec![status::appimage_path(tool).display().to_string()];
            argv.extend(tool.launch_args.split_whitespace().map(str::to_string));
            Some(argv)
        }
        Source::Tarball(_) => Some(vec![archive::start_path(tool).display().to_string()]),
        Source::Cargo(_) => Some(vec![cargo::binary_path(tool).display().to_string()]),
        Source::Built(_) => Some(vec![source::binary_path(tool).display().to_string()]),
        Source::External(path) => Some(vec![path.display().to_string()]),
        Source::Flatpak => Some(vec!["flatpak".into(), "run".into(), tool.flatpak_id.clone()]),
        Source::Steam => steam::launch_command(tool),
        Source::Aur(_) => status::binary(tool).or_else(|| package_binary(&tool.pkg)).map(|path| vec![path.display().to_string()]),
        _ => status::binary(tool).map(|path| vec![path.display().to_string()]),
    }
}

fn package_binary(package: &str) -> Option<PathBuf> {
    shell::run("pacman", &["-Qlq", package])
    .lines()
    .filter(|path| path.strip_prefix("/usr/bin/").is_some_and(|name| !name.is_empty()))
    .min_by_key(|path| path.len())
    .map(PathBuf::from)
}
