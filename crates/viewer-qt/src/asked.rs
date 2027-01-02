//! The dialogue that is a list, as `cpp/dialogues.cpp` reads it ([`AList`], ADR 11330): both the window of a
//! document and the one without put it up. It is handed to the C++ side for as long as the dialogue is up, and
//! comes back with the answer in it.

use std::path::PathBuf;

use viewer_host::for_people::ENDINGS;
use viewer_host::list_dialogue::{Judged, ListAnswer, ListAsked, ListRow, Role, Typed};

/// A dialogue that is a list, and what stands in it.
#[derive(Debug, Default)]
pub(crate) struct AList {
    asked: ListAsked,
    answer: ListAnswer,
    /// What the chooser of its second button brought.
    files: Vec<PathBuf>,
}

impl AList {
    /// The dialogue `asked`, with nothing in it yet.
    pub(crate) fn of(asked: ListAsked) -> Self {
        Self {
            asked,
            ..Self::default()
        }
    }

    /// The answer, and the files chosen with it.
    pub(crate) fn into_parts(self) -> (ListAnswer, Vec<PathBuf>) {
        (self.answer, self.files)
    }

    /// What the chooser is called that the second button opens; empty where it does something else.
    pub(crate) fn files_title(&self) -> String {
        self.asked.files_title().unwrap_or_default().to_owned()
    }

    /// The names of files that chooser shows first.
    #[expect(clippy::unused_self, reason = "the bridge asks what it is given")]
    pub(crate) fn files_shown(&self) -> String {
        ENDINGS.map(|ending| format!("*.{ending}")).join(" ")
    }

    /// A file was chosen there, before [`Self::answer`] closes the dialogue.
    pub(crate) fn file(&mut self, path: &str) {
        self.files.push(path.into());
    }

    /// The dialogue's title.
    pub(crate) fn title(&self) -> String {
        self.asked.title.clone()
    }

    /// The sentences over the list.
    pub(crate) fn about(&self) -> Vec<String> {
        self.asked.about.clone()
    }

    /// The rows' names.
    pub(crate) fn rows(&self) -> Vec<String> {
        self.asked
            .rows
            .iter()
            .map(|row| row.title.clone())
            .collect()
    }

    /// The rows' sentences, beside [`Self::rows`]'s names.
    pub(crate) fn sentences(&self) -> Vec<String> {
        self.asked
            .rows
            .iter()
            .map(|row| row.sentence.clone())
            .collect()
    }

    /// What each row is, as the bridge numbers it.
    pub(crate) fn roles(&self) -> Vec<u8> {
        let number = |row: &ListRow| {
            let role = match row.role {
                Role::Choice => 0,
                Role::Tick(_) => 1,
                Role::Password => 2,
                Role::Shows => 3,
                Role::More => 4,
                Role::Gone => 5,
                Role::Line => 6,
            };
            let ticked = row.role == Role::Tick(true);
            role | if row.further { 16 } else { 0 } | if ticked { 32 } else { 0 }
        };
        self.asked.rows.iter().map(number).collect()
    }

    /// What stands in the dialogue now: `ticked` holds 1 for each tick that is set and 0 for each that
    /// is not, and `lines` the passwords from the top, with a line's end between them.
    pub(crate) fn typed(&mut self, ticked: &[u8], lines: &str) {
        self.answer.ticked = ticked.iter().map(|ticked| *ticked != 0).collect();
        self.answer.typed = Typed(
            lines
                .split('\n')
                .map(|line| {
                    let mut secret = viewer_core::Secret::new();
                    secret.push_str(line);
                    secret
                })
                .collect(),
        );
    }

    fn judged(&self) -> Judged {
        self.asked.judged(&self.answer)
    }

    /// What is said of that, under the rows.
    pub(crate) fn says(&self) -> String {
        self.judged().says
    }

    /// Whether something may be said there.
    pub(crate) fn says_something(&self) -> bool {
        self.asked.says_something()
    }

    /// Whether the button takes it.
    pub(crate) fn good(&self) -> bool {
        self.judged().good
    }

    /// What the button says that takes the answer.
    pub(crate) fn go(&self) -> String {
        self.asked.go.clone()
    }

    /// What a second button says; empty for a dialogue that has none.
    pub(crate) fn other(&self) -> String {
        self.asked.other.clone().unwrap_or_default()
    }

    /// The dialogue stands on `row`.
    pub(crate) fn on(&mut self, row: i32) {
        self.answer.row = usize::try_from(row).unwrap_or(0);
    }

    /// It was closed on `row`, by the second button where `other`.
    pub(crate) fn answered(&mut self, row: i32, other: bool) {
        self.on(row);
        self.answer.other = other;
    }
}
