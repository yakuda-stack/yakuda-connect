use crate::cli::ARGUMENT;
use crate::logic::audio::auto;
use crate::logic::autostart::remote::{self, Order, Role};
use crate::logic::autostart::{runner, watcher};
use crate::logic::dashboard;
use crate::logic::system::restart;
use crate::logic::system::shell::find_in_path;
use crate::tabs::streaming_tab;
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

pub const COMMAND: &str = "_host";
const ATTACH: &str = "attach";
const TICK: Duration = Duration::from_secs(1);
const POLL: Duration = Duration::from_millis(200);
const START_TIMEOUT: Duration = Duration::from_secs(20);
const LEAVE_TIMEOUT: Duration = Duration::from_secs(15);

pub fn launch(attach: bool) -> bool {
    let Some(program) = restart::program() else {
        return false;
    };
    let mut command = if find_in_path("setsid") {
        let mut command = Command::new("setsid");
        command.arg(program);
        command
    } else {
        let mut command = Command::new(program);
        command.process_group(0);
        command
    };
    command.args([ARGUMENT, COMMAND]).args(attach.then_some(ATTACH));
    command.current_dir("/").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let Ok(mut child) = command.spawn() else {
        return false;
    };
    let deadline = Instant::now() + START_TIMEOUT;
    while Instant::now() < deadline {
        if remote::ask(Role::Host, Order::Ready) == Some(1) {
            return true;
        }
        if !matches!(child.try_wait(), Ok(None)) {
            return false;
        }
        thread::sleep(POLL);
    }
    false
}

pub fn wait_gone() -> bool {
    let deadline = Instant::now() + LEAVE_TIMEOUT;
    while remote::alive(Role::Host) {
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(POLL);
    }
    true
}

pub fn run(value: Option<&str>) -> i32 {
    let quit = Arc::new(AtomicBool::new(false));
    for signal in [SIGTERM, SIGINT] {
        let _ = signal_hook::flag::register(signal, Arc::clone(&quit));
    }
    let _ = signal_hook::flag::register(SIGHUP, Arc::new(AtomicBool::new(false)));

    if !remote::serve(Role::Host) {
        return 1;
    }
    watcher::set_host();
    let started = value == Some(ATTACH) || start();
    if started && dashboard::is_running() {
        remote::set_ready();
        auto::spawn_when(|| !remote::alive(Role::App), || {});
        watch(&quit);
    }
    runner::stop_everything();
    auto::release();
    remote::close(Role::Host);
    i32::from(!started)
}

fn start() -> bool {
    dashboard::start(&streaming_tab::gpu_env()).is_ok() && !dashboard::exited_early()
}

fn watch(quit: &AtomicBool) {
    loop {
        thread::sleep(TICK);
        if quit.load(Ordering::SeqCst) {
            runner::stop_everything();
            if dashboard::is_own() {
                dashboard::stop();
            }
            return;
        }
        let news = watcher::step();
        if news == Some(watcher::POWEROFF_KEY) {
            if !dashboard::stop() || !start() {
                return;
            }
        } else if !dashboard::is_running() {
            return;
        }
    }
}
