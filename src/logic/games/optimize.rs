use crate::logic::games::launch_options::{self, Choice, GAMEMODE};
use crate::logic::games::prefix::Prefix;
use crate::logic::games::proton::Proton;
use crate::logic::games::{gamemode, my_games, recommended, shortcuts, steam_config};
use crate::logic::mods::jedi;

pub struct Plan {
    pub proton: &'static str,
    pub proton_set: bool,
    pub proton_installed: bool,
    pub missing: Vec<&'static str>,
}

impl Plan {
    pub fn done(&self) -> bool {
        self.proton_set && self.missing.is_empty()
    }
}

pub fn plan(appid: &str, vendor: &str, installed: &[Proton]) -> Option<Plan> {
    if my_games::is_own(appid) || jedi::is(appid) || (shortcuts::is_shortcut(appid) && !shortcuts::is_windows(appid)) {
        return None;
    }
    let build = recommended::picks(appid).first()?.build;
    let found = build.find(installed);
    let mut choices = launch_options::choices(appid, vendor);
    launch_options::parse(&steam_config::launch_options(appid)?, &mut choices);
    let active = steam_config::proton(appid);
    Some(Plan {
        proton: &build.name,
        proton_set: found.is_some_and(|proton| Some(&proton.id) == active.as_ref()),
        proton_installed: found.is_some(),
        missing: choices.iter().filter(|choice| !choice.on && wanted(choice)).map(|choice| choice.toggle.key.as_str()).collect(),
    })
}

pub fn is_older(appid: &str, installed: &[Proton]) -> bool {
    let best = recommended::picks(appid).first().and_then(|pick| pick.build.find(installed));
    best.is_some_and(|proton| Prefix::find(appid).is_some_and(|prefix| prefix.is_newer_than(proton)))
}

pub fn apply(appid: &str, vendor: &str, installed: &[Proton]) -> bool {
    let Some(options) = steam_config::launch_options(appid) else { return false; };
    let mut choices = launch_options::choices(appid, vendor);
    let custom = launch_options::parse(&options, &mut choices);
    if choices.iter().any(|choice| !choice.on && wanted(choice)) {
        choices.iter_mut().for_each(|choice| choice.on |= wanted(choice));
        if !steam_config::set_launch_options(appid, &launch_options::compose(&choices, &custom)) {
            return false;
        }
    }
    let best = recommended::picks(appid).first().and_then(|pick| pick.build.find(installed));
    best.is_some_and(|proton| steam_config::proton(appid).as_ref() == Some(&proton.id) || steam_config::set_proton(appid, Some(&proton.id)))
}

pub fn wanted(choice: &Choice) -> bool {
    choice.recommended && (choice.toggle.arg != GAMEMODE || gamemode::installed())
}
