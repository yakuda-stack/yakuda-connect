use crate::logic::config::settings;
use crate::logic::games::backup::{self, Backup, Reason};
use crate::logic::games::{appinfo, my_games, scan, shortcuts};
use crate::logic::mods::list;
use crate::logic::mods::snapshot::{self, Snapshot};
use crate::logic::system::shell;
use crate::logic::tools::steam;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

const NAME: &str = "name";
const SILENT: &str = "backup_gone_silent";
const KEEP: usize = 2;
const MAX_AGE: &str = "30 days ago";

pub enum Entry {
    Game(Backup),
    Mod { snapshot: Snapshot, locked: bool },
}

impl Entry {
    pub fn id(&self) -> &str {
        match self {
            Entry::Game(backup) => &backup.id,
            Entry::Mod { snapshot, .. } => &snapshot.id,
        }
    }

    pub fn bytes(&self) -> u64 {
        match self {
            Entry::Game(backup) => backup.bytes,
            Entry::Mod { snapshot, .. } => snapshot.bytes,
        }
    }

    pub fn is_mod(&self) -> bool {
        matches!(self, Entry::Mod { .. })
    }

    pub fn locked(&self) -> bool {
        matches!(self, Entry::Mod { locked: true, .. })
    }

    fn by_hand(&self) -> bool {
        match self {
            Entry::Game(backup) => matches!(backup.reason, Reason::Manual),
            Entry::Mod { snapshot, .. } => snapshot.reason == snapshot::Reason::Manual,
        }
    }
}

pub struct Group {
    pub appid: String,
    pub name: Option<String>,
    pub installed: bool,
    pub entries: Vec<Entry>,
}

impl Group {
    pub fn newest(&self) -> &str {
        self.entries.iter().map(Entry::id).max().unwrap_or_default()
    }
}

pub fn all() -> Vec<Group> {
    let installed = installed();
    let mut groups: Vec<Group> = appids()
    .into_iter()
    .map(|appid| Group { name: None, installed: installed.contains_key(&appid), entries: entries(&appid, installed.contains_key(&appid)), appid })
    .filter(|group| !group.entries.is_empty())
    .collect();
    let mut names = known_names(installed);
    let unknown: HashSet<String> = groups.iter().map(|group| group.appid.clone()).filter(|appid| !names.contains_key(appid) && saved_name(appid).is_none()).collect();
    if !unknown.is_empty() {
        names.extend(appinfo::names(&unknown));
    }
    for group in &mut groups {
        group.name = names.remove(&group.appid).or_else(|| saved_name(&group.appid));
    }
    groups.sort_by_key(|group| (group.installed, group.name.as_ref().unwrap_or(&group.appid).to_lowercase()));
    groups
}

pub fn gone() -> Vec<Group> {
    if steam::missing_library().is_some() || steam::installed_games().is_empty() {
        return Vec::new();
    }
    let groups = all();
    let known = silent();
    let kept = still_silent(&known, &groups);
    if kept != known {
        save_silent(&kept);
    }
    groups.into_iter().filter(|group| !group.installed && !kept.contains_key(&group.appid)).collect()
}

pub fn stop_asking(appid: &str, newest: &str) {
    let mut known = silent();
    known.insert(appid.into(), newest.into());
    save_silent(&known);
}

fn silent() -> HashMap<String, String> {
    settings::get(SILENT).and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

fn save_silent(known: &HashMap<String, String>) {
    settings::set(SILENT, &serde_json::to_string(known).unwrap_or_default());
}

fn still_silent(known: &HashMap<String, String>, groups: &[Group]) -> HashMap<String, String> {
    let same = |appid: &str, newest: &str| groups.iter().any(|group| group.appid == appid && !group.installed && group.newest() <= newest);
    known.iter().filter(|(appid, newest)| same(appid, newest)).map(|(appid, newest)| (appid.clone(), newest.clone())).collect()
}

pub fn folder(appid: &str, is_mod: bool, id: &str) -> Option<PathBuf> {
    if is_mod { snapshot::folder(appid, id) } else { backup::folder(appid, id) }
}

pub fn remove(appid: &str, only: Option<(bool, &str)>) -> (usize, bool) {
    let installed = installed().contains_key(appid);
    let chosen: Vec<Entry> = entries(appid, installed)
    .into_iter()
    .filter(|entry| !entry.locked() && only.is_none_or(|(is_mod, id)| entry.is_mod() == is_mod && entry.id() == id))
    .collect();
    let removed = chosen.iter().filter(|entry| remove_one(appid, entry)).count();
    if entries(appid, installed).is_empty() {
        for dir in [backup::root(), snapshot::root()].map(|root| root.join(appid)) {
            let _ = fs::remove_file(dir.join(NAME));
            let _ = fs::remove_dir(dir);
        }
    }
    (removed, !chosen.is_empty() && removed == chosen.len())
}

pub fn remove_old() {
    let limit = shell::run("date", &["-d", MAX_AGE, "+%Y-%m-%d_%H-%M-%S"]).trim().to_string();
    if limit.is_empty() {
        return;
    }
    for appid in appids() {
        let entries = entries(&appid, true);
        for entry in outdated(&entries, &limit) {
            remove_one(&appid, entry);
        }
    }
}

fn outdated<'a>(entries: &'a [Entry], limit: &str) -> Vec<&'a Entry> {
    [false, true]
    .into_iter()
    .flat_map(|is_mod| {
        let mut same: Vec<&Entry> = entries.iter().filter(|entry| entry.is_mod() == is_mod).collect();
        same.sort_by(|a, b| b.id().cmp(a.id()));
        same.into_iter().skip(KEEP).filter(|entry| entry.id() < limit && !entry.locked() && !entry.by_hand())
    })
    .collect()
}

pub fn remember_name(dir: &Path, appid: &str) {
    if let Some(name) = known_names(installed()).remove(appid) {
        let _ = fs::write(dir.join(NAME), name);
    }
}

fn remove_one(appid: &str, entry: &Entry) -> bool {
    match entry {
        Entry::Game(backup) => backup::remove(appid, &backup.id).is_ok(),
        Entry::Mod { snapshot, .. } => {
            if snapshot::before(appid).as_deref() == Some(&snapshot.id) {
                snapshot::forget_mod(appid);
            }
            snapshot::delete(appid, &snapshot.id).is_ok()
        }
    }
}

fn entries(appid: &str, installed: bool) -> Vec<Entry> {
    let before = snapshot::before(appid).filter(|_| installed);
    let snapshots = snapshot::list(appid).into_iter().map(|snapshot| Entry::Mod { locked: before.as_ref() == Some(&snapshot.id), snapshot });
    let mut entries: Vec<Entry> = snapshots.chain(backup::list(appid).into_iter().map(Entry::Game)).collect();
    entries.sort_by(|a, b| (b.locked(), b.id()).cmp(&(a.locked(), a.id())));
    entries
}

fn appids() -> BTreeSet<String> {
    [backup::root(), snapshot::root()]
    .iter()
    .filter_map(|root| fs::read_dir(root).ok())
    .flat_map(|entries| entries.flatten().filter(|entry| entry.path().is_dir()).map(|entry| entry.file_name().to_string_lossy().to_string()))
    .collect()
}

fn installed() -> HashMap<String, String> {
    let steam = steam::installed_games();
    let added = shortcuts::all().into_iter().map(|game| (game.appid, game.name));
    let own = my_games::own().into_iter().map(|game| (game.id, game.name));
    steam.into_iter().chain(added).chain(own).collect()
}

fn known_names(installed: HashMap<String, String>) -> HashMap<String, String> {
    let mut names: HashMap<String, String> = scan::saved().into_iter().map(|game| (game.appid, game.name)).collect();
    names.extend(list::mods().iter().map(|entry| (entry.appid.to_string(), entry.name.to_string())));
    names.extend(installed);
    names
}

fn saved_name(appid: &str) -> Option<String> {
    [backup::root(), snapshot::root()].iter().find_map(|root| fs::read_to_string(root.join(appid).join(NAME)).ok()).map(|name| name.trim().to_string()).filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(id: &str, reason: Reason) -> Entry {
        Entry::Game(Backup { id: id.into(), reason, proton: String::new(), files: 1, bytes: 1 })
    }

    #[test]
    fn asks_again_after_a_new_install() {
        let group = |installed, id| [Group { appid: "6020".into(), name: None, installed, entries: vec![game(id, Reason::Change)] }];
        let known = HashMap::from([("6020".to_string(), "2026-10-05_10-00-00".to_string())]);
        assert_eq!(still_silent(&known, &group(false, "2026-10-05_10-00-00")), known);
        assert!(still_silent(&known, &group(true, "2026-10-05_10-00-00")).is_empty());
        assert!(still_silent(&known, &group(false, "2026-12-24_10-00-00")).is_empty());
        assert!(still_silent(&known, &[]).is_empty());
    }

    #[test]
    fn keeps_two_and_everything_made_by_hand() {
        let entries = [
            game("2026-12-20_10-00-00", Reason::Change),
            game("2026-10-05_10-00-00", Reason::Change),
            game("2026-10-04_10-00-00", Reason::Manual),
            game("2026-10-03_10-00-00", Reason::Change),
            game("2026-10-02_10-00-00", Reason::Restore),
        ];
        let old = |entries: &[Entry], limit| outdated(entries, limit).iter().map(|entry| entry.id().to_string()).collect::<Vec<_>>();
        assert_eq!(old(&entries, "2026-11-24_10-00-00"), ["2026-10-03_10-00-00", "2026-10-02_10-00-00"]);
        assert!(old(&entries[..2], "2026-11-24_10-00-00").is_empty());
        assert!(old(&entries, "2026-10-01_00-00-00").is_empty());
    }
}
