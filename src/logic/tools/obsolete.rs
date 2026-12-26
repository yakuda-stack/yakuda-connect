use crate::logic::config::settings;
use crate::logic::install::{self, Action, PackageHelper};
use crate::logic::system::shell;
use crate::logic::tools::catalog::{self, Tool};

const DECLINED_KEY: &str = "obsolete_pkgs_declined";

#[derive(Clone)]
pub struct Found {
    pub name: String,
    pub old: String,
    pub new: String,
}

pub fn find() -> Vec<Found> {
    if !shell::find_in_path("pacman") {
        return Vec::new();
    }
    let declined = declined();
    let pairs: Vec<(&Tool, &String)> = catalog::all()
    .flat_map(|tool| tool.obsolete_pkgs.iter().map(move |old| (tool, old)))
    .filter(|(_, old)| !old.is_empty() && !declined.contains(old))
    .collect();
    if pairs.is_empty() {
        return Vec::new();
    }
    let names: Vec<&str> = pairs.iter().map(|(_, old)| old.as_str()).collect();
    let installed = installed_exact(&names);
    pairs
    .into_iter()
    .filter(|(_, old)| installed.contains(old))
    .map(|(tool, old)| Found {
        name: tool.name.clone(),
         old: old.clone(),
         new: tool.pkg.clone(),
    })
    .collect()
}

pub fn decline(old: &str) {
    let mut list = declined();
    if !list.iter().any(|name| name == old) {
        list.push(old.to_string());
    }
    settings::set(DECLINED_KEY, &list.join(","));
}

pub fn remove(old: &str) -> bool {
    let command = install::available_helpers()
    .into_iter()
    .find(PackageHelper::is_aur)
    .and_then(|helper| install::command_for(helper, Action::Remove, &[old]))
    .unwrap_or_else(|| format!("sudo pacman -Rns {old}"));
    shell::run_in_terminal(&command);
    !installed_exact(&[old]).iter().any(|name| name == old)
}

pub fn reinstall(new: &str) -> bool {
    let Some(command) = install::available_helpers()
    .into_iter()
    .find(PackageHelper::is_aur)
    .and_then(|helper| install::command_for(helper, Action::Install, &[new]))
    else {
        return false;
    };
    shell::run_in_terminal(&command);
    installed_exact(&[new]).iter().any(|name| name == new)
}

fn installed_exact(names: &[&str]) -> Vec<String> {
    let mut args = vec!["-Qq"];
    args.extend_from_slice(names);
    shell::run("pacman", &args)
    .split_whitespace()
    .filter(|name| names.contains(name))
    .map(str::to_string)
    .collect()
}

fn declined() -> Vec<String> {
    settings::get(DECLINED_KEY)
    .unwrap_or_default()
    .split(',')
    .map(str::trim)
    .filter(|name| !name.is_empty())
    .map(str::to_string)
    .collect()
}
