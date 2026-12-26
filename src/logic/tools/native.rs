use crate::logic::install::distro::{self, Distro};
use crate::logic::system::download::download;
use crate::logic::system::i18n;
use crate::logic::system::shell::{self, quote, run, run_ok};
use crate::logic::tools::appimage::{self, Release};
use crate::logic::tools::catalog::Tool;
use crate::logic::tools::status;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const MARKER_FILE: &str = ".native.json";

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Rpm,
    Deb,
    Pacman,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Rpm => "RPM",
            Kind::Deb => "deb",
            Kind::Pacman => "pacman",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Kind::Rpm => "rpm",
            Kind::Deb => "deb",
            Kind::Pacman => "pacman",
        }
    }

    fn fits(self, distro: Distro) -> bool {
        match self {
            Kind::Rpm => distro == Distro::Fedora,
            Kind::Deb => distro == Distro::Debian,
            Kind::Pacman => matches!(distro, Distro::Arch | Distro::CachyOS),
        }
    }

    fn extension(self) -> &'static str {
        match self {
            Kind::Rpm => ".rpm",
            Kind::Deb => ".deb",
            Kind::Pacman => ".pkg.tar.zst",
        }
    }
}

struct Marker {
    kind: Kind,
    package: String,
    version: String,
}

pub fn available(tool: &Tool, kind: Kind) -> bool {
    tool.has_method(kind.key())
    && !tool.github_repo.is_empty()
    && std::env::consts::ARCH == "x86_64"
    && kind.fits(distro::detect())
}

pub fn installed(tool: &Tool) -> Option<(Kind, String)> {
    let marker = read_marker(tool)?;
    package_installed(marker.kind, &marker.package).then_some((marker.kind, marker.version))
}

pub fn install(tool: &Tool, kind: Kind, report: &dyn Fn(String)) -> Result<(), String> {
    if !shell::terminal_available() {
        return Err(i18n::tr("tools_no_terminal"));
    }
    report(i18n::tr("tools_status_lookup").replace("{name}", &tool.name));
    let release = resolve(tool, kind)?;

    let dir = status::tool_dir(tool);
    fs::create_dir_all(&dir).map_err(appimage::write_err)?;
    let file = dir.join(format!("{}{}", tool.key, kind.extension()));
    let ok = download(&release.url, &file, &|done| report(appimage::progress_text(tool, done, release.size)));
    if !ok {
        let _ = fs::remove_file(&file);
        return Err(i18n::tr("tools_err_download").replace("{name}", &tool.name));
    }

    let sum = shell::run_long("sha256sum", &[&file.to_string_lossy()]);
    if !release.sha256.is_empty() && sum.split_whitespace().next() != Some(release.sha256.as_str()) {
        let _ = fs::remove_file(&file);
        return Err(i18n::tr("games_proton_bad_sum").replace("{name}", &tool.name));
    }

    let Some(package) = package_name(kind, &file) else {
        let _ = fs::remove_file(&file);
        return Err(i18n::tr("tools_native_err_name").replace("{name}", &tool.name));
    };

    report(i18n::tr("tools_running").replace("{name}", &tool.name));
    let path = quote(&file.display().to_string());
    let command = match kind {
        Kind::Rpm => format!("sudo dnf install -y {path}"),
        Kind::Deb => format!("sudo apt-get install -y {path}"),
        Kind::Pacman => format!("sudo pacman -U {path}"),
    };
    shell::run_in_terminal(&command);
    let _ = fs::remove_file(&file);

    if package_installed(kind, &package) {
        write_marker(tool, kind, &package, &release)?;
    }
    Ok(())
}

pub fn uninstall(tool: &Tool) -> Result<(), String> {
    let Some(marker) = read_marker(tool) else {
        return Ok(());
    };
    if !shell::terminal_available() {
        return Err(i18n::tr("tools_no_terminal"));
    }
    let package = quote(&marker.package);
    let command = match marker.kind {
        Kind::Rpm => format!("sudo dnf remove -y {package}"),
        Kind::Deb => format!("sudo apt-get remove -y {package}"),
        Kind::Pacman => format!("sudo pacman -R {package}"),
    };
    shell::run_in_terminal(&command);

    if !package_installed(marker.kind, &marker.package) {
        let _ = fs::remove_file(marker_path(tool));
        let _ = fs::remove_dir(status::tool_dir(tool));
    }
    Ok(())
}

pub fn update(tool: &Tool, kind: Kind, installed: &str) -> Option<String> {
    let latest = resolve(tool, kind).ok()?.version;
    (!latest.is_empty() && latest != installed).then_some(latest)
}

fn resolve(tool: &Tool, kind: Kind) -> Result<Release, String> {
    let pattern = match kind {
        Kind::Rpm => &tool.rpm_asset_match,
        Kind::Deb => &tool.deb_asset_match,
        Kind::Pacman => &tool.pacman_asset_match,
    };
    let mut view = tool.clone();
    view.asset_match = if pattern.is_empty() { kind.extension().to_string() } else { pattern.clone() };
    appimage::resolve(&view)
}

fn package_name(kind: Kind, file: &Path) -> Option<String> {
    let path = file.display().to_string();
    let name = match kind {
        Kind::Rpm => run("rpm", &["-qp", "--qf", "%{NAME}", &path]),
        Kind::Deb => run("dpkg-deb", &["-f", &path, "Package"]),
        Kind::Pacman => run("pacman", &["-Qpq", &path]),
    };
    let name = name.trim().to_string();
    (!name.is_empty()).then_some(name)
}

fn package_installed(kind: Kind, package: &str) -> bool {
    match kind {
        Kind::Rpm => run_ok("rpm", &["-q", package]),
        Kind::Deb => run("dpkg-query", &["-W", "-f=${Status}", package]).contains("install ok installed"),
        Kind::Pacman => run_ok("pacman", &["-Q", package]),
    }
}

fn marker_path(tool: &Tool) -> PathBuf {
    status::tool_dir(tool).join(MARKER_FILE)
}

fn read_marker(tool: &Tool) -> Option<Marker> {
    let text = fs::read_to_string(marker_path(tool)).ok()?;
    let data: Value = serde_json::from_str(&text).ok()?;
    let kind = match data["kind"].as_str()? {
        "rpm" => Kind::Rpm,
        "deb" => Kind::Deb,
        "pacman" => Kind::Pacman,
        _ => return None,
    };
    Some(Marker {
        kind,
         package: data["package"].as_str()?.to_string(),
         version: data["version"].as_str().unwrap_or_default().to_string(),
    })
}

fn write_marker(tool: &Tool, kind: Kind, package: &str, release: &Release) -> Result<(), String> {
    let marker = json!({ "kind": kind.key(), "package": package, "version": release.version, "url": release.url });
    let text = serde_json::to_string_pretty(&marker).unwrap_or_default();
    fs::write(marker_path(tool), text).map_err(appimage::write_err)
}
