use crate::logic::audio::auto;
use crate::logic::autostart::apps::{self, App, Rule};
use crate::logic::autostart::{icon_find, tool_match};
use crate::logic::config::settings;
use crate::logic::design::color::Rgb;
use crate::logic::design::palette::Role;
use crate::logic::design::{state, themes};
use crate::logic::games::my_games;
use crate::logic::system::i18n;
use crate::logic::tools::steam;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

const DIR: &str = ".config/yakuda-connect/config";
const SWITCHES: [(&str, bool, &str); 6] = [
    ("start_server_with_app", false, "dashboard_start_with_app"),
    ("stop_server_with_app", true, "dashboard_stop_with_app"),
    ("autostart_external_server", true, "dashboard_autostart_external"),
    ("stop_apps_on_disconnect", true, "dashboard_autostart_stop_disconnect"),
    ("restart_server_on_poweroff", true, "dashboard_autostart_restart_poweroff"),
    (auto::RETURN_KEY, true, "audio_return_label"),
];
const SHOWN: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Apps,
    Rules,
    Design,
    Games,
    Switches,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Design {
    theme: String,
    colors: Vec<(Role, Rgb)>,
    background: String,
    opacity: Option<i32>,
}

#[derive(Default)]
pub struct Offer {
    apps: Vec<App>,
    rules: Vec<Rule>,
    design: Option<Design>,
    design_wanted: bool,
    hidden: Vec<String>,
    added: Vec<String>,
    switches: Vec<(&'static str, bool)>,
    switches_wanted: bool,
}

impl Offer {
    pub fn parts(&self) -> Vec<(Part, usize, bool)> {
        let games = self.hidden.len() + self.added.len();
        let all = [
            (Part::Apps, self.apps.len(), true),
            (Part::Rules, self.rules.len(), true),
            (Part::Design, usize::from(self.design.is_some()), self.design_wanted),
            (Part::Games, games, true),
            (Part::Switches, self.switches.len(), self.switches_wanted),
        ];
        all.into_iter().filter(|(_, count, _)| *count > 0).collect()
    }

    pub fn details(&self, part: Part) -> String {
        match part {
            Part::Apps => shortened(self.apps.iter().map(app_name).collect()),
            Part::Rules => shortened(self.rules.iter().map(|rule| rule.name.clone()).collect()),
            Part::Design => self.design.as_ref().map(|design| themes::find(&design.theme).name()).unwrap_or_default(),
            Part::Games => {
                let games = steam::installed_games();
                let name = |appid: &String| games.iter().find(|(id, _)| id == appid).map_or_else(|| appid.clone(), |(_, name)| name.clone());
                shortened(self.hidden.iter().chain(&self.added).map(name).collect())
            }
            Part::Switches => shortened(self.switches.iter().filter_map(switch_name).collect()),
        }
    }

    pub fn take_over(&self, parts: &[Part]) -> Result<(), String> {
        for part in parts {
            match part {
                Part::Apps => {
                    let mut list = apps::load();
                    list.extend(self.apps.iter().map(with_own_icon));
                    apps::save(&list)?;
                }
                Part::Rules => {
                    let mut list = apps::load_rules();
                    let first = list.iter().map(|rule| rule.id).max().unwrap_or(0).max(Rule::new().id) + 1;
                    let new = self.rules.iter().zip(first..);
                    list.extend(new.map(|(rule, id)| Rule { id, apps: rule.apps.iter().map(with_own_icon).collect(), ..rule.clone() }));
                    apps::save_rules(&list)?;
                }
                Part::Design => {
                    if let Some(design) = &self.design {
                        design.apply();
                    }
                }
                Part::Games => {
                    let hidden = self.hidden.iter().all(|appid| my_games::set_hidden(appid, true));
                    let added = self.added.iter().all(|appid| my_games::add_from_steam(appid));
                    if !hidden || !added {
                        return Err("my_games.json".into());
                    }
                }
                Part::Switches => {
                    for (key, on) in &self.switches {
                        settings::set(key, if *on { "true" } else { "false" });
                    }
                }
            }
        }
        Ok(())
    }
}

impl Design {
    fn parse(data: &Value) -> Option<Design> {
        let theme = data["theme"].as_str().unwrap_or(themes::DEFAULT).to_string();
        let color = |role: &Role| Some((*role, Rgb::parse(data["colors"][role.key()].as_str()?)?));
        let design = Design {
            theme,
            colors: Role::ALL.iter().filter_map(color).collect(),
            background: data["background"].as_str().filter(|path| Path::new(path).is_file()).unwrap_or_default().into(),
            opacity: data["card_opacity"].as_i64().map(|percent| percent as i32).filter(|percent| *percent < 100),
        };
        (design != Design { theme: themes::DEFAULT.into(), ..Design::default() }).then_some(design)
    }

    fn is_current(&self) -> bool {
        state::theme().key == self.theme
        && state::background_file() == self.background
        && self.opacity.is_none_or(|percent| state::opacity() == percent)
        && self.colors.iter().all(|(role, color)| state::color(*role) == *color)
    }

    fn apply(&self) {
        state::set_theme(&self.theme);
        for (role, color) in &self.colors {
            state::set_color(*role, *color);
        }
        if !self.background.is_empty() {
            state::set_background(&self.background);
        }
        if let Some(percent) = self.opacity {
            state::set_opacity(percent);
        }
    }
}

pub fn offer() -> Offer {
    let config = read("config.json");
    let design = Design::parse(&read("theme.json")).filter(|design| !design.is_current());
    let (known_apps, known_rules) = (apps::load(), apps::load_rules());
    let (hidden, added) = (my_games::hidden(), my_games::from_steam());
    let differs = |key: &str, standard: bool, on: bool| settings::get(key).map_or(standard, |value| value == "true") != on;
    let switches: Vec<(&str, bool)> = SWITCHES
        .iter()
        .filter_map(|(key, standard, _)| Some((*key, *standard, config[*key].as_bool()?)))
        .filter(|(key, standard, on)| differs(key, *standard, *on))
        .map(|(key, _, on)| (key, on))
        .collect();
    Offer {
        apps: new_apps(&config, &known_apps),
        rules: rules(&config).into_iter().filter(|rule| !known_rules.iter().any(|known| known.name == rule.name && known.triggers == rule.triggers)).collect(),
        design_wanted: state::is_untouched(),
        design,
        hidden: ids(&config["games_hidden"]).filter(|appid| !hidden.contains(appid)).collect(),
        added: ids(&config["games_manual_steam"]).filter(|appid| !added.contains(appid)).collect(),
        switches_wanted: switches.iter().all(|(key, _)| settings::get(key).is_none()),
        switches,
    }
}

pub fn is_set_up() -> bool {
    !apps::load().is_empty() || !apps::load_rules().is_empty() || !state::is_untouched() || !my_games::favorites().is_empty() || !my_games::own().is_empty()
}

fn app_name(app: &App) -> String {
    if app.name.is_empty() { tool_match::display_name(&app.cmd) } else { app.name.clone() }
}

fn switch_name((key, on): &(&'static str, bool)) -> Option<String> {
    let (_, _, label) = SWITCHES.iter().find(|(known, _, _)| known == key)?;
    Some(format!("{}: {}", i18n::tr(label), i18n::tr(if *on { "first_run_on" } else { "first_run_off" })))
}

fn shortened(mut names: Vec<String>) -> String {
    let more = names.len().saturating_sub(SHOWN);
    if more < 2 {
        return names.join(", ");
    }
    names.truncate(SHOWN);
    i18n::tr("first_run_more").replace("{names}", &names.join(", ")).replace("{n}", &more.to_string())
}

fn new_apps(config: &Value, known: &[App]) -> Vec<App> {
    let mut new: Vec<App> = Vec::new();
    for app in list(&config["autostart_apps"]).filter_map(app) {
        if !known.iter().chain(&new).any(|other| tool_match::same_program(&other.cmd, &app.cmd)) {
            new.push(app);
        }
    }
    new
}

fn rules(config: &Value) -> Vec<Rule> {
    let running = config["autostart_profiles_enabled"].as_bool().unwrap_or(false);
    list(&config["autostart_profiles"])
    .filter_map(|entry| {
        let trigger = entry["trigger"].as_str().unwrap_or_default().trim();
        let apps: Vec<App> = list(&entry["apps"]).filter_map(app).collect();
        if trigger.is_empty() || apps.is_empty() {
            return None;
        }
        Some(Rule {
            name: entry["name"].as_str().unwrap_or(trigger).into(),
            enabled: running && entry["enabled"].as_bool().unwrap_or(true),
            triggers: vec![trigger.into()],
            apps,
            stop_with: entry["stop_with"].as_bool().unwrap_or(true),
            ..Rule::default()
        })
    })
    .collect()
}

fn app(entry: &Value) -> Option<App> {
    let text = |key: &str| entry[key].as_str().unwrap_or_default().trim();
    if text("cmd").is_empty() {
        return None;
    }
    let kill = if entry["kill_on"].as_bool().unwrap_or(false) { text("kill") } else { "" };
    let mut app = App::default();
    app.set_all(text("name"), text("cmd"), entry["debug"].as_bool().unwrap_or(false), kill);
    app.icon = text("icon").into();
    Some(app)
}

fn with_own_icon(app: &App) -> App {
    let icon = Some(Path::new(&app.icon)).filter(|icon| icon.is_file()).and_then(|icon| icon_find::store(icon).ok());
    App { icon: icon.map(|icon| icon.display().to_string()).unwrap_or_default(), ..app.clone() }
}

fn list(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn ids(value: &Value) -> impl Iterator<Item = String> {
    list(value).filter_map(|id| id.as_str().map(str::to_string).or_else(|| id.as_u64().map(|id| id.to_string()))).filter(|id| !id.is_empty())
}

fn read(name: &str) -> Value {
    let file = PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(DIR).join(name);
    fs::read_to_string(file).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn python_programs_become_apps() {
        let entry = json!({"type": "CMD", "cmd": " vrcx --x ", "name": "VRCX", "kill_on": false, "kill": "pkill vrcx", "debug": true});
        let vrcx = app(&entry).unwrap_or_default();
        assert_eq!((vrcx.name.as_str(), vrcx.cmd.as_str(), vrcx.kill.as_str(), vrcx.debug, vrcx.enabled), ("VRCX", "vrcx --x", "", true, true));
        assert!(app(&json!({"cmd": "  "})).is_none() && app(&json!(5)).is_none());
    }

    #[test]
    fn known_programs_are_not_offered_again() {
        let config = json!({"autostart_apps": [{"cmd": "wayvr"}, {"cmd": "vrcx"}, {"cmd": "/usr/bin/vrcx"}]});
        let known = [App { cmd: "/usr/bin/wayvr".into(), ..App::default() }];
        let new: Vec<String> = new_apps(&config, &known).into_iter().map(|app| app.cmd).collect();
        assert_eq!(new, ["vrcx"]);
    }

    #[test]
    fn only_three_names_are_shown() {
        let names = |count: usize| (1..=count).map(|n| format!("App {n}")).collect::<Vec<_>>();
        assert_eq!(shortened(names(4)), "App 1, App 2, App 3, App 4");
        let five = shortened(names(5));
        assert!(five.contains("App 3") && !five.contains("App 4") && five.contains('2'));
    }

    #[test]
    fn python_profiles_become_rules() {
        let profile = |trigger: &str| json!({"name": "Chat", "trigger": trigger, "enabled": true, "stop_with": false, "apps": [{"cmd": "vrcx"}]});
        let mut config = json!({"autostart_profiles_enabled": true, "autostart_profiles": [profile("VRChat [AppId=438100]"), profile(""), 3]});
        let list = rules(&config);
        assert_eq!(list.len(), 1);
        assert_eq!((list[0].triggers[0].as_str(), list[0].enabled, list[0].stop_with), ("VRChat [AppId=438100]", true, false));
        config["autostart_profiles_enabled"] = json!(false);
        assert!(!rules(&config)[0].enabled);
    }

    #[test]
    fn the_python_standard_is_no_design() {
        assert!(Design::parse(&json!({"theme": "default", "colors": {}, "background": "", "card_opacity": 100})).is_none());
        assert!(Design::parse(&Value::Null).is_none());
        let design = Design::parse(&json!({"theme": "ocean", "colors": {"accent": "#ff0000", "text": "x"}, "background": "/nope.png", "card_opacity": 80})).unwrap_or_default();
        assert_eq!((design.theme.as_str(), design.colors.len(), design.background.as_str(), design.opacity), ("ocean", 1, "", Some(80)));
    }
}
