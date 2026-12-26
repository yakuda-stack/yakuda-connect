use crate::logic::tools::steam;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

const MAGIC_V39: u32 = 0x0756_4427;
const MAGIC_V40: u32 = 0x0756_4428;
const MAGIC_V41: u32 = 0x0756_4429;
const MAGIC_V42: u32 = 0x0756_442A;
const SHARD_HEADER: usize = 44;
const SHARD_ENTRY: usize = 16;
const SHARD_CHECKSUM: usize = 20;
const MAX_DEPTH: usize = 32;
const VR_CATEGORIES: [&str; 3] = ["category_31", "category_53", "category_54"];
const NON_GAME_TYPES: [&str; 10] = ["application", "tool", "config", "dlc", "music", "video", "media", "series", "hardware", "franchise"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tags {
    pub playable: bool,
    pub vr: bool,
}

type Field = (String, Value);

enum Value {
    Object(Vec<(String, Value)>),
    Text(String),
    Number(bool),
}

pub fn tags(appids: &HashSet<String>) -> HashMap<String, Tags> {
    read_all(appids, &|common| Tags { playable: playable(common), vr: says_vr(common) })
}

pub fn cover_paths(appids: &HashSet<String>) -> HashMap<String, Vec<String>> {
    read_all(appids, &cover_list)
}

pub fn names(appids: &HashSet<String>) -> HashMap<String, String> {
    let mut names = read_all(appids, &|common| {
        common
        .iter()
        .find_map(|(key, value)| match value {
            Value::Text(name) if key == "name" => Some(name.trim().to_string()),
            _ => None,
        })
        .unwrap_or_default()
    });
    names.retain(|_, name| !name.is_empty());
    names
}

fn read_all<T>(appids: &HashSet<String>, pick: &dyn Fn(&[Field]) -> T) -> HashMap<String, T> {
    let mut found = HashMap::new();
    let mut seen = Vec::new();
    for root in steam::roots() {
        let cache = root.join("appcache");
        let Ok(path) = fs::canonicalize(cache.join("appinfo")).or_else(|_| fs::canonicalize(cache.join("appinfo.vdf"))) else { continue; };
        if seen.contains(&path) {
            continue;
        }
        let tags = if path.is_dir() { read_dir(&path, appids, pick) } else { read(&path, appids, pick).unwrap_or_default() };
        for (appid, tags) in tags {
            found.entry(appid).or_insert(tags);
        }
        seen.push(path);
    }
    found
}

fn read_dir<T>(dir: &Path, wanted: &HashSet<String>, pick: &dyn Fn(&[Field]) -> T) -> HashMap<String, T> {
    let mut found = HashMap::new();
    for file in fs::read_dir(dir).into_iter().flatten().flatten() {
        if found.len() == wanted.len() {
            break;
        }
        if let Ok(data) = fs::read(file.path()) {
            let _ = read_shard(&data, wanted, pick, &mut found);
        }
    }
    found
}

fn read_shard<T>(data: &[u8], wanted: &HashSet<String>, pick: &dyn Fn(&[Field]) -> T, found: &mut HashMap<String, T>) -> Option<()> {
    let number = |at: usize| Some(u32::from_le_bytes(data.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize);
    if number(0)? != MAGIC_V42 as usize {
        return None;
    }
    let (apps, names) = (number(16)?, number(24)?);
    let mut pos = SHARD_HEADER;
    let mut entries = Vec::new();
    for _ in 0..apps {
        entries.push((number(pos)?.to_string(), number(pos + 8)?));
        pos = pos.checked_add(SHARD_ENTRY + number(pos + 12)?)?;
    }
    if !entries.iter().any(|(appid, _)| wanted.contains(appid)) {
        return Some(());
    }
    let mut keys = Vec::new();
    for _ in 0..names {
        keys.push(text(data, &mut pos)?);
    }
    for (appid, size) in entries {
        let end = pos.checked_add(size)?;
        let blob = data.get(pos..end)?;
        pos = end;
        if !wanted.contains(&appid) {
            continue;
        }
        let mut start = SHARD_CHECKSUM;
        if let Some(entry) = object(blob, &mut start, Some(&keys), 0)
            && let Some(common) = common(&entry)
        {
            found.insert(appid, pick(common));
        }
    }
    Some(())
}

fn read<T>(path: &Path, wanted: &HashSet<String>, pick: &dyn Fn(&[Field]) -> T) -> Option<HashMap<String, T>> {
    let mut file = BufReader::new(File::open(path).ok()?);
    let magic = read_u32(&mut file)?;
    let header = match magic {
        MAGIC_V39 => 40,
        MAGIC_V40 | MAGIC_V41 => 60,
        _ => return None,
    };
    read_u32(&mut file)?;
    let names = if magic == MAGIC_V41 { Some(name_table(&mut file)?) } else { None };

    let mut found = HashMap::new();
    while found.len() < wanted.len() {
        let Some(appid) = read_u32(&mut file).filter(|appid| *appid != 0) else { break; };
        let Some(size) = read_u32(&mut file).filter(|size| *size >= header) else { break; };
        let key = appid.to_string();
        if !wanted.contains(&key) {
            file.seek_relative(i64::from(size)).ok()?;
            continue;
        }
        let mut blob = Vec::new();
        file.by_ref().take(u64::from(size)).read_to_end(&mut blob).ok()?;
        if blob.len() < size as usize {
            break;
        }
        let mut pos = header as usize;
        if let Some(entry) = object(&blob, &mut pos, names.as_deref(), 0)
            && let Some(common) = common(&entry)
        {
            found.insert(key, pick(common));
        }
    }
    Some(found)
}

fn name_table(file: &mut BufReader<File>) -> Option<Vec<String>> {
    let mut offset = [0; 8];
    file.read_exact(&mut offset).ok()?;
    let start = file.stream_position().ok()?;
    file.seek(SeekFrom::Start(u64::from_le_bytes(offset))).ok()?;
    let count = read_u32(file)? as usize;
    let mut raw = Vec::new();
    file.read_to_end(&mut raw).ok()?;
    file.seek(SeekFrom::Start(start)).ok()?;
    let names: Vec<String> = raw.split(|byte| *byte == 0).take(count).map(|name| String::from_utf8_lossy(name).into_owned()).collect();
    (names.len() == count).then_some(names)
}

fn read_u32(file: &mut impl Read) -> Option<u32> {
    let mut bytes = [0; 4];
    file.read_exact(&mut bytes).ok()?;
    Some(u32::from_le_bytes(bytes))
}

fn object(data: &[u8], pos: &mut usize, names: Option<&[String]>, depth: usize) -> Option<Vec<(String, Value)>> {
    if depth > MAX_DEPTH {
        return None;
    }
    let mut fields = Vec::new();
    while *pos < data.len() {
        let kind = take(data, pos, 1)?[0];
        if kind == 0x08 || kind == 0x0B {
            break;
        }
        let key = match names {
            Some(names) => names.get(u32::from_le_bytes(take(data, pos, 4)?.try_into().ok()?) as usize)?.clone(),
            None => text(data, pos)?,
        };
        let value = match kind {
            0x00 => Value::Object(object(data, pos, names, depth + 1)?),
            0x01 => Value::Text(text(data, pos)?),
            0x02 | 0x03 | 0x04 | 0x06 => number(take(data, pos, 4)?),
            0x07 | 0x0A => number(take(data, pos, 8)?),
            0x05 => {
                while take(data, pos, 2)? != [0, 0] {}
                Value::Text(String::new())
            }
            _ => return None,
        };
        fields.push((key.to_lowercase(), value));
    }
    Some(fields)
}

fn take<'a>(data: &'a [u8], pos: &mut usize, count: usize) -> Option<&'a [u8]> {
    let part = data.get(*pos..*pos + count)?;
    *pos += count;
    Some(part)
}

fn text(data: &[u8], pos: &mut usize) -> Option<String> {
    let rest = data.get(*pos..)?;
    let end = rest.iter().position(|byte| *byte == 0)?;
    *pos += end + 1;
    Some(String::from_utf8_lossy(&rest[..end]).into_owned())
}

fn number(bytes: &[u8]) -> Value {
    Value::Number(bytes.iter().any(|byte| *byte != 0))
}

fn child<'a>(fields: &'a [(String, Value)], name: &str) -> Option<&'a [(String, Value)]> {
    fields.iter().find_map(|(key, value)| match value {
        Value::Object(inner) if key == name => Some(inner.as_slice()),
        _ => None,
    })
}

fn common(entry: &[(String, Value)]) -> Option<&[(String, Value)]> {
    child(entry, "common").or_else(|| {
        entry.iter().find_map(|(_, value)| match value {
            Value::Object(inner) => child(inner, "common"),
            _ => None,
        })
    })
}

fn playable(common: &[(String, Value)]) -> bool {
    !common.iter().any(|(key, value)| {
        key == "type" && matches!(value, Value::Text(kind) if NON_GAME_TYPES.contains(&kind.trim().to_lowercase().as_str()))
    })
}

fn says_vr(common: &[(String, Value)]) -> bool {
    let field = common.iter().any(|(key, value)| is_vr_field(key) && is_set(value));
    let category = child(common, "category")
    .is_some_and(|list| list.iter().any(|(key, value)| VR_CATEGORIES.contains(&key.as_str()) && is_set(value)));
    field || category
}

fn cover_list(common: &[(String, Value)]) -> Vec<String> {
    let capsule = child(common, "library_assets_full").and_then(|assets| child(assets, "library_capsule")).and_then(|capsule| child(capsule, "image"));
    [capsule, child(common, "header_image")]
    .into_iter()
    .flatten()
    .filter_map(|pictures| {
        pictures.iter().find_map(|(language, value)| match value {
            Value::Text(path) if language == "english" => Some(path.clone()),
            _ => None,
        })
    })
    .filter(|path| !path.contains("..") && path.chars().all(|char| char.is_ascii_alphanumeric() || "/_.-".contains(char)))
    .collect()
}

fn is_vr_field(key: &str) -> bool {
    key.ends_with("vrsupport") || key.starts_with("othervrsupport") || key == "openxrsupport" || key == "playareavr"
}

fn is_set(value: &Value) -> bool {
    match value {
        Value::Object(fields) => !fields.is_empty(),
        Value::Number(set) => *set,
        Value::Text(text) => !matches!(text.trim().to_lowercase().as_str(), "" | "0" | "false" | "none"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(out: &mut Vec<u8>, names: &mut Option<Vec<String>>, kind: u8, key: &str) {
        out.push(kind);
        match names {
            Some(names) => {
                out.extend((names.len() as u32).to_le_bytes());
                names.push(key.into());
            }
            None => {
                out.extend(key.as_bytes());
                out.push(0);
            }
        }
    }

    fn app(names: &mut Option<Vec<String>>, kind: &str, vr_key: &str, vr_value: &str, category: Option<&str>) -> Vec<u8> {
        let mut out = Vec::new();
        field(&mut out, names, 0, "appinfo");
        field(&mut out, names, 2, "appid");
        out.extend(7u32.to_le_bytes());
        field(&mut out, names, 0, "common");
        for (key, value) in [("type", kind), (vr_key, vr_value)] {
            field(&mut out, names, 1, key);
            out.extend(value.as_bytes());
            out.push(0);
        }
        if let Some(category) = category {
            field(&mut out, names, 0, "category");
            field(&mut out, names, 2, category);
            out.extend(1u32.to_le_bytes());
            out.push(8);
        }
        out.extend([8, 8, 8]);
        out
    }

    fn check(magic: u32) {
        let mut names = (magic == MAGIC_V41).then(Vec::new);
        let header = if magic == MAGIC_V39 { 40 } else { 60 };
        let apps = [
            (10, app(&mut names, "Game", "openvrsupport", "1", None)),
            (20, app(&mut names, "game", "openvrsupport", "0", None)),
            (30, app(&mut names, "game", "x", "1", Some("category_54"))),
            (40, app(&mut names, "game", "x", "1", Some("category_52"))),
            (50, app(&mut names, "Tool", "onlyvrsupport", "1", None)),
            (60, vec![0x55, 1, 2, 3]),
            (70, app(&mut names, "game", "playareavr", "2", None)),
            (80, app(&mut names, "Application", "openvrsupport", "1", None)),
        ];
        let mut body = Vec::new();
        for (appid, vdf) in apps {
            body.extend((appid as u32).to_le_bytes());
            body.extend((header + vdf.len() as u32).to_le_bytes());
            body.extend(vec![0; header as usize]);
            body.extend(vdf);
        }
        body.extend(0u32.to_le_bytes());
        let mut file = magic.to_le_bytes().to_vec();
        file.extend(1u32.to_le_bytes());
        if let Some(names) = names {
            file.extend((16 + body.len() as u64).to_le_bytes());
            file.extend(&body);
            file.extend((names.len() as u32).to_le_bytes());
            for name in names {
                file.extend(name.as_bytes());
                file.push(0);
            }
        } else {
            file.extend(&body);
        }
        let path = std::env::temp_dir().join(format!("yc-appinfo-{}-{magic:x}.vdf", std::process::id()));
        fs::write(&path, file).unwrap();
        let wanted = ["10", "30", "40", "50", "60", "70", "80", "99"].map(String::from).into();
        let found = read(&path, &wanted, &|common| Tags { playable: playable(common), vr: says_vr(common) }).unwrap();
        fs::remove_file(path).unwrap();
        let game = |vr| Some(&Tags { playable: true, vr }).copied();
        assert_eq!(found.get("10").copied(), game(true));
        assert_eq!(found.get("20").copied(), None);
        assert_eq!(found.get("30").copied(), game(true));
        assert_eq!(found.get("40").copied(), game(false));
        assert_eq!(found.get("50").copied(), Some(Tags { playable: false, vr: true }));
        assert_eq!(found.get("60").copied(), None);
        assert_eq!(found.get("70").copied(), game(true));
        assert_eq!(found.get("80").copied(), Some(Tags { playable: false, vr: true }));
    }

    #[test]
    fn reads_the_new_folder() {
        let mut names = Some(Vec::new());
        let apps = [
            (10u32, app(&mut names, "Game", "openvrsupport", "1", None)),
            (20, app(&mut names, "game", "openvrsupport", "1", None)),
            (30, vec![0x55, 1, 2, 3]),
            (40, app(&mut names, "Tool", "x", "1", None)),
        ];
        let names = names.unwrap();
        let mut file = vec![0; SHARD_HEADER];
        file[..4].copy_from_slice(&MAGIC_V42.to_le_bytes());
        file[16..20].copy_from_slice(&(apps.len() as u32).to_le_bytes());
        file[24..28].copy_from_slice(&(names.len() as u32).to_le_bytes());
        for (appid, vdf) in &apps {
            for number in [*appid, 0, (SHARD_CHECKSUM + vdf.len()) as u32, 64] {
                file.extend(number.to_le_bytes());
            }
            file.extend([0; 64]);
        }
        for name in names {
            file.extend(name.as_bytes());
            file.push(0);
        }
        for (_, vdf) in &apps {
            file.extend([0; SHARD_CHECKSUM]);
            file.extend(vdf);
        }
        let dir = std::env::temp_dir().join(format!("yc-appinfo-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("appinfo_00.vdf"), &file).unwrap();
        fs::write(dir.join("appinfo_01.vdf"), &file[..60]).unwrap();
        let wanted = ["10", "30", "40", "99"].map(String::from).into();
        let found = read_dir(&dir, &wanted, &|common| Tags { playable: playable(common), vr: says_vr(common) });
        fs::remove_dir_all(dir).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found.get("10").copied(), Some(Tags { playable: true, vr: true }));
        assert_eq!(found.get("40").copied(), Some(Tags { playable: false, vr: false }));
    }

    #[test]
    fn finds_cover_paths() {
        let text = |key: &str, text: &str| (key.to_string(), Value::Text(text.into()));
        let object = |key: &str, fields| (key.to_string(), Value::Object(fields));
        let common = [
            object("header_image", vec![text("german", "g.jpg"), text("english", "abc/header.jpg")]),
            object("library_assets_full", vec![object("library_capsule", vec![object("image", vec![text("english", "12ef/library_600x900.jpg")])])]),
        ];
        assert_eq!(cover_list(&common), ["12ef/library_600x900.jpg", "abc/header.jpg"]);
        assert!(cover_list(&[object("header_image", vec![text("english", "../x y")])]).is_empty());
    }

    #[test]
    fn reads_all_formats() {
        check(MAGIC_V39);
        check(MAGIC_V40);
        check(MAGIC_V41);
    }
}
