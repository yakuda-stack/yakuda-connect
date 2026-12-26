use crate::logic::system::{i18n, log};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;

const OWN_DIR: &str = ".config/yakuda-connect-rust/config";

pub fn bundled<T: DeserializeOwned + Default>(name: &str, text: &str) -> T {
    parse(name, text).unwrap_or_default()
}

pub fn own<T: DeserializeOwned>(name: &str) -> Option<T> {
    let file = own_file(name)?;
    parse(&file.to_string_lossy(), &fs::read_to_string(&file).ok()?)
}

pub fn own_file(name: &str) -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var("HOME").ok()?).join(OWN_DIR).join(name))
}

pub fn merge<T>(base: &mut Vec<T>, extra: Vec<T>, key: fn(&T) -> &str) {
    for entry in extra {
        if key(&entry).is_empty() {
            continue;
        }
        match base.iter_mut().find(|known| key(known) == key(&entry)) {
            Some(slot) => *slot = entry,
            None => base.push(entry),
        }
    }
}

pub fn change(name: &str, section: &str, edit: impl FnOnce(&mut Vec<Value>)) -> Result<(), String> {
    let failed = |err: std::io::Error| i18n::tr("tools_err_write").replace("{err}", &err.to_string());
    let file = own_file(name).ok_or_else(|| i18n::tr("own_tool_err_file"))?;
    let text = match fs::read_to_string(&file) {
        Ok(text) => edited(&text, section, edit),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => edited("{}", section, edit),
        Err(err) => return Err(failed(err)),
    }
    .ok_or_else(|| i18n::tr("own_tool_err_broken").replace("{file}", &file.to_string_lossy()))?;
    let part = file.with_extension("json.part");
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir).map_err(failed)?;
    }
    fs::write(&part, text).and_then(|()| fs::rename(&part, &file)).map_err(failed)
}

fn edited(text: &str, section: &str, edit: impl FnOnce(&mut Vec<Value>)) -> Option<String> {
    let mut data: Value = serde_json::from_str(text).ok()?;
    let list = data.as_object_mut()?.entry(section).or_insert_with(|| json!([])).as_array_mut()?;
    edit(list);
    serde_json::to_string_pretty(&data).ok()
}

fn parse<T: DeserializeOwned>(name: &str, text: &str) -> Option<T> {
    serde_json::from_str(text)
    .map_err(|err| {
        eprintln!("{name}: {err}");
        log::warn(format!("{name}: {err}"));
    })
    .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_is_already_in_the_file() {
        let text = edited(r#"{"osc":[{"key":"a"}],"apps":[{"key":"b"}]}"#, "apps", |tools| tools.push(json!({"key": "c"}))).unwrap();
        let data: Value = serde_json::from_str(&text).unwrap();
        assert_eq!((data["osc"][0]["key"].as_str(), data["apps"][0]["key"].as_str(), data["apps"][1]["key"].as_str()), (Some("a"), Some("b"), Some("c")));
        assert!(edited("{}", "apps", |_| {}).is_some());
        assert!(edited("{kaputt", "apps", |_| {}).is_none() && edited(r#"{"apps":5}"#, "apps", |_| {}).is_none());
    }
}
