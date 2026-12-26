use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

const MAX_SIZE: &str = "2G";

pub fn download(url: &str, dest: &Path, progress: &dyn Fn(u64)) -> bool {
    download_until(url, dest, progress, &|| false)
}

pub fn download_until(url: &str, dest: &Path, progress: &dyn Fn(u64), stop: &dyn Fn() -> bool) -> bool {
    let Ok(mut child) = Command::new("curl")
    .args(["-fsSL", "-A", "yakuda-connect", "--max-filesize", MAX_SIZE, "-o"])
    .arg(dest)
    .arg(url)
    .spawn()
    else {
        return false;
    };

    let mut last = u64::MAX;
    loop {
        if stop() {
            let _ = child.kill();
            let _ = child.wait();
            return false;
        }
        let done = fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
        if done != last {
            last = done;
            progress(done);
        }
        match child.try_wait() {
            Ok(Some(exit)) => return exit.success(),
            Ok(None) => std::thread::sleep(Duration::from_millis(150)),
            Err(_) => return false,
        }
    }
}
