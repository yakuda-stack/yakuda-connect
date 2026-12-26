use crate::logic::controls::bindings;
use crate::logic::controls::editor;
use crate::logic::controls::manifest::Manifest;
use crate::logic::controls::profiles::{Controller, Input, Kind, Side};
use serde_json::{Value, json};

pub const CHORD_KINDS: [&str; 4] = ["held", "single", "click", "touch"];
pub const LISTS: [List; 4] = [List::Poses, List::Skeleton, List::Haptics, List::Chords];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum List {
    Poses,
    Skeleton,
    Haptics,
    Chords,
}

pub struct Source {
    pub path: String,
    pub input: &'static Input,
    pub side: Side,
}

impl List {
    pub fn key(self) -> &'static str {
        match self {
            List::Poses => "poses",
            List::Skeleton => "skeleton",
            List::Haptics => "haptics",
            List::Chords => "chords",
        }
    }

    fn action(self) -> (&'static str, &'static str) {
        match self {
            List::Poses => ("in", "pose"),
            List::Skeleton => ("in", "skeleton"),
            List::Haptics => ("out", "vibration"),
            List::Chords => ("in", "boolean"),
        }
    }

    fn takes(self, input: &Input) -> bool {
        match self {
            List::Poses => input.kind == Kind::Pose,
            List::Skeleton => input.kind == Kind::Skeleton,
            List::Haptics => input.kind == Kind::Vibration,
            List::Chords => !matches!(input.kind, Kind::Pose | Kind::Skeleton | Kind::Vibration) && input.name() != "system",
        }
    }
}

pub fn sources(controller: &Controller, binding: &Value, list: List) -> Vec<Source> {
    let mut found: Vec<Source> = Vec::new();
    for &side in controller.sides() {
        for input in controller.all(side).into_iter().filter(|input| list.takes(input)) {
            let path = editor::full_path(binding, controller, input, side);
            if !found.iter().any(|source| source.path.eq_ignore_ascii_case(&path)) {
                found.push(Source { path, input, side });
            }
        }
    }
    found
}

pub fn actions(manifest: &Manifest, set: &str, list: List, current: &str) -> Vec<String> {
    let (direction, kind) = list.action();
    let mut actions: Vec<String> = manifest.actions(set, direction, Some(kind)).into_iter().map(str::to_string).collect();
    if !current.is_empty() && !actions.iter().any(|action| action.eq_ignore_ascii_case(current)) {
        actions.push(current.into());
    }
    actions
}

pub fn entries<'a>(binding: &'a Value, set: &str, list: List) -> &'a [Value] {
    bindings::set_name(binding, set).and_then(|name| binding["bindings"][name][list.key()].as_array()).map_or(&[], Vec::as_slice)
}

pub fn new_entry(manifest: &Manifest, binding: &Value, controller: &Controller, set: &str, list: List) -> Option<Value> {
    let source = sources(controller, binding, list).into_iter().next()?;
    let action = actions(manifest, set, list, "").into_iter().next()?;
    Some(match list {
        List::Chords => json!({ "inputs": [[source.path, "held"]], "output": action }),
        _ => json!({ "output": action, "path": source.path }),
    })
}

pub fn put(binding: &mut Value, set: &str, list: List, index: Option<usize>, entry: Option<Value>) {
    let target = editor::set_entry(binding, set);
    let mut entries = target.get(list.key()).and_then(Value::as_array).cloned().unwrap_or_default();
    match (index.filter(|index| *index < entries.len()), entry) {
        (Some(index), Some(entry)) => entries[index] = entry,
        (Some(index), None) => {
            entries.remove(index);
        }
        (None, Some(entry)) => entries.push(entry),
        (None, None) => {}
    }
    if entries.is_empty() {
        target.shift_remove(list.key());
    } else {
        target.insert(list.key().into(), entries.into());
    }
}

pub fn chord(entry: &Value) -> Vec<(String, String)> {
    let text = |value: &Value| value.as_str().map(str::to_string);
    let pair = |input: &Value| match input {
        Value::Array(pair) => Some((text(pair.first()?)?, text(pair.get(1)?)?)),
        Value::Object(_) => Some((text(&input["path"])?, text(&input["kind"]).unwrap_or_else(|| CHORD_KINDS[0].into()))),
        _ => None,
    };
    entry["inputs"].as_array().into_iter().flatten().filter_map(pair).collect()
}

pub fn set_chord(entry: &mut Value, inputs: &[(String, String)]) {
    entry["inputs"] = inputs.iter().map(|(path, kind)| json!([path, kind])).collect();
}

pub fn changed(new: &Value, old: &Value, manifest: &Manifest) -> usize {
    let differs = |set: &str, list: List| {
        let (new, old) = (entries(new, set, list), entries(old, set, list));
        new.len().abs_diff(old.len()) + new.iter().zip(old).filter(|(new, old)| new != old).count()
    };
    manifest.sets.iter().flat_map(|set| LISTS.map(|list| differs(&set.name, list))).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::controls::profiles;

    #[test]
    fn entries_can_be_added_changed_and_removed() {
        let mut binding = json!({"bindings": {"/actions/main": {"sources": [1]}}});
        let set = "/actions/Main";
        put(&mut binding, set, List::Haptics, None, Some(json!({"path": "a"})));
        put(&mut binding, set, List::Haptics, None, Some(json!({"path": "b"})));
        put(&mut binding, set, List::Haptics, Some(0), Some(json!({"path": "c"})));
        assert_eq!(binding["bindings"]["/actions/main"], json!({"sources": [1], "haptics": [{"path": "c"}, {"path": "b"}]}));
        put(&mut binding, set, List::Haptics, Some(1), None);
        put(&mut binding, set, List::Haptics, Some(0), None);
        assert_eq!(binding["bindings"]["/actions/main"], json!({"sources": [1]}));
    }

    #[test]
    fn chords_are_pairs() {
        let mut entry = json!({"inputs": [["/a", "held"], {"path": "/b"}, 5], "output": "x"});
        let inputs = chord(&entry);
        assert_eq!(inputs, [("/a".to_string(), "held".to_string()), ("/b".to_string(), "held".to_string())]);
        set_chord(&mut entry, &inputs);
        assert_eq!(entry["inputs"], json!([["/a", "held"], ["/b", "held"]]));
    }

    #[test]
    fn every_hand_has_poses_and_vibration() {
        let touch = &profiles::ALL[2];
        let paths = |list| sources(touch, &Value::Null, list).into_iter().map(|source| source.path).collect::<Vec<_>>();
        assert!(paths(List::Haptics).contains(&"/user/hand/right/output/haptic".to_string()));
        assert!(paths(List::Poses).contains(&"/user/hand/left/pose/raw".to_string()));
        assert_eq!(paths(List::Skeleton), ["/user/hand/left/input/skeleton/left", "/user/hand/right/input/skeleton/right"]);
        assert!(!paths(List::Chords).iter().any(|path| path.ends_with("/system")));
    }
}
