use crate::logic::config::settings;
use crate::logic::design::color::Rgb;
use crate::logic::design::palette::Role;
use crate::logic::design::themes::{self, Theme};
use std::path::Path;

const THEME_KEY: &str = "design_theme";
const BACKGROUND_KEY: &str = "design_background";
const OPACITY_KEY: &str = "design_card_opacity";
const NO_IMAGE: &str = "none";
const OWN_IMAGE_OPACITY: i32 = 85;
pub const MIN_OPACITY: i32 = 20;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Background {
    Theme,
    Own,
    Nothing,
}

pub fn theme() -> Theme {
    themes::find(&settings::get(THEME_KEY).unwrap_or_default())
}

pub fn set_theme(key: &str) {
    settings::set(THEME_KEY, key);
    settings::set(OPACITY_KEY, "");
    reset_colors();
    if background() == Background::Nothing || !themes::find(key).image.is_empty() {
        settings::set(BACKGROUND_KEY, "");
    }
}

pub fn color(role: Role) -> Rgb {
    own_color(role).unwrap_or_else(|| theme().color(role))
}

pub fn colors() -> Vec<(Role, Rgb)> {
    let theme = theme();
    Role::ALL.iter().map(|role| (*role, own_color(*role).unwrap_or_else(|| theme.color(*role)))).collect()
}

pub fn set_color(role: Role, color: Rgb) {
    settings::set(&color_key(role), &color.hex());
}

pub fn reset_colors() {
    for role in Role::ALL {
        if own_color(role).is_some() {
            settings::set(&color_key(role), "");
        }
    }
}

pub fn is_untouched() -> bool {
    settings::get(THEME_KEY).unwrap_or_default().is_empty() && !has_own_colors() && background() == Background::Theme
}

pub fn has_own_colors() -> bool {
    Role::ALL.iter().any(|role| own_color(*role).is_some())
}

pub fn background() -> Background {
    match settings::get(BACKGROUND_KEY).unwrap_or_default().as_str() {
        "" => Background::Theme,
        NO_IMAGE => Background::Nothing,
        path if Path::new(path).is_file() => Background::Own,
        _ => Background::Theme,
    }
}

pub fn background_file() -> String {
    if background() == Background::Own { settings::get(BACKGROUND_KEY).unwrap_or_default() } else { String::new() }
}

pub fn set_background(path: &str) {
    settings::set(BACKGROUND_KEY, path);
}

pub fn remove_background() {
    settings::set(BACKGROUND_KEY, NO_IMAGE);
}

pub fn has_picture() -> bool {
    match background() {
        Background::Theme => !theme().image.is_empty(),
        Background::Own => true,
        Background::Nothing => false,
    }
}

pub fn opacity() -> i32 {
    let saved = settings::get(OPACITY_KEY).and_then(|text| text.parse::<i32>().ok());
    saved.unwrap_or_else(|| if has_picture() { theme().opacity.unwrap_or(OWN_IMAGE_OPACITY) } else { 100 }).clamp(MIN_OPACITY, 100)
}

pub fn set_opacity(percent: i32) {
    settings::set(OPACITY_KEY, &percent.clamp(MIN_OPACITY, 100).to_string());
}

fn own_color(role: Role) -> Option<Rgb> {
    Rgb::parse(&settings::get(&color_key(role))?)
}

fn color_key(role: Role) -> String {
    format!("design_color_{}", role.key())
}
