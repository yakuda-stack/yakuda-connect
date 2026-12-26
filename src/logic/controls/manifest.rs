use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

pub struct ActionSet {
    pub name: String,
    left_right: bool,
}

struct Action {
    name: String,
    kind: String,
}

pub struct Manifest {
    pub sets: Vec<ActionSet>,
    actions: Vec<Action>,
    texts: Vec<(String, HashMap<String, String>)>,
}

pub fn read_json(path: &Path) -> Result<Value, String> {
    let bytes = fs::read(path).map_err(|err| err.to_string())?;
    let text = String::from_utf8_lossy(&bytes);
    serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|err| err.to_string())
}

pub fn is_manifest(path: &Path) -> bool {
    read_json(path).is_ok_and(|data| data["actions"].is_array() && (data["action_sets"].is_array() || data["action_sets"].is_null()))
}

pub fn load(path: &Path) -> Result<Manifest, String> {
    let data = read_json(path)?;
    let list = |key: &str| data[key].as_array().cloned().unwrap_or_default();
    let actions = list("actions")
    .iter()
    .filter_map(|action| Some(Action { name: action["name"].as_str()?.into(), kind: action["type"].as_str().unwrap_or_default().to_lowercase() }))
    .collect();
    let mut sets: Vec<ActionSet> = list("action_sets")
    .iter()
    .filter_map(|set| {
        let left_right = set["usage"].as_str().is_some_and(|usage| usage.eq_ignore_ascii_case("leftright"));
        Some(ActionSet { name: set["name"].as_str()?.to_string(), left_right })
    })
    .collect();
    if sets.is_empty() {
        sets = sets_from_actions(&list("actions"));
    }
    let texts = list("localization")
    .iter()
    .filter_map(|entry| {
        let texts = entry.as_object()?.iter().filter_map(|(key, text)| Some((key.to_lowercase(), text.as_str()?.to_string()))).collect();
        Some((entry["language_tag"].as_str()?.to_lowercase(), texts))
    })
    .collect();
    Ok(Manifest { sets, actions, texts })
}

fn sets_from_actions(actions: &[Value]) -> Vec<ActionSet> {
    let mut sets: Vec<ActionSet> = Vec::new();
    for action in actions.iter().filter_map(|action| action["name"].as_str()) {
        let parts: Vec<&str> = action.split('/').take(3).collect();
        let name = parts.join("/");
        if parts.len() == 3 && sets.iter().all(|set| !set.name.eq_ignore_ascii_case(&name)) {
            sets.push(ActionSet { name, left_right: false });
        }
    }
    sets
}

impl Manifest {
    pub fn action_label(&self, path: &str, lang: &str) -> String {
        let key = path.to_lowercase();
        self.text(&key, lang).unwrap_or_else(|| last_part(self.actions.iter().find(|action| action.name.eq_ignore_ascii_case(path)).map_or(path, |action| &action.name)).to_string())
    }

    pub fn set_label(&self, set: &ActionSet, lang: &str) -> String {
        let label = self.text(&set.name.to_lowercase(), lang).unwrap_or_else(|| pretty(last_part(&set.name)));
        if set.left_right { format!("{label} (L/R)") } else { label }
    }

    pub fn actions(&self, set: &str, direction: &str, kind: Option<&str>) -> Vec<&str> {
        let start = format!("{}/{direction}/", set.trim_end_matches('/').to_lowercase());
        self.actions.iter().filter(|action| action.name.to_lowercase().starts_with(&start) && kind.is_none_or(|kind| action.kind == kind)).map(|action| action.name.as_str()).collect()
    }

    fn text(&self, key: &str, lang: &str) -> Option<String> {
        [lang, "en"].iter().find_map(|lang| self.texts.iter().filter(|(tag, _)| tag.starts_with(lang)).find_map(|(_, texts)| texts.get(key).filter(|text| !text.is_empty()).cloned()))
    }
}

fn last_part(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or(path)
}

fn pretty(name: &str) -> String {
    let mut text = String::new();
    let mut before = ' ';
    for letter in name.chars().map(|letter| if letter == '_' { ' ' } else { letter }) {
        if letter.is_uppercase() && before.is_lowercase() {
            text.push(' ');
        }
        if before == ' ' || text.ends_with(' ') { text.extend(letter.to_uppercase()) } else { text.push(letter) }
        before = letter;
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_names_are_readable() {
        assert_eq!(pretty("one_hand"), "One Hand");
        assert_eq!(pretty("ActionMenu"), "Action Menu");
        assert_eq!(pretty("global"), "Global");
    }
}
