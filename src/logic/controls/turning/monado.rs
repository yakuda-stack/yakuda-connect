// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::{Path, PathBuf};

use libmonado::{ClientLogic, ClientState, Monado, Pose, ReferenceSpaceType};
use openxr as xr;

use crate::logic::controls::turning::math::M34;

const NAME: &str = "yakuda-connect-turning";
const FRAME_EXT: &[u8] = b"XR_VALVE_frame_controller_interaction\0";

const PROFILES: &[(&str, &str)] = &[
    ("/interaction_profiles/valve/frame_controller_valve", "/user/hand/right/input/thumbstick"),
    ("/interaction_profiles/meta/touch_controller_plus", "/user/hand/right/input/thumbstick"),
    ("/interaction_profiles/oculus/touch_controller", "/user/hand/right/input/thumbstick"),
    ("/interaction_profiles/valve/index_controller", "/user/hand/right/input/thumbstick"),
    ("/interaction_profiles/microsoft/motion_controller", "/user/hand/right/input/thumbstick"),
];

pub fn find_runtime_json() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("XR_RUNTIME_JSON") {
        return Some(PathBuf::from(p));
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let config_home = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| home.map(|h| h.join(".config")));
    let config_dirs = std::env::var("XDG_CONFIG_DIRS").unwrap_or_else(|_| "/etc/xdg".into());
    let active = config_home
        .into_iter()
        .chain(config_dirs.split(':').filter(|d| !d.is_empty()).map(PathBuf::from))
        .map(|d| d.join("openxr/1/active_runtime.json"));
    let installed = ["/usr/share/openxr/1/openxr_wivrn.json", "/usr/share/openxr/1/openxr_monado.json"]
        .into_iter()
        .map(PathBuf::from);
    active.chain(installed).find(|p| p.exists())
}

pub fn server_present() -> bool {
    let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from) else { return true };
    dir.join("wivrn/comp_ipc").exists() || dir.join("monado_comp_ipc").exists()
}

fn libmonado_path(json: &Path) -> Result<PathBuf, String> {
    let text = std::fs::read_to_string(json).map_err(|e| format!("reading {}: {e}", json.display()))?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("parsing {}: {e}", json.display()))?;
    let lib = v["runtime"]["MND_libmonado_path"]
        .as_str()
        .ok_or_else(|| format!("{} names no libmonado (MND_libmonado_path)", json.display()))?;
    let lib = PathBuf::from(lib);
    Ok(if lib.is_absolute() {
        lib
    } else {
        let real = std::fs::canonicalize(json).unwrap_or_else(|_| json.to_path_buf());
        real.parent().map(|d| d.join(&lib)).unwrap_or(lib)
    })
}

pub struct Stick {
    pub x: f32,
    pub y: f32,
    pub active: bool,
}

#[derive(Default)]
pub struct Events {
    pub quit: bool,
}

fn pose_to_m34(p: &Pose) -> M34 {
    M34::from_pose(
        [p.orientation.v.x, p.orientation.v.y, p.orientation.v.z, p.orientation.s],
        [p.position.x, p.position.y, p.position.z],
    )
}

fn m34_to_pose(m: &M34) -> Pose {
    let q = m.quaternion();
    let t = m.translation();
    Pose {
        position: mint::Vector3 { x: t[0], y: t[1], z: t[2] },
        orientation: mint::Quaternion { v: mint::Vector3 { x: q[0], y: q[1], z: q[2] }, s: q[3] },
    }
}

pub struct MonadoBackend {
    stick: xr::Action<xr::Vector2f>,
    set: xr::ActionSet,
    view: xr::Space,
    stage: xr::Space,
    session: xr::Session<xr::Headless>,
    instance: xr::Instance,
    _entry: xr::Entry,
    mnd: Monado,
    buf: xr::EventDataBuffer,
    running: bool,
    focused: bool,
}

fn xr_err(what: &str) -> impl Fn(xr::sys::Result) -> String + '_ {
    move |e| format!("{what}: {e}")
}

impl MonadoBackend {
    pub fn connect(json: &Path) -> Result<Self, String> {
        let lib = libmonado_path(json)?;
        let mnd = Monado::create(&lib).map_err(|e| format!("libmonado ({}): {e:?}", lib.display()))?;

        let entry = unsafe { xr::Entry::load(&()) }.map_err(|e| format!("OpenXR loader: {e}"))?;
        let avail = entry.enumerate_extensions().map_err(xr_err("enumerating extensions"))?;
        if !avail.mnd_headless {
            return Err("the runtime has no XR_MND_headless".into());
        }
        if !avail.khr_convert_timespec_time {
            return Err("the runtime has no XR_KHR_convert_timespec_time".into());
        }
        let mut exts = xr::ExtensionSet::default();
        exts.mnd_headless = true;
        exts.khr_convert_timespec_time = true;
        exts.meta_touch_controller_plus = avail.meta_touch_controller_plus;
        let frame_ext = avail.other.iter().any(|e| e.as_slice() == FRAME_EXT);
        if frame_ext {
            exts.other.push(FRAME_EXT.to_vec());
        }

        let instance = entry
            .create_instance(
                &xr::ApplicationInfo {
                    application_name: NAME,
                    application_version: 1,
                    engine_name: NAME,
                    engine_version: 1,
                    api_version: xr::Version::new(1, 0, 0),
                },
                &exts,
                &[],
                &(),
            )
            .map_err(xr_err("creating the OpenXR instance"))?;
        let system = instance
            .system(xr::FormFactor::HEAD_MOUNTED_DISPLAY)
            .map_err(xr_err("finding the headset"))?;
        let (session, _waiter, _stream) = unsafe {
            instance.create_session::<xr::Headless>(system, &xr::headless::SessionCreateInfo {})
        }
        .map_err(xr_err("creating the headless session"))?;

        let set = instance.create_action_set("turn", "Turning", 0).map_err(xr_err("action set"))?;
        let stick = set
            .create_action::<xr::Vector2f>("stick", "Turn stick (left/right)", &[])
            .map_err(xr_err("stick action"))?;
        for (profile, input) in PROFILES {
            let (Ok(p), Ok(i)) = (instance.string_to_path(profile), instance.string_to_path(input)) else {
                continue;
            };
            let _ = instance.suggest_interaction_profile_bindings(p, &[xr::Binding::new(&stick, i)]);
        }
        session.attach_action_sets(&[&set]).map_err(xr_err("attaching actions"))?;
        let view = session
            .create_reference_space(xr::ReferenceSpaceType::VIEW, xr::Posef::IDENTITY)
            .map_err(xr_err("view space"))?;
        let stage = session
            .create_reference_space(xr::ReferenceSpaceType::STAGE, xr::Posef::IDENTITY)
            .map_err(xr_err("stage space"))?;

        Ok(Self {
            stick,
            set,
            view,
            stage,
            session,
            instance,
            _entry: entry,
            mnd,
            buf: xr::EventDataBuffer::new(),
            running: false,
            focused: false,
        })
    }

    pub fn focused(&self) -> bool {
        self.focused
    }

    pub fn poll_events(&mut self) -> Result<Events, String> {
        let mut ev = Events::default();
        loop {
            let event = self.instance.poll_event(&mut self.buf).map_err(xr_err("polling events"))?;
            let Some(event) = event else { break };
            match event {
                xr::Event::SessionStateChanged(e) => {
                    let state = e.state();
                    match state {
                        xr::SessionState::READY if !self.running => {
                            self.session
                                .begin(xr::ViewConfigurationType::PRIMARY_STEREO)
                                .map_err(xr_err("beginning the session"))?;
                            self.running = true;
                        }
                        xr::SessionState::STOPPING => {
                            let _ = self.session.end();
                            self.running = false;
                        }
                        xr::SessionState::EXITING | xr::SessionState::LOSS_PENDING => ev.quit = true,
                        _ => {}
                    }
                    self.focused = state == xr::SessionState::FOCUSED;
                }
                xr::Event::InstanceLossPending(_) => ev.quit = true,
                _ => {}
            }
        }
        Ok(ev)
    }

    pub fn read_stick(&self) -> Result<Stick, String> {
        self.session
            .sync_actions(&[xr::ActiveActionSet::new(&self.set)])
            .map_err(xr_err("syncing actions"))?;
        let s = self.stick.state(&self.session, xr::Path::NULL).map_err(xr_err("stick state"))?;
        Ok(Stick { x: s.current_state.x, y: s.current_state.y, active: s.is_active })
    }

    fn stage_offset(&self) -> Result<M34, String> {
        self.mnd
            .get_reference_space_offset(ReferenceSpaceType::Stage)
            .map(|p| pose_to_m34(&p))
            .map_err(|e| format!("reading the STAGE offset: {e:?}"))
    }

    pub fn transform_origins(&self, m: &M34) -> Result<Vec<(u32, M34)>, String> {
        let list = self.mnd.tracking_origins().map_err(|e| format!("listing tracking origins: {e:?}"))?;
        let mut out = Vec::new();
        for o in list {
            let Ok(cur) = o.get_offset() else { continue };
            let new = m.mul(&pose_to_m34(&cur));
            if o.set_offset(m34_to_pose(&new)).is_ok() {
                out.push((o.id, new));
            }
        }
        if out.is_empty() {
            return Err("no tracking origin accepted the turn".into());
        }
        Ok(out)
    }

    pub fn primary_app(&self) -> Option<String> {
        let clients = self.mnd.clients().ok()?;
        for mut c in clients {
            let Ok(name) = c.name() else { continue };
            if [NAME, "vrturner", "wayvr"].contains(&name.as_str()) {
                continue;
            }
            if c.state().is_ok_and(|s| s.contains(ClientState::ClientPrimaryApp)) {
                return Some(name);
            }
        }
        None
    }

    pub fn head_root(&self) -> Result<Option<[f32; 3]>, String> {
        let now = self.instance.now().map_err(xr_err("reading the time"))?;
        let loc = self.view.locate(&self.stage, now).map_err(xr_err("locating the headset"))?;
        if !loc.location_flags.contains(xr::SpaceLocationFlags::POSITION_VALID) {
            return Ok(None);
        }
        let p = loc.pose.position;
        Ok(Some(self.stage_offset()?.apply([p.x, p.y, p.z])))
    }
}
