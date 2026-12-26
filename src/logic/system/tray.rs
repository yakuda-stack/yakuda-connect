use crate::logic::system::shell;
use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{MenuItem, StandardItem};
use std::sync::{Arc, Mutex, MutexGuard};

const ID: &str = "yakuda-connect";
const TITLE: &str = "Yakuda Connect";
const WATCHER_ARGS: [&str; 3] = ["--user", "status", "org.kde.StatusNotifierWatcher"];

#[derive(Clone, Copy)]
pub enum Action {
    Toggle,
    Server,
    Quit,
}

#[derive(Clone, Default)]
pub struct Labels {
    pub show: String,
    pub hide: String,
    pub start: String,
    pub stop: String,
    pub quit: String,
}

type Callback = Arc<dyn Fn(Action) + Send + Sync>;

struct YcTray {
    icon: Vec<ksni::Icon>,
    labels: Labels,
    visible: bool,
    server_running: bool,
    on_action: Callback,
}

impl ksni::Tray for YcTray {
    fn id(&self) -> String {
        ID.to_string()
    }

    fn title(&self) -> String {
        TITLE.to_string()
    }

    fn icon_name(&self) -> String {
        ID.to_string()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        self.icon.clone()
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        (self.on_action)(Action::Toggle);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            item(if self.visible { &self.labels.hide } else { &self.labels.show }, Action::Toggle),
            MenuItem::Separator,
            item(if self.server_running { &self.labels.stop } else { &self.labels.start }, Action::Server),
            MenuItem::Separator,
            item(&self.labels.quit, Action::Quit),
        ]
    }
}

static HANDLE: Mutex<Option<Handle<YcTray>>> = Mutex::new(None);

fn lock_handle() -> MutexGuard<'static, Option<Handle<YcTray>>> {
    HANDLE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn available() -> bool {
    shell::run_ok("busctl", &WATCHER_ARGS)
}

pub fn running() -> bool {
    lock_handle().as_ref().is_some_and(|handle| !handle.is_closed())
}

pub fn start(icon: Vec<ksni::Icon>, labels: Labels, on_action: impl Fn(Action) + Send + Sync + 'static) -> bool {
    if running() {
        return true;
    }
    let tray = YcTray {
        icon,
        labels,
        visible: true,
        server_running: false,
        on_action: Arc::new(on_action),
    };
    match tray.spawn() {
        Ok(handle) => {
            *lock_handle() = Some(handle);
            true
        }
        Err(_) => false,
    }
}

pub fn stop() {
    if let Some(handle) = lock_handle().take() {
        let _ = handle.shutdown();
    }
}

pub fn set_visible(visible: bool) {
    update(|tray| tray.visible = visible);
}

pub fn set_server_running(running: bool) {
    update(|tray| tray.server_running = running);
}

pub fn set_labels(labels: Labels) {
    update(|tray| tray.labels = labels.clone());
}

pub fn icon_from_rgba(width: u32, height: u32, rgba: &[u8]) -> ksni::Icon {
    let data = rgba.as_chunks::<4>().0.iter().flat_map(|px| [px[3], px[0], px[1], px[2]]).collect();
    ksni::Icon { width: width as i32, height: height as i32, data }
}

fn update(edit: impl FnOnce(&mut YcTray)) {
    if let Some(handle) = lock_handle().as_ref() {
        handle.update(edit);
    }
}

fn item(label: &str, action: Action) -> MenuItem<YcTray> {
    StandardItem {
        label: label.to_string(),
        activate: Box::new(move |tray: &mut YcTray| (tray.on_action)(action)),
        ..Default::default()
    }
    .into()
}
