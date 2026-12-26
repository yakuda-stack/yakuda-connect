use crate::logic::config::settings;

const KEY: &str = "first_run";
const DONE: &str = "done";
const CHANCES: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub enum Page {
    Import,
    Performance,
    Wayvr,
    Tools,
    Finish,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Progress {
    Open { closed: u32, page: Page },
    Done,
}

impl Page {
    pub const ALL: [Page; 5] = [Page::Import, Page::Performance, Page::Wayvr, Page::Tools, Page::Finish];

    pub fn key(self) -> &'static str {
        match self {
            Page::Import => "import",
            Page::Performance => "performance",
            Page::Wayvr => "wayvr",
            Page::Tools => "tools",
            Page::Finish => "finish",
        }
    }
}

impl Progress {
    fn parse(text: &str) -> Progress {
        if text == DONE {
            return Progress::Done;
        }
        let (closed, page) = text.split_once(':').unwrap_or_default();
        let page = Page::ALL.into_iter().find(|known| known.key() == page).unwrap_or(Page::Import);
        Progress::Open { closed: closed.parse().unwrap_or(0), page }
    }

    fn text(self) -> String {
        match self {
            Progress::Done => DONE.into(),
            Progress::Open { closed, page } => format!("{closed}:{}", page.key()),
        }
    }

    fn at(self, page: Page) -> Progress {
        match self {
            Progress::Open { closed, .. } => Progress::Open { closed, page },
            Progress::Done => Progress::Done,
        }
    }

    fn closed(self) -> Progress {
        match self {
            Progress::Open { closed, page } if closed + 1 < CHANCES => Progress::Open { closed: closed + 1, page },
            _ => Progress::Done,
        }
    }
}

pub fn load() -> Progress {
    Progress::parse(&settings::get(KEY).unwrap_or_default())
}

pub fn on_page(page: Page) {
    save(load().at(page));
}

pub fn close() {
    save(load().closed());
}

pub fn finish() {
    save(Progress::Done);
}

fn save(progress: Progress) {
    if progress != load() {
        settings::set(KEY, &progress.text());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_once_more_and_then_never_again() {
        let start = Progress::parse("");
        assert_eq!(start, Progress::Open { closed: 0, page: Page::Import });
        let first = start.at(Page::Wayvr).closed();
        assert_eq!(first, Progress::Open { closed: 1, page: Page::Wayvr });
        assert_eq!(Progress::parse(&first.text()), first);
        assert_eq!(first.at(Page::Finish).closed(), Progress::Done);
        assert_eq!(Progress::parse(&Progress::Done.text()).at(Page::Import), Progress::Done);
    }
}
