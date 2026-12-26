use crate::logic::controls::bindings::{Card, Row, Use};
use crate::logic::controls::openxr::state::{Action, Kind, Mapping, State};
use crate::logic::controls::profiles::{Controller, Input, Side};
use crate::logic::controls::xrbinder::sources;

pub const TILT_SOURCE: &str = "thumbstick_click";
pub const TILT: f64 = 0.5;
const TILT_RANGE: (f64, f64) = (0.2, 0.95);
const UNREAL: [&str; 2] = ["Oculus Touch (L) ", "Oculus Touch (R) "];
const TILT_PART: &str = "thumbstick/click";
const STICK: [(&str, &str, Kind); 3] = [("thumbstick", "thumbstick", Kind::Vector2), ("thumbstick/x", "thumbstick_x", Kind::Float), ("thumbstick/y", "thumbstick_y", Kind::Float)];
const DEADZONE_MIN: f64 = 0.05;
pub const DEADZONE_MAX: f64 = 0.5;

pub struct Function<'a> {
    pub action: &'a Action,
    pub hand: String,
    pub moved: bool,
}

pub fn hand(side: Side) -> &'static str {
    if side == Side::Right { "right" } else { "left" }
}

pub fn path(side: &str, part: &str) -> String {
    format!("/user/hand/{side}/input/{part}")
}

pub fn hand_of(path: &str) -> &str {
    path.strip_prefix("/user/hand/").and_then(|rest| rest.split('/').next()).unwrap_or_default()
}

pub fn base(controller: &str, input: &Input) -> Option<&'static str> {
    Some(match (controller, input.path) {
        ("oculus_touch", "/input/joystick") | ("knuckles", "/input/thumbstick") => "thumbstick",
        ("oculus_touch", "/input/system") | ("vive_controller", "/input/application_menu") => "menu",
        ("oculus_touch", "/input/x") => "x",
        ("oculus_touch", "/input/y") => "y",
        ("oculus_touch", "/input/thumbrest") => "thumbrest",
        ("oculus_touch" | "knuckles", "/input/a") => "a",
        ("oculus_touch" | "knuckles", "/input/b") => "b",
        ("knuckles" | "vive_controller", "/input/system") => "system",
        ("knuckles" | "vive_controller", "/input/trackpad") => "trackpad",
        ("oculus_touch" | "knuckles" | "vive_controller", "/input/trigger") => "trigger",
        ("oculus_touch" | "knuckles" | "vive_controller", "/input/grip") => "squeeze",
        _ => return None,
    })
}

pub fn parts(controller: &str, side: &str, base: &str) -> Vec<&'static str> {
    sources::components(controller, side).into_iter().filter(|part| part.split('/').next() == Some(base)).collect()
}

pub fn part_kind(part: &str) -> &str {
    part.split_once('/').map_or("dir", |(_, kind)| kind)
}

pub fn source_for(part: &str, kind: Kind) -> Option<String> {
    let name = part.replace('/', "_");
    let source = match (part_kind(part), kind) {
        ("dir", Kind::Vector2) => name,
        ("click" | "touch", Kind::Bool) | ("value" | "force" | "x" | "y", Kind::Float) => name,
        ("value" | "force", Kind::Bool) => format!("{name}_b"),
        ("click", Kind::Float) => format!("{name}_f"),
        _ => return None,
    };
    Some(source)
}

pub fn off(kind: Kind) -> &'static str {
    match kind {
        Kind::Bool => "yc_off_bool",
        Kind::Float => "yc_off_float",
        Kind::Vector2 => "yc_off_vector2",
    }
}

pub fn source_path(mapping: &Mapping) -> Option<String> {
    if mapping.source.is_empty() || mapping.source.starts_with("yc_off_") || mapping.source_hand.is_empty() {
        return None;
    }
    let name = mapping.source.strip_suffix("_f").or_else(|| mapping.source.strip_suffix("_b")).unwrap_or(&mapping.source);
    Some(path(&mapping.source_hand, &name.replacen('_', "/", 1)))
}

pub fn available(state: &State, source: &str, side: &str) -> bool {
    state.sources.values().all(Vec::is_empty) || state.sources.get(source).is_some_and(|paths| paths.iter().any(|path| hand_of(path) == side))
}

pub fn default_paths<'a>(state: &'a State, name: &str, hand: &str) -> Vec<&'a str> {
    state.bindings.get(name).into_iter().flatten().map(String::as_str).filter(|path| hand.is_empty() || hand_of(path) == hand).collect()
}

pub fn find<'a>(state: &'a State, name: &str, hand: &str) -> Option<&'a Mapping> {
    state.mappings.iter().find(|mapping| mapping.action == name && mapping.hand == hand)
}

pub fn current_paths(state: &State, name: &str, hand: &str) -> Vec<String> {
    match find(state, name, hand) {
        Some(mapping) => source_path(mapping).into_iter().collect(),
        None => default_paths(state, name, hand).into_iter().map(str::to_string).collect(),
    }
}

pub fn on_path<'a>(state: &'a State, path: &str) -> Vec<Function<'a>> {
    let mut found = Vec::new();
    for action in state.actions() {
        for hand in action.hands() {
            if current_paths(state, &action.name, hand).iter().any(|other| other == path) {
                let moved = find(state, &action.name, hand).is_some_and(|mapping| !at_default(state, mapping));
                found.push(Function { action, hand: hand.into(), moved });
            }
        }
    }
    found
}

pub fn hand_for<'a>(action: &'a Action, side: &str) -> &'a str {
    let hands = action.hands();
    hands.iter().find(|hand| **hand == side).or(hands.first()).copied().unwrap_or_default()
}

pub fn assign(state: &mut State, name: &str, side: &str, part: &str) -> bool {
    let Some(action) = action(state, name) else { return false; };
    let Some(source) = action.kind().and_then(|kind| source_for(part, kind)) else { return false; };
    let hand = hand_for(&action, side).to_string();
    remove(state, name, &hand);
    if default_paths(state, name, &hand) != [path(side, part)] {
        state.mappings.push(Mapping { action: name.into(), hand, source, source_hand: side.into(), ..Mapping::default() });
    }
    true
}

pub fn unassign(state: &mut State, name: &str, hand: &str, path: &str) {
    let Some(kind) = action(state, name).and_then(|action| action.kind()) else { return; };
    let was_here = find(state, name, hand).and_then(source_path).is_some_and(|target| target == path);
    remove(state, name, hand);
    if !was_here || default_paths(state, name, hand).contains(&path) {
        state.mappings.push(Mapping { action: name.into(), hand: hand.into(), source: off(kind).into(), ..Mapping::default() });
    }
}

pub fn reset(state: &mut State, paths: &[String]) {
    let touched = touched(state, paths);
    let mut place = 0;
    state.mappings.retain(|_| {
        place += 1;
        !touched[place - 1]
    });
}

pub fn has_changes(state: &State, paths: &[String]) -> bool {
    touched(state, paths).contains(&true)
}

pub fn tilt_possible(state: &State, action: &Action, side: &str, part: &str) -> bool {
    part == TILT_PART && action.kind() == Some(Kind::Bool) && [TILT_SOURCE, "thumbstick_x", "thumbstick_y"].iter().all(|source| available(state, source, side))
}

pub fn tilt(state: &State, name: &str, hand: &str) -> Option<f64> {
    find(state, name, hand).filter(|mapping| mapping.tilt).map(|mapping| clamp_tilt(mapping.tilt_threshold))
}

pub fn clamp_tilt(value: Option<f64>) -> f64 {
    let value = value.filter(|value| value.is_finite()).unwrap_or(TILT);
    (value.clamp(TILT_RANGE.0, TILT_RANGE.1) * 100.0).round() / 100.0
}

pub fn set_tilt(state: &mut State, name: &str, hand: &str, side: &str, value: Option<f64>) {
    if find(state, name, hand).is_none() && value.is_some() {
        state.mappings.push(Mapping { action: name.into(), hand: hand.into(), source: TILT_SOURCE.into(), source_hand: side.into(), ..Mapping::default() });
    }
    let Some(place) = state.mappings.iter().position(|mapping| mapping.action == name && mapping.hand == hand) else { return; };
    let mapping = &mut state.mappings[place];
    mapping.tilt = value.is_some();
    mapping.tilt_threshold = value.map(|value| clamp_tilt(Some(value))).filter(|value| *value != TILT);
    if value.is_none() && state.mappings[place].deadzone.is_none() && at_default(state, &state.mappings[place]) {
        state.mappings.remove(place);
    }
}

pub fn deadzone(state: &State, side: &str) -> Option<f64> {
    let functions = on_stick(state, side);
    let value = functions.iter().find_map(|(name, hand, _)| find(state, name, hand)?.deadzone);
    (!functions.is_empty()).then(|| value.map_or(0.0, clamp_deadzone))
}

pub fn set_deadzone(state: &mut State, side: &str, value: f64) {
    let value = clamp_deadzone(value);
    let value = (value > 0.0).then_some(value);
    for (name, hand, source) in on_stick(state, side) {
        if find(state, &name, &hand).is_none() && value.is_some() {
            state.mappings.push(Mapping { action: name.clone(), hand: hand.clone(), source: source.into(), source_hand: side.into(), ..Mapping::default() });
        }
        let Some(place) = state.mappings.iter().position(|mapping| mapping.action == name && mapping.hand == hand) else { continue; };
        state.mappings[place].deadzone = value;
        if value.is_none() && !state.mappings[place].tilt && at_default(state, &state.mappings[place]) {
            state.mappings.remove(place);
        }
    }
}

fn clamp_deadzone(value: f64) -> f64 {
    if value.is_nan() || value < DEADZONE_MIN / 2.0 {
        return 0.0;
    }
    (value.clamp(DEADZONE_MIN, DEADZONE_MAX) * 100.0).round() / 100.0
}

fn on_stick(state: &State, side: &str) -> Vec<(String, String, &'static str)> {
    if !STICK.iter().all(|(_, source, _)| available(state, source, side)) {
        return Vec::new();
    }
    let only_here = |function: &Function| !function.hand.is_empty() || default_paths(state, &function.action.name, "").iter().all(|path| hand_of(path) == side);
    STICK
    .iter()
    .flat_map(|(part, source, kind)| on_path(state, &path(side, part)).into_iter().map(move |function| (function, *source, *kind)))
    .filter(|(function, _, kind)| function.action.kind() == Some(*kind) && only_here(function))
    .map(|(function, source, _)| (function.action.name.clone(), function.hand, source))
    .collect()
}

pub fn changed(new: &[Mapping], old: &[Mapping]) -> usize {
    let same = |a: &Mapping, b: &Mapping| a.action == b.action && a.hand == b.hand;
    let gone = old.iter().filter(|mapping| !new.iter().any(|other| same(mapping, other))).count();
    gone + new.iter().filter(|mapping| old.iter().find(|other| same(mapping, other)) != Some(mapping)).count()
}

pub fn axis_changed(new: &[Mapping], old: &[Mapping]) -> bool {
    let axes = |list: &[Mapping]| {
        let mut axes: Vec<String> = list
        .iter()
        .filter(|mapping| mapping.tilt || mapping.deadzone.is_some())
        .map(|mapping| format!("{} {} {} {:?} {:?} {}", mapping.action, mapping.hand, mapping.tilt, mapping.tilt_threshold, mapping.deadzone, mapping.source_hand))
        .collect();
        axes.sort();
        axes
    };
    axes(new) != axes(old)
}

pub fn cards(state: &State, controller: &Controller, side: Side, tilt_text: &str) -> Vec<Card> {
    let hand = hand(side);
    controller
    .keys(side)
    .into_iter()
    .filter_map(|input| {
        let parts = parts(controller.id, hand, base(controller.id, input)?);
        let uses = parts.iter().filter_map(|part| {
            let rows: Vec<Row> = on_path(state, &path(hand, part))
            .into_iter()
            .map(|function| {
                let label = function.action.label();
                let mut text = UNREAL.iter().find_map(|start| label.strip_prefix(start)).unwrap_or(label).to_string();
                if let Some(value) = tilt(state, &function.action.name, &function.hand) {
                    text.push_str(&format!(" + {tilt_text} {:.0} %", value * 100.0));
                }
                Row { input: String::new(), action: text, moved: function.moved || find(state, &function.action.name, &function.hand).is_some() }
            })
            .collect();
            (!rows.is_empty()).then(|| Use { mode: part_kind(part).into(), rows })
        });
        (!parts.is_empty()).then(|| Card { input, uses: uses.collect() })
    })
    .collect()
}

fn action(state: &State, name: &str) -> Option<Action> {
    state.actions().find(|action| action.name == name).cloned()
}

fn remove(state: &mut State, name: &str, hand: &str) {
    state.mappings.retain(|mapping| mapping.action != name || mapping.hand != hand);
}

fn at_default(state: &State, mapping: &Mapping) -> bool {
    source_path(mapping).is_some_and(|target| default_paths(state, &mapping.action, &mapping.hand) == [target])
}

fn touched(state: &State, paths: &[String]) -> Vec<bool> {
    let hit = |path: &str| paths.iter().any(|other| other == path);
    state
    .mappings
    .iter()
    .map(|mapping| match source_path(mapping) {
        Some(target) => hit(&target),
        None => default_paths(state, &mapping.action, &mapping.hand).into_iter().any(hit),
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::controls::openxr::state::tests::action;
    use crate::logic::controls::profiles;

    fn game() -> State {
        let both = ["left", "right"];
        let paths = |list: &[(&str, &str)]| list.iter().map(|(hand, part)| path(hand, part)).collect();
        State {
            actions: vec![action("jump", 1, &both), action("grab", 2, &both), action("menu", 1, &[""]), action("pose", 4, &both), action("press", 1, &both)],
            bindings: [
                ("jump".to_string(), paths(&[("left", "x/click"), ("right", "a/click")])),
                ("grab".to_string(), paths(&[("left", "squeeze/value"), ("right", "squeeze/value")])),
                ("menu".to_string(), paths(&[("left", "menu/click")])),
                ("press".to_string(), paths(&[("left", "thumbstick/click"), ("right", "thumbstick/click")])),
            ]
            .into(),
            ..State::default()
        }
    }

    fn names(state: &State, hand: &str, part: &str) -> Vec<String> {
        on_path(state, &path(hand, part)).iter().map(|function| function.action.name.clone()).collect()
    }

    #[test]
    fn moves_a_function_and_back() {
        let mut state = game();
        assert!(assign(&mut state, "jump", "left", "y/click"));
        assert_eq!((names(&state, "left", "x/click").len(), names(&state, "left", "y/click"), names(&state, "right", "a/click")), (0, vec!["jump".to_string()], vec!["jump".to_string()]));
        assert_eq!(state.mappings[0].source, "y_click");
        assert!(!assign(&mut state, "jump", "left", "thumbstick"));
        unassign(&mut state, "jump", "left", &path("left", "y/click"));
        assert!(state.mappings.is_empty());
        unassign(&mut state, "jump", "left", &path("left", "x/click"));
        assert_eq!((state.mappings[0].source.as_str(), names(&state, "left", "x/click").len()), ("yc_off_bool", 0));
        assert!(has_changes(&state, &[path("left", "x/click")]) && !has_changes(&state, &[path("right", "a/click")]));
        reset(&mut state, &[path("left", "x/click")]);
        assert_eq!(state, game());
        assert!(assign(&mut state, "menu", "right", "b/click"));
        assert_eq!((state.mappings[0].hand.as_str(), names(&state, "left", "menu/click").len()), ("", 0));
    }

    #[test]
    fn types_decide_the_source() {
        assert_eq!(source_for("squeeze/value", Kind::Bool).as_deref(), Some("squeeze_value_b"));
        assert_eq!(source_for("a/click", Kind::Float).as_deref(), Some("a_click_f"));
        assert_eq!(source_for("thumbstick", Kind::Vector2).as_deref(), Some("thumbstick"));
        assert_eq!(source_for("a/touch", Kind::Float), None);
        let mapping = Mapping { source: "squeeze_value_b".into(), source_hand: "right".into(), ..Mapping::default() };
        assert_eq!(source_path(&mapping), Some(path("right", "squeeze/value")));
    }

    #[test]
    fn tilt_leaves_no_trace() {
        let mut state = game();
        set_tilt(&mut state, "press", "left", "left", Some(0.7));
        assert_eq!((tilt(&state, "press", "left"), tilt(&state, "press", "right")), (Some(0.7), None));
        assert!(!on_path(&state, &path("left", "thumbstick/click"))[0].moved);
        assert!(axis_changed(&state.mappings, &[]));
        assert_eq!(changed(&state.mappings, &[]), 1);
        set_tilt(&mut state, "press", "left", "left", None);
        assert_eq!(state, game());
    }

    #[test]
    fn deadzone_works_per_stick() {
        let mut state = game();
        assert_eq!(deadzone(&state, "left"), None);
        state.actions.extend([action("move", 3, &["left", "right"]), action("look", 3, &[""]), action("both", 3, &[""])]);
        state.bindings.insert("move".into(), vec![path("left", "thumbstick"), path("right", "thumbstick")]);
        state.bindings.insert("look".into(), vec![path("right", "thumbstick")]);
        state.bindings.insert("both".into(), vec![path("left", "thumbstick"), path("right", "thumbstick")]);
        let before = state.clone();
        set_deadzone(&mut state, "right", 0.1);
        assert_eq!((deadzone(&state, "left"), deadzone(&state, "right"), state.mappings.len()), (Some(0.0), Some(0.1), 2));
        assert!(axis_changed(&state.mappings, &before.mappings));
        set_deadzone(&mut state, "right", 0.9);
        assert_eq!(deadzone(&state, "right"), Some(DEADZONE_MAX));
        set_deadzone(&mut state, "right", 0.01);
        assert_eq!(state, before);
        state.actions.push(action("side", 2, &["left"]));
        state.bindings.insert("side".into(), vec![path("left", "thumbstick/x")]);
        set_deadzone(&mut state, "left", 0.2);
        assert_eq!(find(&state, "side", "left").map(|mapping| (mapping.source.as_str(), mapping.deadzone)), Some(("thumbstick_x", Some(0.2))));
    }

    #[test]
    fn every_key_has_a_card() {
        let state = game();
        for (id, keys) in [("oculus_touch", 7), ("knuckles", 7), ("vive_controller", 5)] {
            let controller = profiles::ALL.iter().find(|controller| controller.id == id).unwrap_or(&profiles::ALL[0]);
            assert_eq!(cards(&state, controller, Side::Left, "").len(), keys, "{id}");
        }
    }
}
