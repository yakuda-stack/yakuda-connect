use crate::logic::design::color::Rgb;
use crate::logic::design::themes::{self, Theme};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    Accent,
    Window,
    Sidebar,
    Card,
    Inner,
    Border,
    Text,
    Secondary,
    Danger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Token {
    Window,
    Page,
    Well,
    Row,
    Sidebar,
    Nav,
    NavText,
    Card,
    Popup,
    Hover,
    HoverStrong,
    Selected,
    Inner,
    InnerHover,
    BorderSoft,
    Border,
    BorderStrong,
    Title,
    TextStrong,
    TextBright,
    Text,
    TextDim,
    Secondary,
    Faint,
    Disabled,
    Accent,
    AccentHover,
    AccentMid,
    AccentStrong,
    AccentBright,
    AccentWash,
    AccentTint,
    OnAccent,
    Bound,
    Danger,
    DangerHover,
    DangerSoft,
    DangerTint,
    DecorColor,
}

const TOKENS: &[(Token, Role, Rgb)] = &[
    (Token::Window, Role::Window, Rgb(0x14, 0x17, 0x1f)),
    (Token::Page, Role::Window, Rgb(0x14, 0x17, 0x1f)),
    (Token::Well, Role::Window, Rgb(0x18, 0x1c, 0x27)),
    (Token::Row, Role::Window, Rgb(0x1a, 0x1f, 0x2b)),
    (Token::Sidebar, Role::Sidebar, Rgb(0x1e, 0x23, 0x30)),
    (Token::Nav, Role::Sidebar, Rgb(0x2d, 0x35, 0x48)),
    (Token::NavText, Role::Text, Rgb(0xff, 0xff, 0xff)),
    (Token::Card, Role::Card, Rgb(0x1e, 0x23, 0x30)),
    (Token::Popup, Role::Card, Rgb(0x1e, 0x23, 0x30)),
    (Token::Hover, Role::Card, Rgb(0x25, 0x2b, 0x3a)),
    (Token::HoverStrong, Role::Card, Rgb(0x2a, 0x31, 0x42)),
    (Token::Selected, Role::Card, Rgb(0x2d, 0x35, 0x48)),
    (Token::Inner, Role::Inner, Rgb(0x2e, 0x34, 0x40)),
    (Token::InnerHover, Role::Inner, Rgb(0x3b, 0x42, 0x52)),
    (Token::BorderSoft, Role::Border, Rgb(0x2e, 0x34, 0x40)),
    (Token::Border, Role::Border, Rgb(0x3b, 0x42, 0x52)),
    (Token::BorderStrong, Role::Border, Rgb(0x4c, 0x56, 0x6a)),
    (Token::Title, Role::Text, Rgb(0xff, 0xff, 0xff)),
    (Token::TextStrong, Role::Text, Rgb(0xff, 0xff, 0xff)),
    (Token::TextBright, Role::Text, Rgb(0xec, 0xef, 0xf4)),
    (Token::Text, Role::Text, Rgb(0xd8, 0xde, 0xe9)),
    (Token::TextDim, Role::Secondary, Rgb(0xa6, 0xb2, 0xc0)),
    (Token::Secondary, Role::Secondary, Rgb(0x7b, 0x88, 0xa1)),
    (Token::Faint, Role::Secondary, Rgb(0x61, 0x6e, 0x88)),
    (Token::Disabled, Role::Secondary, Rgb(0x4a, 0x52, 0x65)),
    (Token::Accent, Role::Accent, Rgb(0x88, 0xc0, 0xd0)),
    (Token::AccentHover, Role::Accent, Rgb(0xb5, 0xdb, 0xe6)),
    (Token::AccentMid, Role::Accent, Rgb(0x81, 0xa1, 0xc1)),
    (Token::AccentStrong, Role::Accent, Rgb(0x5e, 0x81, 0xac)),
    (Token::AccentBright, Role::Accent, Rgb(0x60, 0xcd, 0xff)),
    (Token::Danger, Role::Danger, Rgb(0xbf, 0x61, 0x6a)),
    (Token::DangerHover, Role::Danger, Rgb(0xd0, 0x75, 0x7e)),
    (Token::DangerSoft, Role::Danger, Rgb(0xe5, 0xa3, 0xaa)),
];

const DARK: Rgb = Rgb(0x1e, 0x23, 0x30);
const WASH: Rgb = Rgb(0x3b, 0x4a, 0x6b);
const TINT: Rgb = Rgb(0x2e, 0x3a, 0x4a);
const BOUND: Rgb = Rgb(0xa3, 0xbe, 0x8c);
const DANGER_TINT: Rgb = Rgb(0x3a, 0x2a, 0x33);

impl Role {
    pub const ALL: [Role; 9] = [Role::Accent, Role::Window, Role::Sidebar, Role::Card, Role::Inner, Role::Border, Role::Text, Role::Secondary, Role::Danger];

    pub fn key(self) -> &'static str {
        match self {
            Role::Accent => "accent",
            Role::Window => "window",
            Role::Sidebar => "sidebar",
            Role::Card => "cards",
            Role::Inner => "inner",
            Role::Border => "borders",
            Role::Text => "text",
            Role::Secondary => "secondary",
            Role::Danger => "danger",
        }
    }

    pub fn standard(self) -> Rgb {
        let token = match self {
            Role::Accent => Token::Accent,
            Role::Window => Token::Window,
            Role::Sidebar => Token::Sidebar,
            Role::Card => Token::Card,
            Role::Inner => Token::Inner,
            Role::Border => Token::Border,
            Role::Text => Token::Text,
            Role::Secondary => Token::Secondary,
            Role::Danger => Token::Danger,
        };
        TOKENS.iter().find(|(known, ..)| *known == token).map_or(DARK, |(.., color)| *color)
    }
}

pub fn build(theme: &Theme, role_color: impl Fn(Role) -> Rgb) -> Vec<(Token, Rgb)> {
    let mut colors: Vec<(Token, Rgb)> = TOKENS
    .iter()
    .map(|(token, role, standard)| {
        let color = role_color(*role);
        let shifted = if color == role.standard() { *standard } else { color.shift(standard.lightness() - role.standard().lightness()) };
        (*token, shifted)
    })
    .collect();

    let accent = role_color(Role::Accent);
    let danger = role_color(Role::Danger);
    let card = role_color(Role::Card);
    let plain = |role: Role| role_color(role) == role.standard();
    let same = plain(Role::Accent) && plain(Role::Card);
    colors.push((Token::AccentWash, if same { WASH } else { card.mix(accent, 0.28) }));
    colors.push((Token::AccentTint, if same { TINT } else { card.mix(accent, 0.15) }));
    colors.push((Token::DangerTint, if plain(Role::Danger) && plain(Role::Card) { DANGER_TINT } else { card.mix(danger, 0.17) }));
    colors.push((Token::OnAccent, if plain(Role::Card) || !accent.is_light() { DARK } else { role_color(Role::Window) }));
    colors.push((Token::Bound, if same && plain(Role::Text) { BOUND } else { role_color(Role::Text).mix(accent, 0.4) }));
    colors.push((Token::DecorColor, Rgb::parse(&theme.decor_color).unwrap_or(accent)));

    for (token, text) in [(Token::Title, &theme.title), (Token::Nav, &theme.nav), (Token::NavText, &theme.nav_text)] {
        if let (Some(color), Some(slot)) = (Rgb::parse(text), colors.iter_mut().find(|(known, _)| *known == token)) {
            slot.1 = color;
        }
    }
    colors
}

pub fn is_standard(theme: &Theme, role_color: impl Fn(Role) -> Rgb) -> bool {
    theme.key == themes::DEFAULT && Role::ALL.iter().all(|role| role_color(*role) == role.standard())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_theme_changes_nothing() {
        let theme = themes::find(themes::DEFAULT);
        let colors = build(&theme, |role| theme.color(role));
        for (token, _, standard) in TOKENS {
            assert_eq!(colors.iter().find(|(known, _)| known == token).map(|(_, color)| *color), Some(*standard), "{token:?}");
        }
        assert!(is_standard(&theme, |role| theme.color(role)));
    }

    #[test]
    fn slint_file_and_rust_know_the_same_colors() {
        let text = include_str!("../../../ui/theme.slint");
        let count = text.lines().filter(|line| line.contains("property <color>")).count();
        let theme = themes::find(themes::DEFAULT);
        let colors = build(&theme, |role| theme.color(role));
        assert_eq!(count, colors.len());
        for (_, color) in colors {
            assert!(text.contains(&color.hex()), "{}", color.hex());
        }
    }

    #[test]
    fn shades_stay_in_order() {
        for theme in themes::all() {
            let colors = build(theme, |role| theme.color(role));
            let light = |wanted: Token| colors.iter().find(|(token, _)| *token == wanted).map_or(0.0, |(_, color)| color.lightness());
            assert!(light(Token::Card) < light(Token::Hover), "{}", theme.key);
            assert!(light(Token::Secondary) < light(Token::Text), "{}", theme.key);
            assert!(light(Token::Faint) < light(Token::Secondary), "{}", theme.key);
        }
    }
}
