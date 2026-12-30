//! What a window says of work that is not in the file, and what it asks before a close ends it.
//!
//! [`question`] is the one question every window that runs the viewer in its own process puts
//! before a document with such work is closed (ADR 10054). The rest is a window on a confined
//! worker's (ADR 9568).
//!
//! The edits of a confined document live in its worker, and three things can end them: a save, which
//! puts them in a file; the window or the tab closing; and the worker's death. The first takes the
//! mark off. The other two lose the work, and a person is told so in the window as it happens,
//! rather than left with a mark that claims work which is no longer anywhere.

/// What a title begins with while the document holds an edit no save has written.
pub const MARK: &str = "• ";

/// What a window says as an edit leaves the document unsaved.
pub const UNSAVED: &str = "this document has unsaved changes";

/// What a window says, on its title too, once the worker that held the edits is gone.
pub const LOST: &str = "the changes made since the last save were lost with the confined viewer";

/// What is closing over a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Closing {
    /// The window, and every document in it.
    Window,
    /// The document's tab alone.
    Tab,
}

impl Closing {
    /// What is said as this closes over an edit no save has written.
    #[must_use]
    pub const fn unsaved(self) -> &'static str {
        match self {
            Self::Window => {
                "the window closed with unsaved changes, which were not written: Control + S \
                 saves them"
            }
            Self::Tab => {
                "the document closed with unsaved changes, which were not written: Control + S \
                 saves them"
            }
        }
    }
}

/// What is said where the answer keeps the document open.
pub const STAYS: &str = "nothing was closed, and the changes are still here";

/// What is said of a close asked for again while [`question`] still waits for its answer.
pub const ASKED: &str = "the question about the unsaved changes is still waiting for your answer";

/// How many documents [`question`] names; a window of more says how many others there are.
const NAMED: usize = 8;

/// `documents`, quoted, and how many more there are than a question names.
fn named(documents: &[String]) -> String {
    let mut names = documents
        .iter()
        .take(NAMED)
        .map(pdf_model::quoting::quoted)
        .collect::<Vec<_>>()
        .join(", ");
    let others = documents.len().saturating_sub(NAMED);
    if others > 0 {
        names.push_str(" and ");
        names.push_str(&others.to_string());
        names.push_str(" more");
    }
    names
}

/// The question put before `closing` ends work that is in no file, or leaves places marked to be blacked
/// out with everything still under them (ADR 11411): `None` where `unsaved`, the documents holding such
/// work, and `marked`, those holding such places, are both empty, and the close goes ahead.
///
/// One question for the whole close however many documents hold work, naming them, since most of
/// them stand behind the one in front whose title alone carries the mark. Its two answers are every
/// question's: go ahead closes and writes nothing, so a person can always close; the other leaves
/// everything open, where Control + S writes the file.
#[must_use]
pub fn question(
    closing: Closing,
    unsaved: &[String],
    marked: &[String],
) -> Option<crate::Question> {
    if unsaved.is_empty() && marked.is_empty() {
        return None;
    }
    let (closes, what) = match closing {
        Closing::Window => ("the window", "the window closes"),
        Closing::Tab => ("the document", "the document closes"),
    };
    let mut reasons = Vec::new();
    if !marked.is_empty() {
        reasons.push(format!(
            "places are marked to be blacked out and nothing is removed yet, so anybody can still read \
             what is under them: {}",
            named(marked)
        ));
    }
    if !unsaved.is_empty() {
        reasons.push(format!(
            "changes made here are in no file, and closing {closes} loses them: {}",
            named(unsaved)
        ));
    }
    let (goes, stays) = if unsaved.is_empty() {
        (
            "and the file stays as it was saved, with the text under the marks",
            "nothing closes, and the marks are still here",
        )
    } else {
        (
            "and the changes are not written",
            "nothing closes, and Control + S saves the changes",
        )
    };
    Some(crate::Question {
        reasons: reasons.join("; "),
        choice: format!(
            "\"{}\" — {what} {goes}. \"{}\" — {stays}",
            crate::restriction::GO_AHEAD,
            crate::restriction::DO_NOT,
        ),
    })
}

/// Whether the document holds work that is not in its file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Edits {
    /// Nothing, or everything written.
    #[default]
    Saved,
    /// An edit no save has written, in the worker.
    Unsaved,
    /// Edits no save had written went with their worker, and none has been made since.
    Lost,
}

impl Edits {
    /// `Event::Dirty`: takes its flag, and answers what the window says of it.
    pub fn told(&mut self, dirty: bool) -> Option<&'static str> {
        let before = std::mem::replace(self, if dirty { Self::Unsaved } else { Self::Saved });
        (dirty && before != Self::Unsaved).then_some(UNSAVED)
    }

    /// The worker is gone: answers what the window says where work went with it.
    pub fn worker_gone(&mut self) -> Option<&'static str> {
        (*self == Self::Unsaved).then(|| {
            *self = Self::Lost;
            LOST
        })
    }

    /// Whether the document holds an edit no save has written.
    #[must_use]
    pub fn unsaved(self) -> bool {
        self == Self::Unsaved
    }

    /// What the title begins with.
    #[must_use]
    pub const fn mark(self) -> &'static str {
        match self {
            Self::Unsaved => MARK,
            Self::Saved | Self::Lost => "",
        }
    }

    /// What the title says beside the document's name.
    #[must_use]
    pub const fn note(self) -> Option<&'static str> {
        match self {
            Self::Lost => Some(LOST),
            Self::Saved | Self::Unsaved => None,
        }
    }

    /// What is said as `closing` closes over the document, `waits` being whether a change to it is still
    /// out with the worker or held behind it: the worker has raised no mark for one it has not answered,
    /// and it is lost as any other is (ADR 10320).
    #[must_use]
    pub fn closed(self, closing: Closing, waits: bool) -> Option<&'static str> {
        (waits || self.unsaved()).then(|| closing.unsaved())
    }
}

#[cfg(test)]
mod tests {
    use super::{Closing, Edits, LOST, MARK, UNSAVED, question};

    /// Nothing unsaved asks nothing; what is unsaved is named, and past a screenful counted.
    #[test]
    fn a_close_asks_only_about_unsaved_work_and_names_it() {
        assert_eq!(question(Closing::Window, &[], &[]), None);
        let names = |count: usize| (0..count).map(|at| format!("{at}.pdf")).collect::<Vec<_>>();
        let asked =
            |count| question(Closing::Window, &names(count), &[]).map(|asked| asked.reasons);
        assert!(asked(2).is_some_and(|said| said.ends_with("\"0.pdf\", \"1.pdf\"")));
        assert!(asked(10).is_some_and(|said| said.ends_with("\"7.pdf\" and 2 more")));
    }

    /// The mark goes on once and is said once; a save takes it off in silence.
    #[test]
    fn an_edit_is_said_once_and_marked_until_a_save() {
        let mut edits = Edits::default();
        assert_eq!(edits.mark(), "");
        assert_eq!(edits.told(true), Some(UNSAVED));
        assert_eq!(edits.told(true), None);
        assert_eq!(edits.mark(), MARK);
        assert_eq!(
            edits.closed(Closing::Tab, false),
            Some(Closing::Tab.unsaved())
        );
        assert_eq!(edits.told(false), None);
        assert_eq!(edits.mark(), "");
        assert_eq!(edits.closed(Closing::Window, false), None);
        assert_eq!(
            edits.closed(Closing::Window, true),
            Some(Closing::Window.unsaved()),
            "a change nobody has answered"
        );
    }

    /// A worker's death over unsaved work clears the mark and leaves the loss on the title until
    /// there is work again; over saved work it says nothing.
    #[test]
    fn a_workers_death_turns_unsaved_work_into_lost_work() {
        let mut edits = Edits::default();
        assert_eq!(edits.worker_gone(), None);
        assert_eq!(edits.note(), None);
        let _ = edits.told(true);
        assert_eq!(edits.worker_gone(), Some(LOST));
        assert_eq!((edits.mark(), edits.note()), ("", Some(LOST)));
        assert_eq!(edits.worker_gone(), None, "said once");
        assert_eq!(
            edits.closed(Closing::Window, false),
            None,
            "it was lost already"
        );
        assert_eq!(edits.told(true), Some(UNSAVED));
        assert_eq!((edits.mark(), edits.note()), (MARK, None));
    }
}
