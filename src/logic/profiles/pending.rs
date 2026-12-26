use crate::logic::profiles::{remove_file, reset, root, store, write};
use crate::logic::system::log;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::OnceLock;

const FILE: &str = "profiles/.pending";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Job {
    Load(String),
    Reset,
}

pub struct Outcome {
    pub job: Job,
    pub error: Option<String>,
}

static OUTCOME: OnceLock<Outcome> = OnceLock::new();

pub fn request(job: &Job) -> io::Result<()> {
    write(&path(), serde_json::to_string(job)?.as_bytes())
}

pub fn run() {
    let Ok(text) = fs::read_to_string(path()) else { return; };
    if let Err(err) = remove_file(&path()) {
        log::warn(format!("profile: {err}"));
        return;
    }
    let Ok(job) = serde_json::from_str::<Job>(&text) else { return; };
    let result = match &job {
        Job::Load(name) => store::load(name),
        Job::Reset => reset::run(),
    };
    let error = result.err().map(|err| err.to_string());
    if let Some(err) = &error {
        log::warn(format!("profile {job:?}: {err}"));
    }
    let _ = OUTCOME.set(Outcome { job, error });
}

pub fn outcome() -> Option<&'static Outcome> {
    OUTCOME.get()
}

fn path() -> PathBuf {
    root().join(FILE)
}
