use crate::logic::system::i18n;
use crate::logic::tools::install::Method;
use crate::logic::tools::mirror::{self, Part};
use crate::tabs::tools_tab;
use crate::{InstallWay, MainWindow, MirrorLogic};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::sync::atomic::{AtomicBool, Ordering};

static CHECKING: AtomicBool = AtomicBool::new(false);

pub fn setup(ui: &MainWindow) {
    let weak = ui.as_weak();
    ui.global::<MirrorLogic>().on_toggle(move || {
        let Some(ui) = weak.upgrade() else { return; };
        toggle(&ui);
    });

    let weak = ui.as_weak();
    ui.global::<MirrorLogic>().on_install(move || {
        let Some(ui) = weak.upgrade() else { return; };
        if ui.global::<MirrorLogic>().get_program() == 0 { choose_way(&ui) } else { show_in_tools(&ui) }
    });

    let weak = ui.as_weak();
    ui.global::<MirrorLogic>().on_install_now(move || {
        let Some(ui) = weak.upgrade() else { return; };
        install(&ui);
    });

    let weak = ui.as_weak();
    ui.global::<MirrorLogic>().on_open_viewshot(move || {
        let Some(ui) = weak.upgrade() else { return; };
        let error = mirror::open_viewshot().err().map(i18n::tr).unwrap_or_default();
        ui.global::<MirrorLogic>().set_error(error.into());
    });

    let weak = ui.as_weak();
    ui.global::<MirrorLogic>().on_hide(move || {
        let Some(ui) = weak.upgrade() else { return; };
        mirror::hide();
        ui.global::<MirrorLogic>().set_help(false);
        refresh(&ui);
    });
}

fn show_in_tools(ui: &MainWindow) {
    ui.global::<MirrorLogic>().set_help(false);
    tools_tab::show_tool(ui, mirror::KEY);
}

fn choose_way(ui: &MainWindow) {
    let ways: Vec<InstallWay> = mirror::install_ways()
    .into_iter()
    .enumerate()
    .map(|(place, way)| {
        let aur = matches!(way.method, Method::Aur(_));
        InstallWay {
            index: way.index as i32,
            name: if aur { format!("{} (AUR)", way.method.label()) } else { way.method.label().to_string() }.into(),
            detail: i18n::tr(if aur { "mirror_way_aur" } else { "mirror_way_appimage" }).into(),
            aur,
            best: place == 0,
        }
    })
    .collect();
    if ways.is_empty() {
        show_in_tools(ui);
        return;
    }
    let logic = ui.global::<MirrorLogic>();
    logic.set_ways(ModelRc::new(VecModel::from(ways)));
    logic.set_way(0);
    logic.set_error("".into());
    logic.set_page(1);
}

fn install(ui: &MainWindow) {
    let logic = ui.global::<MirrorLogic>();
    let Some(way) = logic.get_ways().row_data(logic.get_way() as usize) else { return; };
    let text = if way.aur { i18n::tr("mirror_install_terminal") } else { i18n::tr("mirror_install_starting") };
    logic.set_error("".into());
    match tools_tab::install_for(ui, mirror::KEY, way.index, install_progress, installed) {
        Ok(()) => {
            install_progress(ui, text);
            logic.set_page(2);
        }
        Err(err) => logic.set_error(err.into()),
    }
}

fn install_progress(ui: &MainWindow, text: String) {
    let logic = ui.global::<MirrorLogic>();
    logic.set_install_share(percent(&text).unwrap_or(-1.0));
    logic.set_install_text(text.into());
}

fn percent(text: &str) -> Option<f32> {
    let before = text.split_once('%')?.0.trim_end();
    let digits = before.rsplit(|letter: char| !letter.is_ascii_digit()).next()?;
    digits.parse::<f32>().ok().map(|percent| percent / 100.0)
}

fn installed(ui: &MainWindow, result: Result<(), String>) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let state = mirror::state();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<MirrorLogic>();
            let error = result.err().or_else(|| (state.program == Part::Missing).then(|| i18n::tr("mirror_install_failed")));
            logic.set_error(error.unwrap_or_default().into());
            logic.set_page(0);
            show(&ui, state);
        });
    });
}

pub fn refresh(ui: &MainWindow) {
    if ui.global::<MirrorLogic>().get_busy() || CHECKING.swap(true, Ordering::SeqCst) {
        return;
    }
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let state = mirror::state();
        CHECKING.store(false, Ordering::SeqCst);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            if !ui.global::<MirrorLogic>().get_busy() {
                show(&ui, state);
            }
        });
    });
}

fn toggle(ui: &MainWindow) {
    let logic = ui.global::<MirrorLogic>();
    if logic.get_busy() {
        return;
    }
    logic.set_busy(true);
    logic.set_error("".into());
    let close = logic.get_open();
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let ready = close || mirror::state().ready();
        let result = if close {
            mirror::close()
        } else if ready {
            mirror::open()
        } else {
            Ok(())
        };
        let state = mirror::state();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<MirrorLogic>();
            logic.set_busy(false);
            logic.set_help(!ready);
            logic.set_error(result.err().map(i18n::tr).unwrap_or_default().into());
            show(&ui, state);
        });
    });
}

fn show(ui: &MainWindow, state: mirror::State) {
    let logic = ui.global::<MirrorLogic>();
    logic.set_shown(state.program != Part::Missing || !mirror::hidden());
    logic.set_program(level(state.program));
    logic.set_layer(level(state.layer));
    logic.set_open(state.open);
}

fn level(part: Part) -> i32 {
    match part {
        Part::Missing => 0,
        Part::Old => 1,
        Part::Ready => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_percent_from_the_progress_text() {
        assert_eq!(percent("LinuxVR-ViewShot wird geladen … 38 %"), Some(0.38));
        assert_eq!(percent("Lade …100 % von 61"), Some(1.0));
        assert_eq!(percent("12 MB"), None);
        assert_eq!(percent("%"), None);
    }
}
