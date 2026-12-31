//! `clean` — one document written whole, without what it still says of its past (ADR 10842 point 3,
//! ADR 11329).
//!
//! ISO 32000-2 §7.5.6 has every save append, so a file that was changed still holds what it said
//! before, and whoever cuts it at an earlier end reads it. This verb writes the document as it
//! stands now, as a file with one end, and takes out besides what a person ticks:
//!
//! - **always** what no reader shows: the earlier states, every object nothing leads to, §14.5's
//!   private data of the programs that made the file, and §12.3.4's small pictures of the pages,
//!   which are as old as the day they were made ([`traces`]);
//! - **always** the signatures, with their boxes ([`crate::unsigned`]): none covers a file written
//!   anew (§12.8.1);
//! - ***without notes***: §12.5.6.2's markup annotations, with their replies and windows
//!   ([`notes`]);
//! - ***notes and fields become part of the page***: the page's content draws what they show, and
//!   they are gone ([`joined`]);
//! - ***without who and when***: the author, the programs and the dates ([`traces`]);
//! - ***without hidden layers***: what the document's own configuration hides, with its names
//!   (`layers`);
//! - ***smaller pictures***: [`crate::smaller::dots`]'s.
//!
//! What a producer wrote on a page crosses as it stands.
//!
//! # The copy is read again
//!
//! It is made in memory, opened with the reader every other file is opened with, and looked through
//! ([`read_again`]) before it is written. What a person ticked away and is still there is said:
//! [`Cleaned::left`] is empty for a copy that is clean, and nothing else may call it so.
//!
//! # A password stays
//!
//! An encrypted document's copy is encrypted under the document's own handler
//! ([`CopyEncryption::Carried`]), so both of its passwords open it. No other verb of this crate does
//! that: a piece or a merge is another document, and this is the same one.

pub mod joined;
pub(crate) mod layers;
pub mod notes;
pub mod read_again;
pub mod traces;

use std::collections::BTreeMap;
use std::sync::Arc;

use pdf_model::{Pages, pdfua};
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};
use pdf_syntax::serialize::{Form, ObjectStreams, Options, Streams, Unsigning};
use pdf_syntax::write::{CopyEncryption, standing_copy};
use pdf_syntax::{Document, Supplement};

use crate::pattern::Pattern;
use crate::smaller::dots::{Album, PicturePlan, STEPS};
use crate::{Budget, Origin, Refusal, Report, Sinks, Source, Warning};

/// A copy without the document's past.
#[derive(Debug, Clone, PartialEq)]
pub struct CleanPlan {
    /// Which source.
    pub source: usize,
    /// How the copy is named.
    pub names: Pattern,
    /// What goes besides what no reader shows.
    pub without: Without,
}

/// What a person ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a tick of its own, and any of them goes with any other"
)]
pub struct Without {
    /// Notes, marks, drawings, stamps and text boxes put on the pages.
    pub notes: bool,
    /// Notes and fields as such: the page itself shows what they showed.
    pub notes_and_fields: bool,
    /// The author, the programs and the dates.
    pub who_and_when: bool,
    /// The layers that are hidden, with everything on them.
    pub hidden_layers: bool,
    /// Dots of the pictures that no reader at a usual size sees.
    pub picture_dots: bool,
}

/// What the pictures are made by where they are to be smaller: the middle one of
/// [`crate::smaller::dots`]'s steps, which a screen and a desk printer show as they were.
pub const PICTURES: PicturePlan = STEPS[2];

/// What was written, and what the copy still says.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Cleaned {
    /// How many bytes the document was.
    pub before: u64,
    /// How many the copy is.
    pub after: u64,
    /// How many notes were left out.
    pub notes: usize,
    /// How many notes and fields are part of their page, and why others are not.
    pub joined: joined::Joined,
    /// How many hidden layers were left out.
    pub layers: usize,
    /// How many signatures the copy no longer has.
    pub signatures: usize,
    /// How many files are inside the copy, each as it was put there.
    pub files: usize,
    /// What was to go and is still in the copy; empty where it is clean.
    pub left: Vec<Left>,
}

/// One thing the finished copy still says, found by reading it again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Left {
    /// It has earlier ends, so many of them.
    EarlierStates(usize),
    /// It holds so many objects nothing leads to.
    Loose(usize),
    /// So many notes.
    Notes(usize),
    /// So many notes and fields that the page could show itself.
    NotesAndFields(usize),
    /// So many layers that nobody is shown.
    HiddenLayers(usize),
    /// So many places still say who or when, or keep a program's private data.
    Traces(usize),
}

impl Left {
    /// What it is, as a person is told it.
    #[must_use]
    pub fn sentence(self) -> String {
        match self {
            Self::EarlierStates(many) => format!("{many} earlier state(s) of the file"),
            Self::Loose(many) => {
                format!("{many} piece(s) of the file that nothing shows any more")
            }
            Self::Notes(many) => format!("{many} note(s)"),
            Self::NotesAndFields(many) => {
                format!("{many} note(s) or field(s) that could be part of the page")
            }
            Self::HiddenLayers(many) => format!("{many} hidden layer(s)"),
            Self::Traces(many) => {
                format!("{many} place(s) that say who made something, with what, or when")
            }
        }
    }
}

/// The word a line begins with that names something still in the copy ([`Cleaned::lines`]).
pub const LEFT: &str = "still there: ";
/// The word a line begins with that says of some notes and fields why they are not part of the page
/// ([`Cleaned::lines`]).
pub const NOT_JOINED: &str = "still notes or fields: ";
/// The word the line of the files inside begins with ([`Cleaned::lines`]).
pub const FILES: &str = "files inside: ";

impl Cleaned {
    /// The account, a line for each thing, in words that a window shows as they are.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![format!(
            "size: {}, and it was {}",
            crate::smaller::size(usize::try_from(self.after).unwrap_or(usize::MAX)),
            crate::smaller::size(usize::try_from(self.before).unwrap_or(usize::MAX)),
        )];
        if self.notes > 0 {
            lines.push(format!("notes left out: {}", self.notes));
        }
        if self.joined.joined > 0 {
            lines.push(format!(
                "notes and fields made part of the page: {}",
                self.joined.joined
            ));
        }
        lines.extend(
            self.joined
                .sentences()
                .map(|sentence| format!("{NOT_JOINED}{sentence}")),
        );
        if self.layers > 0 {
            lines.push(format!("hidden layers left out: {}", self.layers));
        }
        lines.extend(
            self.left
                .iter()
                .map(|left| format!("{LEFT}{}", left.sentence())),
        );
        if self.files > 0 {
            lines.push(format!("{FILES}{}", self.files));
        }
        lines
    }

    /// The account as the report's JSON has it.
    pub(crate) fn to_json(&self) -> Vec<(String, crate::json::Value)> {
        use crate::json::Value;
        vec![
            ("bytes_before".to_owned(), Value::bytes(self.before)),
            ("bytes_after".to_owned(), Value::bytes(self.after)),
            ("notes_left_out".to_owned(), Value::count(self.notes)),
            (
                "notes_and_fields_made_part_of_the_page".to_owned(),
                Value::count(self.joined.joined),
            ),
            (
                "still_notes_or_fields".to_owned(),
                Value::Array(self.joined.sentences().map(Value::text).collect()),
            ),
            (
                "hidden_layers_left_out".to_owned(),
                Value::count(self.layers),
            ),
            ("signatures_gone".to_owned(), Value::count(self.signatures)),
            ("files_inside".to_owned(), Value::count(self.files)),
            (
                "still_there".to_owned(),
                Value::Array(
                    self.left
                        .iter()
                        .map(|left| Value::text(left.sentence()))
                        .collect(),
                ),
            ),
        ]
    }
}

/// Changed objects by the number they stand under, as [`Document::supplemented`] takes them.
pub(crate) type Changed = BTreeMap<ObjectId, Object>;

/// `document` with `changed` in place of what it holds under those numbers.
pub(crate) fn with(document: &Document, changed: Changed) -> Document {
    let earlier = document.supplement().map(Arc::as_ref);
    document.supplemented(Some(Arc::new(Supplement::over(earlier, changed))))
}

/// Writes the copy.
///
/// Each step reads the document as the step before left it, so a note that goes takes its name and
/// its date with it, and what a step stops leading to is not in the file at the end.
///
/// # Errors
///
/// [`Refusal::Reconstructed`] where only this reader's recovery reads the document,
/// [`Refusal::Assembly`] where the copy cannot be made or does not open, and [`Refusal::Sink`]
/// where it cannot be written.
pub(crate) fn run(
    plan: &CleanPlan,
    document: &Document,
    source: &Source,
    sinks: &dyn Sinks,
    budget: &Budget,
    report: &mut Report,
) -> Result<(), Refusal> {
    let root = crate::optimize::catalog_of(document)?;
    crate::optimize::refuse_a_source_a_copy_would_carry_broken(document, root)?;
    let failed = |error: &dyn std::fmt::Display| Refusal::Assembly(error.to_string());

    // Before anything changes, since a signature is of the file as it came.
    let unsigning = Unsigning::of(document);
    let mut unsigned = Changed::new();
    crate::optimize::without_the_security_store(document, root, &mut unsigned);
    let mut standing = crate::unsigned::without(with(document, unsigned), root);

    let mut notes = 0;
    if plan.without.notes {
        (standing, notes) = notes::without(&standing)?;
    }
    let mut joined = joined::Joined::default();
    if plan.without.notes_and_fields {
        (standing, joined) = joined::joined(standing, root)?;
    }
    let mut layers = 0;
    if plan.without.hidden_layers {
        (standing, layers) = layers::without(standing, root)?;
    }
    if plan.without.picture_dots {
        let made = Album::of(&standing, Streams::DEFAULT).make(PICTURES).edits;
        standing = with(&standing, made);
    }
    let kept = traces::without(&standing, root, plan.without.who_and_when);
    let mut additions = Dictionary::new();
    if let Some(information) = kept.information {
        additions.insert(Name::new(&b"Info"[..]), Object::Dictionary(information));
    }
    let standing = with(&standing, kept.changed);

    let options = Options {
        form: Form::of(document),
        object_streams: ObjectStreams::DEFAULT,
        // A stream of an encrypted file may name the filter it is encrypted by (§7.4.10), and is
        // then not this writer's to pack anew.
        streams: if document.is_encrypted() {
            Streams::Carry
        } else {
            Streams::DEFAULT
        },
    };
    let copy = standing_copy(
        &standing,
        &additions,
        options,
        CopyEncryption::Carried,
        &mut pdf_syntax::SystemEntropy,
    )
    .map_err(|error| failed(&error))?;

    let again = source
        .opened_like(copy.bytes, budget.limits)
        .map_err(|error| {
            Refusal::Assembly(format!(
                "the copy was made and does not open again, so it was not written: {error}"
            ))
        })?;
    let found = read_again::look(&again, plan.without);

    report.warnings.extend(crate::unsigned::warnings(
        &unsigning,
        plan.source,
        "the clean copy",
    ));
    report
        .warnings
        .extend(found.left.iter().map(|left| Warning {
            source: plan.source,
            page: None,
            detail: format!("the copy is not clean: {} still in it", left.sentence()),
        }));
    let settlement = pdfua::carried(&standing);
    let cleaned = Cleaned {
        before: u64::try_from(document.bytes().len()).unwrap_or(u64::MAX),
        after: u64::try_from(again.bytes().len()).unwrap_or(u64::MAX),
        notes,
        joined,
        layers,
        signatures: unsigning.signed().len(),
        files: found.files,
        left: found.left,
    };
    let origin = Origin::Cleaned {
        source: plan.source,
        pages: Pages::new(&again).len(),
        account: Box::new(cleaned),
    };
    let output = crate::repair::write(&plan.names, &again, origin, sinks)?;
    report.settled(plan.source, &output.name, settlement);
    report.outputs.push(output);
    Ok(())
}
