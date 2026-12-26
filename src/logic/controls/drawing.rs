use crate::logic::controls::bindings::Card;
use crate::logic::controls::layout::Layout;
use crate::logic::controls::profiles::{Controller, Input, Side};
use serde_json::Value;
use std::sync::OnceLock;

const POINTS: &str = include_str!("../../../assets/controls/points.json");
const COMPACT: f32 = 32.0;
const HEAD: f32 = 34.0;
const LINE: f32 = 17.0;
const GAP: f32 = 7.0;
const LINE_START: f32 = 16.0;

pub struct Placed {
    pub card: Card,
    pub y: f32,
    pub height: f32,
    pub point: (f32, f32),
    pub compact: bool,
    pub outer: bool,
    pub lane: f32,
}

pub fn place(mut cards: Vec<Card>, controller: &Controller, side: Side, layout: &Layout, wide: bool) -> Vec<Placed> {
    let spot = |card: &Card| layout.points.get(card.input.path).copied().unwrap_or_else(|| point(controller, side, card.input));
    let place = |card: &Card| layout.order.iter().position(|path| path == card.input.path).unwrap_or(layout.order.len());
    cards.sort_by(|a, b| place(a).cmp(&place(b)).then(spot(a).1.total_cmp(&spot(b).1)));
    let mut y = 0.0;
    let mut placed: Vec<Placed> = cards
    .into_iter()
    .map(|card| {
        let compact = layout.compact.iter().any(|path| path == card.input.path);
        let height = if compact { COMPACT } else { HEAD + LINE * lines(&card) as f32 };
        let outer = layout.outer.get(card.input.path).filter(|_| wide).copied();
        let placed = Placed { y: outer.unwrap_or(y), height, point: spot(&card), compact, outer: outer.is_some(), lane: 0.0, card };
        if outer.is_none() {
            y += height + GAP;
        }
        placed
    })
    .collect();
    place_outer(&mut placed);
    placed
}

fn place_outer(cards: &mut [Placed]) {
    let mut lanes: Vec<f32> = cards.iter().filter(|card| !card.outer).map(|card| card.y - GAP / 2.0).collect();
    let bottom = height(cards);
    lanes.push(bottom + GAP / 2.0);
    let mut outer: Vec<usize> = (0..cards.len()).filter(|index| cards[*index].outer).collect();
    outer.sort_by(|a, b| cards[*a].y.total_cmp(&cards[*b].y));
    for card in cards.iter_mut() {
        card.lane = card.y + LINE_START;
    }
    let mut free = 0.0_f32;
    for index in outer {
        let card = &mut cards[index];
        card.y = card.y.max(free);
        free = card.y + card.height + GAP;
        let start = card.y + LINE_START;
        let nearest = (0..lanes.len()).min_by(|a, b| (lanes[*a] - start).abs().total_cmp(&(lanes[*b] - start).abs()));
        card.lane = match nearest {
            Some(place) if start < bottom => lanes.remove(place),
            _ => start,
        };
    }
}

pub fn height(cards: &[Placed]) -> f32 {
    cards.iter().rfind(|card| !card.outer).map_or(0.0, |last| last.y + last.height)
}

pub fn full_height(cards: &[Placed]) -> f32 {
    cards.iter().map(|card| card.y + card.height).fold(0.0, f32::max)
}

fn lines(card: &Card) -> usize {
    card.uses.iter().map(|entry| entry.rows.len() + 1).sum::<usize>().max(1)
}

fn point(controller: &Controller, side: Side, input: &Input) -> (f32, f32) {
    from_picture(controller, side, input).unwrap_or_else(|| from_profile(controller, side, input))
}

fn from_picture(controller: &Controller, side: Side, input: &Input) -> Option<(f32, f32)> {
    static DATA: OnceLock<Value> = OnceLock::new();
    let data = DATA.get_or_init(|| serde_json::from_str(POINTS).unwrap_or_default());
    let name = match side {
        Side::Left => format!("{}_left", controller.id),
        Side::Right => format!("{}_right", controller.id),
        Side::Single => controller.id.to_string(),
    };
    let entry = data.get(&name)?;
    let pair = |value: &Value| Some((value[0].as_f64()? as f32, value[1].as_f64()? as f32));
    let (width, height) = pair(&entry["size"])?;
    let (x, y) = pair(&entry["points"][input.path])?;
    Some((x / width, y / height))
}

fn from_profile(controller: &Controller, side: Side, input: &Input) -> (f32, f32) {
    let (left, top, width, height) = controller.area;
    let x = (input.point.0 - left) / width;
    let y = (input.point.1 - top) / height;
    (if side == Side::Right { 1.0 - x } else { x }, y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::controls::profiles;

    #[test]
    fn every_key_sits_on_the_picture() {
        for controller in &profiles::ALL {
            for &side in controller.sides() {
                let cards: Vec<Card> = controller.keys(side).into_iter().map(|input| Card { input, uses: Vec::new() }).collect();
                let placed = place(cards, controller, side, &Layout::default(), false);
                assert!(placed.iter().all(|card| (-0.05..=1.05).contains(&card.point.0) && (-0.05..=1.05).contains(&card.point.1)), "{}", controller.id);
                assert!(placed.windows(2).all(|pair| pair[0].y + pair[0].height < pair[1].y && pair[0].point.1 <= pair[1].point.1));
            }
        }
    }
    #[test]
    fn outer_cards_stay_apart() {
        let controller = &profiles::ALL[2];
        let cards = || controller.keys(Side::Left).into_iter().map(|input| Card { input, uses: Vec::new() }).collect::<Vec<_>>();
        let paths: Vec<String> = cards().iter().map(|card| card.input.path.to_string()).collect();
        let outer = [(paths[0].clone(), 20.0), (paths[1].clone(), 30.0), (paths[2].clone(), 900.0)].into();
        let layout = Layout { outer, ..Layout::default() };
        let placed = place(cards(), controller, Side::Left, &layout, true);
        let find = |path: &str| placed.iter().find(|card| card.card.input.path == path).unwrap_or(&placed[0]);
        let (first, second, third) = (find(&paths[0]), find(&paths[1]), find(&paths[2]));
        assert_eq!((first.y, second.y, third.y), (20.0, 20.0 + first.height + GAP, 900.0));
        assert!((first.lane - second.lane).abs() > 1.0 && (third.lane - 916.0).abs() < 0.1);
        let inside = |lane: f32| placed.iter().any(|card| !card.outer && lane > card.y && lane < card.y + card.height);
        assert!(!inside(first.lane) && !inside(second.lane));
        assert!(height(&placed) < 900.0 && full_height(&placed) > 900.0);
        assert!(place(cards(), controller, Side::Left, &layout, false).iter().all(|card| !card.outer));
    }
}
