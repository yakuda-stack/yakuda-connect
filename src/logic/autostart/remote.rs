use crate::logic::autostart::{runner, watcher};
use crate::logic::system::log;
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const FOLDER: &str = ".cache/yakuda-connect-rust";
const TIMEOUT: Duration = Duration::from_secs(20);

static READY: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    App,
    Host,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    Ready,
    Count,
    Stop,
    Reset,
    Pause,
    Resume,
}

const ORDERS: [(Order, &str); 6] = [
    (Order::Ready, "ready"),
    (Order::Count, "count"),
    (Order::Stop, "stop"),
    (Order::Reset, "reset"),
    (Order::Pause, "pause"),
    (Order::Resume, "resume"),
];

pub fn serve(role: Role) -> bool {
    if alive(role) {
        return false;
    }
    let path = path(role);
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::remove_file(&path);
    let listener = match UnixListener::bind(&path) {
        Ok(listener) => listener,
        Err(err) => {
            log::warn(format!("{}: {err}", path.display()));
            return false;
        }
    };
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || reply(&stream));
        }
    });
    true
}

pub fn set_ready() {
    READY.store(true, Ordering::SeqCst);
}

pub fn close(role: Role) {
    let _ = fs::remove_file(path(role));
}

pub fn alive(role: Role) -> bool {
    UnixStream::connect(path(role)).is_ok()
}

pub fn ask(role: Role, order: Order) -> Option<usize> {
    let stream = UnixStream::connect(path(role)).ok()?;
    stream.set_read_timeout(Some(TIMEOUT)).ok()?;
    writeln!(&stream, "{}", word(order)).ok()?;
    let mut answer = String::new();
    BufReader::new(&stream).read_line(&mut answer).ok()?;
    answer.trim().parse().ok()
}

pub fn ask_all(order: Order) -> Option<usize> {
    let answers: Vec<usize> = [Role::Host, Role::App].into_iter().filter_map(|role| ask(role, order)).collect();
    (!answers.is_empty()).then(|| answers.iter().sum())
}

fn reply(stream: &UnixStream) {
    let _ = stream.set_read_timeout(Some(TIMEOUT));
    let _ = read_order(stream).map(|order| writeln!(&*stream, "{}", obey(order)));
}

fn read_order(stream: &UnixStream) -> io::Result<Order> {
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line)?;
    order(line.trim()).ok_or_else(|| io::Error::other("unknown order"))
}

fn obey(order: Order) -> usize {
    match order {
        Order::Ready => usize::from(READY.load(Ordering::SeqCst)),
        Order::Count => runner::count(),
        Order::Stop => watcher::close_programs(),
        Order::Reset => watcher::rearm(),
        Order::Pause => {
            watcher::set_paused(true);
            0
        }
        Order::Resume => {
            watcher::set_paused(false);
            0
        }
    }
}

fn word(order: Order) -> &'static str {
    ORDERS.iter().find(|(known, _)| *known == order).map_or("", |(_, word)| word)
}

fn order(text: &str) -> Option<Order> {
    ORDERS.iter().find(|(_, word)| *word == text).map(|(order, _)| *order)
}

fn path(role: Role) -> PathBuf {
    let name = match role {
        Role::App => "app.sock",
        Role::Host => "host.sock",
    };
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(FOLDER).join(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_order_survives_the_trip() {
        for (order_sent, _) in ORDERS {
            assert_eq!(order(word(order_sent)), Some(order_sent));
        }
        assert_eq!(order("delete everything"), None);
    }
}
