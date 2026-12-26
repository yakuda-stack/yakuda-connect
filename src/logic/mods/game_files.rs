use crate::logic::games::vrchat;
use crate::logic::mods::{list, zip_mod};
use std::collections::{BTreeSet, VecDeque};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const MAX_DIRS: usize = 6000;
const MAX_DEPTH: usize = 7;
const SKIP_DIRS: [&str; 12] = ["content", "saved", "intermediate", "streamingassets", "movies", "videos", "audio", "sounds", "textures", "paks", "cache", "logs"];
const NOT_THE_GAME: [&str; 16] = [
    "crash", "unins", "redist", "setup", "launcher", "helper", "report", "dxwebsetup", "dotnet", "prereq", "easyanticheat", "beservice", "cefprocess", "subprocess", "updater", "benchmark",
];
const OPENXR: [&str; 2] = ["openxr_loader.dll", "unityopenxr.dll"];
const OPENVR: [&str; 2] = ["openvr_api.dll", "openvr_api64.dll"];
const UPSCALERS: [&str; 5] = ["nvngx_dlss", "libxess", "amd_fidelityfx", "ffx_fsr2", "ffx_fsr3"];
const D3D12: [&str; 1] = ["d3d12core.dll"];
const ANTI_CHEAT: [&str; 6] = ["easyanticheat", "start_protected_game.exe", "battleye", "beservice.exe", "beclient_x64.dll", "eaanticheat"];
const X64: u16 = 0x8664;

#[derive(Default, Debug, Clone, PartialEq)]
pub struct GameFiles {
    pub dir: PathBuf,
    pub x64: bool,
    pub openxr: bool,
    pub openvr: bool,
    pub upscaler: bool,
    pub d3d12: bool,
    pub anti_cheat: bool,
}

pub fn inspect(appid: &str) -> Option<GameFiles> {
    let game = list::game_dir(appid)?;
    read(&game).map(|files| GameFiles { anti_cheat: files.anti_cheat || appid == vrchat::APPID, ..files })
}

fn read(game: &Path) -> Option<GameFiles> {
    let mut found = GameFiles::default();
    let mut programs = Vec::new();
    let mut data = BTreeSet::new();
    let mut open = VecDeque::from([(game.to_path_buf(), 0)]);
    let mut visited = 0;
    while let Some((dir, depth)) = open.pop_front() {
        visited += 1;
        if visited > MAX_DIRS {
            break;
        }
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            found.anti_cheat |= ANTI_CHEAT.iter().any(|word| name.starts_with(word));
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                if name.ends_with("_data") {
                    data.insert(entry.path());
                }
                if depth < MAX_DEPTH && !SKIP_DIRS.contains(&name.as_str()) {
                    open.push_back((entry.path(), depth + 1));
                }
                continue;
            }
            found.openxr |= OPENXR.contains(&name.as_str());
            found.openvr |= OPENVR.contains(&name.as_str());
            found.upscaler |= name.ends_with(".dll") && UPSCALERS.iter().any(|word| name.starts_with(word));
            found.d3d12 |= D3D12.contains(&name.as_str());
            if name.ends_with(".exe") && !NOT_THE_GAME.iter().any(|word| name.contains(word)) {
                programs.push(entry.path());
            }
        }
    }
    let program = main_program(programs, &data)?;
    found.x64 = machine(&program)? == X64;
    found.dir = program.parent()?.to_path_buf();
    Some(found)
}

fn main_program(programs: Vec<PathBuf>, data: &BTreeSet<PathBuf>) -> Option<PathBuf> {
    let text = |path: &Path| path.to_string_lossy().to_lowercase();
    let unreal = programs.iter().find(|path| text(path).ends_with("-shipping.exe") && !text(path).contains("/engine/"));
    let unity = programs.iter().find(|path| {
        let folder = format!("{}_data", text(&path.with_extension("")));
        data.iter().any(|dir| text(dir) == folder)
    });
    let largest = || programs.iter().max_by_key(|path| fs::metadata(path).map_or(0, |meta| meta.len()));
    unreal.or(unity).or_else(largest).cloned()
}

fn machine(program: &Path) -> Option<u16> {
    let mut file = File::open(program).ok()?;
    let mut offset = [0; 4];
    file.seek(SeekFrom::Start(0x3C)).ok()?;
    file.read_exact(&mut offset).ok()?;
    let mut head = [0; 6];
    file.seek(SeekFrom::Start(u32::from_le_bytes(offset).into())).ok()?;
    file.read_exact(&mut head).ok()?;
    head.starts_with(b"PE\0\0").then(|| u16::from_le_bytes([head[4], head[5]]))
}

pub fn is_free(dir: &Path, name: &str) -> bool {
    !zip_mod::real_path(dir, name).exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exe(path: &Path, machine: u16, size: usize) {
        let mut data = vec![0; 0x40];
        data[0x3C] = 0x40;
        data.extend(b"PE\0\0");
        data.extend(machine.to_le_bytes());
        data.resize(data.len() + size, 0);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, data).unwrap();
    }

    #[test]
    fn finds_program_and_files() {
        let root = std::env::temp_dir().join(format!("yc-gamefiles-{}", std::process::id()));
        let touch = |path: &str| {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        };
        exe(&root.join("ue/Game.exe"), X64, 900);
        exe(&root.join("ue/Game/Binaries/Win64/Game-Win64-Shipping.exe"), X64, 10);
        touch("ue/Engine/Plugins/DLSS/nvngx_dlss.dll");
        exe(&root.join("unity/UnityCrashHandler64.exe"), X64, 900);
        exe(&root.join("unity/Spiel.exe"), X64, 1);
        exe(&root.join("unity/Editor.exe"), X64, 500);
        touch("unity/Spiel_Data/Plugins/x86_64/openxr_loader.dll");
        exe(&root.join("alt/bin/alt.exe"), 0x14C, 1);
        touch("alt/EasyAntiCheat/x.dll");
        touch("linux/spiel.x86_64");
        let ue = read(&root.join("ue")).unwrap();
        assert!(ue.dir.ends_with("Game/Binaries/Win64") && ue.x64 && ue.upscaler && !ue.openxr && !ue.anti_cheat);
        let unity = read(&root.join("unity")).unwrap();
        assert!(unity.dir.ends_with("unity") && unity.openxr && !unity.openvr);
        let old = read(&root.join("alt")).unwrap();
        assert!(!old.x64 && old.anti_cheat);
        assert_eq!(read(&root.join("linux")), None);
        fs::remove_dir_all(root).unwrap();
    }
}
