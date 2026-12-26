use crate::logic::install::distro::{self, Distro};
use crate::logic::system::shell;
use std::fs;
use std::path::{Path, PathBuf};

const GROUP: &str = "realtime";
const ARCH_PACKAGE: &str = "realtime-privileges";
const FEDORA_PACKAGE: &str = "realtime-setup";
const SERVER: &str = "wivrn-server";
const CAP_TOOLS: [&str; 2] = ["setcap", "getcap"];
const FIXED_INSTALLS: [&str; 3] = ["/nix/store", "/flatpak/", "/.var/app/"];
const OSTREE: &str = "/run/ostree-booted";
const LIMITS_CONF: &str = "/etc/security/limits.conf";
const LIMITS_DIR: &str = "/etc/security/limits.d";
const LIMITS_FILE: &str = "/etc/security/limits.d/99-yakuda-connect-realtime.conf";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Realtime {
    Ok,
    Setup,
    Relogin,
    Ignored,
    Unsupported,
}

pub fn well_tested() -> bool {
    matches!(distro::detect(), Distro::Arch | Distro::CachyOS)
}

pub fn binary() -> Option<String> {
    let path = fs::canonicalize(shell::which(SERVER)?).ok()?.display().to_string();
    let fixed = FIXED_INSTALLS.iter().any(|part| path.contains(part)) || Path::new(OSTREE).exists();
    (!fixed && (has_cap_tools() || cap_install(distro::detect()).is_some())).then_some(path)
}

pub fn is_set(binary: &str) -> bool {
    shell::system_tool("getcap").is_some_and(|getcap| shell::run(&getcap.display().to_string(), &[binary]).to_lowercase().contains("cap_sys_nice"))
}

pub fn script(binary: &str) -> Option<String> {
    match shell::system_tool("setcap").filter(|_| has_cap_tools()) {
        Some(setcap) => Some(format!("{} cap_sys_nice+ep {}", shell::quote(&setcap.display().to_string()), shell::quote(binary))),
        None => Some(format!("{} && setcap cap_sys_nice+ep {}", cap_install(distro::detect())?, shell::quote(binary))),
    }
}

pub fn realtime() -> Realtime {
    if allows_realtime(&fs::read_to_string("/proc/self/limits").unwrap_or_default()) {
        return Realtime::Ok;
    }
    let group = shell::run("getent", &["group", GROUP]);
    let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
    let supported = realtime_script_for(distro::detect(), "", true).is_some();
    judge(has_member(&group, &user()) && limits_exist(), logged_in_with(&group, &status), supported)
}

pub fn realtime_script() -> Option<String> {
    realtime_script_for(distro::detect(), &user(), has_cap_tools())
}

fn judge(ready: bool, logged_in: bool, supported: bool) -> Realtime {
    match (ready, logged_in, supported) {
        (true, true, _) => Realtime::Ignored,
        (true, false, _) => Realtime::Relogin,
        (false, _, true) => Realtime::Setup,
        (false, _, false) => Realtime::Unsupported,
    }
}

fn realtime_script_for(distro: Distro, user: &str, has_cap_tools: bool) -> Option<String> {
    let mut steps = Vec::new();
    match distro {
        Distro::Arch | Distro::CachyOS => steps.push(install(distro, &[ARCH_PACKAGE])?),
        Distro::Fedora => steps.push(install(distro, &[FEDORA_PACKAGE])?),
        Distro::Debian | Distro::Gentoo => steps.push(own_limits()),
        Distro::SteamOs | Distro::Other => return None,
    }
    if !has_cap_tools {
        steps.extend(cap_install(distro));
    }
    steps.push(format!("usermod -aG {GROUP} {}", shell::quote_if_needed(user)));
    Some(steps.join(" && "))
}

fn own_limits() -> String {
    let lines = [
        "# Angelegt von yakuda-connect.".to_string(),
        "# Echtzeit-Rechte fuer die VR-Prioritaet von WiVRn.".to_string(),
        format!("# Entfernen mit:  sudo rm {LIMITS_FILE}"),
        format!("@{GROUP} - rtprio 98"),
        format!("@{GROUP} - memlock unlimited"),
        format!("@{GROUP} - nice -11"),
    ];
    let quoted: Vec<String> = lines.iter().map(|line| shell::quote(line)).collect();
    format!(
        "groupadd -r -f {GROUP} && mkdir -p {LIMITS_DIR} && printf '%s\\n' {} > {LIMITS_FILE} && chmod 0644 {LIMITS_FILE}",
        quoted.join(" ")
    )
}

fn cap_install(distro: Distro) -> Option<String> {
    install(distro, &[if distro == Distro::Debian { "libcap2-bin" } else { "libcap" }])
}

fn install(distro: Distro, packages: &[&str]) -> Option<String> {
    let command = match distro {
        Distro::Arch | Distro::CachyOS => "pacman -S --needed --noconfirm",
        Distro::Fedora => "dnf install -y",
        Distro::Debian => "DEBIAN_FRONTEND=noninteractive apt-get install -y",
        _ => return None,
    };
    Some(format!("{command} {}", packages.join(" ")))
}

fn has_cap_tools() -> bool {
    CAP_TOOLS.iter().all(|name| shell::system_tool(name).is_some())
}

fn limits_exist() -> bool {
    let files = fs::read_dir(LIMITS_DIR).into_iter().flatten().flatten().map(|entry| entry.path());
    files.chain([PathBuf::from(LIMITS_CONF)]).any(|path| gives_realtime(&fs::read_to_string(path).unwrap_or_default()))
}

fn gives_realtime(limits: &str) -> bool {
    limits.lines().any(|line| {
        let words: Vec<&str> = line.split_whitespace().collect();
        words.first().is_some_and(|who| who.strip_prefix('@') == Some(GROUP)) && words.get(2) == Some(&"rtprio")
    })
}

fn user() -> String {
    shell::run("id", &["-un"]).trim().to_string()
}

fn allows_realtime(limits: &str) -> bool {
    limits
        .lines()
        .find_map(|line| line.strip_prefix("Max realtime priority"))
        .and_then(|rest| rest.split_whitespace().next())
        .is_some_and(|soft| soft != "0")
}

fn has_member(group: &str, user: &str) -> bool {
    !user.is_empty() && group.trim().rsplit(':').next().is_some_and(|members| members.split(',').any(|name| name == user))
}

fn logged_in_with(group: &str, status: &str) -> bool {
    let Some(id) = group.split(':').nth(2) else {
        return false;
    };
    status.lines().find_map(|line| line.strip_prefix("Groups:")).is_some_and(|groups| groups.split_whitespace().any(|group| group == id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_realtime_limit() {
        assert!(!allows_realtime("Max nice priority         0                    0\nMax realtime priority     0                    0\n"));
        assert!(allows_realtime("Max realtime priority     98                   98\n"));
        assert!(allows_realtime("Max realtime priority     unlimited            unlimited\n"));
    }

    #[test]
    fn every_system_gets_its_own_commands() {
        let script = |distro, tools| realtime_script_for(distro, "yakuda", tools);
        assert_eq!(
            script(Distro::Arch, true).as_deref(),
            Some("pacman -S --needed --noconfirm realtime-privileges && usermod -aG realtime yakuda")
        );
        assert_eq!(script(Distro::Fedora, true).as_deref(), Some("dnf install -y realtime-setup && usermod -aG realtime yakuda"));
        let debian = script(Distro::Debian, false).unwrap();
        assert!(debian.starts_with("groupadd -r -f realtime && "));
        assert!(debian.contains("apt-get install -y libcap2-bin && usermod -aG realtime yakuda"));
        assert!(script(Distro::Gentoo, true).unwrap().starts_with("groupadd"));
        assert!(script(Distro::SteamOs, true).is_none());
        assert!(script(Distro::Other, true).is_none());
    }

    #[test]
    fn notices_when_the_login_ignores_the_rights() {
        let group = "realtime:x:961:yakuda\n";
        assert!(logged_in_with(group, "Name:\tx\nGroups:\t10 961 1000 \n"));
        assert!(!logged_in_with(group, "Groups:\t10 1000 \n"));
        assert!(!logged_in_with("", "Groups:\t10 1000 \n"));
        assert_eq!(judge(true, true, true), Realtime::Ignored);
        assert_eq!(judge(true, false, true), Realtime::Relogin);
        assert_eq!(judge(false, true, true), Realtime::Setup);
        assert_eq!(judge(false, false, false), Realtime::Unsupported);
    }

    #[test]
    fn the_group_alone_is_not_enough() {
        assert!(gives_realtime("# x\n@realtime - rtprio 98\n"));
        assert!(!gives_realtime("#@realtime - rtprio 98\n@audio - rtprio 95\n@realtime - memlock unlimited\n"));
    }

    #[test]
    fn finds_the_user_in_the_group() {
        assert!(has_member("realtime:x:961:anna,yakuda\n", "yakuda"));
        assert!(!has_member("realtime:x:961:\n", "yakuda"));
        assert!(!has_member("", "yakuda"));
        assert!(!has_member("realtime:x:961:\n", ""));
    }
}
