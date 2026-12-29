use crate::logic::system::{log, scale};
use std::env;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

const APPIMAGE: &str = "APPIMAGE";
const DELETED: &str = " (deleted)";

static OTHER: OnceLock<PathBuf> = OnceLock::new();
static ASKED: AtomicBool = AtomicBool::new(false);

pub fn ask() {
    ASKED.store(true, Ordering::SeqCst);
    let _ = slint::quit_event_loop();
}

pub fn ask_for(program: PathBuf) {
    let _ = OTHER.set(program);
    ask();
}

pub fn run_if_asked() {
    if !ASKED.load(Ordering::SeqCst) {
        return;
    }
    let Some(program) = OTHER.get().cloned().or_else(program) else {
        log::warn("restart: program not found");
        return;
    };
    log::info(format!("restart: {}", program.display()));
    let err = scale::keep_from(Command::new(&program).args(env::args_os().skip(1))).exec();
    log::warn(format!("restart: {err}"));
    eprintln!("{}: {err}", program.display());
}

pub fn program() -> Option<PathBuf> {
    if let Some(image) = env::var_os(APPIMAGE).map(PathBuf::from).filter(|image| image.is_file()) {
        return Some(image);
    }
    let program = env::current_exe().ok()?;
    Some(without_mark(&program.to_string_lossy()))
}

fn without_mark(program: &str) -> PathBuf {
    program.strip_suffix(DELETED).unwrap_or(program).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_program_after_an_update() {
        assert_eq!(without_mark("/usr/bin/yakuda-connect (deleted)"), PathBuf::from("/usr/bin/yakuda-connect"));
        assert_eq!(without_mark("/usr/bin/yakuda-connect"), PathBuf::from("/usr/bin/yakuda-connect"));
    }
}
