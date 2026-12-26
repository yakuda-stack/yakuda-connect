use std::collections::HashSet;
use std::fmt::Write;
use std::sync::OnceLock;

const HANDS: [&str; 2] = ["left", "right"];
const TYPES: [&str; 3] = ["bool", "float", "vector2"];

struct Profile {
    path: &'static str,
    left: &'static [&'static str],
    right: &'static [&'static str],
    both: &'static [&'static str],
}

const TOUCH_BOTH: &[&str] =
    &["squeeze/value", "trigger/value", "trigger/touch", "thumbstick", "thumbstick/x", "thumbstick/y", "thumbstick/click", "thumbstick/touch", "thumbrest/touch"];
const TOUCH_LEFT: &[&str] = &["x/click", "x/touch", "y/click", "y/touch", "menu/click"];
const TOUCH_RIGHT: &[&str] = &["a/click", "a/touch", "b/click", "b/touch", "system/click"];

const PROFILES: [Profile; 6] = [
    Profile { path: "/interaction_profiles/khr/simple_controller", left: &[], right: &[], both: &["select/click", "menu/click"] },
    Profile { path: "/interaction_profiles/oculus/touch_controller", left: TOUCH_LEFT, right: TOUCH_RIGHT, both: TOUCH_BOTH },
    Profile { path: "/interaction_profiles/meta/touch_controller_plus", left: TOUCH_LEFT, right: TOUCH_RIGHT, both: TOUCH_BOTH },
    Profile {
        path: "/interaction_profiles/valve/index_controller",
        left: &[],
        right: &[],
        both: &[
            "system/click", "system/touch", "a/click", "a/touch", "b/click", "b/touch", "squeeze/value", "squeeze/force", "trigger/click", "trigger/value", "trigger/touch", "thumbstick",
            "thumbstick/x", "thumbstick/y", "thumbstick/click", "thumbstick/touch", "trackpad", "trackpad/x", "trackpad/y", "trackpad/force", "trackpad/touch",
        ],
    },
    Profile {
        path: "/interaction_profiles/htc/vive_controller",
        left: &[],
        right: &[],
        both: &["system/click", "squeeze/click", "menu/click", "trigger/click", "trigger/value", "trackpad", "trackpad/x", "trackpad/y", "trackpad/click", "trackpad/touch"],
    },
    Profile {
        path: "/interaction_profiles/microsoft/motion_controller",
        left: &[],
        right: &[],
        both: &[
            "menu/click", "squeeze/click", "trigger/value", "thumbstick", "thumbstick/x", "thumbstick/y", "thumbstick/click", "trackpad", "trackpad/x", "trackpad/y", "trackpad/click",
            "trackpad/touch",
        ],
    },
];

struct Source {
    name: String,
    kind: &'static str,
    bindings: Vec<String>,
}

pub fn components(controller: &str, side: &str) -> Vec<&'static str> {
    let path = match controller {
        "knuckles" => "/interaction_profiles/valve/index_controller",
        "vive_controller" => "/interaction_profiles/htc/vive_controller",
        _ => "/interaction_profiles/oculus/touch_controller",
    };
    let own = |profile: &Profile| if side == HANDS[1] { profile.right } else { profile.left };
    PROFILES.iter().find(|profile| profile.path == path).into_iter().flat_map(|profile| own(profile).iter().chain(profile.both)).copied().collect()
}

pub fn exists(name: &str) -> bool {
    static NAMES: OnceLock<HashSet<String>> = OnceLock::new();
    NAMES.get_or_init(|| all().into_iter().map(|source| source.name).collect()).contains(name)
}

pub fn config() -> String {
    let mut text = String::new();
    for source in all() {
        let _ = writeln!(text, "[source.{}]\nactionType = action_{}", source.name, source.kind);
        if !source.bindings.is_empty() {
            let _ = writeln!(text, "bindings = {}", source.bindings.join(","));
        }
    }
    text
}

fn all() -> Vec<Source> {
    let mut sources: Vec<Source> = Vec::new();
    for profile in &PROFILES {
        for (keys, hands) in [(profile.left, &HANDS[..1]), (profile.right, &HANDS[1..]), (profile.both, &HANDS[..])] {
            for key in keys {
                let paths = hands.iter().map(|hand| format!("{}:/user/hand/{hand}/input/{key}", profile.path));
                for (name, kind) in variants(key) {
                    match sources.iter_mut().find(|source| source.name == name) {
                        Some(source) => source.bindings.extend(paths.clone()),
                        None => sources.push(Source { name, kind, bindings: paths.clone().collect() }),
                    }
                }
            }
        }
    }
    sources.extend(TYPES.map(|kind| Source { name: format!("yc_off_{kind}"), kind, bindings: Vec::new() }));
    sources
}

fn variants(key: &str) -> Vec<(String, &'static str)> {
    let Some((base, part)) = key.split_once('/') else { return vec![(key.into(), "vector2")]; };
    let name = format!("{base}_{part}");
    match part {
        "click" => vec![(name.clone(), "bool"), (format!("{name}_f"), "float")],
        "touch" => vec![(name, "bool")],
        "value" | "force" => vec![(name.clone(), "float"), (format!("{name}_b"), "bool")],
        _ => vec![(name, "float")],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_path_names_one_real_hand() {
        let sources = all();
        let bindings = |name: &str| sources.iter().find(|source| source.name == name).map(|source| source.bindings.clone()).unwrap_or_default();
        assert!(sources.iter().flat_map(|source| &source.bindings).all(|path| path.contains("/hand/left/") || path.contains("/hand/right/")));
        let touch = |path: &&String| path.contains("touch_controller");
        assert_eq!(bindings("x_click").iter().filter(touch).count(), 2);
        assert!(bindings("x_click").iter().all(|path| path.contains("/left/")));
        assert!(bindings("a_click").iter().filter(touch).all(|path| path.contains("/right/")));
        assert_eq!(bindings("trigger_value").len(), 10);
        assert!(bindings("yc_off_vector2").is_empty());
    }
}
