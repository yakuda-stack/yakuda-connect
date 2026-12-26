use crate::logic::dashboard::headsets::Paired;
use crate::logic::dashboard::old_headsets;
use crate::logic::system::i18n;
use crate::{DashboardLogic, MainWindow, OldHeadsetsLogic};
use slint::ComponentHandle;

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<OldHeadsetsLogic>();
    logic.set_on(old_headsets::enabled());
    logic.set_choice(old_headsets::choice() as i32);
    logic.on_on_changed(old_headsets::set_enabled);
    logic.on_choice_changed(|index| old_headsets::set_choice(index as usize));
}

pub fn show_note(ui: &MainWindow, unpaired: &[Paired]) {
    if unpaired.is_empty() {
        return;
    }
    let names: Vec<String> = unpaired
    .iter()
    .map(|headset| i18n::tr("old_headsets_entry").replace("{name}", &headset.name).replace("{ago}", &headset.detail))
    .collect();
    ui.global::<OldHeadsetsLogic>().set_note(i18n::tr("old_headsets_note").replace("{list}", &names.join(", ")).into());
    ui.global::<DashboardLogic>().set_headsets_open(true);
}
