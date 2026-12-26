use crate::logic::config::online;
use crate::logic::tools::catalog::{self, Catalog, Tool};
use std::collections::HashSet;

pub fn update() -> bool {
    let changed = online::update(catalog::NAME, &catalog::catalog().info.version, read, |list| &list.info);
    if changed {
        catalog::reload();
    }
    changed
}

pub fn read(text: &str) -> Result<Catalog, String> {
    if text.len() > online::MAX_BYTES {
        return Err("too big".into());
    }
    let list: Catalog = serde_json::from_str(text).map_err(|err| err.to_string())?;
    if online::numbers(&list.info.version).is_none() {
        return Err("info.version".into());
    }
    if list.apps.is_empty() || list.system.is_empty() || list.osc.is_empty() {
        return Err("empty section".into());
    }
    let mut keys = HashSet::new();
    for tool in list.apps.iter().chain(&list.system).chain(&list.osc) {
        if !complete(tool) || !keys.insert(tool.key.as_str()) {
            return Err(format!("entry \"{}\"", tool.key));
        }
    }
    Ok(list)
}

fn complete(tool: &Tool) -> bool {
    let plain = |text: &str| text.starts_with(|c: char| c.is_ascii_alphanumeric()) && text.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    let command = tool.start_cmd.strip_prefix('/').unwrap_or(&tool.start_cmd);
    let folders = tool.start_cmd.starts_with('/') || !command.contains('/');
    plain(&tool.key) && !tool.name.is_empty() && folders && command.split('/').all(plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(version: &str, key: &str) -> String {
        let entry = |key: &str| format!(r#"[{{"key":"{key}","name":"Name","start_cmd":"tool"}}]"#);
        format!(r#"{{"info":{{"version":"{version}"}},"apps":{},"system":{},"osc":{}}}"#, entry(key), entry("two"), entry("three"))
    }

    #[test]
    fn our_own_list_would_be_accepted() {
        assert!(read(include_str!("../../../assets/config/tools.json")).is_ok());
    }

    #[test]
    fn refuses_broken_or_dangerous_lists() {
        assert!(read(&list("1.4.0", "one")).is_ok());
        for text in ["", "404: Not Found", "{}", &list("", "one"), &list("1.4.0", ""), &list("1.4.0", "../../x"), &list("1.4.0", "two")] {
            assert!(read(text).is_err(), "{text}");
        }
        for command in ["", "../x", "a/b", "/usr/../x", "a; b"] {
            assert!(read(&list("1.4.0", "one").replacen(r#""tool""#, &format!("{command:?}"), 1)).is_err(), "{command}");
        }
        assert!(read(r#"{"info":{"version":"2.0"},"apps":[{"key":"a","name":"A","start_cmd":"a"}],"osc":[]}"#).is_err());
    }
}
