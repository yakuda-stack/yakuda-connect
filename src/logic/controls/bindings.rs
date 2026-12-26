use crate::logic::controls::manifest::Manifest;
use crate::logic::controls::profiles::{Controller, Input, Side};
use serde_json::{Map, Value};

pub struct Row {
    pub input: String,
    pub action: String,
    pub moved: bool,
}

pub struct Use {
    pub mode: String,
    pub rows: Vec<Row>,
}

pub struct Card {
    pub input: &'static Input,
    pub uses: Vec<Use>,
}

pub fn cards(manifest: &Manifest, binding: &Value, controller: &Controller, set: &str, side: Side, lang: &str) -> Vec<Card> {
    let sources = sources(binding, set);
    controller
    .keys(side)
    .into_iter()
    .map(|input| Card { input, uses: sources.iter().filter(|source| matches(source, input.path, side)).filter_map(|source| read_use(manifest, source, input, lang)).collect() })
    .collect()
}

pub fn sources<'a>(binding: &'a Value, set: &str) -> &'a [Value] {
    set_name(binding, set).and_then(|name| binding["bindings"][name]["sources"].as_array()).map_or(&[], Vec::as_slice)
}

pub fn set_name<'a>(binding: &'a Value, set: &str) -> Option<&'a str> {
    let sets = binding["bindings"].as_object()?;
    let wanted = set.trim_end_matches('/');
    let same = || sets.keys().find(|name| name.trim_end_matches('/').eq_ignore_ascii_case(wanted));
    sets.get_key_value(set).map(|(name, _)| name).or_else(same).map(String::as_str)
}

pub fn matches(source: &Value, key: &str, side: Side) -> bool {
    let path = source["path"].as_str().unwrap_or_default().to_lowercase();
    path.ends_with(key)
    && match side {
        Side::Left => path.contains("/left/"),
        Side::Right => path.contains("/right/"),
        Side::Single => true,
    }
}

fn read_use(manifest: &Manifest, source: &Value, input: &Input, lang: &str) -> Option<Use> {
    let mode = source["mode"].as_str().unwrap_or_default().to_lowercase();
    let given = source["inputs"].as_object()?;
    let mut names: Vec<&str> = expected(input, &mode).into_iter().filter(|name| given.contains_key(*name)).collect();
    names.extend(given.keys().map(String::as_str).filter(|name| !expected(input, &mode).contains(name)));
    let rows: Vec<Row> = names.into_iter().filter_map(|name| Some(Row { input: name.into(), action: manifest.action_label(output(given, name)?, lang), moved: false })).collect();
    (!rows.is_empty()).then_some(Use { mode, rows })
}

fn output<'a>(inputs: &'a Map<String, Value>, name: &str) -> Option<&'a str> {
    inputs.get(name)?["output"].as_str().filter(|action| !action.is_empty())
}

pub fn expected(input: &Input, mode: &str) -> Vec<&'static str> {
    let click = input.has_click().then_some("click");
    let touch = input.has_touch().then_some("touch");
    let value = input.has_value().then_some("value");
    let force = input.has_force().then_some("force");
    let list = match mode {
        "toggle_button" => vec![Some("toggle")],
        "button" => vec![click.or(value.or(force).map(|_| "click")), touch],
        "trigger" => vec![value.or(force).map(|_| "pull"), click, touch],
        "joystick" | "trackpad" => vec![Some("position"), click, touch, force],
        "dpad" => vec![Some("north"), Some("south"), Some("east"), Some("west"), Some("center")],
        "grab" => vec![Some("grab"), value, force, touch],
        "scalar_constant" => vec![Some("value")],
        _ => Vec::new(),
    };
    list.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::controls::{manifest, profiles};
    use std::fs;

    #[test]
    fn shows_what_is_on_each_key() {
        let file = std::env::temp_dir().join(format!("yakuda-controls-manifest-{}.json", std::process::id()));
        let text = "\u{feff}{\"actions\":[{\"name\":\"/actions/One_Hand/in/Jump\",\"type\":\"boolean\"},{\"name\":\"/actions/One_Hand/in/Move\",\"type\":\"vector2\"}],\"action_sets\":[{\"name\":\"/actions/One_Hand\",\"usage\":\"leftright\"}],\"localization\":[{\"language_tag\":\"en_US\",\"/actions/one_hand/in/move\":\"Walk\"},{\"language_tag\":\"de_DE\",\"/actions/one_hand/in/move\":\"Laufen\"}]}";
        fs::write(&file, text).unwrap_or_else(|err| panic!("{err}"));
        assert!(manifest::is_manifest(&file));
        let manifest = manifest::load(&file).unwrap_or_else(|err| panic!("{err}"));
        let _ = fs::remove_file(&file);
        assert_eq!(manifest.set_label(&manifest.sets[0], "de"), "One Hand (L/R)");

        let binding: Value = serde_json::from_str(
            r#"{"bindings":{"/actions/one_hand/":{"sources":[
                {"path":"/user/hand/left/input/joystick","mode":"joystick","inputs":{"click":{"output":"/actions/one_hand/in/jump"},"position":{"output":"/actions/one_hand/in/move"}}},
                {"path":"/user/hand/right/input/a","mode":"button","inputs":{"touch":{"output":""}}}]}}}"#,
        )
        .unwrap_or_default();
        let touch = profiles::ALL.iter().find(|controller| controller.id == profiles::DEFAULT).unwrap_or(&profiles::ALL[0]);
        let left = cards(&manifest, &binding, touch, "/actions/One_Hand", Side::Left, "de");
        let stick = left.iter().find(|card| card.input.name() == "joystick").unwrap_or(&left[0]);
        let rows: Vec<(&str, &str)> = stick.uses[0].rows.iter().map(|row| (row.input.as_str(), row.action.as_str())).collect();
        assert_eq!(rows, [("position", "Laufen"), ("click", "Jump")]);
        assert_eq!(left.iter().filter(|card| !card.uses.is_empty()).count(), 1);
        assert!(cards(&manifest, &binding, touch, "/actions/One_Hand", Side::Right, "fr").iter().all(|card| card.uses.is_empty()));
    }
}
