use crate::logic::controls::openxr::state::{Action, Mapping, Paths};
use std::collections::{HashMap, HashSet};

const HEADER: usize = 24;
const COMMAND_DATA: usize = 232;
const LAYER_SET: &str = "layer_action_set";
const TO_APP: u8 = 1;
const TO_ALL: u8 = 15;
const COMMAND: u8 = 12;
const REGISTER: u8 = 13;

#[derive(Clone, Copy)]
pub enum Ask {
    Reload = 2,
    AppBindings = 9,
    LayerBindings = 10,
    ActionMaps = 13,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    App { full: String, short: String },
    Gone,
    Action { action: Action },
    Binding { set: String, action: String, path: String },
    Map { action: String, hand: String, active: bool },
}

pub fn register() -> Vec<u8> {
    let mut packet = header(TO_ALL, REGISTER, 0);
    packet.push(0);
    packet
}

pub fn ask(pid: i32, question: Ask) -> Vec<u8> {
    let mut packet = header(TO_APP, COMMAND, pid);
    packet.extend((question as i32).to_le_bytes());
    packet.extend([0; 16 + 4 + COMMAND_DATA]);
    packet
}

pub fn read(raw: &[u8]) -> Option<(i32, Event)> {
    let pid = i32::from_le_bytes(raw.get(20..24)?.try_into().ok()?);
    let data = &raw[HEADER..];
    let event = match raw[1] {
        0 => Event::App { full: text(data, 0, 32).unwrap_or_default(), short: text(raw, 2, 13)? },
        2 => {
            let mask = *data.get(212)?;
            let hands: Vec<String> = ["left", "right"].iter().enumerate().filter(|(index, _)| mask & (1 << index) != 0).map(|(_, hand)| hand.to_string()).collect();
            Event::Action {
                action: Action {
                    kind: i32::from_le_bytes(data.get(16..20)?.try_into().ok()?),
                    set: text(data, 20, 32)?,
                    name: text(data, 52, 128)?,
                    description: text(data, 180, 32)?,
                    hands: if hands.is_empty() { vec![String::new()] } else { hands },
                },
            }
        }
        6 => {
            let hand = match data.get(160)? {
                0 => "left",
                1 => "right",
                4 => "",
                _ => return None,
            };
            Event::Map { action: text(data, 20, 128)?, hand: hand.into(), active: *data.get(196)? != 0 }
        }
        8 => Event::Binding { action: text(data, 4, 128)?, set: text(data, 132, 32)?, path: text(data, 176, 64)? },
        14 => Event::Gone,
        _ => return None,
    };
    Some((pid, event))
}

pub fn collect(events: Vec<Event>) -> (Vec<Action>, Paths, Paths) {
    let mut actions: Vec<Action> = Vec::new();
    let mut bindings = Paths::new();
    let mut sources = Paths::new();
    let mut seen = HashSet::new();
    for event in events {
        match event {
            Event::Action { action } if action.set == LAYER_SET => {
                sources.entry(action.name).or_default();
            }
            Event::Action { action } => {
                if seen.insert((action.set.clone(), action.name.clone())) {
                    actions.push(action);
                }
            }
            Event::Binding { set, action, path } => {
                let list = if set == LAYER_SET { &mut sources } else { &mut bindings }.entry(action).or_default();
                if !path.is_empty() && !list.contains(&path) {
                    list.push(path);
                }
            }
            _ => {}
        }
    }
    (actions, bindings, sources)
}

pub fn reload_is_safe(events: &[Event], mappings: &[Mapping]) -> Option<bool> {
    let mut active: HashMap<(&str, &str), bool> = HashMap::new();
    for event in events {
        if let Event::Map { action, hand, active: on } = event {
            active.insert((action, hand), *on);
        }
    }
    let kept = |action: &str, hand: &str| mappings.iter().any(|mapping| mapping.action == action && (hand.is_empty() || mapping.hand.is_empty() || mapping.hand == hand));
    (!active.is_empty()).then(|| active.iter().all(|((action, hand), on)| !on || kept(action, hand)))
}

fn header(target: u8, kind: u8, pid: i32) -> Vec<u8> {
    let mut packet = vec![target, kind];
    packet.extend(b"yakuda\0\0\0\0\0\0\0");
    packet.push(0);
    packet.extend(pid.to_le_bytes());
    packet.extend((std::process::id() as i32).to_le_bytes());
    packet
}

fn text(data: &[u8], start: usize, length: usize) -> Option<String> {
    let bytes = data.get(start..start + length)?;
    let end = bytes.iter().position(|byte| *byte == 0).unwrap_or(length);
    Some(String::from_utf8_lossy(&bytes[..end]).into())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn packet(kind: u8, pid: i32, name: &str, data: &[u8]) -> Vec<u8> {
        let mut raw = vec![0; HEADER];
        raw[1] = kind;
        raw[2..2 + name.len()].copy_from_slice(name.as_bytes());
        raw[20..24].copy_from_slice(&pid.to_le_bytes());
        raw.extend(data);
        raw
    }

    pub fn action(set: &str, name: &str, kind: i32, mask: u8) -> Vec<u8> {
        let mut data = vec![0; 216];
        data[16..20].copy_from_slice(&kind.to_le_bytes());
        data[20..20 + set.len()].copy_from_slice(set.as_bytes());
        data[52..52 + name.len()].copy_from_slice(name.as_bytes());
        data[212] = mask;
        data
    }

    pub fn binding(set: &str, name: &str, path: &str) -> Vec<u8> {
        let mut data = vec![0; 304];
        data[4..4 + name.len()].copy_from_slice(name.as_bytes());
        data[132..132 + set.len()].copy_from_slice(set.as_bytes());
        data[176..176 + path.len()].copy_from_slice(path.as_bytes());
        data
    }

    #[test]
    fn sizes_match_xrbinder() {
        assert_eq!(header(TO_ALL, REGISTER, 0).len(), HEADER);
        assert_eq!(ask(7, Ask::Reload).len(), HEADER + 256);
        assert_eq!(read(&[0; 5]), None);
    }

    #[test]
    fn reads_what_the_game_sends() {
        let raw = [
            packet(2, 9, "Game", &action("main", "jump", 1, 3)),
            packet(2, 9, "Game", &action("main", "jump", 1, 3)),
            packet(2, 9, "Game", &action("main", "menu", 1, 0)),
            packet(8, 9, "Game", &binding("main", "jump", "/user/hand/left/input/x/click")),
            packet(2, 9, "Game", &action(LAYER_SET, "x_click", 1, 3)),
            packet(8, 9, "Game", &binding(LAYER_SET, "x_click", "/user/hand/left/input/x/click")),
        ];
        let events = raw.iter().filter_map(|raw| read(raw)).map(|(_, event)| event).collect();
        let (actions, bindings, sources) = collect(events);
        assert_eq!(actions.iter().map(|action| (action.name.as_str(), action.hands.len())).collect::<Vec<_>>(), [("jump", 2), ("menu", 1)]);
        assert_eq!((bindings["jump"].len(), sources["x_click"].len()), (1, 1));
    }

    #[test]
    fn never_removes_a_change_live() {
        let map = |action: &str, hand: &str, active| Event::Map { action: action.into(), hand: hand.into(), active };
        let mapping = |action: &str, hand: &str| Mapping { action: action.into(), hand: hand.into(), ..Mapping::default() };
        let events = [map("jump", "left", true), map("jump", "", true), map("menu", "left", false)];
        assert_eq!(reload_is_safe(&[], &[]), None);
        assert_eq!(reload_is_safe(&events, &[mapping("jump", "left")]), Some(true));
        assert_eq!(reload_is_safe(&events, &[mapping("jump", "right")]), Some(false));
        assert_eq!(reload_is_safe(&events, &[mapping("menu", "left")]), Some(false));
    }
}
