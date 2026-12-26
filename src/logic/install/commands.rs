use crate::logic::install::distro::Distro;
use crate::logic::install::helpers::PackageHelper;
use crate::logic::install::wivrn_deb;
use crate::logic::system::shell;
use std::path::Path;

const APT_PPA: &str = "ppa:lvra/wivrn";
const APT_SERVER: &str = "wivrn-server";
const NO_LOGIN_START: &str = "sudo systemctl --global disable wivrn.service";

const SOFTWARE_CENTERS: &[(&str, &[&str])] = &[
    ("gnome-software", &["--mode=updates"]),
    ("plasma-discover", &["--mode", "update"]),
    ("dnfdragora", &[]),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    Install,
    Update,
    Remove,
}

pub fn guru_enabled() -> bool {
    let conf = Path::new("/etc/portage/repos.conf");
    let texts: Vec<String> = if conf.is_dir() {
        std::fs::read_dir(conf)
        .map(|dir| {
            dir.filter_map(|e| e.ok())
            .filter_map(|e| std::fs::read_to_string(e.path()).ok())
            .collect()
        })
        .unwrap_or_default()
    } else {
        std::fs::read_to_string(conf).into_iter().collect()
    };
    texts.iter().any(|text| text.contains("[guru]"))
}

pub fn apt_ppa_added() -> bool {
    let Ok(entries) = std::fs::read_dir("/etc/apt/sources.list.d") else {
        return false;
    };
    entries
    .filter_map(|e| e.ok())
    .any(|e| is_ppa_file(&e.file_name().to_string_lossy()))
}

fn is_ppa_file(name: &str) -> bool {
    name.contains("lvra-ubuntu-wivrn") || name.starts_with("lvra-wivrn")
}

pub fn with_curl(command: Option<String>) -> String {
    let curl = "sudo apt-get update; sudo apt-get install -y curl".to_string();
    command.map_or_else(|| curl.clone(), |command| format!("{curl}; {command}"))
}

fn apt_install_command(list: &str) -> String {
    let mut install = format!("sudo apt-get update; sudo apt-get install -y {}", list);
    if list.split_whitespace().any(|name| name == APT_SERVER) {
        install = format!("{install} && {NO_LOGIN_START}");
    }
    if apt_ppa_added() {
        return install;
    }
    format!(
        "command -v add-apt-repository >/dev/null || sudo apt-get install -y software-properties-common; if sudo add-apt-repository -y {}; then {}; fi",
        APT_PPA, install
    )
}

fn emerge_install_command(list: &str) -> String {
    let keywords = format!(
        r#"K=/etc/portage/package.accept_keywords; if [ -f "$K" ]; then F="$K"; else sudo mkdir -p "$K"; F="$K/yakuda-connect"; fi; for p in {}; do grep -qsxF "$p ~amd64" "$F" || echo "$p ~amd64" | sudo tee -a "$F" >/dev/null; done"#,
        list
    );
    let install = format!("{}; sudo emerge --ask --noreplace {}", keywords, list);
    if guru_enabled() {
        return install;
    }
    format!(
        "command -v git >/dev/null || sudo emerge --ask --noreplace dev-vcs/git; eselect repository list >/dev/null 2>&1 || sudo emerge --ask --noreplace app-eselect/eselect-repository; if sudo eselect repository enable guru && sudo emaint sync --repo guru; then {}; fi",
        install
    )
}

pub fn aur_helper_command(distro: Distro) -> &'static str {
    match distro {
        Distro::CachyOS => "sudo pacman -S --needed paru",
        _ => "tmp=$(mktemp -d) && cd \"$tmp\" && sudo pacman -S --needed base-devel git && git clone https://aur.archlinux.org/paru-bin.git && cd paru-bin && makepkg -si; cd /; [ -n \"$tmp\" ] && rm -rf \"$tmp\"",
    }
}

pub fn open_software_center() -> Option<String> {
    shell::spawn_first(SOFTWARE_CENTERS)
}

pub fn command_for(helper: PackageHelper, action: Action, packages: &[&str]) -> Option<String> {
    if packages.is_empty() {
        return None;
    }
    let list = packages.join(" ");

    match (helper, action) {
        (h, Action::Install) if h.is_aur() => Some(format!("{} -S --needed {}", h.name(), list)),
        (h, Action::Update) if h.is_aur() => Some(format!("{} -S {}", h.name(), list)),
        (h, Action::Remove) if h.is_aur() => Some(format!("{} -Rns {}", h.name(), list)),
        (PackageHelper::Dnf, Action::Install) => Some(format!("sudo dnf install -y {}", list)),
        (PackageHelper::Dnf, Action::Update) => Some(format!("sudo dnf upgrade --refresh {}", list)),
        (PackageHelper::Dnf, Action::Remove) => Some(format!("sudo dnf remove {}", list)),
        (PackageHelper::Apt, Action::Install | Action::Update) if packages == [wivrn_deb::PACKAGE] => Some(wivrn_deb::install_command()),
        (PackageHelper::Apt, Action::Install) => Some(apt_install_command(&list)),
        (PackageHelper::Apt, Action::Update) => Some(format!("sudo apt-get update; sudo apt-get install --only-upgrade -y {}", list)),
        (PackageHelper::Apt, Action::Remove) => Some(format!("sudo apt-get remove {}", list)),
        (PackageHelper::Emerge, Action::Install) => Some(emerge_install_command(&list)),
        (PackageHelper::Emerge, Action::Update) => Some(format!("sudo emerge --ask --oneshot --update {}", list)),
        (PackageHelper::Emerge, Action::Remove) => Some(format!("sudo emerge --ask --depclean {}", list)),
        (PackageHelper::Flatpak, Action::Install) => Some(format!(
            "flatpak remote-add --user --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo; flatpak install --user -y flathub {}",
            list
        )),
        (PackageHelper::Flatpak, Action::Update) => Some(format!("flatpak update -y {}", list)),
        (PackageHelper::Flatpak, Action::Remove) => Some(format!("flatpak uninstall -y {}", list)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn server_from_the_ppa_does_not_start_at_login() {
        assert!(apt_install_command("wivrn-server wivrn-dashboard").contains(NO_LOGIN_START));
        assert!(!apt_install_command("adb").contains(NO_LOGIN_START));
        assert!(Command::new("bash").args(["-n", "-c", &apt_install_command("wivrn-server")]).status().is_ok_and(|status| status.success()));
    }

    #[test]
    fn finds_the_source_on_ubuntu_and_mint() {
        assert!(is_ppa_file("lvra-ubuntu-wivrn-resolute.sources"));
        assert!(is_ppa_file("lvra-wivrn-resolute.list"));
        assert!(!is_ppa_file("lvra-ubuntu-other.list"));
    }
}
