use std::collections::VecDeque;
use std::fs;
use std::path::Path;

const MAX_DIRS: usize = 6000;
const MAX_DEPTH: usize = 7;
const MARKER_FILES: [&str; 12] = [
    "openvr_api.dll",
    "libopenvr_api.so",
    "openvr_api64.dll",
    "openxr_loader.dll",
    "libopenxr_loader.so",
    "unityopenxr.dll",
    "libunityopenxr.so",
    "openvr_api.dll.meta",
    "unityopenvr.dll",
    "libovrplatform.so",
    "ovrplugin.dll",
    "libovrplugin.so",
];
const MARKER_PATHS: [&str; 14] = [
    "Engine/Binaries/ThirdParty/OpenXR/*/openxr_loader.dll",
    "Engine/Binaries/ThirdParty/OpenXR/*/*/openxr_loader.dll",
    "Engine/Binaries/ThirdParty/OpenVR/*/*/openvr_api.dll",
    "Engine/Plugins/Runtime/OpenXR/*",
    "Engine/Plugins/Runtime/Oculus/*",
    "*/Binaries/Win64/openxr_loader.dll",
    "*/Plugins/*/Binaries/ThirdParty/OpenXR/*/openxr_loader.dll",
    "*_Data/Plugins/x86_64/openvr_api.dll",
    "*_Data/Plugins/x86_64/UnityOpenXR.dll",
    "*_Data/Plugins/x86_64/openxr_loader.dll",
    "*_Data/Plugins/openvr_api.dll",
    "*_Data/Plugins/x86_64/OVRPlugin.dll",
    "openxr_loader.dll",
    "openvr_api.dll",
];
const SKIP_DIRS: [&str; 17] = [
    "content",
    "contents",
    "saved",
    "intermediate",
    "derivedatacache",
    "streamingassets",
    "movies",
    "videos",
    "audio",
    "sounds",
    "music",
    "textures",
    "localization",
    "paks",
    "cache",
    "logs",
    "screenshots",
];

pub fn looks_like_vr(dir: &Path) -> bool {
    MARKER_PATHS.iter().any(|pattern| path_exists(dir, pattern)) || walk(dir)
}

fn path_exists(dir: &Path, pattern: &str) -> bool {
    let (part, rest) = match pattern.split_once('/') {
        Some((part, rest)) => (part, Some(rest)),
        None => (pattern, None),
    };
    let matches = |path: &Path| rest.map_or_else(|| path.exists(), |rest| path_exists(path, rest));
    let Some(ending) = part.strip_prefix('*') else {
        return matches(&dir.join(part));
    };
    let Ok(entries) = fs::read_dir(dir) else { return false; };
    entries.flatten().any(|entry| entry.file_name().to_string_lossy().ends_with(ending) && matches(&entry.path()))
}

fn walk(root: &Path) -> bool {
    let mut open = VecDeque::from([(root.to_path_buf(), 0)]);
    let mut visited = 0;
    while let Some((dir, depth)) = open.pop_front() {
        visited += 1;
        if visited > MAX_DIRS {
            break;
        }
        let Ok(entries) = fs::read_dir(&dir) else { continue; };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            let is_dir = entry.file_type().is_ok_and(|kind| kind.is_dir());
            if !is_dir && MARKER_FILES.contains(&name.as_str()) {
                return true;
            }
            if is_dir && depth < MAX_DEPTH && !SKIP_DIRS.contains(&name.as_str()) {
                open.push_back((entry.path(), depth + 1));
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_loader() {
        let root = std::env::temp_dir().join(format!("yc-vrfiles-{}", std::process::id()));
        let cases = [
            ("unity", "Spiel_Data/Plugins/x86_64/openvr_api.dll", true),
            ("unreal", "Engine/Binaries/ThirdParty/OpenXR/win64/openxr_loader.dll", true),
            ("tief", "bin/a/b/OpenXR_Loader.dll", true),
            ("flach", "bin/game.exe", false),
            ("inhalt", "stuff/Content/openvr_api.dll", false),
        ];
        for (name, file, expected) in cases {
            let path = root.join(name).join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "").unwrap();
            assert_eq!(looks_like_vr(&root.join(name)), expected, "{name}");
        }
        fs::remove_dir_all(root).unwrap();
    }
}
