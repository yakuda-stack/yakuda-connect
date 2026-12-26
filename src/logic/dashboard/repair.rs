use crate::logic::config::wivrn_config;
use crate::logic::dashboard::known_errors::Fix;
use crate::logic::dashboard::server::PROC_NAME;
use crate::logic::install::{self, PackageHelper, wivrn_deb, wivrn_flatpak_only};
use crate::logic::system::{log, shell};
use std::fs;
use std::thread;
use std::time::{Duration, Instant};

const TCP_TABLES: [&str; 2] = ["/proc/net/tcp", "/proc/net/tcp6"];
const LISTENING: &str = "0A";
const COMPONENTS: [&str; 2] = ["WiVRn / Monado", "WiVRn Dashboard"];
const NOT_FOUND: &str = "=> not found";
const PORT_TIMEOUT: Duration = Duration::from_secs(5);
const TICK: Duration = Duration::from_millis(200);

#[derive(Clone, Debug, PartialEq)]
pub enum Plan {
    Terminal { command: String, builds: bool },
    Stop { pid: u32, name: String },
    AutoEncoder,
    NoTenBit,
}

pub fn plan(fix: Fix) -> Option<Plan> {
    match fix {
        Fix::Rebuild => {
            let helper = helper()?;
            let packages = install::packages_for(helper, Some(&COMPONENTS));
            let arch = helper.is_aur();
            let packages: Vec<&str> = packages.into_iter().filter(|name| !arch || (!name.starts_with("lib32-") && shell::run_ok("pacman", &["-Qq", name]))).collect();
            let foreign = arch && shell::run_ok("pacman", &["-Qmq", PROC_NAME]);
            let command = rebuild_command(helper, &packages, foreign)?;
            Some(Plan::Terminal { command, builds: foreign || helper == PackageHelper::Emerge })
        }
        Fix::Port => port_user(wivrn_config::port()).map(|(pid, name)| Plan::Stop { pid, name }),
        Fix::Encoder => (wivrn_config::encoder() != "auto").then_some(Plan::AutoEncoder),
        Fix::BitDepth => wivrn_config::net().bit10.then_some(Plan::NoTenBit),
        Fix::Nothing => None,
    }
}

fn helper() -> Option<PackageHelper> {
    if wivrn_flatpak_only() {
        return Some(PackageHelper::Flatpak);
    }
    let helpers = install::available_helpers();
    helpers.iter().find(|helper| **helper == PackageHelper::Paru).or_else(|| helpers.iter().find(|helper| **helper != PackageHelper::Flatpak)).copied()
}

pub fn run(plan: &Plan) -> bool {
    log::info(format!("Repair: {plan:?}"));
    match plan {
        Plan::Terminal { command, .. } => {
            shell::run_in_terminal(command);
            missing_libraries().is_empty()
        }
        Plan::Stop { pid, .. } => {
            shell::send_signal(*pid, "TERM");
            port_free(wivrn_config::port())
        }
        Plan::AutoEncoder => wivrn_config::set_encoder("auto", "").is_ok(),
        Plan::NoTenBit => wivrn_config::set_bit10(false).is_ok(),
    }
}

fn rebuild_command(helper: PackageHelper, packages: &[&str], foreign: bool) -> Option<String> {
    if packages.is_empty() {
        return None;
    }
    let list = packages.join(" ");
    match helper {
        aur if aur.is_aur() && !foreign => Some("sudo pacman -Syu".into()),
        PackageHelper::Trizen => Some(format!("trizen -S {list}")),
        aur if aur.is_aur() => Some(format!("{} -S --rebuild {list}", aur.name())),
        PackageHelper::Dnf => Some(format!("sudo dnf upgrade --refresh -y; sudo dnf reinstall -y {list}")),
        PackageHelper::Apt if packages == [wivrn_deb::PACKAGE] => Some(wivrn_deb::install_command()),
        PackageHelper::Apt => Some(format!("sudo apt-get update; sudo apt-get install --reinstall -y {list}")),
        PackageHelper::Emerge => Some(format!("sudo emerge --ask --oneshot {list}")),
        PackageHelper::Flatpak => Some(format!("flatpak update -y {list}")),
        _ => None,
    }
}

fn missing_libraries() -> Vec<String> {
    if wivrn_flatpak_only() {
        return Vec::new();
    }
    let Some(path) = shell::which(PROC_NAME) else {
        return vec![PROC_NAME.into()];
    };
    not_found(&shell::run("ldd", &[&path.to_string_lossy()]))
}

fn not_found(text: &str) -> Vec<String> {
    text.lines().filter(|line| line.contains(NOT_FOUND)).filter_map(|line| Some(line.split_whitespace().next()?.to_string())).collect()
}

fn port_free(port: u16) -> bool {
    let deadline = Instant::now() + PORT_TIMEOUT;
    while !listeners(port).is_empty() {
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(TICK);
    }
    true
}

fn listeners(port: u16) -> Vec<String> {
    TCP_TABLES
    .iter()
    .filter_map(|path| fs::read_to_string(path).ok())
    .flat_map(|text| text.lines().filter_map(|line| listener(line, port)).collect::<Vec<_>>())
    .collect()
}

fn listener(line: &str, port: u16) -> Option<String> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    let (_, local) = parts.get(1)?.rsplit_once(':')?;
    (*parts.get(3)? == LISTENING && local == format!("{port:04X}")).then(|| format!("socket:[{}]", parts.get(9).copied().unwrap_or_default()))
}

fn port_user(port: u16) -> Option<(u32, String)> {
    let sockets = listeners(port);
    if sockets.is_empty() {
        return None;
    }
    let pid = fs::read_dir("/proc").ok()?.flatten().filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok()).find(|pid| {
        fs::read_dir(format!("/proc/{pid}/fd"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| fs::read_link(entry.path()).ok())
        .any(|target| sockets.iter().any(|socket| target.to_string_lossy() == socket.as_str()))
    })?;
    let name = fs::read_to_string(format!("/proc/{pid}/comm")).ok()?.trim().to_string();
    Some((pid, name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn rebuilds_in_the_way_of_the_system() {
        let packages = ["wivrn-server", "wivrn-dashboard"];
        let command = |helper, foreign| rebuild_command(helper, &packages, foreign).unwrap_or_default();
        assert_eq!(command(PackageHelper::Paru, true), "paru -S --rebuild wivrn-server wivrn-dashboard");
        assert_eq!(command(PackageHelper::Paru, false), "sudo pacman -Syu");
        assert!(command(PackageHelper::Apt, false).ends_with("--reinstall -y wivrn-server wivrn-dashboard"));
        assert_eq!(rebuild_command(PackageHelper::Paru, &[], true), None);
    }

    #[test]
    fn lists_missing_libraries() {
        let text = "\tlibboost_iostreams.so.1.92.0 => not found\n\tlibc.so.6 => /usr/lib/libc.so.6 (0x1)\n";
        assert_eq!(not_found(text), ["libboost_iostreams.so.1.92.0"]);
    }

    #[test]
    fn finds_the_program_on_a_port() -> std::io::Result<()> {
        let socket = TcpListener::bind("127.0.0.1:0")?;
        let port = socket.local_addr()?.port();
        assert_eq!(port_user(port).map(|(pid, _)| pid), Some(std::process::id()));
        drop(socket);
        assert_eq!(port_user(port), None);
        Ok(())
    }
}
