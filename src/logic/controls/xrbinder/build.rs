use crate::logic::install::distro::{self, Distro};
use crate::logic::system::i18n;
use crate::logic::system::shell::{self, quote};
use crate::logic::tools::{appimage, cargo};
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const DIR: &str = ".config/yakuda-connect-rust/tools/xrbinder";
const PYTHON_DIR: &str = ".config/yakuda-connect/tools/xrbinder";
const URL: &str = "https://gitlab.com/mittorn/xrBinder.git";
const REVISION: &str = "251e19d3d121283b6589b84818453f8138f29e6d";
const OUTPUT: &str = "build/XR_APILAYER_NOVENDOR_xr_binder";
const LIBRARY: &str = "libxrBinder_module.so";
const SERVER: &str = "ipc_server";
const DONE_FILE: &str = ".yakuda-done";
const PATCH_FILE: &str = ".yakuda-patch";
const PATCH_LEVEL: &str = "4";
const FIXES: &str = include_str!("../../../../assets/xrbinder/fixes.pl");
const LOG: &str = include_str!("../../../../assets/xrbinder/log.pl");

pub fn ready() -> bool {
    complete(&root())
}

pub fn library() -> PathBuf {
    root().join(OUTPUT).join(LIBRARY)
}

pub fn server() -> PathBuf {
    root().join(OUTPUT).join(SERVER)
}

pub fn run() -> Result<(), String> {
    if !shell::terminal_available() {
        return Err(i18n::tr("tools_no_terminal"));
    }
    let root = own_root();
    let script = root.join("install.sh");
    let write = || {
        fs::create_dir_all(&root)?;
        let _ = fs::remove_file(root.join(appimage::MARKER_FILE));
        fs::write(root.join("fixes.pl"), FIXES)?;
        fs::write(root.join("log.pl"), LOG)?;
        fs::write(&script, build_script(&root, distro::detect()))
    };
    write().map_err(|err| err.to_string())?;
    shell::run_in_terminal(&format!("bash {}", quote(&script.display().to_string())));
    if complete(&root) && root.join(DONE_FILE).exists() { Ok(()) } else { Err(i18n::tr("xrbinder_build_failed").replace("{path}", &root.join("install.log").display().to_string())) }
}

pub fn delete() -> io::Result<()> {
    match fs::remove_dir_all(own_root()) {
        Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
        _ => Ok(()),
    }
}

fn root() -> PathBuf {
    let own = own_root();
    let python = home().join(PYTHON_DIR);
    if !complete(&own) && complete(&python) { python } else { own }
}

pub fn files(root: &Path) -> [PathBuf; 2] {
    [LIBRARY, SERVER].map(|name| root.join(OUTPUT).join(name))
}

pub fn complete(root: &Path) -> bool {
    let output = root.join(OUTPUT);
    let patched = fs::read_to_string(root.join(PATCH_FILE)).is_ok_and(|level| level.trim() == PATCH_LEVEL);
    patched && output.join(LIBRARY).is_file() && fs::metadata(output.join(SERVER)).is_ok_and(|meta| meta.permissions().mode() & 0o111 != 0)
}

fn packages(distro: Distro) -> &'static str {
    match distro {
        Distro::Debian => "git cmake make g++ perl",
        Distro::Fedora => "git cmake make gcc-c++ perl",
        Distro::Gentoo => "dev-vcs/git dev-build/cmake dev-build/make sys-devel/gcc dev-lang/perl",
        _ => "git cmake make gcc perl",
    }
}

fn build_script(root: &Path, distro: Distro) -> String {
    let say = |key: &str| quote(&i18n::tr(key));
    let output = root.join(OUTPUT);
    format!(
        r#"#!/usr/bin/env bash
ROOT={root}
SRC="$ROOT/src"
BUILD="$ROOT/build"
SHIMS="$SRC/src/layer_shims.cpp"
cd "$ROOT" || exit 1
rm -f "$ROOT/{DONE_FILE}"
exec > >(tee "$ROOT/install.log") 2>&1

step() {{ echo; printf '\033[1;36m=== %s ===\033[0m\n' "$1"; }}
fail() {{ echo; printf '\033[1;31m✖ %s\033[0m\n' "$1"; exit 1; }}
tools() {{ for tool in git cmake make c++ perl; do command -v $tool >/dev/null || return 1; done; }}
get() {{ git -C "$SRC" fetch --depth 1 origin {REVISION} || git -C "$SRC" fetch --depth 1 origin HEAD; }}
compile() {{ cmake --build "$BUILD" -j"$(nproc 2>/dev/null || echo 2)"; }}

step {step_tools}
tools || {install}
tools || fail {err_tools}

step {step_source}
if [ ! -d "$SRC/.git" ]; then
    rm -rf "$SRC"
    git init -q "$SRC" && git -C "$SRC" remote add origin {URL} || fail {err_source}
fi
get && git -C "$SRC" reset -q --hard FETCH_HEAD || fail {err_source}
git -C "$SRC" submodule update --init --depth 1 OpenXR-SDK || git -C "$SRC" submodule update --init OpenXR-SDK || fail {err_source}
git -C "$SRC" log -1 --format='%h %cs %s'

step {step_build}
perl "$ROOT/fixes.pl" "$SHIMS" || fail {err_patch}
cp "$SHIMS" "$ROOT/layer_shims.fixed"
perl "$ROOT/log.pl" "$SHIMS" || cp "$ROOT/layer_shims.fixed" "$SHIMS"
cmake -S "$SRC" -B "$BUILD" -DENABLE_GUI=OFF -DCMAKE_BUILD_TYPE=Release || fail {err_build}
if ! compile; then
    cp "$ROOT/layer_shims.fixed" "$SHIMS"
    perl "$ROOT/log.pl" --fixes-only "$SHIMS" && compile || {{ cp "$ROOT/layer_shims.fixed" "$SHIMS"; compile; }} || fail {err_build}
fi
[ -f {library} ] && [ -x {server} ] || fail {err_build}
echo {PATCH_LEVEL} > "$ROOT/{PATCH_FILE}" && touch "$ROOT/{DONE_FILE}"
echo
printf '\033[1;32m✔ %s\033[0m\n' {done}
"#,
        root = quote(&root.display().to_string()),
        install = cargo::package_install(distro, packages(distro)),
        library = quote(&output.join(LIBRARY).display().to_string()),
        server = quote(&output.join(SERVER).display().to_string()),
        step_tools = say("xrbinder_step_tools"),
        step_source = say("xrbinder_step_source"),
        step_build = say("xrbinder_step_build"),
        err_tools = say("xrbinder_err_tools"),
        err_source = say("xrbinder_err_source"),
        err_patch = say("xrbinder_err_patch"),
        err_build = say("xrbinder_err_build"),
        done = say("xrbinder_done"),
    )
}

pub fn own_root() -> PathBuf {
    home().join(DIR)
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn script_is_valid_bash() {
        let file = std::env::temp_dir().join(format!("yakuda-xrbinder-{}.sh", std::process::id()));
        for distro in [Distro::CachyOS, Distro::Debian, Distro::SteamOs] {
            fs::write(&file, build_script(Path::new("/tmp/it's here"), distro)).unwrap_or_else(|err| panic!("{err}"));
            assert!(Command::new("bash").arg("-n").arg(&file).status().is_ok_and(|status| status.success()));
        }
        let _ = fs::remove_file(file);
    }

    #[test]
    fn needs_the_current_patch() {
        let root = std::env::temp_dir().join(format!("yakuda-xrbinder-{}", std::process::id()));
        let output = root.join(OUTPUT);
        fs::create_dir_all(&output).unwrap_or_else(|err| panic!("{err}"));
        for name in [LIBRARY, SERVER] {
            fs::write(output.join(name), "x").unwrap_or_else(|err| panic!("{err}"));
        }
        fs::write(root.join(PATCH_FILE), "3\n").unwrap_or_else(|err| panic!("{err}"));
        assert!(!complete(&root));
        fs::write(root.join(PATCH_FILE), "4\n").unwrap_or_else(|err| panic!("{err}"));
        assert!(!complete(&root));
        fs::set_permissions(output.join(SERVER), fs::Permissions::from_mode(0o755)).unwrap_or_else(|err| panic!("{err}"));
        assert!(complete(&root));
        let _ = fs::remove_dir_all(root);
    }
}
