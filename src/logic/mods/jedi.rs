use crate::logic::games::launch_options::GAMEMODE;
use crate::logic::games::steam_config;
use crate::logic::mods::list::{State, Step};
use crate::logic::system::shell;
use crate::logic::tools::{catalog, install};
use std::fs;
use std::io;
use std::path::PathBuf;

pub const ACADEMY: &str = "6020";
pub const OUTCAST: &str = "6030";
pub const TOOL: &str = "jkxrl";

struct Game {
    launcher: &'static str,
    variable: &'static str,
    home: &'static str,
    module: &'static str,
}

pub fn is(appid: &str) -> bool {
    game(appid).is_some()
}

pub fn steps(appid: &str) -> Vec<Step> {
    let Some(game) = game(appid) else { return Vec::new(); };
    let installed = shell::find_in_path(game.launcher);
    let possible = installed || catalog::find(TOOL).is_some_and(|tool| !install::methods(tool).is_empty());
    let options = steam_config::launch_options(appid).is_some_and(|options| uses_launcher(&options, game.launcher));
    let package = if possible {
        Step::new(installed, "mods_step_jkxrl", &["tool:jkxrl"])
    } else {
        Step { key: "mods_step_jkxrl_arch", state: State::Problem, actions: &[] }
    };
    vec![package, Step::new(options, "mods_step_options", &["options"])]
}

pub fn in_use() -> Vec<&'static str> {
    [ACADEMY, OUTCAST]
    .into_iter()
    .filter(|appid| {
        let launcher = game(appid).map(|game| game.launcher).unwrap_or_default();
        steam_config::launch_options(appid).is_some_and(|options| uses_launcher(&options, launcher))
    })
    .collect()
}

pub fn options(appid: &str) -> Option<String> {
    let game = game(appid)?;
    Some(format!("cmd=(%command%); {}=\"$(dirname \"${{cmd[-1]}}\")\" {}", game.variable, game.launcher))
}

pub fn runs_mod(appid: &str, options: &str) -> bool {
    game(appid).is_some_and(|game| uses_launcher(options, game.launcher))
}

pub fn split_gamemode(appid: &str, options: &str) -> (bool, String) {
    let Some(game) = game(appid) else { return (false, options.into()); };
    let with = format!("{GAMEMODE} {}", game.launcher);
    (options.contains(&with), options.replace(&with, game.launcher))
}

pub fn add_gamemode(appid: &str, options: &str) -> String {
    let Some((game, at)) = game(appid).and_then(|game| options.rfind(game.launcher).map(|at| (game, at))) else { return options.into(); };
    format!("{}{GAMEMODE} {}", &options[..at], &options[at..]).replace(&format!("{GAMEMODE} {GAMEMODE} {}", game.launcher), &format!("{GAMEMODE} {}", game.launcher))
}

pub fn home(appid: &str) -> Option<PathBuf> {
    let home = std::env::var("HOME").unwrap_or_default();
    let data = std::env::var("XDG_DATA_HOME").ok().filter(|dir| !dir.is_empty()).map_or_else(|| PathBuf::from(home).join(".local/share"), PathBuf::from);
    Some(data.join(game(appid)?.home))
}

pub fn is_runtime(name: &str) -> bool {
    [ACADEMY, OUTCAST].iter().filter_map(|appid| game(appid)).any(|game| name == game.module) || (name.starts_with("z_vr_") && name.ends_with(".pk3"))
}

pub fn remove_runtime(appid: &str) -> io::Result<()> {
    let Some(base) = home(appid).map(|home| home.join("base")).filter(|dir| dir.is_dir()) else { return Ok(()); };
    for entry in fs::read_dir(base)?.flatten() {
        if is_runtime(&entry.file_name().to_string_lossy()) {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

fn uses_launcher(options: &str, launcher: &str) -> bool {
    options.split(|char: char| !char.is_ascii_alphanumeric() && char != '-').any(|word| word == launcher)
}

fn game(appid: &str) -> Option<Game> {
    match appid {
        ACADEMY => Some(Game { launcher: "jkxr-jka", variable: "JKXR_JKA_GAMEDATA", home: "openjk", module: "jagamex86_64.so" }),
        OUTCAST => Some(Game { launcher: "jkxr-jko", variable: "JKXR_JKO_GAMEDATA", home: "openjo", module: "jospgamex86_64.so" }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_like_in_the_guide() {
        let options = options(ACADEMY).unwrap_or_default();
        assert_eq!(options, r#"cmd=(%command%); JKXR_JKA_GAMEDATA="$(dirname "${cmd[-1]}")" jkxr-jka"#);
        assert!(uses_launcher(&options, "jkxr-jka"));
        assert!(!uses_launcher(&options, "jkxr-jko"));
        assert!(!uses_launcher("mangohud %command%", "jkxr-jka"));
    }

    #[test]
    fn gamemode_goes_before_the_launcher() {
        let plain = options(OUTCAST).unwrap_or_default();
        let with = add_gamemode(OUTCAST, &plain);
        assert!(with.ends_with("\" gamemoderun jkxr-jko"));
        assert_eq!(add_gamemode(OUTCAST, &with), with);
        assert_eq!(split_gamemode(OUTCAST, &with), (true, plain.clone()));
        assert_eq!(split_gamemode(OUTCAST, &plain), (false, plain));
        assert!(runs_mod(OUTCAST, &with));
        assert!(!runs_mod(ACADEMY, &with));
    }

    #[test]
    fn only_files_of_the_mod() {
        assert!(is_runtime("z_vr_assets_base.pk3"));
        assert!(is_runtime("jagamex86_64.so"));
        assert!(!is_runtime("my_map.pk3"));
        assert!(!is_runtime("openjk_sp.cfg"));
    }
}
