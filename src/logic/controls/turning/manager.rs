use crate::logic::controls::turning::{self, Entries, Report, monado, worker};
use crate::logic::controls::xrbinder::layer;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

const CHECK: Duration = Duration::from_secs(3);
const STOP_WAIT: Duration = Duration::from_secs(2);
const TICK: Duration = Duration::from_millis(20);
const HARD: [&str; 3] = ["OpenXR loader", "libmonado", "the runtime has no"];

enum Job {
    Reload,
    Stop(Sender<()>),
    Heard(u32, Report),
    Gone(u32),
}

struct Worker {
    child: Child,
    input: ChildStdin,
    number: u32,
}

struct Manager {
    jobs: Sender<Job>,
    entries: Entries,
    worker: Option<Worker>,
    number: u32,
    game: Option<String>,
}

static JOBS: OnceLock<Mutex<Sender<Job>>> = OnceLock::new();
static PROBLEM: Mutex<Option<String>> = Mutex::new(None);

pub fn start() {
    if JOBS.get().is_some() {
        return;
    }
    let (sender, receiver) = mpsc::channel();
    if JOBS.set(Mutex::new(sender.clone())).is_ok() {
        thread::spawn(move || Manager { jobs: sender, entries: turning::load(), worker: None, number: 0, game: None }.run(&receiver));
    }
}

pub fn reload() {
    send(Job::Reload);
}

pub fn stop() {
    let (sender, receiver) = mpsc::channel();
    if send(Job::Stop(sender)) {
        let _ = receiver.recv_timeout(STOP_WAIT * 2);
    }
}

pub fn problem() -> Option<String> {
    PROBLEM.lock().ok().and_then(|problem| problem.clone())
}

fn send(job: Job) -> bool {
    JOBS.get().and_then(|jobs| jobs.lock().ok()).is_some_and(|jobs| jobs.send(job).is_ok())
}

fn set_problem(text: Option<String>) {
    if let Ok(mut problem) = PROBLEM.lock() {
        *problem = text;
    }
}

impl Manager {
    fn run(mut self, jobs: &Receiver<Job>) {
        self.check();
        loop {
            match jobs.recv_timeout(CHECK) {
                Ok(Job::Reload) => {
                    self.entries = turning::load();
                    self.check();
                    self.send_profile();
                }
                Ok(Job::Stop(done)) => {
                    self.close();
                    let _ = done.send(());
                    return;
                }
                Ok(Job::Heard(number, report)) if number == self.number => self.heard(report),
                Ok(Job::Gone(number)) if number == self.number => {
                    self.close();
                    thread::sleep(TICK);
                }
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => self.check(),
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn check(&mut self) {
        let wanted = self.entries.values().any(|entry| entry.profile.enabled);
        if !wanted {
            self.close();
            set_problem(None);
        } else if self.worker.is_none() && monado::server_present() {
            self.open();
        }
    }

    fn open(&mut self) {
        let Some(json) = monado::find_runtime_json() else { return; };
        let child = Command::new("/proc/self/exe")
        .arg(worker::ARGUMENT)
        .arg(&json)
        .env("XR_RUNTIME_JSON", &json)
        .env(format!("{}_DISABLE", layer::LAYER), "1")
        .env_remove("OXR_RECENTER_STAGE")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();
        let Ok(mut child) = child else { return; };
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else { return; };
        self.number += 1;
        self.game = None;
        let (number, jobs) = (self.number, self.jobs.clone());
        thread::spawn(move || {
            for report in BufReader::new(output).lines().map_while(Result::ok).filter_map(|line| serde_json::from_str(&line).ok()) {
                let _ = jobs.send(Job::Heard(number, report));
            }
            let _ = jobs.send(Job::Gone(number));
        });
        self.worker = Some(Worker { child, input, number });
    }

    fn heard(&mut self, report: Report) {
        match report {
            Report::Ready => set_problem(None),
            Report::Error(text) => set_problem(Some(text).filter(|text| HARD.iter().any(|start| text.starts_with(start)))),
            Report::Game(game) => {
                self.game = game;
                self.send_profile();
            }
        }
    }

    fn send_profile(&mut self) {
        let profile = self.game.as_deref().and_then(|game| turning::find(&self.entries, game));
        if let Some(worker) = self.worker.as_mut().filter(|worker| worker.number == self.number) {
            let text = serde_json::to_string(&profile).unwrap_or_default();
            let _ = writeln!(worker.input, "{text}").and_then(|()| worker.input.flush());
        }
    }

    fn close(&mut self) {
        let Some(Worker { mut child, input, .. }) = self.worker.take() else { return; };
        drop(input);
        self.game = None;
        let end = Instant::now() + STOP_WAIT;
        while matches!(child.try_wait(), Ok(None)) {
            if Instant::now() > end {
                let _ = child.kill();
                let _ = child.wait();
                return;
            }
            thread::sleep(TICK);
        }
    }
}
