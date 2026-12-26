use crate::logic::system::app_update::{self, Release, Way};
use crate::logic::system::{i18n, shell};
use crate::logic::tools::updates;
use crate::{AppUpdateLogic, MainWindow};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;

thread_local! {
    static FOUND: RefCell<Option<(Release, Way)>> = const { RefCell::new(None) };
}

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<AppUpdateLogic>();
    logic.set_current(app_update::current().into());

    let weak = ui.as_weak();
    logic.on_check(move || {
        let Some(ui) = weak.upgrade() else { return; };
        check(&ui, true);
    });

    let weak = ui.as_weak();
    logic.on_install(move || {
        let Some(ui) = weak.upgrade() else { return; };
        install(&ui);
    });

    logic.on_restart(|| {
        if let Some((_, way)) = FOUND.with_borrow(Clone::clone) {
            app_update::restart(&way);
        }
    });

    logic.on_page(|| {
        shell::open_url(app_update::page());
    });

    if updates::enabled() {
        check(ui, false);
    }
}

fn check(ui: &MainWindow, by_hand: bool) {
    let logic = ui.global::<AppUpdateLogic>();
    if logic.get_checking() || logic.get_busy() {
        return;
    }
    logic.set_checking(true);
    logic.set_message(Default::default());
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let result = app_update::check().map(|found| {
            found.map(|release| {
                let way = app_update::way(&release);
                (release, way)
            })
        });
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<AppUpdateLogic>();
            logic.set_checking(false);
            match result {
                Ok(Some((release, way))) => {
                    show(&ui, release, way);
                    logic.set_open(by_hand);
                }
                Ok(None) => {
                    logic.set_version(Default::default());
                    if by_hand {
                        tell(&ui, "app_update_none", false);
                    }
                }
                Err(err) if by_hand => {
                    logic.set_message(err.into());
                    logic.set_message_bad(true);
                }
                _ => {}
            }
        });
    });
}

fn tell(ui: &MainWindow, key: &str, bad: bool) {
    let logic = ui.global::<AppUpdateLogic>();
    logic.set_message(i18n::tr(key).into());
    logic.set_message_bad(bad);
}

fn show(ui: &MainWindow, release: Release, way: Way) {
    let logic = ui.global::<AppUpdateLogic>();
    let notes: Vec<SharedString> = release.notes.iter().map(|note| note.as_str().into()).collect();
    logic.set_notes(ModelRc::new(VecModel::from(notes)));
    logic.set_how(way.key().into());
    logic.set_by_hand(way == Way::ByHand);
    logic.set_done(false);
    logic.set_error(Default::default());
    logic.set_version(release.version.as_str().into());
    FOUND.set(Some((release, way)));
}

fn install(ui: &MainWindow) {
    let Some((release, way)) = FOUND.with_borrow(Clone::clone) else { return; };
    let logic = ui.global::<AppUpdateLogic>();
    if logic.get_busy() {
        return;
    }
    logic.set_busy(true);
    logic.set_error(Default::default());
    logic.set_share(-1.0);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let progress = |share: f32| {
            let _ = weak.upgrade_in_event_loop(move |ui| ui.global::<AppUpdateLogic>().set_share(share));
        };
        let result = app_update::install(&release, &way, &progress);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<AppUpdateLogic>();
            logic.set_busy(false);
            match result {
                Ok(()) => logic.set_done(true),
                Err(err) => logic.set_error(err.into()),
            }
        });
    });
}
