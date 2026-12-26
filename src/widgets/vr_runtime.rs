use crate::logic::install::wivrn_flatpak_only;
use crate::logic::performance::openxr;
use crate::logic::performance::root::Failure;
use crate::logic::performance::runtime::{self, Runtime};
use crate::logic::system::{i18n, log};
use crate::tabs::streaming_tab;
use crate::{MainWindow, PerformanceLogic, RuntimeLogic};
use slint::ComponentHandle;

const WIVRN: i32 = 1;
const STEAMVR: i32 = 2;

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<RuntimeLogic>();

    let weak = ui.as_weak();
    logic.on_refresh(move || {
        let Some(ui) = weak.upgrade() else { return; };
        if !ui.global::<RuntimeLogic>().get_busy() {
            ui.global::<RuntimeLogic>().set_error("".into());
            show(&ui);
        }
    });

    let weak = ui.as_weak();
    logic.on_choose(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        choose(&ui, index);
    });

    let weak = ui.as_weak();
    logic.on_leave(move || {
        let Some(ui) = weak.upgrade() else { return; };
        ui.global::<RuntimeLogic>().set_ask(false);
        forget_wivrn();
        show(&ui);
    });
}

pub fn after_remove(ui: &MainWindow) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        if !runtime::left_behind() {
            return;
        }
        if !runtime::steamvr_installed() {
            forget_wivrn();
            return;
        }
        let _ = weak.upgrade_in_event_loop(|ui| {
            let logic = ui.global::<RuntimeLogic>();
            logic.set_error("".into());
            logic.set_ask(true);
        });
    });
}

fn forget_wivrn() {
    match openxr::forget_wivrn() {
        Ok(()) => log::info("OpenXR: WiVRn is gone, its entry was removed"),
        Err(err) => log::warn(format!("OpenXR: the entry of WiVRn stays: {err}")),
    }
}

fn show(ui: &MainWindow) {
    let (active, locked) = (runtime::active(), runtime::locked());
    let (index, key) = match active {
        _ if locked => (if active == Runtime::SteamVr { STEAMVR } else { WIVRN }, "runtime_locked"),
        Runtime::Wivrn => (WIVRN, "runtime_wivrn"),
        Runtime::SteamVr => (STEAMVR, "runtime_steamvr"),
        Runtime::Other => (0, "runtime_other"),
        Runtime::None if wivrn_flatpak_only() => (WIVRN, "runtime_flatpak"),
        Runtime::None => (0, "runtime_none"),
    };
    let logic = ui.global::<RuntimeLogic>();
    logic.set_active(index);
    logic.set_locked(locked);
    logic.set_status(i18n::tr(key).into());
}

fn choose(ui: &MainWindow, index: i32) {
    let logic = ui.global::<RuntimeLogic>();
    if logic.get_busy() {
        return;
    }
    logic.set_busy(true);
    logic.set_error("".into());
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let result = if index == STEAMVR { runtime::set_steamvr() } else { runtime::set_wivrn() };
        let _ = weak.upgrade_in_event_loop(move |ui| finish(&ui, result));
    });
}

fn finish(ui: &MainWindow, result: Result<(), Failure>) {
    let error = match result {
        Ok(()) => String::new(),
        Err(Failure::Cancelled) => i18n::tr("perf_cancelled"),
        Err(Failure::NoPkexec) => i18n::tr("perf_no_pkexec"),
        Err(Failure::Message(err)) => err,
    };
    let logic = ui.global::<RuntimeLogic>();
    logic.set_busy(false);
    logic.set_ask(logic.get_ask() && !error.is_empty());
    logic.set_error(error.into());
    show(ui);
    streaming_tab::show_openvr(ui);
    ui.global::<PerformanceLogic>().invoke_refresh();
}
