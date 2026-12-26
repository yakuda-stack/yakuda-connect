use crate::logic::system::shell;
use std::fs;
use std::path::Path;

const SYSFS_USB: &str = "/sys/bus/usb/devices";

const VENDORS: &[(&str, &str, &[&str])] = &[
    ("2833", "Meta / Oculus", &["quest"]),
    ("2d40", "Pico", &[]),
    ("0bb4", "HTC", &["vive"]),
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum UsbState {
    None,
    Ready,
    Unauthorized,
    UsbOnly,
    NoAdb,
}

impl UsbState {
    pub fn code(self) -> i32 {
        match self {
            UsbState::None => 0,
            UsbState::Ready => 1,
            _ => 2,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            UsbState::None => "usb_state_none",
            UsbState::Ready => "usb_state_ready",
            UsbState::Unauthorized => "usb_state_unauthorized",
            UsbState::UsbOnly => "usb_state_usb_only",
            UsbState::NoAdb => "usb_state_no_adb",
        }
    }
}

pub struct UsbInfo {
    pub state: UsbState,
    pub name: String,
}

impl UsbInfo {
    pub fn is_pico(&self) -> bool {
        self.name.to_lowercase().contains("pico")
    }
}

fn read(path: &Path) -> String {
    fs::read_to_string(path)
    .map(|text| text.trim().to_string())
    .unwrap_or_default()
}

fn is_headset(keywords: &[&str], product: &str) -> bool {
    let product = product.to_lowercase();
    keywords.is_empty() || product.is_empty() || keywords.iter().any(|word| product.contains(word))
}

fn list_headsets() -> Vec<String> {
    let Ok(entries) = fs::read_dir(SYSFS_USB) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
    .filter_map(|entry| entry.ok())
    .filter(|entry| !entry.file_name().to_string_lossy().contains(':'))
    .filter_map(|entry| {
        let path = entry.path();
        let vendor = read(&path.join("idVendor")).to_lowercase();
        let (_, vendor_name, keywords) = VENDORS.iter().find(|(id, _, _)| *id == vendor)?;
        let product = read(&path.join("product"));
        if !is_headset(keywords, &product) {
            return None;
        }
        Some(if product.is_empty() { vendor_name.to_string() } else { product })
    })
    .collect();
    names.sort();
    names
}

fn adb_states() -> Vec<String> {
    shell::run("adb", &["devices"])
    .lines()
    .filter_map(|line| line.split_once('\t'))
    .map(|(_, state)| state.trim().to_string())
    .collect()
}

pub fn scan() -> UsbInfo {
    let Some(name) = list_headsets().into_iter().next() else {
        return UsbInfo { state: UsbState::None, name: String::new() };
    };
    let state = if shell::which("adb").is_none() {
        UsbState::NoAdb
    } else {
        let states = adb_states();
        if states.iter().any(|s| s == "device") {
            UsbState::Ready
        } else if states.iter().any(|s| s == "unauthorized") {
            UsbState::Unauthorized
        } else {
            UsbState::UsbOnly
        }
    };
    UsbInfo { state, name }
}
