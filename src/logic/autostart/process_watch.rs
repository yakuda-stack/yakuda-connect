use std::collections::{HashMap, HashSet};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;

pub const COMMAND_PREFIX: &str = "cmd:";

const PROC_ROOT: &str = "/proc";
const COMM_MAX: usize = 15;
const MAX_ARGS: usize = 48;
const WINDOWS_SYSTEM_DIRS: [&str; 2] = ["/windows/system32/", "/windows/syswow64/"];

pub fn norm(name: &str) -> String {
    let cleaned = name.trim().trim_matches('"').replace('\\', "/");
    let base = cleaned.rsplit('/').next().unwrap_or_default().to_lowercase();
    match base.strip_suffix(".exe") {
        Some(short) => short.to_string(),
        None => base,
    }
}

pub fn match_key(trigger: &str) -> &str {
    let trimmed = trigger.trim_end();
    if let Some(inner) = trimmed.strip_suffix(']')
        && let Some(start) = inner.rfind('[')
        && start + 1 < inner.len()
        {
            return &inner[start + 1..];
        }
        trigger
}

pub fn command_text(trigger: &str) -> Option<&str> {
    trigger
    .trim_start()
    .strip_prefix(COMMAND_PREFIX)
    .map(str::trim)
    .filter(|text| !text.is_empty())
}

pub fn label(trigger: &str) -> &str {
    if let Some(text) = command_text(trigger) {
        return text;
    }
    let trimmed = trigger.trim_end();
    if let Some(inner) = trimmed.strip_suffix(']')
        && let Some(start) = inner.rfind('[')
        && !inner[..start].trim().is_empty()
        {
            return inner[..start].trim_end();
        }
        trigger
}

pub fn snapshot() -> HashSet<String> {
    let own = std::process::id().to_string();
    let mut names = HashSet::new();
    let Ok(entries) = fs::read_dir(PROC_ROOT) else {
        return names;
    };
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let Some(pid) = file_name.to_str() else { continue; };
        if pid == own || !pid.bytes().all(|byte| byte.is_ascii_digit()) {
            continue;
        }
        let dir = entry.path();
        if let Ok(comm) = fs::read_to_string(dir.join("comm")) {
            names.insert(norm(&comm));
        }
        let Ok(raw) = fs::read(dir.join("cmdline")) else { continue; };
        for arg in raw.split(|&byte| byte == 0).take(MAX_ARGS).filter(|arg| !arg.is_empty()) {
            names.insert(norm(&String::from_utf8_lossy(arg)));
        }
    }
    names.remove("");
    names
}

pub fn command_lines() -> Vec<String> {
    let own = std::process::id().to_string();
    let Ok(entries) = fs::read_dir(PROC_ROOT) else {
        return Vec::new();
    };
    entries
    .flatten()
    .filter(|entry| {
        let file_name = entry.file_name();
        let pid = file_name.to_string_lossy();
        pid != own && pid.bytes().all(|byte| byte.is_ascii_digit())
    })
    .filter_map(|entry| fs::read(entry.path().join("cmdline")).ok())
    .filter(|raw| !raw.is_empty())
    .map(|raw| String::from_utf8_lossy(&raw).replace('\0', " ").trim().to_lowercase())
    .collect()
}

pub fn needs_lines(triggers: &[String]) -> bool {
    triggers.iter().any(|trigger| command_text(trigger).is_some())
}

pub fn matches(trigger: &str, names: &HashSet<String>, lines: &[String]) -> bool {
    if let Some(text) = command_text(trigger) {
        let needle = text.to_lowercase();
        return lines.iter().any(|line| line.contains(&needle));
    }
    let key = norm(match_key(trigger));
    if key.is_empty() {
        return false;
    }
    if names.contains(&key) {
        return true;
    }
    key.chars().count() > COMM_MAX && names.contains(&key.chars().take(COMM_MAX).collect::<String>())
}

pub fn all_running(triggers: &[String], names: &HashSet<String>, lines: &[String]) -> bool {
    let mut wanted = triggers.iter().filter(|trigger| !trigger.trim().is_empty()).peekable();
    wanted.peek().is_some() && wanted.all(|trigger| matches(trigger, names, lines))
}

pub fn list_programs(tool_dirs: &[PathBuf]) -> Vec<String> {
    let own = std::process::id().to_string();
    let uid = fs::metadata("/proc/self").map(|meta| meta.uid()).ok();
    let mut seen: HashMap<String, String> = HashMap::new();
    let Ok(entries) = fs::read_dir(PROC_ROOT) else {
        return Vec::new();
    };
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let Some(pid) = file_name.to_str() else { continue; };
        if pid == own || !pid.bytes().all(|byte| byte.is_ascii_digit()) {
            continue;
        }
        if entry.metadata().map(|meta| meta.uid()).ok() != uid {
            continue;
        }
        let dir = entry.path();
        let Ok(raw) = fs::read(dir.join("cmdline")) else { continue; };
        if raw.is_empty() {
            continue;
        }
        let mut names = Vec::new();
        let from_tool = fs::read_link(dir.join("exe")).is_ok_and(|exe| tool_dirs.iter().any(|tool| exe.starts_with(tool)));
        if !from_tool && let Ok(comm) = fs::read_to_string(dir.join("comm")) {
            names.push(comm.trim().to_string());
        }
        for arg in raw.split(|&byte| byte == 0).take(MAX_ARGS) {
            let text = String::from_utf8_lossy(arg).replace('\\', "/");
            let lower = text.to_lowercase();
            if lower.ends_with(".exe") && !WINDOWS_SYSTEM_DIRS.iter().any(|dir| lower.contains(dir)) {
                names.push(text.rsplit('/').next().unwrap_or_default().to_string());
            }
        }
        for name in names {
            let key = norm(&name);
            if !key.is_empty() {
                seen.entry(key).or_insert(name);
            }
        }
    }
    let mut list: Vec<String> = seen.into_values().collect();
    list.sort_by_key(|name| name.to_lowercase());
    list
}
