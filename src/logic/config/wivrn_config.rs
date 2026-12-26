//schreibt openvr-compat-path in WiVRns config.json

use crate::logic::install::{wivrn_flatpak_installed, WIVRN_FLATPAK_ID};
use crate::logic::system::i18n;
use crate::logic::system::shell::find_in_path;
use serde_json::{Map, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const COMPAT_KEY: &str = "openvr-compat-path";
const STEAMVR_LH_KEY: &str = "use-steamvr-lh";
const LH_EXTRAPOLATION_KEY: &str = "lh-max-extrapolation";
const LH_EXTRAPOLATION_DEFAULT: i64 = 50;
const LH_STICK_DEADZONE_KEY: &str = "lh-stick-deadzone";
const LH_STICK_DEADZONE_MAX: f64 = 0.9;
const ENCODER_KEY: &str = "encoder";
const DEVICE_KEY: &str = "device";
const PORT_KEY: &str = "port";
const DEFAULT_PORT: u16 = 9757;
const BIT_DEPTH_KEY: &str = "bit-depth";
const TCP_ONLY_KEY: &str = "tcp-only";
const HOSTNAME_KEY: &str = "hostname";
const PUBLISH_KEY: &str = "publish-service";
const MIN_PORT: u16 = 1024;

pub struct Net {
    pub bit10: bool,
    pub tcp_only: bool,
    pub hostname: String,
    pub manual: bool,
    pub port: u16,
}

pub fn config_file() -> PathBuf {
    let home = PathBuf::from(std::env::var("HOME").unwrap_or_default());
    if !find_in_path("wivrn-server") && wivrn_flatpak_installed() {
        home.join(".var/app")
        .join(WIVRN_FLATPAK_ID)
        .join("config/wivrn/config.json")
    } else {
        home.join(".config/wivrn/config.json")
    }
}

fn write_err(e: std::io::Error) -> String {
    i18n::tr("wivrn_config_err_write").replace("{err}", &e.to_string())
}

fn read(path: &Path) -> Result<Map<String, Value>, String> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Map::new()),
        Err(e) => return Err(write_err(e)),
    };
    if text.trim().is_empty() {
        return Ok(Map::new());
    }
    match serde_json::from_str::<Value>(&text) {
        Ok(Value::Object(map)) => Ok(map),
        _ => Err(i18n::tr("wivrn_config_err_read").replace("{path}", &path.display().to_string())),
    }
}

fn write_atomic(path: &Path, map: &Map<String, Value>) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(write_err)?;
    }
    let text = serde_json::to_string_pretty(map).unwrap_or_default();

    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);

    fs::write(&tmp, text).map_err(write_err)?;
    fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600)).map_err(write_err)?;
    fs::rename(&tmp, path).map_err(write_err)
}

pub fn compat_path() -> Option<String> {
    read(&config_file())
    .ok()?
    .get(COMPAT_KEY)?
    .as_str()
    .map(|s| s.to_string())
}

pub enum CompatMode {
    Default,
    Disabled,
    Path(String),
}

pub fn compat_mode() -> CompatMode {
    let Ok(map) = read(&config_file()) else {
        return CompatMode::Default;
    };
    match map.get(COMPAT_KEY) {
        Some(Value::Null) => CompatMode::Disabled,
        Some(Value::String(path)) => CompatMode::Path(path.clone()),
        _ => CompatMode::Default,
    }
}

pub fn set_compat_mode(mode: &CompatMode) -> Result<(), String> {
    change(|map| match mode {
        CompatMode::Default => {
            map.shift_remove(COMPAT_KEY);
        }
        CompatMode::Disabled => {
            map.insert(COMPAT_KEY.to_string(), Value::Null);
        }
        CompatMode::Path(path) => {
            map.insert(COMPAT_KEY.to_string(), Value::String(path.clone()));
        }
    })
}

pub fn set_compat_path(folder: &Path) -> Result<(), String> {
    let path = config_file();
    let mut map = read(&path)?;
    map.insert(COMPAT_KEY.to_string(), Value::String(folder.display().to_string()));
    write_atomic(&path, &map)
}

pub fn clear_compat_path(folder: &str) {
    let path = config_file();
    let Ok(mut map) = read(&path) else {
        return;
    };
    if map.get(COMPAT_KEY).and_then(|v| v.as_str()) != Some(folder) {
        return;
    }
    map.shift_remove(COMPAT_KEY);
    let _ = write_atomic(&path, &map);
}

pub fn steamvr_lh() -> bool {
    read(&config_file())
    .ok()
    .and_then(|map| map.get(STEAMVR_LH_KEY)?.as_bool())
    .unwrap_or(false)
}

pub fn set_steamvr_lh(on: bool) -> Result<(), String> {
    let path = config_file();
    let mut map = read(&path)?;
    map.insert(STEAMVR_LH_KEY.to_string(), Value::Bool(on));
    write_atomic(&path, &map)
}

pub fn lh_clamp() -> bool {
    read(&config_file())
    .ok()
    .is_some_and(|map| map.get(LH_EXTRAPOLATION_KEY).is_some_and(Value::is_number))
}

pub fn lh_extrapolation() -> i64 {
    read(&config_file())
    .ok()
    .and_then(|map| map.get(LH_EXTRAPOLATION_KEY)?.as_i64())
    .unwrap_or(LH_EXTRAPOLATION_DEFAULT)
}

pub fn set_lh_extrapolation(ms: i64) -> Result<(), String> {
    let path = config_file();
    let mut map = read(&path)?;
    map.insert(LH_EXTRAPOLATION_KEY.to_string(), Value::from(ms));
    write_atomic(&path, &map)
}

pub fn reset_lh_extrapolation() -> Result<(), String> {
    set_lh_extrapolation(LH_EXTRAPOLATION_DEFAULT)
}

pub fn lh_stick_deadzone() -> f64 {
    read(&config_file())
    .ok()
    .and_then(|map| map.get(LH_STICK_DEADZONE_KEY)?.as_f64())
    .map_or(0.0, stick_step)
}

pub fn set_lh_stick_deadzone(value: f64) -> Result<(), String> {
    let path = config_file();
    let mut map = read(&path)?;
    map.insert(LH_STICK_DEADZONE_KEY.to_string(), Value::from(stick_step(value)));
    write_atomic(&path, &map)
}

fn stick_step(value: f64) -> f64 {
    (value.clamp(0.0, LH_STICK_DEADZONE_MAX) * 20.0).round() * 5.0 / 100.0
}

pub fn set_lh_clamp(on: bool) -> Result<(), String> {
    let path = config_file();
    let mut map = read(&path)?;
    if !on {
        map.shift_remove(LH_EXTRAPOLATION_KEY);
    } else if !map.get(LH_EXTRAPOLATION_KEY).is_some_and(Value::is_number) {
        map.insert(LH_EXTRAPOLATION_KEY.to_string(), Value::from(LH_EXTRAPOLATION_DEFAULT));
    }
    write_atomic(&path, &map)
}

pub fn encoder() -> String {
    let Ok(map) = read(&config_file()) else {
        return "auto".to_string();
    };
    let value = match map.get(ENCODER_KEY) {
        Some(Value::Array(list)) => list.first(),
        other => other,
    };
    let name = match value {
        Some(Value::String(name)) => Some(name.as_str()),
        Some(Value::Object(obj)) => obj.get(ENCODER_KEY).and_then(Value::as_str),
        _ => None,
    };
    name.unwrap_or("auto").to_lowercase()
}

pub fn set_encoder(name: &str, device: &str) -> Result<(), String> {
    let path = config_file();
    let mut map = read(&path)?;
    if name == "auto" {
        map.shift_remove(ENCODER_KEY);
    } else {
        let mut obj = match map.get(ENCODER_KEY) {
            Some(Value::Object(old)) if old.get(ENCODER_KEY).and_then(Value::as_str) == Some(name) => old.clone(),
            _ => Map::new(),
        };
        obj.insert(ENCODER_KEY.to_string(), Value::String(name.to_string()));
        if device.is_empty() {
            obj.shift_remove(DEVICE_KEY);
        } else {
            obj.insert(DEVICE_KEY.to_string(), Value::String(device.to_string()));
        }
        map.insert(ENCODER_KEY.to_string(), Value::Object(obj));
    }
    write_atomic(&path, &map)
}

pub fn port() -> u16 {
    read(&config_file())
    .ok()
    .and_then(|map| map.get(PORT_KEY)?.as_u64())
    .and_then(|n| u16::try_from(n).ok())
    .filter(|&n| n != 0)
    .unwrap_or(DEFAULT_PORT)
}

pub fn default_port() -> u16 {
    DEFAULT_PORT
}

pub fn net() -> Net {
    let map = read(&config_file()).unwrap_or_default();
    Net {
        bit10: map.get(BIT_DEPTH_KEY).and_then(Value::as_i64) == Some(10),
        tcp_only: map.get(TCP_ONLY_KEY) == Some(&Value::Bool(true)),
        hostname: map.get(HOSTNAME_KEY).and_then(Value::as_str).unwrap_or_default().to_string(),
        manual: map.get(PUBLISH_KEY) == Some(&Value::Null),
        port: port(),
    }
}

pub fn set_bit10(on: bool) -> Result<(), String> {
    change(|map| {
        if on {
            map.insert(BIT_DEPTH_KEY.to_string(), Value::from(10));
        } else {
            map.shift_remove(BIT_DEPTH_KEY);
        }
    })
}

pub fn set_tcp_only(on: bool) -> Result<(), String> {
    change(|map| {
        if on {
            map.insert(TCP_ONLY_KEY.to_string(), Value::Bool(true));
        } else {
            map.shift_remove(TCP_ONLY_KEY);
        }
    })
}

pub fn set_hostname(name: &str) -> Result<(), String> {
    let name = name.trim();
    change(|map| {
        if name.is_empty() {
            map.shift_remove(HOSTNAME_KEY);
        } else {
            map.insert(HOSTNAME_KEY.to_string(), Value::String(name.to_string()));
        }
    })
}

pub fn set_manual_discovery(on: bool) -> Result<(), String> {
    change(|map| {
        if on {
            map.insert(PUBLISH_KEY.to_string(), Value::Null);
        } else {
            map.shift_remove(PUBLISH_KEY);
        }
    })
}

pub fn set_port(port: u16) -> Result<(), String> {
    change(|map| {
        if port == DEFAULT_PORT || port < MIN_PORT {
            map.shift_remove(PORT_KEY);
        } else {
            map.insert(PORT_KEY.to_string(), Value::from(port));
        }
    })
}

fn change(edit: impl FnOnce(&mut Map<String, Value>)) -> Result<(), String> {
    let path = config_file();
    let mut map = read(&path)?;
    edit(&mut map);
    write_atomic(&path, &map)
}
