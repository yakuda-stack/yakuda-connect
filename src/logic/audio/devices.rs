use crate::logic::system::shell;

const MIC_PREFIXES: [&str; 3] = ["alsa_input.", "bluez_input.", "bluez_source."];
const OUTPUT_PREFIXES: [&str; 3] = ["alsa_output.", "bluez_output.", "bluez_sink."];
const MONITOR: &str = ".monitor";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Sink,
    Source,
}

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Eq, Ord)]
pub enum Group {
    Real,
    Virtual,
    Monitor,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub name: String,
    pub text: String,
    pub group: Group,
}

impl Kind {
    pub const ALL: [Kind; 2] = [Kind::Source, Kind::Sink];

    pub fn word(self) -> &'static str {
        match self {
            Kind::Sink => "sink",
            Kind::Source => "source",
        }
    }

    pub fn headset(self) -> &'static str {
        match self {
            Kind::Sink => "wivrn.sink",
            Kind::Source => "wivrn.source",
        }
    }
}

pub fn available() -> bool {
    shell::find_in_path("pactl")
}

pub fn list(kind: Kind) -> Vec<Device> {
    let mut devices = parse(&pactl(&["list", &format!("{}s", kind.word())]), kind);
    devices.sort_by_key(|device| (device.group, device.text.to_lowercase()));
    devices
}

pub fn default(kind: Kind) -> String {
    pactl(&[&format!("get-default-{}", kind.word())]).trim().to_string()
}

pub fn set_default(kind: Kind, name: &str) -> bool {
    shell::run_ok("pactl", &[&format!("set-default-{}", kind.word()), name])
}

#[allow(dead_code)]
pub fn headset_has(kind: Kind) -> bool {
    list(kind).iter().any(|device| device.name == kind.headset())
}

pub fn is_headset(name: &str) -> bool {
    name.to_lowercase().contains("wivrn")
}

pub fn is_pc(name: &str) -> bool {
    !name.is_empty() && !is_headset(name) && !name.ends_with(MONITOR)
}

fn pactl(args: &[&str]) -> String {
    let mut all = vec!["LC_ALL=C", "pactl"];
    all.extend(args);
    shell::run("env", &all)
}

fn parse(text: &str, kind: Kind) -> Vec<Device> {
    let head = match kind {
        Kind::Sink => "Sink #",
        Kind::Source => "Source #",
    };
    let mut blocks: Vec<Vec<&str>> = Vec::new();
    for line in text.lines() {
        if line.starts_with(head) {
            blocks.push(Vec::new());
        } else if let Some(block) = blocks.last_mut() {
            block.push(line.trim());
        }
    }
    blocks.iter().filter_map(|block| device(block, kind)).collect()
}

fn device(block: &[&str], kind: Kind) -> Option<Device> {
    let value = |key: &str| block.iter().find_map(|line| line.strip_prefix(key)).map(str::trim).unwrap_or_default();
    let name = value("Name:");
    if name.is_empty() {
        return None;
    }
    let of_sink = value("Monitor of Sink:");
    let monitor = kind == Kind::Source && (name.ends_with(MONITOR) || !["", "n/a", "none"].contains(&of_sink.to_lowercase().as_str()));
    let description = value("Description:");
    let text = if description.is_empty() { readable(name) } else { description.to_string() };
    Some(Device { name: name.to_string(), text, group: group(name, kind, monitor) })
}

fn group(name: &str, kind: Kind, monitor: bool) -> Group {
    let starts = |prefixes: &[&str]| prefixes.iter().any(|prefix| name.starts_with(prefix));
    match kind {
        Kind::Source if monitor && starts(&OUTPUT_PREFIXES) => Group::Monitor,
        Kind::Source if !monitor && starts(&MIC_PREFIXES) => Group::Real,
        Kind::Sink if starts(&OUTPUT_PREFIXES) => Group::Real,
        _ => Group::Virtual,
    }
}

fn readable(name: &str) -> String {
    let short = MIC_PREFIXES.iter().chain(&OUTPUT_PREFIXES).find_map(|prefix| name.strip_prefix(prefix)).unwrap_or(name);
    let short = short.strip_suffix(MONITOR).unwrap_or(short).replace('_', " ").replace('.', " · ");
    short.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCES: &str = "Source #50\n\tState: SUSPENDED\n\tName: alsa_output.pci-0.hdmi.monitor\n\tDescription: Monitor of HDMI\n\tMonitor of Sink: alsa_output.pci-0.hdmi\n\nSource #51\n\tName: alsa_input.usb-Blue_Yeti-00.analog-stereo\n\tDescription: \n\tMonitor of Sink: n/a\n\nSource #52\n\tName: pipeweaver_mic.monitor\n\tDescription: PipeWeaver\n\tMonitor of Sink: pipeweaver_mic\n\nSource #53\n\tName: wivrn.source\n\tDescription: WiVRn microphone\n\tMonitor of Sink: n/a\n";

    #[test]
    fn sorts_microphones_virtual_sources_and_monitors() {
        let list = parse(SOURCES, Kind::Source);
        let groups: Vec<Group> = list.iter().map(|device| device.group).collect();
        assert_eq!(groups, [Group::Monitor, Group::Real, Group::Virtual, Group::Virtual]);
        assert_eq!(list[1].text, "usb-Blue Yeti-00 · analog-stereo");
        assert_eq!(list[2].text, "PipeWeaver");
    }

    #[test]
    fn headset_and_monitors_are_no_pc_devices() {
        assert!(is_pc("alsa_input.usb-Blue_Yeti-00.analog-stereo"));
        assert!(!is_pc("wivrn.source"));
        assert!(!is_pc("alsa_output.pci-0.hdmi.monitor"));
        assert!(!is_pc(""));
    }
}
