use crate::logic::system::log;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const PACKAGED: &str = "yakuda-connect";
const OWN: &str = "yakuda-connect-rust";
const SYSTEM_DIRS: [&str; 2] = ["/usr/", "/opt/"];
const APPLICATIONS: &str = ".local/share/applications";
const ICON: &str = ".config/yakuda-connect-rust/icon.svg";
const PICTURE: &[u8] = include_bytes!("../../../assets/yakuda-connect.svg");

pub fn app_id() -> &'static str {
    let program = std::env::current_exe().unwrap_or_default();
    if SYSTEM_DIRS.iter().any(|dir| program.starts_with(dir)) {
        return PACKAGED;
    }
    let home = PathBuf::from(std::env::var("HOME").unwrap_or_default());
    if let Err(err) = prepare(&home, &program) {
        log::warn(format!("window icon: {err}"));
    }
    OWN
}

fn prepare(home: &Path, program: &Path) -> io::Result<()> {
    let icon = home.join(ICON);
    write(&icon, PICTURE)?;
    write(&home.join(APPLICATIONS).join(format!("{OWN}.desktop")), entry(program, &icon).as_bytes())
}

fn entry(program: &Path, icon: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=Yakuda Connect\nExec=\"{}\"\nIcon={}\nTerminal=false\nNoDisplay=true\nStartupWMClass={OWN}\n",
        program.display(),
        icon.display()
    )
}

fn write(path: &Path, data: &[u8]) -> io::Result<()> {
    if fs::read(path).is_ok_and(|old| old == data) {
        return Ok(());
    }
    fs::create_dir_all(path.parent().unwrap_or(Path::new("/")))?;
    fs::write(path, data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entry_belongs_to_the_window() -> io::Result<()> {
        let home = std::env::temp_dir().join(format!("yakuda-window-icon-{}", std::process::id()));
        prepare(&home, Path::new("/home/me/my app"))?;
        let text = fs::read_to_string(home.join(APPLICATIONS).join("yakuda-connect-rust.desktop"))?;
        assert!(text.contains("Exec=\"/home/me/my app\"\n") && text.contains("NoDisplay=true"));
        assert!(text.contains(&format!("Icon={}\n", home.join(ICON).display())) && home.join(ICON).is_file());
        fs::remove_dir_all(home)
    }
}
