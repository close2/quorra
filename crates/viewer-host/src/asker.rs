//! Which file asked, where a tab's name outlives the file in it (ADR 9837).
//!
//! A question waits for its answer longer than a file need stand: ISO 32000-2 §12.6.4.3's jump
//! without `/NewWindow` puts another in the same tab, a file changed on disk is read again, and a
//! tab is closed. What a person said yes to is what the file that asked would have had, so every
//! question a document raises is kept with an [`Asker`] — the tab and which of its files — and
//! [`Files`] says what became of that file.
//!
//! **`viewer-core` refuses by itself** an answer whose file has gone
//! ([`viewer_core::Command::InAnswerTo`]). This half is for the acts no core holds: a file read, a
//! document handed to another program, a request sent, full screen entered. It also takes down the
//! questions nobody has seen yet, which is what a reader is owed: a question about a file that has
//! gone is one no answer can act on.

use std::collections::BTreeMap;

use viewer_core::{DocumentId, Event};

/// A document that asked: its tab, and which of the files that have stood in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Asker {
    /// The tab.
    document: DocumentId,
    /// How many times the tab had stopped being one file's when this one asked.
    file: u64,
}

impl Asker {
    /// The tab the file that asked stood in.
    #[must_use]
    pub const fn document(self) -> DocumentId {
        self.document
    }
}

/// What became of the file that asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whereabouts {
    /// It is the file in the tab.
    Here,
    /// Its tab closed, and no other file stands there. A document's `WillClose` script asks before
    /// its document goes (ISO 32000-2 Table 200's `/WC`, ADR 7253), so what it asked for that needs
    /// no open document is still to be answered.
    Closed,
    /// Another file has been put in its tab since.
    Replaced,
}

/// What a window knows of one tab's files.
#[derive(Debug, Default)]
struct Tab {
    /// How many times it has stopped being one file's: closed, or given another.
    gone: u64,
    /// Whether the last one left it by closing.
    closed: bool,
    /// Whether a file has been opened or closed in it.
    used: bool,
}

/// The files each tab has held, told by the events that put one there and took one away.
#[derive(Debug, Default)]
pub struct Files {
    /// By tab.
    tabs: BTreeMap<DocumentId, Tab>,
}

impl Files {
    /// Follows `event`, answering the document whose tab is another file's now, or nobody's: one
    /// whose file has gone, and one that closed and is opened again, where what outlived the close
    /// ([`Whereabouts::Closed`]) ends.
    pub fn follow(&mut self, event: &Event) -> Option<DocumentId> {
        match event {
            Event::Opened { document, .. } => {
                let tab = self.tabs.entry(*document).or_default();
                let first = !tab.used;
                tab.used = true;
                tab.closed = false;
                if first {
                    return None;
                }
                tab.gone = tab.gone.saturating_add(1);
                Some(*document)
            }
            Event::Closed(document) => {
                let tab = self.tabs.entry(*document).or_default();
                if tab.closed {
                    return None;
                }
                tab.used = true;
                tab.closed = true;
                tab.gone = tab.gone.saturating_add(1);
                Some(*document)
            }
            _ => None,
        }
    }

    /// The file in `document`'s tab now, as one that asks.
    #[must_use]
    pub fn asker(&self, document: DocumentId) -> Asker {
        Asker {
            document,
            file: self.tabs.get(&document).map_or(0, |tab| tab.gone),
        }
    }

    /// What became of the file that asked.
    #[must_use]
    pub fn whereabouts(&self, asker: Asker) -> Whereabouts {
        let Some(tab) = self.tabs.get(&asker.document) else {
            return Whereabouts::Here;
        };
        if tab.gone == asker.file {
            Whereabouts::Here
        } else if tab.closed && tab.gone == asker.file.saturating_add(1) {
            Whereabouts::Closed
        } else {
            Whereabouts::Replaced
        }
    }
}

/// What a reader is told where the answer they gave is about a file that has gone from its tab.
pub const ASKER_GONE: &str = "nothing was done: the file that asked is no longer open in its tab, \
                              and your answer was about that file";

/// What a reader is told where `questions` waiting questions went with their file,
/// before anybody saw them.
#[must_use]
pub fn withdrawn(questions: usize) -> String {
    format!(
        "{questions} question(s) waiting for your answer were withdrawn: the file that asked is no \
         longer open in its tab"
    )
}

#[cfg(test)]
mod tests {
    use super::{Files, Whereabouts};
    use viewer_core::{DocumentId, Event};

    const TAB: DocumentId = DocumentId(1);

    fn opened() -> Event {
        Event::Opened {
            document: TAB,
            pages: 1,
        }
    }

    /// The three things that become of a file, in the order a tab meets them.
    #[test]
    fn a_file_is_here_until_it_closes_and_replaced_once_another_stands_there() {
        let mut files = Files::default();
        assert_eq!(
            files.follow(&opened()),
            None,
            "the first takes no file's place"
        );
        let first = files.asker(TAB);
        assert_eq!(files.whereabouts(first), Whereabouts::Here);
        assert_eq!(files.follow(&opened()), Some(TAB));
        assert_eq!(files.whereabouts(first), Whereabouts::Replaced);
        let second = files.asker(TAB);
        assert_eq!(files.whereabouts(second), Whereabouts::Here);
        assert_eq!(files.follow(&Event::Closed(TAB)), Some(TAB));
        assert_eq!(files.whereabouts(second), Whereabouts::Closed);
        assert_eq!(files.whereabouts(first), Whereabouts::Replaced);
        assert_eq!(
            files.follow(&opened()),
            Some(TAB),
            "what outlived the close does not outlive the next file"
        );
        assert_eq!(files.whereabouts(second), Whereabouts::Replaced);
        assert_eq!(files.whereabouts(files.asker(TAB)), Whereabouts::Here);
    }

    /// What is asked while a file is still opening is that file's.
    #[test]
    fn what_a_file_asks_before_it_is_said_open_is_its_own() {
        let mut files = Files::default();
        let asker = files.asker(TAB);
        assert_eq!(files.follow(&opened()), None);
        assert_eq!(files.whereabouts(asker), Whereabouts::Here);
    }
}
