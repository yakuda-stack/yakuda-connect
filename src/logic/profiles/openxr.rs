use crate::logic::controls::openxr::config;
use crate::logic::controls::openxr::state::{self, State};
use std::io;

pub fn take() -> Vec<State> {
    state::known().iter().map(|app| state::load(app)).collect()
}

pub fn apply(saved: &[State]) -> io::Result<()> {
    let mut apps = state::known();
    for entry in saved {
        if state::valid_app(&entry.app) && !entry.actions.is_empty() && !apps.contains(&entry.app) {
            apps.push(entry.app.clone());
        }
    }
    for app in apps {
        let current = state::load(&app);
        let new = merged(&current, saved.iter().find(|entry| entry.app == app));
        if new.mappings != current.mappings {
            config::save(&app, &new.mappings)?;
        }
        if new != current {
            state::save(&new)?;
        }
    }
    Ok(())
}

fn merged(current: &State, saved: Option<&State>) -> State {
    match saved {
        Some(saved) if current.actions.is_empty() => saved.clone(),
        saved => State { mappings: saved.map(|saved| saved.mappings.clone()).unwrap_or_default(), ..current.clone() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::controls::openxr::state::Mapping;
    use crate::logic::controls::openxr::state::tests::action;

    #[test]
    fn keeps_what_the_app_has_learned() {
        let game = |names: &[&str], mapped: &str| State {
            app: "Game".into(),
            actions: names.iter().map(|name| action(name, 1, &[])).collect(),
            mappings: vec![Mapping { action: mapped.into(), ..Mapping::default() }],
            ..State::default()
        };
        let (current, saved) = (game(&["a", "b"], "a"), game(&["a"], "b"));
        let new = merged(&current, Some(&saved));
        assert_eq!((new.actions.len(), new.mappings[0].action.as_str()), (2, "b"));
        assert_eq!(merged(&State::default(), Some(&saved)), saved);
        let without = merged(&current, None);
        assert!(without.mappings.is_empty() && without.actions.len() == 2);
    }
}
