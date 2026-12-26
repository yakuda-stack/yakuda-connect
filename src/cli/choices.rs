use crate::cli::screen::{ask, dim, green, interactive, pick, red, say, yellow, yes};
use crate::cli::server::{offer_restart, title};
use crate::logic::config::wivrn_config::{self, CompatMode};
use crate::logic::config::settings;
use crate::logic::profiles::lock;
use crate::logic::system::i18n::tr;
use crate::logic::system::{gpu, openvr_compat};
use crate::tabs::streaming_tab::{self, Choice, ENCODERS, GPU_KEY, OPENVR_CUSTOM_KEY};
use std::path::{Path, PathBuf};

pub fn openvr(value: Option<&str>) -> i32 {
    let choices = streaming_tab::openvr_choices(openvr_compat::candidates());
    let custom = settings::get(OPENVR_CUSTOM_KEY).unwrap_or_default();
    let current = streaming_tab::openvr_index(&choices, &wivrn_config::compat_mode());
    let entries: Vec<(String, String)> = choices
    .iter()
    .map(|choice| {
        let hint = if matches!(choice, Choice::Default) { openvr_compat::autodetect_path() } else { String::new() };
        (streaming_tab::openvr_label(choice, &custom), hint)
    })
    .collect();

    title("cli_openvr_title");
    let Some(choice) = pick(&entries, current, value).and_then(|index| choices.get(index)) else {
        return unchanged(value);
    };
    let mode = match choice {
        Choice::Default => CompatMode::Default,
        Choice::Disabled => CompatMode::Disabled,
        Choice::Layer(layer) => CompatMode::Path(layer.path.clone()),
        Choice::Custom => match custom_folder(&custom) {
            Some(path) => CompatMode::Path(path),
            None => return unchanged(value),
        },
    };
    save(|| {
        if let (Choice::Custom, CompatMode::Path(path)) = (choice, &mode) {
            settings::set(OPENVR_CUSTOM_KEY, path);
        }
        wivrn_config::set_compat_mode(&mode)
    })
}

pub fn encoder(value: Option<&str>) -> i32 {
    let current = ENCODERS.iter().position(|name| *name == wivrn_config::encoder()).unwrap_or(0);
    let entries: Vec<(String, String)> = ENCODERS.iter().map(|name| (name.to_string(), tr(&format!("streaming_enc_{name}")))).collect();
    let number = value.map(|value| ENCODERS.iter().position(|name| name.eq_ignore_ascii_case(value)).map_or(value.to_string(), |index| index.to_string()));

    title("cli_encoder_title");
    match pick(&entries, current, number.as_deref()) {
        Some(index) => save(|| streaming_tab::choose_encoder(ENCODERS[index])),
        None => unchanged(value),
    }
}

pub fn gpu(value: Option<&str>) -> i32 {
    say(dim(&tr("streaming_gpu_detecting")));
    let saved = settings::get(GPU_KEY).unwrap_or_default();
    let mut ids = vec![String::new()];
    let mut entries = vec![(tr("streaming_gpu_auto"), String::new())];
    for card in gpu::detect() {
        entries.push((streaming_tab::gpu_label(&card), gpu::render_node_for_id(&card.id)));
        ids.push(card.id);
    }
    if !ids.contains(&saved) {
        entries.push((tr("streaming_gpu_missing").replace("{id}", &saved), String::new()));
        ids.push(saved.clone());
    }
    let current = ids.iter().position(|id| *id == saved).unwrap_or(0);

    title("cli_gpu_title");
    let Some(index) = pick(&entries, current, value) else {
        return unchanged(value);
    };
    let warning = streaming_tab::gpu_warning(&ids[index], false);
    save(|| {
        if !warning.is_empty() {
            say(yellow(&format!("⚠ {}", tr(warning))));
        }
        streaming_tab::choose_gpu(&ids[index])
    })
}

fn custom_folder(before: &str) -> Option<String> {
    if !interactive() {
        return (!before.is_empty()).then(|| before.to_string());
    }
    let answer = ask(&tr("cli_openvr_custom_prompt")).filter(|answer| !answer.is_empty())?;
    let path = openvr_compat::normalize(&expand(&answer));
    let text = path.display().to_string();
    if openvr_compat::looks_like(&path) {
        return Some(text);
    }
    let question = tr("streaming_openvr_custom_invalid").replace("{path}", &text).replace("{file}", &path.join(openvr_compat::lib_file()).display().to_string());
    yes(&yellow(&question)).then_some(text)
}

fn expand(text: &str) -> PathBuf {
    match text.strip_prefix("~/") {
        Some(rest) => Path::new(&std::env::var("HOME").unwrap_or_default()).join(rest),
        None => std::path::absolute(text).unwrap_or_else(|_| PathBuf::from(text)),
    }
}

fn save(change: impl FnOnce() -> Result<(), String>) -> i32 {
    if lock::active() {
        say(red(&tr("lock_blocked")));
        return 1;
    }
    if let Err(err) = change() {
        say(red(&err));
        return 1;
    }
    say(green(&format!("✓ {}", tr("cli_saved"))));
    offer_restart();
    0
}

fn unchanged(value: Option<&str>) -> i32 {
    say(dim(&tr("cli_unchanged")));
    i32::from(value.is_some())
}
