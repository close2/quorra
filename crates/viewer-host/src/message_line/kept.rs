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
    /// The rest of what is known of it, one fact each: folded away where a window can.
    pub details: Vec<String>,
    /// The line above the page this is the longer word of, where that line says something else than
    /// [`Self::line`]: the one about several signatures speaks of one of them.
    pub stood: Option<String>,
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
        let details = self.details.iter().map(String::len);
        details.fold(line.saturating_add(self.words.len()), usize::saturating_add)
    }

    /// Whether it is where a button of the line that says `sentence` leads.
    #[must_use]
    pub fn is_about(&self, sentence: &str) -> bool {
        self.stood.as_deref() == Some(sentence)
            || self
                .line
                .as_ref()
                .is_some_and(|line| line.sentence == sentence)
    }

    /// All of it as one text, one thing a line: what *Copy* gives.
    #[must_use]
    pub fn whole(&self) -> String {
        let sentence = self.line.as_ref().map(|line| line.sentence.as_str());
        sentence
            .into_iter()
            .chain([self.words.as_str()])
            .chain(self.details.iter().map(String::as_str))
            .filter(|part| !part.is_empty())
            .collect::<Vec<&str>>()
            .join("\n")
    }

    /// The sentence a list that has nothing but sentences and words shows it under, and all the rest as one
    /// text. The sentence is the one its line above the page had, by which such a list finds it.
    #[must_use]
    pub fn under_its_line(&self) -> (String, String) {
        let whole = self.whole();
        let line = self.line.as_ref().map(|line| line.sentence.as_str());
        match (&self.stood, line) {
            (Some(stood), _) => (stood.clone(), whole),
            (None, Some(line)) => (
                line.to_owned(),
                whole
                    .strip_prefix(line)
                    .map_or("", |rest| rest.trim_start_matches('\n'))
                    .to_owned(),
            ),
            (None, None) => (String::new(), whole),
        }
    }

    /// Whether `other` says the same, whenever it was said.
    fn says_the_same_as(&self, other: &Self) -> bool {
        self.line == other.line && self.words == other.words && self.details == other.details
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
            && last.says_the_same_as(&notice)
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

    /// Keeps `notice`, which is all there is to say of one thing: it takes the place of an earlier one
    /// that says the same, of the bare line it is the longer word of, and of its own sentence as the
    /// terminal was given it, wherever in the list they stand: another thread can have said something
    /// between. `counted` says whether saying it again is something that happened again, and not the same
    /// report made anew.
    pub fn keep_whole(&mut self, mut notice: Notice, counted: bool) {
        let document = |notice: &Notice| notice.line.as_ref().map(|line| line.document.clone());
        let of = document(&notice);
        let mut freed = 0_usize;
        self.notices.retain(|earlier| {
            let same = earlier.says_the_same_as(&notice);
            let bare = earlier.details.is_empty()
                && document(earlier) == of
                && earlier
                    .line
                    .as_ref()
                    .is_some_and(|line| notice.is_about(&line.sentence));
            let printed = earlier.line.is_none()
                && notice
                    .line
                    .as_ref()
                    .is_some_and(|line| line.sentence == earlier.words);
            if same && counted {
                notice.times = notice.times.saturating_add(earlier.times);
            }
            if same || bare || printed {
                freed = freed.saturating_add(earlier.bytes());
            }
            !(same || bare || printed)
        });
        self.bytes = self.bytes.saturating_sub(freed);
        self.keep(notice);
    }

    /// Whether the line that says `sentence` of `document` has its longer word already.
    fn explains(&self, document: &str, sentence: &str) -> bool {
        self.notices.iter().any(|notice| {
            !notice.details.is_empty()
                && notice.is_about(sentence)
                && notice
                    .line
                    .as_ref()
                    .is_some_and(|line| line.document == document)
        })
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
    if let Some(notice) = of_the_terminal(line) {
        with(|kept| kept.keep(notice));
    }
}

/// Keeps `line` as said of the document called `name`: one entry for each document, in the place of what a
/// status line that was given the same sentence had kept, and the newest again where it is said again (ADR
/// 11390).
pub(super) fn of_a_document(name: &str, line: &str) {
    if let Some(notice) = of_the_terminal(line) {
        with(|kept| kept.keep_whole(about(name, notice), false));
    }
}

/// What the terminal was given, as an entry on the document called `name`.
pub(super) fn about(name: &str, notice: Notice) -> Notice {
    Notice {
        line: Some(Line {
            kind: Kind::CanBeDone,
            sentence: notice.words,
            document: name.to_owned(),
        }),
        words: String::new(),
        ..notice
    }
}

/// The notice that a line of the terminal is; `None` for an empty one.
fn of_the_terminal(line: &str) -> Option<Notice> {
    let words = plain(line);
    let words = said(
        words.strip_prefix("note: ").unwrap_or(&words),
        SENTENCE_BYTES,
    );
    (!words.is_empty()).then(|| Notice {
        at: SystemTime::now(),
        line: None,
        words,
        details: Vec::new(),
        stood: None,
        times: 1,
    })
}

/// Keeps what stands above the page, or would where another line of its kind had not stood already.
pub(super) fn keep_a_line(document: &str, saying: &Saying) {
    let notice = Notice {
        at: SystemTime::now(),
        line: Some(Line {
            kind: saying.kind,
            sentence: saying.sentence.clone(),
            document: document.to_owned(),
        }),
        words: saying.longer.clone(),
        details: saying.details.clone(),
        stood: None,
        times: 1,
    };
    with(|kept| {
        if !notice.details.is_empty() {
            kept.keep_whole(notice, true);
        } else if !kept.explains(document, &saying.sentence) {
            kept.keep(notice);
        }
    });
}

/// Keeps `entries` of one report, so that the first of them stands first in a list that shows the newest
/// first.
pub(super) fn keep_a_report(entries: Vec<Notice>) {
    with(|kept| {
        for entry in entries.into_iter().rev() {
            kept.keep_whole(entry, false);
        }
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
