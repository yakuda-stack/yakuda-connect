use crate::logic::config::settings;
use crate::logic::install::distro;
use crate::logic::system::shell::find_in_path;

const ARCH_FLATPAK_KEY: &str = "arch_flatpak";

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PackageHelper {
    Yay,
    Paru,
    Pikaur,
    Trizen,
    Dnf,
    Apt,
    Emerge,
    Flatpak,
    Unknown,
}

impl PackageHelper {
    pub fn name(&self) -> &'static str {
        match self {
            PackageHelper::Yay => "yay",
            PackageHelper::Paru => "paru",
            PackageHelper::Pikaur => "pikaur",
            PackageHelper::Trizen => "trizen",
            PackageHelper::Dnf => "dnf",
            PackageHelper::Apt => "apt",
            PackageHelper::Emerge => "emerge",
            PackageHelper::Flatpak => "flatpak",
            PackageHelper::Unknown => "unknown",
        }
    }

    pub fn from_name(name: &str) -> PackageHelper {
        match name {
            "yay" => PackageHelper::Yay,
            "paru" => PackageHelper::Paru,
            "pikaur" => PackageHelper::Pikaur,
            "trizen" => PackageHelper::Trizen,
            "dnf" => PackageHelper::Dnf,
            "apt" => PackageHelper::Apt,
            "emerge" => PackageHelper::Emerge,
            "flatpak" => PackageHelper::Flatpak,
            _ => PackageHelper::Unknown,
        }
    }

    pub fn is_aur(&self) -> bool {
        matches!(self, PackageHelper::Yay | PackageHelper::Paru | PackageHelper::Pikaur | PackageHelper::Trizen)
    }
}

pub fn arch_family() -> bool {
    matches!(distro::detect(), distro::Distro::Arch | distro::Distro::CachyOS)
}

pub fn arch_flatpak_enabled() -> bool {
    settings::get(ARCH_FLATPAK_KEY).as_deref() == Some("true")
}

pub fn set_arch_flatpak(on: bool) {
    settings::set(ARCH_FLATPAK_KEY, if on { "true" } else { "false" });
}

pub fn available_helpers() -> Vec<PackageHelper> {
    let all = [
        PackageHelper::Yay,
        PackageHelper::Paru,
        PackageHelper::Pikaur,
        PackageHelper::Trizen,
        PackageHelper::Dnf,
        PackageHelper::Emerge,
        PackageHelper::Flatpak,
        PackageHelper::Apt,
    ];

    let current = distro::detect();
    let arch_flatpak = arch_family() && arch_flatpak_enabled();

    all.into_iter()
    .filter(|helper| {
        let allowed = distro::allows(current, *helper) || (arch_flatpak && *helper == PackageHelper::Flatpak);
        allowed && find_in_path(helper.name())
    })
    .collect()
}

pub fn aur_helper_missing() -> Option<distro::Distro> {
    if !arch_family() || available_helpers().iter().any(|h| h.is_aur()) {
        return None;
    }
    Some(distro::detect())
}
