#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    Left,
    Right,
    Single,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Button,
    Trigger,
    Joystick,
    Trackpad,
    Pinch,
    Pose,
    Skeleton,
    Vibration,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Button => "button",
            Kind::Trigger => "trigger",
            Kind::Joystick => "joystick",
            Kind::Trackpad => "trackpad",
            Kind::Pinch => "pinch",
            Kind::Pose => "pose",
            Kind::Skeleton => "skeleton",
            Kind::Vibration => "vibration",
        }
    }

    fn is_key(self) -> bool {
        !matches!(self, Kind::Pose | Kind::Skeleton | Kind::Vibration)
    }
}

pub struct Input {
    pub path: &'static str,
    pub kind: Kind,
    side: Option<Side>,
    parts: &'static str,
    order: u8,
    pub point: (f32, f32),
}

impl Input {
    pub fn has_click(&self) -> bool {
        self.parts.contains('c')
    }

    pub fn has_touch(&self) -> bool {
        self.parts.contains('t')
    }

    pub fn has_value(&self) -> bool {
        self.parts.contains('v')
    }

    pub fn has_force(&self) -> bool {
        self.parts.contains('f')
    }

    pub fn name(&self) -> &'static str {
        self.path.rsplit('/').next().unwrap_or(self.path)
    }
}

const fn input(path: &'static str, kind: Kind, side: Option<Side>, parts: &'static str, order: u8, point: (f32, f32)) -> Input {
    Input { path, kind, side, parts, order, point }
}

pub struct Controller {
    pub id: &'static str,
    pub label: &'static str,
    pub handed: bool,
    pub area: (f32, f32, f32, f32),
    inputs: &'static [Input],
}

pub const DEFAULT: &str = "oculus_touch";

pub static ALL: [Controller; 7] = [
    Controller { id: "gamepad", label: "Gamepad", handed: false, area: (8.0, 2.0, 210.0, 142.0), inputs: GAMEPAD },
    Controller { id: "knuckles", label: "Valve Index (Knuckles)", handed: true, area: (0.0, 4.0, 66.0, 108.0), inputs: KNUCKLES },
    Controller { id: "oculus_touch", label: "Oculus / Meta Touch", handed: true, area: (0.0, 0.0, 125.0, 160.0), inputs: OCULUS_TOUCH },
    Controller { id: "rift", label: "Oculus Rift", handed: false, area: (4.0, -4.0, 190.0, 126.0), inputs: RIFT },
    Controller { id: "svl_hand_interaction_augmented", label: "Hand-Tracking (SVL Hand Interaction)", handed: true, area: (8.0, 0.0, 70.0, 82.0), inputs: SVL_HAND_INTERACTION_AUGMENTED },
    Controller { id: "vive_controller", label: "HTC Vive Controller", handed: true, area: (30.0, 0.0, 68.0, 140.0), inputs: VIVE_CONTROLLER },
    Controller { id: "vive_focus3_controller", label: "HTC Vive Focus 3 Controller", handed: true, area: (6.0, -2.0, 60.0, 78.0), inputs: VIVE_FOCUS3_CONTROLLER },
];

impl Controller {
    pub fn hand_path(&self, side: Side) -> &'static str {
        match side {
            Side::Left => "/user/hand/left",
            Side::Right => "/user/hand/right",
            Side::Single if self.id == "rift" => "/user/head",
            Side::Single => "",
        }
    }

    pub fn sides(&self) -> &'static [Side] {
        if self.handed { &[Side::Left, Side::Right] } else { &[Side::Single] }
    }

    pub fn all(&self, side: Side) -> Vec<&'static Input> {
        self.inputs.iter().filter(|input| side == Side::Single || input.side.is_none_or(|own| own == side)).collect()
    }

    pub fn keys(&self, side: Side) -> Vec<&'static Input> {
        let mut keys: Vec<&Input> = self.all(side).into_iter().filter(|input| input.kind.is_key()).collect();
        keys.sort_by_key(|input| (input.order, input.name(), input.path));
        keys
    }
}

const GAMEPAD: &[Input] = &[
    input("/input/a", Kind::Button, None, "c", 1, (174.0, 89.0)),
    input("/input/b", Kind::Button, None, "c", 2, (192.0, 73.0)),
    input("/input/back", Kind::Button, None, "c", 16, (130.0, 75.0)),
    input("/input/dpad_down", Kind::Button, None, "c", 11, (84.0, 117.0)),
    input("/input/dpad_left", Kind::Button, None, "c", 13, (71.0, 106.0)),
    input("/input/dpad_right", Kind::Button, None, "c", 14, (94.0, 106.0)),
    input("/input/dpad_up", Kind::Button, None, "c", 12, (84.0, 97.0)),
    input("/input/guide", Kind::Button, None, "c", 17, (113.0, 52.0)),
    input("/input/trigger_left", Kind::Trigger, None, "v", 7, (49.0, 13.0)),
    input("/input/trigger_right", Kind::Trigger, None, "v", 8, (176.0, 13.0)),
    input("/input/joystick_left", Kind::Joystick, None, "c", 5, (52.0, 84.0)),
    input("/input/joystick_right", Kind::Joystick, None, "c", 6, (145.0, 114.0)),
    input("/input/shoulder_left", Kind::Button, None, "c", 9, (50.0, 28.0)),
    input("/input/shoulder_right", Kind::Button, None, "c", 10, (177.0, 28.0)),
    input("/input/start", Kind::Button, None, "c", 15, (94.0, 75.0)),
    input("/input/x", Kind::Button, None, "c", 3, (159.0, 75.0)),
    input("/input/y", Kind::Button, None, "c", 4, (175.0, 60.0)),
];

const KNUCKLES: &[Input] = &[
    input("/input/system", Kind::Button, None, "ct", 1, (34.0, 45.0)),
    input("/input/a", Kind::Button, None, "ct", 6, (26.0, 42.0)),
    input("/input/b", Kind::Button, None, "ct", 5, (18.0, 37.0)),
    input("/input/trigger", Kind::Trigger, None, "ctv", 2, (11.0, 60.0)),
    input("/input/trackpad", Kind::Trackpad, None, "tf", 3, (27.0, 37.0)),
    input("/input/grip", Kind::Trigger, None, "tvf", 7, (47.0, 86.0)),
    input("/input/thumbstick", Kind::Joystick, None, "ct", 4, (31.0, 26.0)),
    input("/input/pinch", Kind::Pinch, None, "", 8, (27.0, 37.0)),
    input("/input/finger/index", Kind::Trigger, None, "", 100, (56.0, 86.0)),
    input("/input/finger/middle", Kind::Trigger, None, "", 101, (56.0, 86.0)),
    input("/input/finger/ring", Kind::Trigger, None, "", 102, (56.0, 86.0)),
    input("/input/finger/pinky", Kind::Trigger, None, "", 103, (56.0, 86.0)),
    input("/pose/raw", Kind::Pose, None, "", 99, (5.0, 35.0)),
    input("/pose/base", Kind::Pose, None, "", 99, (65.0, 136.0)),
    input("/pose/handgrip", Kind::Pose, None, "", 99, (56.0, 95.0)),
    input("/pose/grip", Kind::Pose, None, "", 99, (56.0, 95.0)),
    input("/pose/tip", Kind::Pose, None, "", 99, (5.0, 35.0)),
    input("/pose/gdc2015", Kind::Pose, None, "", 99, (5.0, 35.0)),
    input("/input/skeleton/left", Kind::Skeleton, Some(Side::Left), "", 99, (5.0, 35.0)),
    input("/input/skeleton/right", Kind::Skeleton, Some(Side::Right), "", 99, (5.0, 35.0)),
    input("/output/haptic", Kind::Vibration, None, "", 99, (5.0, 35.0)),
];

const OCULUS_TOUCH: &[Input] = &[
    input("/input/joystick", Kind::Joystick, None, "ct", 2, (54.0, 31.0)),
    input("/input/trigger", Kind::Trigger, None, "tv", 1, (22.0, 85.0)),
    input("/input/grip", Kind::Trigger, None, "tv", 3, (100.0, 86.0)),
    input("/input/a", Kind::Button, Some(Side::Right), "ct", 4, (70.0, 49.0)),
    input("/input/b", Kind::Button, Some(Side::Right), "ct", 5, (54.0, 55.0)),
    input("/input/x", Kind::Button, Some(Side::Left), "ct", 4, (70.0, 49.0)),
    input("/input/y", Kind::Button, Some(Side::Left), "ct", 5, (54.0, 55.0)),
    input("/input/system", Kind::Button, Some(Side::Left), "ct", 0, (72.0, 39.0)),
    input("/input/thumbrest", Kind::Button, None, "t", 99, (70.0, 65.0)),
    input("/input/skeleton/right", Kind::Skeleton, Some(Side::Right), "", 99, (11.0, 150.0)),
    input("/input/skeleton/left", Kind::Skeleton, Some(Side::Left), "", 99, (11.0, 150.0)),
    input("/output/haptic", Kind::Vibration, None, "", 99, (72.0, 39.0)),
    input("/pose/raw", Kind::Pose, None, "", 99, (14.0, 16.0)),
    input("/pose/base", Kind::Pose, None, "", 99, (11.0, 150.0)),
    input("/pose/handgrip", Kind::Pose, None, "", 99, (24.0, 86.0)),
    input("/pose/tip", Kind::Pose, None, "", 99, (14.0, 16.0)),
    input("/pose/openxr_aim", Kind::Pose, None, "", 99, (14.0, 16.0)),
    input("/pose/openxr_grip", Kind::Pose, None, "", 99, (24.0, 86.0)),
];

const RIFT: &[Input] = &[
    input("/proximity", Kind::Button, None, "", 99, (60.0, 60.0)),
    input("/input/remote_dpad/down", Kind::Button, None, "", 99, (142.0, 48.0)),
    input("/input/remote_dpad/up", Kind::Button, None, "", 99, (142.0, 6.0)),
    input("/input/remote_dpad/left", Kind::Button, None, "", 99, (122.0, 25.0)),
    input("/input/remote_dpad/right", Kind::Button, None, "", 99, (162.0, 25.0)),
    input("/input/remote_dpad/enter", Kind::Button, None, "c", 99, (142.0, 25.0)),
    input("/input/remote_back", Kind::Button, None, "c", 99, (142.0, 64.0)),
    input("/input/tap", Kind::Button, None, "c", 99, (60.0, 60.0)),
    input("/pose/raw", Kind::Pose, None, "", 99, (105.0, 200.0)),
    input("/input/system", Kind::Button, None, "", 99, (180.0, 110.0)),
    input("/pose/raw", Kind::Pose, None, "", 99, (63.0, 148.0)),
];

const SVL_HAND_INTERACTION_AUGMENTED: &[Input] = &[
    input("/input/index_pinch", Kind::Trigger, None, "v", 1, (15.0, 25.0)),
    input("/input/middle_pinch", Kind::Trigger, None, "v", 1, (35.0, 6.0)),
    input("/input/ring_pinch", Kind::Trigger, None, "v", 1, (47.0, 8.0)),
    input("/input/pinky_pinch", Kind::Trigger, None, "v", 3, (57.0, 15.0)),
    input("/input/grip", Kind::Trigger, None, "v", 3, (45.0, 50.0)),
    input("/input/index_point", Kind::Trigger, None, "t", 99, (25.0, 10.0)),
    input("/input/skeleton/right", Kind::Skeleton, Some(Side::Right), "", 99, (40.0, 50.0)),
    input("/input/skeleton/left", Kind::Skeleton, Some(Side::Left), "", 99, (40.0, 50.0)),
    input("/input/system", Kind::Button, Some(Side::Left), "c", 0, (72.0, 39.0)),
    input("/pose/raw", Kind::Pose, None, "", 99, (14.0, 16.0)),
    input("/pose/grip", Kind::Pose, None, "", 99, (14.0, 16.0)),
    input("/pose/tip", Kind::Pose, None, "", 99, (14.0, 16.0)),
    input("/output/haptic", Kind::Vibration, None, "", 99, (5.0, 35.0)),
];

const VIVE_CONTROLLER: &[Input] = &[
    input("/input/trackpad", Kind::Trackpad, None, "ct", 2, (66.0, 59.0)),
    input("/input/trigger", Kind::Trigger, None, "cv", 1, (41.0, 64.0)),
    input("/input/grip", Kind::Button, None, "c", 3, (52.0, 87.0)),
    input("/input/application_menu", Kind::Button, None, "c", 4, (64.0, 35.0)),
    input("/input/system", Kind::Button, None, "c", 5, (67.0, 81.0)),
    input("/input/skeleton/right", Kind::Skeleton, Some(Side::Right), "", 99, (62.0, 16.0)),
    input("/input/skeleton/left", Kind::Skeleton, Some(Side::Left), "", 99, (62.0, 16.0)),
    input("/pose/raw", Kind::Pose, None, "", 99, (62.0, 16.0)),
    input("/pose/base", Kind::Pose, None, "", 99, (65.0, 150.0)),
    input("/pose/handgrip", Kind::Pose, None, "", 99, (52.0, 86.0)),
    input("/pose/grip", Kind::Pose, None, "", 99, (52.0, 86.0)),
    input("/pose/openxr_handmodel", Kind::Pose, None, "", 99, (52.0, 86.0)),
    input("/pose/openxr_handmodel_r", Kind::Pose, None, "", 99, (52.0, 86.0)),
    input("/pose/tip", Kind::Pose, None, "", 99, (62.0, 16.0)),
    input("/pose/front", Kind::Pose, None, "", 99, (62.0, 16.0)),
    input("/pose/gdc2015", Kind::Pose, None, "", 99, (62.0, 16.0)),
    input("/output/haptic", Kind::Vibration, None, "", 99, (66.0, 59.0)),
];

const VIVE_FOCUS3_CONTROLLER: &[Input] = &[
    input("/input/joystick", Kind::Joystick, None, "ct", 1, (42.0, 18.0)),
    input("/input/trigger", Kind::Trigger, None, "ctv", 2, (37.0, 6.0)),
    input("/input/grip", Kind::Trigger, None, "ctv", 3, (20.0, 53.0)),
    input("/input/b", Kind::Button, Some(Side::Right), "ct", 4, (20.0, 23.0)),
    input("/input/a", Kind::Button, Some(Side::Right), "ct", 5, (27.0, 35.0)),
    input("/input/x", Kind::Button, Some(Side::Left), "ct", 6, (34.0, 33.0)),
    input("/input/y", Kind::Button, Some(Side::Left), "ct", 7, (25.0, 23.0)),
    input("/input/system", Kind::Button, Some(Side::Left), "ct", 0, (55.0, 33.0)),
    input("/input/skeleton/right", Kind::Skeleton, Some(Side::Right), "", 99, (25.0, 25.0)),
    input("/input/skeleton/left", Kind::Skeleton, Some(Side::Left), "", 99, (25.0, 25.0)),
    input("/output/haptic", Kind::Vibration, None, "", 99, (25.0, 25.0)),
    input("/pose/raw", Kind::Pose, None, "", 99, (25.0, 25.0)),
    input("/pose/base", Kind::Pose, None, "", 99, (25.0, 25.0)),
    input("/pose/handgrip", Kind::Pose, None, "", 99, (25.0, 25.0)),
    input("/pose/tip", Kind::Pose, None, "", 99, (25.0, 25.0)),
    input("/pose/openxr_aim", Kind::Pose, None, "", 99, (25.0, 25.0)),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_on_the_right_hand() {
        let touch = ALL.iter().find(|controller| controller.id == DEFAULT).unwrap_or(&ALL[0]);
        let names = |side| touch.keys(side).iter().map(|input| input.name()).collect::<Vec<_>>();
        assert_eq!(names(Side::Left), ["system", "trigger", "joystick", "grip", "x", "y", "thumbrest"]);
        assert_eq!(names(Side::Right), ["trigger", "joystick", "grip", "a", "b", "thumbrest"]);
        assert_eq!(ALL[0].keys(Side::Single).len(), 17);
    }
}
