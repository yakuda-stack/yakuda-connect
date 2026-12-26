use crate::MainWindow;
use slint::platform::Clipboard;
use slint::private_unstable_api::re_exports::WindowInner;
use slint::{Color, ComponentHandle};
use std::cell::Cell;

thread_local! {
    static SYSTEM_ACCENT: Cell<Option<Color>> = const { Cell::new(None) };
    static OWN_ACCENT: Cell<Option<Color>> = const { Cell::new(None) };
}

pub fn copy(ui: &MainWindow, text: &str) {
    WindowInner::from_pub(ui.window()).context().platform().set_clipboard_text(text, Clipboard::DefaultClipboard);
}

pub fn set_accent(ui: &MainWindow, accent: Option<Color>) {
    OWN_ACCENT.set(accent);
    keep_accent(ui);
}

pub fn keep_accent(ui: &MainWindow) {
    let inner = WindowInner::from_pub(ui.window());
    let context = inner.context();
    let current = context.accent_color();
    match OWN_ACCENT.get() {
        Some(own) if own != current => {
            SYSTEM_ACCENT.set(SYSTEM_ACCENT.get().or(Some(current)));
            context.set_accent_color(own);
        }
        Some(_) => {}
        None => {
            if let Some(system) = SYSTEM_ACCENT.take() {
                context.set_accent_color(system);
            }
        }
    }
}
