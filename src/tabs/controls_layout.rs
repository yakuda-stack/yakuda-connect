use crate::logic::controls::bindings::Card;
use crate::logic::controls::drawing::{self, Placed};
use crate::logic::controls::layout::{self, Layouts, PICTURE_TYPES};
use crate::logic::controls::profiles::{Controller, Side};
use crate::logic::design::color::Rgb;
use crate::logic::design::{palette, state, tint};
use crate::logic::system::i18n;
use crate::tabs::controls_tab;
use crate::{ControlsLogic, MainWindow};
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer};
use std::cell::RefCell;

#[derive(Default)]
struct Shown {
    left: Vec<Placed>,
    right: Vec<Placed>,
}

thread_local! {
    static LAYOUTS: RefCell<Layouts> = const { RefCell::new(Layouts::new()) };
    static SHOWN: RefCell<Shown> = RefCell::new(Shown::default());
    static TINTED: RefCell<Option<(String, tint::Ramp)>> = const { RefCell::new(None) };
}

pub fn setup(ui: &MainWindow) {
    LAYOUTS.set(layout::load());
    let logic = ui.global::<ControlsLogic>();
    logic.on_drop_line(|right, index, y| SHOWN.with_borrow(|shown| layout::drop_line(shown.side(right), index as usize, y)));

    let weak = ui.as_weak();
    logic.on_card_dropped(move |right, index, y, outer| {
        let Some(ui) = weak.upgrade() else { return; };
        let wide = ui.global::<ControlsLogic>().get_wide();
        let found = SHOWN.with_borrow(|shown| {
            let cards = shown.side(right);
            Some((cards.get(index as usize)?.card.input.path, layout::moved(cards, index as usize, y)))
        });
        let Some((path, order)) = found else { return; };
        change(&ui, |layouts, controller| {
            let layout = layouts.entry(layout::key(controller, side(controller, right))).or_default();
            if outer {
                layout.outer.insert(path.into(), y.max(0.0).round());
                return;
            }
            if wide {
                layout.outer.remove(path);
            }
            layout.order = order;
        });
    });

    let weak = ui.as_weak();
    logic.on_wide_changed(move || {
        let Some(ui) = weak.upgrade() else { return; };
        if ui.global::<ControlsLogic>().get_ready() {
            controls_tab::show_cards(&ui);
        }
    });

    let weak = ui.as_weak();
    logic.on_card_toggled(move |right, index| {
        let Some(ui) = weak.upgrade() else { return; };
        let Some(path) = SHOWN.with_borrow(|shown| shown.side(right).get(index as usize).map(|placed| placed.card.input.path)) else { return; };
        change(&ui, |layouts, controller| {
            let compact = &mut layouts.entry(layout::key(controller, side(controller, right))).or_default().compact;
            let before = compact.len();
            compact.retain(|other| other != path);
            if compact.len() == before {
                compact.push(path.into());
            }
        });
    });

    let weak = ui.as_weak();
    logic.on_tidy_clicked(move || {
        let Some(ui) = weak.upgrade() else { return; };
        let tidy = !ui.global::<ControlsLogic>().get_tidy();
        change(&ui, |layouts, controller| {
            for &side in controller.sides() {
                let keys = controller.keys(side).into_iter().map(|input| input.path.to_string());
                layouts.entry(layout::key(controller, side)).or_default().compact = if tidy { keys.collect() } else { Vec::new() };
            }
        });
    });

    let weak = ui.as_weak();
    logic.on_layout_reset(move || {
        let Some(ui) = weak.upgrade() else { return; };
        change(&ui, layout::reset);
    });

    let weak = ui.as_weak();
    logic.on_shifted(move |x, y| {
        let Some(ui) = weak.upgrade() else { return; };
        change(&ui, |layouts, controller| layouts.entry(layout::key(controller, controller.sides()[0])).or_default().shift = layout::clamp_shift(x, y));
    });

    let weak = ui.as_weak();
    logic.on_point_moved(move |right, index, x, y| {
        let Some(ui) = weak.upgrade() else { return; };
        let Some(path) = SHOWN.with_borrow(|shown| shown.side(right).get(index as usize).map(|placed| placed.card.input.path)) else { return; };
        change(&ui, |layouts, controller| {
            let side = side(controller, right);
            let mut points = layout::of(layouts, controller, side).points;
            points.insert(path.into(), (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0)));
            layouts.entry(layout::key(controller, side)).or_default().points = points;
        });
    });

    let weak = ui.as_weak();
    logic.on_picture_choose(move |right| {
        let Some(ui) = weak.upgrade() else { return; };
        let Some(file) = rfd::FileDialog::new().add_filter(i18n::tr("controls_picture_filter"), &PICTURE_TYPES).pick_file() else { return; };
        let controller = controls_tab::controller(&ui);
        let side = side(controller, right);
        if Image::load_from_path(&file).is_err() {
            controls_tab::show_file(&ui, i18n::tr("controls_picture_broken"), true);
        } else if let Err(err) = layout::set_picture(controller, side, &file) {
            controls_tab::show_file(&ui, i18n::tr("controls_save_failed").replace("{err}", &err.to_string()), true);
        } else {
            change(&ui, |layouts, controller| layouts.entry(layout::key(controller, side)).or_default().points.clear());
            controls_tab::show_file(&ui, i18n::tr("controls_picture_done"), false);
        }
    });

    let weak = ui.as_weak();
    logic.on_picture_remove(move |_| {
        let Some(ui) = weak.upgrade() else { return; };
        change(&ui, |layouts, controller| {
            for &side in controller.sides() {
                layout::remove_picture(controller, side);
                layouts.entry(layout::key(controller, side)).or_default().points.clear();
            }
        });
    });
}

pub fn place(cards: Vec<Card>, controller: &Controller, side: Side, wide: bool) -> Vec<Placed> {
    let layout = LAYOUTS.with_borrow(|layouts| layout::of(layouts, controller, side));
    drawing::place(cards, controller, side, &layout, wide)
}

pub fn keep(side: Side, placed: Vec<Placed>) {
    SHOWN.with_borrow_mut(|shown| if side == Side::Right { shown.right = placed } else { shown.left = placed });
}

pub fn show(ui: &MainWindow, controller: &Controller) {
    let logic = ui.global::<ControlsLogic>();
    let (own, shift) = LAYOUTS.with_borrow(|layouts| (layout::has_own(layouts, controller), layout::of(layouts, controller, controller.sides()[0]).shift.unwrap_or_default()));
    logic.set_layout_changed(own);
    logic.set_outer_used(SHOWN.with_borrow(|shown| shown.left.iter().chain(shown.right.iter().filter(|_| controller.handed)).any(|card| card.outer)));
    logic.set_shift_x(shift.0);
    logic.set_shift_y(shift.1);
    logic.set_tidy(SHOWN.with_borrow(|shown| {
        let mut cards = shown.left.iter().chain(shown.right.iter().filter(|_| controller.handed)).peekable();
        cards.peek().is_some() && cards.all(|card| card.compact)
    }));
    let picture = |side| layout::picture(controller, side).and_then(|(path, mirror)| Image::load_from_path(&path).ok().map(|image| if mirror { mirrored(&image) } else { image }));
    let left = picture(controller.sides()[0]);
    let right = if controller.handed { picture(Side::Right) } else { None };
    logic.set_left_own(left.is_some());
    logic.set_right_own(right.is_some());
    logic.set_left_picture(left.unwrap_or_default());
    logic.set_right_picture(right.unwrap_or_default());
    recolor(ui);
}

pub fn recolor(ui: &MainWindow) {
    let logic = ui.global::<ControlsLogic>();
    let id = logic.get_controller_id();
    if id.is_empty() {
        return;
    }
    let roles = state::colors();
    let color = |role: palette::Role| roles.iter().find(|(known, _)| *known == role).map_or_else(|| role.standard(), |(_, color)| *color);
    if palette::is_standard(&state::theme(), color) {
        logic.set_tinted(false);
        TINTED.take();
        return;
    }
    let wanted = (id.to_string(), tint::ramp(color));
    if TINTED.with_borrow(|last| last.as_ref() == Some(&wanted)) {
        return;
    }
    logic.set_left_tinted(tinted(&logic.invoke_picture(id.clone(), false), &wanted.1));
    logic.set_right_tinted(if logic.get_handed() { tinted(&logic.invoke_picture(id, true), &wanted.1) } else { Image::default() });
    logic.set_tinted(true);
    TINTED.set(Some(wanted));
}

pub fn current(controller: &Controller) -> Layouts {
    let keys: Vec<String> = controller.sides().iter().map(|side| layout::key(controller, *side)).collect();
    LAYOUTS.with_borrow(|layouts| layouts.iter().filter(|(key, _)| keys.contains(key)).map(|(key, layout)| (key.clone(), layout.clone())).collect())
}

pub fn apply(ui: &MainWindow, new: Layouts) {
    change(ui, |layouts, controller| {
        for &side in controller.sides() {
            let key = layout::key(controller, side);
            match new.get(&key) {
                Some(layout) => layouts.insert(key, layout.clone()),
                None => layouts.remove(&key),
            };
        }
    });
}

impl Shown {
    fn side(&self, right: bool) -> &[Placed] {
        if right { &self.right } else { &self.left }
    }
}

fn side(controller: &Controller, right: bool) -> Side {
    if right { Side::Right } else { controller.sides()[0] }
}

fn change(ui: &MainWindow, action: impl FnOnce(&mut Layouts, &Controller)) {
    let controller = controls_tab::controller(ui);
    let saved = LAYOUTS.with_borrow_mut(|layouts| {
        action(layouts, controller);
        layout::save(layouts)
    });
    controls_tab::show_cards(ui);
    if let Err(err) = saved {
        controls_tab::show_file(ui, i18n::tr("controls_save_failed").replace("{err}", &err.to_string()), true);
    }
}

fn tinted(image: &Image, ramp: &tint::Ramp) -> Image {
    let Some(mut pixels) = image.to_rgba8() else { return image.clone(); };
    for pixel in pixels.make_mut_slice() {
        let Rgb(red, green, blue) = ramp[tint::brightness(pixel.r, pixel.g, pixel.b)];
        *pixel = Rgba8Pixel { r: red, g: green, b: blue, a: pixel.a };
    }
    Image::from_rgba8(pixels)
}

fn mirrored(image: &Image) -> Image {
    let Some(old) = image.to_rgba8() else { return image.clone(); };
    let mut new = SharedPixelBuffer::<Rgba8Pixel>::new(old.width(), old.height());
    let width = old.width().max(1) as usize;
    for (new, old) in new.make_mut_slice().chunks_mut(width).zip(old.as_slice().chunks(width)) {
        new.iter_mut().zip(old.iter().rev()).for_each(|(new, old)| *new = *old);
    }
    Image::from_rgba8(new)
}
