const PREFIX: &str = "software\\\\";
const VRCHAT: &str = "software\\\\vrchat\\\\vrchat";
const SYSTEM: [&str; 6] = ["classes", "khronos", "microsoft", "policies", "valve", "wine"];

pub fn game_part(data: &[u8]) -> Vec<u8> {
    sections(data).into_iter().filter(|(key, _)| is_game(key)).flat_map(|(_, text)| text.iter().copied()).collect()
}

pub fn merge(data: &[u8], part: &[u8]) -> Vec<u8> {
    let new = sections(part);
    let start = head(data);
    let mut out = data[..start].to_vec();
    for (key, text) in sections(data) {
        if !new.iter().any(|(other, _)| *other == key) {
            out.extend(text);
        }
    }
    for (_, text) in new {
        if !out.ends_with(b"\n\n") {
            out.push(b'\n');
        }
        out.extend(text);
    }
    out
}

pub fn value(data: &[u8], key: &str, name: &str) -> Option<String> {
    let start = format!("\"{name}\"=").to_lowercase();
    sections(data)
    .into_iter()
    .filter(|(found, _)| *found == key.to_lowercase())
    .flat_map(|(_, text)| text.split(|byte| *byte == b'\n'))
    .map(|line| String::from_utf8_lossy(line).trim_end().to_string())
    .find(|line| line.to_lowercase().starts_with(&start))
    .map(|line| line[start.len()..].to_string())
}

pub fn set_value(data: &[u8], key: &str, name: &str, value: Option<&str>) -> Vec<u8> {
    let start = format!("\"{name}\"=").to_lowercase();
    let line = value.map(|value| format!("\"{name}\"={value}\n")).unwrap_or_default();
    let mut out = data[..head(data)].to_vec();
    let mut found = false;
    for (section, text) in sections(data) {
        if section != key.to_lowercase() {
            out.extend(text);
            continue;
        }
        let kept: Vec<&[u8]> = text.split_inclusive(|byte| *byte == b'\n').filter(|line| !String::from_utf8_lossy(line).to_lowercase().starts_with(&start)).collect();
        let head = kept.iter().take_while(|line| line.starts_with(b"[") || line.starts_with(b"#")).count();
        out.extend(kept[..head].concat());
        if !found {
            out.extend(line.as_bytes());
        }
        out.extend(kept[head..].concat());
        found = true;
    }
    if !found && value.is_some() {
        if !out.ends_with(b"\n\n") {
            out.push(b'\n');
        }
        out.extend(format!("[{key}] 1\n{line}\n").as_bytes());
    }
    out
}

pub fn vrchat_flag(data: &[u8], words: &[&str]) -> Option<bool> {
    let values: Vec<bool> = sections(data)
    .into_iter()
    .filter(|(key, _)| key == VRCHAT)
    .flat_map(|(_, text)| text.split(|byte| *byte == b'\n'))
    .filter_map(|line| {
        let line = String::from_utf8_lossy(line).to_lowercase();
        let (name, value) = line.split_once("\"=dword:")?;
        let value = u32::from_str_radix(value.trim(), 16).ok()?;
        words.iter().all(|word| name.contains(word)).then_some(value != 0)
    })
    .collect();
    let first = *values.first()?;
    values.iter().all(|value| *value == first).then_some(first)
}

fn sections(data: &[u8]) -> Vec<(String, &[u8])> {
    let mut starts = Vec::new();
    let mut at = 0;
    for line in data.split_inclusive(|byte| *byte == b'\n') {
        if line.starts_with(b"[") {
            let end = line.iter().rposition(|byte| *byte == b']').unwrap_or(line.len());
            starts.push((at, String::from_utf8_lossy(&line[1..end.max(1)]).to_lowercase()));
        }
        at += line.len();
    }
    let ends: Vec<usize> = starts.iter().skip(1).map(|(at, _)| *at).chain([data.len()]).collect();
    starts.into_iter().zip(ends).map(|((start, key), end)| (key, &data[start..end])).collect()
}

fn head(data: &[u8]) -> usize {
    data.split_inclusive(|byte| *byte == b'\n').take_while(|line| !line.starts_with(b"[")).map(<[u8]>::len).sum()
}

fn is_game(key: &str) -> bool {
    key.strip_prefix(PREFIX).is_some_and(|rest| {
        let vendor = rest.split("\\\\").next().unwrap_or_default();
        !vendor.is_empty() && !SYSTEM.contains(&vendor)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &[u8] = b"WINE REGISTRY Version 2\n;; All keys\n\n#arch=win64\n\n[Control Panel] 1\n\"a\"=\"b\"\n\n[Software\\\\VRChat\\\\VRChat] 17\n#time=1\n\"SAFETY[1]_h1\"=dword:00000001\n\"X\"=hex:01,02,\\\n  03\n\n[Software\\\\Wine\\\\Drivers] 1\n\"w\"=\"1\"\n";
    const NEW: &[u8] = b"WINE REGISTRY Version 2\n\n#arch=win64\n\n[Software\\\\VRChat\\\\VRChat] 20\n\"SAFETY[1]_h1\"=dword:00000000\n\n[Software\\\\Wine\\\\Drivers] 9\n\"w\"=\"new\"\n";

    #[test]
    fn reads_vrchat_switches() {
        let words = ["allow", "untrusted"];
        let data = |lines: &str| format!("[Software\\\\VRChat\\\\VRChat] 1\n{lines}\n[Software\\\\Wine] 1\n\"ALLOW_UNTRUSTED\"=dword:00000001\n").into_bytes();
        assert_eq!(vrchat_flag(&data(""), &words), None);
        assert_eq!(vrchat_flag(&data("\"VRC_ALLOW_UNTRUSTED_URL_h1\"=dword:00000000"), &words), Some(false));
        assert_eq!(vrchat_flag(&data("\"VRC_ALLOW_UNTRUSTED_URL_h1\"=dword:00000001\n\"b_ALLOW_UNTRUSTED_h2\"=dword:00000000"), &words), None);
    }

    #[test]
    fn sets_and_removes_values() {
        let key = "Software\\\\Wine\\\\Drivers";
        let on = set_value(OLD, key, "winmm", Some("\"native,builtin\""));
        assert_eq!(value(&on, key, "WINMM").as_deref(), Some("\"native,builtin\""));
        assert_eq!(set_value(&on, key, "winmm", Some("\"native,builtin\"")), on);
        assert_eq!(set_value(&on, key, "winmm", None), OLD);
        let layer = "Software\\\\Khronos\\\\Implicit";
        let path = "C:\\\\a\\\\b.json";
        let on = set_value(OLD, layer, path, Some("dword:00000000"));
        assert!(String::from_utf8_lossy(&on).ends_with("\n\n[Software\\\\Khronos\\\\Implicit] 1\n\"C:\\\\a\\\\b.json\"=dword:00000000\n\n"));
        assert_eq!(value(&on, layer, path).as_deref(), Some("dword:00000000"));
        assert_eq!(value(&set_value(&on, layer, path, None), layer, path), None);
        assert_eq!(set_value(OLD, layer, path, None), OLD);
    }

    #[test]
    fn keeps_only_games_and_restores_them() {
        let part = game_part(OLD);
        let text = String::from_utf8(part.clone()).unwrap();
        assert!(text.starts_with("[Software\\\\VRChat\\\\VRChat] 17\n") && text.ends_with("  03\n\n"));
        let merged = String::from_utf8(merge(NEW, &part)).unwrap();
        assert!(merged.starts_with("WINE REGISTRY Version 2\n\n#arch=win64\n\n[Software\\\\Wine"));
        assert!(merged.contains("\"w\"=\"new\"") && merged.contains("dword:00000001") && !merged.contains("dword:00000000"));
        assert_eq!(merge(merged.as_bytes(), &part), merged.as_bytes());
        assert!(game_part(b"").is_empty());
    }
}
