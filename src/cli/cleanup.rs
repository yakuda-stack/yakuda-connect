use crate::cli::screen::{ask, bold, dim, green, interactive, is_no, is_yes, red, say, yellow, yes, yes_unless_no};
use crate::cli::server::title;
use crate::logic::games::leftovers::{self, Found, Game, Problem, size_text};
use crate::logic::profiles::lock;
use crate::logic::system::i18n::tr;
use crate::logic::tools::steam;
use std::thread;
use std::time::{Duration, Instant};

const LIST: &str = "list";
const STEAM_TIMEOUT: Duration = Duration::from_secs(30);

pub fn run(value: Option<&str>) -> i32 {
    if let Some(value) = value.filter(|value| !value.eq_ignore_ascii_case(LIST)) {
        say(red(&tr("cli_bad_choice").replace("{value}", value)));
        return 1;
    }
    let locked = lock::active();
    let only_list = value.is_some() || locked || !interactive();
    title("cleanup_title");
    if locked {
        say(yellow(&tr("lock_blocked")));
    }
    if !only_list && !close_steam() {
        say(tr("cleanup_aborted"));
        return 1;
    }
    say(dim(&tr("cleanup_searching")));
    let result = leftovers::find().and_then(|found| if only_list { show(&found); Ok(()) } else { clean(&found) });
    let Err(problem) = result else {
        return 0;
    };
    explain(&problem);
    1
}

fn show(found: &Found) {
    if nothing(found) {
        return;
    }
    for game in &found.games {
        say(format!("  • {}", line(game)));
    }
    if !found.shaders.is_empty() {
        say("");
        say(shaders_text(found));
    }
}

fn clean(found: &Found) -> Result<(), Problem> {
    if nothing(found) {
        return Ok(());
    }
    let mut freed = 0;
    let mut finished = true;
    if !found.games.is_empty() {
        say(yellow(&tr("cleanup_warning")));
        finished = ask_games(&found.games, &mut freed)?;
    }
    if finished && !found.shaders.is_empty() {
        say("");
        say(shaders_text(found));
        if yes_unless_no(&tr("cleanup_shaders_ask")) == Some(true) {
            let (bytes, failed) = leftovers::delete_shaders(&found.shaders)?;
            freed += bytes;
            if failed > 0 {
                say(red(&tr("cleanup_shaders_failed").replace("{count}", &failed.to_string())));
            }
        }
    }
    say("");
    say(bold(&tr("cleanup_freed").replace("{size}", &size_text(freed))));
    Ok(())
}

fn nothing(found: &Found) -> bool {
    if found.skipped > 0 {
        say(dim(&tr("cleanup_foreign_skipped").replace("{count}", &found.skipped.to_string())));
    }
    if found.games.is_empty() && found.shaders.is_empty() {
        say(green(&format!("✔ {}", tr("cleanup_nothing"))));
        return true;
    }
    if !found.games.is_empty() {
        let total = found.games.iter().map(|game| game.bytes).sum();
        say("");
        say(tr("cleanup_found").replace("{count}", &found.games.len().to_string()).replace("{size}", &size_text(total)));
    }
    false
}

fn ask_games(games: &[Game], freed: &mut u64) -> Result<bool, Problem> {
    for (index, game) in games.iter().enumerate() {
        say("");
        say(format!("[{}/{}] {}", index + 1, games.len(), line(game)));
        loop {
            let answer = ask(&format!("  {}", tr("cleanup_choice"))).map_or("q".to_string(), |answer| answer.to_lowercase());
            if answer == "q" {
                return Ok(false);
            }
            if answer == "a" {
                delete_all(&games[index..], freed)?;
                return Ok(true);
            }
            if is_no(&answer) {
                say(dim(&format!("  {}", tr("cleanup_kept"))));
                break;
            }
            if is_yes(&answer) {
                let Some(backup) = ask_backup(game) else {
                    return Ok(false);
                };
                *freed += delete(game, backup)?;
                break;
            }
        }
    }
    Ok(true)
}

fn delete_all(games: &[Game], freed: &mut u64) -> Result<(), Problem> {
    say("");
    for game in games {
        say(format!("  • {}", line(game)));
    }
    say("");
    let Some(backup) = yes_unless_no(&tr("cleanup_backup_all_ask")) else {
        return Ok(());
    };
    let total = size_text(games.iter().map(|game| game.bytes).sum());
    if !yes(&bold(&tr("cleanup_all_confirm").replace("{count}", &games.len().to_string()).replace("{size}", &total))) {
        say(tr("cleanup_kept_all"));
        return Ok(());
    }
    for game in games {
        say(bold(&game.title()));
        let wanted = backup && leftovers::saves(game).map_or(true, |(files, _)| files > 0);
        *freed += delete(game, wanted)?;
    }
    Ok(())
}

fn ask_backup(game: &Game) -> Option<bool> {
    let question = match leftovers::saves(game) {
        Ok((0, _)) => {
            say(dim(&format!("  {}", tr("cleanup_no_saves"))));
            return Some(false);
        }
        Ok((files, bytes)) => tr("cleanup_backup_ask").replace("{count}", &files.to_string()).replace("{size}", &size_text(bytes)),
        Err(_) => tr("cleanup_backup_ask").replace("{count}", "?").replace("{size}", "?"),
    };
    yes_unless_no(&format!("  {question}"))
}

fn delete(game: &Game, backup: bool) -> Result<u64, Problem> {
    if backup {
        match leftovers::save(game) {
            Ok(path) => say(green(&format!("  ✔ {}", tr("cleanup_backup_done").replace("{path}", &path.display().to_string())))),
            Err(err) => {
                say(red(&format!("  ✖ {}", tr("cleanup_backup_failed").replace("{error}", &err.to_string()))));
                return Ok(0);
            }
        }
    }
    match leftovers::delete(game) {
        Ok(()) => {
            say(green(&format!("  ✔ {}", tr("cleanup_deleted").replace("{size}", &size_text(game.bytes)))));
            Ok(game.bytes)
        }
        Err(Problem::Missing(dirs)) => Err(Problem::Missing(dirs)),
        Err(problem) => {
            explain(&problem);
            Ok(0)
        }
    }
}

fn explain(problem: &Problem) {
    match problem {
        Problem::Installed => say(yellow(&format!("  {}", tr("cleanup_reinstalled")))),
        Problem::Failed(err) => say(red(&format!("  ✖ {}", tr("cleanup_delete_failed").replace("{error}", err)))),
        Problem::Missing(dirs) => {
            say(red(&tr("cleanup_library_missing")));
            for dir in dirs {
                say(format!("  • {}", dir.display()));
            }
            say(tr("cleanup_library_hint"));
        }
    }
}

fn close_steam() -> bool {
    if !steam::running() {
        return true;
    }
    say(yellow(&tr("cleanup_steam_running")));
    if !yes(&tr("cleanup_steam_close")) || steam::shutdown().is_err() {
        return false;
    }
    say(dim(&tr("cleanup_steam_waiting")));
    let deadline = Instant::now() + STEAM_TIMEOUT;
    while Instant::now() < deadline {
        thread::sleep(Duration::from_secs(1));
        if !steam::running() {
            return true;
        }
    }
    say(red(&tr("cleanup_steam_timeout")));
    false
}

fn line(game: &Game) -> String {
    format!("{}   {}   {}", bold(&game.title()), size_text(game.bytes), dim(&game.used()))
}

fn shaders_text(found: &Found) -> String {
    tr("cleanup_shaders_found").replace("{count}", &found.shaders.len().to_string()).replace("{size}", &size_text(leftovers::size_of(&found.shaders)))
}
