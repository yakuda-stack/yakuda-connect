use crate::logic::controls::bindings::{self, expected};
use crate::logic::controls::manifest::Manifest;
use crate::logic::controls::profiles::{Controller, Input, Kind, Side};
use serde_json::{Map, Value, json};

const JSON: &str = "json:";

pub struct Param {
    pub name: &'static str,
    pub default: &'static str,
    pub choices: Vec<&'static str>,
}

pub fn drafts(binding: &Value, set: &str, input: &Input, side: Side) -> Vec<Value> {
    bindings::sources(binding, set).iter().filter(|source| bindings::matches(source, input.path, side)).cloned().collect()
}

pub fn apply(binding: &mut Value, set: &str, input: &Input, side: Side, drafts: Vec<Value>) {
    let entry = set_entry(binding, set);
    let list = entry.entry("sources").or_insert_with(|| json!([]));
    let old = list.as_array().cloned().unwrap_or_default();
    let mine = |source: &Value| bindings::matches(source, input.path, side);
    let place = old.iter().position(mine).unwrap_or(old.len());
    let mut new: Vec<Value> = old[..place].to_vec();
    new.extend(drafts);
    new.extend(old[place..].iter().filter(|source| !mine(source)).cloned());
    *list = new.into();
}

pub fn set_entry<'a>(binding: &'a mut Value, set: &str) -> &'a mut Map<String, Value> {
    let set = bindings::set_name(binding, set).unwrap_or(set).to_string();
    let sets = object(object(binding).entry("bindings").or_insert_with(|| json!({})));
    object(sets.entry(set).or_insert_with(|| json!({})))
}

pub fn full_path(binding: &Value, controller: &Controller, input: &Input, side: Side) -> String {
    let root = if side == Side::Single && controller.hand_path(side).is_empty() { single_root(binding) } else { controller.hand_path(side).to_string() };
    format!("{root}{}", input.path)
}

pub fn has_action(draft: &Value) -> bool {
    draft["inputs"].as_object().is_some_and(|inputs| inputs.values().any(|input| input["output"].as_str().is_some_and(|action| !action.is_empty())))
}

pub fn changed(binding: &Value, saved: &Value, manifest: &Manifest, controller: &Controller) -> usize {
    let keys = || controller.sides().iter().flat_map(|side| controller.keys(*side).into_iter().map(|input| (input, *side)));
    manifest.sets.iter().map(|set| keys().filter(|(input, side)| drafts(binding, &set.name, input, *side) != drafts(saved, &set.name, input, *side)).count()).sum()
}

pub fn new_draft(binding: &Value, controller: &Controller, input: &Input, side: Side) -> Option<Value> {
    let mode = modes(input).first().copied()?;
    Some(json!({ "path": full_path(binding, controller, input, side), "mode": mode, "inputs": {} }))
}

pub fn modes(input: &Input) -> Vec<&'static str> {
    let any_part = input.has_click() || input.has_touch() || input.has_value() || input.has_force();
    match input.kind {
        Kind::Button => vec!["button", "toggle_button"],
        Kind::Trigger | Kind::Pinch => vec!["button", "toggle_button", "trigger"],
        Kind::Joystick if any_part => vec!["button", "toggle_button", "joystick", "dpad", "scroll"],
        Kind::Joystick => vec!["button", "joystick", "dpad", "scroll"],
        Kind::Trackpad if any_part => vec!["button", "toggle_button", "trackpad", "dpad", "scroll"],
        Kind::Trackpad => vec!["button", "trackpad", "dpad", "scroll"],
        _ => Vec::new(),
    }
}

pub fn mode(draft: &Value) -> String {
    draft["mode"].as_str().unwrap_or_default().to_lowercase()
}

pub fn set_mode(input: &Input, draft: &mut Value, new: &str) {
    if mode(draft) == new {
        return;
    }
    let allowed = expected(input, new);
    draft["mode"] = new.into();
    object(&mut draft["inputs"]).retain(|name, _| allowed.contains(&name.as_str()));
}

pub fn inputs(input: &Input, draft: &Value) -> Vec<String> {
    let given: Vec<String> = draft["inputs"].as_object().map(|inputs| inputs.keys().cloned().collect()).unwrap_or_default();
    let mode = mode(draft);
    if mode == "toggle_button" && !given.is_empty() {
        return given;
    }
    let mut names: Vec<String> = expected(input, &mode).into_iter().map(str::to_string).collect();
    let extra: Vec<String> = given.into_iter().filter(|name| !names.contains(name)).collect();
    names.extend(extra);
    names
}

pub fn action<'a>(draft: &'a Value, name: &str) -> &'a str {
    draft["inputs"][name]["output"].as_str().unwrap_or_default()
}

pub fn set_action(draft: &mut Value, name: &str, action: &str) {
    let inputs = object(&mut draft["inputs"]);
    if action.is_empty() {
        inputs.shift_remove(name);
    } else {
        object(inputs.entry(name).or_insert_with(|| json!({}))).insert("output".into(), action.into());
    }
}

pub fn choices(manifest: &Manifest, set: &str, draft: &Value, name: &str) -> Vec<String> {
    let current = action(draft, name);
    let mut list: Vec<String> = manifest.actions(set, "in", wanted_kind(&mode(draft), name)).into_iter().map(str::to_string).collect();
    if !current.is_empty() && !list.iter().any(|action| action.eq_ignore_ascii_case(current)) {
        list.push(current.into());
    }
    list
}

fn wanted_kind(mode: &str, name: &str) -> Option<&'static str> {
    match (mode, name) {
        ("trigger", "pull") | ("grab", "value" | "force") | ("joystick" | "trackpad", "force") | ("scalar_constant", "value") => Some("vector1"),
        ("joystick" | "trackpad", "position") => Some("vector2"),
        ("toggle_button", "toggle" | "click" | "touch") | ("button" | "trigger" | "joystick" | "trackpad", "click" | "touch") | ("dpad", _) | ("grab", "grab" | "touch") => Some("boolean"),
        _ => None,
    }
}

pub fn params(draft: &Value) -> Vec<(String, String)> {
    let text = |value: &Value| value.as_str().map_or_else(|| format!("{JSON}{value}"), str::to_string);
    draft["parameters"].as_object().map(|params| params.iter().map(|(name, value)| (name.clone(), text(value))).collect()).unwrap_or_default()
}

pub fn set_param(draft: &mut Value, name: &str, text: &str) -> Result<(), String> {
    let value = match text.strip_prefix(JSON) {
        Some(json) => serde_json::from_str(json).map_err(|err| err.to_string())?,
        None => text.into(),
    };
    object(&mut draft["parameters"]).insert(name.into(), value);
    Ok(())
}

pub fn remove_param(draft: &mut Value, name: &str) {
    let params = object(&mut draft["parameters"]);
    params.shift_remove(name);
    if params.is_empty() {
        object(draft).shift_remove("parameters");
    }
}

pub fn known_params(input: &Input, mode: &str) -> Vec<Param> {
    let param = |name, default| Param { name, default, choices: Vec::new() };
    let parts: Vec<&str> = [(input.has_click(), "click"), (input.has_touch(), "touch"), (input.has_value(), "value"), (input.has_force(), "force")].into_iter().filter(|(has, _)| *has).map(|(_, name)| name).collect();
    let analog = input.has_value() || input.has_force();
    match mode {
        "dpad" => {
            let mut sub: Vec<&str> = ["touch", "click"].into_iter().filter(|part| parts.contains(part)).collect();
            if sub.is_empty() {
                sub = vec!["touch", "click"];
            }
            vec![param("deadzone_pct", "25"), param("overlap_pct", "0"), Param { name: "sub_mode", default: sub[0], choices: sub }]
        }
        "button" | "toggle_button" | "trigger" => {
            let mut list = Vec::new();
            if parts.len() > 1 || analog {
                let default = ["force", "value", "click", "touch"].into_iter().find(|part| parts.contains(part)).unwrap_or("click");
                list.push(Param { name: "force_input", default, choices: parts });
            }
            if analog {
                list.extend([param("click_activate_threshold", "0.8"), param("click_deactivate_threshold", "0.7"), param("touch_activate_threshold", "0.1"), param("touch_deactivate_threshold", "0.05")]);
            }
            list.push(param("haptic_amplitude", "0.0"));
            list
        }
        "grab" => vec![param("force_hold_threshold", "0.02"), param("force_release_threshold", "0.01")],
        "joystick" | "trackpad" => vec![param("deadzone_pct", "0"), param("maxzone_pct", "100"), Param { name: "invert", default: "n", choices: vec!["n", "x", "y", "xy"] }],
        _ => Vec::new(),
    }
}

fn single_root(binding: &Value) -> String {
    let sets = binding["bindings"].as_object().into_iter().flat_map(Map::values);
    let entries = sets.flat_map(|set| ["sources", "poses", "skeleton", "haptics"].into_iter().filter_map(|key| set[key].as_array()).flatten());
    entries
    .filter_map(|entry| entry["path"].as_str())
    .find_map(|path| ["/input/", "/pose/", "/output/"].iter().filter_map(|part| path.find(part)).min().filter(|place| *place > 0).map(|place| path[..place].to_string()))
    .unwrap_or_default()
}

fn object(value: &mut Value) -> &mut Map<String, Value> {
    if !value.is_object() {
        *value = json!({});
    }
    match value {
        Value::Object(map) => map,
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::controls::profiles;

    fn touch(name: &str, side: Side) -> &'static Input {
        let controller = profiles::ALL.iter().find(|controller| controller.id == profiles::DEFAULT).unwrap_or(&profiles::ALL[0]);
        controller.keys(side).into_iter().find(|input| input.name() == name).unwrap_or_else(|| panic!("{name}"))
    }

    #[test]
    fn change_stays_in_its_place() {
        let source = |path: &str| json!({"path": path, "mode": "button", "inputs": {}, "extra": 1});
        let mut binding = json!({"name": "mine", "bindings": {"/actions/main": {"haptics": [1], "sources": [
            source("/user/hand/left/input/x"), source("/user/hand/left/input/trigger"), source("/user/hand/right/input/trigger"), source("/user/hand/left/input/trigger")]}}});
        let trigger = touch("trigger", Side::Left);
        let mut list = drafts(&binding, "/actions/Main/", trigger, Side::Left);
        assert_eq!(list.len(), 2);
        list.truncate(1);
        set_action(&mut list[0], "click", "/actions/main/in/fire");
        apply(&mut binding, "/actions/Main/", trigger, Side::Left, list);
        let set = &binding["bindings"]["/actions/main"];
        let paths: Vec<&str> = set["sources"].as_array().into_iter().flatten().filter_map(|source| source["path"].as_str()).collect();
        assert_eq!(paths, ["/user/hand/left/input/x", "/user/hand/left/input/trigger", "/user/hand/right/input/trigger"]);
        assert_eq!(set["sources"][1]["inputs"]["click"]["output"], "/actions/main/in/fire");
        assert_eq!((set["sources"][1]["extra"].as_i64(), set["haptics"][0].as_i64(), binding["name"].as_str()), (Some(1), Some(1), Some("mine")));

        assert!(!has_action(&json!({"inputs": {"click": {"output": ""}}})) && has_action(&set["sources"][1]));

        let mut empty = Value::Null;
        apply(&mut empty, "/actions/main", trigger, Side::Left, vec![source("a")]);
        assert_eq!(empty["bindings"]["/actions/main"]["sources"][0]["path"], "a");
    }

    #[test]
    fn mode_change_drops_what_does_not_fit() {
        let stick = touch("joystick", Side::Left);
        let mut draft = json!({"mode": "joystick", "inputs": {"position": {"output": "/a"}, "click": {"output": "/b"}}});
        set_mode(stick, &mut draft, "button");
        assert_eq!((action(&draft, "position"), action(&draft, "click")), ("", "/b"));
        assert_eq!(inputs(stick, &draft), ["click", "touch"]);
        set_action(&mut draft, "click", "");
        assert_eq!(draft["inputs"], json!({}));
    }

    #[test]
    fn parameters_keep_their_type() {
        let mut draft = json!({"parameters": {"deadzone_pct": "10", "other": 0.5}});
        assert_eq!(params(&draft), [("deadzone_pct".to_string(), "10".to_string()), ("other".to_string(), "json:0.5".to_string())]);
        assert!(set_param(&mut draft, "other", "json:{").is_err());
        assert!(set_param(&mut draft, "other", "json:true").is_ok());
        assert_eq!(draft["parameters"]["other"], true);
        remove_param(&mut draft, "other");
        remove_param(&mut draft, "deadzone_pct");
        assert_eq!(draft, json!({}));
    }

    #[test]
    fn new_keys_know_their_device() {
        let pad = &profiles::ALL[0];
        let button = pad.keys(Side::Single)[0];
        let binding = json!({"bindings": {"/actions/main": {"sources": [{"path": "/user/gamepad/input/b"}]}}});
        assert_eq!(new_draft(&binding, pad, button, Side::Single).map(|draft| draft["path"].clone()), Some("/user/gamepad/input/a".into()));
        let left = new_draft(&binding, &profiles::ALL[2], touch("x", Side::Left), Side::Left);
        assert_eq!(left.map(|draft| draft["path"].clone()), Some("/user/hand/left/input/x".into()));
    }
}
