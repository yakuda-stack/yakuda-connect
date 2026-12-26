use crate::logic::games::leftovers::{self, Found, Game, Problem, size_text};
use crate::logic::profiles::lock;
use crate::logic::system::i18n::tr;
use crate::logic::tools::steam;
use crate::widgets::game_settings::when_steam_closed;
use crate::{Leftover, LeftoversLogic, MainWindow};
use slint::{ComponentHandle, Model, ModelRc, VecModel, Weak};
use std::cell::{Cell, RefCell};

#[derive(Default)]
struct Outcome {
    freed: u64,
    saved: bool,
    errors: Vec<String>,
}

thread_local! {
    static FOUND: RefCell<Option<Found>> = const { RefCell::new(None) };
    static SHADER_BYTES: Cell<u64> = const { Cell::new(0) };
}

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<LeftoversLogic>();

    let weak = ui.as_weak();
    logic.on_show(move || {
        let Some(ui) = weak.upgrade() else { return; };
        show(&ui);
    });

    let weak = ui.as_weak();
    logic.on_choose(move |index, on| {
        let Some(ui) = weak.upgrade() else { return; };
        let rows = ui.global::<LeftoversLogic>().get_games();
        if let Some(row) = rows.row_data(index as usize) {
            rows.set_row_data(index as usize, Leftover { checked: on, ..row });
        }
        count(&ui);
    });

    let weak = ui.as_weak();
    logic.on_choose_all(move || {
        let Some(ui) = weak.upgrade() else { return; };
        let rows = ui.global::<LeftoversLogic>().get_games();
        let on = !rows.iter().all(|row| row.checked);
        for (index, row) in rows.iter().enumerate() {
            rows.set_row_data(index, Leftover { checked: on, ..row });
        }
        count(&ui);
    });

    let weak = ui.as_weak();
    logic.on_remove(move || {
        let Some(ui) = weak.upgrade() else { return; };
        remove(&ui);
    });
}

fn show(ui: &MainWindow) {
    let logic = ui.global::<LeftoversLogic>();
    logic.set_open(true);
    if logic.get_searching() || logic.get_busy() {
        return;
    }
    fill(ui, Vec::new());
    logic.set_backup(true);
    logic.set_finished(false);
    logic.set_failed(false);
    logic.set_searching(true);
    logic.set_status(tr("cleanup_searching").into());
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let found = leftovers::find();
        let shader_bytes = found.as_ref().map_or(0, |found| leftovers::size_of(&found.shaders));
        let running = steam::running();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            ui.global::<LeftoversLogic>().set_searching(false);
            ui.global::<LeftoversLogic>().set_steam_running(running);
            SHADER_BYTES.set(shader_bytes);
            match found {
                Ok(found) => list(&ui, found, shader_bytes),
                Err(problem) => finish(&ui, true, &explain(&problem)),
            }
        });
    });
}

fn list(ui: &MainWindow, found: Found, shader_bytes: u64) {
    let mut rows: Vec<Leftover> = found.games.iter().map(|game| Leftover {
        name: game.title().into(),
        info: format!("{} · {}", size_text(game.bytes), game.used()).into(),
        checked: false,
    }).collect();
    if !found.shaders.is_empty() {
        rows.push(Leftover {
            name: tr("leftovers_shaders").replace("{count}", &found.shaders.len().to_string()).into(),
            info: tr("leftovers_shaders_info").replace("{size}", &size_text(shader_bytes)).into(),
            checked: false,
        });
    }
    if rows.is_empty() {
        finish(ui, false, &format!("✔ {}", tr("cleanup_nothing")));
        return;
    }
    ui.global::<LeftoversLogic>().set_status("".into());
    fill(ui, rows);
    FOUND.set(Some(found));
}

fn fill(ui: &MainWindow, rows: Vec<Leftover>) {
    ui.global::<LeftoversLogic>().set_games(ModelRc::new(VecModel::from(rows)));
    count(ui);
}

fn count(ui: &MainWindow) {
    let logic = ui.global::<LeftoversLogic>();
    let rows = logic.get_games();
    let bytes: u64 = FOUND.with_borrow(|found| {
        let games = found.iter().flat_map(|found| &found.games).map(|game| game.bytes);
        rows.iter().zip(games.chain([SHADER_BYTES.get()])).filter(|(row, _)| row.checked).map(|(_, bytes)| bytes).sum()
    });
    let chosen = rows.iter().any(|row| row.checked);
    logic.set_selected(if chosen { tr("leftovers_selected").replace("{size}", &size_text(bytes)) } else { String::new() }.into());
}

fn remove(ui: &MainWindow) {
    let logic = ui.global::<LeftoversLogic>();
    if lock::active() || logic.get_busy() || logic.get_selected().is_empty() {
        return;
    }
    logic.set_busy(true);
    logic.set_failed(false);
    if !steam::running() {
        delete(ui, false);
        return;
    }
    logic.set_status(tr("cleanup_steam_waiting").into());
    when_steam_closed(ui, |ui, closed| {
        if closed {
            delete(ui, true);
        } else {
            let logic = ui.global::<LeftoversLogic>();
            logic.set_busy(false);
            logic.set_failed(true);
            logic.set_status(tr("cleanup_steam_timeout").into());
        }
    });
}

fn delete(ui: &MainWindow, start_steam: bool) {
    let logic = ui.global::<LeftoversLogic>();
    let Some(found) = FOUND.take() else {
        logic.set_busy(false);
        return;
    };
    let checked: Vec<bool> = logic.get_games().iter().map(|row| row.checked).collect();
    let backup = logic.get_backup();
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let outcome = work(&found, &checked, backup, &weak);
        if start_steam {
            let _ = steam::start();
        }
        let _ = weak.upgrade_in_event_loop(move |ui| {
            ui.global::<LeftoversLogic>().set_busy(false);
            let mut lines = vec![format!("✔ {}", tr("cleanup_freed").replace("{size}", &size_text(outcome.freed)))];
            if outcome.saved {
                lines.push(tr("leftovers_saved"));
            }
            let failed = !outcome.errors.is_empty();
            lines.extend(outcome.errors);
            finish(&ui, failed, &lines.join("\n"));
        });
    });
}

fn work(found: &Found, checked: &[bool], backup: bool, weak: &Weak<MainWindow>) -> Outcome {
    let mut outcome = Outcome::default();
    for (game, _) in found.games.iter().zip(checked).filter(|(_, on)| **on) {
        let title = game.title();
        let _ = weak.upgrade_in_event_loop(move |ui| ui.global::<LeftoversLogic>().set_status(format!("{title} …").into()));
        if let Err(err) = remove_game(game, backup, &mut outcome) {
            outcome.errors.push(format!("{}: {err}", game.title()));
        }
    }
    if checked.get(found.games.len()) == Some(&true) {
        match leftovers::delete_shaders(&found.shaders) {
            Ok((bytes, failed)) => {
                outcome.freed += bytes;
                if failed > 0 {
                    outcome.errors.push(tr("cleanup_shaders_failed").replace("{count}", &failed.to_string()));
                }
            }
            Err(problem) => outcome.errors.push(explain(&problem)),
        }
    }
    outcome
}

fn remove_game(game: &Game, backup: bool, outcome: &mut Outcome) -> Result<(), String> {
    if backup && leftovers::saves(game).map_or(true, |(files, _)| files > 0) {
        leftovers::save(game).map_err(|err| tr("cleanup_backup_failed").replace("{error}", &err.to_string()))?;
        outcome.saved = true;
    }
    leftovers::delete(game).map_err(|problem| explain(&problem))?;
    outcome.freed += game.bytes;
    Ok(())
}

fn finish(ui: &MainWindow, failed: bool, text: &str) {
    let logic = ui.global::<LeftoversLogic>();
    logic.set_failed(failed);
    logic.set_finished(true);
    logic.set_status(text.into());
}

fn explain(problem: &Problem) -> String {
    match problem {
        Problem::Installed => tr("cleanup_reinstalled"),
        Problem::Failed(err) => tr("cleanup_delete_failed").replace("{error}", err),
        Problem::Missing(dirs) => {
            let list: Vec<String> = dirs.iter().map(|dir| format!("• {}", dir.display())).collect();
            format!("{}\n{}\n{}", tr("cleanup_library_missing"), list.join("\n"), tr("cleanup_library_hint"))
        }
    }
}
