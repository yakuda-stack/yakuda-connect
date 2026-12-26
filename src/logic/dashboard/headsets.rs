use crate::logic::install::{WIVRN_FLATPAK_ID, wivrn_flatpak_only};
use crate::logic::system::{i18n, shell};
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

const SYSTEM_NAME_ARGS: [&str; 6] = [
    "--user",
"get-property",
"io.github.wivrn.Server",
"/io/github/wivrn/Server",
"io.github.wivrn.Server",
"SystemName",
];

static PAIRING: Mutex<Option<Child>> = Mutex::new(None);

fn lock_pairing() -> MutexGuard<'static, Option<Child>> {
    PAIRING.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[derive(Clone)]
pub struct Paired {
    pub id: String,
    pub name: String,
    pub detail: String,
    pub age: u64,
}

fn command<'a>(args: &[&'a str]) -> (&'static str, Vec<&'a str>) {
    if wivrn_flatpak_only() {
        let mut full = vec!["run", "--command=wivrnctl", WIVRN_FLATPAK_ID];
        full.extend_from_slice(args);
        ("flatpak", full)
    } else {
        ("wivrnctl", args.to_vec())
    }
}

fn unit_seconds(unit: &str) -> Option<u64> {
    Some(match unit.trim_end_matches('s') {
        "second" => 1,
         "minute" => 60,
         "hour" => 3_600,
         "day" => 86_400,
         "week" => 604_800,
         "month" => 2_592_000,
         "year" => 31_536_000,
         _ => return None,
    })
}

fn split_age(rest: &str) -> (String, String, u64) {
    let words: Vec<&str> = rest.split_whitespace().collect();
    if let [name @ .., amount, unit, "ago"] = words.as_slice()
        && let Some(seconds) = unit_seconds(unit)
        {
            let count: u64 = if *amount == "a" || *amount == "an" { 1 } else { amount.parse().unwrap_or(1) };
            return (name.join(" "), ago_text(count, unit.trim_end_matches('s')), count * seconds);
        }
        (words.join(" "), String::new(), u64::MAX)
}

fn ago_text(count: u64, unit: &str) -> String {
    let form = if count == 1 { "one" } else { "other" };
    let time = i18n::tr(&format!("dashboard_ago_{unit}_{form}")).replace("{n}", &count.to_string());
    i18n::tr("dashboard_ago").replace("{time}", &time)
}

fn parse_line(line: &str) -> Option<Paired> {
    let line = line.trim();
    let end = line.find(|c: char| !c.is_ascii_digit()).unwrap_or(line.len());
    if end == 0 {
        return None;
    }
    let (id, rest) = line.split_at(end);
    let (name, detail, age) = split_age(rest);
    if name.is_empty() {
        return None;
    }
    Some(Paired { id: id.to_string(), name, detail, age })
}

pub fn list_paired() -> Vec<Paired> {
    let (cmd, args) = command(&["list-paired"]);
    let mut list: Vec<Paired> = shell::run(cmd, &args).lines().filter_map(parse_line).collect();
    list.sort_by_key(|headset| headset.age);
    list
}

pub fn system_name() -> String {
    shell::run("busctl", &SYSTEM_NAME_ARGS)
    .trim()
    .strip_prefix("s ")
    .map(|name| name.trim_matches('"').to_string())
    .unwrap_or_default()
}

pub fn unpair(id: &str) -> bool {
    let (cmd, args) = command(&["unpair", id]);
    shell::run_ok(cmd, &args)
}

pub fn disconnect() -> bool {
    let (cmd, args) = command(&["disconnect"]);
    shell::run_ok(cmd, &args)
}

pub fn start_pairing() -> Option<String> {
    stop_pairing();
    let (cmd, args) = command(&["pair"]);
    let mut child = Command::new(cmd)
    .args(&args)
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    .spawn()
    .ok()?;
    let stdout = child.stdout.take();
    *lock_pairing() = Some(child);
    BufReader::new(stdout?)
    .lines()
    .map_while(Result::ok)
    .find_map(|line| line.split_once("PIN:").map(|(_, pin)| pin.trim().to_string()))
}

pub fn pairing_running() -> bool {
    lock_pairing().as_mut().is_some_and(|child| matches!(child.try_wait(), Ok(None)))
}

pub fn stop_pairing() {
    let Some(mut child) = lock_pairing().take() else {
        return;
    };
    shell::send_signal(child.id(), "TERM");
    for _ in 0..20 {
        if matches!(child.try_wait(), Ok(Some(_))) {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
    let _ = child.kill();
    let _ = child.wait();
}
