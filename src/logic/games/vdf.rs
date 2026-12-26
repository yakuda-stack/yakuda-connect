use std::ops::Range;

struct Entry {
    key: Range<usize>,
    whole: Range<usize>,
    value: Range<usize>,
    block: bool,
}

enum Token {
    Text(Range<usize>),
    Open,
    Close,
}

pub fn get(data: &[u8], path: &[&str]) -> Option<String> {
    let entry = find(data, path)?;
    (!entry.block).then(|| unescape(&data[entry.value]))
}

pub fn blocks(data: &[u8], path: &[&str]) -> Vec<String> {
    let Some(entry) = find(data, path).filter(|entry| entry.block) else {
        return Vec::new();
    };
    entries(data, entry.value)
    .unwrap_or_default()
    .iter()
    .filter(|entry| entry.block)
    .map(|entry| unescape(&data[entry.key.clone()]))
    .collect()
}

pub fn set(data: &[u8], base: &[&str], path: &[&str], value: &str) -> Option<Vec<u8>> {
    let mut range = find(data, base).filter(|entry| entry.block)?.value;
    for (index, key) in path.iter().enumerate() {
        let last = index + 1 == path.len();
        match child(data, range.clone(), key)? {
            Some(entry) if last && !entry.block => return Some(splice(data, entry.value, escape(value).as_bytes())),
            Some(entry) if !last && entry.block => range = entry.value,
            Some(_) => return None,
            None => {
                let text = nested(&path[index..], value, base.len() + index);
                return Some(splice(data, range.start..range.start, text.as_bytes()));
            }
        }
    }
    None
}

pub fn remove(data: &[u8], path: &[&str]) -> Vec<u8> {
    let Some(entry) = find(data, path) else {
        return data.to_vec();
    };
    let start = data[..entry.whole.start].iter().rposition(|byte| !byte.is_ascii_whitespace()).map_or(0, |at| at + 1);
    splice(data, start..entry.whole.end, b"")
}

fn find(data: &[u8], path: &[&str]) -> Option<Entry> {
    let mut range = 0..data.len();
    let mut found = None;
    for key in path {
        let entry = child(data, range, key)??;
        range = if entry.block { entry.value.clone() } else { 0..0 };
        found = Some(entry);
    }
    found
}

fn child(data: &[u8], range: Range<usize>, key: &str) -> Option<Option<Entry>> {
    Some(entries(data, range)?.into_iter().find(|entry| data[entry.key.clone()].eq_ignore_ascii_case(key.as_bytes())))
}

fn entries(data: &[u8], range: Range<usize>) -> Option<Vec<Entry>> {
    let mut list = Vec::new();
    let mut pos = range.start;
    loop {
        let (start, key) = match next(data, &mut pos, range.end)? {
            None => return Some(list),
            Some((start, Token::Text(key))) => (start, key),
            Some(_) => return None,
        };
        let (value, block) = match next(data, &mut pos, range.end)?? {
            (_, Token::Text(value)) => (value, false),
            (_, Token::Open) => (pos..close(data, &mut pos, range.end)?, true),
            (_, Token::Close) => return None,
        };
        list.push(Entry { key, whole: start..pos, value, block });
    }
}

fn close(data: &[u8], pos: &mut usize, end: usize) -> Option<usize> {
    let mut depth = 1;
    loop {
        match next(data, pos, end)?? {
            (_, Token::Open) => depth += 1,
            (at, Token::Close) => {
                depth -= 1;
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
}

fn next(data: &[u8], pos: &mut usize, end: usize) -> Option<Option<(usize, Token)>> {
    while *pos < end {
        let start = *pos;
        *pos += 1;
        match data[start] {
            byte if byte.is_ascii_whitespace() => {}
            b'{' => return Some(Some((start, Token::Open))),
            b'}' => return Some(Some((start, Token::Close))),
            b'/' if data.get(*pos) == Some(&b'/') => {
                while *pos < end && data[*pos] != b'\n' {
                    *pos += 1;
                }
            }
            b'"' => {
                while *pos < end && data[*pos] != b'"' {
                    *pos += if data[*pos] == b'\\' { 2 } else { 1 };
                }
                if *pos >= end {
                    return None;
                }
                *pos += 1;
                return Some(Some((start, Token::Text(start + 1..*pos - 1))));
            }
            _ => return None,
        }
    }
    Some(None)
}

fn nested(path: &[&str], value: &str, depth: usize) -> String {
    let tabs = "\t".repeat(depth);
    match path {
        [key] => format!("\n{tabs}\"{key}\"\t\t\"{}\"", escape(value)),
        [key, rest @ ..] => format!("\n{tabs}\"{key}\"\n{tabs}{{{}\n{tabs}}}", nested(rest, value, depth + 1)),
        [] => String::new(),
    }
}

fn splice(data: &[u8], range: Range<usize>, text: &[u8]) -> Vec<u8> {
    [&data[..range.start], text, &data[range.end..]].concat()
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

fn unescape(raw: &[u8]) -> String {
    let text = String::from_utf8_lossy(raw);
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(char) = chars.next() {
        out.push(if char == '\\' { chars.next().unwrap_or('\\') } else { char });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &[u8] = b"\"Root\"\n{\n\t\"Software\"\n\t{\n\t\t\"valve\"\n\t\t{\n\t\t\t\"name\"\t\t\"a } \\\"b\\\" \xff\"\n\t\t\t\"apps\"\n\t\t\t{\n\t\t\t\t\"10\"\n\t\t\t\t{\n\t\t\t\t\t\"LaunchOptions\"\t\t\"-old\"\n\t\t\t\t\t\"x\"\t\t\"1\"\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n";
    const BASE: [&str; 3] = ["Root", "Software", "Valve"];

    #[test]
    fn changes_only_the_value() {
        let path = ["Root", "Software", "Valve", "apps", "10", "LaunchOptions"];
        assert_eq!(get(FILE, &path).as_deref(), Some("-old"));
        let value = r#"A="b c" %command% \x"#;
        let changed = set(FILE, &BASE, &path[3..], value).unwrap();
        assert_eq!(get(&changed, &path).as_deref(), Some(value));
        assert_eq!(set(&changed, &BASE, &path[3..], "-old").unwrap(), FILE);
    }

    #[test]
    fn adds_and_removes_blocks() {
        for path in [["apps", "20", "LaunchOptions"], ["CompatToolMapping", "20", "name"]] {
            let changed = set(FILE, &BASE, &path, "new").unwrap();
            let full = [&BASE[..], &path[..]].concat();
            assert_eq!(get(&changed, &full).as_deref(), Some("new"));
            assert_eq!(blocks(&changed, &full[..4])[0], "20");
        }
        let changed = set(FILE, &BASE, &["apps", "20", "name"], "new").unwrap();
        assert_eq!(remove(&changed, &["Root", "Software", "Valve", "apps", "20"]), FILE);
        assert_eq!(remove(FILE, &["Root", "Software", "Valve", "apps", "99"]), FILE);
    }

    #[test]
    fn refuses_broken_files() {
        for broken in [&FILE[..FILE.len() - 4], b"\"Root\"\n{\n\"Software", b"", b"Root { }"] {
            assert!(set(broken, &BASE, &["apps", "10", "LaunchOptions"], "x").is_none());
        }
    }
}
