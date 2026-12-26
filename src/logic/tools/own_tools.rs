use crate::logic::config::lists;
use crate::logic::system::relay::Submission;
use crate::logic::system::{i18n, shell};
use crate::logic::tools::appimage;
use crate::logic::tools::catalog::{self, Tool};
use serde_json::{Map, Value, json};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

const SECTION: &str = "apps";
const ADDED: &str = "added";
const GITHUB: &str = "https://github.com/";
const AUR: &str = "https://aur.archlinux.org/packages/";
const FLATHUB: &str = "https://flathub.org/";
const FLATHUB_ICONS: &str = "https://dl.flathub.org/";
const BUILD_ENDINGS: [&str; 4] = ["-bin", "-git", "-appimage", "-electron"];
const MAX_NAME: usize = 60;
const MAX_DESC: usize = 300;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Origin {
    GitHub,
    Aur,
    Flatpak,
    File,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub name: String,
    pub desc: String,
    pub detail: String,
    fields: Map<String, Value>,
}

impl Origin {
    pub fn from_index(index: i32) -> Origin {
        match index {
            1 => Origin::Aur,
            2 => Origin::Flatpak,
            3 => Origin::File,
            _ => Origin::GitHub,
        }
    }

    pub fn target(self, text: &str) -> Option<String> {
        let text = text.trim().trim_end_matches('/');
        match self {
            Origin::GitHub => {
                let rest = text.strip_prefix(GITHUB).or_else(|| text.strip_prefix("github.com/"))?;
                let mut parts = rest.split(['/', '?', '#']);
                let (owner, repo) = (parts.next()?, parts.next()?.trim_end_matches(".git"));
                (plain(owner) && plain(repo)).then(|| format!("{owner}/{repo}"))
            }
            Origin::Aur => {
                let name = text.strip_prefix(AUR).unwrap_or(text);
                plain(name).then(|| name.to_string())
            }
            Origin::Flatpak => {
                let id = if text.starts_with(FLATHUB) { text.rsplit('/').next()? } else { text };
                (plain(id) && id.matches('.').count() >= 2).then(|| id.to_string())
            }
            Origin::File => text.starts_with('/').then(|| text.to_string()),
        }
    }
}

pub fn check(origin: Origin, text: &str) -> Result<Found, String> {
    let target = origin.target(text).ok_or_else(|| i18n::tr("own_tool_err_input"))?;
    if let Some(tool) = known(origin, &target) {
        return Err(i18n::tr("own_tool_err_known").replace("{name}", &tool.name));
    }
    match origin {
        Origin::GitHub => github(&target),
        Origin::Aur => aur(&target),
        Origin::Flatpak => flatpak(&target),
        Origin::File => file(&target),
    }
}

pub fn entry(found: &Found, name: &str, category: &str, desc: &str) -> Value {
    let name = short(name, MAX_NAME);
    let desc_key = match i18n::current() {
        "de" => "desc",
        "fr" => "desc_fr",
        _ => "desc_eng",
    };
    let mut entry = Map::new();
    entry.insert("key".into(), free_key(&slug(&name)).into());
    entry.insert("name".into(), name.into());
    entry.insert(desc_key.into(), short(desc, MAX_DESC).into());
    entry.insert("category".into(), category.into());
    entry.extend(found.fields.clone());
    if !entry.contains_key("start_cmd") {
        let key = entry["key"].clone();
        entry.insert("start_cmd".into(), key);
    }
    Value::Object(entry)
}

pub fn add(entry: &Value) -> Result<(), String> {
    if let Some(path) = entry["start_cmd"].as_str().filter(|path| path.starts_with('/')) {
        make_runnable(Path::new(path)).map_err(appimage::write_err)?;
    }
    let mut entry = entry.clone();
    entry[ADDED] = true.into();
    change(|tools| tools.push(entry))
}

pub fn remove(key: &str) -> Result<(), String> {
    change(|tools| tools.retain(|tool| tool["key"] != key))
}

fn change(edit: impl FnOnce(&mut Vec<Value>)) -> Result<(), String> {
    lists::change(catalog::NAME, SECTION, edit)?;
    catalog::reload();
    Ok(())
}

pub fn submission(entry: &Value) -> Submission {
    let text = |key: &str| entry[key].as_str().unwrap_or_default();
    let desc = ["desc", "desc_eng", "desc_fr"].into_iter().map(text).find(|text| !text.is_empty()).unwrap_or_default();
    Submission { kind: "tool_submit", title: text("name").into(), text: desc.into(), link: text("link").into(), entry: entry.clone(), hardware: false, logs: String::new() }
}

fn github(repo: &str) -> Result<Found, String> {
    let data = appimage::github(&format!("https://api.github.com/repos/{repo}"))?;
    let Some(full_name) = data["full_name"].as_str() else {
        return Err(i18n::tr("own_tool_err_missing").replace("{name}", repo));
    };
    let probe = |include_prerelease| {
        let mut tool = Tool::default();
        tool.github_repo = full_name.into();
        tool.include_prerelease = include_prerelease;
        appimage::resolve(&tool)
    };
    let mut fields = Map::new();
    fields.insert("link".into(), format!("{GITHUB}{full_name}").into());
    fields.insert("install_methods".into(), json!(["appimage"]));
    fields.insert("github_repo".into(), full_name.into());
    let release = match probe(false) {
        Ok(release) => release,
        Err(_) => {
            fields.insert("include_prerelease".into(), true.into());
            probe(true).map_err(|_| i18n::tr("own_tool_err_no_appimage"))?
        }
    };
    let file = release.url.rsplit('/').next().unwrap_or_default();
    Ok(Found {
        name: text(&data, "name"),
        desc: text(&data, "description"),
        detail: i18n::tr("own_tool_found_appimage").replace("{file}", file),
        fields,
    })
}

fn aur(package: &str) -> Result<Found, String> {
    let data = fetch(&format!("https://aur.archlinux.org/rpc/v5/info?arg[]={package}"))?;
    let info = data["results"]
    .as_array()
    .and_then(|list| list.iter().find(|info| info["Name"] == package))
    .ok_or_else(|| i18n::tr("own_tool_err_missing").replace("{name}", package))?;
    let short_name = BUILD_ENDINGS.iter().find_map(|ending| package.strip_suffix(ending)).unwrap_or(package);
    let mut fields = Map::new();
    fields.insert("pkg".into(), package.into());
    fields.insert("start_cmd".into(), short_name.into());
    fields.insert("link".into(), format!("{AUR}{package}").into());
    fields.insert("install_methods".into(), json!(["aur"]));
    Ok(Found {
        name: short_name.into(),
        desc: text(info, "Description"),
        detail: i18n::tr("own_tool_found_aur").replace("{name}", package).replace("{version}", info["Version"].as_str().unwrap_or_default()),
        fields,
    })
}

fn flatpak(id: &str) -> Result<Found, String> {
    let data = fetch(&format!("https://flathub.org/api/v2/appstream/{id}"))?;
    if data["id"] != id {
        return Err(i18n::tr("own_tool_err_missing").replace("{name}", id));
    }
    let mut fields = Map::new();
    fields.insert("link".into(), format!("{FLATHUB}apps/{id}").into());
    fields.insert("install_methods".into(), json!(["flatpak"]));
    fields.insert("flatpak_id".into(), id.into());
    if let Some(icon) = data["icon"].as_str().filter(|url| url.starts_with(FLATHUB_ICONS)) {
        fields.insert("icon_url".into(), icon.into());
    }
    Ok(Found {
        name: text(&data, "name"),
        desc: text(&data, "summary"),
        detail: i18n::tr("own_tool_found_flatpak").replace("{id}", id),
        fields,
    })
}

fn file(path: &str) -> Result<Found, String> {
    let file = Path::new(path);
    if !file.is_file() {
        return Err(i18n::tr("own_tool_err_no_file"));
    }
    let mut fields = Map::new();
    fields.insert("start_cmd".into(), path.into());
    let detail = if runnable(file) { "own_tool_found_file" } else { "own_tool_found_file_fix" };
    let name = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    Ok(Found { name, desc: String::new(), detail: i18n::tr(detail), fields })
}

fn fetch(url: &str) -> Result<Value, String> {
    let text = shell::run_long("curl", &["-gsSL", "--proto", "=https", "--max-time", "15", "-A", "yakuda-connect", url]);
    serde_json::from_str(&text).map_err(|_| i18n::tr("own_tool_err_offline"))
}

fn known(origin: Origin, target: &str) -> Option<&'static Tool> {
    catalog::all().find(|tool| {
        let value = match origin {
            Origin::GitHub => &tool.github_repo,
            Origin::Aur => &tool.pkg,
            Origin::Flatpak => &tool.flatpak_id,
            Origin::File => &tool.start_cmd,
        };
        value.eq_ignore_ascii_case(target)
    })
}

fn free_key(wanted: &str) -> String {
    let wanted = if wanted.is_empty() { "tool" } else { wanted };
    std::iter::once(wanted.to_string())
    .chain((2..).map(|number| format!("{wanted}-{number}")))
    .find(|key| catalog::find(key).is_none())
    .unwrap_or_default()
}

fn slug(name: &str) -> String {
    let dashed: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    dashed.split('-').filter(|part| !part.is_empty()).collect::<Vec<_>>().join("-")
}

fn plain(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_alphanumeric()) && text.chars().all(|c| c.is_ascii_alphanumeric() || "-_.+".contains(c))
}

fn short(text: &str, max: usize) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(max).collect()
}

fn text(data: &Value, key: &str) -> String {
    short(data[key].as_str().unwrap_or_default(), MAX_DESC)
}

fn runnable(file: &Path) -> bool {
    file.metadata().is_ok_and(|meta| meta.permissions().mode() & 0o100 != 0)
}

fn make_runnable(file: &Path) -> std::io::Result<()> {
    if runnable(file) {
        return Ok(());
    }
    let mut permissions = file.metadata()?.permissions();
    permissions.set_mode(permissions.mode() | 0o100);
    fs::set_permissions(file, permissions)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn understands_links_and_names() {
        let target = |origin: Origin, text: &str| origin.target(text).unwrap_or_default();
        assert_eq!(target(Origin::GitHub, " https://github.com/wayvr-org/wayvr/releases/tag/v1 "), "wayvr-org/wayvr");
        assert_eq!(target(Origin::GitHub, "github.com/a/b.git"), "a/b");
        assert_eq!(target(Origin::Aur, "https://aur.archlinux.org/packages/wayvr-git/"), "wayvr-git");
        assert_eq!(target(Origin::Aur, "wayvr"), "wayvr");
        assert_eq!(target(Origin::Flatpak, "https://flathub.org/de/apps/com.vscodium.codium"), "com.vscodium.codium");
        assert_eq!(target(Origin::File, "/home/me/My Tool.AppImage"), "/home/me/My Tool.AppImage");
        for (origin, text) in [(Origin::GitHub, "https://evil.com/a/b"), (Origin::GitHub, "https://github.com/a"), (Origin::GitHub, "https://github.com/a/$(x)"), (Origin::Aur, "a b; rm"), (Origin::Aur, "--asdeps"), (Origin::Flatpak, "codium"), (Origin::File, "x.sh")] {
            assert_eq!(origin.target(text), None, "{text}");
        }
    }

    #[test]
    fn makes_a_complete_entry_with_a_free_key() {
        let mut found = Found::default();
        found.fields.insert("github_repo".into(), "a/b".into());
        let made = entry(&found, "  Mein  Tool! ", "misc", "x");
        assert_eq!((made["key"].as_str(), made["name"].as_str(), made["start_cmd"].as_str()), (Some("mein-tool"), Some("Mein Tool!"), Some("mein-tool")));
        assert!(made.get(ADDED).is_none());
        assert_eq!(entry(&found, "VRCX", "misc", "x")["key"], "vrcx-2");
        assert_eq!(slug("日本"), "");
    }

    #[test]
    fn finds_programs_that_are_already_listed() {
        assert_eq!(known(Origin::GitHub, "vrcx-team/vrcx").map(|tool| tool.key.as_str()), Some("vrcx"));
        assert!(known(Origin::Aur, "wayvr").is_some());
        assert!(known(Origin::GitHub, "nobody/nothing").is_none());
    }
}
