use crate::logic::config::settings;
use crate::{FoldLogic, MainWindow};
use slint::ComponentHandle;

const KEY: &str = "card_open_";

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<FoldLogic>();
    logic.on_is_open(|name| settings::get(&format!("{KEY}{name}")).as_deref() != Some("false"));
    logic.on_changed_to(|name, open| settings::set(&format!("{KEY}{name}"), if open { "true" } else { "false" }));
}
