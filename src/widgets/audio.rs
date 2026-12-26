use crate::logic::audio::auto;
use crate::logic::audio::devices::{self, Device, Group, Kind};
use crate::logic::config::settings;
use crate::logic::system::i18n;
use crate::{AudioLogic, MainWindow};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;

const ORIGINAL_KEY: &str = "audio_mic_original";

thread_local! {
    static SCAN: RefCell<Scan> = RefCell::new(Scan::default());
}

#[derive(Default)]
struct Scan {
    sources: Vec<Device>,
    sinks: Vec<Device>,
    source: String,
    sink: String,
}

pub fn setup(ui: &MainWindow) {
    let logic = ui.global::<AudioLogic>();
    logic.set_available(devices::available());
    logic.set_return_enabled(auto::return_enabled());

    let weak = ui.as_weak();
    logic.on_refresh(move || {
        let Some(ui) = weak.upgrade() else { return; };
        ui.global::<AudioLogic>().set_error("".into());
        scan(&ui);
    });

    let weak = ui.as_weak();
    logic.on_set_mic(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        set_mic(&ui, index);
    });

    let weak = ui.as_weak();
    logic.on_reset_mic(move || {
        let Some(ui) = weak.upgrade() else { return; };
        reset_mic(&ui);
    });

    let weak = ui.as_weak();
    logic.on_vr_mic_chosen(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        choose(&ui, Kind::Source, index);
    });

    let weak = ui.as_weak();
    logic.on_vr_sound_chosen(move |index| {
        let Some(ui) = weak.upgrade() else { return; };
        choose(&ui, Kind::Sink, index);
    });

    logic.on_return_changed(auto::set_return_enabled);

    let weak = ui.as_weak();
    auto::spawn(move || {
        let _ = weak.upgrade_in_event_loop(|ui| scan(&ui));
    });
}

pub fn shutdown() {
    auto::release();
}

pub fn refresh(ui: &MainWindow) {
    show(ui);
}

fn scan(ui: &MainWindow) {
    if !devices::available() {
        return;
    }
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let result = Scan {
            sources: devices::list(Kind::Source),
            sinks: devices::list(Kind::Sink),
            source: devices::default(Kind::Source),
            sink: devices::default(Kind::Sink),
        };
        let _ = weak.upgrade_in_event_loop(move |ui| {
            SCAN.set(result);
            show(&ui);
        });
    });
}

fn show(ui: &MainWindow) {
    let logic = ui.global::<AudioLogic>();
    SCAN.with_borrow(|scan| {
        let mics: Vec<SharedString> = scan.sources.iter().map(|device| label(device, Kind::Source).into()).collect();
        let active = scan.sources.iter().position(|device| device.name == scan.source);
        logic.set_mics(ModelRc::new(VecModel::from(mics)));
        logic.set_mic_index(active.unwrap_or(0) as i32);
        logic.set_mic_active(active.map(|index| i18n::tr("audio_mic_active").replace("{name}", &label(&scan.sources[index], Kind::Source))).unwrap_or_default().into());

        let (choices, index) = choices(Kind::Source, &scan.sources);
        logic.set_vr_mics(choices);
        logic.set_vr_mic_index(index);
        let (choices, index) = self::choices(Kind::Sink, &scan.sinks);
        logic.set_vr_sounds(choices);
        logic.set_vr_sound_index(index);

        let status = auto::status();
        logic.set_connected(status.connected);
        logic.set_status(if status.connected { connected_text(scan) } else { i18n::tr("audio_waiting") }.into());
        let missing: Vec<String> = status.missing.iter().map(|kind| i18n::tr("audio_missing").replace("{name}", &chosen_text(*kind))).collect();
        logic.set_warning(missing.join("\n").into());
    });
    logic.set_can_reset(original().is_some());
}

fn connected_text(scan: &Scan) -> String {
    if scan.source.is_empty() || scan.sink.is_empty() {
        return i18n::tr("audio_connected_plain");
    }
    let mic_text = if devices::is_headset(&scan.source) { Some(i18n::tr("audio_headset_mic")) } else { None };
    let text = |list: &[Device], name: &str, kind| list.iter().find(|device| device.name == name).map_or_else(|| name.to_string(), |device| label(device, kind));
    i18n::tr("audio_connected")
        .replace("{mic}", &mic_text.unwrap_or_else(|| text(&scan.sources, &scan.source, Kind::Source)))
        .replace("{sound}", &text(&scan.sinks, &scan.sink, Kind::Sink))
}

fn choices(kind: Kind, list: &[Device]) -> (ModelRc<SharedString>, i32) {
    let chosen = auto::choice(kind);
    let mut labels: Vec<SharedString> = vec![i18n::tr("audio_keep").into(), i18n::tr(headset_key(kind)).into()];
    labels.extend(pc_devices(list).map(|device| SharedString::from(label(device, kind))));
    let index = match chosen.as_str() {
        "" => 0,
        auto::HEADSET => 1,
        name => pc_devices(list).position(|device| device.name == name).map_or_else(
            || {
                labels.push(format!("{} ({})", auto::choice_text(kind), i18n::tr("audio_unplugged")).into());
                labels.len() - 1
            },
            |index| index + 2,
        ),
    };
    (ModelRc::new(VecModel::from(labels)), index as i32)
}

fn choose(ui: &MainWindow, kind: Kind, index: i32) {
    SCAN.with_borrow(|scan| {
        let list = if kind == Kind::Source { &scan.sources } else { &scan.sinks };
        match index {
            0 => auto::set_choice(kind, "", ""),
            1 => auto::set_choice(kind, auto::HEADSET, ""),
            _ => {
                if let Some(device) = pc_devices(list).nth(index as usize - 2) {
                    auto::set_choice(kind, &device.name, &label(device, kind));
                }
            }
        }
    });
    show(ui);
}

fn set_mic(ui: &MainWindow, index: i32) {
    let chosen = SCAN.with_borrow(|scan| scan.sources.get(index as usize).map(|device| (device.name.clone(), scan.source.clone())));
    let Some((name, before)) = chosen else { return; };
    if name != before && !before.is_empty() && original().is_none() {
        settings::set(ORIGINAL_KEY, &before);
    }
    apply(ui, name);
}

fn reset_mic(ui: &MainWindow) {
    if let Some(name) = original() {
        settings::set(ORIGINAL_KEY, "");
        apply(ui, name);
    }
}

fn apply(ui: &MainWindow, name: String) {
    let ok = devices::set_default(Kind::Source, &name);
    ui.global::<AudioLogic>().set_error(if ok { String::new() } else { i18n::tr("audio_failed") }.into());
    scan(ui);
}

fn original() -> Option<String> {
    settings::get(ORIGINAL_KEY).filter(|name| !name.is_empty())
}

fn pc_devices(list: &[Device]) -> impl Iterator<Item = &Device> {
    list.iter().filter(|device| !devices::is_headset(&device.name))
}

fn chosen_text(kind: Kind) -> String {
    if auto::choice(kind) == auto::HEADSET { i18n::tr(headset_key(kind)) } else { auto::choice_text(kind) }
}

fn headset_key(kind: Kind) -> &'static str {
    match kind {
        Kind::Source => "audio_headset_mic",
        Kind::Sink => "audio_headset_sound",
    }
}

fn label(device: &Device, kind: Kind) -> String {
    if device.name == kind.headset() {
        return i18n::tr("audio_headset");
    }
    match (kind, device.group) {
        (Kind::Source, Group::Virtual) => format!("{} ({})", device.text, i18n::tr("audio_virtual")),
        (Kind::Source, Group::Monitor) => format!("{} ({})", device.text, i18n::tr("audio_monitor")),
        _ => device.text.clone(),
    }
}
