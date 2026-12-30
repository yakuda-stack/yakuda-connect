use crate::logic::games::covers;
use crate::logic::mods::list::{self, Step};
use crate::logic::mods::mods_list::{self, Mod};
use crate::logic::mods::mod_updates::{self as updates, ModUpdate};
use crate::logic::mods::own_links;
use crate::logic::profiles::lock;
use crate::logic::system::{i18n, shell};
use crate::logic::tools::{appimage, catalog, icons, launch, status, steam};
use crate::tabs::{games_tab, tools_tab};
use crate::widgets::game_settings::Mood;
use crate::widgets::{add_mod, mod_setup, mod_updates, vr_check};
use crate::{MainWindow, ModRow, ModSetupLogic, ModTool, ModsLogic};
use slint::{ComponentHandle, Image, Model, ModelRc, VecModel};
use std::cell::RefCell;
use std::collections::HashMap;

const TOOLS: [(&str, bool); 1] = [("protontricks", false)];
const FLAT: i32 = 0;
const VR: i32 = 1;
const LAUNCHER: i32 = 2;
const OWN: i32 = 3;
const INSTALLED: i32 = 1;
const MISSING: i32 = 2;

thread_local! {
    static ROWS: RefCell<Vec<ModRow>> = const { RefCell::new(Vec::new()) };
    static COVERS: RefCell<HashMap<String, Image>> = RefCell::new(HashMap::new());
}

struct Info {
    entry: &'static Mod,
    installed: bool,
    ready: bool,
    differs: bool,
    optimizable: bool,
    tool: bool,
    step: usize,
    steps: usize,
    step_key: &'static str,
    update: String,
}

pub fn setup(ui: &MainWindow) {
    mod_setup::setup(ui);
    add_mod::setup(ui);
    mod_updates::setup(ui);
    let logic = ui.global::<ModsLogic>();

    let weak = ui.as_weak();
    logic.on_show(move || {
        let Some(ui) = weak.upgrade() else { return; };
        ui.global::<ModsLogic>().set_status("".into());
        refresh(&ui);
        load_covers(&ui);
    });

    let weak = ui.as_weak();
    logic.on_filter_changed(move || {
        let Some(ui) = weak.upgrade() else { return; };
        show_rows(&ui);
    });

    let weak = ui.as_weak();
    logic.on_run(move |appid, action| {
        let Some(ui) = weak.upgrade() else { return; };
        run(&ui, &appid, &action);
    });

    logic.on_open_site(|site| {
        shell::open_url(&site);
    });

    let weak = ui.as_weak();
    logic.on_remove_own(move |appid, site| {
        let Some(ui) = weak.upgrade() else { return; };
        if lock::active() {
            return;
        }
        if let Err(err) = own_links::remove(&appid, &site) {
            set_status(&ui, err, Mood::Bad);
        }
        refresh(&ui);
    });

    let weak = ui.as_weak();
    logic.on_tool_clicked(move |key| {
        let Some(ui) = weak.upgrade() else { return; };
        if ui.global::<ModsLogic>().get_tools().iter().any(|tool| tool.key == key && tool.installed) {
            start_tool(&ui, &key);
        } else {
            install_tool(&ui, &key);
        }
    });
}

pub fn refresh(ui: &MainWindow) {
    if ui.global::<ModSetupLogic>().get_open() {
        mod_setup::refresh(ui);
    }
    refresh_rows(ui);
    mod_updates::show(ui);
}

pub fn refresh_rows(ui: &MainWindow) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let apps: Vec<String> = steam::installed_apps().into_iter().map(|app| app.appid).collect();
        let updates = updates::available();
        let infos: Vec<Info> = list::mods().iter().filter(|entry| list::listed(&entry.appid)).map(|entry| read(entry, apps.contains(&entry.appid), &updates)).collect();
        let launchers: Vec<Info> = list::launchers().iter().map(|entry| read(entry, entry.tool.as_deref().is_some_and(list::tool_installed), &updates)).collect();
        for tool in list::launchers().iter().filter_map(|entry| catalog::find(&entry.appid)) {
            appimage::refresh_desktop_file(tool);
        }
        let links: Vec<(&Mod, bool)> = mods_list::list().links.iter().map(|entry| (entry, apps.contains(&entry.appid))).collect();
        let tools: Vec<(&str, bool, bool)> = TOOLS.iter().map(|(key, startable)| (*key, list::tool_installed(key), *startable)).collect();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let mut rows: Vec<ModRow> = infos.iter().map(row).collect();
            rows.extend(links.iter().map(|(entry, installed)| own_row(entry, *installed)));
            rows.sort_by_key(|row| !row.installed);
            rows.extend(launchers.iter().map(row));
            let tools: Vec<ModTool> = tools
            .into_iter()
            .filter_map(|(key, installed, startable)| Some(ModTool { key: key.into(), name: catalog::find(key)?.name.as_str().into(), installed, startable }))
            .collect();
            let logic = ui.global::<ModsLogic>();
            logic.set_tools(ModelRc::new(VecModel::from(tools)));
            logic.set_loaded(true);
            ROWS.set(rows);
            show_rows(&ui);
        });
    });
}

fn show_rows(ui: &MainWindow) {
    let logic = ui.global::<ModsLogic>();
    let filter = logic.get_filter();
    ROWS.with_borrow(|all| {
        let counts: Vec<i32> = (0..3).map(|filter| all.iter().filter(|row| fits(row, filter)).count() as i32).collect();
        let (launchers, games): (Vec<ModRow>, Vec<ModRow>) = all.iter().filter(|row| fits(row, filter)).cloned().partition(|row| row.kind == LAUNCHER);
        logic.set_counts(ModelRc::new(VecModel::from(counts)));
        logic.set_rows(ModelRc::new(VecModel::from(games)));
        logic.set_launchers(ModelRc::new(VecModel::from(launchers)));
    });
}

fn fits(row: &ModRow, filter: i32) -> bool {
    match filter {
        INSTALLED => row.installed,
        MISSING => !row.installed,
        _ => true,
    }
}

fn read(entry: &'static Mod, installed: bool, updates: &[ModUpdate]) -> Info {
    let steps = if installed { list::steps(&entry.appid) } else { Vec::new() };
    let open = steps.iter().position(Step::blocks);
    Info {
        entry,
        installed,
        ready: installed && list::ready(&entry.appid),
        differs: list::differs(&steps),
        optimizable: list::optimizable(&steps),
        tool: entry.tool.as_deref().is_some_and(list::tool_installed),
        step: open.unwrap_or_default() + 1,
        steps: steps.len(),
        step_key: open.map(|open| steps[open].key).unwrap_or_default(),
        update: if installed { update_text(&entry.appid, updates) } else { String::new() },
    }
}

fn update_text(appid: &str, updates: &[ModUpdate]) -> String {
    updates.iter().filter(|update| update.appid == appid).map(ModUpdate::change).collect::<Vec<_>>().join(" · ")
}

fn row(info: &Info) -> ModRow {
    let entry = info.entry;
    let tool = entry.tool.as_deref().and_then(catalog::find).map(|tool| tool.name.as_str()).unwrap_or_default();
    let with_tool = |key: &str| i18n::tr(key).replace("{name}", tool);
    let launcher = list::is_launcher(&entry.appid);
    let (status, button, action, mood) = if !info.installed && !launcher {
        (i18n::tr("mods_not_installed"), i18n::tr("mods_store_btn"), "store", Mood::Info)
    } else if entry.tool.is_some() {
        if info.tool {
            (with_tool("mods_tool_ready"), format!("▶ {}", if launcher { &entry.name } else { tool }), "tool-start", Mood::Good)
        } else {
            (with_tool("mods_tool_missing"), with_tool("mods_tool_install"), "tool-install", Mood::Info)
        }
    } else if info.ready {
        (i18n::tr(if info.differs { "mods_ready_differs" } else { "mods_ready" }), i18n::tr("mods_play_btn"), "play", Mood::Good)
    } else {
        let step = i18n::tr("mods_step").replace("{n}", &info.step.to_string()).replace("{all}", &info.steps.to_string());
        let button = if info.step > 1 { "mods_continue_btn" } else { "mods_setup_btn" };
        (format!("{step}: {}", i18n::tr(info.step_key)), i18n::tr(button), "open", Mood::Info)
    };
    ModRow {
        appid: entry.appid.as_str().into(),
        name: if launcher { tool.into() } else { entry.name.as_str().into() },
        initial: entry.name.chars().take(1).collect::<String>().into(),
        cover: cover(entry, launcher),
        kind: if launcher { LAUNCHER } else if entry.flat { FLAT } else { VR },
        installed: info.installed,
        info: i18n::tr(&entry.info).into(),
        status: status.into(),
        mood: mood as i32,
        button: button.into(),
        action: action.into(),
        own: false,
        site: entry.site.as_str().into(),
        update: info.update.as_str().into(),
        optimizable: info.optimizable,
    }
}

fn own_row(entry: &Mod, installed: bool) -> ModRow {
    let options: Vec<&str> = entry.rules.launch_options.iter().map(|toggle| toggle.arg.as_str()).collect();
    let status = if !installed {
        i18n::tr("mods_not_installed")
    } else if options.is_empty() {
        i18n::tr("own_mod_by_hand")
    } else {
        i18n::tr("own_mod_options_status").replace("{options}", &options.join(" "))
    };
    ModRow {
        appid: entry.appid.as_str().into(),
        name: format!("{} · {}", entry.name, entry.mod_name).into(),
        initial: entry.name.chars().take(1).collect::<String>().into(),
        cover: cover(entry, false),
        kind: OWN,
        installed,
        info: entry.info.as_str().into(),
        status: status.into(),
        mood: Mood::Info as i32,
        own: true,
        site: entry.site.as_str().into(),
        ..ModRow::default()
    }
}

fn cover(entry: &Mod, launcher: bool) -> Image {
    if launcher {
        let icon = catalog::find(&entry.appid).and_then(icons::cached);
        return icon.and_then(|path| Image::load_from_path(&path).ok()).unwrap_or_default();
    }
    COVERS.with_borrow(|covers| covers.get(&entry.appid).cloned()).unwrap_or_default()
}

fn run(ui: &MainWindow, appid: &str, action: &str) {
    let Some(entry) = list::find(appid) else { return; };
    match (action, entry.tool.as_deref()) {
        ("open", _) => mod_setup::show(ui, appid),
        ("update", _) => {
            if !mod_updates::update_game(ui, appid) {
                mod_setup::update(ui, appid);
            }
        }
        (list::OPTIMIZE, _) => mod_setup::optimize(ui, appid),
        ("play", _) => vr_check::before_start(ui, appid, &entry.name, move |ui| play(ui, entry)),
        ("store", _) => {
            shell::open_url(&format!("steam://store/{appid}"));
        }
        ("tool-start", Some(key)) => start_tool(ui, key),
        ("tool-install", Some(key)) => install_tool(ui, key),
        _ => {}
    }
}

fn play(ui: &MainWindow, entry: &Mod) {
    match steam::start_game(&entry.appid) {
        Ok(()) => set_status(ui, i18n::tr("games_starting").replace("{name}", &entry.name), Mood::Good),
        Err(err) => set_status(ui, err, Mood::Bad),
    }
}

pub fn start_tool(ui: &MainWindow, key: &str) {
    let Some(tool) = catalog::find(key) else { return; };
    let source = status::cached(key).unwrap_or_else(|| status::detect(tool));
    match launch::start(tool, &source) {
        Ok(()) => set_status(ui, i18n::tr("mods_tool_starting").replace("{name}", &tool.name), Mood::Good),
        Err(err) => set_status(ui, i18n::tr(err).replace("{name}", &tool.name), Mood::Bad),
    }
}

pub fn install_tool(ui: &MainWindow, key: &str) {
    let (ways, preferred) = tools_tab::install_choices(key);
    if ways.is_empty() {
        let name = catalog::find(key).map(|tool| tool.name.as_str()).unwrap_or_default();
        set_status(ui, i18n::tr("mods_tool_no_way").replace("{name}", name), Mood::Bad);
        return;
    }
    set_busy(ui, true);
    let started = tools_tab::install_for(ui, key, preferred, |ui, text| set_status(ui, text, Mood::Info), |ui, result| {
        set_busy(ui, false);
        match result {
            Ok(()) => set_status(ui, i18n::tr("mods_tool_done"), Mood::Info),
            Err(err) => set_status(ui, err, Mood::Bad),
        }
        refresh(ui);
        games_tab::check_states(ui);
    });
    if let Err(err) = started {
        set_busy(ui, false);
        set_status(ui, err, Mood::Bad);
    }
}

pub fn remove_tool(ui: &MainWindow, key: &str) {
    set_busy(ui, true);
    set_status(ui, i18n::tr("mods_program_removing"), Mood::Info);
    let started = tools_tab::remove_for(ui, key, |ui, text| set_status(ui, text, Mood::Info), |ui, result| {
        set_busy(ui, false);
        match result {
            Ok(()) => set_status(ui, i18n::tr("mods_program_removed"), Mood::Info),
            Err(err) => set_status(ui, err, Mood::Bad),
        }
        refresh(ui);
        games_tab::check_states(ui);
    });
    if let Err(err) = started {
        set_busy(ui, false);
        set_status(ui, err, Mood::Bad);
    }
}

pub fn set_busy(ui: &MainWindow, busy: bool) {
    ui.global::<ModsLogic>().set_busy(busy);
    ui.global::<ModSetupLogic>().set_busy(busy);
}

pub fn set_status(ui: &MainWindow, text: String, mood: Mood) {
    let mood = mood as i32;
    let setup = ui.global::<ModSetupLogic>();
    if setup.get_open() {
        setup.set_mood(mood);
        setup.set_status(text.into());
    } else {
        let logic = ui.global::<ModsLogic>();
        logic.set_mood(mood);
        logic.set_status(text.into());
    }
}

fn load_covers(ui: &MainWindow) {
    let missing: Vec<&str> = list::mods().iter().chain(&mods_list::list().links).map(|entry| entry.appid.as_str()).filter(|appid| !COVERS.with_borrow(|covers| covers.contains_key(*appid))).collect();
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        for appid in missing {
            let Some(pixels) = covers::load(appid).or_else(|| covers::download(appid).then(|| covers::load(appid)).flatten()) else { continue; };
            let _ = weak.upgrade_in_event_loop(move |ui| {
                let cover = Image::from_rgba8(pixels);
                ROWS.with_borrow_mut(|rows| rows.iter_mut().filter(|row| row.appid == appid).for_each(|row| row.cover = cover.clone()));
                COVERS.with_borrow_mut(|covers| covers.insert(appid.into(), cover));
                show_rows(&ui);
            });
        }
    });
}
