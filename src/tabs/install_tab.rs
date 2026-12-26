use crate::logic::install::ppa::Support;
use crate::logic::install::wivrn_apk::{self, Match};
use crate::logic::install::{self, Action, ComponentState, PackageHelper, opencomposite_gitlab, ppa, wivrn_deb, xrizer_github};
use crate::logic::config::{settings, wivrn_config};
use crate::logic::profiles::lock;
use crate::logic::system::{i18n, openvr_compat, shell, xrizer_ask};
use crate::tabs::{optional_parts, tools_tab};
use crate::widgets::{steam_access, vr_runtime};
use crate::{ComponentRow, InstallLogic, MainWindow};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

const ALL_INSTALLED: &str = "all_installed";
const AUR_POPUP_HIDDEN: &str = "aur_popup_hidden";
const META_STORE_URL: &str = "https://www.meta.com/de-de/experiences/wivrn/7959676140827574/";
const NATIVE_GUIDE_URL: &str = "https://vronlinux.org/docs/fossvr/wivrn/";
const INSTALL_TAB: i32 = 0;
const DASHBOARD_TAB: i32 = 1;
const SETTINGS_TAB: i32 = 6;
const ADB_TOOL: &str = "android-tools";

static JOB_ID: AtomicU32 = AtomicU32::new(0);
static APT_CHOSEN: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, PartialEq)]
enum XrizerJob {
    Nothing,
    Install,
    Remove,
}

#[derive(Clone, Copy, PartialEq)]
struct Jobs {
    xrizer: XrizerJob,
    opencomposite: XrizerJob,
}

impl Jobs {
    const NONE: Jobs = Jobs { xrizer: XrizerJob::Nothing, opencomposite: XrizerJob::Nothing };
}

struct XrizerOutcome {
    text: String,
    ask_path: String,
}

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<InstallLogic>();

    fill_helpers(ui);
    logic.set_arch_family(install::arch_family());
    logic.set_arch_flatpak(install::arch_flatpak_enabled());

    if settings::get(ALL_INSTALLED).as_deref() == Some("true") {
        logic.set_all_installed(true);
        ui.set_active_tab(DASHBOARD_TAB);
    }

    if settings::get(AUR_POPUP_HIDDEN).as_deref() != Some("true") {
        open_aur_popup(ui, true);
    }

    check_or_show(ui);

    let weak = ui.as_weak();
    logic.on_refresh(move || {
        let Some(ui) = weak.upgrade() else { return; };
        fill_helpers(&ui);
        optional_parts::refresh(&ui);
        check_or_show(&ui);
    });

    let weak = ui.as_weak();
    logic.on_helper_changed(move |_| {
        let Some(ui) = weak.upgrade() else { return; };
        start_job(&ui, None, Jobs::NONE, false);
    });

    let weak = ui.as_weak();
    logic.on_arch_flatpak_toggled(move |on| {
        let Some(ui) = weak.upgrade() else { return; };
        toggle_arch_flatpak(&ui, on);
    });

    let weak = ui.as_weak();
    logic.on_flatpak_warn_confirm(move || {
        let Some(ui) = weak.upgrade() else { return; };
        flatpak_warn_answer(&ui, true);
    });

    let weak = ui.as_weak();
    logic.on_flatpak_warn_cancel(move || {
        let Some(ui) = weak.upgrade() else { return; };
        flatpak_warn_answer(&ui, false);
    });

/*
    logic.on_install_all({
        let weak = weak.clone();  *
        move || start_action(&weak.unwrap(), Action::Install, None)
});

*/
    let weak = ui.as_weak();
    logic.on_install_all(move || {
        let Some(ui) = weak.upgrade() else { return; };
        if optional_parts::pending(&ui) && ui.global::<InstallLogic>().get_components().iter().all(|row| row.installed) {
            optional_parts::install_wanted(&ui);
        } else {
            start_action(&ui, Action::Install, None);
        }
    });
    /*
    logic.on_remove_all({
        let weak = weak.clone(); *
        move || start_action(&weak.unwrap(), Action::Remove, None)
});
*/
    let weak = ui.as_weak();
    logic.on_remove_all(move || {
        let Some(ui) = weak.upgrade() else { return; };
        optional_parts::remove_all(&ui);
    });

    /*
    logic.on_update({
        let weak = weak.clone(); *
        move |name| start_action(&weak.unwrap(), Action::Update, Some(&name))
});
*/
    let weak = ui.as_weak();
    logic.on_update(move |name| {
        let Some(ui) = weak.upgrade() else { return; };
        start_action(&ui, Action::Update, Some(&[name.as_str()]));
    });

    let weak = ui.as_weak();
    logic.on_update_selected(move || {
        let Some(ui) = weak.upgrade() else { return; };
        update_selected(&ui);
    });

    //======================================================================================================================================================================
    let weak = ui.as_weak();
    logic.on_remove(move |name| {
        let Some(ui) = weak.upgrade() else { return; };
        start_action(&ui, Action::Remove, Some(&[name.as_str()]));
    });

    logic.on_open_guide(open_guide);

    let weak = ui.as_weak();
    logic.on_ppa_confirm(move || {
        let Some(ui) = weak.upgrade() else { return; };
        ui.global::<InstallLogic>().set_ppa_ask(false);
        run_action(&ui, Action::Install, None, true);
    });

    let weak = ui.as_weak();
    logic.on_xrizer_use_path(move || {
        let Some(ui) = weak.upgrade() else { return; };
        use_xrizer_path(&ui);
    });

    let weak = ui.as_weak();
    logic.on_aur_self_install(move || {
        let Some(ui) = weak.upgrade() else { return; };
        close_aur_popup(&ui);
        ui.global::<InstallLogic>().set_status(i18n::tr("aur_manual_hint").into());
    });

    let weak = ui.as_weak();
    logic.on_aur_auto_install(move || {
        let Some(ui) = weak.upgrade() else { return; };
        start_aur_install(&ui);
    });

    let weak = ui.as_weak();
    logic.on_aur_close(move || {
        let Some(ui) = weak.upgrade() else { return; };
        close_aur_popup(&ui);
    });

    let weak = ui.as_weak();
    logic.on_apk_install(move || {
        let Some(ui) = weak.upgrade() else { return; };
        ui.global::<InstallLogic>().set_apk_close_popup(true);
    });

    let weak = ui.as_weak();
    logic.on_apk_install_now(move || {
        let Some(ui) = weak.upgrade() else { return; };
        ui.global::<InstallLogic>().set_apk_close_popup(false);
        start_apk_install(&ui);
    });

    let weak = ui.as_weak();
    logic.on_adb_install(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        start_adb_install(&ui, index);
    });

    let weak = ui.as_weak();
    logic.on_apk_download(move || {
        let Some(ui) = weak.upgrade() else { return; };
        start_apk_download(&ui);
    });

    logic.on_apk_cancel(wivrn_apk::cancel);
    logic.on_open_meta_store(open_meta_store);
}

fn current_helper(ui: &MainWindow) -> PackageHelper {
    PackageHelper::from_name(&ui.global::<InstallLogic>().get_current_helper())
}

fn fill_helpers(ui: &MainWindow) {
    let logic = ui.global::<InstallLogic>();
    let helpers = install::available_helpers();
    let names: Vec<SharedString> = helpers.iter().map(|h| h.name().into()).collect();
    logic.set_helpers(ModelRc::new(VecModel::from(names)));

    let current = logic.get_current_helper();
    let preferred = if install::wivrn_flatpak_only() { PackageHelper::Flatpak.name() } else { "" };
    if !helpers.iter().any(|h| h.name() == current.as_str())
        && let Some(pick) = helpers.iter().find(|h| h.name() == preferred).or(helpers.first())
        {
            logic.set_current_helper(pick.name().into());
        }
}

fn check_or_show(ui: &MainWindow) {
    if !ppa::wanted() || install::wivrn_flatpak_installed() || shell::find_in_path("wivrn-server") {
        choose_apt(ui);
        start_job(ui, None, Jobs::NONE, false);
        return;
    }
    let logic = ui.global::<InstallLogic>();
    logic.set_busy(true);
    logic.set_status(i18n::tr("apt_checking").into());
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let support = ppa::check();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            choose_apt(&ui);
            start_job_with(&ui, None, Jobs::NONE, false, support_text(support));
        });
    });
}

fn choose_apt(ui: &MainWindow) {
    let native = shell::find_in_path("wivrn-server");
    let better = install::available_helpers().contains(&PackageHelper::Apt) && !install::wivrn_flatpak_only() && (native || ppa::known() == Some(Support::Yes));
    if better && !APT_CHOSEN.swap(true, Ordering::SeqCst) {
        ui.global::<InstallLogic>().set_current_helper(PackageHelper::Apt.name().into());
    }
}

fn support_text(support: Support) -> String {
    let codename = ppa::codename();
    let name = if wivrn_deb::active() { "Debian 13".to_string() } else if codename.is_empty() { "Debian".to_string() } else { format!("Ubuntu {codename}") };
    let key = match support {
        Support::Yes if wivrn_deb::active() => "deb_support_yes",
        Support::Yes => "apt_support_yes",
        Support::No => "apt_support_no",
        Support::Unknown => "apt_support_unknown",
    };
    i18n::tr(key).replace("{name}", &name)
}

fn show_states(ui: &MainWindow, states: Vec<ComponentState>) {
    let rows: Vec<ComponentRow> = states
    .iter()
    .map(|s| ComponentRow {
        name: s.name.into(),
         packages: s.packages.join(", ").into(),
         installed: s.installed,
         version: s.version.clone().into(),
         new_version: s.new_version.clone().into(),
         has_update: !s.new_version.is_empty(),
         selected: !s.new_version.is_empty(),
    })
    .collect();

    let update_count = rows.iter().filter(|row| row.has_update).count() as i32;
    let logic = ui.global::<InstallLogic>();
    logic.set_update_count(update_count);
    logic.set_components(ModelRc::new(VecModel::from(rows)));
    steam_access::refresh(ui);
}

fn set_all_installed(ui: &MainWindow, all_installed: bool) {
    ui.global::<InstallLogic>().set_all_installed(all_installed);

    let value = if all_installed { "true" } else { "false" };
    if settings::get(ALL_INSTALLED).as_deref() != Some(value) {
        settings::set(ALL_INSTALLED, value);
    }

    let tab = ui.get_active_tab();
    if !all_installed && tab != INSTALL_TAB && tab != SETTINGS_TAB {
        ui.set_active_tab(INSTALL_TAB);
    }
}

fn job_status(weak: &slint::Weak<MainWindow>, text: String) {
    let _ = weak.upgrade_in_event_loop(move |ui| {
        ui.global::<InstallLogic>().set_status(text.into());
    });
}

fn run_xrizer_job(weak: &slint::Weak<MainWindow>, job: XrizerJob) -> Option<XrizerOutcome> {
    match job {
        XrizerJob::Nothing => None,
        XrizerJob::Install => {
            let report = |text: String| job_status(weak, text);
            Some(match xrizer_github::install(&report) {
                Ok((path, tag)) => {
                    let shown = path.display().to_string();
                    let already_set = wivrn_config::compat_path().as_deref() == Some(shown.as_str());
                    XrizerOutcome {
                        text: i18n::tr("xrizer_status_done")
                        .replace("{tag}", &tag)
                        .replace("{path}", &shown),
                 ask_path: if already_set { String::new() } else { shown },
                    }
                }
                Err(text) => XrizerOutcome { text, ask_path: String::new() },
            })
        }
        XrizerJob::Remove => {
            let folder = xrizer_github::install_dir().display().to_string();
            let key = if xrizer_github::uninstall() {
                wivrn_config::clear_compat_path(&folder);
                "xrizer_removed"
            } else {
                "xrizer_not_ours"
            };
            Some(XrizerOutcome {
                text: i18n::tr(key).replace("{path}", &folder),
                 ask_path: String::new(),
            })
        }
    }
}

fn run_opencomposite_job(weak: &slint::Weak<MainWindow>, job: XrizerJob) -> Option<String> {
    match job {
        XrizerJob::Nothing => None,
        XrizerJob::Install => {
            let report = |text: String| job_status(weak, text);
            Some(match opencomposite_gitlab::install(&report) {
                Ok((path, version)) => i18n::tr("opencomposite_status_done").replace("{version}", &version).replace("{path}", &path.display().to_string()),
                Err(text) => text,
            })
        }
        XrizerJob::Remove => {
            let folder = opencomposite_gitlab::install_dir().display().to_string();
            let removed = opencomposite_gitlab::uninstall();
            if removed {
                wivrn_config::clear_compat_path(&folder);
            }
            let key = if removed { "xrizer_removed" } else { "xrizer_not_ours" };
            Some(i18n::tr(key).replace("xrizer", opencomposite_gitlab::NAME).replace("{path}", &folder))
        }
    }
}

fn use_opencomposite_first(helper: PackageHelper) -> bool {
    let folder = if opencomposite_gitlab::is_installed() {
        Some(opencomposite_gitlab::install_dir())
    } else if helper == PackageHelper::Dnf {
        openvr_compat::opencomposite()
    } else {
        None
    };
    folder.is_some_and(|folder| xrizer_ask::start_with(&folder))
}

fn start_job(ui: &MainWindow, command: Option<String>, jobs: Jobs, check_install: bool) {
    start_job_with(ui, command, jobs, check_install, String::new());
}

fn start_job_with(ui: &MainWindow, command: Option<String>, jobs: Jobs, check_install: bool, note: String) {
    let logic = ui.global::<InstallLogic>();
    let helper = current_helper(ui);

    if (command.is_some() || jobs != Jobs::NONE) && lock::active() {
        logic.set_status(i18n::tr("lock_blocked").into());
        return;
    }

    if command.is_some() && !shell::terminal_available() {
        logic.set_status(i18n::tr("install_no_terminal").into());
        return;
    }

    logic.set_busy(true);
    let job = JOB_ID.fetch_add(1, Ordering::SeqCst) + 1;

    match &command {
        Some(cmd) => logic.set_status(i18n::tr("install_running").replace("{cmd}", cmd).into()),
        None => logic.set_status(i18n::tr("pkg_checking").into()),
    }

    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let packages = command.is_some();
        if let Some(cmd) = command {
            shell::run_in_terminal(&cmd);
        }

        let outcome = run_xrizer_job(&weak, jobs.xrizer);
        let opencomposite = run_opencomposite_job(&weak, jobs.opencomposite);
        let first = (jobs.opencomposite == XrizerJob::Install || check_install) && use_opencomposite_first(helper);

        let states = install::check_components(helper, false);

        let all_installed = install::wivrn_flatpak_only() || states.iter().all(|s| s.installed);
        let missing: Vec<&str> = if check_install {
            states.iter().filter(|s| !s.installed).map(|s| s.name).collect()
        } else {
            Vec::new()
        };
        let missing_text = missing.join(", ");

        let _ = weak.upgrade_in_event_loop(move |ui| {
            show_states(&ui, states);
            set_all_installed(&ui, all_installed);
            let logic = ui.global::<InstallLogic>();
            logic.set_busy(false);

            let mut lines: Vec<String> = Vec::new();
            if let Some(outcome) = outcome {
                lines.push(outcome.text);
                if !outcome.ask_path.is_empty() && !first {
                    logic.set_xrizer_ask_path(outcome.ask_path.into());
                }
            }
            lines.extend(opencomposite);
            if first {
                lines.push(i18n::tr("opencomposite_first"));
            }
            if packages && check_install && missing_text.is_empty() && helper == PackageHelper::Apt {
                lines.push(i18n::tr("apt_relogin"));
            }
            if !note.is_empty() {
                lines.push(note);
            }
            if !missing_text.is_empty() {
                lines.push(i18n::tr("install_missing").replace("{names}", &missing_text));
                if helper == PackageHelper::Apt && missing_text.contains("WiVRn") && !wivrn_deb::active() {
                    lines.push(i18n::tr("apt_ppa_hint"));
                }
            }
            if lines.is_empty() {
                lines.push(i18n::tr("install_ready"));
            }
            logic.set_status(lines.join("\n").into());
            if check_install && missing_text.is_empty() {
                optional_parts::install_wanted(&ui);
            }
            if packages && !check_install {
                vr_runtime::after_remove(&ui);
            }
        });

        let with_updates = install::check_components(helper, true);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            if JOB_ID.load(Ordering::SeqCst) == job {
                show_states(&ui, with_updates);
            }
        });
    });
}

fn start_action(ui: &MainWindow, action: Action, names: Option<&[&str]>) {
    if action == Action::Install && open_aur_popup(ui, false) {
        return;
    }
    fill_helpers(ui);
    run_action(ui, action, names, false);
}

pub fn remove_components(ui: &MainWindow) {
    start_action(ui, Action::Remove, None);
}

fn update_selected(ui: &MainWindow) {
    let logic = ui.global::<InstallLogic>();
    let names: Vec<String> = logic
    .get_components()
    .iter()
    .filter(|row| row.has_update && row.selected)
    .map(|row| row.name.to_string())
    .collect();

    if names.is_empty() {
        logic.set_status(i18n::tr("update_none_selected").into());
        return;
    }

    let list: Vec<&str> = names.iter().map(String::as_str).collect();
    start_action(ui, Action::Update, Some(&list));
}

fn run_action(ui: &MainWindow, action: Action, names: Option<&[&str]>, ppa_ok: bool) {
    let helper = current_helper(ui);

    let xrizer_row = names.is_none_or(|list| list.contains(&install::XRIZER_NAME));
    let xrizer_here = install::xrizer_from_github(helper) && xrizer_row;
    let xrizer = match action {
        Action::Install
        if xrizer_here
            && !xrizer_github::is_installed()
            && !install::package_installed(helper, install::XRIZER_NAME) =>
            {
                XrizerJob::Install
            }
            Action::Remove if xrizer_here && xrizer_github::is_installed() => XrizerJob::Remove,
            Action::Update if xrizer_here && xrizer_github::installed_tag().is_some() => XrizerJob::Install,
            _ => XrizerJob::Nothing,
    };

    let opencomposite_here = install::opencomposite_from_gitlab(helper) && names.is_none_or(|list| list.contains(&install::OPENCOMPOSITE_NAME));
    let opencomposite = match action {
        Action::Install if opencomposite_here && !opencomposite_gitlab::is_installed() => XrizerJob::Install,
        Action::Remove if opencomposite_here && opencomposite_gitlab::is_installed() => XrizerJob::Remove,
        Action::Update if opencomposite_here && opencomposite_gitlab::installed_version().is_some() => XrizerJob::Install,
        _ => XrizerJob::Nothing,
    };
    let jobs = Jobs { xrizer, opencomposite };

    let mut packages = install::packages_for(helper, names);
    if action == Action::Install && helper == PackageHelper::Apt && shell::find_in_path("wivrn-server") {
        packages.clear();
    }
    if action == Action::Remove {
        if xrizer_here {
            packages.push(install::XRIZER_NAME);
        }
        packages = install::installed_only(helper, packages);
    }
    let wants_wivrn = !packages.is_empty();
    let mut command = install::command_for(helper, action, &packages);
    if action == Action::Install && helper == PackageHelper::Apt && jobs != Jobs::NONE && !shell::find_in_path("curl") {
        command = Some(install::with_curl(command));
    }

    if command.is_none() && jobs == Jobs::NONE {
        let text = if action == Action::Remove {
            i18n::tr("install_nothing_to_remove")
        } else {
            i18n::tr("install_unsupported").replace("{helper}", helper.name())
        };
        ui.global::<InstallLogic>().set_status(text.into());
        return;
    }

    if action == Action::Update
        && helper == PackageHelper::Dnf
        && command.is_some()
        && jobs == Jobs::NONE
        && let Some(center) = install::open_software_center()
        {
            ui.global::<InstallLogic>()
            .set_status(i18n::tr("fedora_update_opened").replace("{app}", &center).into());
            return;
        }

        let needs_repo = action == Action::Install
        && wants_wivrn
        && command.is_some()
        && match helper {
            PackageHelper::Apt => !wivrn_deb::active() && !install::apt_ppa_added(),
            PackageHelper::Emerge => !install::guru_enabled(),
            _ => false,
        };
        if needs_repo && helper == PackageHelper::Apt && ppa::known() == Some(Support::No) {
            ui.global::<InstallLogic>().set_status(support_text(Support::No).into());
            return;
        }
        if needs_repo && !ppa_ok {
            ui.global::<InstallLogic>().set_ppa_ask(true);
            return;
        }

        start_job(ui, command, jobs, action == Action::Install);
}

fn open_guide() {
    let _ = std::process::Command::new("xdg-open").arg(NATIVE_GUIDE_URL).spawn();
}

fn use_xrizer_path(ui: &MainWindow) {
    let logic = ui.global::<InstallLogic>();
    let folder = logic.get_xrizer_ask_path().to_string();
    logic.set_xrizer_ask_path(SharedString::new());

    let text = match wivrn_config::set_compat_path(std::path::Path::new(&folder)) {
        Ok(()) => i18n::tr("xrizer_status_set").replace("{path}", &folder),
        Err(e) => e,
    };
    logic.set_status(text.into());
}

fn toggle_arch_flatpak(ui: &MainWindow, on: bool) {
    if on {
        ui.global::<InstallLogic>().set_flatpak_warn_popup(true);
        return;
    }
    apply_arch_flatpak(ui, false);
}

fn apply_arch_flatpak(ui: &MainWindow, on: bool) {
    install::set_arch_flatpak(on);
    fill_helpers(ui);
    start_job(ui, None, Jobs::NONE, false);
    if on && !shell::find_in_path("flatpak") {
        ui.global::<InstallLogic>().set_status(i18n::tr("arch_flatpak_missing").into());
    }
}

fn flatpak_warn_answer(ui: &MainWindow, yes: bool) {
    let logic = ui.global::<InstallLogic>();
    logic.set_flatpak_warn_popup(false);
    logic.set_arch_flatpak(yes);
    if yes {
        apply_arch_flatpak(ui, true);
    }
}

fn open_aur_popup(ui: &MainWindow, on_start: bool) -> bool {
    let Some(distro) = install::aur_helper_missing() else {
        return false;
    };
    let logic = ui.global::<InstallLogic>();
    logic.set_aur_command(install::aur_helper_command(distro).into());
    logic.set_aur_on_start(on_start);
    logic.set_aur_dont_show(false);
    logic.set_aur_missing_popup(true);
    true
}

fn close_aur_popup(ui: &MainWindow) {
    let logic = ui.global::<InstallLogic>();
    if logic.get_aur_on_start() && logic.get_aur_dont_show() {
        settings::set(AUR_POPUP_HIDDEN, "true");
    }
    logic.set_aur_missing_popup(false);
}

fn start_aur_install(ui: &MainWindow) {
    close_aur_popup(ui);
    let logic = ui.global::<InstallLogic>();

    if !shell::terminal_available() {
        logic.set_status(i18n::tr("install_no_terminal").into());
        return;
    }

    let command = logic.get_aur_command().to_string();
    logic.set_busy(true);
    logic.set_status(i18n::tr("aur_installing").into());

    let weak = ui.as_weak();
    std::thread::spawn(move || {
        shell::run_in_terminal(&command);
        let installed = install::aur_helper_missing().is_none();

        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<InstallLogic>();
            logic.set_busy(false);
            if installed {
                fill_helpers(&ui);
                run_action(&ui, Action::Install, None, false);
            } else {
                logic.set_status(i18n::tr("aur_failed").into());
            }
        });
    });
}

fn apk_status(weak: &slint::Weak<MainWindow>, text: String) {
    let _ = weak.upgrade_in_event_loop(move |ui| {
        ui.global::<InstallLogic>().set_apk_status(text.into());
    });
}

fn apk_can_cancel(weak: &slint::Weak<MainWindow>, on: bool) {
    let _ = weak.upgrade_in_event_loop(move |ui| {
        ui.global::<InstallLogic>().set_apk_can_cancel(on);
    });
}

fn apk_job(weak: &slint::Weak<MainWindow>) -> String {
    let retry = |next: u32, max: u32| {
        apk_status(
            weak,
            i18n::tr("apk_status_headset_retry")
            .replace("{n}", &next.to_string())
            .replace("{max}", &max.to_string()),
        );
    };
    let Some(serial) = wivrn_apk::wait_for_serial(&retry) else {
        if wivrn_apk::cancelled() {
            return i18n::tr("apk_status_cancelled");
        }
        let _ = weak.upgrade_in_event_loop(|ui| {
            ui.global::<InstallLogic>().set_no_headset_popup(true);
        });
        return i18n::tr("apk_status_no_headset");
    };

    apk_status(weak, i18n::tr("apk_status_lookup"));
    let server = wivrn_apk::server_version();
    let Some((release, matched)) = wivrn_apk::pick_release(server) else {
        return i18n::tr("apk_status_no_release");
    };

    let server_text = server.map(|(a, b)| format!("{}.{}", a, b)).unwrap_or_default();
    let info = match matched {
        Match::Yes => i18n::tr("apk_match_server"),
        Match::No => i18n::tr("apk_no_match_server"),
        Match::Unknown => i18n::tr("apk_server_unknown"),
    }
    .replace("{server}", &server_text)
    .replace("{tag}", &release.tag);

    let report = |text: String| apk_status(weak, format!("{}\n{}", info, text));
    let apk = match wivrn_apk::download(&release, &report) {
        Ok(path) => path,
        Err(text) => return text,
    };

    apk_can_cancel(weak, false);
    apk_status(weak, i18n::tr("apk_status_installing").replace("{serial}", &serial));

    match wivrn_apk::install(&serial, &apk) {
        Ok(()) => {
            let done = i18n::tr("apk_status_installed").replace("{tag}", &release.tag);
            // warning version not == not touch
            if matched == Match::No { format!("{}\n{}", done, info) } else { done }
        }
        Err(e) => i18n::tr("apk_status_install_failed").replace("{err}", &e),
    }
}

fn ask_adb_install(ui: &MainWindow) {
    let logic = ui.global::<InstallLogic>();
    logic.set_apk_status(i18n::tr("apk_no_adb").into());
    let (methods, preferred) = tools_tab::install_choices(ADB_TOOL);
    if methods.is_empty() {
        return;
    }
    logic.set_adb_methods(ModelRc::new(VecModel::from(methods)));
    logic.set_adb_method_index(preferred);
    logic.set_adb_popup(true);
}

fn start_adb_install(ui: &MainWindow, index: i32) {
    let logic = ui.global::<InstallLogic>();
    logic.set_adb_popup(false);
    match tools_tab::install_for(ui, ADB_TOOL, index, adb_progress, adb_installed) {
        Ok(()) => {
            logic.set_apk_busy(true);
            logic.set_apk_can_cancel(false);
            logic.set_apk_status(i18n::tr("apk_adb_installing").into());
        }
        Err(text) => logic.set_apk_status(text.into()),
    }
}

fn adb_progress(ui: &MainWindow, text: String) {
    ui.global::<InstallLogic>().set_apk_status(text.into());
}

fn adb_installed(ui: &MainWindow, result: Result<(), String>) {
    let logic = ui.global::<InstallLogic>();
    logic.set_apk_busy(false);
    match result {
        Ok(()) if wivrn_apk::adb_available() => start_apk_install(ui),
        Ok(()) => logic.set_apk_status(i18n::tr("apk_adb_missing_after").into()),
        Err(text) => logic.set_apk_status(text.into()),
    }
}

fn start_apk_install(ui: &MainWindow) {
    let logic = ui.global::<InstallLogic>();
    if !wivrn_apk::adb_available() {
        ask_adb_install(ui);
        return;
    }
    wivrn_apk::reset_cancel();
    logic.set_apk_busy(true);
    logic.set_apk_can_cancel(true);
    logic.set_apk_status(i18n::tr("apk_status_search_headset").into());

    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let text = apk_job(&weak);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<InstallLogic>();
            logic.set_apk_busy(false);
            logic.set_apk_can_cancel(false);
            logic.set_apk_status(text.into());
        });
    });
}

fn start_apk_download(ui: &MainWindow) {
    let logic = ui.global::<InstallLogic>();
    wivrn_apk::reset_cancel();
    logic.set_apk_busy(true);
    logic.set_apk_can_cancel(true);

    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let text = match rfd::FileDialog::new().pick_folder() {
            None => String::new(), // abgebrochen
                       Some(dir) => {
                           apk_status(&weak, i18n::tr("apk_status_lookup"));
                           match wivrn_apk::pick_release(wivrn_apk::server_version()) {
                               None => i18n::tr("apk_status_no_release"),
                       Some((release, _)) => {
                           let report = |text: String| apk_status(&weak, text);
                           match wivrn_apk::download_to(&release, &dir, &report) {
                               Ok(file) => {
                                   let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
                                   i18n::tr("apk_status_saved")
                                   .replace("{path}", &file.display().to_string())
                               }
                               Err(text) => text,
                           }
                       }
                           }
                       }
        };
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let logic = ui.global::<InstallLogic>();
            logic.set_apk_busy(false);
            logic.set_apk_status(text.into());
        });
    });
}

fn open_meta_store() {
    let _ = std::process::Command::new("xdg-open").arg(META_STORE_URL).spawn();
}
