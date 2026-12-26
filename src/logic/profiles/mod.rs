pub mod lock;
pub mod openxr;
pub mod pending;
pub mod pictures;
pub mod reset;
pub mod snapshot;
pub mod store;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const ROOT: &str = ".config/yakuda-connect-rust";

pub fn root() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(ROOT)
}

fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    fs::create_dir_all(path.parent().unwrap_or(Path::new("/")))?;
    fs::write(&part, bytes)?;
    fs::rename(part, path)
}

fn remove_file(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
        _ => Ok(()),
    }
}
