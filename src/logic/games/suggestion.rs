use crate::logic::games::games_list;
use crate::logic::games::launch_options::{self, Choice};
use crate::logic::games::recommended::Build;
use crate::logic::system::diagnose;
use crate::logic::system::relay::Submission;
use serde_json::{Map, Value, json};

const RATINGS: [(&str, &str); 3] = [("✅", "Runs well"), ("🟡", "Small problems"), ("❌", "Does not run")];
const MAX_OPTIONS: usize = 600;

pub struct Settings<'a> {
    pub appid: &'a str,
    pub name: &'a str,
    pub proton: &'a str,
    pub build: Option<&'a Build>,
    pub options: &'a str,
    pub choices: &'a [Choice],
    pub custom: &'a str,
}

pub fn submission(settings: &Settings, rating: usize) -> Submission {
    let (sign, rating) = RATINGS.get(rating).copied().unwrap_or(RATINGS[0]);
    let options: String = diagnose::redact(settings.options).chars().take(MAX_OPTIONS).collect();
    let options = if options.is_empty() { "–".to_string() } else { format!("`{}`", options.replace('`', "'")) };
    let on_steam = settings.appid.len() < 9;
    Submission {
        kind: "game_report",
        title: format!("{sign} {}", settings.name),
        text: format!("**{rating}**\n**Proton:** {}\n**Launch options:** {options}", settings.proton),
        link: if on_steam { format!("https://store.steampowered.com/app/{}", settings.appid) } else { String::new() },
        entry: entry(settings),
        hardware: true,
        logs: String::new(),
    }
}

fn entry(settings: &Settings) -> Value {
    let mut rules = Map::new();
    rules.insert("name".into(), settings.name.into());
    if let Some(build) = settings.build {
        let known = games_list::list().proton_default.iter().find(|pick| pick.build == build.key);
        let (tag, desc) = known.map_or(("", ""), |pick| (pick.tag.as_str(), pick.desc.as_str()));
        rules.insert("proton".into(), json!([{ "build": build.key, "tag": tag, "desc": desc }]));
    }
    let general = &games_list::list().launch_options;
    let on = || settings.choices.iter().filter(|choice| choice.on);
    let also: Vec<&str> = on().map(|choice| choice.toggle.arg.as_str()).filter(|arg| general.iter().any(|toggle| toggle.arg == *arg && !toggle.recommended)).collect();
    if !also.is_empty() {
        rules.insert("also_recommended".into(), also.into());
    }
    let special = on().filter(|choice| !general.iter().any(|toggle| toggle.arg == choice.toggle.arg)).map(|choice| (choice.toggle.key.clone(), choice.toggle.arg.clone()));
    let own = launch_options::single_args(settings.custom).into_iter().map(|arg| (diagnose::redact(&arg), diagnose::redact(&arg)));
    let options = toggles(special.chain(own));
    if !options.is_empty() {
        rules.insert("launch_options".into(), options.into());
    }
    json!({ settings.appid: rules })
}

pub fn toggles(args: impl Iterator<Item = (String, String)>) -> Vec<Value> {
    args.map(|(text, arg)| json!({ "text": text, "arg": arg, "group": "game", "recommended": true })).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::games::recommended;

    #[test]
    fn the_entry_can_be_pasted_into_the_list() {
        let mut choices = launch_options::choices("620980", "amd");
        choices.iter_mut().for_each(|choice| choice.on = choice.toggle.arg.starts_with("OXR") || choice.toggle.arg == "gamemoderun" || choice.recommended);
        let build = recommended::builds().into_iter().find(|build| build.key == "ge");
        let settings = Settings { appid: "620980", name: "Beat Saber", proton: "Proton-GE", build, options: "x", choices: &choices, custom: "FOO=1 mangohud %command% -w 5" };
        let entry = entry(&settings);
        let rules = &entry["620980"];
        assert_eq!(rules["proton"][0]["build"], "ge");
        assert_eq!(rules["also_recommended"], json!(["gamemoderun"]));
        let args: Vec<&str> = rules["launch_options"].as_array().unwrap().iter().map(|toggle| toggle["arg"].as_str().unwrap()).collect();
        assert_eq!(args, ["OXR_NO_TEXTURE_SOURCE_ALPHA=1", "FOO=1", "mangohud", "-w 5"]);
        assert!(submission(&settings, 2).title.starts_with('❌'));
    }
}
