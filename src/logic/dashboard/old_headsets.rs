use crate::logic::config::settings;
use crate::logic::dashboard::headsets::{self, Paired};
use crate::logic::system::log;
use std::sync::atomic::{AtomicBool, Ordering};

const ON_KEY: &str = "unpair_old_headsets";
const DAYS_KEY: &str = "unpair_old_headsets_days";
const DAYS: [u64; 6] = [5, 14, 30, 60, 90, 150];
const DEFAULT_CHOICE: usize = 3;
const DAY: u64 = 86_400;

static CHECKED: AtomicBool = AtomicBool::new(false);

pub fn enabled() -> bool {
    settings::get(ON_KEY).as_deref() != Some("false")
}

pub fn set_enabled(on: bool) {
    settings::set(ON_KEY, if on { "true" } else { "false" });
}

pub fn choice() -> usize {
    let days = settings::get(DAYS_KEY).and_then(|text| text.parse().ok());
    DAYS.iter().position(|known| Some(*known) == days).unwrap_or(DEFAULT_CHOICE)
}

pub fn set_choice(index: usize) {
    if let Some(days) = DAYS.get(index) {
        settings::set(DAYS_KEY, &days.to_string());
    }
}

pub fn unpair_once(list: &[Paired]) -> Vec<Paired> {
    if list.is_empty() || CHECKED.swap(true, Ordering::SeqCst) || !enabled() {
        return Vec::new();
    }
    too_old(list, DAYS[choice()])
    .into_iter()
    .filter(|headset| {
        let done = headsets::unpair(&headset.id);
        log::info(format!("old headset \"{}\" ({} days): {}", headset.name, headset.age / DAY, if done { "unpaired" } else { "could not be unpaired" }));
        done
    })
    .collect()
}

fn too_old(list: &[Paired], days: u64) -> Vec<Paired> {
    let newest = list.iter().map(|headset| headset.age).min();
    let mut old: Vec<Paired> = list
    .iter()
    .filter(|headset| headset.age != u64::MAX && headset.age > days * DAY && Some(headset.age) != newest)
    .cloned()
    .collect();
    old.sort_by_key(|headset| std::cmp::Reverse(headset.id.parse::<u32>().unwrap_or(0)));
    old
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(ages: &[u64], days: u64) -> Vec<String> {
        let list: Vec<Paired> = ages
        .iter()
        .enumerate()
        .map(|(index, age)| Paired { id: (index + 1).to_string(), name: "Quest".into(), detail: String::new(), age: age.saturating_mul(DAY) })
        .collect();
        too_old(&list, days).into_iter().map(|headset| headset.id).collect()
    }

    #[test]
    fn removes_the_last_number_first() {
        assert_eq!(ids(&[70, 1, 61, 60, 200], 60), ["5", "3", "1"]);
        assert_eq!(ids(&[70, 1, 61, 60, 200], 150), ["5"]);
    }

    #[test]
    fn keeps_the_last_used_and_unknown_headsets() {
        assert!(ids(&[400], 5).is_empty());
        assert_eq!(ids(&[400, 90], 60), ["1"]);
        assert!(ids(&[u64::MAX, 1], 5).is_empty());
        assert!(ids(&[u64::MAX, 400], 5).is_empty());
    }
}
