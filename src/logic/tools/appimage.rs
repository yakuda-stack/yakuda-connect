use crate::logic::system::download::download;
use crate::logic::system::{i18n, shell};
use crate::logic::tools::catalog::Tool;
use crate::logic::tools::icons;
use crate::logic::tools::{old_version, status};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};

const API: &str = "https://api.github.com/repos";
pub const MARKER_FILE: &str = ".installed.json";
const TAG_PAGES: usize = 5;
const TAGS_PER_PAGE: usize = 100;
const LOCAL_BIN: &str = ".local/bin";
const APPLICATIONS_DIR: &str = ".local/share/applications";
const WM_CLASS: &str = "StartupWMClass=";
const DEFAULT_MATCH: &str = ".appimage";
const GENERIC: [&str; 3] = [".appimage", ".rpm", ".deb"];
const PREFER: [&str; 3] = ["x86_64", "amd64", "x64"];
const AVOID: [&str; 6] = ["arm64", "aarch64", "armhf", "armv7", "i686", "i386"];

pub struct Release {
    pub url: String,
    pub version: String,
    pub size: u64,
    pub sha256: String,
}

pub fn available(tool: &Tool) -> bool {
    tool.has_method("appimage")
    && (!tool.github_repo.is_empty() || !tool.appimage_url.is_empty())
    && std::env::consts::ARCH == "x86_64"
}

pub fn install(tool: &Tool, report: &dyn Fn(String)) -> Result<(), String> {
    report(i18n::tr("tools_status_lookup").replace("{name}", &tool.name));
    let target = status::appimage_path(tool);
    let release = match resolve(tool) {
        Err(_) if !tool.appimage_url.is_empty() && !target.exists() => fixed_release(tool),
        result => result?,
    };

    let dir = target.parent().map(Path::to_path_buf).unwrap_or_default();
    fs::create_dir_all(&dir).map_err(write_err)?;
    let part = dir.join(format!("{}.part", tool.key));

    let ok = download(&release.url, &part, &|done| report(progress_text(tool, done, release.size)));
    if !ok {
        let _ = fs::remove_file(&part);
        return Err(i18n::tr("tools_err_download").replace("{name}", &tool.name));
    }

    fs::set_permissions(&part, fs::Permissions::from_mode(0o755)).map_err(write_err)?;
    fs::rename(&part, &target).map_err(write_err)?;

    write_marker(&dir, &release)?;

    let icon = icons::fetch(tool);
    link_binary(tool, &target);
    write_desktop_file(tool, &target, icon.as_deref());
    Ok(())
}

pub fn write_marker(dir: &Path, release: &Release) -> Result<(), String> {
    let marker = json!({ "version": release.version, "url": release.url });
    let text = serde_json::to_string_pretty(&marker).unwrap_or_default();
    fs::write(dir.join(MARKER_FILE), text).map_err(write_err)
}

pub fn uninstall(tool: &Tool) -> Result<(), String> {
    let target = status::appimage_path(tool);
    unlink_binary(tool, &target);
    let _ = fs::remove_file(desktop_path(tool));
    match target.parent() {
        Some(dir) => fs::remove_dir_all(dir).map_err(write_err),
        None => Ok(()),
    }
}

pub fn latest_version(tool: &Tool) -> Option<String> {
    resolve(tool).ok().map(|release| release.version)
}

pub fn installed_version(tool: &Tool) -> Option<String> {
    let dir = status::appimage_path(tool).parent()?.to_path_buf();
    let text = fs::read_to_string(dir.join(MARKER_FILE)).ok()?;
    let data: Value = serde_json::from_str(&text).ok()?;
    data["version"].as_str().map(str::to_string)
}

pub fn resolve(tool: &Tool) -> Result<Release, String> {
    if tool.github_repo.is_empty() {
        return Ok(fixed_release(tool));
    }

    let releases = if !tool.tag_prefix.is_empty() {
        let tag = newest_tag(tool).ok_or_else(|| i18n::tr("tools_err_no_asset").replace("{name}", &tool.name))?;
        vec![github(&format!("{API}/{}/releases/tags/{tag}", tool.github_repo))?]
    } else if tool.include_prerelease {
        github(&format!("{API}/{}/releases?per_page=15", tool.github_repo))?
        .as_array()
        .cloned()
        .unwrap_or_default()
    } else {
        vec![github(&format!("{API}/{}/releases/latest", tool.github_repo))?]
    };

    let pattern = if tool.asset_match.is_empty() {
        DEFAULT_MATCH.to_string()
    } else {
        tool.asset_match.to_lowercase()
    };

    releases
    .iter()
    .filter(|release| !release["draft"].as_bool().unwrap_or(false))
    .find_map(|release| {
        let (url, size, sha256) = pick_asset(release["assets"].as_array()?, &pattern)?;
        let version = version_of(tool, release["tag_name"].as_str().unwrap_or_default());
        Some(Release { url, version, size, sha256 })
    })
    .ok_or_else(|| i18n::tr("tools_err_no_asset").replace("{name}", &tool.name))
}

fn fixed_release(tool: &Tool) -> Release {
    Release { url: tool.appimage_url.clone(), version: tool.version.clone(), size: 0, sha256: String::new() }
}

fn version_of(tool: &Tool, tag: &str) -> String {
    let version = tag.strip_prefix(&tool.tag_prefix).unwrap_or(tag);
    version.split('@').next().unwrap_or(version).to_string()
}

fn newest_tag(tool: &Tool) -> Option<String> {
    let mut tags = Vec::new();
    for page in 1..=TAG_PAGES {
        let url = format!("{API}/{}/git/matching-refs/tags/{}?per_page={TAGS_PER_PAGE}&page={page}", tool.github_repo, tool.tag_prefix);
        let found = github(&url).ok()?.as_array().cloned().unwrap_or_default();
        tags.extend(found.iter().filter_map(|entry| entry["ref"].as_str()?.strip_prefix("refs/tags/").map(str::to_string)));
        if found.len() < TAGS_PER_PAGE {
            break;
        }
    }
    newest(&tags, &tool.tag_prefix)
}

fn newest(tags: &[String], prefix: &str) -> Option<String> {
    let numbers = |tag: &str| tag.strip_prefix(prefix)?.split('.').map(|part| part.parse::<u64>().ok()).collect::<Option<Vec<_>>>();
    tags.iter().filter_map(|tag| Some((numbers(tag)?, tag))).max().map(|(_, tag)| tag.clone())
}

pub fn same_version(one: &str, other: &str) -> bool {
    let plain = |text: &str| text.strip_prefix('v').unwrap_or(text).to_string();
    plain(one) == plain(other)
}

pub fn github(url: &str) -> Result<Value, String> {
    let text = shell::run_long(
        "curl",
        &["-sL", "-A", "yakuda-connect", "-H", "Accept: application/vnd.github+json", url],
    );
    let data: Value = serde_json::from_str(&text).map_err(|_| i18n::tr("tools_err_github"))?;
    let limited = data["message"]
    .as_str()
    .is_some_and(|m| m.to_lowercase().contains("rate limit"));
    if limited {
        return Err(i18n::tr("tools_err_rate_limit"));
    }
    Ok(data)
}

fn pick_asset(assets: &[Value], pattern: &str) -> Option<(String, u64, String)> {
    let name = |asset: &Value| asset["name"].as_str().unwrap_or_default().to_lowercase();
    let candidates: Vec<&Value> = assets.iter().filter(|a| name(a).ends_with(pattern)).collect();

    let chosen = if !GENERIC.contains(&pattern) {
        candidates.first().copied()
    } else {
        PREFER
        .iter()
        .find_map(|token| candidates.iter().find(|a| name(a).contains(token)).copied())
        .or_else(|| {
            candidates
            .iter()
            .find(|a| !AVOID.iter().any(|token| name(a).contains(token)))
            .copied()
        })
    }?;

    let url = chosen["browser_download_url"].as_str()?.to_string();
    let sha256 = chosen["digest"]
    .as_str()
    .and_then(|digest| digest.strip_prefix("sha256:"))
    .unwrap_or_default()
    .to_string();
    Some((url, chosen["size"].as_u64().unwrap_or(0), sha256))
}

pub fn progress_text(tool: &Tool, done: u64, size: u64) -> String {
    let amount = match (done * 100).checked_div(size) {
        Some(percent) => format!("{} %", percent.min(100)),
        None => format!("{} MB", done / 1_000_000),
    };
    i18n::tr("tools_status_download")
    .replace("{name}", &tool.name)
    .replace("{amount}", &amount)
}

fn bin_link(tool: &Tool) -> PathBuf {
    let cmd = if tool.start_cmd.is_empty() { &tool.key } else { &tool.start_cmd };
    home().join(LOCAL_BIN).join(cmd)
}

fn bin_links(tool: &Tool) -> Vec<PathBuf> {
    std::iter::once(bin_link(tool))
    .chain(tool.extra_links.iter().map(|name| home().join(LOCAL_BIN).join(name)))
    .collect()
}

pub fn unlink_binary(tool: &Tool, target: &Path) {
    for link in bin_links(tool) {
        if fs::read_link(&link).is_ok_and(|points_to| points_to == target) {
            let _ = fs::remove_file(&link);
        }
    }
}

pub fn link_binary(tool: &Tool, target: &Path) {
    for link in bin_links(tool) {
        let is_link = fs::symlink_metadata(&link).is_ok_and(|m| m.file_type().is_symlink());
        if link.exists() && !is_link && !old_version::is_starter(&link) {
            continue;
        }
        if let Some(dir) = link.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let _ = fs::remove_file(&link);
        let _ = symlink(target, &link);
    }
}
pub fn desktop_path(tool: &Tool) -> PathBuf {
    home().join(APPLICATIONS_DIR).join(format!("yakuda-{}.desktop", tool.key))
}

pub fn write_desktop_file(tool: &Tool, exec: &Path, icon: Option<&Path>) {
    let path = desktop_path(tool);
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if fs::symlink_metadata(&path).is_ok_and(|meta| meta.file_type().is_symlink()) {
        let _ = fs::remove_file(&path);
    }
    let class_line = if tool.wm_class.is_empty() { String::new() } else { format!("{WM_CLASS}{}\n", tool.wm_class) };
    let icon_line = icon.map(|p| format!("Icon={}\n", p.display())).unwrap_or_default();
    let work_dir = exec.parent().map(Path::display).map(|d| d.to_string()).unwrap_or_default();
    let text = format!(
        "[Desktop Entry]\nType=Application\nName={}\nComment={}\nExec=\"{}\"\nPath={work_dir}\n{icon_line}{class_line}Terminal={}\nCategories=Utility;Game;\nX-Yakuda-Tool={}\n",
        tool.name,
        tool.desc_en(),
                       exec.display(),
                       tool.terminal,
                       tool.key
    );
    let _ = fs::write(path, text);
}

pub fn refresh_desktop_file(tool: &Tool) {
    let target = status::appimage_path(tool);
    let old = fs::read_to_string(desktop_path(tool));
    let outdated = !tool.wm_class.is_empty() && target.is_file() && old.is_ok_and(|text| !text.contains(WM_CLASS));
    if outdated && let Some(icon) = icons::fetch(tool) {
        write_desktop_file(tool, &target, Some(&icon));
    }
}

pub fn write_err(e: std::io::Error) -> String {
    i18n::tr("tools_err_write").replace("{err}", &e.to_string())
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::tools::catalog;

    #[test]
    fn the_newest_stable_tag_wins() {
        let tags = ["gui-v1.1.10", "gui-v1.1.10-rc.0", "gui-v1.1.9", "gui-v1.2.0-beta.8", "v1.9.3"].map(str::to_string);
        assert_eq!(newest(&tags, "gui-v").as_deref(), Some("gui-v1.1.10"));
        assert_eq!(newest(&tags, "x"), None);
    }

    #[test]
    fn versions_are_short_and_comparable() {
        let mut tool = Tool::default();
        assert_eq!(version_of(&tool, "37.0.0@2026-06-22_1782134919"), "37.0.0");
        tool.tag_prefix = "gui-v".into();
        assert_eq!(version_of(&tool, "gui-v1.1.10"), "1.1.10");
        assert!(same_version("2.2.0.1", "v2.2.0.1") && !same_version("1.1.6", "1.1.10"));
    }

    #[test]
    fn a_fixed_file_is_only_the_fallback() {
        assert!(catalog::all().all(|tool| tool.appimage_url.is_empty() || !tool.github_repo.is_empty()));
    }
}
