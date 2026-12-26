use crate::logic::controls::openxr::rules;
use crate::logic::controls::openxr::state::{Mapping, valid_action, valid_app};
use crate::logic::controls::xrbinder::{layer, sources};
use std::io;

const SHORT_NAME: usize = 12;
const DEADZONE_RANGE: (f64, f64) = (0.05, 0.5);

pub fn render(mappings: &[Mapping], app: &str) -> String {
    let mut keys = String::new();
    let mut maps = String::new();
    let mut names: Vec<&str> = Vec::new();
    let usable = |mapping: &&Mapping| sources::exists(&mapping.source) && valid_action(&mapping.action);
    let list: Vec<(String, &Mapping)> = mappings.iter().filter(usable).enumerate().map(|(index, mapping)| (format!("yc_{}", index + 1), mapping)).collect();
    for (section, mapping) in &list {
        let dot = |name: &str, hand: &str| if hand.is_empty() { name.to_string() } else { format!("{name}.{hand}") };
        keys.push_str(&format!("{} = {section}\n", dot(&mapping.action, &mapping.hand)));
        maps.push_str(&format!("[actionmap.{section}]\nmap = {}\n{}", dot(&mapping.source, &mapping.source_hand), axes(mapping)));
        if !names.contains(&mapping.action.as_str()) {
            names.push(&mapping.action);
        }
    }
    for name in names {
        let own: Vec<&(String, &Mapping)> = list.iter().filter(|(_, mapping)| mapping.action == name).collect();
        if own.iter().all(|(_, mapping)| !mapping.hand.is_empty())
            && let Some((section, _)) = own.iter().find(|(_, mapping)| !mapping.source.starts_with("yc_off_")).or(own.first())
        {
            keys.push_str(&format!("{name}.any = {section}\n"));
        }
    }
    let game = if app.is_empty() { String::new() } else { format!("# Spiel / game: {app}\n") };
    format!(
        "{}\n{game}serverPort = {}\nipcMode = bus\nstartupProfile = yakuda\n[bindings.yakuda]\n__yakuda_placeholder = yc_placeholder\n{keys}[actionmap.yc_placeholder]\nmap = yc_off_bool\n{maps}{}",
        layer::MANAGED,
        layer::PORT,
        sources::config()
    )
}

pub fn save(app: &str, mappings: &[Mapping]) -> io::Result<()> {
    if !valid_app(app) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, app.to_string()));
    }
    let text = render(mappings, app);
    let short: String = app.chars().take(SHORT_NAME).collect();
    layer::write_config(&format!("app_{app}.ini"), &text)?;
    if short != app && valid_app(&short) { layer::write_config(&format!("app_{short}.ini"), &text) } else { Ok(()) }
}

fn axes(mapping: &Mapping) -> String {
    let hand = &mapping.source_hand;
    if hand.is_empty() {
        return String::new();
    }
    let (x, y) = (format!("thumbstick_x.{hand}"), format!("thumbstick_y.{hand}"));
    let length = format!("sqrt({x} * {x} + {y} * {y})");
    if mapping.tilt && mapping.source == rules::TILT_SOURCE {
        return format!("axis1 = step(0.5, {}.{hand} + step({}, {length}))\n", mapping.source, rules::clamp_tilt(mapping.tilt_threshold));
    }
    match mapping.deadzone {
        Some(value) if value.is_finite() => {
            let gate = format!("step({}, {length})", value.clamp(DEADZONE_RANGE.0, DEADZONE_RANGE.1));
            match mapping.source.as_str() {
                "thumbstick" => format!("axis1 = {x} * {gate}\naxis2 = {y} * {gate}\n"),
                "thumbstick_x" => format!("axis1 = {x} * {gate}\n"),
                "thumbstick_y" => format!("axis1 = {y} * {gate}\n"),
                _ => String::new(),
            }
        }
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_what_xrbinder_needs() {
        let mapping = |action: &str, hand: &str, source: &str, source_hand: &str| Mapping { action: action.into(), hand: hand.into(), source: source.into(), source_hand: source_hand.into(), ..Mapping::default() };
        let tilt = Mapping { tilt: true, tilt_threshold: Some(0.7), ..mapping("turn", "left", "thumbstick_click", "left") };
        let list = [mapping("jump", "left", "yc_off_bool", ""), mapping("jump", "right", "b_click", "right"), tilt, mapping("menu", "", "y_click", "left"), mapping("x", "", "nonsense", "left"), mapping("bad.name", "", "a_click", "left"), Mapping { deadzone: Some(0.1), ..mapping("side", "", "thumbstick_x", "right") }];
        let text = render(&list, "Game");
        let first = text.find('[').unwrap_or_default();
        assert!(["serverPort", "ipcMode", "startupProfile"].iter().all(|key| text.find(key).is_some_and(|place| place < first)));
        assert!(text.contains("__yakuda_placeholder = yc_placeholder\njump.left = yc_1\njump.right = yc_2\nturn.left = yc_3\nmenu = yc_4\nside = yc_5\njump.any = yc_2\nturn.any = yc_3\n[actionmap."));
        assert!(text.contains("[actionmap.yc_1]\nmap = yc_off_bool\n[actionmap.yc_2]\nmap = b_click.right\n"));
        assert!(text.contains("axis1 = step(0.5, thumbstick_click.left + step(0.7, sqrt(thumbstick_x.left * thumbstick_x.left + thumbstick_y.left * thumbstick_y.left)))\n"));
        assert!(text.contains("axis1 = thumbstick_x.right * step(0.1, sqrt(thumbstick_x.right"));
        assert!(!text.contains("nonsense") && !text.contains("bad.name"));
    }
}
