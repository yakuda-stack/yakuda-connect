use crate::logic::config::lists;
use crate::logic::design::color::Rgb;
use crate::logic::design::palette::Role;
use crate::logic::system::i18n;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

pub const DEFAULT: &str = "default";
const FILE: &str = "themes.json";

const PICTURES: &[Picture] = &[
    Picture { name: "bunker.jpg", big: include_bytes!("../../../assets/themes/bunker.jpg"), small: include_bytes!("../../../assets/themes/small/bunker.jpg") },
    Picture { name: "cockpit.jpg", big: include_bytes!("../../../assets/themes/cockpit.jpg"), small: include_bytes!("../../../assets/themes/small/cockpit.jpg") },
    Picture { name: "cyberpunk.jpg", big: include_bytes!("../../../assets/themes/cyberpunk.jpg"), small: include_bytes!("../../../assets/themes/small/cyberpunk.jpg") },
    Picture { name: "geisterwald.jpg", big: include_bytes!("../../../assets/themes/geisterwald.jpg"), small: include_bytes!("../../../assets/themes/small/geisterwald.jpg") },
    Picture { name: "nordland.jpg", big: include_bytes!("../../../assets/themes/nordland.jpg"), small: include_bytes!("../../../assets/themes/small/nordland.jpg") },
    Picture { name: "synthwave.jpg", big: include_bytes!("../../../assets/themes/synthwave.jpg"), small: include_bytes!("../../../assets/themes/small/synthwave.jpg") },
    Picture { name: "taktgefuehl.jpg", big: include_bytes!("../../../assets/themes/taktgefuehl.jpg"), small: include_bytes!("../../../assets/themes/small/taktgefuehl.jpg") },
    Picture { name: "testlabor.jpg", big: include_bytes!("../../../assets/themes/testlabor.jpg"), small: include_bytes!("../../../assets/themes/small/testlabor.jpg") },
];

struct Picture {
    name: &'static str,
    big: &'static [u8],
    small: &'static [u8],
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct File {
    themes: Vec<Theme>,
}

#[derive(Clone, Deserialize)]
#[serde(untagged)]
enum Name {
    Same(String),
    Languages(HashMap<String, String>),
}

impl Default for Name {
    fn default() -> Self {
        Name::Same(String::new())
    }
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub key: String,
    name: Name,
    pub image: String,
    window: String,
    sidebar: String,
    card: String,
    inner: String,
    border: String,
    text: String,
    secondary: String,
    accent: String,
    danger: String,
    pub title: String,
    pub nav: String,
    pub nav_text: String,
    pub decor: String,
    pub decor_color: String,
    pub capitals: bool,
    pub roundness: Option<f32>,
    pub opacity: Option<i32>,
}

impl Theme {
    pub fn name(&self) -> String {
        match &self.name {
            Name::Same(name) => name.clone(),
            Name::Languages(names) => names.get(i18n::current()).or_else(|| names.get("en")).cloned().unwrap_or_else(|| self.key.clone()),
        }
    }

    pub fn color(&self, role: Role) -> Rgb {
        let text = match role {
            Role::Window => &self.window,
            Role::Sidebar => &self.sidebar,
            Role::Card => &self.card,
            Role::Inner => &self.inner,
            Role::Border => &self.border,
            Role::Text => &self.text,
            Role::Secondary => &self.secondary,
            Role::Accent => &self.accent,
            Role::Danger => &self.danger,
        };
        Rgb::parse(text).unwrap_or_else(|| role.standard())
    }
}

pub fn all() -> &'static [Theme] {
    static THEMES: OnceLock<Vec<Theme>> = OnceLock::new();
    THEMES.get_or_init(|| {
        let mut themes = lists::bundled::<File>(FILE, include_str!("../../../assets/config/themes.json")).themes;
        if let Some(own) = lists::own::<File>(FILE) {
            lists::merge(&mut themes, own.themes, |theme| &theme.key);
        }
        themes
    })
}

pub fn find(key: &str) -> Theme {
    all().iter().find(|theme| theme.key == key).or_else(|| all().first()).cloned().unwrap_or_default()
}

pub fn picture(name: &str, small: bool) -> Option<&'static [u8]> {
    PICTURES.iter().find(|picture| picture.name == name).map(|picture| if small { picture.small } else { picture.big })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_is_complete() {
        let themes = lists::bundled::<File>(FILE, include_str!("../../../assets/config/themes.json")).themes;
        assert_eq!(themes[0].key, DEFAULT);
        for theme in &themes {
            assert!(!theme.name().is_empty(), "{}", theme.key);
            for text in [&theme.window, &theme.sidebar, &theme.card, &theme.inner, &theme.border, &theme.text, &theme.secondary, &theme.accent, &theme.danger] {
                assert!(Rgb::parse(text).is_some(), "{}: {text}", theme.key);
            }
            for text in [&theme.title, &theme.nav, &theme.nav_text, &theme.decor_color] {
                assert!(text.is_empty() || Rgb::parse(text).is_some(), "{}: {text}", theme.key);
            }
            assert!(theme.image.is_empty() || picture(&theme.image, true).is_some(), "{}", theme.image);
        }
    }
}
