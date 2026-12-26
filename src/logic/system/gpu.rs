use crate::logic::install::distro::{self, Distro};
use crate::logic::install::wivrn_flatpak_only;
use crate::logic::system::shell;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

const DRM_DIR: &str = "/sys/class/drm";
const VENDOR_NAMES: &[(&str, &str)] = &[
    ("1002", "AMD"),
    ("10de", "NVIDIA"),
    ("8086", "Intel"),
    ("1af4", "Virtio"),
    ("15ad", "VMware"),
    ("1234", "QEMU"),
];
const VENDOR_KEYS: &[(&str, &str)] = &[("1002", "amd"), ("10de", "nvidia"), ("8086", "intel")];
const ICD_DIRS: &[&str] = &["/usr/share/vulkan/icd.d", "/etc/vulkan/icd.d", "/usr/local/share/vulkan/icd.d"];
const ICD_PREFIXES: &[(&str, &[&str])] = &[
    ("nvidia", &["nvidia_icd"]),
    ("amd", &["radeon_icd", "amd_icd"]),
    ("intel", &["intel_icd", "intel_hasvk"]),
];
const DEVICE_SELECT_LAYER: &str = "VkLayer_MESA_device_select.json";
const LAYER_DIRS: &[&str] = &[
    "/usr/share/vulkan/implicit_layer.d",
"/etc/vulkan/implicit_layer.d",
"/usr/local/share/vulkan/implicit_layer.d",
];

static CACHE: Mutex<Option<Vec<Gpu>>> = Mutex::new(None);

#[derive(Clone, Copy)]
pub enum Kind {
    Discrete,
    Unknown,
    Integrated,
    Cpu,
}

impl Kind {
    fn order(self) -> u8 {
        match self {
            Kind::Discrete => 0,
            Kind::Unknown => 1,
            Kind::Integrated => 2,
            Kind::Cpu => 3,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Kind::Discrete => "streaming_gpu_discrete",
            Kind::Integrated => "streaming_gpu_integrated",
            Kind::Cpu => "streaming_gpu_software",
            Kind::Unknown => "",
        }
    }
}

#[derive(Clone)]
pub struct Gpu {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    vendor: String,
    pci: String,
    render_node: String,
}

fn lock_cache() -> MutexGuard<'static, Option<Vec<Gpu>>> {
    CACHE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn cached() -> Option<Vec<Gpu>> {
    lock_cache().clone()
}

pub fn detect() -> Vec<Gpu> {
    let mut gpus = sys_gpus();
    let vulkan = vulkan_devices();
    let mut lspci = None;
    for gpu in &mut gpus {
        if let Some((name, kind)) = vulkan.get(&gpu.id) {
            gpu.kind = *kind;
            if !name.is_empty() {
                gpu.name = name.clone();
                continue;
            }
        }
        let names = lspci.get_or_insert_with(lspci_names);
        if let Some(name) = names.get(&gpu.pci) {
            gpu.name = name.clone();
        }
    }
    gpus.sort_by(|a, b| a.kind.order().cmp(&b.kind.order()).then_with(|| a.name.cmp(&b.name)));
    *lock_cache() = Some(gpus.clone());
    gpus
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).map(|text| text.trim().to_string()).unwrap_or_default()
}

fn hex_id(text: &str) -> String {
    let text = text.trim().to_lowercase();
    text.strip_prefix("0x").unwrap_or(&text).to_string()
}

fn lookup(table: &[(&str, &str)], vid: &str) -> Option<String> {
    table.iter().find(|(id, _)| *id == vid).map(|(_, value)| value.to_string())
}

fn is_card(name: &str) -> bool {
    name.strip_prefix("card").is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
}

fn is_pci_address(name: &str) -> bool {
    name.len() > 5 && name[..4].chars().all(|c| c.is_ascii_hexdigit()) && name.as_bytes()[4] == b':'
}

fn render_node(device: &Path) -> String {
    let Ok(entries) = fs::read_dir(device.join("drm")) else {
        return String::new();
    };
    let mut nodes: Vec<String> = entries
    .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
    .filter(|name| name.starts_with("renderD"))
    .collect();
    nodes.sort();
    nodes.first().map(|name| format!("/dev/dri/{name}")).unwrap_or_default()
}

fn sys_gpus() -> Vec<Gpu> {
    let Ok(entries) = fs::read_dir(DRM_DIR) else {
        return Vec::new();
    };
    let mut cards: Vec<String> = entries
    .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
    .filter(|name| is_card(name))
    .collect();
    cards.sort();

    let mut gpus: Vec<Gpu> = Vec::new();
    for card in cards {
        let Ok(device) = fs::canonicalize(Path::new(DRM_DIR).join(&card).join("device")) else {
            continue;
        };
        let vid = hex_id(&read(&device.join("vendor")));
        let did = hex_id(&read(&device.join("device")));
        if vid.is_empty() || did.is_empty() {
            continue;
        }
        let base = device.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        let pci = if is_pci_address(base) { base.to_string() } else { String::new() };
        let id = format!("{vid}:{did}");
        if gpus.iter().any(|gpu| gpu.id == id && gpu.pci == pci) {
            continue;
        }
        let vendor_name = lookup(VENDOR_NAMES, &vid).unwrap_or_else(|| vid.clone());
        gpus.push(Gpu {
            name: format!("{vendor_name} {did}"),
                  kind: Kind::Unknown,
                  vendor: lookup(VENDOR_KEYS, &vid).unwrap_or(vid),
                  render_node: render_node(&device),
                  id,
                  pci,
        });
    }
    gpus
}

fn vulkan_devices() -> HashMap<String, (String, Kind)> {
    let mut found = HashMap::new();
    let mut current: HashMap<String, String> = HashMap::new();
    let output = shell::run("vulkaninfo", &["--summary"]);
    for line in output.lines().chain(std::iter::once("GPU_END")) {
        let trimmed = line.trim();
        if trimmed.starts_with("GPU") && !trimmed.contains('=') {
            add_vulkan_device(&mut found, &current);
            current.clear();
            continue;
        }
        if let Some((key, value)) = trimmed.split_once('=') {
            current.insert(key.trim().to_string(), value.trim().to_string());
        }
    }
    found
}

fn add_vulkan_device(found: &mut HashMap<String, (String, Kind)>, device: &HashMap<String, String>) {
    let (Some(vid), Some(did)) = (device.get("vendorID"), device.get("deviceID")) else {
        return;
    };
    let device_type = device.get("deviceType").map(String::as_str).unwrap_or_default();
    let kind = if device_type.contains("INTEGRATED") {
        Kind::Integrated
    } else if device_type.contains("DISCRETE") {
        Kind::Discrete
    } else if device_type.contains("CPU") {
        Kind::Cpu
    } else {
        Kind::Unknown
    };
    let name = device.get("deviceName").cloned().unwrap_or_default();
    found.insert(format!("{}:{}", hex_id(vid), hex_id(did)), (name, kind));
}

fn lspci_names() -> HashMap<String, String> {
    shell::run("lspci", &["-D", "-mm", "-nn"])
    .lines()
    .filter_map(|line| {
        let parts: Vec<&str> = line.split('"').collect();
        let address = parts.first()?.trim();
        let vendor = short_vendor(strip_pci_id(parts.get(3)?));
        let device = strip_pci_id(parts.get(5)?);
        Some((address.to_string(), format!("{vendor} {device}").trim().to_string()))
    })
    .collect()
}

fn strip_pci_id(text: &str) -> &str {
    let text = text.trim();
    match text.rsplit_once(" [") {
        Some((head, tail)) if tail.len() == 5 && tail.ends_with(']') => head,
        _ => text,
    }
}

fn short_vendor(vendor: &str) -> &str {
    vendor
    .strip_suffix(']')
    .and_then(|rest| rest.rsplit_once('['))
    .map_or(vendor, |(_, short)| short)
}

pub fn vendor(chosen: &str) -> String {
    let gpus = sys_gpus();
    let find = |matches: &dyn Fn(&Gpu) -> bool| gpus.iter().find(|gpu| matches(gpu)).map(|gpu| gpu.vendor.clone());
    find(&|gpu| gpu.id == chosen).or_else(|| find(&|gpu| gpu.vendor == "nvidia")).or_else(|| find(&|_| true)).unwrap_or_default()
}

pub fn layer_missing() -> bool {
    !wivrn_flatpak_only() && !LAYER_DIRS.iter().any(|dir| Path::new(dir).join(DEVICE_SELECT_LAYER).is_file())
}

pub fn layer_install_command() -> &'static str {
    match distro::detect() {
        Distro::Arch | Distro::CachyOS => "sudo pacman -S vulkan-mesa-implicit-layers",
        Distro::Fedora => "sudo dnf install mesa-vulkan-drivers",
        Distro::Debian => "sudo apt install mesa-vulkan-drivers",
        _ => "",
    }
}

fn icd_files(vendor: &str) -> Vec<String> {
    let Some((_, prefixes)) = ICD_PREFIXES.iter().find(|(key, _)| *key == vendor) else {
        return Vec::new();
    };
    let mut files = Vec::new();
    for dir in ICD_DIRS {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| name.ends_with(".json") && prefixes.iter().any(|prefix| name.starts_with(prefix)))
        .collect();
        names.sort();
        files.extend(names.into_iter().map(|name| format!("{dir}/{name}")));
    }
    files
}

pub fn render_node_for_id(id: &str) -> String {
    if id.is_empty() {
        return String::new();
    }
    cached()
    .unwrap_or_else(sys_gpus)
    .into_iter()
    .find(|gpu| gpu.id == id)
    .map(|gpu| gpu.render_node)
    .unwrap_or_default()
}

pub fn env_for_id(id: &str) -> Vec<(String, String)> {
    if id.is_empty() {
        return Vec::new();
    }
    let gpus = cached().unwrap_or_else(sys_gpus);
    let Some(gpu) = gpus.iter().find(|gpu| gpu.id == id) else {
        return Vec::new();
    };

    let mut env = vec![
        ("MESA_VK_DEVICE_SELECT".to_string(), format!("{}!", gpu.id)),
        ("MESA_VK_DEVICE_SELECT_FORCE_DEFAULT_DEVICE".to_string(), "1".to_string()),
    ];
    if !gpu.pci.is_empty() {
        env.push(("DRI_PRIME".to_string(), format!("pci-{}", gpu.pci.replace([':', '.'], "_"))));
    }
    if gpu.vendor == "nvidia" {
        env.push(("__NV_PRIME_RENDER_OFFLOAD".to_string(), "1".to_string()));
        env.push(("__GLX_VENDOR_LIBRARY_NAME".to_string(), "nvidia".to_string()));
        env.push(("__VK_LAYER_NV_optimus".to_string(), "NVIDIA_only".to_string()));
    }

    let own = icd_files(&gpu.vendor);
    let vendors = ICD_PREFIXES.iter().filter(|(key, _)| !icd_files(key).is_empty()).count();
    if !own.is_empty() && vendors > 1 && !wivrn_flatpak_only() {
        let files = own.join(":");
        env.push(("VK_DRIVER_FILES".to_string(), files.clone()));
        env.push(("VK_ICD_FILENAMES".to_string(), files));
    }
    env
}
