use crate::logic::controls::openxr::config;
use crate::logic::controls::xrbinder::{build, steam_flatpak};
use crate::logic::system::shell::{self, run_ok};
use serde_json::{Value, json};
use std::fs;
use std::io;
use std::net::UdpSocket;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

pub const LAYER: &str = "XR_APILAYER_NOVENDOR_xr_binder";
pub(super) const MANIFEST: &str = "openxr/1/api_layers/implicit.d/yakuda-xrbinder.json";
const SERVICE: &str = "yakuda-xrbinder-ipc.service";
pub(super) const CONFIG_DIR: &str = "xrBinder";
const CONFIG: &str = "xrBinder.ini";
pub(super) const DEBUG_LOG: &str = "xrBinder/yakuda-debug.log";
pub const MANAGED: &str = "# yakuda-connect: managed";
const MAX_LOG: u64 = 2 * 1024 * 1024;
pub const PORT: u16 = 9011;
const TRIES: u32 = 20;
const WAIT: Duration = Duration::from_millis(100);

pub fn enabled() -> bool {
    let text = fs::read_to_string(manifest()).unwrap_or_default();
    let data: Value = serde_json::from_str(&text).unwrap_or_default();
    data["api_layer"]["library_path"].as_str().is_some_and(|path| Path::new(path) == build::library())
}

pub fn enable() -> io::Result<()> {
    write_config(CONFIG, &config::render(&[], ""))?;
    write(&manifest(), manifest_text(&build::library()).as_bytes())?;
    steam_flatpak::sync();
    start_service();
    Ok(())
}

pub(super) fn manifest_text(library: &Path) -> String {
    let data = json!({
        "file_format_version": "1.0.0",
        "api_layer": {
            "name": LAYER,
            "disable_environment": format!("{LAYER}_DISABLE"),
            "api_version": "1.0",
            "implementation_version": "1",
            "description": "xrBinder (managed by yakuda-connect)",
            "library_path": library,
        },
    });
    format!("{data:#}\n")
}

pub fn write_config(name: &str, text: &str) -> io::Result<()> {
    let path = config_home().join(CONFIG_DIR).join(name);
    keep_foreign(&path)?;
    write(&path, text.as_bytes())?;
    steam_flatpak::write_config(name, text);
    Ok(())
}

pub fn disable() {
    if enabled() {
        let _ = fs::remove_file(manifest());
    }
    steam_flatpak::remove();
    stop_service();
    if fs::remove_file(service()).is_ok() {
        run_ok("systemctl", &["--user", "daemon-reload"]);
    }
}

pub fn on_app_start() {
    if !build::ready() || !enabled() {
        return;
    }
    let log = log();
    if fs::metadata(&log).is_ok_and(|meta| meta.len() > MAX_LOG) {
        let _ = fs::rename(&log, log.with_extension("log.old"));
    }
    steam_flatpak::sync();
    start_service();
}

pub fn stop_service() {
    if service().exists() {
        run_ok("systemctl", &["--user", "disable", "--now", SERVICE]);
    }
    run_ok("pkill", &["-f", &format!("^{}", build::server().display())]);
    for _ in 0..TRIES {
        if !running() {
            break;
        }
        thread::sleep(WAIT);
    }
}

fn start_service() {
    if running() {
        return;
    }
    let server = build::server();
    let unit = format!(
        "[Unit]\nDescription=xrBinder IPC bus (yakuda-connect)\n\n[Service]\nExecStart=\"{}\" {PORT}\nRestart=on-failure\nRestartSec=2\n\n[Install]\nWantedBy=default.target\n",
        server.display()
    );
    if shell::find_in_path("systemctl")
        && write(&service(), unit.as_bytes()).is_ok()
        && run_ok("systemctl", &["--user", "daemon-reload"])
        && run_ok("systemctl", &["--user", "enable", "--now", SERVICE])
        && wait_until_running()
    {
        return;
    }
    let child = Command::new(server).arg(PORT.to_string()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0).spawn();
    if let Ok(mut child) = child {
        thread::spawn(move || child.wait());
        wait_until_running();
    }
}

fn wait_until_running() -> bool {
    (0..TRIES).any(|_| {
        thread::sleep(WAIT);
        running()
    })
}

pub fn running() -> bool {
    UdpSocket::bind(("127.0.0.1", PORT)).is_err_and(|err| err.kind() == io::ErrorKind::AddrInUse)
}

pub(super) fn keep_foreign(path: &Path) -> io::Result<()> {
    let Ok(text) = fs::read_to_string(path) else { return Ok(()); };
    if text.lines().next().is_some_and(|line| line.trim() == MANAGED) {
        return Ok(());
    }
    let mut number = 1;
    let backup = |number: u32| path.with_extension(format!("ini.bak-{number}"));
    while backup(number).exists() {
        number += 1;
    }
    fs::copy(path, backup(number)).map(|_| ())
}

pub(super) fn write(path: &Path, data: &[u8]) -> io::Result<()> {
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    fs::create_dir_all(path.parent().unwrap_or(Path::new("/")))?;
    fs::write(&part, data)?;
    fs::rename(part, path)
}

pub fn log() -> PathBuf {
    let own = config_home().join(DEBUG_LOG);
    let time = |path: &Path| fs::metadata(path).and_then(|meta| meta.modified()).ok();
    steam_flatpak::log().filter(|log| time(log) > time(&own)).unwrap_or(own)
}

pub fn manifest() -> PathBuf {
    folder("XDG_DATA_HOME", ".local/share").join(MANIFEST)
}

fn service() -> PathBuf {
    config_home().join("systemd/user").join(SERVICE)
}

pub(super) fn config_home() -> PathBuf {
    folder("XDG_CONFIG_HOME", ".config")
}

fn folder(name: &str, default: &str) -> PathBuf {
    std::env::var_os(name).map(PathBuf::from).filter(|path| path.is_absolute()).unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(default))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_values_come_first() {
        let text = config::render(&[], "");
        let first = text.find('[').unwrap_or_default();
        assert!(["serverPort", "ipcMode", "startupProfile"].iter().all(|key| text.find(key).is_some_and(|place| place < first)));
        assert!(text.starts_with(MANAGED));
        assert!(text.contains("[source.yc_off_bool]\nactionType = action_bool\n[source."));
    }

    #[test]
    fn foreign_config_is_kept_once() {
        let dir = std::env::temp_dir().join(format!("yakuda-xrbinder-config-{}", std::process::id()));
        let file = dir.join("xrBinder.ini");
        write(&file, b"mine = 1\n").and_then(|()| keep_foreign(&file)).unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(fs::read_to_string(dir.join("xrBinder.ini.bak-1")).unwrap_or_default(), "mine = 1\n");
        write(&file, config::render(&[], "").as_bytes()).and_then(|()| keep_foreign(&file)).unwrap_or_else(|err| panic!("{err}"));
        assert!(!dir.join("xrBinder.ini.bak-2").exists());
        let _ = fs::remove_dir_all(dir);
    }
}
