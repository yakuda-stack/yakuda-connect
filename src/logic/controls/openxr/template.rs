use crate::logic::controls::openxr::rules;
use crate::logic::controls::openxr::state::{Action, Kind, State};

const PARTS: [(&str, &[&str]); 6] = [
    ("thumbrest", &["thumbrest"]),
    ("thumbstick", &["thumbstick", "joystick", "stick", "trackpad", "touchpad", "analog"]),
    ("trigger", &["trigger"]),
    ("squeeze", &["grip", "squeeze"]),
    ("menu", &["menu"]),
    ("system", &["system"]),
];
const LETTERS: [&str; 4] = ["a", "b", "x", "y"];
const PRESS: [&str; 5] = ["button", "press", "click", "touch", "btn"];
const MEANINGS: [(&[&str], &str, &str); 10] = [
    (&["primary"], "a", ""),
    (&["secondary"], "b", ""),
    (&["jump"], "a", "right"),
    (&["crouch", "prone", "duck"], "thumbstick/click", "right"),
    (&["sprint", "run"], "thumbstick/click", "left"),
    (&["pause", "options", "quickmenu"], "menu", "left"),
    (&["mute", "mic", "microphone", "voice", "talk"], "y", "left"),
    (&["back", "cancel"], "b", "right"),
    (&["grab", "grabbing", "pickup", "pick", "hold", "drop", "climb"], "squeeze", ""),
    (&["use", "interact", "fire", "shoot", "select", "confirm"], "trigger", ""),
];
const MOVE: [&str; 6] = ["move", "movement", "locomotion", "walk", "strafe", "teleport"];
const TURN: [&str; 7] = ["turn", "rotate", "rotation", "look", "snap", "camera", "scroll"];

struct Target {
    base: &'static str,
    side: &'static str,
    kinds: Vec<&'static str>,
}

pub fn offered(state: &State) -> bool {
    let bound = state.actions().any(|action| state.bindings.get(&action.name).is_some_and(|paths| !paths.is_empty()));
    state.mappings.is_empty() && !bound && state.actions().next().is_some()
}

pub fn apply(state: &mut State) -> usize {
    let controller = state.controller();
    let actions: Vec<Action> = state.actions().cloned().collect();
    let mut matched = 0;
    for action in &actions {
        let Some(target) = target(action) else { continue; };
        let sides: Vec<&str> = if !target.side.is_empty() {
            vec![target.side]
        } else if action.hands.iter().any(|hand| !hand.is_empty()) {
            action.hands()
        } else {
            vec!["left", "right"]
        };
        let mut hit = false;
        for side in sides {
            if hit && action.hands() == [""] {
                break;
            }
            hit |= part(controller, side, &target, action).is_some_and(|part| rules::assign(state, &action.name, side, part));
        }
        matched += usize::from(hit);
    }
    matched
}

fn target(action: &Action) -> Option<Target> {
    let words = words(action);
    let any = |list: &[&str]| list.iter().any(|word| words.iter().any(|own| own == word));
    let side = match (any(&["left", "l", "lhand", "lefthand"]), any(&["right", "r", "rhand", "righthand"])) {
        (true, false) => "left",
        (false, true) => "right",
        _ => "",
    };
    let kind = action.kind()?;
    let kinds = |base: &str| match kind {
        Kind::Vector2 => vec![""],
        Kind::Float if base == "thumbstick" && any(&["x", "horizontal"]) => vec!["x"],
        Kind::Float if base == "thumbstick" && any(&["y", "vertical"]) => vec!["y"],
        Kind::Float if base == "thumbstick" => Vec::new(),
        Kind::Float => vec!["value", "force", "click"],
        Kind::Bool if base == "thumbrest" || any(&["touch"]) => vec!["touch"],
        Kind::Bool => vec!["click", "value"],
    };
    if let Some((base, _)) = PARTS.iter().find(|(_, words)| any(words)) {
        let menu = ["menu", "system"].contains(base) && side != "right";
        return Some(Target { base: if menu { "menu" } else { base }, side: if menu { "left" } else { side }, kinds: kinds(base) });
    }
    if !any(&["axis"]) && any(&PRESS) && let Some(letter) = LETTERS.iter().find(|letter| any(&[letter])) {
        return Some(Target { base: letter, side, kinds: kinds(letter) });
    }
    if kind == Kind::Vector2 || (kind == Kind::Float && any(&["horizontal", "vertical"])) {
        let side = if any(&MOVE) { "left" } else if any(&TURN) { "right" } else if kind == Kind::Vector2 { side } else { return None; };
        return Some(Target { base: "thumbstick", side, kinds: kinds("thumbstick") });
    }
    let (_, part, fixed) = MEANINGS.iter().find(|(words, _, _)| any(words))?;
    let (base, exact) = part.split_once('/').map_or((*part, None), |(base, kind)| (base, Some(kind)));
    Some(Target { base, side: if side.is_empty() { fixed } else { side }, kinds: exact.map_or_else(|| kinds(base), |kind| vec![kind]) })
}

fn part(controller: &str, side: &str, target: &Target, action: &Action) -> Option<&'static str> {
    let kind = action.kind()?;
    let instead: &[&str] = match target.base {
        "x" => &["a"],
        "y" => &["b"],
        "a" => &["x"],
        "b" => &["y"],
        "menu" => &["system", "b", "y"],
        "system" => &["menu", "b"],
        "thumbstick" => &["trackpad"],
        _ => &[],
    };
    std::iter::once(&target.base).chain(instead).find_map(|base| {
        let parts = rules::parts(controller, side, base);
        target.kinds.iter().find_map(|wanted| {
            let name = if wanted.is_empty() { base.to_string() } else { format!("{base}/{wanted}") };
            parts.iter().copied().find(|part| *part == name && rules::source_for(part, kind).is_some())
        })
    })
}

fn words(action: &Action) -> Vec<String> {
    let mut text = String::new();
    let mut small = false;
    for letter in format!("{} {}", action.name, action.description).chars() {
        if small && letter.is_ascii_uppercase() {
            text.push(' ');
        }
        small = letter.is_ascii_lowercase();
        text.push(letter.to_ascii_lowercase());
    }
    let text = text.replace("oculus touch", "oculustouch");
    text.split(|letter: char| !letter.is_ascii_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_string).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::controls::openxr::state::tests::action;

    #[test]
    fn finds_common_keys() {
        let both = ["left", "right"];
        let mut state = State {
            actions: vec![
                action("oculustouch_left_x_click", 1, &both),
                action("Thumbstick_X", 2, &both),
                action("Move", 3, &[""]),
                action("Jump", 1, &[""]),
                action("GrabObject", 2, &both),
                action("primary_touch", 1, &both),
                action("Zzz", 1, &both),
            ],
            ..State::default()
        };
        assert!(offered(&state));
        assert_eq!(apply(&mut state), 6);
        assert!(!offered(&state));
        let place = |name: &str, hand: &str| rules::current_paths(&state, name, hand).join(",");
        assert_eq!(place("oculustouch_left_x_click", "left"), "/user/hand/left/input/x/click");
        assert_eq!(place("Thumbstick_X", "right"), "/user/hand/right/input/thumbstick/x");
        assert_eq!(place("Move", ""), "/user/hand/left/input/thumbstick");
        assert_eq!(place("Jump", ""), "/user/hand/right/input/a/click");
        assert_eq!(place("GrabObject", "left"), "/user/hand/left/input/squeeze/value");
        assert_eq!((place("primary_touch", "left"), place("primary_touch", "right")), ("/user/hand/left/input/x/touch".into(), "/user/hand/right/input/a/touch".into()));
        assert_eq!(place("Zzz", "left"), "");
    }
}
