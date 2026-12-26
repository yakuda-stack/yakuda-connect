use crate::logic::performance::root::{self, Failure};
use crate::logic::system::shell;
use std::fs;
use std::path::Path;

pub const CONF_FILE: &str = "/etc/NetworkManager/conf.d/99-yakuda-connect-wifi-powersave.conf";
const NET_DIR: &str = "/sys/class/net";
const STEP: &str = "wifipower";

pub fn interfaces() -> Vec<String> {
    wireless_below(Path::new(NET_DIR))
}

pub fn connected() -> bool {
    let route = shell::run("ip", &["route", "show", "default"]);
    default_device(&route).is_some_and(|device| interfaces().iter().any(|name| name == device))
}

pub fn networkmanager_active() -> bool {
    shell::run("systemctl", &["is-active", "NetworkManager"]).trim() == "active"
}

pub fn is_persistent() -> bool {
    Path::new(CONF_FILE).is_file()
}

pub fn powersave_on() -> Option<bool> {
    let iw = shell::system_tool("iw")?.display().to_string();
    let states: Vec<bool> = interfaces()
        .iter()
        .filter_map(|device| {
            let text = shell::run(&iw, &["dev", device, "get", "power_save"]).to_lowercase();
            if text.contains("power save: on") {
                Some(true)
            } else if text.contains("power save: off") {
                Some(false)
            } else {
                None
            }
        })
        .collect();
    if states.is_empty() { None } else { Some(states.contains(&true)) }
}

pub fn script(off: bool) -> String {
    script_for(off, &interfaces())
}

pub fn apply(off: bool) -> Result<(), Failure> {
    root::run(&[(STEP, script(off))]).pop().map_or(Ok(()), |outcome| outcome.result)
}

pub fn manual_commands(off: bool) -> String {
    let mut devices = interfaces();
    if devices.is_empty() {
        devices.push("wlan0".to_string());
    }
    let mut lines = if off {
        vec![format!("sudo tee {CONF_FILE} > /dev/null <<'EOF'"), file_content().trim_end().to_string(), "EOF".to_string()]
    } else {
        vec![format!("sudo rm -f {CONF_FILE}")]
    };
    let state = if off { "off" } else { "on" };
    lines.extend(devices.iter().map(|device| format!("sudo iw dev {device} set power_save {state}")));
    lines.join("\n")
}

fn script_for(off: bool, devices: &[String]) -> String {
    let state = if off { "off" } else { "on" };
    let iw: String = devices.iter().map(|device| format!("iw dev {device} set power_save {state} || true\n")).collect();
    if off {
        format!(
            "set -e\nmkdir -p /etc/NetworkManager/conf.d\ncat > {CONF_FILE} <<'YKEOF'\n{}YKEOF\nchmod 0644 {CONF_FILE}\n{iw}",
            file_content()
        )
    } else {
        format!("rm -f {CONF_FILE}\n{iw}")
    }
}

fn file_content() -> String {
    format!(
        "# Angelegt von yakuda-connect.\n# WLAN-Energiesparen aus, gegen Ruckler beim VR-Streaming.\n# Entfernen mit:  sudo rm {CONF_FILE}\n[connection]\nwifi.powersave = 2\n"
    )
}

fn default_device(route: &str) -> Option<&str> {
    let mut words = route.split_whitespace();
    words.find(|word| *word == "dev")?;
    words.next()
}

fn wireless_below(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().join("wireless").is_dir())
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_card_of_the_default_route() {
        assert_eq!(default_device("default via 192.168.1.1 dev wlan0 proto dhcp metric 600\n"), Some("wlan0"));
        assert_eq!(default_device(""), None);
    }

    #[test]
    fn only_wifi_cards_count() {
        let dir = std::env::temp_dir().join(format!("yc-wifi-{}", std::process::id()));
        fs::create_dir_all(dir.join("wlan0/wireless")).unwrap();
        fs::create_dir_all(dir.join("eth0")).unwrap();
        assert_eq!(wireless_below(&dir), ["wlan0"]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn turning_it_on_again_removes_only_our_file() {
        assert_eq!(script_for(false, &["wlan0".to_string()]), format!("rm -f {CONF_FILE}\niw dev wlan0 set power_save on || true\n"));
    }
}
