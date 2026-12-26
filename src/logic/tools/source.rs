use crate::logic::install::distro::{self, Distro};
use crate::logic::system::i18n;
use crate::logic::system::shell::{self, quote, run_long};
use crate::logic::tools::cargo;
use crate::logic::tools::catalog::Tool;
use crate::logic::tools::status;
use std::fs;
use std::path::PathBuf;

const SCRIPT_NAME: &str = "install.sh";
const REVISION_FILE: &str = ".revision";
const SOURCE_DIR: &str = "source";
const LOCAL_BIN: &str = ".local/bin";

pub fn available(tool: &Tool) -> bool {
    tool.has_method("source")
    && !tool.source_git.is_empty()
    && !tool.source_build.is_empty()
    && !tool.source_bin.is_empty()
    && distro::detect() != Distro::SteamOs
}

pub fn installed(tool: &Tool) -> bool {
    tool.has_method("source") && binary_path(tool).is_file()
}

pub fn root(tool: &Tool) -> PathBuf {
    status::tool_dir(tool).with_file_name(SOURCE_DIR).join(&tool.key)
}

pub fn binary_path(tool: &Tool) -> PathBuf {
    root(tool).join("bin").join(binary_name(tool))
}

pub fn installed_version(tool: &Tool) -> String {
    let revision = installed_revision(tool);
    let short = &revision[..revision.len().min(7)];
    match (tool.source_branch.as_str(), short) {
        (_, "") => String::new(),
        ("", short) => short.to_string(),
        (branch, short) => format!("{branch} · {short}"),
    }
}

pub fn install(tool: &Tool) -> Result<(), String> {
    if !shell::terminal_available() {
        return Err(i18n::tr("tools_no_terminal"));
    }
    let root = root(tool);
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
    fs::remove_dir_all(root(tool)).map_err(|e| e.to_string())
}

pub fn update(tool: &Tool) -> Option<String> {
    let have = installed_revision(tool);
    if have.is_empty() {
        return None;
    }
    let latest = latest_revision(tool)?;
    (!latest.starts_with(&have) && !have.starts_with(&latest)).then(|| latest[..latest.len().min(7)].to_string())
}

fn binary_name(tool: &Tool) -> &str {
    if tool.start_cmd.is_empty() { &tool.key } else { &tool.start_cmd }
}

fn link_path(tool: &Tool) -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
    .join(LOCAL_BIN)
    .join(binary_name(tool))
}

fn installed_revision(tool: &Tool) -> String {
    fs::read_to_string(root(tool).join(REVISION_FILE))
    .map(|text| text.trim().to_string())
    .unwrap_or_default()
}

fn latest_revision(tool: &Tool) -> Option<String> {
    let reference = if tool.source_branch.is_empty() {
        "HEAD".to_string()
    } else {
        format!("refs/heads/{}", tool.source_branch)
    };
    run_long("git", &["ls-remote", &tool.source_git, &reference])
    .split_whitespace()
    .next()
    .map(str::to_string)
}

fn missing_check(distro: Distro) -> &'static str {
    match distro {
        Distro::Arch | Distro::CachyOS => r#"pacman -T "$p" >/dev/null 2>&1"#,
        Distro::Fedora => r#"rpm -q --whatprovides "$p" >/dev/null 2>&1"#,
        Distro::Debian => r#"dpkg -s "$p" >/dev/null 2>&1"#,
        Distro::Gentoo | Distro::SteamOs | Distro::Other => "false",
    }
}

fn build_script(tool: &Tool) -> String {
    let distro = distro::detect();
    let root = root(tool).display().to_string();
    let src = format!("{root}/src");
    let built = format!("{src}/{}", tool.source_bin);
    let bin = binary_path(tool).display().to_string();
    let link = link_path(tool).display().to_string();
    let say = |key: &str| quote(&i18n::tr(key).replace("{name}", &tool.name));

    let deps = tool
    .source_sys_deps
    .get(cargo::deps_key(distro))
    .map(|list| list.iter().map(|p| quote(p)).collect::<Vec<_>>().join(" "))
    .unwrap_or_default();
    let deps_block = if deps.is_empty() {
        String::new()
    } else {
        format!(
            r#"step {step_deps}
            MISSING=()
            for p in {deps}; do {check} || MISSING+=("$p"); done
                if [ ${{#MISSING[@]}} -gt 0 ]; then
                    echo "→ ${{MISSING[*]}}"
                    {install} || fail {err_deps}
                    fi
                    "#,
                step_deps = say("tools_cargo_step_deps"),
                check = missing_check(distro),
                install = cargo::package_install(distro, r#""${MISSING[@]}""#),
                err_deps = say("tools_cargo_err_deps"),
        )
    };

    let branch = if tool.source_branch.is_empty() {
        String::new()
    } else {
        format!("--branch {} ", quote(&tool.source_branch))
    };

    format!(
        r#"set -o pipefail
        step() {{ echo; printf '\033[1;36m=== %s ===\033[0m\n' "$1"; }}
        fail() {{ echo; printf '\033[1;31m✖ %s\033[0m\n' "$1"; exit 1; }}
        mkdir -p {root_q} && cd {root_q} || exit 1

        {deps_block}
        step {step_clone}
        command -v git >/dev/null || fail {err_git}
        rm -rf {src_q}
        git clone --depth 1 {branch}{git} {src_q} || fail {err_clone}
        REV=$(git -C {src_q} rev-parse HEAD)

        step {step_build}
        ( cd {src_q} && {build} ) || fail {err_build}
        [ -x {built_q} ] || fail {err_bin}

        mkdir -p "$(dirname {bin_q})" "$(dirname {link_q})"
        install -m 755 {built_q} {bin_q}
        echo "$REV" > {revision_q}
        if [ ! -e {link_q} ] || [ -L {link_q} ]; then ln -sfn {bin_q} {link_q}; fi
            rm -rf {src_q}
            echo
            printf '\033[1;32m✔ %s\033[0m\n' {done}
            "#,
            root_q = quote(&root),
            src_q = quote(&src),
            built_q = quote(&built),
            bin_q = quote(&bin),
            link_q = quote(&link),
            revision_q = quote(&format!("{root}/{REVISION_FILE}")),
            git = quote(&tool.source_git),
            build = tool.source_build,
            step_clone = say("tools_source_step_clone"),
            err_git = say("tools_source_err_git"),
            err_clone = say("tools_source_err_clone"),
            step_build = say("tools_source_step_build"),
            err_build = say("tools_cargo_err_build"),
            err_bin = say("tools_source_err_bin"),
            done = say("tools_cargo_done"),
    )
}
