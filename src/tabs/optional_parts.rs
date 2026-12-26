use crate::logic::config::settings;
use crate::logic::controls::xrbinder;
use crate::logic::system::{i18n, log};
use crate::logic::tools::status::Source;
use crate::logic::tools::{catalog, status, updates};
use crate::tabs::{controls_tools, install_tab, tools_tab};
use crate::{ControlsLogic, InstallLogic, MainWindow, OptionalRow};
use slint::{ComponentHandle, Model, ModelRc, VecModel};

const XRBINDER: &str = "xrbinder";
pub const HOTAS: &str = "xr-hotas";
const PARTS: [(&str, &str, &str); 2] = [(XRBINDER, "xrBinder", "optional_xrbinder_desc"), (HOTAS, "XR HOTAS", "optional_hotas_desc")];

#[derive(Clone, Default)]
struct Found {
    installed: bool,
    version: String,
    new_version: String,
}

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<InstallLogic>();
    show(ui, vec![Found::default(); PARTS.len()]);
    refresh(ui);

    let weak = ui.as_weak();
    logic.on_optional_toggled(move |key, on| {
        let Some(ui) = weak.upgrade() else { return; };
        settings::set(&setting(&key), if on { "true" } else { "false" });
        let rows = ui.global::<InstallLogic>().get_optional_parts();
        for (index, mut row) in rows.iter().enumerate().filter(|(_, row)| row.key == key) {
            row.wanted = on;
            rows.set_row_data(index, row);
        }
    });

    let weak = ui.as_weak();
    logic.on_optional_remove(move |key| {
        let Some(ui) = weak.upgrade() else { return; };
        if key == XRBINDER { remove_binder(&ui) } else { remove_hotas(&ui) }
    });

    let weak = ui.as_weak();
    logic.on_optional_update(move |key| {
        let Some(ui) = weak.upgrade() else { return; };
        if key == XRBINDER { update_binder(&ui) } else { update_hotas(&ui) }
    });

    let weak = ui.as_weak();
    ui.global::<ControlsLogic>().on_install_binder(move || {
        let Some(ui) = weak.upgrade() else { return; };
        install_binder(&ui, false);
    });
}

pub fn refresh(ui: &MainWindow) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let mut found = vec![find_binder(), find_hotas()];
        let shown = found.clone();
        let _ = weak.upgrade_in_event_loop(move |ui| show(&ui, shown));
        if !updates::enabled() || found.iter().all(|part| part.version.is_empty()) {
            return;
        }
        let Some(latest) = xrbinder::prebuilt::latest() else { return; };
        for (part, (key, _, _)) in found.iter_mut().zip(PARTS) {
            if !part.version.is_empty() && part.version != latest && !updates::is_off(key) {
                part.new_version = latest.clone();
            }
        }
        let _ = weak.upgrade_in_event_loop(move |ui| show(&ui, found));
    });
}

fn find_binder() -> Found {
    let installed = xrbinder::ready();
    let version = if installed { xrbinder::prebuilt::version().unwrap_or_default() } else { String::new() };
    Found { installed, version, new_version: String::new() }
}

fn find_hotas() -> Found {
    let source = catalog::find(HOTAS).map_or(Source::Missing, status::detect);
    let installed = source.installed();
    let version = if let Source::Tarball(version) = source { version } else { String::new() };
    Found { installed, version, new_version: String::new() }
}

pub fn pending(ui: &MainWindow) -> bool {
    [XRBINDER, HOTAS].iter().any(|key| missing(ui, key))
}

pub fn install_wanted(ui: &MainWindow) {
    if missing(ui, XRBINDER) {
        install_binder(ui, true);
    } else if missing(ui, HOTAS) {
        install_hotas(ui);
    }
}

pub fn remove_all(ui: &MainWindow) {
    let binder = installed(ui, XRBINDER);
    set_busy(ui, true);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let result = if binder { xrbinder::remove() } else { Ok(()) };
        let _ = weak.upgrade_in_event_loop(move |ui| {
            note_error("xrBinder", &result);
            let hotas = installed(&ui, HOTAS).then(|| tools_tab::remove_for(&ui, HOTAS, set_text, all_removed));
            match hotas {
                Some(Ok(())) => {}
                Some(Err(err)) => all_removed(&ui, Err(err)),
                None => all_removed(&ui, Ok(())),
            }
        });
    });
}

fn all_removed(ui: &MainWindow, result: Result<(), String>) {
    note_error("XR HOTAS", &result);
    let only_optional = pending_removal(ui) && !ui.global::<InstallLogic>().get_components().iter().any(|row| row.installed);
    set_busy(ui, false);
    refresh(ui);
    controls_tools::refresh(ui);
    if only_optional {
        set_text(ui, i18n::tr("optional_all_removed"));
    } else {
        install_tab::remove_components(ui);
    }
}

fn pending_removal(ui: &MainWindow) -> bool {
    PARTS.iter().any(|(key, _, _)| installed(ui, key))
}

fn note_error(name: &str, result: &Result<(), String>) {
    if let Err(err) = result {
        log::warn(format!("{name} not removed: {err}"));
    }
}

fn show(ui: &MainWindow, found: Vec<Found>) {
    let rows: Vec<OptionalRow> = PARTS
    .iter()
    .zip(found)
    .map(|((key, name, desc), part)| OptionalRow {
        key: (*key).into(),
        name: (*name).into(),
        desc: i18n::tr(desc).into(),
        installed: part.installed,
        version: part.version.into(),
        new_version: part.new_version.into(),
        wanted: settings::get(&setting(key)).as_deref() != Some("false"),
        needed: *key == XRBINDER,
    })
    .collect();
    ui.global::<InstallLogic>().set_optional_parts(ModelRc::new(VecModel::from(rows)));
}

fn setting(key: &str) -> String {
    format!("optional_{key}")
}

fn installed(ui: &MainWindow, key: &str) -> bool {
    ui.global::<InstallLogic>().get_optional_parts().iter().any(|row| row.key == key && row.installed)
}

fn missing(ui: &MainWindow, key: &str) -> bool {
    ui.global::<InstallLogic>().get_optional_parts().iter().any(|row| row.key == key && row.wanted && !row.installed)
}

pub fn rebuild_binder(ui: &MainWindow) {
    set_busy(ui, true);
    set_text(ui, i18n::tr("xrbinder_installing"));
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let result = xrbinder::rebuild();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            set_busy(&ui, false);
            refresh(&ui);
            set_text(&ui, result.err().unwrap_or_else(|| i18n::tr("ctools_rebuilt")));
        });
    });
}

fn install_binder(ui: &MainWindow, then_hotas: bool) {
    set_busy(ui, true);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let report = |text: String| {
            let _ = weak.upgrade_in_event_loop(move |ui| set_text(&ui, text));
        };
        let result = xrbinder::install(&report);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            set_busy(&ui, false);
            refresh(&ui);
            match result {
                Ok(()) => {
                    set_text(&ui, i18n::tr("tools_install_done").replace("{name}", "xrBinder"));
                    let controls = ui.global::<ControlsLogic>();
                    if controls.get_locked() {
                        controls.invoke_show();
                    }
                    if then_hotas && missing(&ui, HOTAS) {
                        install_hotas(&ui);
                    }
                }
                Err(err) => set_text(&ui, err),
            }
        });
    });
}

fn update_binder(ui: &MainWindow) {
    set_busy(ui, true);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let report = |text: String| {
            let _ = weak.upgrade_in_event_loop(move |ui| set_text(&ui, text));
        };
        let result = xrbinder::update(&report);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            set_busy(&ui, false);
            refresh(&ui);
            set_text(&ui, result.err().unwrap_or_else(|| i18n::tr("optional_updated").replace("{name}", "xrBinder")));
        });
    });
}

fn update_hotas(ui: &MainWindow) {
    match tools_tab::update_for(ui, HOTAS, set_text, hotas_updated) {
        Ok(()) => set_busy(ui, true),
        Err(text) => set_text(ui, text),
    }
}

fn hotas_updated(ui: &MainWindow, result: Result<(), String>) {
    hotas_finished(ui, result, "optional_updated");
}

fn remove_binder(ui: &MainWindow) {
    set_busy(ui, true);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let result = xrbinder::remove();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            set_busy(&ui, false);
            refresh(&ui);
            set_text(&ui, result.err().unwrap_or_else(|| i18n::tr("xrbinder_removed")));
        });
    });
}

pub fn install_hotas(ui: &MainWindow) {
    match tools_tab::install_for(ui, HOTAS, 0, set_text, hotas_installed_now) {
        Ok(()) => {
            set_busy(ui, true);
            set_text(ui, i18n::tr("optional_hotas_installing"));
        }
        Err(text) => set_text(ui, text),
    }
}

fn remove_hotas(ui: &MainWindow) {
    match tools_tab::remove_for(ui, HOTAS, set_text, hotas_removed) {
        Ok(()) => set_busy(ui, true),
        Err(text) => set_text(ui, text),
    }
}

fn hotas_installed_now(ui: &MainWindow, result: Result<(), String>) {
    hotas_finished(ui, result, "tools_install_done");
}

fn hotas_removed(ui: &MainWindow, result: Result<(), String>) {
    hotas_finished(ui, result, "optional_hotas_removed");
}

fn hotas_finished(ui: &MainWindow, result: Result<(), String>, done: &str) {
    set_busy(ui, false);
    refresh(ui);
    controls_tools::refresh(ui);
    set_text(ui, result.err().unwrap_or_else(|| i18n::tr(done).replace("{name}", "XR HOTAS")));
}

fn set_busy(ui: &MainWindow, busy: bool) {
    ui.global::<InstallLogic>().set_busy(busy);
}

fn set_text(ui: &MainWindow, text: String) {
    ui.global::<InstallLogic>().set_status(text.as_str().into());
    ui.global::<ControlsLogic>().set_setup_status(text.into());
}
