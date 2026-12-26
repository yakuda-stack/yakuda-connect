use crate::logic::profiles::lock;
use crate::logic::system::{i18n, shell};
use crate::logic::tools::own_tools::{self, Found, Origin};
use crate::tabs::tools_tab;
use crate::widgets::submit;
use crate::{AddToolLogic, MainWindow};
use slint::{ComponentHandle, Timer, TimerMode};
use std::cell::{Cell, RefCell};
use std::time::Duration;

const TYPING: Duration = Duration::from_millis(700);
const DEFAULT_CATEGORY: &str = "misc";

thread_local! {
    static TIMER: Timer = Timer::default();
    static ROUND: Cell<u32> = const { Cell::new(0) };
    static FOUND: RefCell<Option<Found>> = const { RefCell::new(None) };
    static FILLED: RefCell<(String, String)> = RefCell::default();
}

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<AddToolLogic>();
    logic.set_aur(shell::find_in_path("pacman"));

    let weak = ui.as_weak();
    logic.on_show(move || {
        let Some(ui) = weak.upgrade() else { return; };
        show(&ui);
    });

    let weak = ui.as_weak();
    logic.on_origin_changed(move || {
        let Some(ui) = weak.upgrade() else { return; };
        clear(&ui);
    });

    let weak = ui.as_weak();
    logic.on_source_edited(move || {
        let Some(ui) = weak.upgrade() else { return; };
        forget(&ui);
        let weak = ui.as_weak();
        TIMER.with(|timer| {
            timer.start(TimerMode::SingleShot, TYPING, move || {
                let Some(ui) = weak.upgrade() else { return; };
                check(&ui);
            });
        });
    });

    let weak = ui.as_weak();
    logic.on_pick(move || {
        let weak = weak.clone();
        std::thread::spawn(move || {
            let Some(path) = rfd::FileDialog::new().pick_file() else { return; };
            let _ = weak.upgrade_in_event_loop(move |ui| {
                clear(&ui);
                ui.global::<AddToolLogic>().set_source(path.to_string_lossy().as_ref().into());
                check(&ui);
            });
        });
    });

    let weak = ui.as_weak();
    logic.on_add(move |submit| {
        let Some(ui) = weak.upgrade() else { return; };
        add(&ui, submit);
    });

    let weak = ui.as_weak();
    logic.on_remove(move |key| {
        let Some(ui) = weak.upgrade() else { return; };
        if lock::active() {
            return;
        }
        match own_tools::remove(&key) {
            Ok(()) => tools_tab::reload(&ui),
            Err(err) => tools_tab::set_status(&ui, err),
        }
    });
}

fn show(ui: &MainWindow) {
    let logic = ui.global::<AddToolLogic>();
    let (keys, labels) = tools_tab::category_choices();
    logic.set_categories(labels);
    logic.set_category(keys.iter().position(|key| key == DEFAULT_CATEGORY).unwrap_or(0) as i32);
    logic.set_origin(0);
    clear(ui);
    logic.set_open(true);
}

fn clear(ui: &MainWindow) {
    let logic = ui.global::<AddToolLogic>();
    logic.set_source(Default::default());
    logic.set_name(Default::default());
    logic.set_desc(Default::default());
    submit::reset(ui);
    forget(ui);
}

fn forget(ui: &MainWindow) {
    ROUND.set(ROUND.get() + 1);
    FOUND.set(None);
    let logic = ui.global::<AddToolLogic>();
    logic.set_found(false);
    logic.set_checking(false);
    logic.set_detail(Default::default());
}

fn check(ui: &MainWindow) {
    let logic = ui.global::<AddToolLogic>();
    let origin = Origin::from_index(logic.get_origin());
    let source = logic.get_source().to_string();
    if source.trim().is_empty() {
        return;
    }
    logic.set_checking(true);
    let round = ROUND.get();
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let result = own_tools::check(origin, &source);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            if ROUND.get() == round {
                show_found(&ui, result);
            }
        });
    });
}

fn show_found(ui: &MainWindow, result: Result<Found, String>) {
    let logic = ui.global::<AddToolLogic>();
    logic.set_checking(false);
    match result {
        Ok(found) => {
            let (old_name, old_desc) = FILLED.replace((found.name.clone(), found.desc.clone()));
            if logic.get_name().is_empty() || logic.get_name() == old_name.as_str() {
                logic.set_name(found.name.as_str().into());
            }
            if logic.get_desc().is_empty() || logic.get_desc() == old_desc.as_str() {
                logic.set_desc(found.desc.as_str().into());
            }
            logic.set_detail(found.detail.as_str().into());
            logic.set_found(true);
            FOUND.set(Some(found));
        }
        Err(err) => logic.set_detail(err.into()),
    }
}

fn add(ui: &MainWindow, submit_too: bool) {
    let logic = ui.global::<AddToolLogic>();
    if lock::active() {
        return;
    }
    let (keys, _) = tools_tab::category_choices();
    let category = keys.get(logic.get_category() as usize).map_or(DEFAULT_CATEGORY, String::as_str);
    let Some(entry) = FOUND.with_borrow(|found| found.as_ref().map(|found| own_tools::entry(found, &logic.get_name(), category, &logic.get_desc()))) else {
        return;
    };
    if let Err(err) = own_tools::add(&entry) {
        submit::problem(ui, err);
        return;
    }
    tools_tab::reload(ui);
    let added = i18n::tr("own_tool_added").replace("{name}", &logic.get_name());
    if submit_too {
        submit::send(ui, added, own_tools::submission(&entry));
    } else {
        submit::finish(ui, added);
    }
}
