use crate::logic::install::distro::{self, Distro};
use crate::logic::install::wivrn_deb;
use crate::logic::system::shell::find_in_path;
use std::fs;
use std::process::{Command, Stdio};
use std::sync::Mutex;

const DISTS: &str = "https://ppa.launchpadcontent.net/lvra/wivrn/ubuntu/dists";
const PACKAGE: &str = "Package: wivrn-dashboard";
const OS_RELEASE: &str = "/etc/os-release";
const LIMIT: &str = "15";
const APT_HELPER: &str = "/usr/lib/apt/apt-helper";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Support {
    Yes,
    No,
    Unknown,
}

static KNOWN: Mutex<Option<Support>> = Mutex::new(None);

pub fn known() -> Option<Support> {
    *KNOWN.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn wanted() -> bool {
    distro::detect() == Distro::Debian && find_in_path("apt") && matches!(known(), None | Some(Support::Unknown))
}

pub fn check() -> Support {
    let support = if wivrn_deb::active() { ask_builds() } else { ask(&codename()) };
    *KNOWN.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(support);
    support
}

pub fn codename() -> String {
    ubuntu_codename(&fs::read_to_string(OS_RELEASE).unwrap_or_default())
}

fn ubuntu_codename(text: &str) -> String {
    let value = |key: &str| {
        text.lines().find_map(|line| Some(line.trim().strip_prefix(key)?.strip_prefix('=')?.trim_matches(['"', '\'']).to_string()))
    };
    value("UBUNTU_CODENAME")
        .or_else(|| value("VERSION_CODENAME").filter(|_| value("ID").as_deref() == Some("ubuntu")))
        .filter(|name| name.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or_default()
}

fn ask_builds() -> Support {
    if !find_in_path("curl") || wivrn_deb::latest().is_some() { Support::Yes } else { Support::Unknown }
}

fn ask(codename: &str) -> Support {
    let arch = match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        _ => return Support::No,
    };
    if codename.is_empty() {
        return Support::No;
    }
    let url = format!("{DISTS}/{codename}/main/binary-{arch}/Packages.gz");
    if !find_in_path("curl") {
        return ask_with_apt(&url);
    }
    let Ok(answer) = Command::new("curl")
        .args(["-sSL", "-A", "yakuda-connect", "--max-time", LIMIT, "-w", "%{stderr}%{http_code}"])
        .arg(url)
        .output()
    else {
        return Support::Unknown;
    };
    let code = String::from_utf8_lossy(&answer.stderr).trim().to_string();
    judge(answer.status.success(), &code, || unpack(&answer.stdout))
}

fn ask_with_apt(url: &str) -> Support {
    let file = std::env::temp_dir().join(format!("yakuda-ppa-{}.gz", std::process::id()));
    let Ok(answer) = Command::new(APT_HELPER).env("LC_ALL", "C").arg("download-file").arg(url).arg(&file).output() else {
        return Support::Unknown;
    };
    let text = String::from_utf8_lossy(&answer.stdout).to_string() + &String::from_utf8_lossy(&answer.stderr);
    let code = if answer.status.success() { "200" } else if text.contains("404") { "404" } else { "" };
    let support = judge(answer.status.success(), code, || unpack(&fs::read(&file).ok()?));
    let _ = fs::remove_file(file);
    support
}

fn judge(loaded: bool, code: &str, packages: impl FnOnce() -> Option<String>) -> Support {
    match code {
        "404" => Support::No,
        "200" if loaded => match packages() {
            Some(text) if text.lines().any(|line| line.trim() == PACKAGE) => Support::Yes,
            Some(_) => Support::No,
            None => Support::Unknown,
        },
        _ => Support::Unknown,
    }
}

fn unpack(data: &[u8]) -> Option<String> {
    use std::io::Write;
    let mut child = Command::new("gzip").arg("-dc").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut input = child.stdin.take()?;
    let data = data.to_vec();
    let writer = std::thread::spawn(move || input.write_all(&data));
    let answer = child.wait_with_output().ok()?;
    let _ = writer.join();
    answer.status.success().then(|| String::from_utf8_lossy(&answer.stdout).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mint_counts_as_its_ubuntu() {
        assert_eq!(ubuntu_codename("ID=linuxmint\nID_LIKE=\"ubuntu debian\"\nVERSION_CODENAME=zena\nUBUNTU_CODENAME=noble\n"), "noble");
        assert_eq!(ubuntu_codename("ID=ubuntu\nVERSION_CODENAME=\"resolute\"\n"), "resolute");
        assert_eq!(ubuntu_codename("ID=debian\nVERSION_CODENAME=trixie\n"), "");
        assert_eq!(ubuntu_codename("ID=ubuntu\nVERSION_CODENAME=../x\n"), "");
    }

    #[test]
    fn only_a_real_package_counts() {
        let list = |text: &str| Some(text.to_string());
        assert_eq!(judge(true, "200", || list("Package: wivrn-server\n\nPackage: wivrn-dashboard\nVersion: 26.9")), Support::Yes);
        assert_eq!(judge(true, "200", || list("")), Support::No);
        assert_eq!(judge(true, "404", || None), Support::No);
        assert_eq!(judge(true, "503", || None), Support::Unknown);
        assert_eq!(judge(false, "000", || None), Support::Unknown);
    }
}
