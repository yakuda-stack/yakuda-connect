use crate::logic::controls::drawing::Placed;
use crate::logic::controls::profiles::{self, Controller, Side};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const FILE: &str = ".config/yakuda-connect-rust/controls_layout.json";
const PYTHON_FILE: &str = ".config/yakuda-connect/controls_layout.json";
const PICTURES: &str = ".config/yakuda-connect-rust/controls";
pub const PICTURE_TYPES: [&str; 5] = ["png", "jpg", "jpeg", "webp", "svg"];
const SHIFT_X: (f32, f32) = (-20.0, 6.0);
const SHIFT_Y: f32 = 400.0;
const GAP: f32 = 7.0;

pub type Layouts = BTreeMap<String, Layout>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub compact: Vec<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub outer: BTreeMap<String, f32>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub points: BTreeMap<String, (f32, f32)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shift: Option<(f32, f32)>,
}

pub fn key(controller: &Controller, side: Side) -> String {
    let side = match side {
        Side::Left => "left",
        Side::Right => "right",
        Side::Single => "single",
    };
    format!("{}:{side}", controller.id)
}

pub fn load() -> Layouts {
    let text = |file: &str| fs::read_to_string(home().join(file));
    match text(FILE) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
        Err(_) => text(PYTHON_FILE).ok().and_then(|text| serde_json::from_str(&text).ok()).map(|data| from_python(&data)).unwrap_or_default(),
    }
}

pub fn save(layouts: &Layouts) -> io::Result<()> {
    let path = home().join(FILE);
    let part = path.with_extension("json.part");
    fs::create_dir_all(path.parent().unwrap_or(Path::new("/")))?;
    fs::write(&part, serde_json::to_string_pretty(layouts)?)?;
    fs::rename(part, path)
}

pub fn from_python(data: &Value) -> Layouts {
    let paths = |value: &Value| value.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
    let outer = |value: &Value| match value {
        Value::Object(places) => places.iter().map(|(path, y)| (path.clone(), y.as_f64().unwrap_or(0.0).max(0.0) as f32)).collect(),
        _ => value.as_array().into_iter().flatten().filter_map(Value::as_str).map(|path| (path.to_string(), 0.0)).collect(),
    };
    let entries = data.as_object().into_iter().flatten().filter(|(key, _)| key.contains(':'));
    entries
    .map(|(key, entry)| (key.clone(), Layout { order: paths(&entry["order"]), compact: paths(&entry["compact"]), outer: outer(&entry["outer"]), ..Layout::default() }))
    .filter(|(_, layout)| *layout != Layout::default())
    .collect()
}

pub fn of(layouts: &Layouts, controller: &Controller, side: Side) -> Layout {
    let mut layout = layouts.get(&key(controller, side)).cloned().unwrap_or_default();
    if layout.points.is_empty() && picture(controller, side).is_some_and(|(_, mirror)| mirror) {
        let other = layouts.get(&key(controller, other(side))).map(|layout| layout.points.clone()).unwrap_or_default();
        layout.points = other.into_iter().map(|(path, (x, y))| (path, (1.0 - x, y))).collect();
    }
    layout
}

pub fn has_own(layouts: &Layouts, controller: &Controller) -> bool {
    let own = |side: &Side| layouts.get(&key(controller, *side)).is_some_and(|layout| !layout.order.is_empty() || !layout.compact.is_empty() || !layout.outer.is_empty() || layout.shift.is_some());
    controller.sides().iter().any(own)
}

pub fn reset(layouts: &mut Layouts, controller: &Controller) {
    for &side in controller.sides() {
        if let Some(layout) = layouts.get_mut(&key(controller, side)) {
            *layout = Layout { points: std::mem::take(&mut layout.points), ..Layout::default() };
        }
    }
    layouts.retain(|_, layout| *layout != Layout::default());
}

pub fn drop_place(cards: &[Placed], index: usize, y: f32) -> usize {
    let center = y + cards.get(index).map_or(0.0, |card| card.height) / 2.0;
    cards.iter().enumerate().filter(|(other, card)| *other != index && !card.outer && card.y + card.height / 2.0 < center).count()
}

pub fn drop_line(cards: &[Placed], index: usize, y: f32) -> f32 {
    let place = drop_place(cards, index, y);
    let mut others = cards.iter().enumerate().filter(|(other, card)| *other != index && !card.outer).map(|(_, card)| card);
    match place {
        0 => others.next().map_or(0.0, |card| card.y - GAP / 2.0),
        _ => others.nth(place - 1).map_or(0.0, |card| card.y + card.height + GAP / 2.0),
    }
}

pub fn moved(cards: &[Placed], index: usize, y: f32) -> Vec<String> {
    let mut order: Vec<String> = cards.iter().map(|card| card.card.input.path.to_string()).collect();
    if index < order.len() {
        let place = drop_place(cards, index, y);
        let inner: Vec<usize> = (0..cards.len()).filter(|other| *other != index && !cards[*other].outer).collect();
        let target = inner.get(place).copied().or_else(|| inner.last().map(|last| last + 1)).unwrap_or(index);
        let path = order.remove(index);
        order.insert(if target > index { target - 1 } else { target }, path);
    }
    order
}

pub fn clamp_shift(x: f32, y: f32) -> Option<(f32, f32)> {
    let shift = (x.clamp(SHIFT_X.0, SHIFT_X.1).round(), y.clamp(-SHIFT_Y, SHIFT_Y).round());
    (shift != (0.0, 0.0)).then_some(shift)
}

pub fn picture(controller: &Controller, side: Side) -> Option<(PathBuf, bool)> {
    let find = |side: Side| {
        let start = picture_start(controller, side);
        fs::read_dir(home().join(PICTURES)).ok()?.flatten().map(|entry| entry.path()).filter(|path| path.file_name().is_some_and(|name| name.to_string_lossy().starts_with(&start))).max()
    };
    find(side).map(|path| (path, false)).or_else(|| if side == Side::Single { None } else { find(other(side)).map(|path| (path, true)) })
}

pub fn is_picture(name: &str) -> bool {
    profiles::ALL.iter().any(|controller| controller.sides().iter().any(|side| name.starts_with(&picture_start(controller, *side))))
}

pub fn set_picture(controller: &Controller, side: Side, file: &Path) -> io::Result<()> {
    let ending = file.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    let time = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let dir = home().join(PICTURES);
    let new = dir.join(format!("{}{time}.{ending}", picture_start(controller, side)));
    let part = dir.join(format!("part.{ending}"));
    fs::create_dir_all(&dir)?;
    fs::copy(file, &part)?;
    remove_picture(controller, side);
    fs::rename(part, new)
}

pub fn remove_picture(controller: &Controller, side: Side) {
    let start = picture_start(controller, side);
    for entry in fs::read_dir(home().join(PICTURES)).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().starts_with(&start) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn picture_start(controller: &Controller, side: Side) -> String {
    format!("{}-", key(controller, side).replace(':', "_"))
}

fn other(side: Side) -> Side {
    match side {
        Side::Left => Side::Right,
        Side::Right => Side::Left,
        Side::Single => Side::Single,
    }
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::controls::bindings::Card;
    use crate::logic::controls::{drawing, profiles};
    use serde_json::json;

    #[test]
    fn a_card_lands_where_it_is_dropped() {
        let controller = &profiles::ALL[2];
        let cards = || controller.keys(Side::Left).into_iter().map(|input| Card { input, uses: Vec::new() }).collect();
        let placed = drawing::place(cards(), controller, Side::Left, &Layout::default(), false);
        let names = |placed: &[Placed]| placed.iter().map(|card| card.card.input.path.to_string()).collect::<Vec<_>>();
        let old = names(&placed);
        assert_eq!(moved(&placed, 0, placed[0].y), old);
        let new = moved(&placed, 0, placed[2].y + 5.0);
        assert_eq!((&new[..3], &new[3..]), (&[old[1].clone(), old[2].clone(), old[0].clone()][..], &old[3..]));
        assert_eq!(moved(&placed, 3, -50.0)[0], old[3]);
        assert!((drop_line(&placed, 0, placed[2].y + 5.0) - (placed[2].y + placed[2].height + 3.5)).abs() < 0.1);

        let layout = Layout { order: new.clone(), compact: vec![old[0].clone()], ..Layout::default() };
        let again = drawing::place(cards(), controller, Side::Left, &layout, false);
        assert_eq!(names(&again), new);
        assert!(again[2].compact && again[2].height < again[1].height);
    }

    #[test]
    fn python_layouts_are_understood() {
        let data = json!({"oculus_touch:left": {"image": [3, 4], "order": ["/input/x", ["odd"]], "compact": [], "outer": {"/input/y": 12.5, "/input/a": null}}, "oculus_touch:right": {"image": null, "order": []}, "other": 1});
        let layouts = from_python(&data);
        assert_eq!((layouts.len(), layouts["oculus_touch:left"].order.as_slice()), (1, &["/input/x".to_string()][..]));
        assert_eq!(layouts["oculus_touch:left"].outer, [("/input/a".to_string(), 0.0), ("/input/y".to_string(), 12.5)].into());
    }

    #[test]
    fn reset_keeps_the_points() {
        let controller = &profiles::ALL[2];
        let points = BTreeMap::from([("/input/x".to_string(), (0.5, 0.5))]);
        let mut layouts = Layouts::from([(key(controller, Side::Left), Layout { order: vec!["/input/x".into()], points, shift: Some((1.0, 2.0)), ..Layout::default() })]);
        assert!(has_own(&layouts, controller));
        reset(&mut layouts, controller);
        assert!(!has_own(&layouts, controller) && layouts.len() == 1);
        assert_eq!((clamp_shift(0.2, 0.0), clamp_shift(900.0, 3.0)), (None, Some((6.0, 3.0))));
    }
}
