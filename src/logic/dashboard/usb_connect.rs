use crate::logic::config::wivrn_config;
use crate::logic::install::wivrn_apk;
use crate::logic::system::shell;
use std::thread;
use std::time::{Duration, Instant};

const HEADSET_PORT: u16 = 9757;
const CLIENT_URI: &str = "wivrn+tcp://localhost";
const PACKAGE_PREFIX: &str = "org.meumeu.wivrn";
const FAST_APP: &str = "org.meumeu.wivrn.fast";
const DEADLINE: Duration = Duration::from_secs(90);
const ROUND_PAUSE: Duration = Duration::from_secs(2);

#[derive(Clone, Copy)]
pub enum ConnectResult {
    Started,
    NoHeadset,
    TunnelFailed,
    NoApp,
}

impl ConnectResult {
    pub fn key(self) -> &'static str {
        match self {
            ConnectResult::Started => "usb_connect_started",
            ConnectResult::NoHeadset => "usb_connect_no_headset",
            ConnectResult::TunnelFailed => "usb_connect_tunnel_failed",
            ConnectResult::NoApp => "usb_connect_no_app",
        }
    }
}

fn open_tunnel(serial: &str) -> bool {
    let headset = format!("tcp:{HEADSET_PORT}");
    let pc = format!("tcp:{}", wivrn_config::port());
    shell::run_ok("adb", &["-s", serial, "reverse", &headset, &pc])
}

fn installed_packages(serial: &str) -> Vec<String> {
    shell::run("adb", &["-s", serial, "shell", "pm", "list", "packages", PACKAGE_PREFIX])
    .lines()
    .filter_map(|line| line.trim().strip_prefix("package:"))
    .filter(|name| *name != FAST_APP)
    .map(str::to_string)
    .collect()
}

fn start_client(serial: &str, package: Option<&str>) -> bool {
    let mut args = vec!["-s", serial, "shell", "am", "start", "-a", "android.intent.action.VIEW", "-d", CLIENT_URI];
    args.extend(package);
    !shell::run("adb", &args).contains("Error:")
}

fn try_connect() -> ConnectResult {
    let Some(serial) = wivrn_apk::ready_serial() else {
        return ConnectResult::NoHeadset;
    };
    if !open_tunnel(&serial) {
        return ConnectResult::TunnelFailed;
    }
    let packages = installed_packages(&serial);
    let candidates = packages.iter().map(|name| Some(name.as_str())).chain([None]);
    for package in candidates {
        if start_client(&serial, package) {
            return ConnectResult::Started;
        }
    }
    ConnectResult::NoApp
}

pub fn connect(on_wait: &dyn Fn()) -> ConnectResult {
    let deadline = Instant::now() + DEADLINE;
    loop {
        let result = try_connect();
        let retry = matches!(result, ConnectResult::NoHeadset | ConnectResult::TunnelFailed);
        if !retry || Instant::now() >= deadline {
            return result;
        }
        on_wait();
        thread::sleep(ROUND_PAUSE);
    }
}
