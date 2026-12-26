use crate::logic::controls::uinput;
use crate::logic::install::{WIVRN_FLATPAK_ID, wivrn_flatpak_only};
use crate::logic::system::shell::run_ok;
use std::fs;
use std::path::{Path, PathBuf};

const STEAM: &str = "com.valvesoftware.Steam";
const SYSTEM_OVERRIDES: &str = "/var/lib/flatpak/overrides";
const USER_OVERRIDES: &str = ".local/share/flatpak/overrides";
const SYSTEM_APPS: &str = "/var/lib/flatpak/app";
const USER_APPS: &str = "xdg-data/flatpak/app";
const SOCKET: &str = "xdg-run/wivrn";
const CONFIGS: [&str; 2] = ["xdg-config/openxr", "xdg-config/openvr"];

pub fn missing() -> bool {
    uinput::steam_is_flatpak() && wivrn_flatpak_only() && !allowed(&granted(), &needed(), &home())
}

pub fn grant() -> bool {
    for folder in CONFIGS {
        let _ = fs::create_dir_all(expand(folder, &home()));
    }
    let mut args = vec!["override".to_string(), "--user".into()];
    args.extend(all().iter().map(|path| format!("--filesystem={path}:ro")));
    args.push(STEAM.into());
    run_ok("flatpak", &args.iter().map(String::as_str).collect::<Vec<_>>()) && !missing()
}

fn all() -> Vec<String> {
    let mut paths: Vec<String> = [SOCKET].iter().chain(&CONFIGS).map(|path| path.to_string()).collect();
    paths.extend([USER_APPS, SYSTEM_APPS].map(|apps| format!("{apps}/{WIVRN_FLATPAK_ID}")));
    paths
}

fn needed() -> Vec<String> {
    let home = home();
    all().into_iter().filter(|path| !path.ends_with(WIVRN_FLATPAK_ID) || expand(path, &home).exists()).collect()
}

fn granted() -> Vec<String> {
    let user = home().join(USER_OVERRIDES);
    [PathBuf::from(SYSTEM_OVERRIDES), user].iter().filter_map(|folder| fs::read_to_string(folder.join(STEAM)).ok()).flat_map(|text| filesystems(&text)).collect()
}

fn filesystems(text: &str) -> Vec<String> {
    let context = text.lines().map(str::trim).skip_while(|line| *line != "[Context]").skip(1).take_while(|line| !line.starts_with('['));
    context.filter_map(|line| line.strip_prefix("filesystems=")).flat_map(|list| list.split(';')).filter(|entry| !entry.is_empty()).map(str::to_string).collect()
}

fn allowed(granted: &[String], needed: &[String], home: &Path) -> bool {
    needed.iter().all(|path| {
        let path = expand(path, home);
        let last = granted.iter().rev().find(|entry| path.starts_with(expand(entry.trim_start_matches('!'), home)));
        last.is_some_and(|entry| !entry.starts_with('!'))
    })
}

fn expand(entry: &str, home: &Path) -> PathBuf {
    let path = [":ro", ":rw", ":create"].iter().find_map(|mode| entry.strip_suffix(mode)).unwrap_or(entry);
    let (first, rest) = path.split_once('/').unwrap_or((path, ""));
    match first {
        "xdg-config" => home.join(".config").join(rest),
        "xdg-data" => home.join(".local/share").join(rest),
        "~" | "home" | "host" => home.join(rest),
        _ => PathBuf::from(path),
    }
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(filesystem: &str) -> bool {
        let granted = filesystems(&format!("[Session Bus Policy]\nx=talk\n\n[Context]\nshared=network;\nfilesystems={filesystem}\n\n[Environment]\nfilesystems=xdg-run/wivrn;\n"));
        let needed = ["xdg-run/wivrn", "xdg-config/openxr", "xdg-data/flatpak/app/io.github.wivrn.wivrn"].map(str::to_string);
        allowed(&granted, &needed, Path::new("/home/me"))
    }

    #[test]
    fn every_path_must_be_granted() {
        assert!(check("xdg-config/openxr:ro;xdg-run/wivrn:ro;xdg-data/flatpak/app/io.github.wivrn.wivrn:ro;"));
        assert!(check("~/.config/openxr;xdg-run/wivrn:create;/home/me/.local/share/flatpak:ro"));
        assert!(check("home;xdg-run/wivrn;"));
        assert!(!check("home;"));
        assert!(!check("xdg-config/openxr:ro;xdg-run/wivrn:ro;"));
        assert!(!check("xdg-config/openxr-other;xdg-run/wivrn;xdg-data/flatpak;"));
        assert!(!check("home;xdg-run/wivrn;!xdg-config/openxr;"));
        assert!(!check(""));
    }
}
