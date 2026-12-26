use crate::logic::install::distro::{self, Distro};
use crate::logic::system::shell::{self, quote, run, run_long};
use crate::logic::system::i18n;
use crate::logic::tools::catalog::Tool;
use crate::logic::tools::status;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

const SCRIPT_NAME: &str = "install.sh";
const CRATES_FILE: &str = ".crates2.json";
const CRATES_API: &str = "https://crates.io/api/v1/crates";
const LOCAL_BIN: &str = ".local/bin";
const MIN_RUST: (u32, u32) = (1, 88);
const LOG_NAME: &str = "install.log";
const RUSTUP: &str = "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal";

pub fn available(tool: &Tool) -> bool {
    tool.has_method("cargo") && distro::detect() != Distro::SteamOs
}

pub fn installed(tool: &Tool) -> bool {
    tool.has_method("cargo") && binary_path(tool).is_file()
}

pub fn binary_path(tool: &Tool) -> PathBuf {
    status::tool_dir(tool).join("bin").join(binary_name(tool))
}

pub fn installed_version(tool: &Tool) -> String {
    version_in(tool, &status::tool_dir(tool))
}

pub fn version_in(tool: &Tool, root: &Path) -> String {
    let Some((version, revision)) = entry_in(tool, root) else {
        return String::new();
    };
    match revision {
        Some(rev) => format!("{version} · {}", &rev[..rev.len().min(7)]),
        None => version,
    }
}

pub fn install(tool: &Tool) -> Result<(), String> {
    if !shell::terminal_available() {
        return Err(i18n::tr("tools_no_terminal"));
    }
    let root = status::tool_dir(tool);
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let script = root.join(SCRIPT_NAME);
    fs::write(&script, build_script(tool)).map_err(|e| e.to_string())?;
    shell::run_in_terminal(&format!("bash {}", quote(&script.display().to_string())));
    Ok(())
}

pub fn uninstall(tool: &Tool) -> Result<(), String> {
    let link = link_path(tool);
    if fs::read_link(&link).is_ok_and(|points_to| points_to == binary_path(tool)) {
        let _ = fs::remove_file(&link);
    }
    fs::remove_dir_all(status::tool_dir(tool)).map_err(|e| e.to_string())
}

pub fn update(tool: &Tool) -> Option<String> {
    let (version, revision) = install_entry(tool)?;
    if tool.cargo_git.is_empty() {
        let latest = latest_crate_version(tool)?;
        return (latest != version).then_some(latest);
    }
    let latest = run("git", &["ls-remote", &tool.cargo_git, "HEAD"])
    .split_whitespace()
    .next()?
    .to_string();
    let have = revision?;
    (!latest.starts_with(&have) && !have.starts_with(&latest)).then(|| latest[..7.min(latest.len())].to_string())
}

fn crate_name(tool: &Tool) -> &str {
    if tool.crate_name.is_empty() { &tool.key } else { &tool.crate_name }
}

fn binary_name(tool: &Tool) -> &str {
    if tool.start_cmd.is_empty() { crate_name(tool) } else { &tool.start_cmd }
}

fn link_path(tool: &Tool) -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
    .join(LOCAL_BIN)
    .join(binary_name(tool))
}

fn install_entry(tool: &Tool) -> Option<(String, Option<String>)> {
    entry_in(tool, &status::tool_dir(tool))
}

fn entry_in(tool: &Tool, root: &Path) -> Option<(String, Option<String>)> {
    let text = fs::read_to_string(root.join(CRATES_FILE)).ok()?;
    let data: Value = serde_json::from_str(&text).ok()?;
    let key = data["installs"]
    .as_object()?
    .keys()
    .find(|key| key.split_whitespace().next() == Some(crate_name(tool)))?;
    let version = key.split_whitespace().nth(1)?.to_string();
    let revision = key
    .rsplit_once('#')
    .map(|(_, rev)| rev.trim_end_matches(')').trim().to_string());
    Some((version, revision))
}

fn latest_crate_version(tool: &Tool) -> Option<String> {
    let url = format!("{CRATES_API}/{}", crate_name(tool));
    let text = run_long("curl", &["-sL", "-A", "yakuda-connect", &url]);
    let data: Value = serde_json::from_str(&text).ok()?;
    let krate = &data["crate"];
    krate["max_stable_version"]
    .as_str()
    .or_else(|| krate["max_version"].as_str())
    .map(str::to_string)
}

pub fn package_install(distro: Distro, packages: &str) -> String {
    match distro {
        Distro::Arch | Distro::CachyOS => format!("sudo pacman -S --needed --noconfirm {packages}"),
        Distro::Fedora => format!("sudo dnf install -y {packages}"),
        Distro::Debian => format!("{{ sudo apt-get update; sudo apt-get install -y {packages}; }}"),
        Distro::Gentoo => format!("sudo emerge --ask --noreplace {packages}"),
        Distro::SteamOs | Distro::Other => "false".to_string(),
    }
}

fn compiler_package(distro: Distro) -> &'static str {
    match distro {
        Distro::Debian => "build-essential",
        Distro::Gentoo => "sys-devel/gcc",
        _ => "gcc",
    }
}

fn rust_packages(distro: Distro) -> Option<&'static str> {
    match distro {
        Distro::Arch | Distro::CachyOS => Some("rust"),
        Distro::Fedora => Some("cargo rust"),
        _ => None,
    }
}

pub fn deps_key(distro: Distro) -> &'static str {
    match distro {
        Distro::Arch | Distro::CachyOS => "arch",
        Distro::Fedora => "fedora",
        Distro::Debian => "debian",
        Distro::Gentoo => "gentoo",
        Distro::SteamOs | Distro::Other => "",
    }
}

fn build_script(tool: &Tool) -> String {
    let distro = distro::detect();
    let root = status::tool_dir(tool).display().to_string();
    let bin = binary_path(tool).display().to_string();
    let link = link_path(tool).display().to_string();
    let say = |key: &str| quote(&i18n::tr(key).replace("{name}", &tool.name));

    let source = if tool.cargo_git.is_empty() {
        quote(crate_name(tool))
    } else if tool.crate_name.is_empty() {
        format!("--git {} --force", quote(&tool.cargo_git))
    } else {
        format!("--git {} --force {}", quote(&tool.cargo_git), quote(&tool.crate_name))
    };

    let deps = tool
    .cargo_sys_deps
    .get(deps_key(distro))
    .map(|list| list.iter().map(|p| quote(p)).collect::<Vec<_>>().join(" "))
    .unwrap_or_default();
    let deps_block = if deps.is_empty() {
        String::new()
    } else {
        format!(
            "step {}\n{} || fail {}\n",
            say("tools_cargo_step_deps"),
                package_install(distro, &deps),
                say("tools_cargo_err_deps")
        )
    };

    let rust_from_distro = rust_packages(distro)
    .map(|packages| format!("    command -v cargo >/dev/null || {}\n", package_install(distro, packages)))
    .unwrap_or_default();

    format!(
        r#"set -o pipefail
        step() {{ echo; printf '\033[1;36m=== %s ===\033[0m\n' "$1"; }}
        fail() {{ echo; printf '\033[1;31m✖ %s\033[0m\n' "$1"; exit 1; }}
        rust_ready() {{
        command -v cargo >/dev/null || return 1
        local v major rest minor
        v=$(rustc --version 2>/dev/null | awk '{{print $2}}')
        major=${{v%%.*}}; rest=${{v#*.}}; minor=${{rest%%.*}}
        [ "${{major:-0}}" -gt {min_major} ] || {{ [ "${{major:-0}}" -eq {min_major} ] && [ "${{minor:-0}}" -ge {min_minor} ]; }}
}}
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
mkdir -p {root_q} && cd {root_q} || exit 1
exec > >(tee {root_q}/{log}) 2>&1

step {step_cc}
command -v cc >/dev/null || {install_cc} || fail {err_cc}

{deps_block}
step {step_rust}
if ! rust_ready; then
{rust_from_distro}    rust_ready || {{ command -v rustup >/dev/null && rustup default stable && rustup update stable; }}
    rust_ready || {{ command -v curl >/dev/null || {install_curl}; {rustup}; }}
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
fi
rust_ready || fail {err_rust}
cargo --version

step {step_build}
PATH={root_q}/bin:$PATH cargo install --locked {source} --root {root_q} || fail {err_build}
[ -x {bin_q} ] || fail {err_build}

mkdir -p "$(dirname {link_q})"
if [ ! -e {link_q} ] || [ -L {link_q} ]; then ln -sfn {bin_q} {link_q}; fi
    echo
    printf '\033[1;32m✔ %s\033[0m\n' {done}
    "#,
    min_major = MIN_RUST.0,
    min_minor = MIN_RUST.1,
    root_q = quote(&root),
            bin_q = quote(&bin),
            link_q = quote(&link),
            step_cc = say("tools_cargo_step_cc"),
            install_cc = package_install(distro, compiler_package(distro)),
            err_cc = say("tools_cargo_err_cc"),
            step_rust = say("tools_cargo_step_rust"),
            rustup = RUSTUP,
            log = LOG_NAME,
            install_curl = package_install(distro, "curl"),
            err_rust = say("tools_cargo_err_rust"),
            step_build = say("tools_cargo_step_build"),
            err_build = say("tools_cargo_err_build"),
            done = say("tools_cargo_done"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::tools::catalog;

    #[test]
    fn script_uses_an_empty_rustup_first() {
        let Some(tool) = catalog::find("obah") else { panic!("obah") };
        let script = build_script(tool);
        let file = std::env::temp_dir().join(format!("yakuda-cargo-{}.sh", std::process::id()));
        fs::write(&file, &script).unwrap_or_else(|err| panic!("{err}"));
        assert!(std::process::Command::new("bash").arg("-n").arg(&file).status().is_ok_and(|status| status.success()));
        let _ = fs::remove_file(file);
        assert!(script.find("rustup default stable") < script.find("sh.rustup.rs"));
    }
}
