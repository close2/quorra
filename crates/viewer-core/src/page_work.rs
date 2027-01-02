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
}
