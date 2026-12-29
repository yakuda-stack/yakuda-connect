use crate::logic::config::{online, settings};
use crate::logic::install::{self, Action, PackageHelper};
use crate::logic::system::{app_update, restart, shell};
use crate::logic::tools::updates;
use serde_json::Value;

const KEY: &str = "ready_made_hint";
const SHOWN: &str = "shown";
const BUILT: &str = "yakuda-connect";
const READY: &str = "yakuda-connect-bin";
const AUR: &str = "https://aur.archlinux.org/rpc/v5/info?arg[]=";

pub fn is_done() -> bool {
    settings::get(KEY).as_deref() == Some(SHOWN)
}

pub fn finish() {
    settings::set(KEY, SHOWN);
}

pub fn look() -> Option<String> {
    if is_done() || !updates::enabled() || !built_package() {
        return None;
    }
    let helper = install::available_helpers().into_iter().find(PackageHelper::is_aur)?;
    let text = shell::run_long("curl", &["-gfsSL", "--proto", "=https", "--max-time", "15", "-A", BUILT, &format!("{AUR}{READY}")]);
    offered(&serde_json::from_str(&text).ok()?, app_update::current()).then(|| command(helper))?
}

fn built_package() -> bool {
    restart::program().is_some_and(|program| shell::run("pacman", &["-Qqo", &program.to_string_lossy()]).trim() == BUILT)
}

fn offered(data: &Value, current: &str) -> bool {
    let packages = data["results"].as_array().into_iter().flatten();
    packages.filter(|package| package["Name"] == READY).any(|package| {
        let version = package["Version"].as_str().unwrap_or_default().split('-').next().unwrap_or_default();
        online::numbers(version).is_some() && !online::newer(current, version)
    })
}

fn command(helper: PackageHelper) -> Option<String> {
    install::command_for(helper, Action::Install, &[READY]).map(|install| format!("sudo pacman -R {BUILT} && {install}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn asks_only_when_the_aur_has_it() {
        let with = |version: &str| json!({ "results": [{ "Name": READY, "Version": version }] });
        assert!(offered(&with("2.0.2-1"), "2.0.2"));
        assert!(offered(&with("2.1.0-3"), "2.0.2"));
        assert!(!offered(&with("2.0.1-1"), "2.0.2"));
        assert!(!offered(&with(""), "2.0.2"));
        assert!(!offered(&json!({ "results": [] }), "2.0.2"));
        assert!(!offered(&json!({ "results": [{ "Name": BUILT, "Version": "2.0.2-1" }] }), "2.0.2"));
    }

    #[test]
    fn removes_the_old_package_first() {
        assert_eq!(command(PackageHelper::Paru).as_deref(), Some("sudo pacman -R yakuda-connect && paru -S --needed yakuda-connect-bin"));
    }
}
