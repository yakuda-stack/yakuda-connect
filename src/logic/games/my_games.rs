use crate::logic::games::scan::Game;
use crate::logic::games::shortcuts;
use crate::logic::system::shell;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

const DIR: &str = ".config/yakuda-connect-rust";
const FILE: &str = "my_games.json";
const COVERS: &str = "covers";
const COMMAND: &str = "%command%";
const OWN_ID: &str = "own-";
pub const COVER_TYPES: [&str; 3] = ["png", "jpg", "jpeg"];

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct OwnGame {
    pub id: String,
    pub name: String,
    pub exe: PathBuf,
    pub options: String,
    pub cover: Option<PathBuf>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct MyGames {
    favorites: Vec<String>,
    steam: Vec<String>,
    own: Vec<OwnGame>,
    hidden: Vec<String>,
}

pub struct Entry {
    pub name: String,
    pub exe: PathBuf,
    pub options: String,
    pub cover: Option<PathBuf>,
}

impl Entry {
    pub fn check(name: &str, exe: &str, options: &str, cover: &str) -> Result<Entry, &'static str> {
        let (name, exe, cover) = (name.trim(), full_path(exe), full_path(cover));
        if name.is_empty() {
            return Err("games_add_no_name");
        }
        if exe.as_os_str().is_empty() {
            return Err("games_add_no_exe");
        }
        if !exe.is_absolute() || !exe.is_file() {
            return Err("games_add_exe_missing");
        }
        let picture = cover.extension().is_some_and(|ending| COVER_TYPES.contains(&ending.to_string_lossy().to_lowercase().as_str()));
        if !cover.as_os_str().is_empty() && !(picture && cover.is_file()) {
            return Err("games_add_bad_cover");
        }
        Ok(Entry { name: name.into(), exe, options: options.trim().into(), cover: Some(cover).filter(|cover| !cover.as_os_str().is_empty()) })
    }

    pub fn is_windows(&self) -> bool {
        self.exe.extension().is_some_and(|ending| ["exe", "bat", "msi"].iter().any(|windows| ending.eq_ignore_ascii_case(windows)))
    }

    pub fn is_runnable(&self) -> bool {
        fs::metadata(&self.exe).is_ok_and(|meta| meta.permissions().mode() & 0o111 != 0)
    }
}

pub fn favorites() -> Vec<String> {
    load().unwrap_or_default().favorites
}

pub fn toggle_favorite(id: &str) -> bool {
    change(|games| {
        if games.favorites.iter().any(|favorite| favorite == id) {
            games.favorites.retain(|favorite| favorite != id);
        } else {
            games.favorites.push(id.into());
        }
    })
}

pub fn hidden() -> Vec<String> {
    load().unwrap_or_default().hidden
}

pub fn set_hidden(id: &str, hide: bool) -> bool {
    change(|games| {
        games.hidden.retain(|hidden| hidden != id);
        if hide {
            games.hidden.push(id.into());
        }
    })
}

pub fn from_steam() -> Vec<String> {
    load().unwrap_or_default().steam
}

pub fn add_from_steam(appid: &str) -> bool {
    change(|games| {
        if !games.steam.iter().any(|known| known == appid) {
            games.steam.push(appid.into());
        }
    })
}

pub fn own() -> Vec<OwnGame> {
    load().unwrap_or_default().own
}

pub fn is_own(id: &str) -> bool {
    id.starts_with(OWN_ID)
}

pub fn add_own(entry: &Entry) -> io::Result<Game> {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let id = format!("{OWN_ID}{stamp}");
    let cover = entry.cover.as_deref().map(|cover| store_cover(&id, cover)).transpose()?;
    let own = OwnGame { id: id.clone(), name: entry.name.clone(), exe: entry.exe.clone(), options: entry.options.clone(), cover };
    if !change(|games| games.own.push(own.clone())) {
        delete_cover(&own);
        return Err(io::Error::other("not saved"));
    }
    Ok(Game { appid: id, name: own.name })
}

pub fn remove(id: &str) -> bool {
    let old = own().into_iter().find(|game| game.id == id);
    let removed = change(|games| {
        games.favorites.retain(|favorite| favorite != id);
        games.steam.retain(|appid| appid != id);
        games.own.retain(|game| game.id != id);
        games.hidden.retain(|hidden| hidden != id);
    });
    if let Some(old) = old.filter(|_| removed) {
        delete_cover(&old);
    }
    removed
}

pub fn start(id: &str) -> Result<(), &'static str> {
    let game = own().into_iter().find(|game| game.id == id).ok_or("games_own_start_failed")?;
    if !game.exe.is_file() {
        return Err("games_add_exe_missing");
    }
    let mut child = Command::new("sh")
    .arg("-c")
    .arg(command(&game))
    .current_dir(game.exe.parent().unwrap_or(Path::new("/")))
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .process_group(0)
    .spawn()
    .map_err(|_| "games_own_start_failed")?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

pub fn steam_shortcuts() -> Vec<Game> {
    let added = from_steam();
    shortcuts::all().into_iter().filter(|game| added.contains(&game.appid)).map(|game| Game { appid: game.appid, name: game.name }).collect()
}

fn command(game: &OwnGame) -> String {
    let exe = shell::quote(&game.exe.to_string_lossy());
    if game.options.contains(COMMAND) {
        game.options.replace(COMMAND, &exe)
    } else {
        format!("{exe} {}", game.options).trim_end().into()
    }
}

fn full_path(text: &str) -> PathBuf {
    let text = text.trim();
    match text.strip_prefix("~/") {
        Some(rest) => home().join(rest),
        None => text.into(),
    }
}

fn store_cover(id: &str, cover: &Path) -> io::Result<PathBuf> {
    let dir = home().join(DIR).join(COVERS);
    fs::create_dir_all(&dir)?;
    let target = dir.join(id).with_extension(cover.extension().unwrap_or_default().to_string_lossy().to_lowercase());
    fs::copy(cover, &target)?;
    Ok(target)
}

fn delete_cover(game: &OwnGame) {
    if let Some(cover) = game.cover.as_ref().filter(|cover| cover.starts_with(home().join(DIR).join(COVERS))) {
        let _ = fs::remove_file(cover);
    }
}

fn change(edit: impl FnOnce(&mut MyGames)) -> bool {
    let Ok(mut games) = load() else { return false; };
    edit(&mut games);
    save(&games).is_ok()
}

fn load() -> io::Result<MyGames> {
    match fs::read_to_string(home().join(DIR).join(FILE)) {
        Ok(text) => Ok(serde_json::from_str(&text)?),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(MyGames::default()),
        Err(err) => Err(err),
    }
}

fn save(games: &MyGames) -> io::Result<()> {
    let dir = home().join(DIR);
    let part = dir.join(format!("{FILE}.part"));
    fs::create_dir_all(&dir)?;
    fs::write(&part, serde_json::to_string_pretty(games)?)?;
    fs::rename(part, dir.join(FILE))
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_command() {
        let line = |options: &str| command(&OwnGame { exe: "/a b/it's".into(), options: options.into(), ..OwnGame::default() });
        assert_eq!(line(""), r"'/a b/it'\''s'");
        assert_eq!(line("-vrmode openxr"), r"'/a b/it'\''s' -vrmode openxr");
        assert_eq!(line("FOO=1 mangohud %command% -x"), r"FOO=1 mangohud '/a b/it'\''s' -x");
    }

    #[test]
    fn input_is_checked() {
        let error = |name, exe, cover| Entry::check(name, exe, "", cover).err();
        assert_eq!(error(" ", "/bin/sh", ""), Some("games_add_no_name"));
        assert_eq!(error("x", " ", ""), Some("games_add_no_exe"));
        assert_eq!(error("x", "/nope", ""), Some("games_add_exe_missing"));
        assert_eq!(error("x", "sh", ""), Some("games_add_exe_missing"));
        assert_eq!(error("x", "/bin/sh", "/bin/sh"), Some("games_add_bad_cover"));
        let entry = Entry::check(" x ", "/bin/sh", " -a ", "").unwrap_or_else(|err| panic!("{err}"));
        assert_eq!((entry.name.as_str(), entry.options.as_str(), entry.is_runnable(), entry.is_windows()), ("x", "-a", true, false));
    }
}
