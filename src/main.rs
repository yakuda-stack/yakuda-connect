mod cli;
mod logic;
mod tabs;
mod widgets;

use logic::autostart::remote::{self, Role};
use logic::controls::turning::worker;
use logic::profiles::pending;
use logic::system::{i18n, log, renderer, restart, scale, signals, window_icon};
use tabs::{controls_layout, controls_profiles, controls_tab, controls_tools, dashboard_tab, games_tab, install_tab, openxr_controls, optional_parts, settings_tab, streaming_tab, tools_tab};
use widgets::{audio, binding_editor, community, deadzone, design, extra_editor, first_run, fold, leftovers, mirror, old_tools, openxr_editor, osc_query, performance, profiles, ready_made, server_fix, steam_access, terminal, terminal_commands, tour, tray, turning, vr_runtime, wayvr_design, xrizer_ask};

slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {



    if worker::run_if_asked() {
        return Ok(());
    }
    if let Some(code) = cli::run_if_asked() {
        std::process::exit(code);
    }

    scale::apply();
    log::start();
    pending::run();
    renderer::apply()?;

    i18n::load_saved();

    slint::set_xdg_app_id(window_icon::app_id())?;
    let main_window = MainWindow::new()?;

    fold::setup(&main_window);
    settings_tab::setup(&main_window);
    profiles::setup(&main_window);
    design::setup(&main_window);
    community::setup(&main_window);
    tour::setup(&main_window);
    performance::setup(&main_window);
    vr_runtime::setup(&main_window);
    wayvr_design::setup(&main_window);
    osc_query::setup(&main_window);
    audio::setup(&main_window);
    install_tab::setup(&main_window);
    steam_access::setup(&main_window);
    mirror::setup(&main_window);
    server_fix::setup(&main_window);
    terminal::setup(&main_window);
    terminal_commands::setup(&main_window);
    dashboard_tab::setup(&main_window);
    streaming_tab::setup(&main_window);
    tools_tab::setup(&main_window);
    games_tab::setup(&main_window);
    leftovers::setup(&main_window);
    controls_layout::setup(&main_window);
    controls_profiles::setup(&main_window);
    controls_tab::setup(&main_window);
    controls_tools::setup(&main_window);
    openxr_controls::setup(&main_window);
    binding_editor::setup(&main_window);
    openxr_editor::setup(&main_window);
    deadzone::setup(&main_window);
    turning::setup(&main_window);
    extra_editor::setup(&main_window);
    optional_parts::setup(&main_window);
    first_run::setup(&main_window);
    old_tools::setup(&main_window);
    xrizer_ask::setup(&main_window);
    ready_made::setup(&main_window);

    let reachable = remote::serve(Role::App);
    signals::quit_on_signals();
    tray::run(&main_window)?;
    dashboard_tab::shutdown(&main_window);
    audio::shutdown();
    profiles::shutdown();
    if reachable {
        remote::close(Role::App);
    }
    restart::run_if_asked();

    Ok(())
}
