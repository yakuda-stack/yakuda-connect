use crate::logic::config::wivrn_config::CompatMode;
use crate::logic::config::{settings, wivrn_config};
use crate::logic::dashboard;
use crate::logic::system::openvr_compat::{self, Layer};
use crate::logic::system::{gpu, i18n, net};
use crate::{DashboardLogic, MainWindow, StreamingLogic};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

pub const GPU_KEY: &str = "gpu_device";
pub const ENCODERS: [&str; 5] = ["auto", "nvenc", "vaapi", "vulkan", "x264"];
const VAAPI: &str = "vaapi";
const X264: &str = "x264";
pub const OPENVR_CUSTOM_KEY: &str = "openvr_compat_custom";

#[derive(Clone)]
pub enum Choice {
    Default,
    Layer(Layer),
    Custom,
    Disabled,
}

static GPU_SCANNING: AtomicBool = AtomicBool::new(false);
static OPENVR_SCANNING: AtomicBool = AtomicBool::new(false);
static OPENVR_CHOICES: Mutex<Vec<Choice>> = Mutex::new(Vec::new());
static OPENVR_PENDING: Mutex<String> = Mutex::new(String::new());

fn lock_choices() -> MutexGuard<'static, Vec<Choice>> {
    OPENVR_CHOICES.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn lock_pending() -> MutexGuard<'static, String> {
    OPENVR_PENDING.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn setup(ui: &MainWindow) {
    let weak = ui.as_weak();
    ui.global::<StreamingLogic>().on_show_gpus(move || {
        let Some(ui) = weak.upgrade() else { return; };
        show_gpus(&ui);
    });

    let weak = ui.as_weak();
    ui.global::<StreamingLogic>().on_gpu_picked(move |id| {
        let Some(ui) = weak.upgrade() else { return; };
        gpu_picked(&ui, &id);
    });

    let weak = ui.as_weak();
    ui.global::<StreamingLogic>().on_gpu_rescan(move || {
        let Some(ui) = weak.upgrade() else { return; };
        scan_gpus(&ui);
    });
    //entcoding me
    let weak = ui.as_weak();
    ui.global::<StreamingLogic>().on_show_encoder(move || {
        let Some(ui) = weak.upgrade() else { return; };
        show_encoder(&ui);
    });

    let weak = ui.as_weak();
    ui.global::<StreamingLogic>().on_encoder_picked(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        encoder_picked(&ui, index);
    });

    let weak = ui.as_weak();
    ui.global::<StreamingLogic>().on_show_net(move || {
        let Some(ui) = weak.upgrade() else { return; };
        show_net(&ui);
    });

    let weak = ui.as_weak();
    ui.global::<StreamingLogic>().on_net_bit10_picked(move |on| {
        let Some(ui) = weak.upgrade() else { return; };
        net_saved(&ui, wivrn_config::set_bit10(on));
    });

    let weak = ui.as_weak();
    ui.global::<StreamingLogic>().on_net_tcp_toggled(move |on| {
        let Some(ui) = weak.upgrade() else { return; };
        net_saved(&ui, wivrn_config::set_tcp_only(on));
    });

    let weak = ui.as_weak();
    ui.global::<StreamingLogic>().on_net_hostname_edited(move |name| {
        let Some(ui) = weak.upgrade() else { return; };
        if name.trim() != wivrn_config::net().hostname {
            net_saved(&ui, wivrn_config::set_hostname(&name));
        }
    });

    let weak = ui.as_weak();
    ui.global::<StreamingLogic>().on_net_manual_picked(move |on| {
        let Some(ui) = weak.upgrade() else { return; };
        net_saved(&ui, wivrn_config::set_manual_discovery(on));
    });

    let weak = ui.as_weak();
    ui.global::<StreamingLogic>().on_net_port_edited(move |port| {
        let Some(ui) = weak.upgrade() else { return; };
        net_saved(&ui, wivrn_config::set_port(u16::try_from(port).unwrap_or(0)));
    });

    let weak = ui.as_weak();
    ui.global::<StreamingLogic>().on_show_openvr(move || {
        let Some(ui) = weak.upgrade() else { return; };
        if lock_choices().is_empty() {
            scan_openvr(&ui);
        } else {
            show_openvr(&ui);
        }
    });

    let weak = ui.as_weak();
    ui.global::<StreamingLogic>().on_openvr_rescan(move || {
        let Some(ui) = weak.upgrade() else { return; };
        scan_openvr(&ui);
    });

    let weak = ui.as_weak();
    ui.global::<StreamingLogic>().on_openvr_picked(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        openvr_picked(&ui, index);
    });

    let weak = ui.as_weak();
    ui.global::<StreamingLogic>().on_openvr_ask_answer(move |yes| {
        let Some(ui) = weak.upgrade() else { return; };
        ui.global::<StreamingLogic>().set_openvr_ask_open(false);
        let path = std::mem::take(&mut *lock_pending());
        if yes && !path.is_empty() {
            save_custom(&ui, &path);
        } else {
            show_openvr(&ui);
        }
    });
}

pub fn gpu_env() -> Vec<(String, String)> {
    gpu::env_for_id(&settings::get(GPU_KEY).unwrap_or_default())
}

fn show_gpus(ui: &MainWindow) {
    match gpu::cached() {
        Some(gpus) => set_gpus(ui, &gpus),
        None => scan_gpus(ui),
    }
}

fn scan_gpus(ui: &MainWindow) {
    if GPU_SCANNING.swap(true, Ordering::SeqCst) {
        return;
    }
    ui.global::<StreamingLogic>().set_gpu_scanning(true);
    if gpu::cached().is_none() {
        set_gpus(ui, &[]);
    }

    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let gpus = gpu::detect();
        GPU_SCANNING.store(false, Ordering::SeqCst);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            ui.global::<StreamingLogic>().set_gpu_scanning(false);
            set_gpus(&ui, &gpus);
        });
    });
}

fn set_gpus(ui: &MainWindow, gpus: &[gpu::Gpu]) {
    let logic = ui.global::<StreamingLogic>();
    let saved = settings::get(GPU_KEY).unwrap_or_default();
    let mut labels = vec![i18n::tr("streaming_gpu_auto")];
    let mut ids = vec![String::new()];
    for gpu in gpus {
        labels.push(gpu_label(gpu));
        ids.push(gpu.id.clone());
    }

    let mut index = ids.iter().position(|id| *id == saved).unwrap_or(0);
    if index == 0 && !saved.is_empty() {
        labels.push(if logic.get_gpu_scanning() {
            format!("{saved} …")
        } else {
            i18n::tr("streaming_gpu_missing").replace("{id}", &saved)
        });
        ids.push(saved.clone());
        index = ids.len() - 1;
    }

    logic.set_gpu_labels(string_model(labels));
    logic.set_gpu_ids(string_model(ids));
    logic.set_gpu_index(index as i32);
    show_warning(ui, &saved);
}

fn string_model(list: Vec<String>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(list.into_iter().map(SharedString::from).collect::<Vec<_>>()))
}

pub fn gpu_label(gpu: &gpu::Gpu) -> String {
    match gpu.kind.key() {
        "" => gpu.name.clone(),
        key => format!("{} ({})", gpu.name, i18n::tr(key)),
    }
}

fn show_warning(ui: &MainWindow, id: &str) {
    let logic = ui.global::<StreamingLogic>();
    let key = gpu_warning(id, logic.get_gpu_scanning());
    let command = if key == "streaming_gpu_no_layer" { gpu::layer_install_command() } else { "" };
    logic.set_gpu_warn_key(key.into());
    logic.set_gpu_layer_command(command.into());
}

pub fn gpu_warning(id: &str, scanning: bool) -> &'static str {
    if id.is_empty() || scanning {
        return "";
    }
    let found = gpu::cached().is_some_and(|gpus| gpus.iter().any(|gpu| gpu.id == id));
    if !found {
        "streaming_gpu_gone"
    } else if gpu::layer_missing() {
        "streaming_gpu_no_layer"
    } else {
        ""
    }
}

pub fn choose_gpu(id: &str) -> Result<(), String> {
    settings::set(GPU_KEY, id);
    if wivrn_config::encoder() == VAAPI {
        wivrn_config::set_encoder(VAAPI, &encoder_device(VAAPI))?;
    }
    Ok(())
}

fn gpu_picked(ui: &MainWindow, id: &str) {
    if let Err(err) = choose_gpu(id) {
        ui.global::<StreamingLogic>().set_status(err.into());
    }
    restart_hint(ui);
    show_warning(ui, id);
}

fn show_encoder(ui: &MainWindow) {
    let name = wivrn_config::encoder();
    let index = ENCODERS.iter().position(|e| *e == name).unwrap_or(0);
    let logic = ui.global::<StreamingLogic>();
    logic.set_encoder_index(index as i32);
    logic.set_encoder_key(ENCODERS[index].into());
}

pub fn choose_encoder(name: &str) -> Result<(), String> {
    let result = wivrn_config::set_encoder(name, &encoder_device(name));
    if name == X264 && wivrn_config::net().bit10 {
        let _ = wivrn_config::set_bit10(false);
    }
    result
}

fn encoder_picked(ui: &MainWindow, index: i32) {
    let name = ENCODERS.get(index as usize).copied().unwrap_or("auto");
    let logic = ui.global::<StreamingLogic>();
    match choose_encoder(name) {
        Ok(()) => {
            logic.set_status(Default::default());
            restart_hint(ui);
        }
        Err(err) => logic.set_status(err.into()),
    }
    show_encoder(ui);
    show_net(ui);
}

fn show_net(ui: &MainWindow) {
    let current = wivrn_config::net();
    let logic = ui.global::<StreamingLogic>();
    let port = current.port.to_string();
    let warn = if current.port == wivrn_config::default_port() {
        String::new()
    } else {
        i18n::tr("streaming_net_port_warn").replace("{port}", &port)
    };
    logic.set_net_bit10(current.bit10);
    logic.set_net_bit10_possible(wivrn_config::encoder() != X264);
    logic.set_net_tcp_only(current.tcp_only);
    logic.set_net_hostname(current.hostname.into());
    logic.set_net_hostname_placeholder(net::hostname().into());
    logic.set_net_manual(current.manual);
    logic.set_net_port(i32::from(current.port));
    logic.set_net_ip(if current.manual { net::local_ip() } else { String::new() }.into());
    logic.set_net_port_warn(warn.into());
}

pub fn scan_openvr(ui: &MainWindow) {
    if OPENVR_SCANNING.swap(true, Ordering::SeqCst) {
        return;
    }
    ui.global::<StreamingLogic>().set_openvr_scanning(true);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let layers = openvr_compat::candidates();
        OPENVR_SCANNING.store(false, Ordering::SeqCst);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            *lock_choices() = openvr_choices(layers);
            ui.global::<StreamingLogic>().set_openvr_scanning(false);
            show_openvr(&ui);
        });
    });
}

pub fn openvr_choices(layers: Vec<Layer>) -> Vec<Choice> {
    let mut choices = vec![Choice::Default];
    choices.extend(layers.into_iter().map(Choice::Layer));
    choices.push(Choice::Custom);
    choices.push(Choice::Disabled);
    choices
}

pub fn openvr_index(choices: &[Choice], mode: &CompatMode) -> usize {
    choices
    .iter()
    .position(|choice| match (mode, choice) {
        (CompatMode::Default, Choice::Default) | (CompatMode::Disabled, Choice::Disabled) => true,
        (CompatMode::Path(path), Choice::Layer(layer)) => layer.path == *path,
        _ => false,
    })
    .or_else(|| choices.iter().position(|choice| matches!((mode, choice), (CompatMode::Path(_), Choice::Custom))))
    .unwrap_or(0)
}

pub fn show_openvr(ui: &MainWindow) {
    let mode = wivrn_config::compat_mode();
    if let CompatMode::Path(path) = &mode
        && !lock_choices().iter().any(|choice| matches!(choice, Choice::Layer(layer) if layer.path == *path))
        {
            settings::set(OPENVR_CUSTOM_KEY, path);
        }
    let custom = settings::get(OPENVR_CUSTOM_KEY).unwrap_or_default();
    let choices = lock_choices().clone();
    let index = openvr_index(&choices, &mode);
    let labels: Vec<SharedString> = choices.iter().map(|choice| openvr_label(choice, &custom).into()).collect();
    let selected = choices.get(index).cloned().unwrap_or(Choice::Default);
    let logic = ui.global::<StreamingLogic>();
    logic.set_openvr_labels(ModelRc::new(VecModel::from(labels)));
    logic.set_openvr_index(index as i32);
    logic.set_openvr_hint(openvr_hint(&selected, &custom).into());
    logic.set_openvr_active(openvr_active(&mode).into());
    logic.set_openvr_warn(openvr_warn(&mode).into());
}

pub fn openvr_label(choice: &Choice, custom: &str) -> String {
    match choice {
        Choice::Default => i18n::tr("streaming_openvr_default"),
        Choice::Layer(layer) => {
            let mut text = format!("{} — {}", layer.label, layer.path);
            if !layer.autodetect {
                text.push_str(&format!(" · {}", i18n::tr("streaming_openvr_outside")));
            }
            if !layer.complete {
                text.push_str(&format!(" · ⚠ {}", i18n::tr("streaming_openvr_incomplete")));
            }
            text
        }
        Choice::Custom if custom.is_empty() => i18n::tr("streaming_openvr_custom"),
        Choice::Custom => format!("{} ({custom})", i18n::tr("streaming_openvr_custom")),
        Choice::Disabled => i18n::tr("streaming_openvr_off"),
    }
}

fn openvr_hint(choice: &Choice, custom: &str) -> String {
    match choice {
        Choice::Default => {
            let auto = openvr_compat::autodetect_path();
            let shown = if auto.is_empty() { i18n::tr("streaming_openvr_default_none") } else { auto };
            i18n::tr("streaming_openvr_default_tip").replace("{path}", &shown)
        }
        Choice::Layer(layer) if layer.autodetect => layer.path.clone(),
        Choice::Layer(_) => i18n::tr("streaming_openvr_outside_tip"),
        Choice::Custom if custom.is_empty() => i18n::tr("streaming_openvr_custom_tip"),
        Choice::Custom => custom.to_string(),
        Choice::Disabled => i18n::tr("streaming_openvr_off_tip"),
    }
}

fn openvr_active(mode: &CompatMode) -> String {
    match mode {
        CompatMode::Default => {
            let auto = openvr_compat::autodetect_path();
            let shown = if auto.is_empty() { i18n::tr("streaming_openvr_default_none") } else { auto };
            i18n::tr("streaming_openvr_active_default").replace("{path}", &shown)
        }
        CompatMode::Disabled => i18n::tr("streaming_openvr_active_off"),
        CompatMode::Path(path) => i18n::tr("streaming_openvr_active").replace("{path}", path),
    }
}

fn openvr_warn(mode: &CompatMode) -> String {
    match mode {
        CompatMode::Path(path) if !openvr_compat::looks_like(Path::new(path)) => i18n::tr("streaming_openvr_active_broken"),
        _ => String::new(),
    }
}

fn openvr_picked(ui: &MainWindow, index: i32) {
    let choice = lock_choices().get(index as usize).cloned();
    let mode = match choice {
        Some(Choice::Default) | None => CompatMode::Default,
        Some(Choice::Layer(layer)) => CompatMode::Path(layer.path),
        Some(Choice::Disabled) => CompatMode::Disabled,
        Some(Choice::Custom) => {
            pick_custom(ui);
            return;
        }
    };
    openvr_saved(ui, wivrn_config::set_compat_mode(&mode));
}

fn pick_custom(ui: &MainWindow) {
    let weak = ui.as_weak();
    let title = i18n::tr("streaming_openvr_custom_pick");
    std::thread::spawn(move || {
        let picked = rfd::FileDialog::new().set_title(title).pick_folder();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let Some(folder) = picked else {
                show_openvr(&ui);
                return;
            };
            let path = openvr_compat::normalize(&folder);
            let text = path.display().to_string();
            if openvr_compat::looks_like(&path) {
                save_custom(&ui, &text);
                return;
            }
            let question = i18n::tr("streaming_openvr_custom_invalid")
            .replace("{path}", &text)
            .replace("{file}", &path.join(openvr_compat::lib_file()).display().to_string());
            *lock_pending() = text;
            let logic = ui.global::<StreamingLogic>();
            logic.set_openvr_ask_text(question.into());
            logic.set_openvr_ask_open(true);
        });
    });
}

fn save_custom(ui: &MainWindow, path: &str) {
    settings::set(OPENVR_CUSTOM_KEY, path);
    openvr_saved(ui, wivrn_config::set_compat_mode(&CompatMode::Path(path.to_string())));
}

fn openvr_saved(ui: &MainWindow, result: Result<(), String>) {
    let logic = ui.global::<StreamingLogic>();
    match result {
        Ok(()) => {
            logic.set_status(Default::default());
            restart_hint(ui);
        }
        Err(err) => logic.set_status(err.into()),
    }
    show_openvr(ui);
}

fn net_saved(ui: &MainWindow, result: Result<(), String>) {
    let logic = ui.global::<StreamingLogic>();
    match result {
        Ok(()) => {
            logic.set_status(Default::default());
            restart_hint(ui);
        }
        Err(err) => logic.set_status(err.into()),
    }
    show_net(ui);
}

fn encoder_device(name: &str) -> String {
    if name != VAAPI {
        return String::new();
    }
    gpu::render_node_for_id(&settings::get(GPU_KEY).unwrap_or_default())
}

fn restart_hint(ui: &MainWindow) {
    let running = dashboard::is_running();
    let dashboard_logic = ui.global::<DashboardLogic>();
    dashboard_logic.set_server_running(running);
    if running {
        dashboard_logic.set_wivrn_restart_needed(true);
    }
}
