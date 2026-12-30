//! What a signature binds besides the digest taken over its range: the half of §12.8.1's first
//! question the digest cannot answer, and §12.8.2's answer about what happened after it.
//!
//! A digest that still matches says the bytes the `/ByteRange` names did not move. It says nothing
//! about the bytes the range leaves out, and nothing about the updates appended after it. Both
//! decide whether the word *valid* is true of the document a reader is looking at (review 2319,
//! G01 to G03; ADR 3937):
//!
//! - **ISO 32000-2 §12.8.1** puts the signature value, and nothing besides it, outside the range:
//!
//!   > Multiple discontiguous byte ranges shall be used to describe a digest that does not include
//!   > the signature value (the Contents entry) itself.
//!
//!   and ends the range at the `%%EOF` "terminating the incremental update that adds the digital
//!   signature dictionary to the document". A range that leaves out anything else, or stops inside
//!   its revision, has left bytes a reader parses under no digest. [`Unbound`] names which.
//! - **§12.8.2.2.2's Table 257**, §12.8.2.3 and §12.8.2.4 each say that a change the signature's
//!   transform does not permit invalidates it ("other changes shall invalidate the signature",
//!   "any modifications to specific form fields shall invalidate that recipient's signature").
//!   [`Later`] is what the comparison with the signed revision came to.
//!
//! [`Binding`] carries both into [`super::Verdict::reached`], which reads it before question 2, so
//! a signature whose range hides bytes or whose permitted changes were exceeded is never called
//! valid however well its key and path answer.

use std::fmt;

use pdf_syntax::FileBytes;

use crate::signature::{Coverage, Excluded, Signature};

/// What a `/ByteRange` leaves outside the digest besides the signature value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Unbound {
    /// The one region the range leaves out is not this signature's value as the file wrote it.
    NotTheSignatureValue {
        /// Where the region starts in the file.
        at: u64,
        /// How many bytes it holds.
        length: u64,
    },
    /// The range leaves out more than one region.
    MoreThanOneRegion {
        /// How many regions it leaves out.
        regions: usize,
    },
    /// The range stops neither at the file's end nor at the `%%EOF` ending a revision, so the
    /// rest of the revision it signed is parsed and unsigned.
    StopsInsideARevision,
    /// The range runs, pair after pair from the file's first byte, to a place this file does not
    /// have: what was signed ends after the file does, which is what a file cut off on its way
    /// looks like (ADR 11337).
    EndsPastTheFile {
        /// How many of the bytes it names are not there.
        missing: u64,
    },
    /// The range does not describe this file at all.
    NotThisFile,
}

impl fmt::Display for Unbound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotTheSignatureValue { at, length } => write!(
                f,
                "the {length} byte(s) it leaves out at offset {at} are not the signature value"
            ),
            Self::MoreThanOneRegion { regions } => {
                write!(
                    f,
                    "it leaves out {regions} regions, where only the signature value may be"
                )
            }
            Self::StopsInsideARevision => f.write_str(
                "it stops inside the revision it signed rather than at that revision's %%EOF",
            ),
            Self::EndsPastTheFile { missing } => write!(
                f,
                "it runs {missing} byte(s) past the end of this file, whose end is missing or \
                 was never what was signed"
            ),
            Self::NotThisFile => f.write_str("it does not describe this file"),
        }
    }
}

/// Which clause states the transform a later change was ranked against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Transform {
    /// §12.8.2.2's `/DocMDP`, ranked by Table 257.
    DocMdp,
    /// §12.8.2.3's `/UR3`, ranked by Table 258.
    UsageRights,
    /// §12.8.2.4's `FieldMDP`, ranked by the fields Table 259 selects.
    FieldMdp,
    /// §12.7.5.5's `/P` in a signed field's `/Lock`, ranked by Table 236 (ADR 5669).
    FieldLock,
}

impl Transform {
    /// The clause and table that state the transform.
    #[must_use]
    pub const fn clause(self) -> &'static str {
        match self {
            Self::DocMdp => "§12.8.2.2's Table 257",
            Self::UsageRights => "§12.8.2.3's Table 258",
            Self::FieldMdp => "§12.8.2.4's FieldMDP",
            Self::FieldLock => "§12.7.5.5's Table 236",
        }
    }
}

/// What the comparison of the current file with the revision a signature signed came to, where it
/// stops the word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Later {
    /// Changes the transform does not permit, which its clause says invalidate the signature.
    NotPermitted {
        /// The transform.
        transform: Transform,
        /// How many changed objects it does not permit.
        objects: u64,
    },
    /// Changes this program could not rank against the transform, so it cannot say they are
    /// permitted.
    NotRanked {
        /// The transform.
        transform: Transform,
        /// How many changed objects were not ranked.
        objects: u64,
    },
    /// The file was not compared with the revision the signature signed, so whether a later
    /// change is one the transform permits was never asked.
    NotCompared {
        /// The transform.
        transform: Transform,
    },
    /// Bytes follow the ones it signed and the two states could not be compared, for a signature
    /// that states no transform: what those bytes changed is not known.
    NotExamined,
}

impl fmt::Display for Later {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotPermitted { transform, objects } => write!(
                f,
                "{objects} object(s) changed after it in a way the signer did not allow, so it no \
                 longer holds (ISO 32000-2: {} does not permit it, and that clause says such a \
                 change shall invalidate the signature)",
                transform.clause()
            ),
            Self::NotRanked { transform, objects } => write!(
                f,
                "{objects} object(s) changed after it, and this program cannot say that the \
                 signer allowed it (ISO 32000-2: it cannot rank them against {})",
                transform.clause()
            ),
            Self::NotCompared { transform } => write!(
                f,
                "the changes after it were not compared with what it signed, so whether the \
                 signer allowed them was not decided (ISO 32000-2 {})",
                transform.clause()
            ),
            Self::NotExamined => write!(
                f,
                "bytes follow the ones it signed and the file was not compared with the revision \
                 it signed, so what they changed is not known"
            ),
        }
    }
}

/// Which of the two a range is that does not describe `file`: one [`Coverage`] would take as it
/// stands of a longer file, or none of any file.
fn not_this_file(signature: &Signature, file: &FileBytes) -> Unbound {
    let length = file.len() as u64;
    let end = signature
        .byte_range
        .last()
        .map_or(0, |(start, size)| start.saturating_add(*size));
    match end.checked_sub(length) {
        Some(missing) if missing > 0 && signature.coverage(end) != Coverage::Malformed => {
            Unbound::EndsPastTheFile { missing }
        }
        _ => Unbound::NotThisFile,
    }
}

/// What a signature binds beside its digest, as [`super::Verdict::reached`] reads it.
///
/// **Made from the signature and the file, and from nothing else** ([`Self::of_range`]): there is
/// no constructor that states the range is whole, so a caller cannot reach the word without the
/// range having been measured against the bytes it claims to sign.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    range: Option<Unbound>,
    later: Option<Later>,
}

impl Binding {
    /// The range half, measured against `file` (§12.8.1).
    ///
    /// Three answers of [`Excluded`] hide nothing and are not a shortfall:
    /// [`Excluded::TheSignatureValue`] is the clause's own shape,
    /// [`Excluded::TheDigitsOfTheSignatureValue`] signs the value's delimiters, which departs from
    /// §12.8.3.3.1's "shall fit precisely" and leaves no byte unsigned but the value's digits, and
    /// [`Excluded::Nothing`] leaves no byte unsigned at all (ADR 3937). An unreadable range is
    /// question 1's to answer and is not repeated here.
    #[must_use]
    pub fn of_range(signature: &Signature, file: &FileBytes) -> Self {
        let excluded = match signature.excluded(file) {
            Excluded::NotTheSignatureValue { at, length } => {
                Some(Unbound::NotTheSignatureValue { at, length })
            }
            Excluded::MoreThanOneRegion { regions } => Some(Unbound::MoreThanOneRegion { regions }),
            Excluded::RangeNotInThisFile => Some(not_this_file(signature, file)),
            _ => None,
        };
        let range = excluded.or_else(|| {
            match signature.coverage(file.len() as u64) {
                Coverage::Malformed => Some(not_this_file(signature, file)),
                // §12.8.1's end of the range, and Table 255's "shall cover the entire PDF file"
                // for the dictionaries `Signature::must_cover_whole_file` names, read as up to
                // the `%%EOF` ending the signature's own update (ADR 3230). The same test serves
                // the other dictionaries because a range stopping inside its revision leaves the
                // rest of that revision parsed and unsigned whatever its sub-filter says.
                _ if !signature.covers_its_revision(file) => Some(Unbound::StopsInsideARevision),
                _ => None,
            }
        });
        Self { range, later: None }
    }

    /// This binding, with what the comparison with the signed revision came to.
    ///
    /// The first answer that stops the word is kept, so a caller ranking against several
    /// transforms states them in the order it wants said.
    #[must_use]
    pub fn with_later(mut self, later: Option<Later>) -> Self {
        if self.later.is_none() {
            self.later = later;
        }
        self
    }

    /// What the range leaves unsigned besides the value, where it does.
    #[must_use]
    pub const fn range(&self) -> Option<&Unbound> {
        self.range.as_ref()
    }

    /// The later change that stops the word, where one does.
    #[must_use]
    pub const fn later(&self) -> Option<&Later> {
        self.later.as_ref()
    }

    /// A binding with nothing unbound, for tests that build answers by hand.
    #[cfg(test)]
    pub(crate) const fn whole() -> Self {
        Self {
            range: None,
            later: None,
        }
    }
}
