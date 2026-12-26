use crate::logic::controls::uinput;
use crate::logic::controls::xrbinder::{foreign, layer};
use crate::logic::dashboard::session::{self, Link};
use crate::logic::performance::root::Failure;
use crate::logic::system::i18n;
use crate::logic::system::shell::{self, run, run_ok};
use crate::logic::tools::status::{self, Source};
use crate::logic::tools::{catalog, launch};
use crate::tabs::optional_parts::{self, HOTAS};
use crate::{ControlsLogic, ControlsToolsLogic, InstallLogic, MainWindow};
use slint::ComponentHandle;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::UNIX_EPOCH;

const MONADO: &str = "monado-service";
const KILOBYTE: u64 = 1024;

static LOOKING: AtomicBool = AtomicBool::new(false);

struct Found {
    installed: Option<bool>,
    hotas: bool,
    uinput: bool,
    steam_flatpak: bool,
    binder: bool,
    log: Option<String>,
    foreign: Vec<PathBuf>,
}

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<ControlsToolsLogic>();

    let weak = ui.as_weak();
    logic.on_show(move || {
        let Some(ui) = weak.upgrade() else { return; };
        if !ui.global::<InstallLogic>().get_busy() {
            set_text(&ui, String::new());
        }
        refresh(&ui);
    });

    let weak = ui.as_weak();
    logic.on_tick(move || {
        let Some(ui) = weak.upgrade() else { return; };
        look(&ui, false);
    });

    let weak = ui.as_weak();
    logic.on_hotas_clicked(move || {
        let Some(ui) = weak.upgrade() else { return; };
        let logic = ui.global::<ControlsToolsLogic>();
        if !logic.get_hotas_installed() {
            optional_parts::install_hotas(&ui);
        } else if logic.get_hotas_running() {
            stop_hotas(&ui);
        } else {
            start_hotas(&ui);
        }
    });

    logic.on_hotas_page(|| {
        if let Some(tool) = catalog::find(HOTAS) {
            shell::open_url(&tool.link);
        }
    });

    let weak = ui.as_weak();
    logic.on_fix_uinput(move || {
        let Some(ui) = weak.upgrade() else { return; };
        fix_uinput(&ui);
    });

    let weak = ui.as_weak();
    logic.on_rebuild(move || {
        let Some(ui) = weak.upgrade() else { return; };
        optional_parts::rebuild_binder(&ui);
    });

    logic.on_log_open(|| {
        shell::open_url(&layer::log().display().to_string());
    });

    logic.on_log_folder(|| {
        if let Some(folder) = layer::log().parent() {
            shell::open_url(&folder.display().to_string());
        }
    });

    let weak = ui.as_weak();
    logic.on_clean(move || {
        let Some(ui) = weak.upgrade() else { return; };
        clean(&ui);
    });
}

pub fn refresh(ui: &MainWindow) {
    look(ui, true);
}

fn look(ui: &MainWindow, all: bool) {
    if LOOKING.swap(true, Ordering::SeqCst) && !all {
        return;
    }
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let found = Found {
            installed: all.then(|| hotas_source().installed()),
            hotas: run_ok("pgrep", &["-x", HOTAS]),
            uinput: uinput::writable(),
            steam_flatpak: uinput::steam_is_flatpak(),
            binder: layer::running(),
            log: log_text(),
            foreign: foreign::find(),
        };
        LOOKING.store(false, Ordering::SeqCst);
        let _ = weak.upgrade_in_event_loop(move |ui| show(&ui, found));
    });
}

fn show(ui: &MainWindow, found: Found) {
    let logic = ui.global::<ControlsToolsLogic>();
    if let Some(installed) = found.installed {
        logic.set_hotas_installed(installed);
    }
    if found.hotas && !logic.get_hotas_running() {
        set_text(ui, String::new());
    }
    logic.set_hotas_running(found.hotas);
    logic.set_no_uinput(!found.uinput);
    logic.set_steam_flatpak(found.steam_flatpak);
    logic.set_binder_running(found.binder);
    logic.set_has_log(found.log.is_some());
    logic.set_log(found.log.unwrap_or_else(|| i18n::tr("ctools_log_none")).into());
    logic.set_foreign(found.foreign.iter().map(|path| short(path)).collect::<Vec<_>>().join("\n").into());
}

fn hotas_source() -> Source {
    catalog::find(HOTAS).map_or(Source::Missing, status::detect)
}

fn start_hotas(ui: &MainWindow) {
    let Some(tool) = catalog::find(HOTAS) else { return; };
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let key = if vr_ready() { launch::start(tool, &hotas_source()).err().unwrap_or("tools_started") } else { "ctools_hotas_no_headset" };
        let _ = weak.upgrade_in_event_loop(move |ui| set_text(&ui, i18n::tr(key).replace("{name}", &tool.name).replace("{cmd}", HOTAS)));
    });
}

fn vr_ready() -> bool {
    session::link() != Link::None || run_ok("pgrep", &["-x", MONADO])
}

fn stop_hotas(ui: &MainWindow) {
    set_text(ui, String::new());
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        run_ok("pkill", &["-x", HOTAS]);
        let _ = weak.upgrade_in_event_loop(|ui| look(&ui, false));
    });
}

fn fix_uinput(ui: &MainWindow) {
    ui.global::<ControlsToolsLogic>().set_fixing_uinput(true);
    set_text(ui, String::new());
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let text = match uinput::allow() {
            Ok(()) if uinput::writable() => i18n::tr("ctools_uinput_done"),
            Ok(()) => i18n::tr("ctools_uinput_login"),
            Err(Failure::Cancelled) => i18n::tr("perf_cancelled"),
            Err(Failure::NoPkexec) => i18n::tr("perf_no_pkexec"),
            Err(Failure::Message(err)) => i18n::tr("ctools_uinput_failed").replace("{err}", &err),
        };
        let _ = weak.upgrade_in_event_loop(move |ui| {
            ui.global::<ControlsToolsLogic>().set_fixing_uinput(false);
            set_text(&ui, text);
            look(&ui, false);
        });
    });
}

fn clean(ui: &MainWindow) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let mut lines = Vec::new();
        for path in foreign::find() {
            lines.push(match foreign::clean(&path) {
                Ok(Some(target)) => i18n::tr("ctools_cleaned").replace("{path}", &short(&target)),
                Ok(None) => i18n::tr("ctools_clean_system").replace("{path}", &short(&path)),
                Err(err) => i18n::tr("ctools_clean_failed").replace("{path}", &short(&path)).replace("{err}", &err.to_string()),
            });
        }
        let _ = weak.upgrade_in_event_loop(move |ui| {
            set_text(&ui, lines.join("\n"));
            refresh(&ui);
        });
    });
}

fn log_text() -> Option<String> {
    let meta = fs::metadata(layer::log()).ok().filter(|meta| meta.is_file())?;
    let seconds = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs();
    let when = run("date", &["-d", &format!("@{seconds}"), "+%d.%m.%Y|%H:%M"]);
    let today = run("date", &["+%d.%m.%Y"]);
    let (day, time) = when.trim().split_once('|')?;
    let day = if day == today.trim() { i18n::tr("ctools_today") } else { day.into() };
    let size = meta.len().div_ceil(KILOBYTE).to_string();
    Some(i18n::tr("ctools_log_when").replace("{day}", &day).replace("{time}", time).replace("{size}", &size))
}

fn short(path: &Path) -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    match path.strip_prefix(&home) {
        Ok(rest) if !home.is_empty() => format!("~/{}", rest.display()),
        _ => path.display().to_string(),
    }
}

fn set_text(ui: &MainWindow, text: String) {
    ui.global::<ControlsLogic>().set_setup_status(text.into());
}
