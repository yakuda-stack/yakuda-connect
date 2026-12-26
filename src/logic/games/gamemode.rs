use crate::logic::install::distro::{self, Distro};
use crate::logic::install::{available_helpers, PackageHelper};
use crate::logic::system::shell::find_in_path;

const ARCH_PACKAGES: &str = "gamemode lib32-gamemode";
pub const GROUP_COMMAND: &str = "sudo usermod -aG gamemode \"$USER\"";

pub struct Way {
    pub name: String,
    pub command: String,
}

pub fn installed() -> bool {
    find_in_path("gamemoderun")
}

pub fn ways() -> Vec<Way> {
    let aur: Vec<&str> = available_helpers().iter().filter(|helper| helper.is_aur()).map(PackageHelper::name).collect();
    ways_for(distro::detect(), &aur, &find_in_path)
}

fn ways_for(distro: Distro, aur: &[&str], has: &dyn Fn(&str) -> bool) -> Vec<Way> {
    let way = |name: &str, command: String| Way { name: name.into(), command };
    let list = match distro {
        Distro::Arch | Distro::CachyOS => {
            let mut list = vec![("pacman", way("pacman", format!("sudo pacman -S --needed {ARCH_PACKAGES} && {GROUP_COMMAND}")))];
            list.extend(aur.iter().map(|name| (*name, way(&format!("AUR ({name})"), format!("{name} -S --needed {ARCH_PACKAGES} && {GROUP_COMMAND}")))));
            list
        }
        Distro::Fedora => vec![("dnf", way("dnf", "sudo dnf install gamemode".into()))],
        Distro::Debian => vec![("apt", way("apt", "sudo apt-get update; sudo apt-get install gamemode".into()))],
        Distro::Gentoo => vec![("emerge", way("emerge", "sudo emerge --ask games-util/gamemode".into()))],
        Distro::Other => vec![("zypper", way("zypper", "sudo zypper install gamemode".into()))],
        Distro::SteamOs => Vec::new(),
    };
    list.into_iter().filter(|(program, _)| has(program)).map(|(_, way)| way).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ways_per_system() {
        let names = |distro, aur: &[&str]| ways_for(distro, aur, &|name| name != "zypper").into_iter().map(|way| way.name).collect::<Vec<_>>();
        assert_eq!(names(Distro::CachyOS, &["paru"]), ["pacman", "AUR (paru)"]);
        assert_eq!(names(Distro::Debian, &[]), ["apt"]);
        assert_eq!(names(Distro::Fedora, &[]), ["dnf"]);
        assert!(names(Distro::SteamOs, &[]).is_empty());
        assert!(names(Distro::Other, &[]).is_empty());
    }
}
