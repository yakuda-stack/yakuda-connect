use crate::logic::system::i18n;

const CHANGELOG: &str = include_str!("../../../CHANGELOG.md");
const HIGHLIGHTS: &str = include_str!("../../../HIGHLIGHTS.md");
const FALLBACK: &str = "en";
const FLAGS: [(&str, &str, &str); 3] = [("de", "deutsch", "🇩🇪"), ("en", "english", "🇬🇧"), ("fr", "français", "🇫🇷")];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Notes {
    Changelog,
    Highlights,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Version,
    Bullet,
    Text,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub kind: Kind,
    pub text: String,
}

pub fn lines(notes: Notes) -> Vec<Line> {
    let text = match notes {
        Notes::Changelog => CHANGELOG,
        Notes::Highlights => HIGHLIGHTS,
    };
    read(text, i18n::current())
}

fn read(text: &str, language: &str) -> Vec<Line> {
    let mut result = Vec::new();
    for block in blocks(text, "### ").skip(1) {
        let (version, body) = block.split_once('\n').unwrap_or((block, ""));
        result.push(Line { kind: Kind::Version, text: version.trim().to_string() });
        let mut parts = blocks(body, "#### ");
        let intro = parts.next().unwrap_or_default();
        let sections: Vec<(Option<&str>, &str)> = parts
        .map(|part| {
            let (title, body) = part.split_once('\n').unwrap_or((part, ""));
            (code(title), body)
        })
        .collect();
        push(&mut result, intro);
        let find = |wanted: &str| sections.iter().find(|(code, _)| *code == Some(wanted));
        match find(language).or_else(|| find(FALLBACK)) {
            Some((_, body)) => push(&mut result, body),
            None => sections.iter().for_each(|(_, body)| push(&mut result, body)),
        }
    }
    result
}

fn blocks<'a>(text: &'a str, mark: &'a str) -> impl Iterator<Item = &'a str> {
    let starts: Vec<usize> = std::iter::once(0)
    .chain(text.match_indices(mark).map(|(at, _)| at).filter(|at| *at == 0 || text.as_bytes()[at - 1] == b'\n'))
    .collect();
    let mut ends: Vec<usize> = starts.iter().skip(1).copied().collect();
    ends.push(text.len());
    starts.into_iter().zip(ends).enumerate().map(move |(index, (start, end))| text[start..end].strip_prefix(if index == 0 { "" } else { mark }).unwrap_or_default())
}

fn code(title: &str) -> Option<&'static str> {
    let title = title.to_lowercase();
    FLAGS.iter().find(|(_, name, flag)| title.contains(name) || title.contains(flag)).map(|(code, ..)| *code)
}

fn push(result: &mut Vec<Line>, body: &str) {
    for line in body.lines().map(str::trim).filter(|line| !line.is_empty() && *line != "---") {
        let bullet = line.strip_prefix("* ").or_else(|| line.strip_prefix("- "));
        result.push(match bullet {
            Some(text) => Line { kind: Kind::Bullet, text: text.trim().to_string() },
            None => Line { kind: Kind::Text, text: line.to_string() },
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "# Title\n\n### v2\n\n#### 🇩🇪 Deutsch\n\n* **Neu:** A\n\n---\n\n#### 🇬🇧 English\n\n* **New:** A\n\n### v1\n\nOnly this.\n\n#### 🇬🇧 English\n- old\n";

    #[test]
    fn shows_only_one_language() {
        let texts = |language: &str| read(TEXT, language).into_iter().map(|line| line.text).collect::<Vec<_>>();
        assert_eq!(texts("de"), ["v2", "**Neu:** A", "v1", "Only this.", "old"]);
        assert_eq!(texts("fr"), ["v2", "**New:** A", "v1", "Only this.", "old"]);
        assert_eq!(read(TEXT, "de")[1].kind, Kind::Bullet);
    }

    #[test]
    fn both_files_have_the_same_versions_and_two_languages() {
        let versions = |text: &str| read(text, "de").into_iter().filter(|line| line.kind == Kind::Version).map(|line| line.text.split_whitespace().nth(1).unwrap_or_default().to_string()).collect::<Vec<_>>();
        assert_eq!(versions(CHANGELOG), versions(HIGHLIGHTS));
        for text in [CHANGELOG, HIGHLIGHTS] {
            assert_eq!(text.matches("#### 🇩🇪").count(), text.matches("#### 🇬🇧").count());
        }
    }
}
