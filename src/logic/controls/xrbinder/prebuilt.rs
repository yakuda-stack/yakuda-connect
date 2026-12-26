use crate::logic::controls::xrbinder::build;
use crate::logic::system::i18n;
use crate::logic::tools::{appimage, archive};
use crate::logic::tools::catalog::Tool;
use std::path::Path;

const KEY: &str = "xrbinder";
const NAME: &str = "xrBinder";
const REPO: &str = "yakuda-stack/vr-tools-builds";
const FILE: &str = "xrbinder-x86_64.tar.gz";

pub fn install(report: &dyn Fn(String)) -> Result<(), String> {
    if std::env::consts::ARCH != "x86_64" {
        return Err(i18n::tr("tools_prebuilt_no_fit").replace("{name}", NAME));
    }
    archive::fetch(&tool(), report, &usable)
}

pub fn version() -> Option<String> {
    appimage::installed_version(&tool())
}

pub fn latest() -> Option<String> {
    appimage::latest_version(&tool()).filter(|version| !version.is_empty())
}

pub fn fallback_text(err: &str) -> String {
    archive::fallback_text(NAME, err)
}

fn usable(root: &Path) -> bool {
    build::complete(root) && build::files(root).iter().all(|file| archive::fits(file))
}

fn tool() -> Tool {
    let mut tool = Tool::default();
    tool.key = KEY.into();
    tool.name = NAME.into();
    tool.github_repo = REPO.into();
    tool.asset_match = FILE.into();
    tool
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::tools::{catalog, status};

    #[test]
    fn lands_where_the_own_build_would_be() {
        assert_eq!(status::tool_dir(&tool()), build::own_root());
    }

    #[test]
    fn obah_and_hotas_come_from_the_same_place() {
        for key in ["obah", "xr-hotas"] {
            let Some(found) = catalog::find(key) else { panic!("{key}") };
            assert_eq!(found.github_repo, REPO);
            assert_eq!(found.asset_match, format!("{key}-x86_64.tar.gz"));
            assert!(found.has_method("tarball") && found.has_method("cargo"));
        }
    }
}
