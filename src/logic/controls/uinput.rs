use crate::logic::performance::root::{self, Failure};
use crate::logic::tools::status;
use std::fs;

const DEVICE: &str = "/dev/uinput";
const RULE_FILE: &str = "/etc/udev/rules.d/60-yakuda-connect-uinput.rules";
const RULE: &str = r#"KERNEL=="uinput", SUBSYSTEM=="misc", TAG+="uaccess", OPTIONS+="static_node=uinput""#;
const STEAM: &str = "com.valvesoftware.Steam";
const STEP: &str = "uinput";

pub fn writable() -> bool {
    fs::OpenOptions::new().write(true).open(DEVICE).is_ok()
}

pub fn steam_is_flatpak() -> bool {
    status::flatpak_installed(STEAM)
}

pub fn allow() -> Result<(), Failure> {
    root::run(&[(STEP, script())]).pop().map_or(Ok(()), |outcome| outcome.result)
}

fn script() -> String {
    format!(
        "set -e\nmkdir -p /etc/udev/rules.d\nprintf '%s\\n' '{RULE}' > {RULE_FILE}\nchmod 644 {RULE_FILE}\nmodprobe uinput || true\nudevadm control --reload\nudevadm trigger --action=change --sysname-match=uinput\nudevadm settle --timeout=5 || true"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn the_rule_arrives_unchanged() {
        let dir = std::env::temp_dir().join(format!("yakuda-uinput-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap_or_else(|err| panic!("{err}"));
        let file = dir.join("test.rules");
        let line = script().lines().find(|line| line.starts_with("printf")).unwrap_or_default().replace(RULE_FILE, &file.display().to_string());
        assert!(Command::new("sh").args(["-c", &line]).status().is_ok_and(|status| status.success()));
        assert_eq!(fs::read_to_string(&file).unwrap_or_default().trim_end(), RULE);
        assert!(Command::new("sh").args(["-n", "-c", &script()]).status().is_ok_and(|status| status.success()));
        let _ = fs::remove_dir_all(dir);
    }
}
