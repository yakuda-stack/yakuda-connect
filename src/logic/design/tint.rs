use crate::logic::design::color::Rgb;
use crate::logic::design::palette::Role;

const BLACK: f32 = 0.0;
const BODY: f32 = 40.0;
const KEY: f32 = 50.0;
const LINE: f32 = 94.0;
const WHITE: f32 = 235.0;

const KEY_ACCENT: f32 = 0.10;
const LINE_ACCENT: f32 = 0.66;
const WHITE_TEXT: f32 = 0.55;

pub type Ramp = [Rgb; 256];

pub fn ramp(color: impl Fn(Role) -> Rgb) -> Ramp {
    let (inner, accent) = (color(Role::Inner), color(Role::Accent));
    let stops = [
        (BLACK, color(Role::Window)),
        (BODY, inner),
        (KEY, color(Role::Border).mix(accent, KEY_ACCENT)),
        (LINE, inner.mix(accent, LINE_ACCENT)),
        (WHITE, accent.mix(color(Role::Text), WHITE_TEXT)),
    ];
    std::array::from_fn(|brightness| shade(&stops, brightness as f32))
}

pub fn brightness(red: u8, green: u8, blue: u8) -> usize {
    (299 * usize::from(red) + 587 * usize::from(green) + 114 * usize::from(blue)) / 1000
}

fn shade(stops: &[(f32, Rgb); 5], brightness: f32) -> Rgb {
    stops
    .windows(2)
    .find(|pair| brightness <= pair[1].0)
    .map_or(stops[4].1, |pair| pair[0].1.mix(pair[1].1, (brightness - pair[0].0) / (pair[1].0 - pair[0].0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::design::themes;

    #[test]
    fn body_lines_and_edges_take_the_design_colors() {
        let theme = themes::find("embers");
        let ramp = ramp(|role| theme.color(role));
        assert_eq!(ramp[0], theme.color(Role::Window));
        assert_eq!(ramp[40], theme.color(Role::Inner));
        assert_eq!(ramp[94], theme.color(Role::Inner).mix(theme.color(Role::Accent), LINE_ACCENT));
        assert_eq!(ramp[255], ramp[235]);
    }

    #[test]
    fn one_changed_color_changes_the_picture() {
        let theme = themes::find(themes::DEFAULT);
        let own = |changed: Role| ramp(|role| if role == changed { Rgb(255, 0, 0) } else { theme.color(role) });
        let before = ramp(|role| theme.color(role));
        for role in [Role::Accent, Role::Window, Role::Inner, Role::Border, Role::Text] {
            assert!(own(role) != before, "{role:?}");
        }
    }

    #[test]
    fn brightness_stays_inside_the_ramp() {
        assert_eq!(brightness(0, 0, 0), 0);
        assert_eq!(brightness(255, 255, 255), 255);
    }
}
