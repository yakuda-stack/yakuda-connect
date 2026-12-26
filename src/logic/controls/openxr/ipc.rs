use crate::logic::controls::openxr::packets::{self, Ask, Event};
use crate::logic::controls::openxr::state::{self, Mapping};
use crate::logic::controls::openxr::{config, link, rules};
use crate::logic::controls::xrbinder::layer;
use std::collections::HashMap;
use std::io;
use std::net::UdpSocket;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

const REGISTER_EVERY: Duration = Duration::from_secs(4);
const GONE_AFTER: Duration = Duration::from_secs(10);
const ASK_AGAIN: Duration = Duration::from_secs(8);
const ASK_TIMES: u32 = 12;
const QUIET: Duration = Duration::from_millis(350);
const LONGEST: Duration = Duration::from_secs(3);
const STEP: Duration = Duration::from_millis(50);
const SHORT_NAME: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    Live,
    Restart,
    RestartAxis,
    NextStart,
}

pub enum News {
    Running(HashMap<i32, String>),
    Learned(String),
    Saved(String, Outcome),
}

enum Job {
    Learn(String),
    Apply(String, Vec<Mapping>),
}

struct Game {
    name: String,
    full: bool,
    seen: Instant,
    ask_at: Instant,
    asks: u32,
}

struct Client {
    socket: UdpSocket,
    games: HashMap<i32, Game>,
    news: Box<dyn Fn(News) + Send>,
}

static JOBS: OnceLock<Mutex<Sender<Job>>> = OnceLock::new();

pub fn start(news: impl Fn(News) + Send + 'static) {
    if JOBS.get().is_some() {
        return;
    }
    let Ok(socket) = connect(layer::PORT) else { return; };
    let (sender, receiver) = mpsc::channel();
    if JOBS.set(Mutex::new(sender)).is_ok() {
        let client = Client { socket, games: HashMap::new(), news: Box::new(news) };
        thread::spawn(move || client.run(&receiver));
    }
}

pub fn learn(app: &str) {
    send(Job::Learn(app.into()));
}

pub fn save(app: &str, mappings: &[Mapping], running: bool) -> io::Result<Option<Outcome>> {
    let mut state = state::load(app);
    let axis = rules::axis_changed(mappings, &state.mappings);
    config::save(app, mappings)?;
    state.mappings = mappings.to_vec();
    state::save(&state)?;
    if !running {
        return Ok(Some(Outcome::NextStart));
    }
    if axis {
        return Ok(Some(Outcome::RestartAxis));
    }
    Ok(if send(Job::Apply(app.into(), mappings.to_vec())) { None } else { Some(Outcome::NextStart) })
}

fn send(job: Job) -> bool {
    JOBS.get().and_then(|jobs| jobs.lock().ok()).is_some_and(|jobs| jobs.send(job).is_ok())
}

fn connect(port: u16) -> io::Result<UdpSocket> {
    let socket = UdpSocket::bind(("127.0.0.1", 0))?;
    socket.connect(("127.0.0.1", port))?;
    socket.set_read_timeout(Some(STEP))?;
    Ok(socket)
}

impl Client {
    fn run(mut self, jobs: &Receiver<Job>) {
        let mut register_at = Instant::now();
        loop {
            if Instant::now() >= register_at {
                let _ = self.socket.send(&packets::register());
                register_at = Instant::now() + REGISTER_EVERY;
                self.drop_silent();
            }
            match jobs.try_recv() {
                Ok(Job::Learn(app)) => {
                    if let Some(pid) = self.pid(&app) {
                        self.learn(pid);
                    }
                }
                Ok(Job::Apply(app, mappings)) => {
                    let outcome = self.pid(&app).map_or(Outcome::NextStart, |pid| self.apply(pid, &mappings));
                    (self.news)(News::Saved(app, outcome));
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => return,
            }
            if let Some((pid, event)) = self.receive() {
                self.note(pid, &event);
            }
            let now = Instant::now();
            if let Some(pid) = self.games.iter().find(|(_, game)| game.asks < ASK_TIMES && now >= game.ask_at).map(|(pid, _)| *pid) {
                self.learn(pid);
            }
        }
    }

    fn receive(&self) -> Option<(i32, Event)> {
        let mut raw = [0; 4096];
        match self.socket.recv(&mut raw) {
            Ok(length) => packets::read(&raw[..length]),
            Err(err) => {
                if !matches!(err.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) {
                    thread::sleep(STEP);
                }
                None
            }
        }
    }

    fn note(&mut self, pid: i32, event: &Event) {
        match event {
            Event::App { full, short } => {
                let now = Instant::now();
                let known = self.games.get(&pid).is_some_and(|game| game.full || full.is_empty());
                let game = self.games.entry(pid).or_insert_with(|| Game { name: String::new(), full: false, seen: now, ask_at: now + Duration::from_secs(1), asks: 0 });
                game.seen = now;
                if known {
                    return;
                }
                game.full = !full.is_empty();
                let name = if game.full { link::expand(full, pid) } else { long_name(short) };
                if state::valid_app(&name) && game.name != name {
                    game.name = name;
                    self.tell_running();
                }
            }
            Event::Gone if self.games.remove(&pid).is_some() => self.tell_running(),
            _ => {}
        }
    }

    fn drop_silent(&mut self) {
        let before = self.games.len();
        self.games.retain(|_, game| game.seen.elapsed() < GONE_AFTER);
        if self.games.len() != before {
            self.tell_running();
        }
    }

    fn tell_running(&self) {
        (self.news)(News::Running(self.games.iter().filter(|(_, game)| !game.name.is_empty()).map(|(pid, game)| (*pid, game.name.clone())).collect()));
    }

    fn pid(&self, app: &str) -> Option<i32> {
        self.games.iter().find(|(_, game)| game.name == app).map(|(pid, _)| *pid)
    }

    fn collect(&mut self, pid: i32, questions: &[Ask]) -> Vec<Event> {
        for question in questions {
            let _ = self.socket.send(&packets::ask(pid, *question));
        }
        let start = Instant::now();
        let mut last = start;
        let mut events = Vec::new();
        while last.elapsed() < QUIET && start.elapsed() < LONGEST {
            match self.receive() {
                Some((from, event)) if from == pid && !matches!(event, Event::App { .. } | Event::Gone) => {
                    events.push(event);
                    last = Instant::now();
                }
                Some((from, event)) => self.note(from, &event),
                None => {}
            }
        }
        events
    }

    fn learn(&mut self, pid: i32) {
        let (actions, bindings, sources) = packets::collect(self.collect(pid, &[Ask::AppBindings, Ask::LayerBindings]));
        let complete = !actions.is_empty() && bindings.values().any(|paths| !paths.is_empty());
        let Some(game) = self.games.get_mut(&pid) else { return; };
        game.ask_at = Instant::now() + ASK_AGAIN;
        game.asks = if complete { ASK_TIMES } else { game.asks + 1 };
        if actions.is_empty() || game.name.is_empty() {
            return;
        }
        let old = state::load(&game.name);
        let mut new = old.clone();
        new.learn(actions, bindings, sources);
        if new != old && state::save(&new).is_ok() {
            (self.news)(News::Learned(new.app));
        }
    }

    fn apply(&mut self, pid: i32, mappings: &[Mapping]) -> Outcome {
        let events = self.collect(pid, &[Ask::ActionMaps]);
        match packets::reload_is_safe(&events, mappings) {
            Some(true) if self.socket.send(&packets::ask(pid, Ask::Reload)).is_ok() => Outcome::Live,
            Some(_) => Outcome::Restart,
            None => Outcome::NextStart,
        }
    }
}

fn long_name(short: &str) -> String {
    let longer = || state::known().into_iter().find(|name| name.starts_with(short) && name.len() > short.len());
    (short.len() >= SHORT_NAME).then(longer).flatten().unwrap_or_else(|| short.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::controls::openxr::packets::tests::{action, packet};

    #[test]
    fn talks_to_a_running_game() {
        let bus = UdpSocket::bind(("127.0.0.1", 0)).unwrap_or_else(|err| panic!("{err}"));
        let port = bus.local_addr().map(|address| address.port()).unwrap_or_default();
        let (sender, news) = mpsc::channel();
        let sender = Mutex::new(sender);
        let socket = connect(port).unwrap_or_else(|err| panic!("{err}"));
        let mut client = Client {
            socket,
            games: HashMap::new(),
            news: Box::new(move |news| {
                let _ = sender.lock().map(|sender| sender.send(news));
            }),
        };
        let _ = client.socket.send(&packets::register());
        let mut raw = [0; 512];
        let (length, from) = bus.recv_from(&mut raw).unwrap_or_else(|err| panic!("{err}"));
        assert_eq!((length, raw[1]), (25, 13));

        let answer = move |kind: u8, data: &[u8]| bus.send_to(&packet(kind, 42, "Game", data), from).is_ok().then(|| bus.try_clone().ok());
        assert!(answer(0, &[0; 68]).is_some());
        while client.games.is_empty() {
            if let Some((pid, event)) = client.receive() {
                client.note(pid, &event);
            }
        }
        assert!(matches!(news.try_recv(), Ok(News::Running(games)) if games.get(&42).is_some_and(|name| name == "Game")));

        let mut map = vec![0; 200];
        map[20..24].copy_from_slice(b"jump");
        map[196] = 1;
        assert!(answer(6, &map).is_some());
        assert_eq!(client.apply(42, &[]), Outcome::Restart);
        assert!(answer(2, &action("main", "jump", 1, 3)).is_some());
        assert_eq!(client.collect(42, &[Ask::AppBindings]).len(), 1);
        assert!(answer(14, &[]).is_some());
        while !client.games.is_empty() {
            if let Some((pid, event)) = client.receive() {
                client.note(pid, &event);
            }
        }
    }
}
