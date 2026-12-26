use crate::logic::profiles::lock;
use crate::logic::tools::osc_query::{self, Program, State};
use crate::{MainWindow, OscProgram, OscQueryLogic};
use slint::{ComponentHandle, ModelRc, VecModel};

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<OscQueryLogic>();

    let weak = ui.as_weak();
    logic.on_refresh(move || {
        let Some(ui) = weak.upgrade() else { return; };
        show(&ui, &[]);
    });

    let weak = ui.as_weak();
    logic.on_fix(move || {
        let Some(ui) = weak.upgrade() else { return; };
        fix(&ui);
    });
}

fn show(ui: &MainWindow, failed: &[(&str, String)]) {
    let rows: Vec<OscProgram> = osc_query::programs().iter().map(|program| row(program, failed)).collect();
    let logic = ui.global::<OscQueryLogic>();
    logic.set_possible(rows.iter().any(|row| row.state == 2));
    logic.set_programs(ModelRc::new(VecModel::from(rows)));
}

fn row(program: &Program, failed: &[(&str, String)]) -> OscProgram {
    let error = failed.iter().find(|(name, _)| *name == program.name).map(|(_, err)| err.clone());
    let (state, detail) = match error.map_or_else(|| program.state(), State::Broken) {
        State::Missing => (0, String::new()),
        State::On => (1, String::new()),
        State::Off => (2, String::new()),
        State::Broken(err) => (3, err),
    };
    OscProgram { name: program.name.into(), state, detail: detail.into() }
}

fn fix(ui: &MainWindow) {
    if lock::active() {
        return;
    }
    let mut failed = Vec::new();
    let mut changed = false;
    for program in osc_query::programs().iter().filter(|program| program.state() == State::Off) {
        match program.turn_on() {
            Ok(()) => changed = true,
            Err(err) => failed.push((program.name, err)),
        }
    }
    let logic = ui.global::<OscQueryLogic>();
    logic.set_changed(changed || logic.get_changed());
    show(ui, &failed);
}
