use std::io::ErrorKind;
use std::process::{Command, Stdio};

const MARK: &str = "YK:";

pub enum Failure {
    Cancelled,
    NoPkexec,
    Message(String),
}

pub struct Outcome {
    pub name: &'static str,
    pub result: Result<(), Failure>,
}

pub fn run(scripts: &[(&'static str, String)]) -> Vec<Outcome> {
    if scripts.is_empty() {
        return Vec::new();
    }
    let output = Command::new("pkexec")
        .args(["sh", "-c", &runner(scripts), "sh"])
        .args(scripts.iter().map(|(_, script)| script))
        .stdin(Stdio::null())
        .output();
    let (code, stdout, stderr) = match output {
        Ok(output) => (output.status.code(), text(&output.stdout), text(&output.stderr)),
        Err(err) => {
            let missing = err.kind() == ErrorKind::NotFound;
            return scripts
                .iter()
                .map(|(name, _)| Outcome {
                    name,
                    result: Err(if missing { Failure::NoPkexec } else { Failure::Message(err.to_string()) }),
                })
                .collect();
        }
    };
    scripts.iter().map(|(name, _)| Outcome { name, result: judge(name, code, &stdout, &stderr) }).collect()
}

fn runner(scripts: &[(&'static str, String)]) -> String {
    let steps: Vec<String> = scripts
        .iter()
        .enumerate()
        .map(|(index, (name, _))| {
            let number = index + 1;
            format!("echo \"{MARK}{name}\" >&2; sh -c \"${{{number}}}\" >&2; echo \"{MARK}{name}:$?\"")
        })
        .collect();
    steps.join("; ")
}

fn judge(name: &str, code: Option<i32>, stdout: &str, stderr: &str) -> Result<(), Failure> {
    let exit = stdout.lines().find_map(|line| line.trim().strip_prefix(MARK)?.strip_prefix(name)?.strip_prefix(':'));
    match exit {
        Some("0") => Ok(()),
        Some(exit) => Err(Failure::Message(step_error(name, stderr).unwrap_or_else(|| format!("exit {exit}")))),
        None if code == Some(126) && !stdout.contains(MARK) => Err(Failure::Cancelled),
        None => Err(Failure::Message(last_line(stderr.lines()).unwrap_or_else(|| format!("exit {}", code.unwrap_or(-1))))),
    }
}

fn step_error(name: &str, stderr: &str) -> Option<String> {
    let start = format!("{MARK}{name}");
    last_line(stderr.lines().skip_while(|line| *line != start).skip(1).take_while(|line| !line.starts_with(MARK)))
}

fn last_line<'a>(lines: impl Iterator<Item = &'a str>) -> Option<String> {
    lines.map(str::trim).filter(|line| !line.is_empty()).last().map(str::to_string)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scripts() -> Vec<(&'static str, String)> {
        vec![("one", "echo fine".to_string()), ("two", "echo broken >&2; exit 3".to_string()), ("three", "true".to_string())]
    }

    #[test]
    fn one_failing_step_does_not_stop_the_others() {
        let scripts = scripts();
        let output = Command::new("sh")
            .args(["-c", &runner(&scripts), "sh"])
            .args(scripts.iter().map(|(_, script)| script))
            .output()
            .unwrap();
        let (stdout, stderr) = (text(&output.stdout), text(&output.stderr));
        assert!(judge("one", Some(0), &stdout, &stderr).is_ok());
        assert!(judge("three", Some(0), &stdout, &stderr).is_ok());
        let Err(Failure::Message(err)) = judge("two", Some(0), &stdout, &stderr) else { panic!() };
        assert_eq!(err, "broken");
    }

    #[test]
    fn closing_the_password_window_counts_as_cancelled() {
        assert!(matches!(judge("one", Some(126), "", "Error executing command as another user: Request dismissed"), Err(Failure::Cancelled)));
    }
}
