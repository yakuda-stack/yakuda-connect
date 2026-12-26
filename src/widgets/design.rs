use crate::logic::design::color::Rgb;
use crate::logic::design::palette::{self, Role, Token};
use crate::logic::design::state::{self, Background};
use crate::logic::design::themes::{self, Theme as Look};
use crate::logic::system::i18n;
use crate::tabs::controls_layout;
use crate::widgets::slint_extras;
use crate::{ColorField, DesignLogic, MainWindow, Theme, ThemeTile};
use slint::{Color, ComponentHandle, Image, ModelRc, VecModel};
use std::path::PathBuf;
use std::time::Duration;

const PICTURE_TYPES: [&str; 6] = ["png", "jpg", "jpeg", "webp", "bmp", "svg"];
const PAGE_VEIL: f32 = 0.42;
const OWN_PAGE_VEIL: f32 = 0.65;
const SIDEBAR_VEIL: f32 = 0.9;
const ACCENT_CHECKS: [u64; 3] = [500, 2000, 6000];

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<DesignLogic>();

    let weak = ui.as_weak();
    logic.on_pick_theme(move |key| {
        let Some(ui) = weak.upgrade() else { return; };
        state::set_theme(&key);
        apply(&ui);
    });

    let weak = ui.as_weak();
    logic.on_reset_colors(move || {
        let Some(ui) = weak.upgrade() else { return; };
        state::reset_colors();
        apply(&ui);
    });

    let weak = ui.as_weak();
    logic.on_edit(move |key| {
        let Some(ui) = weak.upgrade() else { return; };
        if let Some(role) = role(&key) {
            start_edit(&ui, role);
        }
    });

    let weak = ui.as_weak();
    logic.on_edit_moved(move || {
        let Some(ui) = weak.upgrade() else { return; };
        let logic = ui.global::<DesignLogic>();
        let color = Rgb::from_hsv(logic.get_hue(), logic.get_saturation(), logic.get_value());
        logic.set_edit_color(slint_color(color, 1.0));
        logic.set_edit_hex(color.hex().into());
    });

    let weak = ui.as_weak();
    logic.on_edit_typed(move |text| {
        let Some(ui) = weak.upgrade() else { return; };
        if let Some(color) = Rgb::parse(&text) {
            show_edit(&ui, color);
        }
    });

    let weak = ui.as_weak();
    logic.on_edit_done(move |save| {
        let Some(ui) = weak.upgrade() else { return; };
        finish_edit(&ui, save);
    });

    let weak = ui.as_weak();
    logic.on_pick_picture(move || {
        let weak = weak.clone();
        std::thread::spawn(move || {
            let Some(file) = rfd::FileDialog::new().add_filter(i18n::tr("design_pictures"), &PICTURE_TYPES).pick_file() else { return; };
            let _ = weak.upgrade_in_event_loop(move |ui| {
                state::set_background(&file.display().to_string());
                apply(&ui);
            });
        });
    });

    let weak = ui.as_weak();
    logic.on_use_theme_picture(move || {
        let Some(ui) = weak.upgrade() else { return; };
        state::set_background("");
        apply(&ui);
    });

    let weak = ui.as_weak();
    logic.on_no_picture(move || {
        let Some(ui) = weak.upgrade() else { return; };
        state::remove_background();
        apply(&ui);
    });

    let weak = ui.as_weak();
    logic.on_opacity_changed(move |percent| {
        let Some(ui) = weak.upgrade() else { return; };
        state::set_opacity(percent);
        apply(&ui);
    });

    show_themes(ui);
    apply(ui);
    for wait in ACCENT_CHECKS {
        let weak = ui.as_weak();
        slint::Timer::single_shot(Duration::from_millis(wait), move || {
            if let Some(ui) = weak.upgrade() {
                slint_extras::keep_accent(&ui);
            }
        });
    }
}

pub fn refresh(ui: &MainWindow) {
    apply(ui);
}

pub fn retranslate(ui: &MainWindow) {
    show_themes(ui);
    show(ui);
}

fn apply(ui: &MainWindow) {
    let look = state::theme();
    let roles = state::colors();
    let color = |role: Role| roles.iter().find(|(known, _)| *known == role).map_or_else(|| role.standard(), |(_, color)| *color);
    let picture = picture(&look);
    let has_picture = picture.is_some();
    let veil = if state::background() == Background::Own { OWN_PAGE_VEIL } else { PAGE_VEIL };
    let share = state::opacity() as f32 / 100.0;

    let theme = ui.global::<Theme>();
    theme.set_background(picture.unwrap_or_default());
    theme.set_has_background(has_picture);
    theme.set_roundness(look.roundness.unwrap_or(1.0));
    theme.set_capitals(look.capitals);
    theme.set_decor(match look.decor.as_str() {
        "neon" => 1,
        "hud" => 2,
        _ => 0,
    });
    for (token, rgb) in palette::build(&look, color) {
        let alpha = match token {
            Token::Page if has_picture => veil,
            Token::Sidebar if has_picture => share * SIDEBAR_VEIL,
            Token::Card | Token::Inner => share,
            _ => 1.0,
        };
        set_token(&theme, token, slint_color(rgb, alpha));
    }
    let standard = palette::is_standard(&look, color);
    slint_extras::set_accent(ui, (!standard).then(|| slint_color(color(Role::Accent), 1.0)));
    controls_layout::recolor(ui);
    show(ui);
}

fn show(ui: &MainWindow) {
    let logic = ui.global::<DesignLogic>();
    let look = state::theme();
    logic.set_current(look.key.as_str().into());
    let fields: Vec<ColorField> = state::colors()
    .into_iter()
    .map(|(role, color)| ColorField { key: role.key().into(), value: slint_color(color, 1.0), light: color.is_light() })
    .collect();
    logic.set_colors(ModelRc::new(VecModel::from(fields)));
    logic.set_own_colors(state::has_own_colors());
    logic.set_opacity(state::opacity());
    logic.set_theme_picture(!look.image.is_empty());
    let mode = state::background();
    logic.set_background_mode(match mode {
        Background::Theme => 0,
        Background::Own => 1,
        Background::Nothing => 2,
    });
    let text = match mode {
        Background::Own => state::background_file(),
        Background::Theme if !look.image.is_empty() => i18n::tr("design_bg_from_theme"),
        _ => i18n::tr("design_bg_none_set"),
    };
    logic.set_background_text(text.into());
}

fn show_themes(ui: &MainWindow) {
    let (worlds, classic): (Vec<ThemeTile>, Vec<ThemeTile>) = themes::all().iter().map(tile).partition(|tile| tile.has_picture);
    let logic = ui.global::<DesignLogic>();
    logic.set_classic(ModelRc::new(VecModel::from(classic)));
    logic.set_worlds(ModelRc::new(VecModel::from(worlds)));
}

fn tile(look: &Look) -> ThemeTile {
    let picture = themes::picture(&look.image, true).map(<[u8]>::to_vec).or_else(|| own_picture(look).and_then(|path| std::fs::read(path).ok())).and_then(|bytes| Image::load_from_data(&bytes, None).ok());
    ThemeTile {
        key: look.key.as_str().into(),
        name: look.name().into(),
        window: slint_color(look.color(Role::Window), 1.0),
        card: slint_color(look.color(Role::Card), 1.0),
        accent: slint_color(look.color(Role::Accent), 1.0),
        text: slint_color(look.color(Role::Text), 1.0),
        has_picture: picture.is_some(),
        picture: picture.unwrap_or_default(),
    }
}

fn picture(look: &Look) -> Option<Image> {
    match state::background() {
        Background::Nothing => None,
        Background::Own => Image::load_from_path(&PathBuf::from(state::background_file())).ok(),
        Background::Theme => match themes::picture(&look.image, false) {
            Some(bytes) => Image::load_from_data(bytes, None).ok(),
            None => own_picture(look).and_then(|path| Image::load_from_path(&path).ok()),
        },
    }
}

fn own_picture(look: &Look) -> Option<PathBuf> {
    let path = PathBuf::from(&look.image);
    (path.is_absolute() && path.is_file()).then_some(path)
}

fn role(key: &str) -> Option<Role> {
    Role::ALL.into_iter().find(|role| role.key() == key)
}

fn start_edit(ui: &MainWindow, role: Role) {
    let logic = ui.global::<DesignLogic>();
    let color = state::color(role);
    logic.set_edit_old(slint_color(color, 1.0));
    logic.set_edit_hex(color.hex().into());
    show_edit(ui, color);
    logic.set_edit_key(role.key().into());
}

fn show_edit(ui: &MainWindow, color: Rgb) {
    let logic = ui.global::<DesignLogic>();
    let (hue, saturation, value) = color.hsv();
    logic.set_hue(hue);
    logic.set_saturation(saturation);
    logic.set_value(value);
    logic.set_edit_color(slint_color(color, 1.0));
}

fn finish_edit(ui: &MainWindow, save: bool) {
    let logic = ui.global::<DesignLogic>();
    let color = logic.get_edit_color();
    if let (true, Some(role)) = (save, role(&logic.get_edit_key())) {
        state::set_color(role, Rgb(color.red(), color.green(), color.blue()));
        apply(ui);
    }
    logic.set_edit_key("".into());
}

fn slint_color(color: Rgb, alpha: f32) -> Color {
    Color::from_argb_u8((alpha.clamp(0.0, 1.0) * 255.0).round() as u8, color.0, color.1, color.2)
}

fn set_token(theme: &Theme, token: Token, color: Color) {
    match token {
        Token::Window => theme.set_window(color),
        Token::Page => theme.set_page(color),
        Token::Well => theme.set_well(color),
        Token::Row => theme.set_row(color),
        Token::Sidebar => theme.set_sidebar(color),
        Token::Nav => theme.set_nav(color),
        Token::NavText => theme.set_nav_text(color),
        Token::Card => theme.set_card(color),
        Token::Popup => theme.set_popup(color),
        Token::Hover => theme.set_hover(color),
        Token::HoverStrong => theme.set_hover_strong(color),
        Token::Selected => theme.set_selected(color),
        Token::Inner => theme.set_inner(color),
        Token::InnerHover => theme.set_inner_hover(color),
        Token::BorderSoft => theme.set_border_soft(color),
        Token::Border => theme.set_border(color),
        Token::BorderStrong => theme.set_border_strong(color),
        Token::Title => theme.set_title(color),
        Token::TextStrong => theme.set_text_strong(color),
        Token::TextBright => theme.set_text_bright(color),
        Token::Text => theme.set_text(color),
        Token::TextDim => theme.set_text_dim(color),
        Token::Secondary => theme.set_secondary(color),
        Token::Faint => theme.set_faint(color),
        Token::Disabled => theme.set_disabled(color),
        Token::Accent => theme.set_accent(color),
        Token::AccentHover => theme.set_accent_hover(color),
        Token::AccentMid => theme.set_accent_mid(color),
        Token::AccentStrong => theme.set_accent_strong(color),
        Token::AccentBright => theme.set_accent_bright(color),
        Token::AccentWash => theme.set_accent_wash(color),
        Token::AccentTint => theme.set_accent_tint(color),
        Token::OnAccent => theme.set_on_accent(color),
        Token::Bound => theme.set_bound(color),
        Token::Danger => theme.set_danger(color),
        Token::DangerHover => theme.set_danger_hover(color),
        Token::DangerSoft => theme.set_danger_soft(color),
        Token::DangerTint => theme.set_danger_tint(color),
        Token::DecorColor => theme.set_decor_color(color),
    }
}
