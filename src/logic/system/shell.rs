use crate::logic::system::{log, scale};
use crate::logic::system::terminals::{self, Terminal};
use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(15);
const LONG_TIMEOUT: Duration = Duration::from_secs(600);
const TICK: Duration = Duration::from_millis(50);
const TOOL_DIRS: [&str; 4] = ["/usr/sbin", "/sbin", "/usr/bin", "/bin"];

pub const TERMINALS: &[(&str, &[&str])] = &[
    ("konsole", &["--separate", "-e"]),
    ("ptyxis", &["--standalone", "--"]),
    ("gnome-terminal", &["--wait", "--"]),
    ("kitty", &[]),
    ("foot", &[]),
    ("alacritty", &["-e"]),
    ("wezterm", &["start", "--always-new-process", "--"]),
    ("xfce4-terminal", &["--disable-server", "-x"]),
    ("tilix", &["--new-process", "-e"]),
    ("lxterminal", &["--no-remote", "-e"]),
    ("urxvt", &["-e"]),
    ("xterm", &["-e"]),
    ("velocitty", &["--new-window", "--"]),
    ("xdg-terminal-exec", &[]),
];

const RETURNS_AT_ONCE: [&str; 1] = ["velocitty"];
const WAIT_SCRIPT: &str = r#"file=$(mktemp) || exit 1
"$@" &
for _ in $(seq 150); do [ -s "$file" ] && break; sleep 0.1; done
pid=$(cat "$file"); rm -f "$file"
[ -n "$pid" ] || exit 1
trap 'kill -HUP -- "-$pid" 2>/dev/null' TERM
while kill -0 "$pid" 2>/dev/null; do sleep 0.3; done"#;
const NOTE_PID: &str = r#"echo $$ > "$0"; exec "$@""#;

// new : search programm all order of  $PATH
pub fn find_in_path(name: &str) -> bool {
    let Some(paths) = std::env::var_os("PATH") else {
        return false;
    };
    // split_paths trennt den PATH-String bei ":" in einzelne Ordner
    std::env::split_paths(&paths).any(|dir| dir.join(name).is_file())
}

pub fn which(name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH").unwrap_or_default();
    let local = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/bin");
    std::env::split_paths(&paths)
    .chain(std::iter::once(local))
    .map(|dir| dir.join(name))
    .find(|path| path.is_file())
}

pub fn system_tool(name: &str) -> Option<PathBuf> {
    which(name).or_else(|| TOOL_DIRS.iter().map(|dir| PathBuf::from(dir).join(name)).find(|path| path.is_file()))
}

pub fn program(name: &str) -> PathBuf {
    which(name).unwrap_or_else(|| PathBuf::from(name))
}

fn wait_timeout(child: &mut Child, timeout: Duration) -> Option<ExitStatus> {
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) if Instant::now() < deadline => thread::sleep(TICK),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

fn run_timeout(cmd: &str, args: &[&str], timeout: Duration) -> String {
    let Ok(mut child) = Command::new(program(cmd))
    .args(args)
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    .spawn()
    else {
        return String::new();
    };

    let stdout = child.stdout.take();
    let reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut out) = stdout {
            let _ = out.read_to_end(&mut bytes);
        }
        String::from_utf8_lossy(&bytes).to_string()
    });

    match wait_timeout(&mut child, timeout) {
        Some(status) => {
            log::debug(|| format!("{cmd} {}: {status}", args.join(" ")));
            reader.join().unwrap_or_default()
        }
        None => {
            log::warn(format!("{cmd}: no answer after {} s", timeout.as_secs()));
            String::new()
        }
    }
}

pub fn run(cmd: &str, args: &[&str]) -> String {
    run_timeout(cmd, args, DEFAULT_TIMEOUT)
}

pub fn run_long(cmd: &str, args: &[&str]) -> String {
    run_timeout(cmd, args, LONG_TIMEOUT)
}

pub fn run_ok(cmd: &str, args: &[&str]) -> bool {
    let Ok(mut child) = Command::new(program(cmd))
    .args(args)
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .spawn()
    else {
        return false;
    };
    wait_timeout(&mut child, DEFAULT_TIMEOUT).is_some_and(|status| status.success())
}

pub fn send_signal(pid: u32, signal: &str) -> bool {
    run_ok("kill", &["-s", signal, &pid.to_string()])
}

pub fn spawn_first(programs: &[(&str, &[&str])]) -> Option<String> { //start with yc UwU use my vrc avatar
    programs
    .iter()
    .filter(|(name, _)| find_in_path(name))
    .find(|(name, args)| Command::new(name).args(*args).spawn().is_ok())
    .map(|(name, _)| name.to_string())
}

pub fn quote(arg: &str) -> String {
    format!("'{}'", arg.replace('\'', "'\\''"))
}

pub fn quote_if_needed(arg: &str) -> String {
    let plain = !arg.is_empty() && arg.chars().all(|c| c.is_ascii_alphanumeric() || "-_.+/:@%=,".contains(c));
    if plain { arg.to_string() } else { quote(arg) }
}

pub fn open_url(url: &str) -> bool {
    let Ok(mut child) = Command::new("xdg-open")
    .arg(url)
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .spawn()
    else {
        return false;
    };
    thread::spawn(move || child.wait());
    true
}

pub fn terminal_available() -> bool {
    terminals::active().is_some()
}

pub fn terminal_command() -> Option<Command> {
    terminals::active().map(|terminal| command_for(&terminal))
}

fn command_for(terminal: &Terminal) -> Command {
    let flags: Vec<&str> = terminal.options.split_whitespace().collect();
    if terminal.own || RETURNS_AT_ONCE.contains(&terminal.name.as_str()) {
        waiting_command(&terminal.name, &flags)
    } else {
        plain_command(&terminal.name, &flags)
    }
}

pub fn try_terminal(terminal: &Terminal, text: &str) -> bool {
    let marker = std::env::temp_dir().join(format!("yakuda-terminal-{}", std::process::id()));
    let _ = std::fs::remove_file(&marker);
    let script = format!("touch {}; echo {}; read", quote(&marker.to_string_lossy()), quote(text));
    let started = command_for(terminal).args(["bash", "-c", &script]).status().is_ok();
    let works = started && marker.exists();
    let _ = std::fs::remove_file(marker);
    works
}

fn plain_command(name: &str, flags: &[&str]) -> Command {
    let mut command = Command::new(name);
    command.args(flags);
    scale::keep_from(&mut command);
    command
}

fn waiting_command(name: &str, flags: &[&str]) -> Command {
    let script = WAIT_SCRIPT.replace("\"$@\" &", &format!("setsid {} {} bash -c {} \"$file\" \"$@\" &", quote(name), flags.iter().map(|flag| quote_if_needed(flag)).collect::<Vec<_>>().join(" "), quote(NOTE_PID)));
    let mut command = Command::new("bash");
    command.args(["-c", &script, name]);
    scale::keep_from(&mut command);
    command
}

pub fn run_in_terminal(cmd: &str) -> bool {
    let Some(terminal) = terminals::active() else {
        return false;
    };
    let mut command = command_for(&terminal);

    log::info(format!("Terminal ({}): {cmd}", terminal.name));
    let script = format!("{}; echo; echo 'Done. Press Enter to close.'; read", cmd);

    command
    .args(["bash", "-c", &script])
    .status()
    .map(|s| s.success())
    .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn waits_for_a_terminal_that_returns_at_once() {
        let dir = std::env::temp_dir().join(format!("yakuda terminal {}", std::process::id()));
        fs::create_dir_all(&dir).unwrap_or_else(|err| panic!("{err}"));
        let terminal = dir.join("fake");
        fs::write(&terminal, "#!/bin/bash\n[ \"$1 $2\" = '--new-window --' ] || exit 1\nshift 2\nsetsid \"$@\" > /dev/null 2>&1 &\n").unwrap_or_else(|err| panic!("{err}"));
        fs::set_permissions(&terminal, fs::Permissions::from_mode(0o755)).unwrap_or_else(|err| panic!("{err}"));
        let done = dir.join("it's done");
        let script = format!("sleep 1; touch {}", quote(&done.to_string_lossy()));
        let status = waiting_command(&terminal.to_string_lossy(), &["--new-window", "--"]).args(["bash", "-c", &script]).status();
        assert!(status.is_ok_and(|status| status.success()) && done.exists());
        let _ = fs::remove_dir_all(dir);
    }
}
