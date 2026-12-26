use crate::logic::install::steam_access;
use crate::logic::system::log;
use crate::{MainWindow, SteamAccessLogic};
use slint::ComponentHandle;

pub fn setup(ui: &MainWindow) {
    let weak = ui.as_weak();
    ui.global::<SteamAccessLogic>().on_grant(move || {
        let Some(ui) = weak.upgrade() else { return; };
        grant(&ui);
    });
}

pub fn refresh(ui: &MainWindow) {
    let logic = ui.global::<SteamAccessLogic>();
    if !logic.get_busy() {
        logic.set_done(false);
        logic.set_failed(false);
        logic.set_missing(steam_access::missing());
    }
}

fn grant(ui: &MainWindow) {
    ui.global::<SteamAccessLogic>().set_busy(true);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let ok = steam_access::grant();
        if !ok {
            log::warn("Steam Flatpak: permissions for WiVRn could not be set");
        }
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<SteamAccessLogic>();
            logic.set_busy(false);
            logic.set_missing(!ok);
            logic.set_failed(!ok);
            logic.set_done(ok);
        });
    });
}
