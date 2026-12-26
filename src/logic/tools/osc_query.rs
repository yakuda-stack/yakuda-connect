use crate::logic::system::log;
use serde_json::{Map, Value};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const PROGRAMS: [Program; 2] = [
    Program { name: "OSCLeash", file: ".config/OSCLeash/Config.json", key: "UseOSCQuery" },
    Program { name: "OscGoesBrrr", file: ".config/OscGoesBrrr/config.json", key: "useOscQuery" },
];

#[derive(Clone, Copy)]
pub struct Program {
    pub name: &'static str,
    file: &'static str,
    key: &'static str,
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Missing,
    On,
    Off,
    Broken(String),
}

pub fn programs() -> &'static [Program] {
    &PROGRAMS
}

impl Program {
    fn path(&self) -> PathBuf {
        PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(self.file)
    }

    pub fn state(&self) -> State {
        state(&self.path(), self.key)
    }

    pub fn turn_on(&self) -> Result<(), String> {
        let result = turn_on(&self.path(), self.key);
        match &result {
            Ok(()) => log::info(format!("OSCQuery on: {}", self.name)),
            Err(err) => log::warn(format!("OSCQuery, {}: {err}", self.name)),
        }
        result
    }
}

fn state(file: &Path, key: &str) -> State {
    match read(file) {
        Ok(Some(map)) if map.get(key) == Some(&Value::Bool(true)) => State::On,
        Ok(Some(_)) => State::Off,
        Ok(None) => State::Missing,
        Err(err) => State::Broken(err),
    }
}

fn read(file: &Path) -> Result<Option<Map<String, Value>>, String> {
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(err.to_string()),
    };
    serde_json::from_str(text.trim_start_matches('\u{feff}')).map(Some).map_err(|err| err.to_string())
}

fn turn_on(file: &Path, key: &str) -> Result<(), String> {
    let Some(mut map) = read(file)? else { return Ok(()); };
    map.insert(key.into(), true.into());
    let text = serde_json::to_string_pretty(&map).map_err(|err| err.to_string())?;
    replace(file, &text).map_err(|err| err.to_string())
}

fn replace(file: &Path, text: &str) -> io::Result<()> {
    let real = file.canonicalize()?;
    let part = real.with_extension("json.part");
    let result = fs::write(&part, text).and_then(|()| fs::set_permissions(&part, fs::metadata(&real)?.permissions())).and_then(|()| fs::rename(&part, &real));
    if result.is_err() {
        let _ = fs::remove_file(part);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn changes_only_the_one_switch() {
        let dir = std::env::temp_dir().join(format!("yakuda-osc-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("Config.json");
        assert_eq!(state(&file, "UseOSCQuery"), State::Missing);
        assert!(turn_on(&file, "UseOSCQuery").is_ok() && !file.exists());

        fs::write(&file, "{\"Port\": 9001, \"UseOSCQuery\": false, \"A\": [1.5]}").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(state(&file, "UseOSCQuery"), State::Off);
        turn_on(&file, "UseOSCQuery").unwrap();
        assert_eq!(state(&file, "UseOSCQuery"), State::On);
        let text = fs::read_to_string(&file).unwrap();
        assert_eq!(text, "{\n  \"Port\": 9001,\n  \"UseOSCQuery\": true,\n  \"A\": [\n    1.5\n  ]\n}");
        assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);

        fs::write(&file, "{ kaputt").unwrap();
        assert!(matches!(state(&file, "UseOSCQuery"), State::Broken(_)));
        assert!(turn_on(&file, "UseOSCQuery").is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), "{ kaputt");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }
}
