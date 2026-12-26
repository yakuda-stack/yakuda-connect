use crate::logic::config::settings;

const NAMES: [&str; 2] = ["software", "femtovg"];

fn saved() -> &'static str {
    let wanted = settings::get("renderer").unwrap_or_default();
    NAMES.iter().copied().find(|n| *n == wanted).unwrap_or("software")
}

pub fn index() -> i32 {
    NAMES.iter().position(|n| *n == saved()).unwrap_or(0) as i32
}

pub fn save_index(index: i32) {
    if let Some(name) = NAMES.get(index as usize) {
        settings::set("renderer", name);
    }
}

fn select(name: &str) -> Result<(), slint::PlatformError> {
    slint::BackendSelector::new()
    .backend_name("winit".into())
    .renderer_name(name.into())
    .select()
}

pub fn apply() -> Result<(), slint::PlatformError> {
    let name = saved();
    match select(name) {
        Err(_) if name != "software" => select("software"),
        result => result,
    }
}
