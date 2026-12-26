use crate::logic::install::PackageHelper;
use crate::logic::system::shell::find_in_path;
use std::path::Path;

const OSTREE: &str = "/run/ostree-booted";

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Distro {
    SteamOs,
    Arch,
    CachyOS,//best gaming distro biatch UwU
    Fedora,
    Gentoo,
    Debian,
    Other,
}

fn os_release_ids() -> (String, String) {
    let text = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let mut id = String::new();
    let mut id_like = String::new();

    for line in text.lines() {
        let line = line.trim().to_lowercase();
        if let Some(value) = line.strip_prefix("id=") {
            id = value.trim_matches('"').to_string();
        } else if let Some(value) = line.strip_prefix("id_like=") {
            id_like = value.trim_matches('"').to_string();
        }
    }
    (id, id_like)
}

pub fn detect() -> Distro {
    let (id, id_like) = os_release_ids();
    decide(&id, &id_like, Path::new(OSTREE).exists())
}

fn decide(id: &str, id_like: &str, read_only: bool) -> Distro {
    let is = |name: &str| id == name || id_like.split_whitespace().any(|word| word == name);

    if id == "steamos" || id == "chimeraos" || read_only {
        Distro::SteamOs
    } else if id == "cachyos" {
        Distro::CachyOS
    } else if is("arch") || find_in_path("pacman") {
        Distro::Arch
    } else if is("fedora") || is("rhel") || find_in_path("dnf") {
        Distro::Fedora
    } else if is("gentoo") || find_in_path("emerge") {
        Distro::Gentoo
    } else if is("debian") || is("ubuntu") || find_in_path("apt") {
        Distro::Debian
    } else {
        Distro::Other
    }
}

pub fn allows(distro: Distro, helper: PackageHelper) -> bool {
    match distro {
        Distro::SteamOs => helper == PackageHelper::Flatpak,
        Distro::Arch | Distro::CachyOS => helper.is_aur(),
        Distro::Fedora => helper == PackageHelper::Dnf,
        Distro::Gentoo => matches!(helper, PackageHelper::Emerge | PackageHelper::Flatpak),
        Distro::Debian => matches!(helper, PackageHelper::Apt | PackageHelper::Flatpak),
        Distro::Other => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_only_systems_only_get_flatpak() {
        let bazzite = decide("bazzite", "fedora", true);
        assert!(allows(bazzite, PackageHelper::Flatpak) && !allows(bazzite, PackageHelper::Dnf));
        assert_eq!(decide("fedora", "", true), Distro::SteamOs);
        assert_eq!(decide("steamos", "arch", false), Distro::SteamOs);
        assert_eq!(decide("cachyos", "arch", false), Distro::CachyOS);
    }
}
