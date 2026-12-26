use crate::logic::config::lists;
use crate::logic::config::online::{self, Info, Shared};
use crate::logic::system::i18n;
use crate::logic::tools::online_list;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

pub const NAME: &str = "tools.json";
const BUNDLED: &str = include_str!("../../../assets/config/tools.json");
const USER_FILE: &str = ".config/yakuda-connect-rust/tools.json";

static CATALOG: Shared<Catalog> = Shared::new();

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Catalog {
    pub info: Info,
    pub apps: Vec<Tool>,
    pub system: Vec<Tool>,
    pub osc: Vec<Tool>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Tool {
    pub key: String,
    pub name: String,
    pub pkg: String,
    pub start_cmd: String,
    pub start_paths: Vec<String>,
    pub wm_class: String,
    pub extra_links: Vec<String>,
    pub link: String,
    pub category: String,
    pub install_methods: Vec<String>,
    pub terminal: bool,
    pub github_repo: String,
    pub tag_prefix: String,
    pub appimage_url: String,
    pub flatpak_id: String,
    pub launch_args: String,
    pub asset_match: String,
    pub rpm_asset_match: String,
    pub deb_asset_match: String,
    pub pacman_asset_match: String,
    pub include_prerelease: bool,
    pub version: String,
    pub icon_url: String,
    pub setup_cmd: String,
    #[serde(rename = "crate")]
    pub crate_name: String,
    pub cargo_git: String,
    pub cargo_sys_deps: HashMap<String, Vec<String>>,
    pub source_git: String,
    pub source_branch: String,
    pub source_build: String,
    pub source_bin: String,
    pub source_sys_deps: HashMap<String, Vec<String>>,
    pub script_url: String,
    pub script_uninstall_args: String,
    pub steam_appid: String,
    pub steam_beta: String,
    pub steam_compat: String,
    pub replaces: String,
    pub obsolete_pkgs: Vec<String>,
    #[serde(alias = "Appversion")]
    pub app_version: String,
    pub added: bool,
    desc: String,
    desc_eng: String,
    desc_fr: String,
    note: String,
    note_eng: String,
    note_fr: String,
    replace_note: String,
    replace_note_eng: String,
    replace_note_fr: String,
    install_notice: String,
    install_notice_eng: String,
    install_notice_fr: String,
}

impl Catalog {
    fn all(&self) -> impl Iterator<Item = &Tool> {
        self.apps.iter().chain(&self.system).chain(&self.osc)
    }
}

impl Tool {
    pub fn desc(&self) -> &str {
        localized(&self.desc, &self.desc_eng, &self.desc_fr)
    }

    pub fn note(&self) -> &str {
        localized(&self.note, &self.note_eng, &self.note_fr)
    }

    pub fn replace_note(&self) -> &str {
        localized(&self.replace_note, &self.replace_note_eng, &self.replace_note_fr)
    }

    pub fn install_notice(&self) -> &str {
        localized(&self.install_notice, &self.install_notice_eng, &self.install_notice_fr)
    }

    pub fn desc_en(&self) -> &str {
        if self.desc_eng.is_empty() { &self.desc } else { &self.desc_eng }
    }

    pub fn has_method(&self, method: &str) -> bool {
        self.install_methods.iter().any(|m| m == method)
    }
}

pub fn catalog() -> &'static Catalog {
    CATALOG.get(load)
}

pub fn reload() {
    CATALOG.set(load());
}

pub fn all() -> impl Iterator<Item = &'static Tool> {
    catalog().all()
}

pub fn find(key: &str) -> Option<&'static Tool> {
    all().find(|tool| tool.key == key)
}

fn load() -> Catalog {
    let mut catalog: Catalog = lists::bundled(NAME, BUNDLED);
    if let Some(online) = online::saved(NAME, &catalog.info.version, online_list::read, |list| &list.info) {
        catalog = online;
    }
    for mut user in read_user().into_iter().chain(lists::own(NAME)) {
        user.apps.retain(|tool| !tool.added || !catalog.all().any(|known| known.key == tool.key));
        merge(&mut catalog.apps, user.apps);
        merge(&mut catalog.system, user.system);
        merge(&mut catalog.osc, user.osc);
    }
    for list in [&mut catalog.apps, &mut catalog.system, &mut catalog.osc] {
        list.retain(|tool| online::supported(&tool.key, &tool.app_version, env!("CARGO_PKG_VERSION")));
    }
    catalog
}

fn read_user() -> Option<Catalog> {
    let home = std::env::var("HOME").ok()?;
    let text = std::fs::read_to_string(Path::new(&home).join(USER_FILE)).ok()?;
    serde_json::from_str(&text).ok()
}

fn merge(base: &mut Vec<Tool>, extra: Vec<Tool>) {
    lists::merge(base, extra, |tool| &tool.key);
}

fn localized<'a>(de: &'a str, en: &'a str, fr: &'a str) -> &'a str {
    let text = match i18n::current() {
        "de" => de,
        "fr" => fr,
        _ => en,
    };
    if !text.is_empty() {
        text
    } else if !en.is_empty() {
        en
    } else {
        de
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_file_parses() {
        let catalog: Catalog = serde_json::from_str(BUNDLED).expect(NAME);
        assert!(!catalog.apps.is_empty());
        assert!(!catalog.system.is_empty());
        assert!(!catalog.osc.is_empty());
    }
}
