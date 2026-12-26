use crate::logic::install::helpers::PackageHelper;
use crate::logic::install::{opencomposite_gitlab, wivrn_deb, xrizer_github};
use crate::logic::system::shell::{find_in_path, run, run_long};
use std::collections::HashMap;
use std::path::Path;

pub const WIVRN_FLATPAK_ID: &str = "io.github.wivrn.wivrn";
pub const XRIZER_NAME: &str = "xrizer";
pub const OPENCOMPOSITE_NAME: &str = "opencomposite";

struct Component {
    name: &'static str,
    packages: &'static [&'static str],
}

pub struct ComponentState {
    pub name: &'static str,
    pub packages: &'static [&'static str],
    pub installed: bool,
    pub version: String,
    pub new_version: String,
}

fn exists(path: &str) -> bool {
    Path::new(path).exists()
}

pub fn wivrn_flatpak_installed() -> bool {
    let system = format!("/var/lib/flatpak/app/{}", WIVRN_FLATPAK_ID);

    let home = std::env::var("HOME").unwrap_or_default();
    let user = format!("{}/.local/share/flatpak/app/{}", home, WIVRN_FLATPAK_ID);

    exists(&system) || exists(&user)
}

pub fn wivrn_flatpak_only() -> bool {
    wivrn_flatpak_installed() && !find_in_path("wivrn-server")
}

pub fn xrizer_from_github(helper: PackageHelper) -> bool {
    matches!(helper, PackageHelper::Dnf | PackageHelper::Apt)
}

pub fn opencomposite_from_gitlab(helper: PackageHelper) -> bool {
    helper == PackageHelper::Apt
}

fn components_for(helper: PackageHelper) -> Vec<Component> {
    match helper {
        h if h.is_aur() => vec![
            Component { name: "WiVRn / Monado", packages: &["wivrn-server", "lib32-wivrn-server"] },
            Component { name: "WiVRn Dashboard", packages: &["wivrn-dashboard"] },
            Component { name: "xrizer", packages: &["xrizer", "xrizer-common"] },
            Component { name: "opencomposite", packages: &["opencomposite-git"] },
        ],
        PackageHelper::Dnf => vec![
            Component { name: "WiVRn / Monado", packages: &["wivrn"] },
            Component { name: "opencomposite", packages: &["opencomposite"] },
        ],
        PackageHelper::Apt if wivrn_deb::active() => vec![
            Component { name: "WiVRn / Monado", packages: &[wivrn_deb::PACKAGE] },
        ],
        PackageHelper::Apt => vec![
            Component { name: "WiVRn / Monado", packages: &["wivrn-server", "wivrn-dashboard"] },
        ],
        PackageHelper::Emerge => vec![
            Component { name: "WiVRn / Monado", packages: &["media-libs/wivrn"] },
            Component { name: "xrizer", packages: &["media-libs/xrizer"] },
            Component { name: "opencomposite", packages: &["media-libs/opencomposite"] },
        ],
        PackageHelper::Flatpak => vec![
            Component { name: "WiVRn / Monado", packages: &[WIVRN_FLATPAK_ID] },
        ],
        _ => vec![],
    }
}

pub fn packages_for(helper: PackageHelper, names: Option<&[&str]>) -> Vec<&'static str> {
    components_for(helper)
    .into_iter()
    .filter(|comp| names.is_none_or(|list| list.contains(&comp.name)))
    .flat_map(|comp| comp.packages.iter().copied())
    .collect()
}

fn parse_pairs(text: &str, value_column: usize) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in text.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if let Some(name) = parts.first() {
            let value = parts.get(value_column).unwrap_or(&"?");
            map.insert(name.to_string(), value.to_string());
        }
    }
    map
}

fn parse_dpkg(text: &str) -> HashMap<String, String> {
    text.lines()
    .filter(|line| line.starts_with("ii"))
    .filter_map(|line| {
        let mut parts = line.split_whitespace().skip(1);
        Some((parts.next()?.to_string(), parts.next()?.to_string()))
    })
    .collect()
}

fn parse_apt_upgradable(text: &str) -> HashMap<String, String> {
    text.lines()
    .filter_map(|line| {
        let (name, rest) = line.split_once('/')?;
        Some((name.to_string(), rest.split_whitespace().nth(1)?.to_string()))
    })
    .collect()
}

fn split_gentoo_name(dir: &str) -> Option<(&str, &str)> {
    let bytes = dir.as_bytes();
    let pos = (1..bytes.len())
    .rev()
    .find(|&i| bytes[i - 1] == b'-' && bytes[i].is_ascii_digit())?;
    Some((&dir[..pos - 1], &dir[pos..]))
}

fn gentoo_installed() -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Ok(categories) = std::fs::read_dir("/var/db/pkg") else {
        return map;
    };
    for category in categories.filter_map(|e| e.ok()) {
        let Ok(packages) = std::fs::read_dir(category.path()) else {
            continue;
        };
        let cat = category.file_name().to_string_lossy().to_string();
        for package in packages.filter_map(|e| e.ok()) {
            let dir = package.file_name().to_string_lossy().to_string();
            if let Some((name, version)) = split_gentoo_name(&dir) {
                map.insert(format!("{}/{}", cat, name), version.to_string());
            }
        }
    }
    map
}

pub fn installed_versions(helper: PackageHelper) -> HashMap<String, String> {
    match helper {
        h if h.is_aur() => parse_pairs(&run("pacman", &["-Q"]), 1),
        PackageHelper::Dnf => parse_pairs(&run("rpm", &["-qa", "--qf", "%{NAME} %{VERSION}\n"]), 1),
        PackageHelper::Apt => parse_dpkg(&run("dpkg-query", &["-W", "-f", "${db:Status-Abbrev} ${Package} ${Version}\n"])),
        PackageHelper::Emerge => gentoo_installed(),
        PackageHelper::Flatpak => parse_pairs(&run("flatpak", &["list", "--app", "--columns=application,version"]), 1),
        _ => HashMap::new(),
    }
}

pub fn available_updates(helper: PackageHelper) -> HashMap<String, String> {
    match helper {
        h if h.is_aur() => parse_pairs(&run_long(h.name(), &["-Qu"]), 3),
        PackageHelper::Apt => parse_apt_upgradable(&run("apt", &["list", "--upgradable"])),
        PackageHelper::Flatpak => parse_pairs(&run_long("flatpak", &["remote-ls", "--updates", "--app", "--columns=application,version"]), 1),
        _ => HashMap::new(),
    }
}

pub fn package_installed(helper: PackageHelper, name: &str) -> bool {
    installed_versions(helper).contains_key(name)
}

pub fn installed_only(helper: PackageHelper, packages: Vec<&'static str>) -> Vec<&'static str> {
    let installed = installed_versions(helper);
    packages
    .into_iter()
    .filter(|pkg| installed.contains_key(*pkg))
    .collect()
}

fn xrizer_package_state(version: &str) -> ComponentState {
    ComponentState {
        name: XRIZER_NAME,
        packages: &[XRIZER_NAME],
        installed: true,
        version: version.to_string(),
        new_version: String::new(),
    }
}

fn xrizer_github_state(with_updates: bool) -> ComponentState {
    let installed = xrizer_github::is_installed();
    let version = if installed {
        xrizer_github::installed_tag().unwrap_or_else(|| "?".to_string())
    } else {
        String::new()
    };
    ComponentState {
        name: XRIZER_NAME,
        packages: &["GitHub"],
        installed,
        version,
        new_version: if with_updates { xrizer_github::update_tag().unwrap_or_default() } else { String::new() },
    }
}

fn opencomposite_state(with_updates: bool) -> ComponentState {
    let installed = opencomposite_gitlab::is_installed();
    ComponentState {
        name: OPENCOMPOSITE_NAME,
        packages: &["GitLab"],
        installed,
        version: if installed { opencomposite_gitlab::installed_version().unwrap_or_else(|| "?".into()) } else { String::new() },
        new_version: if with_updates { opencomposite_gitlab::new_version().unwrap_or_default() } else { String::new() },
    }
}

fn binary_fallback(helper: PackageHelper, component: &str) -> Option<&'static str> {
    match (helper, component) {
        (PackageHelper::Dnf | PackageHelper::Apt, "WiVRn / Monado") => Some("wivrn-server"),
        _ => None,
    }
}

pub fn check_components(helper: PackageHelper, with_updates: bool) -> Vec<ComponentState> {
    let installed = installed_versions(helper);
    let mut updates = if with_updates { available_updates(helper) } else { HashMap::new() };
    if with_updates
        && helper == PackageHelper::Apt
        && let Some(new) = installed.get(wivrn_deb::PACKAGE).and_then(|version| wivrn_deb::new_version(version))
    {
        updates.insert(wivrn_deb::PACKAGE.to_string(), new);
    }
    let flatpak = wivrn_flatpak_installed();

    let mut states: Vec<ComponentState> = components_for(helper)
    .into_iter()
    .map(|comp| {
        let first = comp.packages[0];
        let mut is_installed = comp.packages.iter().all(|p| installed.contains_key(*p));
        let mut version = installed.get(first).map(|version| wivrn_deb::short_version(version)).unwrap_or_default();

        if !is_installed
            && let Some(binary) = binary_fallback(helper, comp.name)
            && find_in_path(binary)
            {
                is_installed = true;
                if version.is_empty() {
                    version = "?".to_string();
                }
            }

            if !is_installed && comp.name == "WiVRn / Monado" && flatpak {
                is_installed = true;
                version = "Flatpak".to_string();
            }

            ComponentState {
                name: comp.name,
                packages: comp.packages,
                installed: is_installed,
                version,
                new_version: updates.get(first).cloned().unwrap_or_default(),
            }
    })
    .collect();

    if xrizer_from_github(helper) {
        let state = match installed.get(XRIZER_NAME) {
            Some(version) => xrizer_package_state(version),
            None => xrizer_github_state(with_updates),
        };
        states.push(state);
    }
    if opencomposite_from_gitlab(helper) {
        states.push(opencomposite_state(with_updates));
    }
    states
}
