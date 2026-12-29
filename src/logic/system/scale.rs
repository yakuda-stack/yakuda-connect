use crate::logic::config::settings;
use std::env;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

const KEY: &str = "ui_scale";
const VARIABLE: &str = "SLINT_SCALE_FACTOR";
const AUTOMATIC: i32 = 0;
pub const PERCENT: [i32; 7] = [AUTOMATIC, 50, 100, 125, 150, 175, 200];

static OWN: AtomicBool = AtomicBool::new(false);

pub fn index() -> i32 {
    position(settings::get(KEY).as_deref()) as i32
}

pub fn save_index(index: i32) {
    if let Some(percent) = PERCENT.get(index as usize) {
        settings::set(KEY, &percent.to_string());
    }
}

pub fn apply() {
    let percent = PERCENT[index() as usize];
    if percent == AUTOMATIC {
        return;
    }
    unsafe { env::set_var(VARIABLE, factor(percent)) };
    OWN.store(true, Ordering::SeqCst);
}

pub fn keep_from(command: &mut Command) -> &mut Command {
    if OWN.load(Ordering::SeqCst) {
        command.env_remove(VARIABLE);
    }
    command
}

fn position(saved: Option<&str>) -> usize {
    let percent = saved.and_then(|text| text.parse().ok()).unwrap_or(AUTOMATIC);
    PERCENT.iter().position(|known| *known == percent).unwrap_or(0)
}

fn factor(percent: i32) -> String {
    (f64::from(percent) / 100.0).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_sizes_mean_automatic() {
        assert_eq!(position(None), 0);
        assert_eq!(position(Some("7")), 0);
        assert_eq!(position(Some("big")), 0);
        assert_eq!(PERCENT[position(Some("150"))], 150);
    }

    #[test]
    fn slint_understands_the_factor() {
        assert_eq!(factor(50), "0.5");
        assert_eq!(factor(125), "1.25");
        assert_eq!(factor(200), "2");
    }

    #[test]
    fn other_programs_keep_their_size() {
        OWN.store(true, Ordering::SeqCst);
        let mut command = Command::new("true");
        keep_from(&mut command);
        assert!(command.get_envs().any(|(name, value)| name == VARIABLE && value.is_none()));
    }
}
