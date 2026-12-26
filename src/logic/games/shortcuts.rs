use crate::logic::games::steam_config;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const FILE: &str = "shortcuts.vdf";
const LIST: &str = "shortcuts";
const FIRST_ID: u32 = 0x8000_0000;
const MAX_DEPTH: u8 = 8;
const COVER_TYPES: [&str; 3] = ["png", "jpg", "jpeg"];

const MAP: u8 = 0;
const TEXT: u8 = 1;
const NUMBER: u8 = 2;
const END: u8 = 8;

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Map(Vec<Field>),
    Text(Vec<u8>),
    Raw(Vec<u8>),
}

#[derive(Clone, Debug, PartialEq)]
struct Field {
    kind: u8,
    key: Vec<u8>,
    value: Value,
}

pub struct Shortcut {
    pub appid: String,
    pub name: String,
}

pub struct Added {
    pub appid: String,
    pub existed: bool,
}

pub fn is_shortcut(appid: &str) -> bool {
    appid.parse::<u32>().is_ok_and(|id| id >= FIRST_ID)
}

pub fn is_windows(id: &str) -> bool {
    let Some((fields, _)) = file().and_then(|path| load(&path).ok()) else { return false; };
    entries(&fields)
    .iter()
    .find(|entry| appid(entry).is_some_and(|appid| appid.to_string() == id))
    .is_some_and(|entry| text(entry, "Exe").trim_matches('"').to_lowercase().ends_with(".exe"))
}

pub fn location(id: &str) -> Option<(String, String)> {
    let (fields, _) = load(&file()?).ok()?;
    entries(&fields).iter().find(|entry| appid(entry).is_some_and(|appid| appid.to_string() == id)).map(|entry| (text(entry, "StartDir"), text(entry, "Exe")))
}

pub fn all() -> Vec<Shortcut> {
    let Some(fields) = file().and_then(|path| load(&path).ok()).map(|(fields, _)| fields) else { return Vec::new(); };
    entries(&fields)
    .iter()
    .filter_map(|entry| Some(Shortcut { appid: appid(entry)?.to_string(), name: text(entry, "AppName") }))
    .filter(|shortcut| !shortcut.name.is_empty())
    .collect()
}

pub fn launch_options(id: &str) -> Option<String> {
    let (fields, _) = load(&file()?).ok()?;
    entries(&fields).iter().find(|entry| appid(entry).is_some_and(|appid| appid.to_string() == id)).map(|entry| text(entry, "LaunchOptions"))
}

pub fn set_launch_options(id: &str, options: &str) -> bool {
    let Some(path) = file() else { return false; };
    let Ok((mut fields, rest)) = load(&path) else { return false; };
    let Some(entry) = entries_mut(&mut fields).and_then(|list| list.iter_mut().find_map(|field| match &mut field.value {
        Value::Map(entry) if appid(entry).is_some_and(|appid| appid.to_string() == id) => Some(entry),
        _ => None,
    })) else {
        return false;
    };
    match entry.iter_mut().find(|field| is(field, "LaunchOptions")) {
        Some(field) if field.kind == TEXT => field.value = Value::Text(options.into()),
        Some(_) => return false,
        None => entry.push(text_field("LaunchOptions", options)),
    }
    steam_config::replace(&path, &dump(&fields, rest)).is_ok()
}

pub fn add(name: &str, exe: &Path, options: &str) -> io::Result<Added> {
    let path = file().ok_or_else(|| io::Error::other("no steam account"))?;
    let (mut fields, rest) = if path.exists() { load(&path)? } else { (vec![Field { kind: MAP, key: LIST.into(), value: Value::Map(Vec::new()) }], false) };
    let quoted = format!("\"{}\"", exe.display());
    let known = entries(&fields);
    let same = known.iter().find(|entry| text(entry, "AppName") == name && text(entry, "Exe").trim_matches('"') == quoted.trim_matches('"'));
    if let Some(id) = same.and_then(|entry| appid(entry)) {
        return Ok(Added { appid: id.to_string(), existed: true });
    }
    let used: Vec<u32> = known.iter().filter_map(|entry| appid(entry)).collect();
    let mut id = computed_id(&quoted, name);
    while used.contains(&id) {
        id = id.wrapping_add(1) | FIRST_ID;
    }
    let list = entries_mut(&mut fields).ok_or_else(|| io::Error::other("no shortcut list"))?;
    let index = list.iter().filter_map(|field| String::from_utf8_lossy(&field.key).parse::<u32>().ok()).max().map_or(0, |last| last + 1);
    let folder = format!("\"{}/\"", exe.parent().unwrap_or(Path::new("/")).display().to_string().trim_end_matches('/'));
    list.push(Field { kind: MAP, key: index.to_string().into(), value: Value::Map(entry(id, name, &quoted, &folder, options)) });
    steam_config::replace(&path, &dump(&fields, rest))?;
    Ok(Added { appid: id.to_string(), existed: false })
}

pub fn set_cover(appid: &str, cover: &Path) -> io::Result<()> {
    let grid = steam_config::user_dir().ok_or_else(|| io::Error::other("no steam account"))?.join("grid");
    let ending = cover.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    fs::create_dir_all(&grid)?;
    let part = grid.join(format!("{appid}p.part"));
    fs::copy(cover, &part)?;
    for old in COVER_TYPES {
        let _ = fs::remove_file(grid.join(format!("{appid}p.{old}")));
    }
    fs::rename(part, grid.join(format!("{appid}p.{ending}")))
}

fn entry(id: u32, name: &str, exe: &str, folder: &str, options: &str) -> Vec<Field> {
    let number = |key: &str, value: u32| Field { kind: NUMBER, key: key.into(), value: Value::Raw(value.to_le_bytes().into()) };
    vec![
        number("appid", id),
        text_field("AppName", name),
        text_field("Exe", exe),
        text_field("StartDir", folder),
        text_field("icon", ""),
        text_field("ShortcutPath", ""),
        text_field("LaunchOptions", options),
        number("IsHidden", 0),
        number("AllowDesktopConfig", 1),
        number("AllowOverlay", 1),
        number("OpenVR", 0),
        number("Devkit", 0),
        text_field("DevkitGameID", ""),
        number("DevkitOverrideAppID", 0),
        number("LastPlayTime", 0),
        text_field("FlatpakAppID", ""),
        Field { kind: MAP, key: "tags".into(), value: Value::Map(Vec::new()) },
    ]
}

fn text_field(key: &str, value: &str) -> Field {
    Field { kind: TEXT, key: key.into(), value: Value::Text(value.into()) }
}

fn file() -> Option<PathBuf> {
    Some(steam_config::user_dir()?.join(FILE))
}

fn load(path: &Path) -> io::Result<(Vec<Field>, bool)> {
    parse(&fs::read(path)?).ok_or_else(|| io::Error::other("unknown format"))
}

fn entries(fields: &[Field]) -> Vec<&Vec<Field>> {
    let list = fields.iter().find(|field| is(field, LIST)).map(|field| &field.value);
    let Some(Value::Map(list)) = list else { return Vec::new(); };
    list.iter()
    .filter_map(|field| match &field.value {
        Value::Map(entry) => Some(entry),
        _ => None,
    })
    .collect()
}

fn entries_mut(fields: &mut [Field]) -> Option<&mut Vec<Field>> {
    match &mut fields.iter_mut().find(|field| is(field, LIST))?.value {
        Value::Map(list) => Some(list),
        _ => None,
    }
}

fn is(field: &Field, key: &str) -> bool {
    field.key.eq_ignore_ascii_case(key.as_bytes())
}

fn text(entry: &[Field], key: &str) -> String {
    match entry.iter().find(|field| is(field, key)).map(|field| &field.value) {
        Some(Value::Text(text)) => String::from_utf8_lossy(text).into_owned(),
        _ => String::new(),
    }
}

fn appid(entry: &[Field]) -> Option<u32> {
    match entry.iter().find(|field| is(field, "appid")).map(|field| &field.value) {
        Some(Value::Raw(raw)) => Some(u32::from_le_bytes(raw.as_slice().try_into().ok()?)),
        Some(_) => None,
        None => Some(computed_id(&text(entry, "Exe"), &text(entry, "AppName"))),
    }
}

fn computed_id(exe: &str, name: &str) -> u32 {
    let sum = exe.bytes().chain(name.bytes()).fold(u32::MAX, |sum, byte| {
        (0..8).fold(sum ^ u32::from(byte), |sum, _| if sum & 1 == 1 { (sum >> 1) ^ 0xEDB8_8320 } else { sum >> 1 })
    });
    !sum | FIRST_ID
}

fn parse(data: &[u8]) -> Option<(Vec<Field>, bool)> {
    let mut rest = data;
    let fields = parse_map(&mut rest, 0)?;
    match rest {
        [] => Some((fields, false)),
        [END] => Some((fields, true)),
        _ => None,
    }
}

fn parse_map(rest: &mut &[u8], depth: u8) -> Option<Vec<Field>> {
    if depth > MAX_DEPTH {
        return None;
    }
    let mut fields = Vec::new();
    loop {
        let kind = *rest.split_off_first()?;
        if kind == END {
            return Some(fields);
        }
        let key = parse_text(rest)?;
        let value = match kind {
            MAP => Value::Map(parse_map(rest, depth + 1)?),
            TEXT => Value::Text(parse_text(rest)?),
            2..=4 | 6 => Value::Raw(rest.split_off(..4)?.to_vec()),
            7 | 10 => Value::Raw(rest.split_off(..8)?.to_vec()),
            _ => return None,
        };
        fields.push(Field { kind, key, value });
    }
}

fn parse_text(rest: &mut &[u8]) -> Option<Vec<u8>> {
    let length = rest.iter().position(|byte| *byte == 0)?;
    let text = rest.split_off(..length)?.to_vec();
    rest.split_off_first()?;
    Some(text)
}

fn dump(fields: &[Field], extra_end: bool) -> Vec<u8> {
    let mut data = Vec::new();
    dump_map(fields, &mut data);
    if extra_end {
        data.push(END);
    }
    data
}

fn dump_map(fields: &[Field], data: &mut Vec<u8>) {
    for field in fields {
        data.push(field.kind);
        data.extend(&field.key);
        data.push(0);
        match &field.value {
            Value::Map(fields) => dump_map(fields, data),
            Value::Raw(raw) => data.extend(raw),
            Value::Text(text) => {
                data.extend(text);
                data.push(0);
            }
        }
    }
    data.push(END);
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &[u8] = b"\x00shortcuts\x00\x000\x00\x01appname\x00Alt \xff\x00\x01exe\x00\"/x/a\"\x00\x07time\x00\x01\x02\x03\x04\x05\x06\x07\x08\x00tags\x00\x010\x00VR\x00\x08\x08\x08\x08";

    #[test]
    fn keeps_every_byte() {
        let (fields, rest) = parse(OLD).unwrap();
        assert_eq!(dump(&fields, rest), OLD);
        let longer = [OLD, b"\x08"].concat();
        let (fields, rest) = parse(&longer).unwrap();
        assert_eq!(dump(&fields, rest), longer);
        for length in 0..OLD.len() {
            assert!(parse(&OLD[..length]).is_none());
        }
        assert!(parse(b"\x05x\x00\x08").is_none());
        assert!(parse(&b"\x00a\x00".repeat(1000)).is_none());
    }

    #[test]
    fn ids() {
        assert_eq!(computed_id("123456789", ""), 0xCBF4_3926 | FIRST_ID);
        assert!(is_shortcut("2147483648") && !is_shortcut("438100") && !is_shortcut("own-1"));
        let entry = entry(0x9000_0001, "Name", "\"/x/y\"", "\"/x/\"", "-a");
        assert_eq!((appid(&entry), text(&entry, "launchoptions").as_str()), (Some(0x9000_0001), "-a"));
    }
}
