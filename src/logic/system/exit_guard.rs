use crate::logic::autostart::runner;
use crate::logic::dashboard::server::{PROC_NAME, SERVICE_UNIT};
use crate::logic::system::shell;
use std::fs;
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

const DISABLE_ENV: &str = "YAKUDA_NO_EXIT_GUARD";
const FILE_ENV: &str = "YC_GUARD_FILE";
const GUARD_NAME: &str = "yakuda-guard";
const CLEANUP_FILE: &str = ".cache/yakuda-connect-rust/exit-guard.sh";
const RELEASE_WAIT: Duration = Duration::from_secs(2);
const TICK: Duration = Duration::from_millis(50);

const GUARD_SCRIPT: &str = r#"trap '' TERM INT HUP
while :; do
    IFS= read -r -t 2 line
    rc=$?
    if [ "$rc" -eq 0 ]; then
        [ "$line" = bye ] && exit 0
        continue
    fi
    if [ "$rc" -gt 128 ] && kill -0 "$1" 2>/dev/null; then
        continue
    fi
    break
done
[ -s "$YC_GUARD_FILE" ] && bash "$YC_GUARD_FILE"
"#;

const CLEANUP_HEAD: &str = r#"own() {
    local now
    now=$(sed 's/.*) //' "/proc/$1/stat" 2>/dev/null | awk '{print $20}')
    [ -z "$now" ] || [ "$now" = "$2" ]
}
groups=""
"#;

const CLEANUP_GROUPS: &str = r#"for g in $groups; do kill -s TERM -- "-$g" 2>/dev/null; done
for i in $(seq 30); do
    alive=""
    for g in $groups; do kill -0 -- "-$g" 2>/dev/null && alive=1; done
    [ -z "$alive" ] && break
    sleep 0.1
done
for g in $groups; do kill -s KILL -- "-$g" 2>/dev/null; done
"#;

struct Guard {
    child: Option<Child>,
    last: String,
}

static GUARD: Mutex<Guard> = Mutex::new(Guard { child: None, last: String::new() });

fn lock_guard() -> MutexGuard<'static, Guard> {
    GUARD.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn update(armed: bool) {
    if disabled() {
        return;
    }
    let script = if armed {
        let (groups, kills) = runner::guard_targets();
        cleanup_script(&groups, &kills)
    } else {
        String::new()
    };
    let mut guard = lock_guard();
    let running = guard.child.as_mut().is_some_and(|child| matches!(child.try_wait(), Ok(None)));
    if !running {
        guard.child = None;
        if !armed {
            return;
        }
    }
    if script != guard.last {
        if !write_cleanup(&script) {
            return;
        }
        guard.last = script;
    }
    if guard.child.is_none() {
        guard.child = spawn();
    }
}

pub fn release() {
    let mut guard = lock_guard();
    let Some(mut child) = guard.child.take() else { return; };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(b"bye\n");
    }
    let deadline = Instant::now() + RELEASE_WAIT;
    while Instant::now() < deadline && matches!(child.try_wait(), Ok(None)) {
        std::thread::sleep(TICK);
    }
    if matches!(child.try_wait(), Ok(None)) {
        let _ = child.kill();
        let _ = child.wait();
    }
    guard.last.clear();
    write_cleanup("");
}

fn disabled() -> bool {
    std::env::var(DISABLE_ENV).is_ok_and(|value| !matches!(value.trim(), "" | "0"))
}

fn spawn() -> Option<Child> {
    let file = cleanup_path()?;
    Command::new("bash")
    .args(["-c", GUARD_SCRIPT, GUARD_NAME, &std::process::id().to_string()])
    .env(FILE_ENV, file)
    .stdin(Stdio::piped())
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .current_dir("/")
    .process_group(0)
    .spawn()
    .ok()
}

fn cleanup_script(groups: &[u32], kills: &[String]) -> String {
    let mut script = String::from(CLEANUP_HEAD);
    for kill in kills {
        script.push_str(&format!("timeout 5 bash -c {}\n", shell::quote(kill)));
    }
    for pgid in groups {
        let start = start_time(*pgid).map(|time| time.to_string()).unwrap_or_default();
        script.push_str(&format!("own {pgid} '{start}' && groups=\"$groups {pgid}\"\n"));
    }
    script.push_str(CLEANUP_GROUPS);
    script.push_str(&format!(
        "pkill -TERM -x {PROC_NAME}\n\
         for i in $(seq 16); do pgrep -x {PROC_NAME} >/dev/null || exit 0; sleep 0.25; done\n\
         systemctl --user stop {SERVICE_UNIT} 2>/dev/null\n\
         pkill -KILL -x {PROC_NAME}\n"
    ));
    script
}

pub fn start_time(pid: u32) -> Option<u64> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    stat.rsplit_once(')')?.1.split_whitespace().nth(19)?.parse().ok()
}

fn cleanup_path() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    Some(PathBuf::from(home).join(CLEANUP_FILE))
}

fn write_cleanup(script: &str) -> bool {
    let Some(path) = cleanup_path() else { return false; };
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    fs::write(path, script).is_ok()
}
