use crate::logic::config::settings;
use crate::logic::profiles::pending;
use crate::logic::system::{i18n, tray};
use crate::tabs::controls_tab;
use crate::{DashboardLogic, MainWindow, SettingsLogic};
use slint::{CloseRequestResponse, ComponentHandle, PlatformError, Timer, TimerMode};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub const MINIMIZE_KEY: &str = "tray_minimize";
pub const CLOSE_KEY: &str = "tray_close";
pub const START_KEY: &str = "tray_start_minimized";
const ICON_SVG: &[u8] = include_bytes!("../../assets/yakuda-connect.svg");
const MINIMIZE_CHECK: Duration = Duration::from_millis(300);

static VISIBLE: AtomicBool = AtomicBool::new(true);

pub fn run(ui: &MainWindow) -> Result<(), PlatformError> {
    apply(ui);

    let weak = ui.as_weak();
    ui.window().on_close_requested(move || {
        if enabled(CLOSE_KEY) && tray::running() {
            set_visible(false);
        } else if weak.upgrade().is_some_and(|ui| !controls_tab::may_quit(&ui)) {
            return CloseRequestResponse::KeepWindowShown;
        } else {
            let _ = slint::quit_event_loop();
        }
        CloseRequestResponse::HideWindow
    });

    let timer = Timer::default();
    let weak = ui.as_weak();
    timer.start(TimerMode::Repeated, MINIMIZE_CHECK, move || {
        let Some(ui) = weak.upgrade() else { return; };
        if ui.window().is_minimized() && enabled(MINIMIZE_KEY) && tray::running() {
            ui.window().set_minimized(false);
            let _ = ui.hide();
            set_visible(false);
        }
    });

    if enabled(START_KEY) && tray::running() && pending::outcome().is_none() {
        set_visible(false);
    } else {
        ui.show()?;
    }
    slint::run_event_loop_until_quit()?;
    let _ = ui.hide();
    tray::stop();
    Ok(())
}

pub fn apply(ui: &MainWindow) {
    ui.global::<SettingsLogic>().set_tray_available(tray::available());
    if ![MINIMIZE_KEY, CLOSE_KEY, START_KEY].iter().any(|key| enabled(key)) {
        tray::stop();
        return;
    }
    if tray::running() {
        tray::set_labels(labels());
        return;
    }
    let weak = ui.as_weak();
    tray::start(icon(), labels(), move |action| {
        let _ = weak.upgrade_in_event_loop(move |ui| on_action(&ui, action));
    });
    tray::set_visible(VISIBLE.load(Ordering::SeqCst));
}

pub fn enabled(key: &str) -> bool {
    settings::get(key).as_deref() == Some("true")
}

fn on_action(ui: &MainWindow, action: tray::Action) {
    match action {
        tray::Action::Toggle if VISIBLE.load(Ordering::SeqCst) => {
            let _ = ui.hide();
            set_visible(false);
        }
        tray::Action::Toggle => {
            let _ = ui.show();
            ui.window().set_minimized(false);
            set_visible(true);
        }
        tray::Action::Server => ui.global::<DashboardLogic>().invoke_toggle_server(),
        tray::Action::Quit if controls_tab::may_quit(ui) => {
            let _ = slint::quit_event_loop();
        }
        tray::Action::Quit => {
            let _ = ui.show();
            ui.window().set_minimized(false);
            set_visible(true);
        }
    }
}

pub fn is_visible() -> bool {
    VISIBLE.load(Ordering::SeqCst)
}

fn set_visible(visible: bool) {
    VISIBLE.store(visible, Ordering::SeqCst);
    tray::set_visible(visible);
}

fn labels() -> tray::Labels {
    tray::Labels {
        show: i18n::tr("tray_show"),
        hide: i18n::tr("tray_hide"),
        start: i18n::tr("tray_server_start"),
        stop: i18n::tr("tray_server_stop"),
        quit: i18n::tr("tray_quit"),
    }
}

fn icon() -> Vec<ksni::Icon> {
    slint::Image::load_from_svg_data(ICON_SVG)
    .ok()
    .and_then(|image| image.to_rgba8())
    .map(|buffer| vec![tray::icon_from_rgba(buffer.width(), buffer.height(), buffer.as_bytes())])
    .unwrap_or_default()
}
