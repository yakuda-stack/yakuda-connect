use crate::cli::host;
use crate::cli::screen::{bold, dim, green, interactive, red, row, say, yellow, yes};
use crate::logic::autostart::apps::{self, Rule};
use crate::logic::autostart::remote::{self, Order};
use crate::logic::config::settings;
use crate::logic::config::wivrn_config::{self, CompatMode};
use crate::logic::dashboard;
use crate::logic::install::wivrn_flatpak_only;
use crate::logic::system::i18n::tr;
use crate::logic::system::{gpu, openvr_compat, shell};
use crate::tabs::streaming_tab::{self, GPU_KEY};

pub fn status(_: Option<&str>) -> i32 {
    let running = dashboard::is_running();
    row("WiVRn", &if running { green(&format!("● {}", tr("cli_server_on"))) } else { red(&format!("○ {}", tr("cli_server_off"))) });
    row("OpenVR", &openvr());
    row("Encoder", &wivrn_config::encoder());
    row(&tr("streaming_gpu"), &graphics_card());
    row("Autostart", &autostart(running));
    0
}

pub fn toggle(_: Option<&str>) -> i32 {
    let done = if dashboard::is_running() { stop() } else { start() };
    i32::from(!done)
}

pub fn close_programs(_: Option<&str>) -> i32 {
    let count = remote::ask_all(Order::Stop).unwrap_or(0);
    say(format!("{} {}", green("✓"), tr("cli_killapps_done").replace("{count}", &count.to_string())));
    say(dim(&tr("cli_killapps_hint")));
    0
}

pub fn rearm(_: Option<&str>) -> i32 {
    if !dashboard::is_running() {
        say(yellow(&tr("cli_pairing_no_server")));
        return 1;
    }
    let watched = remote::ask_all(Order::Reset).is_some() || host::launch(true);
    if !watched {
        say(red(&tr("cli_watch_failed")));
        return 1;
    }
    say(waiting_text());
    0
}

pub fn offer_restart() {
    if !dashboard::is_running() {
        say(dim(&tr("cli_next_start")));
    } else if interactive() && yes(&tr("cli_restart_ask")) {
        if stop() {
            start();
        }
    } else {
        say(yellow(&tr("cli_restart_hint")));
    }
}

fn start() -> bool {
    if !shell::find_in_path("wivrn-server") && !wivrn_flatpak_only() {
        say(red(&tr("cli_no_server_binary")));
        return false;
    }
    if !host::wait_gone() || !host::launch(false) {
        say(red(&tr("cli_start_failed")));
        if let Some(path) = dashboard::log_path() {
            say(dim(&tr("cli_see_log").replace("{path}", &path)));
        }
        return false;
    }
    say(green(&format!("● {}", tr("cli_server_started"))));
    if has_programs() {
        say(waiting_text());
    }
    true
}

fn stop() -> bool {
    say(tr("cli_server_stopping"));
    if let Some(count) = remote::ask_all(Order::Stop).filter(|count| *count > 0) {
        say(tr("cli_killapps_done").replace("{count}", &count.to_string()));
    }
    if !dashboard::stop() {
        say(red(&tr("dashboard_stop_failed")));
        return false;
    }
    host::wait_gone();
    say(format!("{} {}", red("○"), tr("cli_server_stopped")));
    true
}

fn openvr() -> String {
    match wivrn_config::compat_mode() {
        CompatMode::Default => format!("{}  {}", tr("streaming_openvr_default"), dim(&openvr_compat::autodetect_path())),
        CompatMode::Disabled => tr("streaming_openvr_off"),
        CompatMode::Path(path) => path,
    }
}

fn graphics_card() -> String {
    let id = settings::get(GPU_KEY).unwrap_or_default();
    if id.is_empty() {
        return tr("streaming_gpu_auto");
    }
    gpu::detect().iter().find(|gpu| gpu.id == id).map_or_else(|| tr("streaming_gpu_missing").replace("{id}", &id), streaming_tab::gpu_label)
}

fn autostart(server: bool) -> String {
    if !has_programs() {
        return dim(&tr("cli_autostart_none_short"));
    }
    match remote::ask_all(Order::Count) {
        Some(count) if count > 0 => green(&tr("cli_autostart_running").replace("{count}", &count.to_string())),
        Some(_) if server => yellow(&tr("cli_autostart_waiting")),
        None if server => tr("cli_autostart_idle"),
        _ => dim(&tr("cli_autostart_with_server")),
    }
}

fn waiting_text() -> String {
    if has_programs() { tr("cli_autostart_armed") } else { dim(&tr("cli_autostart_none")) }
}

fn has_programs() -> bool {
    apps::load().iter().any(|app| app.enabled && !app.cmd.trim().is_empty()) || apps::load_rules().iter().any(Rule::armed)
}

pub fn title(key: &str) {
    say(bold(&tr(key)));
}
