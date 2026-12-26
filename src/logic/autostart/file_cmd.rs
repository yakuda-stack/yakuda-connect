use crate::logic::system::shell;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

const EXEC_BITS: u32 = 0o111;

pub enum FileCmd {
    Ready(String),
    NeedsExec,
}

pub fn for_file(path: &Path) -> FileCmd {
    let text = path.display().to_string();
    if is_executable(path) {
        return FileCmd::Ready(shell::quote_if_needed(&text));
    }
    if path.extension().is_some_and(|ext| ext == "sh") {
        return FileCmd::Ready(format!("bash {}", shell::quote_if_needed(&text)));
    }
    FileCmd::NeedsExec
}

pub fn make_executable(path: &Path) -> Result<(), String> {
    let mut perms = fs::metadata(path).map_err(|e| e.to_string())?.permissions();
    perms.set_mode(perms.mode() | EXEC_BITS);
    fs::set_permissions(path, perms).map_err(|e| e.to_string())
}

fn is_executable(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|meta| meta.permissions().mode() & EXEC_BITS != 0)
}
