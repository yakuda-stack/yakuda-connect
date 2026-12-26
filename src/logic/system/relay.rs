use crate::logic::install::wivrn_apk;
use crate::logic::system::{diagnose, gpu, i18n, log};
use serde_json::{Value, json};
use std::io::Write;
use std::process::{Command, Stdio};

const URL: &str = "https://dcb-feedback.sroller108.workers.dev";
const APP: &str = "x-dcb-app: yakuda-connect";
const MIN_TITLE: usize = 3;
const MAX_TITLE: usize = 90;
const MAX_TEXT: usize = 3400;
const MAX_NOTE: usize = 600;
const MAX_CONTACT: usize = 40;
const MAX_LOGS: usize = 95_000;
pub const CONTACTS: [&str; 5] = ["Discord", "E-Mail", "Fluxer", "VRChat", "Other"];
const MAIL: &str = CONTACTS[1];

#[derive(Clone)]
pub struct Submission {
    pub kind: &'static str,
    pub title: String,
    pub text: String,
    pub link: String,
    pub entry: Value,
    pub hardware: bool,
    pub logs: String,
}

#[derive(Default)]
pub struct Sender {
    pub contact_type: usize,
    pub contact: String,
    pub note: String,
}

pub fn submit(submission: &Submission, sender: &Sender) -> Result<(), String> {
    send(&payload(submission, sender))
}

pub fn hardware() -> Vec<(&'static str, String)> {
    let gpus: Vec<String> = gpu::detect().into_iter().map(|gpu| gpu.name).collect();
    let wivrn = wivrn_apk::server_version().map_or_else(|| "–".to_string(), |(year, number)| format!("{year}.{number}"));
    let gpus = if gpus.is_empty() { "–".to_string() } else { gpus.join(", ") };
    vec![("GPU", gpus), ("WiVRn", wivrn)]
}

fn payload(submission: &Submission, sender: &Sender) -> Value {
    let title: String = submission.title.chars().take(MAX_TITLE).collect();
    let title = if title.chars().count() < MIN_TITLE { format!("{title} ({})", submission.kind) } else { title };
    let contact: String = sender.contact.trim().chars().take(MAX_CONTACT).collect();
    let contact_type = CONTACTS.get(sender.contact_type).copied().unwrap_or(CONTACTS[0]);

    let mut text = submission.text.clone();
    let note: String = sender.note.trim().chars().take(MAX_NOTE).collect();
    if !note.is_empty() {
        text.push_str(&format!("\n**Note:** {}", note.replace("```", "'''")));
    }
    let entry = serde_json::to_string_pretty(&submission.entry).unwrap_or_default().replace("```", "'''");
    let entry = format!("\n```json\n{entry}\n```");
    if !submission.entry.is_null() && text.chars().count() + entry.chars().count() <= MAX_TEXT {
        text.push_str(&entry);
    }

    let mut system = json!({
        "App": env!("CARGO_PKG_VERSION"),
        "OS": diagnose::distro(),
        "Language": i18n::current(),
    });
    if submission.hardware {
        for (name, value) in hardware() {
            system[name] = value.into();
        }
    }
    let mut payload = json!({
        "kind": submission.kind,
        "consent": true,
        "title": title,
        "text": text,
        "link": submission.link,
        "name": if contact_type == MAIL { "" } else { contact.as_str() },
        "sysinfo": system,
    });
    if !contact.is_empty() {
        payload["contacts"] = json!([{ "type": contact_type, "value": contact }]);
    }
    if !submission.logs.is_empty() {
        let skip = submission.logs.chars().count().saturating_sub(MAX_LOGS);
        payload["logs"] = submission.logs.chars().skip(skip).collect::<String>().into();
    }
    payload
}

fn post(body: &str) -> Option<String> {
    let mut child = Command::new("curl")
    .args(["-sS", "--proto", "=https", "--max-time", "20", "-A", "yakuda-connect", "-H", "content-type: application/json", "-H", APP, "--data-binary", "@-", URL])
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    .spawn()
    .ok()?;
    child.stdin.take()?.write_all(body.as_bytes()).ok()?;
    let output = child.wait_with_output().ok()?;
    String::from_utf8(output.stdout).ok()
}

fn send(payload: &Value) -> Result<(), String> {
    let answer = post(&payload.to_string()).unwrap_or_default();
    let answer: Value = serde_json::from_str(&answer).unwrap_or_default();
    if answer["ok"] == true {
        return Ok(());
    }
    let error = answer["error"].as_str().unwrap_or("offline");
    log::warn(format!("submit: {error}"));
    Err(i18n::tr(match error {
        "offline" => "relay_err_offline",
        "too_many" => "relay_err_too_many",
        _ => "relay_err_refused",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example(entry: Value) -> Submission {
        Submission { kind: "tool_submit", title: "VR".into(), text: "a".into(), link: "https://github.com/a/b".into(), entry, hardware: false, logs: String::new() }
    }

    #[test]
    fn sends_only_what_the_window_shows() {
        let example = example(json!({"key": "vr", "desc": "a ``` b"}));
        let sent = payload(&example, &Sender::default());
        let mut keys: Vec<&String> = sent.as_object().unwrap().keys().collect();
        keys.sort();
        assert_eq!(keys, ["consent", "kind", "link", "name", "sysinfo", "text", "title"]);
        assert_eq!(sent["sysinfo"].as_object().unwrap().len(), 3);
        assert_eq!(sent["title"], "VR (tool_submit)");
        assert_eq!(sent["text"].as_str().unwrap().matches("```").count(), 2);
    }

    #[test]
    fn contact_and_note_are_optional_and_a_mail_stays_out_of_the_name() {
        let sender = |contact_type| Sender { contact_type, contact: " bob ".into(), note: "läuft".into() };
        let discord = payload(&example(json!({})), &sender(0));
        assert_eq!((discord["name"].as_str(), discord["contacts"][0]["value"].as_str()), (Some("bob"), Some("bob")));
        assert!(discord["text"].as_str().unwrap().contains("**Note:** läuft"));
        let mail = payload(&example(json!({})), &sender(1));
        assert_eq!((mail["name"].as_str(), mail["contacts"][0]["type"].as_str()), (Some(""), Some("E-Mail")));
    }

    #[test]
    fn too_long_entries_are_left_out_instead_of_cut() {
        let sent = payload(&example(json!({"x": "y".repeat(5000)})), &Sender::default());
        assert_eq!(sent["text"], "a");
    }

    #[test]
    fn a_bug_report_has_the_end_of_the_log_and_no_entry() {
        let bug = Submission { kind: "bug", logs: format!("{}ende", "ä".repeat(MAX_LOGS)), ..example(Value::Null) };
        let sent = payload(&bug, &Sender::default());
        let logs = sent["logs"].as_str().unwrap();
        assert!(logs.chars().count() == MAX_LOGS && logs.ends_with("ende"));
        assert_eq!(sent["text"], "a");
    }
}
