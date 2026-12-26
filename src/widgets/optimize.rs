use crate::logic::config::settings;
use crate::logic::games::prefix::Prefix;
use crate::logic::games::{optimize, pictures, proton, vrchat};
use crate::logic::system::{gpu, i18n};
use crate::tabs::games_tab;
use crate::tabs::streaming_tab::GPU_KEY;
use crate::widgets::{game_settings, optimize_all};
use crate::{MainWindow, OptimizeLogic, OptimizePart};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

const PROTON: &str = "proton";
const OPTIONS: &str = "options";
const PICTURES: &str = "pictures";
const CACHE: &str = "cache";
pub const CACHE_SIZE: i32 = 50;

pub fn setup(ui: &MainWindow) {
    optimize_all::setup(ui);
    let logic = ui.global::<OptimizeLogic>();

    let weak = ui.as_weak();
    logic.on_show(move |appid, name| {
        let Some(ui) = weak.upgrade() else { return; };
        show(&ui, appid, name);
    });

    let weak = ui.as_weak();
    logic.on_select(move |index, selected| {
        let Some(ui) = weak.upgrade() else { return; };
        let parts = ui.global::<OptimizeLogic>().get_parts();
        if let Some(mut part) = parts.row_data(index as usize) {
            part.selected = selected;
            parts.set_row_data(index as usize, part);
        }
        count(&ui);
    });

    let weak = ui.as_weak();
    logic.on_apply(move || {
        let Some(ui) = weak.upgrade() else { return; };
        apply(&ui);
    });
}

fn show(ui: &MainWindow, appid: SharedString, name: SharedString) {
    let vendor = gpu::vendor(&settings::get(GPU_KEY).unwrap_or_default());
    let Some(plan) = optimize::plan(&appid, &vendor, &proton::installed()) else {
        games_tab::set_status(ui, i18n::tr("games_config_missing"), false);
        return;
    };
    let part = |key: &str, detail: String, done: bool| OptimizePart {
        key: key.into(),
        title: i18n::tr(&format!("games_optimize_{key}")).into(),
        detail: detail.into(),
        done,
        selected: !done,
    };
    let proton = match (plan.proton_set, plan.proton_installed) {
        (true, _) => plan.proton.into(),
        (false, true) => i18n::tr("games_optimize_proton_choose").replace("{name}", plan.proton),
        (false, false) => i18n::tr("games_optimize_proton_install").replace("{name}", plan.proton),
    };
    let options = if plan.missing.is_empty() {
        i18n::tr("games_optimize_options_done")
    } else {
        plan.missing.iter().map(|key| i18n::tr(key)).collect::<Vec<_>>().join(", ")
    };
    let mut parts = vec![part(PROTON, proton, plan.proton_set), part(OPTIONS, options, plan.missing.is_empty())];
    if let Some(prefix) = vrchat_prefix(&appid) {
        let size = vrchat::cache_size(&prefix);
        let done = size > vrchat::CACHE_DEFAULT;
        parts.push(part(PICTURES, i18n::tr("games_vrc_link_info"), pictures::linked(&prefix)));
        parts.push(part(CACHE, i18n::tr("games_optimize_cache_info"), done));
        let logic = ui.global::<OptimizeLogic>();
        logic.set_cache_max(size.max(vrchat::CACHE_MAX));
        logic.set_cache_size(if done { size } else { CACHE_SIZE } as f32);
    }

    let logic = ui.global::<OptimizeLogic>();
    logic.set_appid(appid);
    logic.set_name(name);
    logic.set_parts(ModelRc::new(VecModel::from(parts)));
    logic.set_open(true);
    count(ui);
}

pub fn vrchat_prefix(appid: &str) -> Option<Prefix> {
    (appid == vrchat::APPID).then(|| Prefix::find(appid)).flatten().filter(Prefix::ready)
}

fn count(ui: &MainWindow) {
    let logic = ui.global::<OptimizeLogic>();
    logic.set_selected(logic.get_parts().iter().filter(|part| part.selected).count() as i32);
    logic.set_todo(logic.get_parts().iter().filter(|part| !part.done).count() as i32);
}

fn apply(ui: &MainWindow) {
    let logic = ui.global::<OptimizeLogic>();
    logic.set_open(false);
    let (appid, name) = (logic.get_appid(), logic.get_name());
    let chosen: Vec<SharedString> = logic.get_parts().iter().filter(|part| part.selected).map(|part| part.key).collect();
    let has = |key: &str| chosen.iter().any(|chosen| chosen == key);
    let prefix = vrchat_prefix(&appid);
    let linked = !has(PICTURES) || prefix.as_ref().is_some_and(|prefix| pictures::link(prefix).is_ok());
    let size = logic.get_cache_size().round() as i32;
    let resized = !has(CACHE) || prefix.as_ref().is_some_and(|prefix| vrchat::set_cache_size(prefix, size).is_ok());
    let key = match (linked, resized) {
        (false, _) => "games_vrc_link_failed",
        (_, false) => "games_vrc_cache_failed",
        _ if has(PROTON) || has(OPTIONS) => "",
        _ => "games_optimize_done",
    };
    if !key.is_empty() {
        games_tab::set_status(ui, i18n::tr(key).replace("{name}", &name), linked && resized);
    }
    if has(PROTON) || has(OPTIONS) {
        game_settings::optimize(ui, &appid, name, has(PROTON), has(OPTIONS));
    }
}
