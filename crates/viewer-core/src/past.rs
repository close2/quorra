//! What a person has done to an open document, as a list a window can show: what each thing was,
//! where it stands, and whether it can be taken back (ADRs 10840, 11256).
//!
//! The edits themselves are a log this crate keeps to itself. What is here says *what was done* in
//! values and never in sentences, because the words are the window's: `viewer-host` makes them. A
//! value names nothing a person did not see: what is entered into a field that hides its characters
//! is [`Deed::Secret`], and the characters do not leave this crate.

use pdf_model::view::{CommentState, Markup};

/// The most characters of a person's or a document's text one [`Deed`] carries. A window cuts it
/// shorter still; this bounds what a list of a long day's typing holds. A longer text is given one
/// character more than this, so that a window sees that it goes on.
pub const MOST_CHARACTERS: usize = 160;

/// A place in the past: the document as it was after this many edits of a person's, and after this
/// many things the document did to itself since the last of them.
///
/// Counted, and not a place in the list, so that it goes on naming the same moment when a script's
/// answer arrives in the middle of what was undone, and names it as well in another viewer that was
/// sent the same edits and in which no script ran (ADR 11257). The default is the document as it was
/// opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Moment {
    /// How many edits of a person's.
    pub edits: u32,
    /// How many acts of the document's own since then.
    pub acts: u32,
}

/// A page as a person calls it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageName {
    /// Which page, zero-based.
    pub index: usize,
    /// What the document calls it (ISO 32000-2 §12.4.2), where it says.
    pub label: Option<String>,
}

/// What a thing on a page is, in the words a person has for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Thing {
    /// §12.5.6.4's note.
    Note,
    /// §12.5.6.6's text on the page.
    TextBox,
    /// One of §12.5.6.10's four marks over words.
    Marked(Markup),
    /// A line, a shape or a drawing of §12.5.6.7 to §12.5.6.9 and §12.5.6.13.
    Drawing,
    /// §12.5.6.12's stamp.
    Stamp,
    /// §12.5.6.15's file.
    File,
    /// §12.5.6.5's link.
    Link,
    /// §12.5.6.23's mark over what is to be taken out.
    Redaction,
    /// Any other annotation.
    Other,
}

/// What was done to several comments at once ([`Deed::Comments`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManyDone {
    /// Given another colour.
    Coloured,
    /// Given a state.
    State(CommentState),
    /// Taken off the page.
    Deleted,
}

/// What was done to pages of the document ([`Deed::Pages`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PagesDone {
    /// Taken out.
    Deleted,
    /// Turned.
    Turned,
    /// Given a second one each.
    Duplicated,
    /// Put in another place.
    Moved,
}

/// One thing done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Deed {
    /// Words entered or chosen in a field.
    Filled {
        /// The name the field shows a person (§14.9.3).
        field: String,
        /// What it said before the typing began.
        from: String,
        /// What it says after.
        to: String,
    },
    /// Something entered in a field that hides what is typed (Table 231, bit 14).
    Secret {
        /// The field's name.
        field: String,
    },
    /// A check box turned.
    Ticked {
        /// The field's name.
        field: String,
        /// Whether it is on now.
        on: bool,
    },
    /// A button of a set of radio buttons chosen.
    Picked {
        /// The set's name.
        field: String,
    },
    /// A file chosen in a field for one.
    FileChosen {
        /// The field's name.
        field: String,
        /// The file's own name, without the folders it is in.
        file: String,
    },
    /// What was typed into a field given up again.
    GivenUp {
        /// The field's name.
        field: String,
    },
    /// Words marked.
    Marked {
        /// How.
        markup: Markup,
        /// The words.
        words: String,
    },
    /// A text box put on the page, with what was typed into it since.
    TextBox {
        /// Its text.
        text: String,
    },
    /// The text of a text box changed.
    TextBoxText {
        /// What it says now.
        text: String,
    },
    /// A note put on the page.
    Note {
        /// Its text.
        text: String,
    },
    /// The text of a note changed.
    NoteText {
        /// What it says now.
        text: String,
    },
    /// A comment answered.
    Reply {
        /// The answer.
        text: String,
    },
    /// What the reader makes of a comment.
    State(CommentState),
    /// A thing taken off the page.
    Deleted(Thing),
    /// One thing done to several comments at once.
    Comments {
        /// To how many.
        count: usize,
        /// What.
        done: ManyDone,
    },
    /// Something done to pages of the document.
    Pages {
        /// To how many.
        count: usize,
        /// What.
        done: PagesDone,
    },
    /// Places were marked for removal, and nothing was removed.
    MarkedOut {
        /// The words there: those selected, or those looked for. Empty for an area.
        words: String,
        /// How many places.
        count: usize,
    },
    /// The marks set in this session were taken back.
    MarksDiscarded {
        /// How many there were.
        count: usize,
    },
    /// A thing moved.
    Moved(Thing),
    /// A thing given another size.
    Resized(Thing),
    /// A file put into the document.
    Attached {
        /// Its name.
        file: String,
    },
    /// Something said of the document itself: its title, its author and the like.
    Information {
        /// The entry, as the information dictionary names it.
        key: String,
        /// What it says now, or `None` where it was taken out.
        value: Option<String>,
        /// Whether the file as it was opened says something there, which a save leaves in it.
        stated: bool,
    },
    /// A property taken out of what the metadata says of the document.
    MetadataTakenOut {
        /// Its name.
        name: String,
    },
    /// A file taken out of the document.
    Detached {
        /// Its name.
        file: String,
    },
    /// Form data taken in from a file.
    Imported,
    /// What the document did to its own fields: a button that empties the form, a script.
    ByTheDocument,
    /// An earlier deed taken out, with everything after it left standing.
    TakenOut {
        /// What it was.
        deed: Box<Self>,
        /// The moment that names it in the list.
        at: Moment,
    },
    /// The document saved.
    Saved,
}

/// One thing done and where: what *Undo* would take back, or *Redo* do again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// What.
    pub deed: Deed,
    /// The page it is on, or the first and the last where it is on several; none for what is on no
    /// page.
    pub pages: Vec<PageName>,
}

/// Why one entry cannot be taken out by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeldBy {
    /// Something done later was done to the same thing: this entry of the list.
    Later(Moment),
    /// A script of the document's changed its fields later, and may have read what this entry says.
    AScript,
    /// It is the document's own work or form data taken in, which may have reached every field.
    ItsReach,
    /// It is a save, or a taking out, and no change to take out.
    NoChange,
    /// It is taken back already.
    Gone,
}

/// One entry of the list of what was done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PastEntry {
    /// The document as it was right after it, which is also this entry's name.
    pub at: Moment,
    /// The act that made it. With [`Self::at`] it names this entry and never another, though an undo and
    /// something new done after it give the moment away again.
    pub made: u64,
    /// What was done, and where.
    pub step: Step,
    /// Whether its page is not in the document any more: one that was deleted, or that came with form
    /// data which was taken back.
    pub page_gone: bool,
    /// Whether it is undone, and waits to be done again.
    pub taken_back: bool,
    /// Whether it was taken out by itself.
    pub taken_out: bool,
    /// Why it cannot be taken out by itself, or nothing where it can.
    pub held_by: Option<HeldBy>,
}
