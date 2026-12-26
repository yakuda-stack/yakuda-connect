use crate::logic::system::shell;
use std::fs;
use std::sync::OnceLock;

pub const PACKAGE: &str = "wivrn";
const RELEASES: &str = "https://github.com/yakuda-stack/wivrn-builds/releases";
const FILE: &str = "wivrn-debian13-amd64.deb";
const SUMS: &str = "SHA256SUMS";
const OS_RELEASE: &str = "/etc/os-release";
const CODENAME: &str = "trixie";
const OUR_MARK: &str = "-0yakuda";
const LIMIT: &str = "12";

static ACTIVE: OnceLock<bool> = OnceLock::new();

pub fn active() -> bool {
    *ACTIVE.get_or_init(|| std::env::consts::ARCH == "x86_64" && is_trixie(&fs::read_to_string(OS_RELEASE).unwrap_or_default()))
}

pub fn install_command() -> String {
    format!(
        "(set -e; command -v curl >/dev/null || {{ sudo apt-get update; sudo apt-get install -y curl; }}; D=$(mktemp -d); trap 'rm -rf \"$D\"' EXIT; chmod 755 \"$D\"; cd \"$D\"; curl -fL --retry 3 -O {RELEASES}/latest/download/{FILE} -O {RELEASES}/latest/download/{SUMS}; sha256sum -c {SUMS}; sudo apt-get update; sudo apt-get install -y --reinstall ./{FILE})"
    )
}

pub fn latest() -> Option<String> {
    let url = format!("{RELEASES}/latest");
    let target = shell::run("curl", &["-sSI", "-A", "yakuda-connect", "--max-time", LIMIT, "-o", "/dev/null", "-w", "%{redirect_url}", &url]);
    tag_version(&target)
}

pub fn short_version(version: &str) -> String {
    version.replace(OUR_MARK, "-")
}

pub fn new_version(installed: &str) -> Option<String> {
    if !installed.contains(OUR_MARK) {
        return None;
    }
    latest().filter(|latest| *latest != short_version(installed))
}

fn tag_version(url: &str) -> Option<String> {
    let (_, tag) = url.trim().rsplit_once("/tag/v")?;
    Some(tag.to_string()).filter(|tag| tag.starts_with(|c: char| c.is_ascii_digit()))
}

fn is_trixie(text: &str) -> bool {
    let value = |key: &str| text.lines().find_map(|line| Some(line.trim().strip_prefix(key)?.strip_prefix('=')?.trim_matches(['"', '\''])));
    value("DEBIAN_CODENAME") == Some(CODENAME) || (value("ID") == Some("debian") && value("VERSION_CODENAME") == Some(CODENAME))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn only_debian_13_and_lmde_7() {
        assert!(is_trixie("ID=linuxmint\nID_LIKE=debian\nVERSION_CODENAME=gigi\nDEBIAN_CODENAME=trixie\n"));
        assert!(is_trixie("ID=debian\nVERSION_CODENAME=\"trixie\"\n"));
        assert!(!is_trixie("ID=debian\nVERSION_CODENAME=bookworm\n"));
        assert!(!is_trixie("ID=linuxmint\nVERSION_CODENAME=zena\nUBUNTU_CODENAME=noble\n"));
        assert!(!is_trixie(""));
    }

    #[test]
    fn release_and_package_versions_match() {
        assert_eq!(tag_version("https://github.com/x/wivrn-builds/releases/tag/v26.11-1").as_deref(), Some("26.11-1"));
        assert_eq!(tag_version("https://github.com/x/wivrn-builds/releases"), None);
        assert_eq!(tag_version(""), None);
        assert_eq!(short_version("26.11-0yakuda1"), "26.11-1");
        assert_eq!(new_version("26.11-1"), None);
    }

    #[test]
    fn command_is_valid_bash() {
        assert!(Command::new("bash").args(["-n", "-c", &install_command()]).status().is_ok_and(|status| status.success()));
    }
}
