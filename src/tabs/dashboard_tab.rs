use crate::logic::autostart::watcher;
use crate::logic::config::{settings, wivrn_config};
use crate::logic::controls::turning::manager;
use crate::logic::dashboard::adb_doctor::{self, AdbState};
use crate::logic::dashboard::{self, headsets, old_headsets, session, usb, usb_connect};
use crate::logic::system::{exit_guard, i18n, tray};
use crate::tabs::streaming_tab;
use crate::widgets::{autostart_card, autostart_rules, mirror, old_headsets as old_headsets_card, server_fix};
use crate::{DashboardLogic, HeadsetRow, InstallLogic, MainWindow};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

//================var option , auto kill/start , usb
const AUTO_USB_KEY: &str = "auto_connect_usb";
const START_WITH_APP_KEY: &str = "start_server_with_app";
const STOP_WITH_APP_KEY: &str = "stop_server_with_app";
const HEADSETS_OPEN_KEY: &str = "dashboard_headsets_open";
const OLD_HEADSETS_OPEN_KEY: &str = "dashboard_old_headsets_open";
const OPTIONS_OPEN_KEY: &str = "dashboard_options_open";
const VISIBLE_HEADSETS: usize = 2;
const HEADSETS_START_TRIES: u32 = 10;
const HEADSETS_START_WAIT: Duration = Duration::from_secs(1);

//you see this you cutness Fluff
static USB_SCANNING: AtomicBool = AtomicBool::new(false);
static USB_AUTO_ARMED: AtomicBool = AtomicBool::new(true);
static HEADSETS_LOADING: AtomicBool = AtomicBool::new(false);
static ADB_PROBED: AtomicBool = AtomicBool::new(false);
static ADB_SUCCESS_NOTED: AtomicBool = AtomicBool::new(false);
static ADB_STATE: Mutex<AdbState> = Mutex::new(AdbState::NoDevice);
static PAIRED: Mutex<Vec<headsets::Paired>> = Mutex::new(Vec::new());

fn lock_adb_state() -> MutexGuard<'static, AdbState> {
    ADB_STATE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn lock_paired() -> MutexGuard<'static, Vec<headsets::Paired>> {
    PAIRED.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn setup(ui: &MainWindow) {
    ui.global::<DashboardLogic>().set_headsets_open(settings::get(HEADSETS_OPEN_KEY).as_deref() != Some("false"));
    ui.global::<DashboardLogic>().set_old_headsets_open(settings::get(OLD_HEADSETS_OPEN_KEY).as_deref() == Some("true"));
    ui.global::<DashboardLogic>().set_options_open(settings::get(OPTIONS_OPEN_KEY).as_deref() == Some("true"));
    ui.global::<DashboardLogic>().set_auto_usb(settings::get(AUTO_USB_KEY).as_deref() == Some("true"));
    show_switches(ui);
    ui.global::<DashboardLogic>().set_steamvr_lh(wivrn_config::steamvr_lh());
    ui.global::<DashboardLogic>().set_lh_clamp(wivrn_config::lh_clamp());
    ui.global::<DashboardLogic>().set_lh_extrapolation(wivrn_config::lh_extrapolation() as i32);
    autostart_card::setup(ui);
    old_headsets_card::setup(ui);
    start_on_launch(ui);
    refresh(ui);
    load_headsets(ui);

    let weak = ui.as_weak();
    ui.global::<DashboardLogic>().on_refresh(move || {
        let Some(ui) = weak.upgrade() else { return; };
        refresh(&ui);
    });

    let weak = ui.as_weak();
    ui.global::<DashboardLogic>().on_toggle_server(move || {
        let Some(ui) = weak.upgrade() else { return; };
        server_fix::forget(&ui);
        if ui.global::<DashboardLogic>().get_server_running() {
            stop(&ui);
        } else {
            start(&ui);
        }
    });

    let weak = ui.as_weak();
    ui.global::<DashboardLogic>().on_restart_server(move || {
        let Some(ui) = weak.upgrade() else { return; };
        restart(&ui);
    });

    let weak = ui.as_weak();
    ui.global::<DashboardLogic>().on_connect_usb(move || {
        let Some(ui) = weak.upgrade() else { return; };
        connect_usb(&ui);
    });

    let weak = ui.as_weak();
    ui.global::<DashboardLogic>().on_adb_repair(move || {
        let Some(ui) = weak.upgrade() else { return; };
        repair_adb(&ui);
    });

    let weak = ui.as_weak();
    ui.global::<DashboardLogic>().on_reload_headsets(move || {
        let Some(ui) = weak.upgrade() else { return; };
        load_headsets(&ui);
    });

    let weak = ui.as_weak();
    ui.global::<DashboardLogic>().on_unpair(move |id| {
        let weak = weak.clone();
        std::thread::spawn(move || {
            headsets::unpair(&id);
            let _ = weak.upgrade_in_event_loop(|ui| load_headsets(&ui));
        });
    });

    let weak = ui.as_weak();
    ui.global::<DashboardLogic>().on_disconnect(move || {
        let weak = weak.clone();
        std::thread::spawn(move || {
            headsets::disconnect();
            let _ = weak.upgrade_in_event_loop(|ui| load_headsets(&ui));
        });
    });

    let weak = ui.as_weak();
    ui.global::<DashboardLogic>().on_start_pairing(move || {
        let Some(ui) = weak.upgrade() else { return; };
        start_pairing(&ui);
    });

    let weak = ui.as_weak();
    ui.global::<DashboardLogic>().on_stop_pairing(move || {
        let Some(ui) = weak.upgrade() else { return; };
        ui.global::<DashboardLogic>().set_pairing_open(false);
        watcher::set_paused(false);
        let weak = ui.as_weak();
        std::thread::spawn(move || {
            headsets::stop_pairing();
            let _ = weak.upgrade_in_event_loop(|ui| load_headsets(&ui));
        });
    });

    ui.global::<DashboardLogic>().on_headsets_open_changed(|open| {
        settings::set(HEADSETS_OPEN_KEY, if open { "true" } else { "false" });
    });

    ui.global::<DashboardLogic>().on_old_headsets_open_changed(|open| {
        settings::set(OLD_HEADSETS_OPEN_KEY, if open { "true" } else { "false" });
    });

    ui.global::<DashboardLogic>().on_options_open_changed(|open| {
        settings::set(OPTIONS_OPEN_KEY, if open { "true" } else { "false" });
    });

    ui.global::<DashboardLogic>().on_auto_usb_toggled(|on| {
        settings::set(AUTO_USB_KEY, if on { "true" } else { "false" });
    });

    ui.global::<DashboardLogic>().on_start_with_app_toggled(|on| {
        settings::set(START_WITH_APP_KEY, if on { "true" } else { "false" });
    });

    ui.global::<DashboardLogic>().on_stop_with_app_toggled(|on| {
        settings::set(STOP_WITH_APP_KEY, if on { "true" } else { "false" });
    });

    let weak = ui.as_weak();
    ui.global::<DashboardLogic>().on_steamvr_lh_toggled(move |on| {
        let Some(ui) = weak.upgrade() else { return; };
        wivrn_option_saved(&ui, wivrn_config::set_steamvr_lh(on));
    });

    let weak = ui.as_weak();
    ui.global::<DashboardLogic>().on_lh_clamp_toggled(move |on| {
        let Some(ui) = weak.upgrade() else { return; };
        wivrn_option_saved(&ui, wivrn_config::set_lh_clamp(on));
    });

    let weak = ui.as_weak();
    ui.global::<DashboardLogic>().on_lh_extrapolation_changed(move |ms| {
        let Some(ui) = weak.upgrade() else { return; };
        wivrn_option_saved(&ui, wivrn_config::set_lh_extrapolation(ms as i64));
    });

    let weak = ui.as_weak();
    ui.global::<DashboardLogic>().on_lh_extrapolation_reset(move || {
        let Some(ui) = weak.upgrade() else { return; };
        wivrn_option_saved(&ui, wivrn_config::reset_lh_extrapolation());
    });
}

pub fn show_settings(ui: &MainWindow) {
    show_switches(ui);
    autostart_card::show_settings(ui);
    autostart_rules::refresh(ui);
}

fn show_switches(ui: &MainWindow) {
    ui.global::<DashboardLogic>().set_start_with_app(settings::get(START_WITH_APP_KEY).as_deref() == Some("true"));
    ui.global::<DashboardLogic>().set_stop_with_app(settings::get(STOP_WITH_APP_KEY).as_deref() != Some("false"));
}

pub fn shutdown(ui: &MainWindow) {
    manager::stop();
    let logic = ui.global::<DashboardLogic>();
    if logic.get_pairing_open() {
        headsets::stop_pairing();
    }
    if logic.get_stop_with_app() && dashboard::is_running() {
        autostart_card::shutdown();
        dashboard::stop();
    }
    exit_guard::release();
}

fn refresh(ui: &MainWindow) {
    let logic = ui.global::<DashboardLogic>();
    if logic.get_server_stopping() {
        return;
    }
    let running = dashboard::is_running();
    let changed = running != logic.get_server_running();
    logic.set_server_running(running);
    if changed && running {
        load_headsets_with(ui, HEADSETS_START_TRIES);
    } else if changed || (running && logic.get_headsets_key() == "dashboard_no_server") {
        load_headsets(ui);
    }
    scan_usb(ui);
    autostart_card::refresh(ui);
    mirror::refresh(ui);
    server_fix::watch(ui);
    exit_guard::update(logic.get_stop_with_app() && running);
    tray::set_server_running(running);
}

fn scan_usb(ui: &MainWindow) {
    if USB_SCANNING.swap(true, Ordering::SeqCst) {
        return;
    }
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let info = usb::scan();
        let link = session::link();
        let link_name = if link == session::Link::None { String::new() } else { headsets::system_name() };
        USB_SCANNING.store(false, Ordering::SeqCst);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<DashboardLogic>();
            let name_changed = logic.get_usb_name().as_str() != info.name;
            logic.set_link_key(link.key().into());
            logic.set_link_name(link_name.into());
            logic.set_usb_state(info.state.code());
            logic.set_usb_key(info.state.key().into());
            logic.set_usb_pico(info.is_pico());
            logic.set_usb_name(info.name.into());
            if name_changed {
                logic.set_usb_connect_key(Default::default());
                load_headsets(&ui);
            }
            maybe_auto_connect(&ui);
            show_headsets(&ui);
            check_adb(&ui);
        });
    });
}

fn maybe_auto_connect(ui: &MainWindow) {
    let logic = ui.global::<DashboardLogic>();
    if !logic.get_auto_usb() {
        return;
    }
    if logic.get_usb_state() != 1 {
        USB_AUTO_ARMED.store(true, Ordering::SeqCst);
        return;
    }
    if !logic.get_server_running() || logic.get_usb_connecting() {
        return;
    }
    if USB_AUTO_ARMED.swap(false, Ordering::SeqCst) {
        connect_usb(ui);
    }
}

fn check_adb(ui: &MainWindow) {
    let logic = ui.global::<DashboardLogic>();
    let state = logic.get_usb_state();
    if state == 1 {
        ADB_PROBED.store(false, Ordering::SeqCst);
        logic.set_adb_note(Default::default());
        logic.set_adb_fix_udev(false);
        if !ADB_SUCCESS_NOTED.swap(true, Ordering::SeqCst) {
            std::thread::spawn(adb_doctor::remember_success);
        }
        return;
    }
    if state == 0 {
        ADB_PROBED.store(false, Ordering::SeqCst);
        logic.set_adb_note(Default::default());
        return;
    }
    if logic.get_usb_key() == "usb_state_no_adb" || logic.get_adb_fixing() || ADB_PROBED.swap(true, Ordering::SeqCst) {
        return;
    }
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let probe = adb_doctor::probe();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            *lock_adb_state() = probe.state;
            let logic = ui.global::<DashboardLogic>();
            logic.set_adb_fix_udev(probe.state == AdbState::NoPermission);
            logic.set_adb_note(adb_note(&probe).into());
        });
    });
}

fn adb_note(probe: &adb_doctor::Probe) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some((old, new)) = &probe.updated {
        parts.push(i18n::tr("usb_state_after_update").replace("{old}", old).replace("{new}", new));
    }
    if probe.mtp_busy {
        parts.push(i18n::tr("usb_state_mtp_busy"));
    }
    parts.join(" ")
}

fn repair_adb(ui: &MainWindow) {
    let logic = ui.global::<DashboardLogic>();
    if logic.get_adb_fixing() {
        return;
    }
    logic.set_adb_fixing(true);
    let state = *lock_adb_state();
    let with_udev = logic.get_adb_fix_udev();
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let (ok, steps) = adb_doctor::repair(state, with_udev);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            ADB_PROBED.store(false, Ordering::SeqCst);
            ADB_SUCCESS_NOTED.store(false, Ordering::SeqCst);
            let logic = ui.global::<DashboardLogic>();
            let text: Vec<String> = steps.iter().map(|key| format!("• {}", i18n::tr(key))).collect();
            logic.set_adb_fixing(false);
            logic.set_adb_note(Default::default());
            logic.set_adb_fix_ok(ok);
            logic.set_adb_fix_steps(text.join("\n").into());
            logic.set_adb_fix_result_open(true);
            refresh(&ui);
            load_headsets(&ui);
        });
    });
}

fn connect_usb(ui: &MainWindow) {
    let logic = ui.global::<DashboardLogic>();
    logic.set_usb_connecting(true);
    logic.set_usb_connect_key("dashboard_usb_connecting".into());

    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let wait_weak = weak.clone();
        let result = usb_connect::connect(&|| {
            let _ = wait_weak.upgrade_in_event_loop(|ui| {
                ui.global::<DashboardLogic>().set_usb_connect_key("usb_connect_waiting".into());
            });
        });
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<DashboardLogic>();
            logic.set_usb_connecting(false);
            logic.set_usb_connect_key(result.key().into());
            load_headsets(&ui);
        });
    });
}

fn start(ui: &MainWindow) {
    server_fix::clear(ui);
    let logic = ui.global::<DashboardLogic>();
    match dashboard::start(&streaming_tab::gpu_env()) {
        Ok(()) => {
            logic.set_status(Default::default());
            logic.set_wivrn_restart_needed(false);
            watch_start(ui);
        }
        Err(err) => logic.set_status(i18n::tr("dashboard_start_failed").replace("{err}", &err).into()),
    }
    logic.set_server_running(dashboard::is_running());
    load_headsets_with(ui, HEADSETS_START_TRIES);
}

fn start_on_launch(ui: &MainWindow) {
    let wanted = ui.global::<DashboardLogic>().get_start_with_app();
    let installed = ui.global::<InstallLogic>().get_all_installed();
    if wanted && installed && !dashboard::is_running() {
        start(ui);
    }
}

fn watch_start(ui: &MainWindow) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        if !dashboard::exited_early() {
            return;
        }
        let problem = server_fix::after_crash();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            server_fix::show_crash(&ui, problem);
            ui.global::<DashboardLogic>().set_server_running(dashboard::is_running());
            load_headsets(&ui);
        });
    });
}

fn stop(ui: &MainWindow) {
    let logic = ui.global::<DashboardLogic>();
    logic.set_server_stopping(true);
    logic.set_status(Default::default());

    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let stopped = dashboard::stop();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<DashboardLogic>();
            logic.set_server_stopping(false);
            logic.set_server_running(!stopped);
            load_headsets(&ui);
            if !stopped {
                logic.set_status(i18n::tr("dashboard_stop_failed").into());
            }
        });
    });
}

pub fn restart(ui: &MainWindow) {
    let logic = ui.global::<DashboardLogic>();
    logic.set_server_stopping(true);
    logic.set_status(Default::default());

    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let stopped = dashboard::stop();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<DashboardLogic>();
            logic.set_server_stopping(false);
            if stopped {
                start(&ui);
            } else {
                logic.set_server_running(true);
                logic.set_status(i18n::tr("dashboard_stop_failed").into());
            }
            load_headsets(&ui);
        });
    });
}


fn load_headsets(ui: &MainWindow) {
    load_headsets_with(ui, 1);
}

fn load_headsets_with(ui: &MainWindow, tries: u32) {
    if !ui.global::<DashboardLogic>().get_server_running() {
        set_headsets(ui, Vec::new(), "dashboard_no_server");
        return;
    }
    if HEADSETS_LOADING.swap(true, Ordering::SeqCst) {
        return;
    }
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let mut list = paired_with_retry(tries);
        let unpaired = old_headsets::unpair_once(&list);
        if !unpaired.is_empty() {
            list = headsets::list_paired();
        }
        HEADSETS_LOADING.store(false, Ordering::SeqCst);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let key = if list.is_empty() { "dashboard_no_paired" } else { "" };
            set_headsets(&ui, list, key);
            old_headsets_card::show_note(&ui, &unpaired);
        });
    });
}

fn paired_with_retry(tries: u32) -> Vec<headsets::Paired> {
    for _ in 1..tries {
        let list = headsets::list_paired();
        if !list.is_empty() || !dashboard::is_running() {
            return list;
        }
        std::thread::sleep(HEADSETS_START_WAIT);
    }
    headsets::list_paired()
}

fn set_headsets(ui: &MainWindow, list: Vec<headsets::Paired>, key: &str) {
    *lock_paired() = list;
    show_headsets(ui);
    ui.global::<DashboardLogic>().set_headsets_key(key.into());
}

fn show_headsets(ui: &MainWindow) {
    let logic = ui.global::<DashboardLogic>();
    let usb_name = logic.get_usb_name().to_lowercase();
    let link_key = logic.get_link_key();
    let link_name = logic.get_link_name().to_lowercase();
    let list = lock_paired();
    let wanted = if link_key == "dashboard_link_usb" && !usb_name.is_empty() { &usb_name } else { &link_name };
    let connected = connected_index(&list, !link_key.is_empty(), wanted);
    let mut rows: Vec<HeadsetRow> = list
    .iter()
    .enumerate()
    .map(|(index, headset)| HeadsetRow {
        usb: !usb_name.is_empty() && headset.name.to_lowercase().contains(&usb_name),
         connected: connected == Some(index),
         id: headset.id.clone().into(),
         name: headset.name.clone().into(),
         detail: headset.detail.clone().into(),
    })
    .collect();
    drop(list);
    let old = rows.split_off(rows.len().min(VISIBLE_HEADSETS));
    logic.set_headsets(ModelRc::new(VecModel::from(rows)));
    logic.set_old_headsets(ModelRc::new(VecModel::from(old)));
}

fn connected_index(list: &[headsets::Paired], linked: bool, wanted: &str) -> Option<usize> {
    if !linked || list.is_empty() {
        return None;
    }
    let found = (!wanted.is_empty()).then(|| {
        list.iter().position(|headset| {
            let name = headset.name.to_lowercase();
            name.contains(wanted) || wanted.contains(&name)
        })
    });
    Some(found.flatten().unwrap_or(0))
}

fn start_pairing(ui: &MainWindow) {
    let logic = ui.global::<DashboardLogic>();
    logic.set_pairing_pin(Default::default());
    logic.set_pairing_key("dashboard_pair_waiting".into());
    logic.set_pairing_open(true);
    watcher::set_paused(true);

    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let pin = headsets::start_pairing();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<DashboardLogic>();
            if !logic.get_pairing_open() {
                return;
            }
            match pin {
                Some(pin) => logic.set_pairing_pin(pin.into()),
                                           None => logic.set_pairing_key("dashboard_pair_failed".into()),
            }
        });
    });
}

pub fn wivrn_option_saved(ui: &MainWindow, result: Result<(), String>) {
    let logic = ui.global::<DashboardLogic>();//miau
    match result {
        Ok(()) if logic.get_server_running() => logic.set_wivrn_restart_needed(true),
        Ok(()) => {}
        Err(err) => logic.set_status(err.into()),
    }
    logic.set_steamvr_lh(wivrn_config::steamvr_lh());
    logic.set_lh_clamp(wivrn_config::lh_clamp());
    logic.set_lh_extrapolation(wivrn_config::lh_extrapolation() as i32);
}
