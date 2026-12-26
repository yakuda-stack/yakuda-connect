use crate::logic::system::shell;
use std::fmt::Display;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

const FILE: &str = ".cache/yakuda-connect-rust/app.log";
const LEVEL_VAR: &str = "YAKUDA_LOG_LEVEL";
const MAX_SIZE: u64 = 1_000_000;
const OLD_FILES: u32 = 3;
const TAIL: u64 = 200_000;
const MAX_LINE: usize = 600;

static WRITE: Mutex<()> = Mutex::new(());
static OFFSET: AtomicI64 = AtomicI64::new(0);
static DEBUG: AtomicBool = AtomicBool::new(false);
static ON: AtomicBool = AtomicBool::new(false);

pub fn start() {
    DEBUG.store(std::env::var(LEVEL_VAR).is_ok_and(|level| level.eq_ignore_ascii_case("debug")), Ordering::SeqCst);
    OFFSET.store(offset(shell::run("date", &["+%z"]).trim()), Ordering::SeqCst);
    ON.store(true, Ordering::SeqCst);
    info(format!("===== yakuda-connect {} =====", env!("CARGO_PKG_VERSION")));

    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        line("ERROR", &panic.to_string());
        before(panic);
    }));
}

pub fn info(text: impl Display) {
    line("INFO", &text.to_string());
}

pub fn warn(text: impl Display) {
    line("WARN", &text.to_string());
}

pub fn debug(text: impl FnOnce() -> String) {
    if DEBUG.load(Ordering::Relaxed) {
        line("DEBUG", &text());
    }
}

pub fn path() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(FILE)
}

pub fn tail() -> String {
    read_tail(&path()).unwrap_or_default()
}

pub fn now() -> String {
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs() as i64);
    stamp(seconds + OFFSET.load(Ordering::Relaxed))
}

pub fn date(time: SystemTime) -> String {
    let seconds = time.duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs() as i64);
    short(&stamp(seconds + OFFSET.load(Ordering::Relaxed)))
}

fn short(stamp: &str) -> String {
    match (stamp.get(..4), stamp.get(5..7), stamp.get(8..10), stamp.get(11..16)) {
        (Some(year), Some(month), Some(day), Some(time)) => format!("{day}.{month}.{year}, {time}"),
        _ => stamp.into(),
    }
}

fn line(level: &str, text: &str) {
    if !ON.load(Ordering::Relaxed) {
        return;
    }
    let _guard = lock_write();
    let path = path();
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if fs::metadata(&path).is_ok_and(|data| data.len() > MAX_SIZE) {
        rotate(&path);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{}  {level:<5}  {}", now(), shorten(text));
    }
}

fn shorten(text: &str) -> String {
    let single = text.trim().replace('\n', " | ");
    if single.chars().count() <= MAX_LINE { single } else { format!("{} …", single.chars().take(MAX_LINE).collect::<String>()) }
}

fn rotate(path: &Path) {
    let old = |number: u32| path.with_extension(format!("log.{number}"));
    for number in (1..OLD_FILES).rev() {
        let _ = fs::rename(old(number), old(number + 1));
    }
    let _ = fs::rename(path, old(1));
}

pub fn read_tail(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    let cut = size > TAIL;
    if cut {
        file.seek(SeekFrom::Start(size - TAIL)).ok()?;
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    Some(if cut { text.split_once('\n').map_or(text.clone(), |(_, rest)| rest.to_string()) } else { text })
}

fn offset(text: &str) -> i64 {
    let sign = if text.starts_with('-') { -1 } else { 1 };
    let digits = text.trim_start_matches(['+', '-']);
    match (digits.get(..2).and_then(|part| part.parse::<i64>().ok()), digits.get(2..4).and_then(|part| part.parse::<i64>().ok())) {
        (Some(hours), Some(minutes)) => sign * (hours * 3600 + minutes * 60),
        _ => 0,
    }
}

fn stamp(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let rest = seconds.rem_euclid(86_400);
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * index + 2) / 5 + 1;
    let month = if index < 10 { index + 3 } else { index - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}", rest / 3600, rest % 3600 / 60, rest % 60)
}

fn lock_write() -> MutexGuard<'static, ()> {
    WRITE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_the_date_like_date_does() {
        assert_eq!(stamp(0), "1970-01-01 00:00:00");
        assert_eq!(stamp(951_782_400), "2000-02-29 00:00:00");
        assert_eq!(stamp(1_798_121_045), "2026-12-24 14:04:05");
        assert_eq!(short(&stamp(1_798_121_045)), "24.12.2026, 14:04");
        assert_eq!(offset("+0130"), 5400);
        assert_eq!(offset("-0800"), -28_800);
        assert_eq!(offset(""), 0);
    }

    #[test]
    fn long_and_multiline_texts_stay_one_line() {
        assert_eq!(shorten("a\nb\n"), "a | b");
        assert!(shorten(&"ä".repeat(900)).chars().count() < 610);
    }

    #[test]
    fn keeps_old_files_and_reads_the_end() -> std::io::Result<()> {
        let dir = std::env::temp_dir().join(format!("yakuda-log-{}", std::process::id()));
        fs::create_dir_all(&dir)?;
        let path = dir.join("app.log");
        for round in 0..5 {
            fs::write(&path, round.to_string())?;
            rotate(&path);
        }
        assert!(!path.exists());
        assert_eq!(fs::read_to_string(dir.join("app.log.1"))?, "4");
        assert_eq!(fs::read_to_string(dir.join("app.log.3"))?, "2");
        assert!(!dir.join("app.log.4").exists());
        fs::write(&path, format!("{}\nend\n", "x".repeat(TAIL as usize)))?;
        assert_eq!(read_tail(&path).as_deref(), Some("end\n"));
        fs::remove_dir_all(dir)
    }
}
