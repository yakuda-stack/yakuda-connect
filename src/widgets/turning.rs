use crate::logic::controls::games::ControlGame;
use crate::logic::controls::turning::{self, ANGLES, Mode, Profile, manager};
use crate::logic::system::i18n;
use crate::tabs::controls_tab;
use crate::{ControlsLogic, MainWindow, TurningLogic};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;

const LOADER: &str = "OpenXR loader";

thread_local! {
    static GAME: RefCell<Option<ControlGame>> = const { RefCell::new(None) };
}

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<TurningLogic>();
    logic.set_angles(ModelRc::new(VecModel::from(ANGLES.map(|angle| SharedString::from(degrees(angle))).to_vec())));

    let weak = ui.as_weak();
    logic.on_cancel(move || {
        let Some(ui) = weak.upgrade() else { return; };
        ui.global::<TurningLogic>().set_open(false);
    });

    let weak = ui.as_weak();
    logic.on_apply(move || {
        let Some(ui) = weak.upgrade() else { return; };
        apply(&ui);
    });

    manager::start();
}

pub fn open(ui: &MainWindow, game: ControlGame) {
    let logic = ui.global::<TurningLogic>();
    let profile = turning::of(&game);
    logic.set_game(game.name.as_str().into());
    logic.set_on(profile.enabled);
    logic.set_snap(profile.mode == Mode::Snap);
    logic.set_speed(profile.speed);
    logic.set_angle(ANGLES.iter().position(|angle| *angle == profile.angle).unwrap_or(0) as i32);
    logic.set_problem(manager::problem().map(|err| problem(&err)).unwrap_or_default().into());
    GAME.set(Some(game));
    logic.set_open(true);
}

pub fn show(ui: &MainWindow, game: &ControlGame) {
    ui.global::<ControlsLogic>().set_turning(summary(turning::of(game)).into());
}

fn apply(ui: &MainWindow) {
    let logic = ui.global::<TurningLogic>();
    logic.set_open(false);
    let Some(game) = GAME.take() else { return; };
    let angle = ANGLES.get(logic.get_angle() as usize).copied().unwrap_or_default();
    let mode = if logic.get_snap() { Mode::Snap } else { Mode::Smooth };
    match turning::save(&game, Profile { enabled: logic.get_on(), mode, speed: logic.get_speed().round(), angle }) {
        Ok(()) => show(ui, &game),
        Err(err) => controls_tab::show_file(ui, i18n::tr("controls_save_failed").replace("{err}", &err.to_string()), true),
    }
}

fn summary(profile: Profile) -> String {
    let state = match profile {
        Profile { enabled: false, .. } => i18n::tr("controls_dz_off"),
        Profile { mode: Mode::Smooth, speed, .. } => i18n::tr("controls_turn_state_smooth").replace("{speed}", &speed.to_string()),
        Profile { mode: Mode::Snap, angle, .. } => i18n::tr("controls_turn_state_snap").replace("{angle}", &degrees(angle)),
    };
    format!("{}: {state}", i18n::tr("controls_turn_title"))
}

fn degrees(angle: f32) -> String {
    let text = angle.to_string();
    format!("{}°", if i18n::current() == "en" { text } else { text.replace('.', ",") })
}

fn problem(err: &str) -> String {
    let key = if err.starts_with(LOADER) { "controls_turn_no_loader" } else { "controls_turn_problem" };
    i18n::tr(key).replace("{err}", err)
}
