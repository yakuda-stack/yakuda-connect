use crate::logic::config::lists;
use crate::logic::games::launch_options;
use crate::logic::games::suggestion;
use crate::logic::mods::mods_list;
use crate::logic::system::i18n;
use crate::logic::system::relay::Submission;
use serde_json::{Map, Value, json};

const SECTION: &str = "links";
const HTTPS: &str = "https://";
const GITHUB: &str = "https://github.com/";
const MAX_NAME: usize = 60;
const MAX_INFO: usize = 300;
const MAX_LINK: usize = 190;

pub struct Draft<'a> {
    pub appid: &'a str,
    pub game: &'a str,
    pub flat: bool,
    pub name: &'a str,
    pub link: &'a str,
    pub info: &'a str,
    pub options: &'a str,
}

pub fn is_link(link: &str) -> bool {
    let host = link.trim().strip_prefix(HTTPS).and_then(|rest| rest.split('/').next()).unwrap_or_default();
    host.contains('.') && !link.trim().contains(char::is_whitespace) && link.len() <= MAX_LINK
}

pub fn entry(draft: &Draft) -> Value {
    let link = draft.link.trim();
    let author = link.strip_prefix(GITHUB).and_then(|rest| rest.split('/').next()).unwrap_or_default();
    let mut entry = Map::new();
    entry.insert("appid".into(), draft.appid.into());
    entry.insert("name".into(), draft.game.into());
    entry.insert("mod_name".into(), short(draft.name, MAX_NAME).into());
    entry.insert("info".into(), short(draft.info, MAX_INFO).into());
    entry.insert("flat".into(), draft.flat.into());
    entry.insert("author".into(), author.into());
    entry.insert("site".into(), link.into());
    entry.insert("guide".into(), link.into());
    let options = suggestion::toggles(launch_options::single_args(draft.options).into_iter().map(|arg| (arg.clone(), arg)));
    if !options.is_empty() {
        entry.insert("launch_options".into(), options.into());
    }
    Value::Object(entry)
}

pub fn add(entry: &Value) -> Result<(), String> {
    let same = |known: &Value| known["appid"] == entry["appid"] && known["site"] == entry["site"];
    let known = mods_list::list();
    if known.mods.iter().chain(&known.links).any(|known| entry["appid"] == known.appid && entry["site"] == known.site) {
        return Err(i18n::tr("own_tool_err_known").replace("{name}", entry["mod_name"].as_str().unwrap_or_default()));
    }
    change(|links| {
        links.retain(|known| !same(known));
        links.push(entry.clone());
    })
}

pub fn remove(appid: &str, site: &str) -> Result<(), String> {
    change(|links| links.retain(|link| link["appid"] != appid || link["site"] != site))
}

pub fn submission(entry: &Value) -> Submission {
    let text = |key: &str| entry[key].as_str().unwrap_or_default();
    Submission {
        kind: "mod_submit",
        title: format!("{}: {}", text("name"), text("mod_name")),
        text: text("info").to_string(),
        link: text("site").to_string(),
        entry: json!(entry),
        hardware: false,
        logs: String::new(),
    }
}

fn change(edit: impl FnOnce(&mut Vec<Value>)) -> Result<(), String> {
    lists::change(mods_list::NAME, SECTION, edit)?;
    mods_list::reload();
    Ok(())
}

fn short(text: &str, max: usize) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(max).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::mods::mods_list::Mod;

    #[test]
    fn only_real_links_are_accepted() {
        assert!(is_link(" https://www.nexusmods.com/skyrim/mods/1 ") && is_link("https://halflife2vr.com"));
        for bad in ["", "http://x.com", "https://", "https://localhost", "javascript:alert(1)", "https://a.b c"] {
            assert!(!is_link(bad), "{bad}");
        }
    }

    #[test]
    fn the_entry_fits_the_list() {
        let draft = Draft { appid: "220", game: "Half-Life 2", flat: true, name: " HL2 VR ", link: "https://github.com/lambda/hl2vr", info: "Test", options: "A=1 %command% -vr" };
        let entry: Mod = serde_json::from_value(entry(&draft)).unwrap();
        assert_eq!((entry.mod_name.as_str(), entry.author.as_str(), entry.rules.launch_options.len()), ("HL2 VR", "lambda", 2));
    }
}
