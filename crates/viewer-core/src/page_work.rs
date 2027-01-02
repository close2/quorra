//! What a person does to the pages of the document: which, and what (ADR 11675).

/// The pages something is done to. A number is a page's place as it stands when the command arrives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WhichPages {
    /// The one in front.
    InFront,
    /// These, zero-based, in any order. One that is not there is passed over.
    These(Vec<usize>),
}

/// What is done to them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageWork {
    /// They are taken out of the document.
    Delete,
    /// They are turned by quarters, clockwise, in the document and not only in the window.
    Turn(crate::ViewTurn),
    /// Each gets a second one behind it.
    Duplicate,
    /// They go one place to the front, together.
    Up,
    /// They go one place to the end, together.
    Down,
    /// They go, together, before the page that stands here; before the one past the last is behind all.
    Before(usize),
    /// Each gets a second one, and those go, together, before the page that stands here.
    CopyBefore(usize),
}

/// What led to pages that were taken out and leads nowhere now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LedThere {
    /// Links on the pages that stayed. They stayed with them.
    pub links: usize,
    /// Bookmarks. They went with the pages.
    pub bookmarks: usize,
    /// The pages those links are on, by where they stand now.
    pub on: Vec<usize>,
}

impl LedThere {
    /// It in words, *4 links and 1 bookmark led there*, where there was anything.
    #[must_use]
    pub fn says(&self) -> Option<String> {
        let some = |count: usize, one: &str, more: &str| match count {
            0 => None,
            1 => Some(format!("1 {one}")),
            count => Some(format!("{count} {more}")),
        };
        let what: Vec<String> = [
            some(self.links, "link", "links"),
            some(self.bookmarks, "bookmark", "bookmarks"),
        ]
        .into_iter()
        .flatten()
        .collect();
        (!what.is_empty()).then(|| format!("{} led there", what.join(" and ")))
    }
}
