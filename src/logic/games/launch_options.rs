use crate::logic::games::games_list::{self, Rules};
use crate::logic::mods::list;
use serde::Deserialize;

const MAX_LOOSE: usize = 2;
const COMMAND: &str = "%command%";

pub const GAMEMODE: &str = "gamemoderun";
pub const MULLVAD: &str = "mullvad-exclude";
pub const OPTISCALER: &str = "PROTON_USE_OPTISCALER=1";

#[derive(Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    #[default]
    Game,
    Video,
    General,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Toggle {
    #[serde(rename = "text")]
    pub key: String,
    pub arg: String,
    pub group: Group,
    vendor: String,
    pub recommended: bool,
}

#[derive(Clone)]
pub struct Choice {
    pub toggle: &'static Toggle,
    pub recommended: bool,
    pub on: bool,
}

pub fn choices(appid: &str, vendor: &str) -> Vec<Choice> {
    let rules: Vec<&'static Rules> = games_list::rules(appid).into_iter().chain(list::find(appid).map(|entry| &entry.rules)).chain(list::links(appid).map(|entry| &entry.rules)).collect();
    rules
    .iter()
    .flat_map(|rules| &rules.launch_options)
    .chain(&games_list::list().launch_options)
    .filter(|toggle| toggle.vendor.is_empty() || toggle.vendor == vendor)
    .map(|toggle| {
        let recommended = toggle.recommended || rules.iter().any(|rules| rules.also_recommended.contains(&toggle.arg));
        Choice { toggle, recommended, on: false }
    })
    .collect()
}

pub fn single_args(options: &str) -> Vec<String> {
    let (before, after) = split(options);
    let rest = before.iter().position(|token| !is_env(token)).unwrap_or(before.len());
    let (env, wrappers) = before.split_at(rest);
    let mut args = env.to_vec();
    if !wrappers.is_empty() {
        args.push(wrappers.join(" "));
    }
    for token in after {
        match args.last_mut() {
            Some(last) if last.starts_with(['-', '+']) && !token.starts_with(['-', '+']) => {
                last.push(' ');
                last.push_str(&token);
            }
            _ => args.push(token),
        }
    }
    args
}

pub fn is_safe(options: &str) -> bool {
    let mut quoted = false;
    for char in options.chars() {
        match char {
            '"' => quoted = !quoted,
            '$' | '`' | '\\' | '|' | '&' | '<' | '>' | '(' | ')' | '\'' => return false,
            ';' if !quoted => return false,
            _ if char.is_control() => return false,
            _ => {}
        }
    }
    let first = options.split_whitespace().next().unwrap_or_default();
    let program = !first.is_empty() && first.chars().all(|char| char.is_ascii_alphanumeric() || "-_.".contains(char));
    !quoted && (is_env(first) || first.starts_with(['-', '+']) || program)
}

impl Toggle {
    fn before(&self) -> bool {
        !self.arg.starts_with(['-', '+'])
    }
}

pub fn parse(options: &str, choices: &mut [Choice]) -> String {
    let (mut before, mut after) = split(options);
    for choice in choices {
        let list = if choice.toggle.before() { &mut before } else { &mut after };
        let args = tokens(&choice.toggle.arg);
        let at = list.windows(args.len()).position(|part| part == args);
        choice.on = at.is_some() || (args.len() <= MAX_LOOSE && args.iter().all(|arg| list.contains(arg)));
        if let Some(at) = at {
            list.drain(at..at + args.len());
        } else if choice.on {
            list.retain(|token| !args.contains(token));
        }
    }
    if !before.is_empty() {
        before.push(COMMAND.into());
    }
    before.extend(after);
    before.join(" ")
}

pub fn compose(choices: &[Choice], custom: &str) -> String {
    let (before, after) = split(custom);
    let rest = before.iter().position(|token| !is_env(token)).unwrap_or(before.len());
    let (env, wrappers) = before.split_at(rest);
    let chosen = |place: bool, env: bool| {
        choices
        .iter()
        .filter(move |choice| choice.on && choice.toggle.before() == place && is_env(&choice.toggle.arg) == env)
        .map(|choice| choice.toggle.arg.as_str())
    };
    let mut parts: Vec<&str> = chosen(true, true).collect();
    parts.extend(env.iter().map(String::as_str));
    parts.extend(chosen(true, false));
    parts.extend(wrappers.iter().map(String::as_str));
    parts.push(COMMAND);
    parts.extend(chosen(false, false));
    parts.extend(after.iter().map(String::as_str));
    if parts.len() == 1 { String::new() } else { parts.join(" ") }
}

fn split(options: &str) -> (Vec<String>, Vec<String>) {
    let mut before = tokens(options);
    match before.iter().position(|token| token == COMMAND) {
        Some(at) => {
            let after = before.split_off(at + 1);
            before.pop();
            (before, after)
        }
        None => (Vec::new(), before),
    }
}

fn tokens(text: &str) -> Vec<String> {
    let mut list = vec![String::new()];
    let mut quote = None;
    let mut chars = text.chars();
    while let Some(char) = chars.next() {
        if quote.is_none() && char.is_whitespace() {
            list.push(String::new());
            continue;
        }
        let Some(token) = list.last_mut() else { continue; };
        token.push(char);
        match quote {
            _ if char == '\\' && quote != Some('\'') => token.extend(chars.next()),
            Some(open) if open == char => quote = None,
            None if char == '"' || char == '\'' => quote = Some(char),
            _ => {}
        }
    }
    list.retain(|token| !token.is_empty());
    list
}

fn is_env(token: &str) -> bool {
    token.split_once('=').is_some_and(|(name, _)| {
        !name.is_empty() && !name.starts_with(|first: char| first.is_ascii_digit()) && name.chars().all(|char| char.is_ascii_alphanumeric() || char == '_')
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::games::dead_space::APPID as DEAD_SPACE;
    use crate::logic::games::vrchat::APPID as VRCHAT;
    use crate::logic::mods::list::BEAT_SABER;
    use crate::logic::mods::zip_mod::{CYBERPUNK, LEFT_4_DEAD_2, PORTAL, PORTAL_2};

    const WANDERER: &str = "2472940";
    const IMPORT: &str = "PRESSURE_VESSEL_IMPORT_OPENXR_1_RUNTIMES=1";

    fn read(appid: &str, vendor: &str, options: &str) -> (Vec<Choice>, String) {
        let mut choices = choices(appid, vendor);
        let custom = parse(options, &mut choices);
        (choices, custom)
    }

    fn recommended(appid: &str, vendor: &str) -> String {
        let mut choices = choices(appid, vendor);
        choices.iter_mut().for_each(|choice| choice.on = choice.recommended);
        compose(&choices, "")
    }

    #[test]
    fn splits_own_options_for_a_suggestion() {
        assert_eq!(single_args("A=1 B=\"x y\" mangohud --dlsym %command% -novid -w 1920 +map test"), ["A=1", "B=\"x y\"", "mangohud --dlsym", "-novid", "-w 1920", "+map test"]);
        assert_eq!(single_args("-novid"), ["-novid"]);
        assert!(single_args("").is_empty());
    }

    #[test]
    fn refuses_options_that_run_something_else() {
        for good in ["FOO=1", "gamemoderun", "--force-openxr", "WINEDLLOVERRIDES=\"a=n,b;c=n,b\"", "LIBVA_DRIVER_NAME=nvidia NVD_BACKEND=direct"] {
            assert!(is_safe(good), "{good}");
        }
        for bad in ["", "/tmp/x.sh", "A=1; rm -rf ~", "A=$(x)", "-a `x`", "-a | sh", "A=\"1", "-a && b", "-a\nb"] {
            assert!(!is_safe(bad), "{bad}");
        }
    }

    #[test]
    fn keeps_own_options() {
        for options in [
            format!("{IMPORT} FOO=\"a  b\" gamemoderun mangohud %command% --force-openxr -x 'c d'"),
            "mangohud --dlsym %command%".into(),
            format!("{IMPORT} %command%"),
            "%command% -windowed".into(),
            "FOO=1 mullvad-exclude %command%".into(),
            String::new(),
        ] {
            let (choices, custom) = read("1", "amd", &options);
            assert_eq!(compose(&choices, &custom), options);
        }
        let (choices, custom) = read("1", "", "-novid --force-openxr");
        assert_eq!(custom, "-novid");
        assert_eq!(compose(&choices, &custom), "%command% --force-openxr -novid");
    }

    #[test]
    fn recommended_per_game() {
        assert_eq!(recommended("1", "amd"), format!("{IMPORT} %command%"));
        assert_eq!(recommended(BEAT_SABER, "amd"), format!("OXR_NO_TEXTURE_SOURCE_ALPHA=1 {IMPORT} %command%"));
        assert_eq!(recommended(WANDERER, "amd"), format!("{IMPORT} gamemoderun %command%"));
        assert_eq!(recommended(VRCHAT, "nvidia"), format!("{IMPORT} %command% --enable-avpro-in-proton --enable-hw-video-decoding --force-openxr"));
        assert!(recommended(VRCHAT, "amd").contains("--disable-amd-stutter-workaround"));
        for (appid, vendor) in [(DEAD_SPACE, "amd"), (PORTAL, ""), (PORTAL_2, ""), (LEFT_4_DEAD_2, ""), (CYBERPUNK, ""), (VRCHAT, "nvidia"), (VRCHAT, "amd")] {
            let (mut all, _) = read(appid, vendor, "");
            all.iter_mut().for_each(|choice| choice.on = true);
            let options = compose(&all, "-mine");
            let (again, custom) = read(appid, vendor, &options);
            assert!(again.iter().all(|choice| choice.on));
            assert_eq!((compose(&again, &custom), custom.as_str()), (options, "-mine"));
        }
    }

    #[test]
    fn own_numbers_stay() {
        let options = format!("{} +fps_max 0", recommended(PORTAL, ""));
        let (choices, custom) = read(PORTAL, "", &options);
        assert!(choices.iter().filter(|choice| choice.recommended).all(|choice| choice.on));
        assert_eq!(custom, "+fps_max 0");
        let old = options.replace("PROTON_USE_WOW64=1 ", "");
        let (choices, custom) = read(PORTAL, "", &old);
        let missing: Vec<&str> = choices.iter().filter(|choice| choice.recommended && !choice.on).map(|choice| choice.toggle.arg.as_str()).collect();
        assert_eq!((missing, custom.as_str()), (vec!["PROTON_USE_WOW64=1"], "+fps_max 0"));
    }

    #[test]
    fn other_vendor_stays_in_custom() {
        let options = "LIBVA_DRIVER_NAME=nvidia NVD_BACKEND=direct %command%";
        let (choices, custom) = read(VRCHAT, "amd", options);
        assert_eq!((custom.as_str(), compose(&choices, &custom).as_str()), (options, options));
    }
}
