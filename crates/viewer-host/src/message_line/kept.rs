//! Everything the program has said, for *Notices*: each line that stood above the page with its longer
//! words, and each line that went to the terminal (ADR 11213).
//!
//! One list for the process, because there is one terminal for it: what [`crate::say!`] and
//! [`crate::tell!`] print is kept where they print it, so a sentence cannot reach the terminal and miss
//! the list. It is bounded, and says how much the bound cost.

use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use super::{Kind, Saying};
use crate::plain::plain;
use crate::untrusted::{SENTENCE_BYTES, said};

/// The most notices kept. The oldest go first.
pub const MOST_KEPT: usize = 1000;

/// The most bytes of words kept.
const MOST_BYTES: usize = 1 << 20;

/// One thing that was said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// When, the last time where it was said more than once.
    pub at: SystemTime,
    /// The line that stood above the page, and the document it was about; `None` for a line of the
    /// terminal.
    pub line: Option<Line>,
    /// The longer words, or what the terminal says, as a window words it ([`crate::plain`]).
    pub words: String,
    /// How many times in a row it was said.
    pub times: u32,
}

/// The line a notice stood as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// Its kind.
    pub kind: Kind,
    /// Its sentence.
    pub sentence: String,
    /// The name of the document it was about.
    pub document: String,
}

/// The list.
#[derive(Debug, Default, Clone)]
pub struct Kept {
    /// What was said, oldest first.
    notices: VecDeque<Notice>,
    /// How many bytes of words they hold.
    bytes: usize,
    /// How many were let go for room.
    gone: usize,
}

/// The process's list.
static KEPT: Mutex<Kept> = Mutex::new(Kept::new());

impl Notice {
    /// How many bytes of words it holds.
    fn bytes(&self) -> usize {
        let line = self.line.as_ref().map_or(0, |line| {
            line.sentence.len().saturating_add(line.document.len())
        });
        line.saturating_add(self.words.len())
    }
}

impl Kept {
    /// Nothing said yet.
    const fn new() -> Self {
        Self {
            notices: VecDeque::new(),
            bytes: 0,
            gone: 0,
        }
    }

    /// Keeps `notice`, counting one that repeats the last.
    pub fn keep(&mut self, notice: Notice) {
        if let Some(last) = self.notices.back_mut()
            && last.line == notice.line
            && last.words == notice.words
        {
            last.at = notice.at;
            last.times = last.times.saturating_add(1);
            return;
        }
        self.bytes = self.bytes.saturating_add(notice.bytes());
        self.notices.push_back(notice);
        while self.notices.len() > MOST_KEPT || self.bytes > MOST_BYTES {
            let Some(oldest) = self.notices.pop_front() else {
                break;
            };
            self.bytes = self.bytes.saturating_sub(oldest.bytes());
            self.gone = self.gone.saturating_add(1);
        }
    }

    /// What is kept, the newest first, which is what a person who opens the list is looking for.
    pub fn newest_first(&self) -> impl Iterator<Item = &Notice> {
        self.notices.iter().rev()
    }

    /// What a window says at the end of the list where the bound took something from it.
    #[must_use]
    pub fn missing(&self) -> Option<String> {
        (self.gone > 0).then(|| format!("{} earlier notices are no longer kept.", self.gone))
    }
}

/// Keeps what the terminal is given, in the words a window shows it in ([`crate::plain`]).
///
/// A window marks a sentence with `note: ` for whoever reads its output line by line, and a list of
/// notices needs no such mark. The words are made plain before a bound cuts them, which could cut a
/// source from the bracket that closes it.
pub fn printed(line: &str) {
    let words = plain(line);
    let words = said(
        words.strip_prefix("note: ").unwrap_or(&words),
        SENTENCE_BYTES,
    );
    if !words.is_empty() {
        with(|kept| {
            kept.keep(Notice {
                at: SystemTime::now(),
                line: None,
                words,
                times: 1,
            });
        });
    }
}

/// Keeps what stands above the page.
pub(super) fn keep_a_line(document: &str, saying: &Saying) {
    with(|kept| {
        kept.keep(Notice {
            at: SystemTime::now(),
            line: Some(Line {
                kind: saying.kind,
                sentence: saying.sentence.clone(),
                document: document.to_owned(),
            }),
            words: saying.longer.clone(),
            times: 1,
        });
    });
}

/// The process's list as it stands.
#[must_use]
pub fn so_far() -> Kept {
    let mut so_far = Kept::default();
    with(|kept| so_far = kept.clone());
    so_far
}

/// How long ago `at` was, for a window that has no words of its system for a time of day.
#[must_use]
pub fn ago(at: SystemTime, now: SystemTime) -> String {
    let minutes = now
        .duration_since(at)
        .map_or(0, |since| since.as_secs() / 60);
    match (minutes, minutes / 60) {
        (0, _) => "just now".to_owned(),
        (1, _) => "1 minute ago".to_owned(),
        (minutes, 0) => format!("{minutes} minutes ago"),
        (_, 1) => "1 hour ago".to_owned(),
        (_, hours) => format!("{hours} hours ago"),
    }
}

/// Runs `what` on the list. A panic elsewhere while it was held leaves whole notices behind, so the
/// list is used on.
fn with(what: impl FnOnce(&mut Kept)) {
    what(&mut KEPT.lock().unwrap_or_else(PoisonError::into_inner));
}
