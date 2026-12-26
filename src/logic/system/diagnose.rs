use crate::logic::dashboard::adb_doctor::{self, AdbState};
use crate::logic::install::wivrn_apk;
use crate::logic::performance::firewall;
use crate::logic::performance::runtime::{self, Runtime};
use crate::logic::system::{gpu, log, shell};
use std::fs;
use std::path::Path;

const PROGRAM: &str = "yakuda-connect";
const PACKAGE: &str = "org.meumeu.wivrn";
const UNKNOWN: &str = "(unknown)";
const BUFFERS: [&str; 2] = ["rmem_max", "wmem_max"];

type Rows = Vec<(&'static str, String)>;

pub fn report(with_log: bool) -> String {
    let mut parts = vec![format!(
        "{PROGRAM} diagnostics\n{}\nApp version : v{} (Rust)\nDate        : {}\n",
        "=".repeat(64),
        env!("CARGO_PKG_VERSION"),
        log::now()
    )];
    for (title, rows) in [("System", system()), ("GPU", graphics()), ("WiVRn", wivrn()), ("adb", adb()), ("Network", network())] {
        parts.push(section(title, &rows));
    }
    if with_log {
        let line = "-".repeat(64);
        parts.push(format!("{line}\nlog tail:\n{line}\n{}", log::tail()));
    }
    redact(&parts.join("\n"))
}

pub fn redact(text: &str) -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    let user = std::env::var("USER").ok().filter(|user| !user.is_empty()).or_else(|| home.rsplit('/').next().map(str::to_string)).unwrap_or_default();
    hide(text, &home, &user)
}

fn section(title: &str, rows: &Rows) -> String {
    let width = rows.iter().map(|(label, _)| label.len()).max().unwrap_or(0);
    let lines: String = rows.iter().map(|(label, value)| format!("  {label:<width$} : {}\n", if value.is_empty() { UNKNOWN } else { value })).collect();
    format!("[{title}]\n{lines}")
}

fn system() -> Rows {
    let variable = |name: &str| std::env::var(name).unwrap_or_else(|_| "?".to_string());
    vec![
        ("Kernel", shell::run("uname", &["-srm"]).trim().to_string()),
        ("Distro", distro()),
        ("Desktop", format!("{} ({})", variable("XDG_CURRENT_DESKTOP"), variable("XDG_SESSION_TYPE"))),
        ("Flatpak", yes(Path::new("/.flatpak-info").exists())),
        ("AppImage", yes(std::env::var_os("APPIMAGE").is_some())),
    ]
}

pub fn distro() -> String {
    let text = fs::read_to_string("/etc/os-release").unwrap_or_default();
    text.lines().find_map(|line| line.strip_prefix("PRETTY_NAME=")).unwrap_or_default().trim_matches('"').to_string()
}

fn graphics() -> Rows {
    let names: Vec<String> = gpu::detect().into_iter().map(|gpu| gpu.name).collect();
    vec![("GPU", names.join(" | ")), ("DRI_PRIME", std::env::var("DRI_PRIME").unwrap_or_else(|_| "-".to_string()))]
}

fn wivrn() -> Rows {
    let server = wivrn_apk::server_version();
    let binary = shell::which("wivrn-server").map_or_else(|| "-".to_string(), |path| path.display().to_string());
    let active = match runtime::active() {
        Runtime::Wivrn => "WiVRn",
        Runtime::SteamVr => "SteamVR",
        Runtime::Other => "other",
        Runtime::None => "none",
    };
    let mut rows = vec![("Server", version(server)), ("Server binary", binary), ("OpenXR runtime", active.to_string())];
    let Some(serial) = wivrn_apk::ready_serial() else {
        rows.push(("Headset", "not reachable via adb".to_string()));
        return rows;
    };
    let packages = shell::run("adb", &["-s", &serial, "shell", "pm", "list", "packages", PACKAGE]);
    let package = packages.lines().find_map(|line| line.trim().strip_prefix("package:")).unwrap_or_default().to_string();
    let details = if package.is_empty() { String::new() } else { shell::run("adb", &["-s", &serial, "shell", "dumpsys", "package", &package]) };
    let client = details.split_whitespace().find_map(|word| word.strip_prefix("versionName=")).unwrap_or_default().to_string();
    let fits = match (server, wivrn_apk::version_key(&client)) {
        (Some(server), Some(client)) if server == client => "yes",
        (Some(_), Some(_)) => "NO, client and server do not fit together",
        _ => "unknown",
    };
    rows.extend([("Headset package", package), ("Headset client", client), ("Versions match", fits.to_string())]);
    rows
}

fn adb() -> Rows {
    let probe = adb_doctor::probe();
    let state = match probe.state {
        AdbState::Ok => "ok",
        AdbState::NoAdb => "adb is missing",
        AdbState::Mismatch => "client and server do not match",
        AdbState::Unauthorized => "unauthorized",
        AdbState::NoPermission => "no permission",
        AdbState::Offline => "offline",
        AdbState::NoDevice => "no device",
    };
    let client = shell::run("adb", &["--version"]).lines().next().unwrap_or_default().to_string();
    let mut rows = vec![("adb client", client), ("adb state", state.to_string()), ("MTP session open", yes(probe.mtp_busy))];
    if let Some((old, new)) = probe.updated {
        rows.push(("Updated since OK", format!("{old} -> {new}")));
    }
    rows
}

fn network() -> Rows {
    let name = firewall::detect().name();
    let value = |key: &str| fs::read_to_string(format!("/proc/sys/net/core/{key}")).unwrap_or_default().trim().to_string();
    let mut rows = vec![("Firewall", if name.is_empty() { "none".to_string() } else { name.to_string() })];
    rows.extend(BUFFERS.map(|key| (key, value(key))));
    rows
}

fn version(key: Option<(u32, u32)>) -> String {
    key.map(|(major, minor)| format!("{major}.{minor}")).unwrap_or_default()
}

fn yes(on: bool) -> String {
    if on { "yes" } else { "no" }.to_string()
}

fn hide(text: &str, home: &str, user: &str) -> String {
    let mut text = if home.len() > 1 { text.replace(home, "~") } else { text.to_string() };
    if user.chars().count() < 3 {
        return text;
    }
    let lower = text.to_ascii_lowercase();
    let name = user.to_ascii_lowercase();
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let found: Vec<usize> = lower.match_indices(&name).map(|(start, _)| start).collect();
    for start in found.into_iter().rev() {
        let end = start + name.len();
        let inside = lower[..start].chars().next_back().is_some_and(is_word) || lower[end..].chars().next().is_some_and(is_word);
        let own = PROGRAM.match_indices(&name).any(|(at, _)| start >= at && lower.get(start - at..start - at + PROGRAM.len()) == Some(PROGRAM));
        if !inside && !own {
            text.replace_range(start..end, "<user>");
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_home_and_user_but_not_the_program() {
        let text = "yakuda-connect /home/yakuda/.cache/yakuda-connect-rust/app.log /run/media/yakuda/Spiele Yakuda yakudas";
        assert_eq!(hide(text, "/home/yakuda", "yakuda"), "yakuda-connect ~/.cache/yakuda-connect-rust/app.log /run/media/<user>/Spiele <user> yakudas");
        assert_eq!(hide("vr /home/vr/x", "/home/vr", "vr"), "vr ~/x");
        assert_eq!(hide("Größe für max", "/", "max"), "Größe für <user>");
    }

    #[test]
    fn labels_are_aligned() {
        let rows = vec![("A", "1".to_string()), ("Long", String::new())];
        assert_eq!(section("Test", &rows), "[Test]\n  A    : 1\n  Long : (unknown)\n");
    }
}
