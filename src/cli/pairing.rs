use crate::cli::screen::{bold, dim, green, interactive, red, say, yellow};
use crate::logic::autostart::remote::{self, Order};
use crate::logic::dashboard::{self, headsets};
use crate::logic::system::i18n::tr;
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

const TICK: Duration = Duration::from_millis(200);
const TOO_EARLY: Duration = Duration::from_millis(300);

pub fn run(_: Option<&str>) -> i32 {
    if !dashboard::is_running() {
        say(yellow(&tr("cli_pairing_no_server")));
        return 1;
    }
    let done = Arc::new(AtomicBool::new(false));
    let signals: Vec<_> = [SIGINT, SIGTERM, SIGHUP].into_iter().filter_map(|signal| signal_hook::flag::register(signal, Arc::clone(&done)).ok()).collect();

    say(dim(&tr("cli_pairing_waiting")));
    remote::ask_all(Order::Pause);
    let pin = headsets::start_pairing();
    if let Some(pin) = &pin {
        say("");
        say(format!("   {}", bold(&green(&format!("PIN:  {pin}")))));
        say("");
        say(tr("cli_pairing_hint"));
        if interactive() {
            wait_for_enter(Arc::clone(&done));
        }
        while !done.load(Ordering::SeqCst) && headsets::pairing_running() {
            thread::sleep(TICK);
        }
    }
    headsets::stop_pairing();
    remote::ask_all(Order::Resume);
    for signal in signals {
        signal_hook::low_level::unregister(signal);
    }
    if pin.is_none() {
        say(red(&tr("cli_pairing_failed")));
        return 1;
    }
    say(tr("cli_pairing_off"));
    0
}

fn wait_for_enter(done: Arc<AtomicBool>) {
    let start = Instant::now();
    thread::spawn(move || {
        while io::stdin().read_line(&mut String::new()).is_ok_and(|size| size > 0) {
            if start.elapsed() > TOO_EARLY {
                break;
            }
        }
        done.store(true, Ordering::SeqCst);
    });
}
