use crate::logic::config::settings;
use crate::logic::config::wivrn_config::{self, CompatMode};
use crate::logic::dashboard;
use crate::logic::system::openvr_compat::{self, Layer};
use crate::logic::system::vr_backup;
use std::fs;
use std::path::{Path, PathBuf};

const KEY: &str = "xrizer_question";
const DONE: &str = "done";
const CLOSED_ONCE: &str = "1";
const FIRST: &str = "first";
const STARTS_KEY: &str = "xrizer_vr_starts";
const STARTS_NEEDED: u32 = 3;
const XRIZER: &str = "xrizer";
const SANDBOX: &str = ".var/app";

#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub name: String,
    pub path: String,
    pub xrizer: String,
}

#[derive(Debug, PartialEq)]
enum Finding {
    Ask(Question),
    Uses,
    Nothing,
}

pub fn is_done() -> bool {
    settings::get(KEY).as_deref() == Some(DONE)
}

fn vr_starts() -> u32 {
    settings::get(STARTS_KEY).and_then(|count| count.parse().ok()).unwrap_or(0)
}

pub fn count_vr_start() {
    let starts = vr_starts();
    if starts < STARTS_NEEDED {
        settings::set(STARTS_KEY, &(starts + 1).to_string());
    }
}

pub fn start_with(folder: &Path) -> bool {
    let free = matches!(wivrn_config::compat_mode(), CompatMode::Default) && openvr_compat::autodetect_path().is_empty();
    !is_done() && free && !vr_was_used() && wivrn_config::set_compat_path(folder).is_ok()
}

pub fn finish() {
    settings::set(KEY, DONE);
}

pub fn close() {
    let state = after_close(&settings::get(KEY).unwrap_or_default());
    settings::set(KEY, state);
}

pub fn look() -> Option<Question> {
    if is_done() || dashboard::is_running() || !vr_was_used() {
        return None;
    }
    match judge(&wivrn_config::compat_mode(), &openvr_compat::autodetect_path(), &openvr_compat::candidates()) {
        Finding::Ask(question) => is_time(&question, vr_starts()).then_some(question),
        Finding::Uses => {
            finish();
            None
        }
        Finding::Nothing => None,
    }
}

pub fn switch(question: &Question) -> Result<(), String> {
    if !vr_backup::has_backup() {
        vr_backup::create()?;
    }
    wivrn_config::set_compat_mode(&CompatMode::Path(question.xrizer.clone()))?;
    finish();
    Ok(())
}

fn judge(mode: &CompatMode, automatic: &str, layers: &[Layer]) -> Finding {
    let now = match mode {
        CompatMode::Disabled => return Finding::Nothing,
        CompatMode::Default => automatic,
        CompatMode::Path(path) => path,
    };
    if now.to_lowercase().contains(XRIZER) {
        return Finding::Uses;
    }
    let Some(xrizer) = layers.iter().find(|layer| layer.label == XRIZER && layer.complete) else {
        return Finding::Nothing;
    };
    if same_folder(now, &xrizer.path) {
        return Finding::Uses;
    }
    let known = layers.iter().find(|layer| layer.path == now).map(|layer| layer.label.clone());
    Finding::Ask(Question {
        name: if now.is_empty() { String::new() } else { known.unwrap_or_else(|| openvr_compat::label(Path::new(now))) },
        path: now.to_string(),
        xrizer: xrizer.path.clone(),
    })
}

fn same_folder(one: &str, other: &str) -> bool {
    fs::canonicalize(one).is_ok_and(|one| fs::canonicalize(other).is_ok_and(|other| one == other))
}

fn vr_was_used() -> bool {
    let home = PathBuf::from(std::env::var("HOME").unwrap_or_default());
    let config = wivrn_config::config_file();
    let in_sandbox = config.starts_with(home.join(SANDBOX));
    let used = [home.join(".config/openvr"), home.join(".config/openxr")].iter().all(|dir| dir.is_dir());
    !in_sandbox && used && config.parent().is_some_and(Path::is_dir) && vr_backup::manifest().is_some()
}

fn is_time(question: &Question, starts: u32) -> bool {
    question.path.is_empty() || starts >= STARTS_NEEDED
}

fn after_close(state: &str) -> &'static str {
    if state.is_empty() || state == FIRST { CLOSED_ONCE } else { DONE }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(label: &str, path: &str, complete: bool) -> Layer {
        Layer { path: path.into(), label: label.into(), autodetect: false, complete }
    }

    #[test]
    fn asks_only_when_xrizer_is_there_and_not_in_use() {
        let layers = [layer("OpenComposite", "/opt/OpenComposite", true), layer("xrizer", "/home/a/.local/share/xrizer", true)];
        let ask = |name: &str, path: &str| Finding::Ask(Question { name: name.into(), path: path.into(), xrizer: "/home/a/.local/share/xrizer".into() });
        assert_eq!(judge(&CompatMode::Default, "/opt/OpenComposite", &layers), ask("OpenComposite", "/opt/OpenComposite"));
        assert_eq!(judge(&CompatMode::Path("/opt/VapoR".into()), "", &layers), ask("VapoR", "/opt/VapoR"));
        assert_eq!(judge(&CompatMode::Default, "", &layers), ask("", ""));
        assert_eq!(judge(&CompatMode::Default, "/opt/xrizer", &layers), Finding::Uses);
        assert_eq!(judge(&CompatMode::Path("/home/a/.local/share/xrizer".into()), "", &layers), Finding::Uses);
        assert_eq!(judge(&CompatMode::Disabled, "/opt/OpenComposite", &layers), Finding::Nothing);
        assert_eq!(judge(&CompatMode::Default, "/opt/OpenComposite", &layers[..1]), Finding::Nothing);
        assert_eq!(judge(&CompatMode::Default, "", &[layer("xrizer", "/opt/broken", false)]), Finding::Nothing);
    }

    #[test]
    fn waits_for_three_vr_starts_unless_nothing_is_set() {
        let question = |path: &str| Question { name: String::new(), path: path.into(), xrizer: "/opt/xrizer".into() };
        assert!(!is_time(&question("/opt/opencomposite"), 2));
        assert!(is_time(&question("/opt/opencomposite"), 3));
        assert!(is_time(&question(""), 0));
    }

    #[test]
    fn the_second_close_is_the_last() {
        assert_eq!(after_close(""), CLOSED_ONCE);
        assert_eq!(after_close(FIRST), CLOSED_ONCE);
        assert_eq!(after_close(CLOSED_ONCE), DONE);
    }
}
