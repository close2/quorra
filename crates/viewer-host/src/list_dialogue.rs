//! What a dialogue that is a list shows: the ticks of *Save a Clean Copy…* ([`crate::clean`]) and the
//! states of *Earlier States…* ([`crate::earlier_states`]). One shape, so that a window has one
//! dialogue for both and no words of its own.

/// One row of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListRow {
    /// Its name.
    pub title: String,
    /// The sentence under it.
    pub sentence: String,
    /// Whether it is ticked, for a list of ticks; `None` for a list one row is chosen from.
    pub ticked: Option<bool>,
}

/// The dialogue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListAsked {
    /// Its title.
    pub title: String,
    /// The sentences over the list.
    pub about: Vec<String>,
    /// The list.
    pub rows: Vec<ListRow>,
    /// What the button says that takes the answer.
    pub go: String,
}

impl ListAsked {
    /// Whether its rows are ticks.
    #[must_use]
    pub fn is_ticks(&self) -> bool {
        self.rows.iter().any(|row| row.ticked.is_some())
    }
}

/// What was answered: which rows are ticked, and the row chosen in a list of no ticks.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ListAnswer {
    /// For each row whether it is ticked.
    pub ticked: Vec<bool>,
    /// The row chosen.
    pub row: usize,
}

/// What a list asks, for the window to know what its answer means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListOf {
    /// What a clean copy leaves out ([`crate::clean::Choosing::answered`]).
    CleanCopy(crate::clean::Choosing),
    /// Which state is to be opened ([`crate::earlier_states::answered`]).
    EarlierStates,
}
