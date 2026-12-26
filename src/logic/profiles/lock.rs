use crate::logic::profiles::{store, write};
use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::PathBuf;

const FILE: &str = ".locked.json";

pub fn is_locked(name: &str) -> bool {
    !name.is_empty() && read().contains(name)
}

pub fn active() -> bool {
    is_locked(&store::active())
}

pub fn set(name: &str, on: bool) -> io::Result<()> {
    let mut names = read();
    if on { names.insert(name.to_string()) } else { names.remove(name) };
    write(&path(), serde_json::to_string(&names)?.as_bytes())
}

fn read() -> BTreeSet<String> {
    fs::read_to_string(path()).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

fn path() -> PathBuf {
    store::dir().join(FILE)
}
