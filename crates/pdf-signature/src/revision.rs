//! ISO 32000-2 §12.8.2.2.2's second step: the signed revision of a file, beside the current one.
//!
//! # The clause, and the two steps it is
//!
//! > To validate a signature that uses the DocMDP transform method, a PDF processor first shall
//! > verify the byte range digest. Next, it shall verify that any modifications that have been
//! > made to the document are permitted by the transform parameters.
//!
//! [`crate::signature::Signature::integrity`] is the first step and has been since ADR 0215.
//! This module is the second: it reconstructs the two states the clause names, says object by
//! object how they differ, and ranks each difference against Table 257's `/P` — [`Kind`] is what
//! a change was taken to be and [`Verdict`] is what the level says about it.
//!
//! # Why a comparison is possible at all without mutating anything
//!
//! §12.8.2.2.2 says what the digest buys:
//!
//! > Once the byte range digest is validated, the portion of the document specified by the
//! > ByteRange entry in the signature dictionary (see "Table 255 -Entries in a signature
//! > dictionary") is known to correspond to the state of the document at the time of signing.
//! > Therefore, PDF processors may compare the signed and current versions of the document to see
//! > whether there have been modifications to any objects that are not permitted by the transform
//! > parameters.
//!
//! and §7.5.6 says where that portion stops: "changes shall be appended to the end of the file,
//! leaving its original contents intact", with "\[e]ach trailer shall be terminated by its own
//! end-of-file (%%EOF) marker". So the signed version of the document is a **prefix** of the
//! file the current version stands in, and reading it needs no edit of anything — only a second
//! [`Document`] opened over [`pdf_syntax::FileBytes::prefix`]. `CLAUDE.md`'s immutable `Document` is
//! therefore not an obstacle here but the thing that makes the comparison exact: both states are
//! functions of the same bytes.
//!
//! # Nothing here says "valid", and nothing says "permitted" by default
//!
//! A `/DocMDP` answer that says permitted without having compared is worse than one that refuses,
//! because the whole point of the transform is to be believed. Two rules follow and both are
//! load-bearing:
//!
//! - **Every way this comparison can fail to be a comparison is a named [`NotComparable`]**
//!   rather than a lenient default, and every object whose change cannot be ranked is named in
//!   [`Ranking::unrankable`] rather than counted as benign. [`Judgement`] has three answers where
//!   something changed — inside what the level permits, not inside it, or not ranked — and no
//!   fourth.
//! - **No answer here is a verdict on a signature.** §12.8.2.2.2 makes the byte range digest step
//!   one and this step two, and §12.8.1's third question is [`crate::trust`]'s, under anchors a
//!   host supplies (ADR 1039); the word itself belongs to [`crate::verdict::Valid`], which takes
//!   all three answers (ADR 1076). [`Judgement::WithinWhatIsPermitted`] is a statement about
//!   objects.
//!
//! ADRs 1043 and 1049.

mod allowance;
mod claim;
mod data;
mod dates;
mod declared;
mod defaults;
mod filling;
mod form;
mod hidden;
mod left_out;
mod packet;
mod part;
mod reach;
mod reading;
mod signing;
mod steps;
mod unread;
mod view;

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::xref::{self, Location, XrefTable};
use pdf_syntax::{Dictionary, Document, Object, ObjectId, SyntaxError};

use allowance::Allowance;
use claim::{Claim, Claims, Stands, Subject};
use dates::Dates;
use declared::Sought;
use defaults::{Defaults, Effect};
use form::Form;
use part::{Part, is_a_form, is_an_appearance};
use reach::{Reached, Ways};
use signing::{Identity, Signatures, State};
use unread::Written;

use crate::signature::{
    self, Coverage, Excluded, FieldMdp, Modification, Operation, Signature, SignedEnd, UsageRights,
    Value,
};

/// Most object numbers a [`Objects`] names before it stops naming and only counts.
///
/// **The standard states no bound on how many objects a revision may change** — §7.5.4's
/// ten-digit offset bounds the *file*, not the table — so the population this walks comes out of
/// the file and a report that named all of it would be the file's length in a diagnostic. The
/// count is always exact; what is bounded is the naming, which is for a person to read
/// (trap 38).
const MAX_NAMED: usize = 64;

/// An object number that is not inside §7.5.7's object stream, for [`placement`]'s key.
///
/// `u32::MAX` is a legal object number and this is an index *within* a stream, which Table 18's
/// type 2 entries bound by the stream's own `/N`; a stream with 2³²−1 objects in it does not
/// exist and could not be addressed if it did.
const NOT_IN_A_STREAM: u32 = u32::MAX;

/// The signed and current versions of one document, and how their objects differ.
///
/// Built by [`Comparison::of`], which is the only way to get one: a caller cannot pair a signed
/// revision with a document it did not come from.
#[derive(Debug)]
pub struct Comparison {
    /// The document as of the signed revision, opened from the prefix the signature signed.
    signed: Document,
    /// Where the signed revision ends, in bytes from the start of the file.
    end: u64,
    /// How many cross-reference sections stand at or after [`Self::end`].
    updates_after: usize,
    /// How the two states' objects differ.
    changes: Changes,
    /// Every changed object number, ascending and unabridged, but for objects an update wrote
    /// again as they stood, which modify nothing.
    ///
    /// [`Changes`] bounds its *naming* at [`MAX_NAMED`] and [`Ranking`] bounds its detail; this is
    /// the population both are views of, because a selection has to be applied to all of it. It is
    /// bounded by the file's own object count, as [`compare`]'s own set already is.
    changed: BTreeSet<u32>,
    /// [`Self::changed_objects`].
    kinds: BTreeMap<u32, Kind>,
    /// Which form field each changed object belongs to, over both states' whole forms, because
    /// Table 256's `/Data` may name a field that did not itself change.
    subjects: Form,
    /// The changed field dictionaries whose inheritable entries moved, which changes every field
    /// beneath that states none of its own (Table 226).
    inherited: BTreeSet<u32>,
    /// The changed objects that are data added for a store or for a timestamp nobody sees.
    material: BTreeSet<u32>,
    /// Whether the catalog was admitted declaring a developer extension it did not declare.
    declares: bool,
    /// What is said beside every level.
    beside: Beside,
    /// [`Self::left_out_of_the_trailer`].
    left_out_of_the_trailer: Vec<&'static str>,
    /// The entries of the form itself that moved, and the fields that rest on them.
    defaults: Defaults,
    /// The signature, as the revision it signed states it.
    stated: Signature,
    /// The objects Table 256's `/Data` may name to scope the analysis to every field there is.
    ///
    /// Three of them, and the first is the one a real producer writes. Table 15's `/Root` is
    /// "\[t]he catalog dictionary for the PDF file", so a `/Data` naming it puts the whole document
    /// under the analysis and therefore every field in it — which is what
    /// `xfa_filled_imm1344e.pdf`'s `FieldMDP` states, the corpus's only one. Table 29's
    /// `/AcroForm` — the catalog's entry for "\[t]he document's interactive form" — and Table 224's
    /// `/Fields`, "\[a]n array of references to the document's root fields (those with no ancestors
    /// in the field hierarchy)", are the two narrower objects that reach the same population.
    form: BTreeSet<u32>,
    /// What each changed object was seen to *do*, in Table 258's vocabulary.
    ///
    /// The second of the two rankings, and a different question from [`Self::tally`]'s: Table 257
    /// ranks a change against a `/DocMDP` level and Table 258 against the rights a `UR` signature
    /// grants, so an object is classified once into each vocabulary and neither is derived from
    /// the other. [`Exercise`] says why the two disagree about a form field added — Table 257 has
    /// no operation for it and Table 258 has `/Form` `Add`.
    exercises: BTreeMap<Exercise, Objects>,
    /// What each changed object is, counted exactly and named up to [`MAX_NAMED`] per kind.
    ///
    /// Keyed by [`Kind`] and by the disposition of the update carrying it, because both are
    /// decided once — [`Ranking`] only turns them into a verdict, and it does that per level
    /// rather than per object.
    tally: BTreeMap<(Kind, Disposition), Objects>,
}

/// Why two states of a file could not be compared.
///
/// Every one of these is a refusal, and the reason it is named rather than folded into a
/// "changed" answer is the module comment's: a transform method exists to be believed, and the
/// conditions under which this reader cannot answer are exactly the conditions a forger would
/// like it to guess in.
#[derive(Debug, thiserror::Error)]
pub enum NotComparable {
    /// The `/ByteRange` does not name bytes of this file, so there is no prefix to open.
    #[error("the signature's byte range does not describe this file")]
    RangeNotInThisFile,
    /// The `/ByteRange` names bytes of this file and the file on disk would not give them.
    #[error("the file on disk did not give the bytes the signature's byte range names")]
    RangeNotReadable,
    /// The signed bytes do not stop where §12.8.1 says a signed range stops.
    ///
    /// The range ends in the middle of a revision, so the prefix is not a state the document was
    /// ever in: a reader opening it would see a cross-reference section the signer's own file
    /// continued past. [`Signature::signed_end`] is the check.
    #[error("the signed range stops at {0:?} rather than at an end-of-file marker")]
    NotARevisionBoundary(SignedEnd),
    /// Something besides the signature value sits inside the signed range's hole.
    ///
    /// The prefix would be a *document with unsigned bytes in the middle of it*, and comparing it
    /// with the current file would give a forger the one answer worth having: two states that
    /// agree, over bytes only one of them was hashed over. [`Signature::excluded`] is the check.
    #[error("the signed range leaves out {0:?} rather than the signature value alone")]
    MoreThanTheValueIsUnsigned(Excluded),
    /// The prefix could not be held.
    #[error("the signed revision's bytes could not be held: {0}")]
    PrefixNotHeld(#[source] std::io::Error),
    /// The prefix did not open as a document.
    #[error("the signed revision did not open as a document: {0}")]
    PrefixNotADocument(#[source] SyntaxError),
    /// The signed bytes open as a document that does not hold this signature.
    ///
    /// §12.8.1 has the range run to the end of "the incremental update that adds the digital
    /// signature dictionary to the document", so the dictionary the signer wrote is in it. Where
    /// it is not, what the signature was made to mean cannot be read from what it signed.
    #[error("the revision it signed does not hold that signature")]
    SignatureNotInItsRevision,
    /// One of the two states' cross-reference tables was rebuilt by scanning for objects, or
    /// read past a `/Prev` that named no section.
    ///
    /// A scanned table is this reader's synthesis and not the file's statement, so an object it
    /// places is placed on the evidence of a header rather than of a cross-reference section; a
    /// table whose chain was cut places the older sections' numbers the same way, and a number
    /// freed only by an unread section comes back. Comparing two tables where either was
    /// recovered would compare one file's word with another's guess (ADR 2526 section 6).
    #[error(
        "the {which} document's cross-reference table was recovered, by scanning or past a cut chain"
    )]
    RecoveredByScan {
        /// Which of the two — `"signed"` or `"current"`.
        which: &'static str,
    },
    /// What an object of one of the two states reads as is not one answer: it is loaded through a
    /// reference to itself, or past one of this reader's bounds, or objects lie inside one another.
    ///
    /// What another program shows of it, or this one once a bound is spent, need not be what this
    /// comparison read (ADRs 9959, 10091 and 10160).
    #[error(
        "an object of the signed or the current document reads differently by what is read before it"
    )]
    NotReadOneWay,
}

/// Object numbers, named up to `MAX_NAMED` of them and counted in full, with the entries of the
/// trailer that changed as they did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Objects {
    named: Vec<u32>,
    in_the_trailer: Vec<&'static str>,
    count: u64,
}

impl Objects {
    /// How many there are.
    #[must_use]
    pub fn count(&self) -> u64 {
        self.count
    }

    /// The numbers of the first `MAX_NAMED` objects among them, ascending.
    #[must_use]
    pub fn named(&self) -> &[u32] {
        &self.named
    }

    /// The entries of the trailer among them, each counted as one: `Root`, `Info` or `Encrypt`
    /// (Table 15). What is written in the trailer itself has no object number to be named by.
    #[must_use]
    pub fn in_the_trailer(&self) -> &[&'static str] {
        &self.in_the_trailer
    }

    /// Whether there are none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Folds another set in, keeping the count exact and the naming bounded.
    fn absorb(&mut self, other: &Self) {
        self.count = self.count.saturating_add(other.count);
        self.in_the_trailer.extend(&other.in_the_trailer);
        for &number in &other.named {
            if self.named.len() < MAX_NAMED {
                self.named.push(number);
            }
        }
    }

    /// Puts the names back in ascending order after a fold across several kinds.
    fn sort_named(&mut self) {
        self.named.sort_unstable();
        self.in_the_trailer.sort_unstable();
    }

    /// Records an entry of the trailer.
    fn push_entry(&mut self, entry: &'static str) {
        self.count = self.count.saturating_add(1);
        self.in_the_trailer.push(entry);
    }

    /// Records one, keeping the count exact and the naming bounded.
    fn push(&mut self, number: u32) {
        self.count = self.count.saturating_add(1);
        if self.named.len() < MAX_NAMED {
            self.named.push(number);
        }
    }
}

/// How the objects of two states of a file differ.
///
/// **Two states agree about an object when both tables place it alike and both read the same there.**
/// The digest makes the signed bytes "known to correspond to the state of the document at the time
/// of signing" (§12.8.2.2.2), and it says nothing of what a reader takes from them: an entry that
/// did not move may still lead to a length, to an object stream or, where it is wrong, to a header
/// that the update wrote (`revision::reading`, ADR 9969). A file nothing was appended to is one
/// state, and is not read twice.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changes {
    /// Object numbers the current file defines and the signed revision did not.
    pub added: Objects,
    /// Object numbers both define, in different places or with different content in one place.
    pub redefined: Objects,
    /// Object numbers the signed revision defined and the current file does not.
    ///
    /// §7.5.6's deletion: "\[d]eleted objects shall be left unchanged in the PDF file, but shall
    /// be marked as deleted by means of their cross-reference entries."
    pub removed: Objects,
    /// Object numbers neither state could be placed in, so nothing is claimed about them.
    ///
    /// A refusal held per object rather than for the comparison as a whole: an entry naming a
    /// containing stream the table does not place, or an offset outside the revision that
    /// declared it. §7.5.7 forbids the nesting that would otherwise need a walk: an object stream
    /// "is a stream object in which a sequence of indirect objects may be stored", and the first
    /// entry of that clause's list of what "shall not be stored in an object stream" is "\[s]tream
    /// objects". So one level of resolution is the whole of it, and anything deeper is counted
    /// here rather than followed.
    pub unplaceable: Objects,
    /// Whether the trailer's `/Root` names a different object than it did.
    ///
    /// Apart from [`Self::trailer_moved`], because it is the entry whose change moves the whole
    /// document: Table 15 makes `/Root` "\[t]he catalog dictionary for the PDF file".
    pub catalog_moved: bool,
    /// The other entries of the trailer that name something else than they did: `/Info` and
    /// `/Encrypt`.
    ///
    /// §7.5.6: "The added trailer shall contain all the entries except the Prev entry (if
    /// present) from the previous trailer, whether modified or not." `/ID` is not one of these:
    /// §14.4 makes it say which file this is, and nothing in it is the document's content. Writers
    /// that sign by incremental update replace both its halves, against that clause's "shall not
    /// change", and what they changed is the identifier (ADR 9701).
    pub trailer_moved: Vec<&'static str>,
}

impl Changes {
    /// Whether the two states define the same objects in the same places, under the same catalog.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.added.is_empty()
            && self.redefined.is_empty()
            && self.removed.is_empty()
            && self.unplaceable.is_empty()
            && !self.catalog_moved
            && self.trailer_moved.is_empty()
    }
}

/// What a changed object **is**, in the vocabulary Table 257 ranks changes in.
///
/// Table 257 names what each level permits — "filling in forms, instantiating page templates,
/// and signing" for 2, and those "as well as annotation creation, deletion, and modification"
/// for 3 — so ranking a change means first deciding which of those, if any, it was. Anything
/// this reader cannot place is [`Kind::Unclassified`] and is **never** ranked as permitted; the
/// rule that governs the whole module is that a lenient default is worse than a refusal.
///
/// **Table 257's third permitted operation is [`Kind::TemplateInstantiated`]**, and what tells it
/// apart from any other page added is §12.7.7's own sentence about where a template lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// The update wrote the object again and it says exactly what it said.
    ///
    /// §12.8.2.2.2's step two is about "modifications that have been made to the document", and
    /// an object restated without change is a modification to the *file* and not to the document
    /// — which is why even level 1 permits it, where level 1 permits nothing else. The test is
    /// over the whole object, stream data included, because a dictionary that matches over bytes
    /// that do not is precisely the lenient default this module exists to refuse.
    RestatedUnchanged,
    /// §7.5.8's cross-reference stream: the update's own table, rather than anything it says.
    ///
    /// Not a change to the document at any level, and the standard is what settles that rather
    /// than convenience. §7.5.6 gives every incremental update a cross-reference section of its
    /// own, §7.5.8 lets that section *be* an object, and Table 257 disregards an update that
    /// carries only DSS data — which such an update could not be if its own table counted. So a
    /// level that permits any change at all permits the table that records it.
    ///
    /// It is that only while nothing the document holds names it: a stream a widget shows is what
    /// the widget shows (ADR 9961).
    CrossReferenceStream,
    /// §7.5.7's object stream: what the update's objects are carried in, rather than one of them.
    ///
    /// The current table places other objects in it, and nothing the document holds names it.
    /// Each object in it is ranked by itself, so the stream has nothing left to say (ADR 9961).
    ObjectStream,
    /// An object an update added that the current state's trailer leads to by no way, whatever it is.
    ///
    /// ISO 32000-2 §7.7.1: "A PDF document can be regarded as a hierarchy of objects contained in
    /// the body section of a PDF file. At the root of the hierarchy is the document's catalog
    /// dictionary". What hangs nowhere in it is in the file and changes nothing of the document, so
    /// no level forbids it. An update that puts one into the hierarchy changes the object it
    /// hangs it from, and the comparison is always between the signed state and the current one. A page
    /// object is never this: a reader that finds no page in the tree looks for one (ADR 9957).
    OutsideTheDocument,
    /// A field dictionary whose changed entries are the ones filling one in writes.
    ///
    /// Table 257's "filling in forms". Decided by *which keys differ*, not by the object's type:
    /// a widget annotation is an annotation whatever else it is, and level 2 permits filling it
    /// in while forbidding annotating it, so the two have to be told apart by what the update
    /// actually wrote. `FILLING_WRITES` is that set and says where each key comes from.
    FieldFilledIn,
    /// A field written with another appearance, state or date, and with the value it had.
    ///
    /// Programs that fill in one field draw the others again, and Table 257 ranks it as
    /// [`Self::FieldFilledIn`]. It is said apart because no value came with it: whether what the
    /// field now shows is what it holds is answered of a check box and a radio button by
    /// [`Comparison::shows_another_state`], and asked of the others by who draws them
    /// ([`Comparison::fields_touched`]; ADRs 10385, 10441 and 11180).
    FieldDrawnAgain,
    /// A signature applied — Table 257's "signing".
    ///
    /// A `/FT /Sig` field that gained a signature the signed revision did not hold, and the Table
    /// 255 dictionary that is its value. §12.7.5.5 makes that the shape signing takes: a
    /// signature "shall be the value of a signature field".
    Signing,
    /// A signature the signed revision held, taken away or changed.
    ///
    /// Not signing, and named by none of Table 257's lists.
    SignatureUndone,
    /// A signature field added or removed with no signature in it.
    ///
    /// Building a form rather than signing or filling one in, which Table 257 names at no level.
    UnsignedSignatureField,
    /// A page instantiated from a template — Table 257's "instantiating page templates".
    ///
    /// §12.7.7 is what makes this decidable, and it decides it in two sentences. The first says
    /// where a template is:
    ///
    /// > If the page is not intended to be displayed by the PDF processor, it shall be referenced
    /// > from the name dictionary's Templates tree instead.
    ///
    /// and the second says what instantiating one produces:
    ///
    /// > A script executed by an ECMAScript action can add the named page to the current document
    /// > as a regular page.
    ///
    /// So the operation takes a page the *signed* revision already held out of reach of the page
    /// tree and puts a regular page into it — and the added page's content is that template's,
    /// because it **is** the named page. `instantiated` is that test, over the content the two
    /// pages carry rather than over the reference by which either names it: §12.7.7 states the
    /// identity of the page and says nothing about whether an implementation shares the content
    /// stream or copies it, so a reader that insisted on a shared object would be ranking a
    /// mechanic the clause never fixed.
    ///
    /// **A page tree node carries the same kind, and only under the narrowest condition.** Adding
    /// a page to the tree rewrites the `/Pages` node that receives it, and that rewrite is a
    /// change to the document like any other; it is part of *this* operation only where the node
    /// changed in Table 30's `/Kids` and `/Count` alone, gained nothing but instantiated pages,
    /// and lost nothing. Anything else about the page tree is [`Kind::Unclassified`] and refused.
    TemplateInstantiated,
    /// An appearance stream belonging to a field this update filled in.
    ///
    /// Filling a field is not optional about this. Table 166's `/AP`: "Every annotation
    /// (including those whose Subtype value is Widget , as used for form fields), except for the
    /// two cases listed below, shall have at least one appearance dictionary." So an appearance
    /// stream added beside a filled field is part of the fill, and a level that permits the one
    /// permits the other.
    FieldAppearance,
    /// An annotation created, deleted or modified — the whole of what level 3 adds to level 2.
    Annotation,
    /// An appearance stream belonging to an annotation this update created, changed or removed.
    AnnotationAppearance,
    /// §12.8.4's validation material, or §12.8.5's document timestamp with the registration it
    /// needs: the signature field whose value it is, that field's place in the form's `/Fields`
    /// and its page's `/Annots`, and the catalog's `/DSS` entry.
    ///
    /// What Table 257 carves out of the question entirely, *when a whole update holds nothing
    /// else*: "\[c]hanges to a PDF that are incremental updates which include only the data
    /// necessary to add DSS's … and/or document timestamps … to the document shall not be
    /// considered as changes to the document as defined in the choices below." The carve-out is
    /// therefore a judgement about a revision and not about an object, which is what
    /// `Disposition` carries.
    ValidationMaterial,
    /// The catalog of an update that adds [`Kind::ValidationMaterial`], declaring a developer
    /// extension it did not declare before (§7.12).
    ///
    /// The declaration says that the file uses the store, for a reader of an earlier version; no
    /// reader shows it. The owner admits it where it gains entries and loses none
    /// (`doc/questions/A2772`), and in no other update (ADR 10343).
    ExtensionDeclared,
    /// The catalog, declaring a developer extension more, where the search for the update that declared
    /// it stopped before it had an answer.
    ///
    /// The extension is admitted beside validation material the same update added
    /// ([`Self::ExtensionDeclared`]), and which update that was is looked for back through a bounded
    /// number of states (ADRs 10357 and 10382). Past the bound nothing was found against the
    /// declaration and nothing for it, so it is ranked by no level (ADR 10438).
    DeclarationNotFollowed,
    /// The date the document was last changed, in the information dictionary (§14.3.3) or in the
    /// document's metadata stream (§14.3.2), and nothing else they say.
    ///
    /// Table 257 names it at no level, while §14.3.3 calls it "The date and time the document was
    /// most recently modified", which is what every permitted change makes it. The owner admits it
    /// at levels 2 and 3 (`doc/questions/A2770`, ADR 10342). An update that adds a store or a
    /// timestamp and dates the document holds more than the data §12.8.2.2.2 sets apart.
    ModificationDate,
    /// Table 15's `/Root` names a different object than the signed revision's trailer did.
    CatalogReplaced,
    /// Neither state places the object, or an update wrote it so that this reader could not read it, so
    /// nothing is known about it — not even that it changed.
    Unplaceable,
    /// A signature that is seen at two places, and the fields or widgets on pages that show it.
    ///
    /// §12.7.5.5: "The location of a signature within a document can have a bearing on its legal
    /// meaning. For this reason, signature fields shall never refer to more than one annotation." Two
    /// seals of one signature are no signature applied, whether one field has both or each has a
    /// field, and no level lists what they are (ADR 10596).
    SignatureAtTwoPlaces,
    /// The form, or the catalog that holds it, whose `/SigFlags` changed and nothing else, where no
    /// signature applied accounts for it.
    ///
    /// Table 225's bits say that the document has signature fields and warn of a save that would
    /// break its signatures. Writing them applies no signature and is no other operation of Table
    /// 257's either, so no level lists it (ADRs 10437 and 10597).
    SignatureFlags,
    /// None of the above. A change, named, and ranked as permitted by no level.
    Unclassified,
}

/// The entries filling in a field writes, and the only ones it writes.
///
/// - `V`, Table 226: "The field's value, whose format varies depending on the field type."
/// - `AP`, Table 166: the appearance dictionary every widget "shall have at least one" of, which
///   §12.7.4.3 makes the processor's to construct for a variable text field.
/// - `AS`, Table 166: "The annotation's appearance state , which selects the applicable
///   appearance stream from an appearance subdictionary" — how a checkbox's new value shows.
/// - `M`, Table 166: "The date and time when the annotation was most recently modified."
const FILLING_WRITES: [&str; 4] = ["V", "AP", "AS", "M"];

/// The entries a document timestamp's own field and widget may state and still show and do nothing
/// (Tables 166, 191, 226, 228 and 234), beside `/AP`, `/AS` and `/MK`, which depend on the
/// rectangle.
///
/// Stated as what is let through, because an entry this comparison does not know is one it cannot
/// say anything of: `/BG` outside `/MK` is no entry of Table 192's, and a reader that takes it for
/// one paints the page with it (ADR 9970). `/Border` and `/BS` give a widget's border a width and
/// no colour, which is `/MK`'s `/BC`. `/Kids` may name the field's own widgets and nothing else.
const STAMP_ENTRIES: [&str; 20] = [
    "Type",
    "Subtype",
    "FT",
    "T",
    "V",
    "P",
    "F",
    "Rect",
    "M",
    "NM",
    "Ff",
    "Parent",
    "Kids",
    "StructParent",
    "DA",
    "Q",
    "DR",
    "H",
    "Border",
    "BS",
];

/// The entries a signature field or its widget may state beside [`STAMP_ENTRIES`] when an update adds
/// it with a signature in it: the seal, and what a signer's program is told or shows of the field.
/// `/Lock` and `/SV`, which say what a later signature is to lock and to be, are asked by what they
/// hold ([`Part::Lock`], [`Part::Seed`]).
///
/// Stated as what is let through, for [`STAMP_ENTRIES`]' reason. `/A` and `/AA` act on whoever opens
/// the page, and a layer (`/OC`) shows the seal or does not, so none of them is signing (ADR
/// 10379). `/AR.SigFieldData` is an entry a widespread signing program writes; no clause names it,
/// and it holds a string. What else goes with a signature by what it says is asked by
/// [`goes_with_the_signature`].
const SEAL_ENTRIES: [&str; 9] = [
    "AP",
    "AS",
    "MK",
    "C",
    "Contents",
    "Lang",
    "TU",
    "TM",
    "AR.SigFieldData",
];

/// Every entry that a table gives a widget or a field: Table 166's, of any annotation; Table 191's, of a
/// widget; Table 226's, of any field; Table 228's, of variable text; and those of Tables 230, 232, 234
/// and 235, of a button, a text, a choice and a signature. `/PMD` is not the standard's: Adobe's
/// Supplement to it (`ExtensionLevel` 3) gives it to the widget of a barcode field.
///
/// None of them is an entry of nobody's table, whatever it holds ([`goes_with_the_signature`]).
const OF_A_TABLE: [&str; 44] = [
    "Type",
    "Subtype",
    "Rect",
    "Contents",
    "P",
    "NM",
    "M",
    "F",
    "AP",
    "AS",
    "Border",
    "C",
    "StructParent",
    "OC",
    "AF",
    "ca",
    "CA",
    "BM",
    "Lang",
    "H",
    "MK",
    "A",
    "AA",
    "BS",
    "Parent",
    "FT",
    "Kids",
    "T",
    "TU",
    "TM",
    "Ff",
    "V",
    "DV",
    "DA",
    "Q",
    "DS",
    "RV",
    "Opt",
    "MaxLen",
    "TI",
    "I",
    "Lock",
    "SV",
    "PMD",
];

/// The entries by which a field's own dictionary says how its widget looks and what it does when a
/// person uses it: Table 166's, but for the two that say which annotation it is, and Table 191's, but
/// for the triggers and the field it belongs to; and of Table 228 those that say how a value is set.
///
/// A change to one is an annotation's modification, which level 3 permits. Every other entry of a
/// field is the form's: what a value stands for (`/Opt`), how long it may be, what a signature is to
/// lock, or one this comparison does not know (ADR 10379).
const WIDGET_ENTRIES: [&str; 23] = [
    "Rect",
    "Contents",
    "P",
    "NM",
    "F",
    "Border",
    "C",
    "StructParent",
    "OC",
    "AF",
    "ca",
    "CA",
    "BM",
    "Lang",
    "H",
    "MK",
    "A",
    "BS",
    "DA",
    "Q",
    "DS",
    "RV",
    "TU",
];

/// How far a `/Parent` chain is followed looking for Table 226's inheritable `/FT`.
///
/// §12.7.4.1 states no bound — "\[a]n interactive PDF processor shall not limit the range of
/// inheritance for field dictionaries" — so this is a guard against a cycle rather than a
/// reading of the clause, and a chain longer than this yields no field type rather than a wrong
/// one, which sends the object to [`Kind::Unclassified`].
const MAX_FIELD_ANCESTRY: usize = 64;

/// How many entries of the signed revision's `/Templates` tree are held for comparison.
///
/// §12.7.7 states no bound on how many pages a document may name, so the population comes out of
/// the file and this is a guard rather than a reading (trap 38). A document naming more than this
/// has pages beyond the cut compared against nothing, which sends a page instantiated from one of
/// them to [`Kind::Unclassified`] — a refusal, which is the direction this module always takes
/// when it runs out of what it can establish.
const MAX_TEMPLATES: usize = 256;

/// How many bytes of one page's content are held for that comparison.
///
/// The same reasoning: §7.3.8's stream length is the file's to state. A template whose content
/// exceeds this is not compared, so the page instantiated from it is refused rather than ranked.
const MAX_TEMPLATE_CONTENT: usize = 1 << 20;

/// What one update after the signed revision is, as far as Table 257's carve-out is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Disposition {
    /// The update carries no validation material, so the carve-out does not arise.
    Ordinary,
    /// The update carries validation material and nothing else, so Table 257 disregards it.
    Disregarded,
    /// The update carries validation material **and** objects that are not that.
    ///
    /// The carve-out can then be neither applied nor denied: the clause's condition is that an
    /// update "include only the data necessary" for a DSS or a document timestamp, and an update
    /// this reader cannot read that way is one it has not judged. §12.8.5.2's document timestamp
    /// is the standing reason — it "shall be determined by examining signature fields", so a real
    /// one touches the interactive form as well as the store, and this reader does not follow it
    /// that far. Every object of such an update is [`Verdict::Unrankable`].
    Mixed,
}

/// What one level of Table 257 says about one changed object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Table 257 does not count this as a change to the document at all.
    Disregarded,
    /// This level permits the change.
    Permitted,
    /// This level does not permit it: "other changes shall invalidate the signature".
    NotPermitted,
    /// Not ranked — and therefore **not** permitted either.
    Unrankable,
}

/// One changed object, what it is, and what a level says about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ranked {
    /// The object number.
    pub number: u32,
    /// What the object is.
    pub kind: Kind,
    /// What the level says about it.
    pub verdict: Verdict,
}

/// Table 257's ranking of one comparison's changes against one level.
///
/// Every changed object lands in exactly one of the four buckets, and the counts are exact —
/// the naming is bounded by `MAX_NAMED` per bucket the way [`Objects`] is everywhere else.
/// **Nothing is dropped**: an object this reader could not place appears in
/// [`Ranking::unrankable`] rather than being left out of the arithmetic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ranking {
    /// The level ranked against.
    pub level: Modification,
    /// Objects in updates Table 257 says are not changes to the document.
    pub disregarded: Objects,
    /// Objects this level permits to have changed.
    pub permitted: Objects,
    /// Objects this level does not permit to have changed.
    pub not_permitted: Objects,
    /// Objects that were not ranked, and are therefore not permitted by default either.
    pub unrankable: Objects,
    /// The first `MAX_NAMED` objects in full, ascending — for a person to read.
    pub detail: Vec<Ranked>,
}

impl Ranking {
    /// The one-line answer: three possibilities where something changed, and no fourth.
    ///
    /// The order is the conservative one. A single object this level forbids settles the
    /// question whatever else is unranked — "other changes shall invalidate the signature" needs
    /// one change, not all of them. Only when nothing is forbidden does an unranked object
    /// decide, and then it decides against answering rather than for permitting.
    #[must_use]
    pub fn judgement(&self) -> Judgement {
        if !self.not_permitted.is_empty() {
            return Judgement::NotPermitted {
                level: self.level,
                objects: self.not_permitted.count(),
            };
        }
        if !self.unrankable.is_empty() {
            return Judgement::NotClassified {
                level: self.level,
                objects: self.unrankable.count(),
            };
        }
        if self.permitted.is_empty() && self.disregarded.is_empty() {
            return Judgement::NoChangeToRank;
        }
        Judgement::WithinWhatIsPermitted {
            level: self.level,
            objects: self.permitted.count(),
            disregarded: self.disregarded.count(),
        }
    }
}

/// The most of what the updates after a signature brought, from the least to the most
/// ([`Comparison::brought`]).
///
/// **It says what was written and not what it covers**: a signature's box or a mark may lie over
/// words that were signed, which is a question about the drawn page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Brought {
    /// Nothing that counts as a change at Table 257's strictest level: no object, validation
    /// material, a time stamp.
    Nothing,
    /// Signatures, and what goes with signing.
    Signatures,
    /// Fields filled in, and perhaps signatures.
    FilledIn,
    /// Annotations made, changed or taken away, and perhaps what stands above.
    Marks,
    /// Anything else, or something this reader could not place.
    More,
}

/// What Table 257's `/P` says about a set of changes.
///
/// Three answers where something changed, and the fourth answer this deliberately does not have
/// is the point: **nothing here says a signature is valid.** §12.8.2.2.2 makes the byte range
/// digest step one and this step two, and §12.8.1's third question — whether the signer is
/// trusted — is [`crate::trust`]'s, answered against anchors a host supplies rather than a store
/// this crate keeps (ADR 1039), and the word itself is [`crate::verdict::Valid`]'s, which takes
/// all three answers together (ADR 1076). What a caller gets
/// is what this step alone can support: the change is inside what the level permits, it is not,
/// or it could not be ranked and the objects that could not be are named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Judgement {
    /// There is no change to rank: the current file's objects are the signed revision's objects,
    /// at the same places, under the same catalog.
    ///
    /// **Not a verdict on the signature**, for the reason above.
    NoChangeToRank,
    /// Every change is one this level permits.
    ///
    /// Table 257's own vocabulary, object by object — not an absence of evidence. A single
    /// object this reader could not place would have made this [`Judgement::NotClassified`].
    WithinWhatIsPermitted {
        /// The level the change was ranked against.
        level: Modification,
        /// How many objects were ranked as permitted.
        objects: u64,
        /// How many were in updates Table 257 does not count as changes at all.
        disregarded: u64,
    },
    /// At least one change is one this level does not permit.
    ///
    /// "\[O]ther changes shall invalidate the signature" for levels 2 and 3; for level 1, "any
    /// change to the document shall invalidate the signature".
    NotPermitted {
        /// The level the change was ranked against.
        level: Modification,
        /// How many objects this level does not permit to have changed.
        objects: u64,
    },
    /// **Refused.** Nothing is forbidden and something was not ranked, so no answer is given.
    ///
    /// [`Ranking::unrankable`] names them. The standing reasons: an object neither state can
    /// place, a change that is none of Table 257's operations, a replaced catalog, a `/P` outside
    /// 1 to 3, and an update carrying validation material beside objects that are not that.
    NotClassified {
        /// The level the change was ranked against.
        level: Modification,
        /// How many objects could not be ranked.
        objects: u64,
    },
}

/// Why §12.8.2.4's analysis has no subject to be performed on.
///
/// §12.8.1's Table 256 is where `/Data` is, and it says what the analysis runs over:
///
/// > (Required when TransformMethod is FieldMDP, shall be an indirect reference) An indirect
/// > reference to the object in the document upon which the object modification analysis should
/// > be performed.
///
/// A transform that states none, or states one naming something this reader cannot resolve to a
/// part of the interactive form, has not scoped anything — and a ranking computed over a subject
/// nobody chose would be this module's standing failure, an answer arrived at by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NotScoped {
    /// The transform states no `/Data`, which Table 256 requires of this method alone.
    #[error("the FieldMDP transform states no /Data, which Table 256 requires of it")]
    NoData,
    /// `/Data` names an object that is neither the interactive form nor a field in it.
    #[error(
        "the FieldMDP transform's /Data names object {0}, which is not this document's \
         interactive form nor a field in it"
    )]
    DataIsNotTheForm(u32),
}

/// Whether §12.8.2.4's transform includes one changed object, and on what footing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Included {
    /// The object belongs to a form field Table 259's selection names.
    ///
    /// §12.8.2.4's own consequence: "any modifications to specific form fields shall invalidate
    /// that recipient's signature".
    Covered,
    /// The object belongs to a form field the selection does not name, so the transform permits
    /// the change: `/Include` names "\[o]nly those form fields specified in Fields".
    Outside,
    /// `/Data` does not scope the analysis to this object, so this transform says nothing about
    /// it — §12.8.2.1's "excluded in revision comparison", and the word is the clause's.
    ///
    /// **Not a permission.** Table 257's levels rank a change §12.8.2.4 excludes;
    /// [`Comparison::rank`] is where that answer lives, and the two transforms are asked
    /// separately because the standard states them separately.
    Excluded,
    /// The object is in the interactive form and no chain of `/T` entries names its field.
    ///
    /// §12.7.4.2 builds a fully qualified name "from the partial field names of the field and all
    /// of its ancestors", so a field tree that names none of them states nothing a `/Fields` array
    /// can match — and matching it against nothing would be a lenient default.
    Undecided,
}

/// One changed object, the field it belongs to, and what §12.8.2.4's transform says about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopedTo {
    /// The object number.
    pub number: u32,
    /// §12.7.4.2's fully qualified name of the field it belongs to, where it has one.
    pub field: Option<String>,
    /// Whether the transform includes it.
    pub included: Included,
}

/// §12.8.2.4's transform applied to one comparison's changes, object by object.
///
/// The four buckets are [`Included`]'s four answers, counted exactly and named up to
/// `MAX_NAMED` apiece, the way [`Ranking`] holds Table 257's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldRanking {
    /// Objects belonging to a field the transform covers.
    pub covered: Objects,
    /// Objects belonging to a field it does not cover.
    pub outside: Objects,
    /// Objects the transform's `/Data` does not scope the analysis to.
    pub excluded: Objects,
    /// Objects in the form whose field this reader could not name.
    pub undecided: Objects,
    /// The first `MAX_NAMED` in full, ascending — for a person to read.
    pub detail: Vec<ScopedTo>,
}

impl FieldRanking {
    /// The one-line answer, on [`Ranking::judgement`]'s conservative ordering.
    #[must_use]
    pub fn judgement(&self) -> FieldJudgement {
        if !self.covered.is_empty() {
            return FieldJudgement::CoveredFieldChanged {
                objects: self.covered.count(),
            };
        }
        if !self.undecided.is_empty() {
            return FieldJudgement::NotClassified {
                objects: self.undecided.count(),
            };
        }
        if self.outside.is_empty() && self.excluded.is_empty() {
            return FieldJudgement::NoChangeToRank;
        }
        FieldJudgement::NoCoveredFieldChanged {
            outside: self.outside.count(),
            excluded: self.excluded.count(),
        }
    }
}

/// What §12.8.2.4's transform says about a set of changes.
///
/// **Not a verdict on a signature**, for [`Judgement`]'s reason and one of its own — §12.8.2.4:
///
/// > FieldMDP signatures shall be validated in a similar manner to DocMDP signatures.
///
/// and §12.8.2.2.2 makes the byte range digest the step before this one. Nothing here reaches the
/// word
/// *valid*, which [`crate::verdict::Valid`] holds and only an anchored proof constructs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldJudgement {
    /// Nothing in the transform's scope changed, and nothing outside it did either.
    NoChangeToRank,
    /// A field the transform covers changed.
    ///
    /// §12.8.2.4: "any modifications to specific form fields shall invalidate that recipient's
    /// signature".
    CoveredFieldChanged {
        /// How many objects belonging to a covered field changed.
        objects: u64,
    },
    /// Something changed and none of it was a field this transform covers.
    NoCoveredFieldChanged {
        /// How many changed objects belong to a field outside the selection.
        outside: u64,
        /// How many the `/Data` scope excludes from this analysis altogether.
        excluded: u64,
    },
    /// **Refused.** Nothing covered changed and something in the form could not be named.
    NotClassified {
        /// How many objects could not be attributed to a field.
        objects: u64,
    },
}

/// The Table 258 rights this comparison cannot recognise in a changed object, each by name.
///
/// Table 258 names twenty-three rights across five arrays and [`Operation`] has a variant for
/// eight of them; these are the other fifteen, and they are listed rather than counted for
/// trap 5's reason — a reader told that a change is outside a `UR` signature's rights is owed the
/// list of rights the answer could not have been about.
///
/// Three groups, and what puts each here:
///
/// - **`/Document` `FullSave`** and `/Form` `SubmitStandalone`: neither is a modification to an
///   object. Table 258 calls the first one that "permits a user to save the document along with
///   modified form and/or annotation data", which is a permission to write a file rather than
///   something a written file records.
/// - **`/EF`'s four**: operations "on named embedded files", which §7.11.4 puts in the name
///   dictionary's `/EmbeddedFiles` tree. A file added or removed there is a change to objects
///   [`Kind::Unclassified`] already refuses, and telling the four apart would be a classifier this
///   comparison does not have.
/// - **the rest**: `Copy`, `Import`, `Export`, `Online`, `SummaryView` and `BarcodePlaintext` name
///   what a *user interface* may do with content — none of them writes a change into the file that
///   a comparison of two revisions could see.
pub const RIGHTS_NOT_RECOGNISED: &[(&str, &str)] = &[
    ("Document", "FullSave"),
    ("Annots", "Copy"),
    ("Annots", "Import"),
    ("Annots", "Export"),
    ("Annots", "Online"),
    ("Annots", "SummaryView"),
    ("Form", "Import"),
    ("Form", "Export"),
    ("Form", "SubmitStandalone"),
    ("Form", "BarcodePlaintext"),
    ("Form", "Online"),
    ("EF", "Create"),
    ("EF", "Delete"),
    ("EF", "Modify"),
    ("EF", "Import"),
];

/// What one changed object was taken to have done, in Table 258's vocabulary.
///
/// The [`Kind`] of the same object answers Table 257's question and this answers §12.8.2.3's, and
/// the two are computed together and neither from the other. They disagree in both directions and
/// the disagreements are the reason this type exists: a form field *added* is
/// [`Kind::Unclassified`] because Table 257 names no such operation, and it is
/// [`Operation::FormFieldAdded`] because Table 258 does; a page instantiated from a template is
/// permitted by Table 257's levels 2 and 3 outright and needs `/Form` `SpawnTemplate` here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Exercise {
    /// Not a modification to the document at all, so no right is needed for it.
    ///
    /// [`Kind::RestatedUnchanged`] and [`Kind::CrossReferenceStream`], on the arguments those two
    /// carry: an object restated as it stood is a change to the file and not to the document, and
    /// §7.5.8's cross-reference stream is the update's own table rather than anything it says.
    /// Table 258 has no carve-out of Table 257's kind and needs none for either.
    Nothing,
    /// One of Table 258's rights, which the update is seen to have exercised.
    Did(Operation),
    /// No right this reader can name.
    ///
    /// **Not a permission and not a prohibition.** The standing members are an object no table
    /// places, a replaced catalog, a page or a stream that is none of Table 258's subjects,
    /// §12.8.4's validation material — for which Table 258 states no right at all, where Table 257
    /// states a carve-out — and an object that is a form field *and* an annotation at once, added
    /// or removed, where `/Form` `Add` and `/Annots` `Create` both describe what happened and
    /// nothing in the file says which the producer needed.
    Unrecognised,
}

/// What a `UR` signature's Table 258 rights say about one changed object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RightVerdict {
    /// Nothing was modified, so no right was needed.
    NotAModification,
    /// The rights grant the operation this change is.
    Granted,
    /// The rights do not grant it, which §12.8.2.3 makes a modification "not permitted by the
    /// transform parameters".
    NotGranted,
    /// Not ranked — and therefore **not** granted either.
    Unrecognised,
}

/// One changed object, what it did, and what the rights say about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Exercised {
    /// The object number.
    pub number: u32,
    /// What the update was seen to have done to it.
    pub exercise: Exercise,
    /// What the rights say about that.
    pub verdict: RightVerdict,
}

/// Table 258's ranking of one comparison's changes against the rights one `UR` signature grants.
///
/// [`Ranking`]'s shape exactly, because it answers the same shape of question about the same
/// objects: every changed object lands in one bucket, the counts are exact, the naming is bounded
/// by `MAX_NAMED`, and an object this reader could not rank is in [`Self::unrecognised`] rather
/// than absent from the arithmetic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RightsRanking {
    /// Objects whose change modified nothing in the document.
    pub not_a_modification: Objects,
    /// Objects whose operation these rights grant.
    pub granted: Objects,
    /// Objects whose operation these rights do not grant.
    pub not_granted: Objects,
    /// Objects whose operation this reader cannot name.
    pub unrecognised: Objects,
    /// The first `MAX_NAMED` objects in full, ascending — for a person to read.
    pub detail: Vec<Exercised>,
}

impl RightsRanking {
    /// The one-line answer, on [`Ranking::judgement`]'s conservative ordering and for its reason.
    ///
    /// A single operation the rights do not grant settles the question whatever else is unranked:
    /// §12.8.2.3 asks "whether there have been modifications to any objects that are not permitted
    /// by the transform parameters", and one such modification answers it.
    #[must_use]
    pub fn judgement(&self) -> RightsJudgement {
        if !self.not_granted.is_empty() {
            return RightsJudgement::OutsideTheRightsGranted {
                objects: self.not_granted.count(),
            };
        }
        if !self.unrecognised.is_empty() {
            return RightsJudgement::NotClassified {
                objects: self.unrecognised.count(),
            };
        }
        if self.granted.is_empty() && self.not_a_modification.is_empty() {
            return RightsJudgement::NoChangeToRank;
        }
        RightsJudgement::WithinTheRightsGranted {
            objects: self.granted.count(),
        }
    }
}

/// What Table 258's rights say about a set of changes.
///
/// **Not a verdict on a signature**, for [`Judgement`]'s reason: §12.8.2.3 puts the byte range
/// digest first — "First, a PDF processor shall verify the byte range digest" — and this is the
/// step after it. Nothing here reaches the word *valid*, which [`crate::verdict::Valid`] holds and
/// only an anchored proof constructs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RightsJudgement {
    /// There is no change to rank.
    NoChangeToRank,
    /// Every change is an operation these rights grant.
    WithinTheRightsGranted {
        /// How many objects were ranked as granted.
        objects: u64,
    },
    /// At least one change is an operation these rights do not grant.
    ///
    /// §12.8.2.3: "If the signature is invalid because the document has been modified in a way
    /// that is not permitted or the identity of the signer is not granted the extended
    /// permissions, additional rights shall not be granted." The first of those two is what this
    /// answers; the second is §12.8.1's third question, which [`crate::trust`] answers against
    /// anchors a host supplies.
    OutsideTheRightsGranted {
        /// How many objects the rights do not grant.
        objects: u64,
    },
    /// **Refused.** Nothing is outside the rights and something was not ranked.
    NotClassified {
        /// How many objects could not be ranked.
        objects: u64,
    },
}

impl Comparison {
    /// The state of `current` when `signature` was made, beside `current` itself.
    ///
    /// The structural preconditions are checked first and each failure is its own
    /// [`NotComparable`], because a prefix that is not a revision is not a state this document
    /// was ever in and comparing against one would produce an answer with no meaning.
    ///
    /// **This does not verify anything.** §12.8.2.2.2 puts the byte range digest first and this
    /// second; a caller runs [`Signature::integrity`] itself and decides what to do with the
    /// answer. Pairing the two here would hide the ordering the clause states.
    ///
    /// # Errors
    ///
    /// [`NotComparable`], one variant per way the two states cannot be put beside each other.
    pub fn of(signature: &Signature, current: &Document) -> Result<Self, NotComparable> {
        let since = current.bytes_parsed();
        let compared = Self::through(signature, current);
        // What the document at hand has met, or has read, may be what a window or an earlier
        // comparison asked it for, and nothing this one rests on. One that has read nothing then
        // says.
        if matches!(compared, Err(NotComparable::NotReadOneWay))
            && (!reading::has_one_answer(current) || reading::has_read_too_much(current, since))
            && let Ok(unread) = current.open_revision(current.bytes().clone())
        {
            steps::open();
            return Self::through(signature, &unread);
        }
        compared
    }

    /// [`Self::of`], `current` being asked at the end whether what it answered is the one answer.
    fn through(signature: &Signature, current: &Document) -> Result<Self, NotComparable> {
        let boundary = boundary(signature, current)?;
        match signature.signed_end(current.bytes()) {
            SignedEnd::AtAnEndOfFileMarker => {}
            SignedEnd::RangeNotInThisFile => return Err(NotComparable::RangeNotInThisFile),
            SignedEnd::RangeNotReadable => return Err(NotComparable::RangeNotReadable),
            other @ SignedEnd::Elsewhere => {
                return Err(NotComparable::NotARevisionBoundary(other));
            }
        }
        if current.was_recovered() || current.cross_reference_chain_was_cut() {
            return Err(NotComparable::RecoveredByScan { which: "current" });
        }
        let signed = open_prefix(current, boundary)?;
        if signed.was_recovered() || signed.cross_reference_chain_was_cut() {
            return Err(NotComparable::RecoveredByScan { which: "signed" });
        }
        // The pages such a file shows are found by a scan over all of it, whatever its table says.
        if current.bytes().len() > boundary && !reading::leads_to_a_page(&signed) {
            return Err(NotComparable::RecoveredByScan { which: "signed" });
        }
        let stated = signature::as_stated_in(&signed, signature)
            .ok_or(NotComparable::SignatureNotInItsRevision)?;
        // not a repair: a usize past u64 does not exist on any target this builds for.
        let end = u64::try_from(boundary).unwrap_or(u64::MAX);
        let sections = xref::sections(current.bytes(), current.limits());
        let tables: BTreeSet<usize> = sections
            .iter()
            .map(|section| section.offset)
            .filter(|&offset| u64::try_from(offset).unwrap_or(u64::MAX) >= end)
            .collect();
        let updates_after = tables.len();
        let written = Written::of(&signed, current);
        let (changes, touched) = compare(&signed, current, end, &written)?;
        let moved = touched.iter().map(|&(number, _)| number);
        if !reading::are_read_within_the_files(&signed, current, moved) {
            return Err(NotComparable::NotReadOneWay);
        }
        let classified = classify(&signed, current, &touched, &changes, &tables, &written)
            .ok_or(NotComparable::NotReadOneWay)?;
        let left_out_of_the_trailer = left_out::of(&signed, current, &sections);
        let listed = listed_otherwise(&signed, current, &touched);
        let all_read = listed.is_some();
        let Listed { gained, lost } = listed.unwrap_or_default();
        let mut shown = classified.of_the_form;
        shown.extend(gained);
        let mut subjects = Form::of(
            &signed,
            current,
            &classified.changed,
            &lost,
            &form::Shown {
                objects: &shown,
                written_in_a_page: classified.written_in_a_page,
            },
        );
        // A widget taken off its page is a change to its field, and here some were not looked for.
        subjects.cut |= !all_read;
        let mut form = form_objects(current);
        form.extend(form_objects(&signed));
        let inherited = inherited_from(&signed, current, &touched);
        let defaults = Defaults::of(&signed, current, subjects.fields(), &classified.changed);
        // Everything has been read. Where nothing was appended there is one state, whatever it says.
        let is_one_state = current.bytes().len() <= boundary;
        let is_read_one_way =
            !classified.is_doubtful && [&signed, current].into_iter().all(reading::has_one_answer);
        if !is_one_state && !is_read_one_way {
            return Err(NotComparable::NotReadOneWay);
        }
        Ok(Self {
            inherited,
            defaults,
            material: classified.material,
            declares: classified.declares,
            beside: classified.beside,
            left_out_of_the_trailer,
            signed,
            end,
            updates_after,
            changes,
            tally: classified.tally,
            exercises: classified.exercises,
            changed: classified.changed,
            kinds: classified.kinds,
            subjects,
            stated,
            form,
        })
    }

    /// The signature as the revision it signed states it: the name, the reason, the time and the
    /// transforms its signer wrote.
    ///
    /// §12.8.1's range covers that dictionary and not one a later update wrote under the same
    /// object number, so where the two differ this is the one the signature vouches for.
    #[must_use]
    pub fn stated(&self) -> &Signature {
        &self.stated
    }

    /// Whether either state's interactive form holds more fields, or deeper ones, than
    /// [`Self::against_field_mdp`] walks, or has a widget written inside a page, which no change
    /// can be followed back to.
    ///
    /// Where it does, no change is ranked as outside what a transform locks: the field it belongs
    /// to may be one that was not read.
    #[must_use]
    pub fn form_was_cut(&self) -> bool {
        self.subjects.cut
    }

    /// The document as it stood when the signature was made.
    #[must_use]
    pub fn signed_revision(&self) -> &Document {
        &self.signed
    }

    /// [`Self::signed_revision`], for a caller that shows it and is done comparing.
    #[must_use]
    pub fn into_signed_revision(self) -> Document {
        self.signed
    }

    /// Where the signed revision ends, in bytes from the start of the file.
    #[must_use]
    pub fn end(&self) -> u64 {
        self.end
    }

    /// How many cross-reference sections the file states at or after [`Self::end`].
    ///
    /// §7.5.6 gives every incremental update one, so this is the number of revisions appended
    /// after signing. Table 257 needs it before any object is ranked: an update that "include\[s]
    /// only the data necessary to add DSS's … and/or document timestamps … shall not be
    /// considered as changes to the document", which is a question asked of a whole update.
    #[must_use]
    pub fn updates_after(&self) -> usize {
        self.updates_after
    }

    /// How the two states' objects differ.
    #[must_use]
    pub fn changes(&self) -> &Changes {
        &self.changes
    }

    /// Table 257's ranking of those differences against `level`, object by object.
    ///
    /// Every changed object is in exactly one of [`Ranking`]'s four buckets and the counts are
    /// exact, which is the whole of what makes the answer worth having: an object this reader
    /// could not place is in `unrankable` and not quietly absent.
    #[must_use]
    pub fn rank(&self, level: Modification) -> Ranking {
        let mut ranking = Ranking {
            level,
            disregarded: Objects::default(),
            permitted: Objects::default(),
            not_permitted: Objects::default(),
            unrankable: Objects::default(),
            detail: Vec::new(),
        };
        for (&(kind, disposition), objects) in &self.tally {
            let verdict = verdict(level, kind, disposition);
            match verdict {
                Verdict::Disregarded => ranking.disregarded.absorb(objects),
                Verdict::Permitted => ranking.permitted.absorb(objects),
                Verdict::NotPermitted => ranking.not_permitted.absorb(objects),
                Verdict::Unrankable => ranking.unrankable.absorb(objects),
            }
            for &number in objects.named() {
                ranking.detail.push(Ranked {
                    number,
                    kind,
                    verdict,
                });
            }
        }
        ranking.disregarded.sort_named();
        ranking.permitted.sort_named();
        ranking.not_permitted.sort_named();
        ranking.unrankable.sort_named();
        ranking.detail.sort_unstable_by_key(|ranked| ranked.number);
        ranking.detail.truncate(MAX_NAMED);
        ranking
    }

    /// The one-line answer [`Self::rank`] comes to.
    #[must_use]
    pub fn against(&self, level: Modification) -> Judgement {
        self.rank(level).judgement()
    }

    /// What each changed object is, counted by [`Kind`] and named up to `MAX_NAMED` apiece.
    ///
    /// The population [`Self::rank`] ranks, before any level is applied — which is what a report
    /// says to a person who wants to know what an update *did* rather than whether one `/P` value
    /// permitted it. Ascending by [`Kind`], and a kind with nothing in it does not appear.
    #[must_use]
    pub fn kinds(&self) -> Vec<(Kind, Objects)> {
        let mut folded: BTreeMap<Kind, Objects> = BTreeMap::new();
        for (&(kind, _), objects) in &self.tally {
            folded.entry(kind).or_default().absorb(objects);
        }
        folded
            .into_iter()
            .map(|(kind, mut objects)| {
                objects.sort_named();
                (kind, objects)
            })
            .collect()
    }

    /// Every object that is another than it was in the signed revision, by number, with what it is.
    ///
    /// Unabridged where [`Self::kinds`] names at most `MAX_NAMED` of a kind, for whoever follows
    /// the changed objects to the pages that show them (ADR 11103). An object an update wrote again
    /// as it stood is not among them, nor is one that nothing in the document leads to.
    #[must_use]
    pub fn changed_objects(&self) -> &BTreeMap<u32, Kind> {
        &self.kinds
    }

    /// The most of what the updates brought, for whoever words it for a person (ADR 11337).
    ///
    /// **It errs to [`Brought::More`]**: every answer before it needs each changed object to be one
    /// a level of Table 257 names, so a change that could not be placed, a trailer that says less
    /// than it did, a page made from a pattern and a field that shows another state than it holds are
    /// all the last answer. `current` is the document the comparison was made with.
    #[must_use]
    pub fn brought(&self, current: &Document) -> Brought {
        let within = |level| {
            matches!(
                self.rank(level).judgement(),
                Judgement::NoChangeToRank | Judgement::WithinWhatIsPermitted { .. }
            )
        };
        if !self.left_out_of_the_trailer.is_empty() || self.beside.shows_another_state {
            return Brought::More;
        }
        if within(Modification::None) {
            return Brought::Nothing;
        }
        // What an update Table 257 disregards holds is no change, whatever its kind.
        let holds = |kinds: &[Kind]| {
            self.tally.keys().any(|(kind, disposition)| {
                *disposition != Disposition::Disregarded && kinds.contains(kind)
            })
        };
        if holds(&[Kind::TemplateInstantiated]) {
            return Brought::More;
        }
        // A signature's box has an appearance as any field's has, so the field says which was drawn.
        let filled = holds(&[Kind::FieldFilledIn, Kind::FieldDrawnAgain])
            || self.fields_touched(current).into_iter().any(|field| {
                let field = current.get(field);
                field
                    .as_dict()
                    .and_then(|field| field_type(current, field))
                    .is_none_or(|of| of != "Sig")
            });
        if within(Modification::FormFilling) {
            return if filled {
                Brought::FilledIn
            } else if holds(&[Kind::Signing]) {
                Brought::Signatures
            } else {
                Brought::More
            };
        }
        if within(Modification::FormFillingAndAnnotation) {
            return Brought::Marks;
        }
        Brought::More
    }

    /// Whether the updates declare a developer extension in the catalog beside validation material
    /// and this comparison admits it (§7.12, [`Kind::ExtensionDeclared`]), whichever kind the catalog
    /// has for what else was written there.
    #[must_use]
    pub fn declares_an_extension(&self) -> bool {
        self.declares
    }

    /// Whether an annotation the updates created or modified gained an action: an `/A` or an `/AA` it
    /// did not state, or states otherwise; or what such an entry names was written again.
    ///
    /// Table 257's level 3 permits the annotation and its tables give it the action, so the change is
    /// ranked as the annotation is, and what it does when a person uses it, or opens its page (Table
    /// 197's `/PO`), is said beside that (ADR 10434).
    #[must_use]
    pub fn brings_an_action(&self) -> bool {
        self.beside.acts
    }

    /// Whether a check box or a radio button that an update filled in or drew again now shows
    /// another state than its field's value names, and did not in the signed revision.
    ///
    /// ISO 32000-2 §12.7.5.2.3 and §12.7.5.2.4: "The value of the V key shall also be the value of
    /// the AS key." Where they differ the page shows the second, so a person reads one answer and a
    /// program that reads the form takes another. Table 257 ranks the writing and not what it says,
    /// so this is said beside the level and moves none. What the appearance of any other field shows
    /// is in the encoding of its fonts, which this crate does not read (ADR 10441):
    /// [`Self::fields_touched`] says which to ask.
    #[must_use]
    pub fn shows_another_state(&self) -> bool {
        self.beside.shows_another_state
    }

    /// The fields and widgets that an update changed, or that show or hold an object it changed, as
    /// `current` numbers them, which is the document the comparison was made with.
    ///
    /// Whether a text or a choice field shows the words of its value is a question about its fonts, so
    /// it is asked of these by a caller that draws them (ADR 11180).
    #[must_use]
    pub fn fields_touched(&self, current: &Document) -> Vec<ObjectId> {
        self.subjects.touched_by(current, &self.changed)
    }

    /// The entries of Table 15 that the trailer the signature covers states and the file's last one
    /// leaves out: `Root`, `Encrypt` and `Info`, and `ID` where the file is encrypted.
    ///
    /// §7.5.6 has every save state them again. Where one does not, this reader finds the entry in the
    /// older trailer and another may not, so what a person sees rests on the program. No object of the
    /// document changed by it, and no level ranks it (ADR 10709).
    #[must_use]
    pub fn left_out_of_the_trailer(&self) -> &[&'static str] {
        &self.left_out_of_the_trailer
    }

    /// §12.8.2.3's second step: which changes the rights a `UR` signature grants do not permit.
    ///
    /// The two steps are §12.8.2.2.2's shape and §12.8.2.3's own words:
    ///
    /// > First, a PDF processor shall verify the byte range digest to determine whether the
    /// > portion of the document specified by ByteRange corresponds to the state of the document
    /// > at the time of signing. Next, a PDF processor shall examine the current version of the
    /// > document to see whether there have been modifications to any objects that are not
    /// > permitted by the transform parameters.
    ///
    /// **The transform parameters are Table 258's rights, and that is what makes this a different
    /// ranking from [`Self::rank`]'s** rather than the same one under another name. Table 257
    /// states three levels each permitting a set of operations; Table 258 states twenty-three
    /// named rights in five arrays, and the file picks any subset of them. So the same changed
    /// object is classified twice — into [`Kind`] for the first question and into [`Exercise`] for
    /// this one — and the two answers differ in both directions: a form field added is
    /// [`Kind::Unclassified`] and [`Operation::FormFieldAdded`], and a page instantiated from a
    /// template is permitted outright by levels 2 and 3 and needs `/Form` `SpawnTemplate` here.
    ///
    /// [`UsageRights::permits`] applies Table 258's own two rules before the arrays are read:
    /// `/P` false means "any possible restriction may be ignored" and every operation is granted,
    /// and a `/V` other than `2.2` means "no rights shall be enabled" and none is.
    ///
    /// **Nothing here says the signature is valid**, and [`RightsJudgement`] says why at length.
    #[must_use]
    pub fn against_usage_rights(&self, rights: &UsageRights) -> RightsRanking {
        let mut ranking = RightsRanking {
            not_a_modification: Objects::default(),
            granted: Objects::default(),
            not_granted: Objects::default(),
            unrecognised: Objects::default(),
            detail: Vec::new(),
        };
        for (&exercise, objects) in &self.exercises {
            let verdict = match exercise {
                Exercise::Nothing => RightVerdict::NotAModification,
                Exercise::Unrecognised => RightVerdict::Unrecognised,
                Exercise::Did(operation) => {
                    if rights.permits(operation) {
                        RightVerdict::Granted
                    } else {
                        RightVerdict::NotGranted
                    }
                }
            };
            match verdict {
                RightVerdict::NotAModification => ranking.not_a_modification.absorb(objects),
                RightVerdict::Granted => ranking.granted.absorb(objects),
                RightVerdict::NotGranted => ranking.not_granted.absorb(objects),
                RightVerdict::Unrecognised => ranking.unrecognised.absorb(objects),
            }
            for &number in objects.named() {
                ranking.detail.push(Exercised {
                    number,
                    exercise,
                    verdict,
                });
            }
        }
        ranking.not_a_modification.sort_named();
        ranking.granted.sort_named();
        ranking.not_granted.sort_named();
        ranking.unrecognised.sort_named();
        ranking
            .detail
            .sort_unstable_by_key(|exercised| exercised.number);
        ranking.detail.truncate(MAX_NAMED);
        ranking
    }

    /// §12.8.2.4's transform applied to these changes: which of them it includes, and which
    /// covered field moved.
    ///
    /// This is §12.8.2.1's sentence executed rather than quoted — "\[t]ransform methods, along with
    /// transform parameters, shall determine which objects are included and excluded in revision
    /// comparison" — and it is the one transform whose parameters name a subject the file chooses.
    /// §12.8.2.4's Table 259 says which fields:
    ///
    /// > (Required) A name that, along with the Fields array, describes which form fields do not
    /// > permit changes after the signature is applied.
    ///
    /// and Table 256's `/Data` says which object the analysis runs on. Both are read: a field the
    /// selection names is [`Included::Covered`], one it does not is [`Included::Outside`], and an
    /// object the `/Data` scope does not reach is [`Included::Excluded`] — which is a statement
    /// about *this* transform and not a permission, because [`Self::rank`] is where Table 257
    /// ranks the same object.
    ///
    /// **What a store or a timestamp adds is no change to a field.** §12.8.2.4 has these signatures
    /// "validated in a similar manner to `DocMDP` signatures", and Table 257 says of both that they
    /// "shall not be considered as changes to the document". So a timestamp's own field, where it
    /// shows and does nothing, is [`Included::Excluded`] although `/Action` `/All` covers every name
    /// (ADR 9972).
    ///
    /// **What the form states for all its fields is asked for each field it covers.** A field with no
    /// `/DA` or `/Q` shows the form's (Table 224), and one whose appearance is built shows `/DR`'s
    /// font (ADR 9971).
    ///
    /// `/Fields` is matched against §12.7.4.2's fully qualified name, which Errata Collection 3's
    /// Issue #33 writes into the entry itself; [`crate::signature::FieldSelection::covers`] carries that reading.
    ///
    /// # Errors
    ///
    /// [`NotScoped`], where Table 256's `/Data` names no subject this reader can resolve.
    pub fn against_field_mdp(&self, transform: &FieldMdp) -> Result<FieldRanking, NotScoped> {
        let Some(data) = transform.data else {
            return Err(NotScoped::NoData);
        };
        let whole_form = self.form.contains(&data.number);
        if !whole_form && !self.subjects.names_a_field(data.number) {
            return Err(NotScoped::DataIsNotTheForm(data.number));
        }
        let mut ranking = FieldRanking {
            covered: Objects::default(),
            outside: Objects::default(),
            excluded: Objects::default(),
            undecided: Objects::default(),
            detail: Vec::new(),
        };
        let carried = self.defaults.carried_to(self.subjects.fields(), |field| {
            covers(transform, field, whole_form, data.number)
        });
        let lost = self.subjects.lost.keys();
        let moved: BTreeSet<u32> = self
            .changed
            .iter()
            .chain(lost)
            .chain(carried.keys())
            .copied()
            .collect();
        let subjects = Subjects::of(&self.subjects, transform, whole_form, data.number);
        for number in moved {
            let (mut field, mut included) = if self.material.contains(&number) {
                (None, Included::Excluded)
            } else {
                subjects.included(number, self.inherited.contains(&number), self.subjects.cut)
            };
            if included != Included::Covered
                && let Some((rests, effect)) = carried.get(&number)
            {
                field.clone_from(&rests.name);
                included = match effect {
                    Effect::Moved => Included::Covered,
                    Effect::Unknown => Included::Undecided,
                };
            }
            match included {
                Included::Covered => ranking.covered.push(number),
                Included::Outside => ranking.outside.push(number),
                Included::Excluded => ranking.excluded.push(number),
                Included::Undecided => ranking.undecided.push(number),
            }
            if ranking.detail.len() < MAX_NAMED {
                ranking.detail.push(ScopedTo {
                    number,
                    field,
                    included,
                });
            }
        }
        Ok(ranking)
    }

    /// The one-line answer [`Self::against_field_mdp`] comes to.
    ///
    /// # Errors
    ///
    /// [`NotScoped`], for the same reason.
    pub fn against_transform(&self, transform: &FieldMdp) -> Result<FieldJudgement, NotScoped> {
        Ok(self.against_field_mdp(transform)?.judgement())
    }
}

/// The fields one transform is asked about, by the objects that belong to them.
///
/// An object may belong to several fields — a font two appearances share, a field renamed between
/// the two states — and the strictest answer is the object's: a locked field that shares it has
/// been modified whatever else shares it. Table 259's `/Fields` was signed against the names the
/// signer saw, so a field is named by both states' names (ADR 2996).
struct Subjects<'a> {
    /// The first field the transform covers.
    covered: BTreeMap<u32, &'a form::Field>,
    /// The first field the transform covers that is, or stands below, an object. A field takes
    /// the entries it does not state from the field above it, so one whose ancestor's moved has
    /// moved too.
    covered_beneath: BTreeMap<u32, &'a form::Field>,
    /// The first field that has a name.
    named: BTreeMap<u32, &'a form::Field>,
    /// The first field in scope that has none.
    unnamed: BTreeMap<u32, &'a form::Field>,
    /// The first field in scope.
    scoped: BTreeMap<u32, &'a form::Field>,
}

impl<'a> Subjects<'a> {
    /// The fields of `form` as `transform` selects them, all of them in scope where `whole_form`
    /// and otherwise those under object `data`.
    fn of(form: &'a Form, transform: &FieldMdp, whole_form: bool, data: u32) -> Self {
        let scoped = |field: &form::Field| whole_form || field.under.contains(&data);
        let covered = |field: &form::Field| covers(transform, field, whole_form, data);
        Self {
            covered: form.first_owners(covered),
            covered_beneath: form.first_beneath(covered),
            named: form.first_owners(|field| field.name.is_some()),
            unnamed: form.first_owners(|field| scoped(field) && field.name.is_none()),
            scoped: form.first_owners(scoped),
        }
    }

    /// What the transform says about changed object `number`, and the name of the field that
    /// decided it. `inherited` is whether an entry a field below it inherits moved, and `cut`
    /// whether the form holds more fields than were read.
    fn included(&self, number: u32, inherited: bool, cut: bool) -> (Option<String>, Included) {
        let covered = self.covered.get(&number).or_else(|| {
            inherited
                .then(|| self.covered_beneath.get(&number))
                .flatten()
        });
        if let Some(field) = covered {
            return (field.name.clone(), Included::Covered);
        }
        let name = self.named.get(&number).and_then(|field| field.name.clone());
        let included = if cut || self.unnamed.contains_key(&number) {
            Included::Undecided
        } else if self.scoped.contains_key(&number) {
            Included::Outside
        } else {
            Included::Excluded
        };
        (name, included)
    }
}

/// Whether `transform` covers `field`: its selection has the name, and the field is in scope,
/// which all are where `whole_form` and otherwise those under object `data`.
fn covers(transform: &FieldMdp, field: &form::Field, whole_form: bool, data: u32) -> bool {
    (whole_form || field.under.contains(&data))
        && field
            .name
            .as_deref()
            .is_some_and(|name| transform.selection.covers(name))
}

/// The document as it stood when `signature` was made, opened from the bytes it signed.
///
/// §12.8.2.2.2 says the signed range "is known to correspond to the state of the document at the
/// time of signing", and that state can be read alone: what the signature certified, locked or
/// granted is in it whatever a later update did to the file. [`Comparison::of`] asks more — that
/// the two states can be put beside each other — and this does not.
///
/// # Errors
///
/// [`NotComparable`], where the range names no bytes of this file, leaves out more than the
/// signature value, or does not open as a document.
pub fn signed_revision(
    signature: &Signature,
    current: &Document,
) -> Result<Document, NotComparable> {
    open_prefix(current, boundary(signature, current)?)
}

/// Where the bytes `signature` signed stop, where its range describes this file and leaves out
/// the signature value alone.
fn boundary(signature: &Signature, current: &Document) -> Result<usize, NotComparable> {
    let file = current.bytes();
    let length = u64::try_from(file.len()).unwrap_or(u64::MAX);
    match signature.coverage(length) {
        Coverage::WholeFile | Coverage::Unsigned { .. } => {}
        Coverage::Malformed => return Err(NotComparable::RangeNotInThisFile),
    }
    match signature.excluded(file) {
        Excluded::TheSignatureValue | Excluded::TheDigitsOfTheSignatureValue => {}
        Excluded::RangeNotInThisFile => return Err(NotComparable::RangeNotInThisFile),
        Excluded::RangeNotReadable => return Err(NotComparable::RangeNotReadable),
        other => return Err(NotComparable::MoreThanTheValueIsUnsigned(other)),
    }
    let Some(&(start, size)) = signature.byte_range.last() else {
        return Err(NotComparable::RangeNotInThisFile);
    };
    usize::try_from(start.saturating_add(size)).map_err(|_| NotComparable::RangeNotInThisFile)
}

/// The first `boundary` bytes of `current`'s file, as a document, read by the key `current` was
/// opened by where the file is encrypted.
fn open_prefix(current: &Document, boundary: usize) -> Result<Document, NotComparable> {
    let prefix = current
        .bytes()
        .prefix(boundary)
        .map_err(NotComparable::PrefixNotHeld)?;
    current
        .open_revision(prefix)
        .map_err(NotComparable::PrefixNotADocument)
}

/// Where an object's bytes are, as a key two tables can be compared on.
///
/// `(offset, index)`: the offset of the object's own `N G obj` header, or of the object stream
/// holding it, and the index within that stream — [`NOT_IN_A_STREAM`] where there is none. Two
/// objects may share one, and one place may be read two ways, so an equal key says where to read
/// and not that nothing changed ([`reading`]).
/// `None` where the table does not place the object at all.
fn placement(xref: &XrefTable, number: u32) -> Option<(usize, u32)> {
    match xref.location(number)? {
        Location::Offset(at) => Some((at, NOT_IN_A_STREAM)),
        Location::InStream { stream, index } => match xref.location(stream)? {
            Location::Offset(at) => Some((at, index)),
            // §7.5.7 excludes "[s]tream objects" from an object stream, and an object stream is
            // one. A file stating the nesting anyway is not followed further.
            Location::InStream { .. } | Location::Supplied => None,
        },
        // In no byte, so in no state of the file.
        Location::Supplied => None,
    }
}

/// [`Changes`] between two states of one file, `end` being where the earlier one stops.
///
/// The second return is every changed object number with the bucket it landed in, unabridged —
/// [`Changes`] bounds its *naming* at [`MAX_NAMED`] and [`classify`] has to see all of them. It
/// is bounded by the file's own object count, as the set of the signed revision's numbers below
/// already is.
///
/// # Errors
///
/// [`reading::read_otherwise`]'s.
fn compare(
    signed: &Document,
    current: &Document,
    end: u64,
    written: &Written<'_>,
) -> Result<(Changes, Vec<(u32, Bucket)>), NotComparable> {
    let before = signed.xref();
    let after = current.xref();
    let mut changes = Changes {
        // By what is written there: a catalog that is no object of its own has no other place to
        // be compared in.
        catalog_moved: !same_value(before.trailer().get("Root"), after.trailer().get("Root")),
        trailer_moved: trailer_moved(signed, current),
        ..Changes::default()
    };
    let mut touched = Vec::new();
    // Placed alike by both tables, which says where each is filed and not yet what it says.
    let mut in_place = Vec::new();
    // Nothing was appended, and one reading of the same bytes is the other.
    let appended = u64::try_from(current.bytes().len()).unwrap_or(u64::MAX) > end;
    let in_the_signed_revision: BTreeSet<u32> = before.object_numbers().collect();
    for number in after.object_numbers() {
        if written.is_stated_in_doubt(number) {
            changes.unplaceable.push(number);
            touched.push((number, Bucket::Unplaceable));
            continue;
        }
        let here = placement(after, number);
        if !in_the_signed_revision.contains(&number) {
            changes.added.push(number);
            touched.push((number, Bucket::Added));
            continue;
        }
        let there = placement(before, number);
        match (there, here) {
            (Some(there), Some(here)) if there == here => {
                // An offset at or past the boundary is a table pointing outside the revision that
                // declared it, which is nothing this can say.
                if u64::try_from(there.0).unwrap_or(u64::MAX) >= end {
                    changes.unplaceable.push(number);
                    touched.push((number, Bucket::Unplaceable));
                } else if appended {
                    in_place.push(number);
                }
            }
            (Some(_), Some(_)) => {
                changes.redefined.push(number);
                touched.push((number, Bucket::Redefined));
            }
            _ => {
                changes.unplaceable.push(number);
                touched.push((number, Bucket::Unplaceable));
            }
        }
    }
    for number in before.object_numbers() {
        if after.location(number).is_none() {
            let (named, bucket) = if written.is_stated_in_doubt(number) {
                (&mut changes.unplaceable, Bucket::Unplaceable)
            } else {
                (&mut changes.removed, Bucket::Removed)
            };
            named.push(number);
            touched.push((number, bucket));
        }
    }
    // Neither table may describe a number whose entry it declared and this reader could not
    // read; the file's own headers then say what it is.
    let mut by_header: BTreeSet<u32> = BTreeSet::new();
    if appended {
        by_header.extend(signed.objects_without_an_entry());
        by_header.extend(current.objects_without_an_entry());
    }
    in_place.extend(
        by_header.into_iter().filter(|&number| {
            before.location(number).is_none() && after.location(number).is_none()
        }),
    );
    in_place.sort_unstable();
    let reading::Readings {
        otherwise,
        away_from_their_entries,
    } = reading::read_otherwise(signed, current, &in_place)?;
    if appended {
        let found: BTreeSet<u32> = otherwise.iter().copied().collect();
        let mut damaged: BTreeSet<u32> =
            reading::damaged_by_the_update(signed, current, signed.bytes().len())
                .into_iter()
                .collect();
        // An entry that was wrong when the file was signed leads nowhere in either state, so each program
        // looks for the object, and may find what an update wrote without an entry for it.
        damaged.extend(
            away_from_their_entries
                .into_iter()
                .chain(in_place.iter().copied().filter(|&number| {
                    steps::step();
                    written.has_another_place(number)
                }))
                .filter(|&number| written.is_an_older_writing(number)),
        );
        for number in damaged {
            if !found.contains(&number) {
                changes.unplaceable.push(number);
                touched.push((number, Bucket::Unplaceable));
            }
        }
    }
    for number in otherwise {
        changes.redefined.push(number);
        touched.push((number, Bucket::Redefined));
    }
    changes.redefined.sort_named();
    Ok((changes, touched))
}

/// The entries of [`Changes::trailer_moved`] that differ between the two trailers.
fn trailer_moved(signed: &Document, current: &Document) -> Vec<&'static str> {
    let (before, after) = (signed.trailer(), current.trailer());
    ["Info", "Encrypt"]
        .into_iter()
        .filter(|key| !same_value(before.get(key), after.get(key)))
        .collect()
}

/// Which of [`Changes`]'s buckets an object landed in, which decides where it is read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bucket {
    /// The current file defines it and the signed revision did not.
    Added,
    /// Both define it, in different places, or in one place that no longer reads as it did.
    Redefined,
    /// The signed revision defined it and the current file does not.
    Removed,
    /// Neither state can be trusted to place it.
    Unplaceable,
}

/// What the updates hold that no level ranks and the report says beside each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Beside {
    /// [`brings_an_action`].
    acts: bool,
    /// [`filling::shows_another_state`].
    shows_another_state: bool,
}

/// What [`classify`] came to for one comparison.
struct Classified {
    /// Every changed object by [`Kind`] and by its update's [`Disposition`].
    tally: BTreeMap<(Kind, Disposition), Objects>,
    /// The same objects by [`Exercise`].
    exercises: BTreeMap<Exercise, Objects>,
    /// Their numbers, but for those an update wrote again as they stood.
    changed: BTreeSet<u32>,
    /// What each of those is.
    kinds: BTreeMap<u32, Kind>,
    /// Those of them that are [`Kind::ValidationMaterial`].
    material: BTreeSet<u32>,
    /// Whether the catalog declares a developer extension more, and was admitted with it.
    declares: bool,
    /// What is said beside every level.
    beside: Beside,
    /// [`Reached::of_the_form`].
    of_the_form: BTreeSet<u32>,
    /// [`Reached::written_in_a_page`].
    written_in_a_page: bool,
    /// [`Reached::is_doubtful`].
    is_doubtful: bool,
}

/// The document timestamps of §12.8.5 that the updates added, by object number.
#[derive(Default)]
struct Timestamps {
    /// The signature fields that hold them, and those fields' widgets, none of which shows or does
    /// anything.
    fields: BTreeSet<u32>,
    /// Their dictionaries, which are values and belong in no array of fields or annotations.
    values: BTreeSet<u32>,
    /// Those of the fields the update added whose widget covers no area.
    unseen: BTreeSet<u32>,
}

/// What the changed objects of the current state name.
#[derive(Default)]
struct Named {
    /// The changed objects that one outside the document security store names, but for the arrays
    /// below.
    elsewhere: BTreeSet<u32>,
    /// The changed objects that one of the store's names.
    in_the_store: BTreeSet<u32>,
    /// The changed object that the catalog names as the document's metadata.
    properties: BTreeSet<u32>,
    /// The page, form or catalog that names each added object as the array of its annotations or
    /// of its fields; `None` where two do.
    arrays: BTreeMap<u32, Option<u32>>,
}

/// The facts about the two states that every changed object is judged against.
struct Evidence<'a> {
    /// The revision that was signed.
    signed: &'a Document,
    /// The document as the file now states it.
    current: &'a Document,
    /// The cross-reference sections of the updates since.
    tables: &'a BTreeSet<usize>,
    /// Where the sections the current table was read from stand, a hybrid file's `/XRefStm`
    /// (§7.5.8.4) among them.
    sections: BTreeSet<usize>,
    /// How the signed revision reaches each changed object.
    reached: Reached,
    /// Every changed object, and how.
    buckets: BTreeMap<u32, Bucket>,
    /// The signatures of both states.
    signatures: Signatures<'a>,
    /// The objects of the current state that were found by their own headers and not by their
    /// entries. Every changed object has been read by now ([`reading::are_read_within_the_files`]).
    misfiled: BTreeSet<u32>,
    /// What the updates wrote of those.
    written: &'a Written<'a>,
    /// What the current document security store holds.
    material: BTreeSet<u32>,
    /// What the changed objects name.
    named: Named,
    /// The object streams the current table reads objects from.
    carriers: BTreeSet<u32>,
    /// The changed objects the document leads to ([`reach::still_reached`]). One written over an
    /// object of the signed revision may be missing here, and is judged by what it was, but for what
    /// left with its store ([`Self::has_left_with_its_store`]).
    of_the_document: BTreeSet<u32>,
    /// The document timestamps the updates added.
    timestamps: Timestamps,
    /// What the updates wrote only to date the document.
    dates: Dates,
    /// The templates the signed revision kept.
    ///
    /// Read out of the **signed** revision, which is the whole of what makes the answer mean
    /// anything: a template the update itself added is not one the signer put out of the page
    /// tree's reach, so instantiating "it" would be a page composed after signing.
    templates: Vec<Template>,
    /// The annotations the signed revision's pages list, read where they are asked for; `None`
    /// where they are more than this comparison reads ([`Self::stood_on_a_page`]).
    on_a_page: OnceCell<Option<BTreeSet<u32>>>,
    /// What is left to read of the arrays and contents the changed objects share.
    allowance: Allowance,
    /// The fields of the signed revision, and those of the current one.
    fields_before: filling::Fields<'a>,
    fields_after: filling::Fields<'a>,
    /// The data a save of a blank XFA form gave it, where that is what an update did
    /// ([`Self::given_data`]).
    data: OnceCell<Option<data::GivenData>>,
}

impl<'a> Evidence<'a> {
    /// Gathers them; `None` where a walk ended before it had an answer ([`reach::ways`],
    /// [`reach::still_reached`]).
    fn of(
        signed: &'a Document,
        current: &'a Document,
        touched: &[(u32, Bucket)],
        tables: &'a BTreeSet<usize>,
        written: &'a Written<'a>,
    ) -> Option<Self> {
        // An added object is one the signed revision can only have been left waiting for, at the
        // generation it was then defined at.
        let watched: BTreeMap<u32, Option<u16>> = touched
            .iter()
            .map(|&(number, bucket)| {
                let since = bucket == Bucket::Added;
                (number, since.then(|| current.defined_id(number).generation))
            })
            .collect();
        let reached = if watched.is_empty() {
            Reached::default()
        } else {
            reach::ways(signed, &watched)?
        };
        let mut evidence = Self {
            signed,
            current,
            tables,
            sections: current.xref().section_offsets().iter().copied().collect(),
            reached,
            buckets: touched.iter().copied().collect(),
            signatures: Signatures::of(signed, current, touched),
            misfiled: current.misfiled_objects().into_iter().collect(),
            written,
            material: validation_material(current),
            named: Named::default(),
            carriers: carriers(current),
            of_the_document: BTreeSet::new(),
            timestamps: Timestamps::default(),
            dates: Dates::default(),
            templates: templates(signed, current),
            on_a_page: OnceCell::new(),
            allowance: Allowance::default(),
            fields_before: filling::Fields::of(signed),
            fields_after: filling::Fields::of(current),
            data: OnceCell::new(),
        };
        if !touched.is_empty() {
            evidence.of_the_document = reach::still_reached(
                current,
                &evidence.reached,
                |number| evidence.buckets.contains_key(&number),
                evidence
                    .buckets
                    .iter()
                    .filter(|&(&number, &bucket)| {
                        bucket == Bucket::Redefined || evidence.carries_the_update(number)
                    })
                    .map(|(&number, _)| number),
            )?;
        }
        evidence.named = evidence.named();
        evidence.timestamps = evidence.timestamps();
        evidence.dates = Dates::of(&evidence);
        Some(evidence)
    }

    /// Whether object `number` is the catalog of the signed revision and nothing else.
    fn is_the_catalog(&self, number: u32) -> bool {
        let root = self.signed.trailer().get("Root");
        root.and_then(Object::as_reference)
            .is_some_and(|root| root.number == number)
            && self.ways(number).is_some_and(Ways::is_no_resource)
    }

    /// Whether object `number` is the signed revision's interactive form dictionary and nothing
    /// else.
    fn is_the_form(&self, number: u32) -> bool {
        self.signed
            .catalog()
            .ok()
            .and_then(|catalog| catalog.get("AcroForm")?.as_reference())
            .is_some_and(|form| form.number == number)
            && self
                .ways(number)
                .is_some_and(|ways| ways.is_no_resource() && !ways.drawn)
    }

    /// Whether object `number` is a page of the signed revision, or a node its pages hang under,
    /// and nothing else.
    fn is_a_page(&self, number: u32) -> bool {
        self.ways(number)
            .is_some_and(|ways| ways.in_the_tree && ways.is_no_resource())
    }

    /// Whether a page of the signed revision lists object `number` among its annotations, and where
    /// the pages are more than this comparison reads, whether it may.
    fn stood_on_a_page(&self, number: u32) -> bool {
        if self.buckets.get(&number) == Some(&Bucket::Added) {
            return false;
        }
        let listed = self
            .on_a_page
            .get_or_init(|| self.listed_on_pages(self.signed));
        listed
            .as_ref()
            .is_none_or(|listed| listed.contains(&number))
    }

    /// The objects that the pages of `document`, one of the two states, list among their annotations;
    /// `None` where the pages are more than this comparison reads.
    fn listed_on_pages(&self, document: &Document) -> Option<BTreeSet<u32>> {
        let mut listed = BTreeSet::new();
        for page in view::pages(document, &self.allowance)? {
            let page = document.get(document.defined_id(page));
            let annotations = annotations_of(document, page.as_dict()?);
            if !self.allowance.members(annotations.len()) {
                return None;
            }
            let named = annotations.iter().filter_map(Object::as_reference);
            listed.extend(named.map(|id| id.number));
        }
        Some(listed)
    }

    /// Whether changed object `number` is the array of a page's annotations and nothing else.
    fn lists_annotations(&self, number: u32) -> bool {
        match self.ways(number) {
            Some(ways) => ways.annots && !ways.fields,
            None => self
                .holder_of_a_new_array(number)
                .is_some_and(|holder| self.is_a_page(holder)),
        }
    }

    /// Whether changed object `number` is the array of the form's fields and nothing else.
    fn lists_fields(&self, number: u32) -> bool {
        match self.ways(number) {
            Some(ways) => ways.fields && !ways.annots,
            None => self
                .holder_of_a_new_array(number)
                .is_some_and(|holder| !self.is_a_page(holder)),
        }
    }

    /// Whether changed object `number` is a stream an update is written in, whatever else it is: a
    /// section of the current table, or an object stream the table reads objects from.
    fn carries_the_update(&self, number: u32) -> bool {
        self.carriers.contains(&number)
            || placement(self.current.xref(), number)
                .is_some_and(|(offset, _)| self.sections.contains(&offset))
    }

    /// What the changed objects of the current state name ([`Named`]), an object the document no
    /// longer leads to left out: what it names, nothing uses.
    ///
    /// The catalog's own `/DSS` is left out, since what the store holds is asked of it apart; and so
    /// is an object stream's `/Extends`, which is one object stream's place beside another
    /// (§7.5.7, Table 16).
    fn named(&self) -> Named {
        let mut named = Named::default();
        for (&number, &bucket) in &self.buckets {
            let is_outside = (bucket == Bucket::Added
                && !self.of_the_document.contains(&number)
                && !self.carries_the_update(number))
                || self.has_left_with_its_store(number);
            if bucket == Bucket::Removed || is_outside {
                continue;
            }
            let object = self.after(number);
            let mut found = Vec::new();
            let mut arrays = Vec::new();
            match &object {
                Object::Dictionary(dict) => {
                    let is_the_catalog = self.is_the_catalog(number);
                    let lists = |key: &[u8]| match key {
                        b"Annots" => self.is_a_page(number),
                        b"Fields" => self.is_the_form(number),
                        _ => false,
                    };
                    for (key, value) in dict.iter() {
                        let key = key.as_bytes();
                        match value {
                            _ if is_the_catalog && key == b"DSS" => {}
                            Object::Reference(id) if is_the_catalog && key == b"Metadata" => {
                                named.properties.insert(id.number);
                            }
                            Object::Reference(id) if lists(key) => arrays.push(id.number),
                            Object::Dictionary(form) if is_the_catalog && key == b"AcroForm" => {
                                for (key, value) in form.iter() {
                                    match value {
                                        Object::Reference(id) if key.as_bytes() == b"Fields" => {
                                            arrays.push(id.number);
                                        }
                                        _ => all_named(value, &mut found),
                                    }
                                }
                            }
                            _ => all_named(value, &mut found),
                        }
                    }
                }
                Object::Stream(stream) if self.carries_the_update(number) => {
                    // §7.5.8.2 has a cross-reference stream's dictionary hold the trailer's entries,
                    // and what the trailer names is placed as the trailer's.
                    let is_a_trailer = name(&stream.dict, "Type").as_deref() == Some("XRef");
                    for (key, value) in stream.dict.iter() {
                        let is_apart = match key.as_bytes() {
                            b"Extends" => true,
                            b"Info" => is_a_trailer,
                            _ => false,
                        };
                        if !is_apart {
                            all_named(value, &mut found);
                        }
                    }
                }
                other => all_named(other, &mut found),
            }
            steps::step();
            let into = if self.material.contains(&number) {
                &mut named.in_the_store
            } else {
                &mut named.elsewhere
            };
            into.extend(
                found
                    .into_iter()
                    .filter(|named| self.buckets.contains_key(named)),
            );
            for array in arrays {
                named
                    .arrays
                    .entry(array)
                    .and_modify(|holder| *holder = None)
                    .or_insert(Some(number));
            }
        }
        named
    }

    /// Whether nothing of either state names changed object `number`, so that what it says is said
    /// to the reader of the file alone.
    fn is_named_by_nothing(&self, number: u32) -> bool {
        self.ways(number).is_none()
            && !self.named.elsewhere.contains(&number)
            && !self.named.in_the_store.contains(&number)
            && !self.named.properties.contains(&number)
            && !self.named.arrays.contains_key(&number)
    }

    /// Whether changed object `number` is one the document security store holds and nothing else
    /// of either state names.
    fn is_the_stores(&self, number: u32) -> bool {
        self.material.contains(&number)
            && self.ways(number).is_none_or(Ways::only_the_store)
            && !self.named.elsewhere.contains(&number)
            && !self.named.properties.contains(&number)
            && !self.named.arrays.contains_key(&number)
    }

    /// Whether changed object `number` is one the signed revision had in its document security store
    /// and nowhere else, and that the document leads to no more ([`reach::still_reached`]).
    fn has_left_with_its_store(&self, number: u32) -> bool {
        self.ways(number).is_some_and(Ways::was_the_stores)
            && !self.of_the_document.contains(&number)
    }

    /// The ways the signed revision reaches changed object `number`, where it does.
    fn ways(&self, number: u32) -> Option<&Ways> {
        self.reached.ways.get(&number)
    }

    /// Whether the signed revision's pages, or the tree they hang in, reach object `number`.
    fn is_drawn(&self, number: u32) -> bool {
        self.ways(number).is_some_and(|ways| ways.drawn)
    }

    /// Whether object `number` is one the update added under a number the signed revision already
    /// named for something other than an annotation, a field, a field's value or the store.
    ///
    /// ISO 32000-2 §7.3.10: "An indirect reference to an undefined object shall not be considered
    /// an error by a PDF processor; it shall be treated as a reference to the null object." So the
    /// signed revision said null there, an update that defines the object changes what was signed,
    /// and the signed revision's use of the number says what was changed.
    fn was_awaited(&self, number: u32) -> bool {
        self.buckets.get(&number) == Some(&Bucket::Added)
            && self.ways(number).is_some_and(Ways::for_another_use)
    }

    /// Whether object `number`, whatever entries it carries, is something besides an annotation or
    /// a field in the signed revision: the catalog's layers, say, of which a page's `/Annots` is a
    /// second name, or which carry a field's `/FT`.
    ///
    /// Table 257 permits "filling in forms" and "annotation creation, deletion, and modification",
    /// which is what a change is only where a field or an annotation is all the object was (ADRs
    /// 9893 and 9949).
    fn serves_another_use(&self, number: u32) -> bool {
        self.ways(number)
            .is_some_and(|ways| !ways.only_an_annotation_or_a_field())
    }

    /// Whether the signed revision left object `number` free to be a field's value: nothing but a
    /// `/V` names it there.
    fn may_be_a_value(&self, number: u32) -> bool {
        self.ways(number).is_none_or(Ways::only_a_value)
    }

    /// Whether the update defines object `number` at another generation than the signed revision
    /// did.
    ///
    /// ISO 32000-2 §7.3.10 identifies an object by both numbers, so every reference the signer saw
    /// then names an object nothing defines and reads as null, however the update's own copy
    /// repeats what stood there (ADR 9950).
    fn is_out_of_reach(&self, number: u32) -> bool {
        self.signed.generation_of(number) != self.current.generation_of(number)
    }

    /// Whether the updates wrote object `number` so that this reader could not read it, `now` being
    /// what it answers instead: null, or an older writing whose header it found.
    ///
    /// Neither is what the update says. A program that repairs what this one gives up on shows it, so
    /// an object that reads so is not taken for one that was taken away, nor for the signed one written
    /// again (ADR 10499). An entry some bytes off its own object leads to that object all the same.
    ///
    /// An object of an object stream is written where its stream is (§7.5.7), so an older stream read
    /// in place of a damaged one answers for its members no better than an older object for itself.
    fn is_written_unreadably(&self, number: u32, now: &Object) -> bool {
        let is_of_a_misfiled_stream = matches!(
            self.current.xref().location(number),
            Some(Location::InStream { stream, .. }) if self.misfiled.contains(&stream)
        );
        (now.is_null()
            || is_of_a_misfiled_stream
            || self.misfiled.contains(&number)
            || !self.written.is_at_its_entry(number))
            && self.written.is_an_older_writing(number)
    }

    /// Whether object `number` is one the updates added under a number the signed revision named
    /// nowhere.
    fn is_new_to_the_document(&self, number: u32) -> bool {
        self.buckets.get(&number) == Some(&Bucket::Added) && self.ways(number).is_none()
    }

    /// Whether the entry `value` holds `part`, by its number or in its own words (§7.3.10), or null,
    /// which is no entry (§7.3.7).
    fn states(&self, part: Part, value: &Object) -> bool {
        match self.current.resolve(value) {
            Object::Null => true,
            object => part.is(&object),
        }
    }

    /// Object `number` as the signed revision states it.
    fn before(&self, number: u32) -> Object {
        self.signed.get(self.signed.defined_id(number))
    }

    /// Object `number` as the current file states it.
    fn after(&self, number: u32) -> Object {
        self.current.get(self.current.defined_id(number))
    }
}

/// What every changed object is, tallied by [`Kind`] and by its update's [`Disposition`], and
/// what it did, tallied by [`Exercise`].
///
/// **Both vocabularies are decided here and in one walk**, because they are read off the same
/// evidence — which bucket the object landed in and which of its entries moved — and computing
/// either from the other would make one of the two rankings a restatement of a question the
/// standard asks separately (Table 257's levels, Table 258's rights).
///
/// **An object the signed revision held is what it was there** ([`Evidence::ways`]). The update's
/// own copy says what the object became, and an update may say anything; its word alone decides
/// only for an object it added and the signed revision never named, or named where only such an
/// object stands (ADRs 9701 and 9830, [`Evidence::was_awaited`]).
///
/// Two passes, because an appearance stream is identified by its *owner* and the owner's object
/// number may be higher than its own: the first decides every object on its own evidence, the
/// second raises the ones an owner claimed and nothing else reaches. Both read objects through
/// [`Document::get`], which caches, so the second pass re-parses nothing.
///
/// `None` where [`Evidence::of`] has none to rank from.
fn classify(
    signed: &Document,
    current: &Document,
    touched: &[(u32, Bucket)],
    changes: &Changes,
    tables: &BTreeSet<usize>,
    written: &Written<'_>,
) -> Option<Classified> {
    let evidence = Evidence::of(signed, current, touched, tables, written)?;
    let mut claims = differences(current, touched, changes);
    let mut of_a_field = Claimed::default();
    let mut of_an_annotation = Claimed::default();
    let mut of_a_template = Claimed::default();
    let mut of_a_timestamp = Claimed::default();

    for &(number, bucket) in touched {
        let claim = evidence.classify_one(number, bucket);
        let exercise = claim.exercise;
        let held = if bucket == Bucket::Removed {
            signed
        } else {
            current
        };
        if let Some(dict) = dictionary_of(&held.get(held.defined_id(number))) {
            // What claimed an appearance stream was itself seen to do is what the stream is part
            // of: filling a field in writes an appearance beside it (Table 166), so the stream
            // needs the same right rather than one of its own.
            match claim.kind {
                Kind::FieldFilledIn | Kind::FieldDrawnAgain | Kind::Signing => {
                    of_a_field.show(number, exercise, bucket, &dict);
                }
                Kind::Annotation => {
                    of_an_annotation.show(number, exercise, bucket, &dict);
                    of_an_annotation.show_icons(exercise, &dict);
                }
                // The page's content is the template's, and §12.7.7 does not say whether an
                // implementation shares the stream object or copies it. Where it copied, the copy
                // is an object the signed revision never held and carries no `/Type` of its own —
                // so it is claimed here by the page it draws, on the evidence that its bytes were
                // already what [`instantiated`] matched.
                Kind::TemplateInstantiated => {
                    of_a_template.claim(number, exercise, content_streams(held, &dict));
                }
                Kind::ValidationMaterial if evidence.timestamps.unseen.contains(&number) => {
                    of_a_timestamp.show(number, exercise, bucket, &dict);
                }
                _ => {}
            }
        }
        claims.place_object(number, claim);
    }
    // A field whose value alone was written again is drawn from it as one that was written is.
    for field in part::place_what_stood(&evidence, &mut claims) {
        let Object::Dictionary(dict) = evidence.after(field) else {
            continue;
        };
        for (widget, dict) in evidence.fields_after.widgets(field, &dict) {
            let filled = Exercise::Did(Operation::FormFilledIn);
            of_a_field.show(widget, filled, Bucket::Redefined, &dict);
        }
    }

    one_annotation_for_each_signature(&evidence, &mut claims);
    raise_what_was_claimed(
        &evidence,
        [of_a_field, of_an_annotation, of_a_template, of_a_timestamp],
        &mut claims,
    );
    part::place_the_parts(&evidence, &mut claims);
    data::place(&evidence, &mut claims);
    extend_instantiations(&evidence, &mut claims);
    let Containers {
        set_apart,
        declares,
    } = extend_containers(&evidence, &mut claims);
    claims.take_back(&evidence);

    place_the_trailer(&evidence, changes, &mut claims);

    let dispositions = dispositions(current, &claims, &set_apart, tables);
    let disposed = |subject: Subject| match subject {
        Subject::Object(number) => update_of(current, number, tables)
            .and_then(|update| dispositions.get(&update).copied())
            .unwrap_or(Disposition::Ordinary),
        // A trailer says which objects the document starts from, and adds no store and no timestamp.
        Subject::Trailer(_) => Disposition::Ordinary,
    };
    let of_kinds = |wanted: fn(Kind) -> bool| {
        claims
            .objects()
            .filter(|(_, claim)| wanted(claim.kind))
            .map(|(number, _)| number)
            .collect()
    };
    Some(Classified {
        tally: tally_by(
            claims
                .iter()
                .map(|(subject, claim)| (subject, (claim.kind, disposed(subject)))),
        ),
        exercises: tally_by(
            claims
                .iter()
                .map(|(subject, claim)| (subject, claim.exercise)),
        ),
        changed: of_kinds(changes_the_document),
        kinds: kinds_of(&claims),
        material: of_kinds(|kind| {
            matches!(kind, Kind::ValidationMaterial | Kind::ExtensionDeclared)
        }),
        declares,
        beside: Beside {
            acts: brings_an_action(&evidence, &claims),
            shows_another_state: filling::shows_another_state(&evidence, &claims),
        },
        written_in_a_page: evidence.reached.written_in_a_page,
        is_doubtful: evidence.reached.is_doubtful,
        of_the_form: evidence.reached.of_the_form,
    })
}

/// Whether an object of `kind` is a change to the document rather than to the file alone.
fn changes_the_document(kind: Kind) -> bool {
    !matches!(kind, Kind::OutsideTheDocument | Kind::RestatedUnchanged)
}

/// [`Comparison::changed_objects`].
fn kinds_of(claims: &Claims) -> BTreeMap<u32, Kind> {
    claims
        .objects()
        .filter(|(_, claim)| changes_the_document(claim.kind))
        .map(|(number, claim)| (number, claim.kind))
        .collect()
}

/// [`Comparison::brings_an_action`].
fn brings_an_action(evidence: &Evidence<'_>, claims: &Claims) -> bool {
    claims.of_kind(Kind::Annotation).into_iter().any(|number| {
        // An action the signed revision's annotation names, or what it runs, written again.
        if evidence.ways(number).is_some_and(|ways| ways.acts) {
            return !evidence.after(number).is_null();
        }
        let Object::Dictionary(now) = evidence.after(number) else {
            return false;
        };
        let was = match evidence.before(number) {
            Object::Dictionary(was)
                if evidence.buckets.get(&number) == Some(&Bucket::Redefined) =>
            {
                was
            }
            _ => Dictionary::default(),
        };
        // A movie annotation's `/A` may be a flag (Table 189).
        is_annotation(&now)
            && ["A", "AA"].iter().any(|key| {
                matches!(evidence.current.get_key(&now, key), Object::Dictionary(_))
                    && !same_value(was.get(key), now.get(key))
            })
    })
}

/// The object the trailer of `document` names as the catalog; `None` where the catalog is written in
/// the trailer itself, which Table 15 does not allow and a reader may follow all the same.
fn catalog_object(document: &Document) -> Option<u32> {
    let root = document.trailer().get("Root")?.as_reference()?;
    Some(root.number)
}

/// Every difference the comparison has to place: the changed objects and the changed entries of the
/// trailer. A catalog that is another object is a difference of that object, which is what a reader
/// now opens, whether or not an update wrote it.
fn differences(current: &Document, touched: &[(u32, Bucket)], changes: &Changes) -> Claims {
    let catalog = changes
        .catalog_moved
        .then(|| catalog_object(current).map_or(Subject::Trailer("Root"), Subject::Object));
    Claims::on(
        touched
            .iter()
            .map(|&(number, _)| Subject::Object(number))
            .chain(changes.trailer_moved.iter().copied().map(Subject::Trailer))
            .chain(catalog),
    )
}

/// Places the entries of the trailer that moved, where they are something this comparison names.
fn place_the_trailer(evidence: &Evidence<'_>, changes: &Changes, claims: &mut Claims) {
    if changes.catalog_moved
        && let Some(root) = catalog_object(evidence.current)
    {
        // An update may both add the new catalog and point at it, in which case this replaces
        // the object's own classification rather than standing beside it — and replacing it is
        // the conservative direction, because no level ranks a replaced catalog as permitted. Table
        // 258 names no right for replacing the whole document's catalog either.
        claims.place_object(
            root,
            Claim::refused(Kind::CatalogReplaced, Exercise::Unrecognised),
        );
    }
    // The object `/Info` now names says a date and nothing else, so the entry says no more.
    if evidence.dates.information {
        claims.place(
            Subject::Trailer("Info"),
            Claim::judged(Kind::ModificationDate, Exercise::Unrecognised),
        );
    }
}

/// Raises each unclassified object that a filled field, an annotation, an instantiated page or a
/// timestamp's unseen widget claimed as part of itself, `claimed` being the four in that order, and
/// that nothing else of the signed revision reaches.
fn raise_what_was_claimed(evidence: &Evidence<'_>, claimed: [Claimed; 4], claims: &mut Claims) {
    let [
        mut of_a_field,
        mut of_an_annotation,
        of_a_template,
        mut of_a_timestamp,
    ] = claimed;
    // **What an appearance draws with is part of the appearance.** A signature's or a filled
    // field's appearance stream names its fonts and form XObjects through `/Resources` (§8.10.1,
    // §12.5.5), and an update that wrote the stream wrote those beside it. Only objects the update
    // *added* are taken this way: a redefined object reached from an appearance is a change to
    // something the signed revision already held, and stays its own question (ADR 3938).
    let added: BTreeSet<u32> = evidence
        .buckets
        .iter()
        .filter(|(_, bucket)| **bucket == Bucket::Added)
        .map(|(number, _)| *number)
        .collect();
    for claimed in [&mut of_a_field, &mut of_an_annotation, &mut of_a_timestamp] {
        claimed.read_what_is_shown(evidence.signed, evidence.current);
        claimed.with_what_they_draw(evidence.current, &added);
    }

    // An annotation's appearance may be one a filled field's was too, and level 3 permits both.
    let mut either = of_an_annotation.by.clone();
    either.extend(&of_a_field.by);
    let shown_by_others = |owners: &BTreeSet<u32>| evidence.reached.shown_by_others(owners);
    let parts = [
        (
            &of_a_field,
            shown_by_others(&of_a_field.by),
            Kind::FieldAppearance,
            Stands::Shown,
        ),
        (
            &of_an_annotation,
            shown_by_others(&either),
            Kind::AnnotationAppearance,
            Stands::Shown,
        ),
        (
            &of_a_template,
            shown_by_others(&BTreeSet::new()),
            Kind::TemplateInstantiated,
            Stands::AsContent,
        ),
        // Last, so that what anything else shows too is that.
        (
            &of_a_timestamp,
            shown_by_others(&of_a_timestamp.by),
            Kind::ValidationMaterial,
            Stands::Shown,
        ),
    ];
    for number in claims.of_kind(Kind::Unclassified) {
        // An object something else of the signed revision reaches changed there as well, whatever
        // owns it now.
        let owned = parts.iter().find(|(claimed, others, ..)| {
            claimed.objects.contains_key(&number)
                && !others.contains(&number)
                && evidence.ways(number).is_none_or(Ways::only_appearances)
        });
        if let Some((claimed, _, kind, stands)) = owned
            && let Some(held) = claims.object(number)
        {
            let exercise = claimed.objects.get(&number).copied().flatten();
            claims.place_object(
                number,
                Claim::standing(*kind, exercise.unwrap_or(held.exercise), *stands),
            );
        }
    }
}

/// Takes back every signature field, and widget of one, that is not the only annotation of its
/// signature, or whose `/Kids` hold anything but such widgets.
///
/// ISO 32000-2 §12.7.5.5:
///
/// > The location of a signature within a document can have a bearing on its legal meaning. For this
/// > reason, signature fields shall never refer to more than one annotation.
///
/// So two seals of one signature are no signature applied: one of them stands where the signer put
/// none, and a file cannot say which. A widget that shows nowhere is no location, and is let stand beside
/// a seal ([`is_seen`]). Those that pages list are the places the signature is seen at, and where there
/// are two they are named with it ([`Kind::SignatureAtTwoPlaces`]); a dictionary that no page lists is
/// taken back without that name. Two fields of one value are asked as one, and so are two values that are one signature.
fn one_annotation_for_each_signature(evidence: &Evidence<'_>, claims: &mut Claims) {
    let mut taken_back = BTreeSet::new();
    let mut seals: BTreeMap<Identity, Vec<u32>> = BTreeMap::new();
    // An array of its own may be the kids of any number of fields.
    let mut arrays: BTreeMap<ObjectId, bool> = BTreeMap::new();
    let are_its_own = |kids: &Object| {
        evidence
            .current
            .resolve(kids)
            .as_array()
            .is_none_or(|kids| {
                kids.iter().all(|kid| {
                    steps::step();
                    kid.as_reference()
                        .and_then(|kid| claims.object(kid.number))
                        .is_some_and(|kid| {
                            kid.kind == Kind::Signing && kid.stands == Stands::InAList
                        })
                })
            })
    };
    for (number, claim) in claims.objects() {
        if claim.kind != Kind::Signing || claim.stands != Stands::InAList {
            continue;
        }
        let Object::Dictionary(dict) = evidence.after(number) else {
            continue;
        };
        // The kids of a field both states hold are the signed revision's: filling it in moved others
        // of its entries.
        if evidence.buckets.get(&number) == Some(&Bucket::Added)
            && let Some(kids) = dict.get("Kids")
        {
            let holds = match kids.as_reference() {
                Some(array) => *arrays.entry(array).or_insert_with(|| are_its_own(kids)),
                None => are_its_own(kids),
            };
            if !holds {
                taken_back.insert(number);
            }
        }
        if is_seen(evidence.current, &dict)
            && let Some(signature) = evidence.signatures.identity(&dict)
        {
            seals.entry(signature).or_default().push(number);
        }
    }
    let on_a_page = OnceCell::new();
    let stands_on_one = |number: u32| {
        on_a_page
            .get_or_init(|| evidence.listed_on_pages(evidence.current))
            .as_ref()
            .is_some_and(|listed| listed.contains(&number))
    };
    let mut at_two_places = BTreeSet::new();
    for of_it in seals.into_values().filter(|of_it| of_it.len() > 1) {
        let on_pages: BTreeSet<u32> = of_it
            .iter()
            .copied()
            .filter(|&number| stands_on_one(number))
            .collect();
        taken_back.extend(of_it);
        if on_pages.len() > 1 {
            // The dictionary of the signature is no signature applied either.
            at_two_places.extend(on_pages.iter().filter_map(|&number| {
                let after = evidence.after(number);
                let held = evidence
                    .signatures
                    .value_of(State::Current, after.as_dict()?)?;
                held.number
            }));
            at_two_places.extend(on_pages);
        }
    }
    for number in taken_back {
        claims.place_object(number, Claim::NOT_PLACED);
    }
    for number in at_two_places {
        claims.place_object(
            number,
            Claim::refused(Kind::SignatureAtTwoPlaces, Exercise::Unrecognised),
        );
    }
}

/// Whether the dictionary of a signature field or widget may show something anywhere, on the screen,
/// on paper or under the pointer (ADR 10436).
///
/// By its rectangle: §12.7.5.5 gives a field "not intended to be visible" one "that has zero height
/// and width". By its flags: Table 167's Hidden, bit 2, has it neither rendered nor printed, while
/// `NoView`, bit 6, keeps it from the screen alone. "The annotation may be printed (depending on the
/// setting of the Print flag)", and `ToggleNoView`, bit 9, shows it "when the mouse pointer hovers over
/// the annotation". The clause's sentence that a processor treats a signature with `NoView` as not
/// visible is about one signature, and the page printed has the seal on it all the same.
///
/// Anything an annotation shows by makes it one here, whether or not the dictionary states what
/// Table 166 requires: readers draw an appearance that states no `/Subtype`, and place one with no
/// `/Rect` by its own box.
fn is_seen(document: &Document, dict: &Dictionary) -> bool {
    const HIDDEN: i64 = 1 << 1;
    const PRINT: i64 = 1 << 2;
    const NO_VIEW: i64 = 1 << 5;
    const TOGGLE_NO_VIEW: i64 = 1 << 8;
    let is_a_widget = name(dict, "Type").as_deref() == Some("Annot")
        || ["Subtype", "Rect", "AP", "MK"]
            .iter()
            .any(|key| dict.get(key).is_some());
    let flags = document.get_key(dict, "F").as_integer().unwrap_or(0);
    let shows_nowhere = flags & HIDDEN != 0
        || flags & NO_VIEW != 0 && flags & (PRINT | TOGGLE_NO_VIEW) == 0
        || covers_nothing(document, dict);
    is_a_widget && !shows_nowhere
}

/// The objects one kind of change claims as part of itself.
#[derive(Default)]
struct Claimed {
    /// The changed objects that claimed them.
    by: BTreeSet<u32>,
    /// What they claimed, with what the claiming object was seen to do; `None` for an object
    /// only an appearance draws with.
    objects: BTreeMap<u32, Option<Exercise>>,
    /// The dictionaries whose appearances are still to be claimed: what the owner was seen to do,
    /// whether it is read from the signed revision, and its `/AP`.
    shows: Vec<(Exercise, bool, Object)>,
    /// The icons claimed likewise, each a reference to one stream.
    icons: Vec<(Exercise, ObjectId)>,
}

impl Claimed {
    /// Records that `owner`, seen to do `exercise`, claims `objects`.
    fn claim(&mut self, owner: u32, exercise: Exercise, objects: Vec<u32>) {
        self.by.insert(owner);
        self.objects
            .extend(objects.into_iter().map(|object| (object, Some(exercise))));
    }

    /// Records that `owner`, the object with the dictionary `dict`, seen to do `exercise`, claims
    /// what it shows ([`appearances`]).
    fn show(&mut self, owner: u32, exercise: Exercise, bucket: Bucket, dict: &Dictionary) {
        self.by.insert(owner);
        if let Some(shown) = dict.get("AP") {
            self.shows
                .push((exercise, bucket == Bucket::Removed, shown.clone()));
        }
    }

    /// Records that a widget claims the icons its characteristics name, each of which Table 192 makes
    /// a form `XObject` named by reference: the appearance is made of them, and the entry names them
    /// beside it.
    fn show_icons(&mut self, exercise: Exercise, dict: &Dictionary) {
        let Some(Object::Dictionary(look)) = dict.get("MK") else {
            return;
        };
        for icon in ["I", "RI", "IX"] {
            if let Some(&Object::Reference(shown)) = look.get(icon) {
                self.icons.push((exercise, shown));
            }
        }
    }

    /// Claims the appearances recorded, reading once each dictionary that several owners name.
    ///
    /// An appearance several owners show takes what the last of them did, so the last is read
    /// first and the others add only what it did not name. What an entry names is claimed where it is
    /// now what the entry shows, and nothing else is one's appearance by being named there
    /// ([`is_an_appearance`], ADR 10440).
    fn read_what_is_shown(&mut self, signed: &Document, current: &Document) {
        let mut read = [BTreeMap::new(), BTreeMap::new()];
        let [read_signed, read_current] = &mut read;
        for (exercise, removed, shown) in std::mem::take(&mut self.shows).into_iter().rev() {
            let named = if removed {
                appearances(signed, shown, read_signed)
            } else {
                appearances(current, shown, read_current)
            };
            for number in named {
                // What a deleted annotation showed may be freed, or be another's appearance now.
                let is_one = !removed || {
                    let now = current.get(current.defined_id(number));
                    is_an_appearance(&now, 0) || is_a_form(&now)
                };
                if is_one {
                    self.objects.entry(number).or_insert(Some(exercise));
                }
            }
        }
        for (exercise, icon) in std::mem::take(&mut self.icons).into_iter().rev() {
            let now = current.get(current.defined_id(icon.number));
            if matches!(now, Object::Null) || is_a_form(&now) {
                self.objects.entry(icon.number).or_insert(Some(exercise));
            }
        }
    }

    /// Adds the objects of `added` that what is claimed draws with ([`drawn_with`]).
    fn with_what_they_draw(&mut self, current: &Document, added: &BTreeSet<u32>) {
        let roots: BTreeSet<u32> = self.objects.keys().copied().collect();
        for number in drawn_with(current, &roots, added) {
            self.objects.entry(number).or_insert(None);
        }
    }
}

/// Folds a per-object classification into a tally: exact counts, naming bounded by [`MAX_NAMED`].
///
/// One function for both vocabularies, because the two differ in what they classify into and not
/// in how a population of object numbers is counted.
fn tally_by<K: Copy + Ord>(classified: impl Iterator<Item = (Subject, K)>) -> BTreeMap<K, Objects> {
    let mut tally: BTreeMap<K, Objects> = BTreeMap::new();
    for (subject, key) in classified {
        let objects = tally.entry(key).or_default();
        match subject {
            Subject::Object(number) => objects.push(number),
            Subject::Trailer(entry) => objects.push_entry(entry),
        }
    }
    tally
}

/// The page tree nodes that received a page §12.7.7 instantiated, raised to the same operation.
///
/// A third pass over the classification, because a page tree node is decided by what its *kids*
/// turned out to be and a kid's object number may be either side of the node's. §12.7.7's
/// operation puts a page into the tree, so the node that received it changed as part of the same
/// instantiation — in both vocabularies, since Table 258 gives the operation `/Form`
/// `SpawnTemplate` and Table 257 permits it at levels 2 and 3.
fn extend_instantiations(evidence: &Evidence<'_>, claims: &mut Claims) {
    let instantiated = claims.of_kind(Kind::TemplateInstantiated);
    for number in claims.of_kind(Kind::Unclassified) {
        if extended_by_instantiation(evidence, number, &instantiated) {
            claims.place_object(
                number,
                Claim::judged(
                    Kind::TemplateInstantiated,
                    Exercise::Did(Operation::PageTemplateSpawned),
                ),
            );
        }
    }
}

/// Table 257's carve-out, asked of each update rather than of each object.
///
/// §12.8.2.2.2's Table 257, in the `/P` row and above its three values:
///
/// > Changes to a PDF that are incremental updates which include only the data necessary to add
/// > DSS's 12.8.4.3, "Document Security Store (DSS)" and/or document timestamps 12.8.5,
/// > "Document timestamp (DTS) dictionary" to the document shall not be considered as changes to
/// > the document as defined in the choices below.
///
/// "\[O]nly" is the whole of the test, so an update carrying anything besides validation material
/// and what it is written in fails it — and failing it is not the same as being forbidden, which
/// is why such an update becomes [`Disposition::Mixed`] rather than a verdict.
///
/// What it is written in is its cross-reference stream, its object streams, an object it wrote
/// again as it stood, which is no data added, and one the document does not lead to: the store of an
/// update is that once a later update has written another. `set_apart` are the arrays that hold what an earlier
/// update added beside what this one did ([`extend_containers`]).
fn dispositions(
    current: &Document,
    claims: &Claims,
    set_apart: &BTreeSet<u32>,
    tables: &BTreeSet<usize>,
) -> BTreeMap<usize, Disposition> {
    let mut seen: BTreeMap<usize, (bool, bool)> = BTreeMap::new();
    for (number, claim) in claims.objects() {
        let Some(update) = update_of(current, number, tables) else {
            continue;
        };
        let entry = seen.entry(update).or_insert((false, false));
        match claim.kind {
            Kind::ValidationMaterial | Kind::ExtensionDeclared => entry.0 = true,
            Kind::CrossReferenceStream
            | Kind::ObjectStream
            | Kind::OutsideTheDocument
            | Kind::RestatedUnchanged => {}
            _ if set_apart.contains(&number) => {}
            _ => entry.1 = true,
        }
    }
    seen.into_iter()
        .map(|(update, (material, other))| {
            let disposition = match (material, other) {
                (false, _) => Disposition::Ordinary,
                (true, false) => Disposition::Disregarded,
                (true, true) => Disposition::Mixed,
            };
            (update, disposition)
        })
        .collect()
}

/// Which update after the signed revision defines an object, named by that update's own section.
///
/// §7.5.6 appends an update's objects before the cross-reference section that names them, so the
/// update an object belongs to is the first section standing at or after its bytes. An object
/// with no offset in the current file — one the update deleted — belongs to no update here, which
/// is what keeps a deletion outside Table 257's carve-out: a DSS update deletes nothing.
fn update_of(current: &Document, number: u32, tables: &BTreeSet<usize>) -> Option<usize> {
    let (offset, _) = placement(current.xref(), number)?;
    tables.range(offset..).next().copied()
}

impl Evidence<'_> {
    /// What one changed object is, and what it did, both on its own evidence.
    ///
    /// The two answers are returned together because they are read off the same facts and the
    /// reader of each is a different clause: [`Kind`] is what Table 257's levels rank and
    /// [`Exercise`] what Table 258's rights do. Where they disagree the disagreement is
    /// deliberate and is named at the line that makes it.
    fn classify_one(&self, number: u32, bucket: Bucket) -> Claim {
        if bucket == Bucket::Unplaceable {
            return Claim::refused(Kind::Unplaceable, Exercise::Unrecognised);
        }
        let object = if bucket == Bucket::Removed {
            self.before(number)
        } else {
            self.after(number)
        };
        let dict = dictionary_of(&object);
        let is_a_stream = matches!(object, Object::Stream(_));
        // What an update is written in, by what the current table does with it. Its own data may
        // be anything a page could draw, so it is only that where nothing names it (ADR 9961).
        if is_a_stream && bucket != Bucket::Removed && self.is_named_by_nothing(number) {
            if placement(self.current.xref(), number)
                .is_some_and(|(offset, _)| self.sections.contains(&offset))
            {
                return Claim::judged(Kind::CrossReferenceStream, Exercise::Nothing);
            }
            if self.carriers.contains(&number) && !self.is_written_unreadably(number, &object) {
                return Claim::judged(Kind::ObjectStream, Exercise::Nothing);
            }
        }
        // Where the tree yields no page, a reader looks for the objects that say they are one, in a
        // `/Type` that may be an object of its own.
        let held = if bucket == Bucket::Removed {
            self.signed
        } else {
            self.current
        };
        if (bucket == Bucket::Added && !self.of_the_document.contains(&number)
            || self.has_left_with_its_store(number))
            && !dict
                .as_ref()
                .is_some_and(|dict| says_it_is_a_page(held, dict))
        {
            return Claim::judged(Kind::OutsideTheDocument, Exercise::Nothing);
        }
        if bucket != Bucket::Removed && self.is_written_unreadably(number, &object) {
            return Claim::refused(Kind::Unplaceable, Exercise::Unrecognised);
        }
        if self.dates.objects.contains(&number) {
            // Table 258 names no right for it.
            return Claim::judged(Kind::ModificationDate, Exercise::Unrecognised);
        }
        // Asked before the object is asked to be a dictionary: an array of the store may be an
        // object of its own. One that reads as null is not data the store holds.
        if bucket != Bucket::Removed
            && !matches!(object, Object::Null)
            && (self.timestamps.fields.contains(&number)
                || self.timestamps.values.contains(&number)
                || self.is_the_stores(number))
        {
            // **The two tables part company here.** Table 257 carves a DSS or document-timestamp
            // update out of the question entirely; Table 258 states no such carve-out and names
            // no right that covers one, so the same object is disregarded there and refused here.
            let stands = if self.timestamps.fields.contains(&number) {
                Stands::InAList
            } else if self.timestamps.values.contains(&number) {
                Stands::AsAValue
            } else {
                Stands::Judged
            };
            return Claim::standing(Kind::ValidationMaterial, Exercise::Unrecognised, stands);
        }
        let Some(dict) = dict else {
            if bucket == Bucket::Redefined
                && !self.is_out_of_reach(number)
                && restated(&self.before(number), &object)
            {
                return Claim::judged(Kind::RestatedUnchanged, Exercise::Nothing);
            }
            return Claim::NOT_PLACED;
        };
        // Neither a field, nor an annotation, nor a signature: §12.7.4.1, Table 166 and Table 255
        // each make those a dictionary and not a stream, and a page or what it draws with is one
        // whatever its entries say.
        let is_the_pages = is_a_stream || self.is_drawn(number);
        match bucket {
            Bucket::Redefined => self.redefined(number, &object, &dict, is_the_pages),
            Bucket::Added => self.added(number, &dict, is_the_pages),
            _ => self.removed(number, &dict, is_the_pages),
        }
    }

    /// [`Self::classify_one`] for an object the update added, `dict` being its dictionary.
    fn added(&self, number: u32, dict: &Dictionary, is_the_pages: bool) -> Claim {
        // Only an *added* page can be an instantiation: §12.7.7's operation "add[s] the
        // named page to the current document", and a page the signed revision already
        // displayed was not added by anybody.
        if self.ways(number).is_none() && self.instantiated(dict) {
            // Table 258's `/Form` `SpawnTemplate`: "[p]ermits new pages to be
            // instantiated from named page templates", which is §12.7.7's operation by
            // its own name.
            return Claim::standing(
                Kind::TemplateInstantiated,
                Exercise::Did(Operation::PageTemplateSpawned),
                Stands::InTheTree,
            );
        }
        if is_the_pages || self.was_awaited(number) {
            return Claim::NOT_PLACED;
        }
        if self.signatures.is_a_new_value(number, dict) {
            return if self.may_be_a_value(number) {
                signed(Stands::AsAValue)
            } else {
                Claim::NOT_PLACED
            };
        }
        // The value of a field the update did not write, and no signature.
        if self.ways(number).is_some_and(|ways| ways.value) {
            return Claim::NOT_PLACED;
        }
        let field = field_type(self.current, dict);
        let kind = match (field.as_deref(), is_annotation(dict)) {
            (Some("Sig"), _)
                if !is_another_annotation(dict)
                    && self.signatures.gains_one(number, dict)
                    && !self.signatures.is_taken_below(number) =>
            {
                if dict.iter().all(|(key, value)| match key.as_bytes() {
                    b"Lock" => self.states(Part::Lock, value),
                    b"SV" => self.states(Part::Seed, value),
                    key => {
                        named_in(&STAMP_ENTRIES, key)
                            || named_in(&SEAL_ENTRIES, key)
                            || goes_with_the_signature(dict, key, value)
                    }
                }) {
                    Kind::Signing
                } else {
                    Kind::Unclassified
                }
            }
            // It holds a signature, and one that is another field's as well.
            (Some("Sig"), _) if self.signatures.is_taken_below(number) => Kind::Unclassified,
            (Some("Sig"), _) => Kind::UnsignedSignatureField,
            (None, true) => Kind::Annotation,
            // A field of any other type is a form being built rather than filled in,
            // which Table 257 permits at no level.
            _ => Kind::Unclassified,
        };
        Claim::standing(
            kind,
            added_or_removed(true, field.is_some(), is_annotation(dict)),
            if kind == Kind::Unclassified {
                Stands::Judged
            } else {
                Stands::InAList
            },
        )
    }

    /// [`Self::classify_one`] for an object the update took away, `dict` being its dictionary in
    /// the signed revision.
    fn removed(&self, number: u32, dict: &Dictionary, is_the_pages: bool) -> Claim {
        if is_the_pages {
            return Claim::NOT_PLACED;
        }
        if self.signatures.was_one(number) {
            return UNDONE;
        }
        if self.serves_another_use(number) {
            return Claim::NOT_PLACED;
        }
        let field = field_type(self.signed, dict);
        let kind = match (field.as_deref(), is_annotation(dict)) {
            (Some("Sig"), _) if self.signatures.value_of(State::Signed, dict).is_some() => {
                Kind::SignatureUndone
            }
            (Some("Sig"), _) => Kind::UnsignedSignatureField,
            (None, true) => Kind::Annotation,
            _ => Kind::Unclassified,
        };
        Claim::judged(
            kind,
            added_or_removed(false, field.is_some(), is_annotation(dict)),
        )
    }

    /// The claim of a field filled in and changed no other way, `was` before and `now` since.
    fn filled_in(&self, was: &Dictionary, now: &Dictionary) -> Claim {
        if !self.fields_after.has_a_value(now) {
            return Claim::NOT_PLACED;
        }
        // Another item of the same export value is another choice (Table 234's `/I`).
        let is_the_choice = same_value(was.get("I"), now.get("I"));
        let kind = if is_the_choice
            && self
                .fields_after
                .has_the_value_of(now, &self.fields_before, was)
        {
            Kind::FieldDrawnAgain
        } else {
            Kind::FieldFilledIn
        };
        Claim::standing(
            kind,
            Exercise::Did(Operation::FormFilledIn),
            Stands::InAList,
        )
    }

    /// [`Self::classify_one`] for an object both states hold, `object` with the dictionary `dict`
    /// being the current one's.
    ///
    /// Each kind is asked of the signed revision's object as well as the current one's: a field
    /// filled in was a field, an annotation modified was an annotation.
    fn redefined(
        &self,
        number: u32,
        object: &Object,
        dict: &Dictionary,
        is_the_pages: bool,
    ) -> Claim {
        if self.is_out_of_reach(number) {
            return Claim::NOT_PLACED;
        }
        let before = self.before(number);
        if restated(&before, object) {
            return Claim::judged(Kind::RestatedUnchanged, Exercise::Nothing);
        }
        let Object::Dictionary(was) = &before else {
            return Claim::NOT_PLACED;
        };
        let moved = changed_keys(was, dict);
        if is_the_pages {
            return Claim::NOT_PLACED;
        }
        if self.signatures.was_one(number) {
            return UNDONE;
        }
        if self.signatures.is_a_new_value(number, dict)
            && self.may_be_a_value(number)
            && (self.ways(number).is_none() || name(was, "Type").as_deref() == Some("Sig"))
        {
            // The walk behind `was_one` is bounded; what the signer saw here is not in question.
            return if Value::of(self.signed, was).is_some() {
                UNDONE
            } else {
                signed(Stands::AsAValue)
            };
        }
        if self.serves_another_use(number) {
            return Claim::NOT_PLACED;
        }
        let field = field_type(self.signed, was);
        let filling = filling::is_filling(
            self,
            field.as_deref().unwrap_or_default(),
            (was, dict),
            moved.iter().map(Vec::as_slice),
        );
        if field.is_some()
            && field == field_type(self.current, dict)
            && !is_another_annotation(was)
            && !is_another_annotation(dict)
        {
            if field.as_deref() == Some("Sig") {
                let held = self.signatures.value_of(State::Signed, was);
                let holds = self.signatures.value_of(State::Current, dict);
                match (&held, &holds) {
                    (Some(held), Some(holds)) if held.value.is(&holds.value) => {}
                    (Some(_), _) => return UNDONE,
                    (None, Some(holds))
                        if self.signatures.is_new(holds)
                            && self.signatures.is_in_the_form(number, dict)
                            && !self.signatures.is_taken_below(number) =>
                    {
                        if filling || is_signed_alone(was, dict, &moved) {
                            return signed(Stands::InAList);
                        }
                    }
                    (None, Some(_)) => return Claim::NOT_PLACED,
                    // Something is its value now, and it is no signature.
                    (None, None) if moved.iter().any(|key| key == b"V") => {
                        return Claim::NOT_PLACED;
                    }
                    (None, None) => {}
                }
            } else if filling {
                // Table 258's `/Form` `FillIn`, whose own words are what a fill is: it "[p]ermits
                // the user to save a document on which form fill-in has been done".
                return self.filled_in(was, dict);
            }
        }
        // What a field holds is no entry of its widget's, so a value is judged above or not at all.
        if field.as_deref() != Some("Sig")
            && moved.iter().any(|key| key == b"V")
            && !self.fields_after.has_a_value(dict)
        {
            return Claim::NOT_PLACED;
        }
        let is_the_widgets =
            |key: &Vec<u8>| named_in(&FILLING_WRITES, key) || named_in(&WIDGET_ENTRIES, key);
        if (field.is_some() || field_type(self.current, dict).is_some())
            && (!moved.iter().all(is_the_widgets)
                || moved.iter().any(|key| key == b"RV")
                    && self.fields_after.says_another_text(dict))
        {
            return Claim::NOT_PLACED;
        }
        if is_annotation(was) && is_annotation(dict) {
            Claim::standing(
                Kind::Annotation,
                Exercise::Did(Operation::AnnotationModified),
                Stands::InAList,
            )
        } else {
            Claim::NOT_PLACED
        }
    }

    /// The signature fields of the current revision whose value is a §12.8.5 document timestamp
    /// the update added, their widgets, and those timestamps' dictionaries, where nothing of them
    /// shows or does anything the signed revision did not.
    ///
    /// §12.8.1 states where such a dictionary lives: "The timestamp signature dictionary of a
    /// document timestamp signature shall be the value of a signature field". So the field, and
    /// the widget annotation through which §12.7.5.5 places a signature field on a page, are data
    /// necessary to add the timestamp, as the timestamp dictionary itself is. A field the signed
    /// revision held is one of them only where it was an empty signature field and gained that
    /// value alone. What draws or acts is more than the data necessary ([`Self::shows_or_acts`],
    /// ADR 9951): a timestamp with a seal is a signature applied, its field, its widgets and its
    /// dictionary together (ADR 9951).
    fn timestamps(&self) -> Timestamps {
        let added = |number: u32| self.buckets.get(&number) == Some(&Bucket::Added);
        let mut found = Timestamps::default();
        let mut with_a_seal = BTreeSet::new();
        let mut asked = BTreeMap::new();
        let mut fields = Vec::new();
        let mut holders = Vec::new();
        for (&number, &bucket) in &self.buckets {
            if self.is_drawn(number)
                || self.was_awaited(number)
                || self.serves_another_use(number)
                || matches!(bucket, Bucket::Removed | Bucket::Unplaceable)
            {
                continue;
            }
            let Object::Dictionary(dict) = self.after(number) else {
                continue;
            };
            if field_type(self.current, &dict).as_deref() != Some("Sig")
                || is_another_annotation(&dict)
                || !self.signatures.is_in_the_form(number, &dict)
            {
                continue;
            }
            let Some(held) = self
                .signatures
                .value_of(State::Current, &dict)
                .filter(|held| held.value.timestamp && self.signatures.is_new(held))
            else {
                continue;
            };
            let was = match bucket {
                Bucket::Redefined => {
                    if self.is_out_of_reach(number) {
                        continue;
                    }
                    let Object::Dictionary(was) = self.before(number) else {
                        continue;
                    };
                    if field_type(self.signed, &was).as_deref() != Some("Sig")
                        || self.signatures.value_of(State::Signed, &was).is_some()
                        || !changed_keys(&was, &dict)
                            .iter()
                            .all(|key| named_in(&FILLING_WRITES, key))
                    {
                        continue;
                    }
                    Some(was)
                }
                _ => None,
            };
            if let Some(kids) = dict.get("Kids") {
                holders.push((number, held.number, kids.clone()));
            }
            if self.signatures.is_taken_below(number)
                || self.shows_or_acts(was.as_ref(), &dict, &mut asked)
            {
                with_a_seal.insert(held.number);
                continue;
            }
            if was.is_none() && covers_nothing(self.current, &dict) {
                found.unseen.insert(number);
            }
            fields.push((number, held.number));
        }
        // A kid that is no widget of such a field is another field, hung under this one.
        let stamps: BTreeSet<u32> = fields.iter().map(|&(number, _)| number).collect();
        let mut with_another = BTreeSet::new();
        // An array of its own may be the kids of any number of fields.
        let mut arrays = BTreeMap::new();
        let are_stamps = |kids: &Object| {
            self.current.resolve(kids).as_array().is_none_or(|kids| {
                kids.iter().all(|kid| {
                    steps::step();
                    kid.as_reference()
                        .is_some_and(|kid| stamps.contains(&kid.number))
                })
            })
        };
        for (number, value, kids) in holders {
            let are_its_own = match kids.as_reference() {
                Some(array) => *arrays.entry(array).or_insert_with(|| are_stamps(&kids)),
                None => are_stamps(&kids),
            };
            if !are_its_own {
                with_another.insert(number);
                with_a_seal.insert(value);
            }
        }
        for (number, value) in fields {
            if with_another.contains(&number) || value.is_some() && with_a_seal.contains(&value) {
                found.unseen.remove(&number);
                continue;
            }
            found.fields.insert(number);
            if let Some(value) = value.filter(|&value| added(value) && self.may_be_a_value(value)) {
                found.values.insert(value);
            }
        }
        found
    }

    /// Whether the signature field or widget `dict` shows something, or does something, that `was`,
    /// the same field in the signed revision, did not; one the update added has no `was`.
    ///
    /// Table 191's `/A` and `/AA` act wherever the widget is. An appearance, and Table 192's
    /// characteristics but for the rotation, show only where the widget covers an area: §12.5.5 maps
    /// an appearance onto the annotation's rectangle, and onto one with no extent nothing comes. An
    /// added field that states an entry not among [`STAMP_ENTRIES`] is taken to show or to act by it.
    /// `asked` is [`every_appearance`]'s.
    fn shows_or_acts(
        &self,
        was: Option<&Dictionary>,
        dict: &Dictionary,
        asked: &mut BTreeMap<(u32, u8), bool>,
    ) -> bool {
        let Some(was) = was else {
            let is_unseen = covers_nothing(self.current, dict);
            return dict.iter().any(|(key, value)| match key.as_bytes() {
                b"AP" | b"AS" => !is_unseen,
                // Table 192's rotation turns what the others draw, and draws nothing itself.
                b"MK" => {
                    let look = self.current.resolve(value);
                    !is_unseen
                        && look
                            .as_dict()
                            .is_some_and(|look| look.iter().any(|(key, _)| key.as_bytes() != b"R"))
                }
                key => !named_in(&STAMP_ENTRIES, key),
            });
        };
        // An entry filling in writes may take an appearance away as well as give one, and an update
        // may write what the entry names without touching the entry.
        let stood = |number: u32| match self.buckets.get(&number) {
            None => true,
            Some(Bucket::Redefined) => {
                !self.is_out_of_reach(number) && restated(&self.before(number), &self.after(number))
            }
            Some(_) => false,
        };
        !covers_nothing(self.current, dict)
            && (["AP", "AS"]
                .iter()
                .any(|key| !same_value(was.get(key), dict.get(key)))
                || dict
                    .get("AP")
                    .is_some_and(|shown| !every_appearance(self.current, shown, &stood, asked, 0)))
    }
}

/// Whether an annotation's `/Rect` is four numbers that enclose a point: §12.7.5.5 gives a
/// signature field that is not meant to be seen one of zero height and width.
///
/// One that is missing or is anything else says no such thing, and a reader then places the
/// appearance by its own box.
fn covers_nothing(document: &Document, dict: &Dictionary) -> bool {
    let rect = document.get_key(dict, "Rect");
    let corners: Option<Vec<Object>> = rect
        .as_array()
        .map(|rect| rect.iter().map(|entry| document.resolve(entry)).collect());
    let is_a_number = |entry: &Object| matches!(entry, Object::Integer(_) | Object::Real(_));
    matches!(
        corners.as_deref(),
        Some([left, bottom, right, top])
            if is_a_number(left)
                && is_a_number(bottom)
                && same_value(Some(left), Some(right))
                && same_value(Some(bottom), Some(top))
    )
}

/// The object streams the current table reads objects from (§7.5.7).
fn carriers(current: &Document) -> BTreeSet<u32> {
    let table = current.xref();
    table
        .object_numbers()
        .filter_map(|number| match table.location(number)? {
            Location::InStream { stream, .. } => Some(stream),
            Location::Offset(_) | Location::Supplied => None,
        })
        .collect()
}

/// Every object `object` refers to, wherever in it the reference stands.
fn all_named(object: &Object, out: &mut Vec<u32>) {
    match object {
        Object::Reference(id) => out.push(id.number),
        Object::Array(items) => items.iter().for_each(|item| all_named(item, out)),
        Object::Dictionary(dict) => dict.iter().for_each(|(_, value)| all_named(value, out)),
        Object::Stream(stream) => stream
            .dict
            .iter()
            .for_each(|(_, value)| all_named(value, out)),
        _ => {}
    }
}

/// A signature the update applied: Table 258's `/Signature` `Modify` "permits a user to apply a
/// digital signature to an existing signature form field or clear a signed signature form field".
///
/// `stands` says whether the object is the signature or the field that holds it.
const fn signed(stands: Stands) -> Claim {
    Claim::standing(
        Kind::Signing,
        Exercise::Did(Operation::SignatureModified),
        stands,
    )
}

/// A signature the signed revision held and the update took away or changed, which is the other
/// half of that right and no operation of Table 257's.
const UNDONE: Claim = Claim::refused(
    Kind::SignatureUndone,
    Exercise::Did(Operation::SignatureModified),
);

/// What adding (`created`) or removing a field or an annotation is in Table 258's vocabulary.
///
/// **Table 258 asks a question Table 257 does not, and the answer is not the [`Kind`].** The table
/// names `/Form` `Add` — "\[p]ermits the user to add form fields to the document" — and `/Form`
/// `Delete`, where Table 257 states no operation for either and therefore permits them at no
/// level. So an added or removed *field* names a right even where its kind is
/// [`Kind::Unclassified`].
///
/// **And an object that is both is refused rather than assigned.** A widget annotation is a field
/// (Table 226's `/FT`) and an annotation (Table 166) at once; `/Form` `Add` and `/Annots`
/// `Create` both describe adding one, the file says which of the two the producer needed nowhere,
/// and picking one would grant a change on a right the producer may not have been given.
fn added_or_removed(created: bool, is_a_field: bool, is_an_annotation: bool) -> Exercise {
    match (is_a_field, is_an_annotation) {
        (true, false) if created => Exercise::Did(Operation::FormFieldAdded),
        (true, false) => Exercise::Did(Operation::FormFieldDeleted),
        (false, true) if created => Exercise::Did(Operation::AnnotationCreated),
        (false, true) => Exercise::Did(Operation::AnnotationDeleted),
        _ => Exercise::Unrecognised,
    }
}

/// Every object number the current catalog's `/DSS` reaches, and the store itself.
///
/// Table 261 gives the store three arrays of streams and a dictionary of Table 262's, each of
/// which holds the same shape for one signature (§12.8.4.4). ISO 32000-2 §7.3.10: "Any object in
/// a PDF file may be labelled as an indirect object" — and the standard's own example of a store
/// writes `/VRI 102 0 R` — so what each value *names* is taken on the way down as well as what it
/// holds. Nothing here reads a certificate: what the object *is* decides the ranking, and
/// reading it would be §12.8.1's third question.
fn validation_material(current: &Document) -> BTreeSet<u32> {
    let mut found = Store::default();
    let Ok(catalog) = current.catalog() else {
        return found.numbers;
    };
    let store = found.held(current, catalog.get("DSS"));
    let Some(store) = store.as_dict() else {
        return found.numbers;
    };
    for key in ["Certs", "CRLs", "OCSPs"] {
        found.streams_of(current, store.get(key));
    }
    let signatures = found.held(current, store.get("VRI"));
    for (_, entry) in signatures.as_dict().into_iter().flat_map(Dictionary::iter) {
        let entry = found.held(current, Some(entry));
        // An array of streams, or the time-stamp token's own stream, or a date.
        for (_, value) in entry.as_dict().into_iter().flat_map(Dictionary::iter) {
            found.streams_of(current, Some(value));
        }
    }
    found.numbers
}

/// What a walk of the store holds.
#[derive(Default)]
struct Store {
    /// Every object of the store.
    numbers: BTreeSet<u32>,
    /// Those entered: any number of signatures may name one array of certificates, and it is read
    /// for the first of them.
    entered: BTreeSet<ObjectId>,
}

impl Store {
    /// Adds the objects of one entry of the store: an array's own object and the streams it names,
    /// or the one stream it is, each with the objects its extent and its filters are written in
    /// (§7.3.8.2, Table 5), which a producer writing a stream before it knows its length makes
    /// objects of their own.
    fn streams_of(&mut self, document: &Document, entry: Option<&Object>) {
        let value = self.held(document, entry);
        self.extent_of(&value);
        for member in value.as_array().unwrap_or_default() {
            let member = self.held(document, Some(member));
            self.extent_of(&member);
        }
    }

    /// Adds the objects a stream's extent and filters are written in.
    fn extent_of(&mut self, stream: &Object) {
        let Object::Stream(stream) = stream else {
            return;
        };
        for key in ["Length", "Filter", "DecodeParms"] {
            let written = stream.dict.get(key).and_then(Object::as_reference);
            self.numbers.extend(written.map(|id| id.number));
        }
    }

    /// What `entry` holds, its object's number added where it is a reference; null where that
    /// object was entered before.
    fn held(&mut self, document: &Document, entry: Option<&Object>) -> Object {
        steps::step();
        let Some(entry) = entry else {
            return Object::Null;
        };
        if let Some(id) = entry.as_reference() {
            self.numbers.insert(id.number);
            if !self.entered.insert(id) {
                return Object::Null;
            }
        }
        document.resolve(entry)
    }
}

/// The object numbers an array's elements name, in its order.
fn references(object: &Object) -> Vec<u32> {
    object
        .as_array()
        .unwrap_or_default()
        .iter()
        .filter_map(Object::as_reference)
        .map(|id| id.number)
        .collect()
}

/// The annotations the changed pages, or the arrays of their own, name in one state alone.
#[derive(Default)]
struct Listed {
    /// Those only the current state names.
    gained: BTreeSet<u32>,
    /// Those only the signed revision named.
    lost: BTreeSet<u32>,
}

/// What the changed pages' `/Annots` gained and lost, those of a page that left the document among
/// the lost; `None` where the arrays are more than the comparison reads.
fn listed_otherwise(
    signed: &Document,
    current: &Document,
    touched: &[(u32, Bucket)],
) -> Option<Listed> {
    let allowance = Allowance::default();
    let named = |document: &Document, number: u32| -> Option<BTreeSet<u32>> {
        let array = match document.get(document.defined_id(number)) {
            Object::Dictionary(dict) => document.get_key(&dict, "Annots"),
            object => object,
        };
        allowance
            .members(array.as_array().map_or(0, <[Object]>::len))
            .then(|| references(&array).into_iter().collect())
    };
    let mut listed = Listed::default();
    for page in view::pages_lost(signed, current, touched, &allowance)? {
        listed.lost.extend(named(signed, page)?);
    }
    for &(number, bucket) in touched {
        if bucket != Bucket::Redefined {
            continue;
        }
        let (now, then) = (named(current, number)?, named(signed, number)?);
        listed.gained.extend(now.difference(&then));
        listed.lost.extend(then.difference(&now));
    }
    Some(listed)
}

/// The redefined dictionaries an entry of [`form::INHERITED`] moved in.
fn inherited_from(
    signed: &Document,
    current: &Document,
    touched: &[(u32, Bucket)],
) -> BTreeSet<u32> {
    touched
        .iter()
        .filter(|(_, bucket)| *bucket == Bucket::Redefined)
        .filter_map(|&(number, _)| {
            let before = dictionary_of(&signed.get(signed.defined_id(number)))?;
            let after = dictionary_of(&current.get(current.defined_id(number)))?;
            changed_keys(&before, &after)
                .iter()
                .any(|key| named_in(&form::INHERITED, key))
                .then_some(number)
        })
        .collect()
}

/// The objects a Table 256 `/Data` may name to scope the analysis to every field in the document.
fn form_objects(document: &Document) -> BTreeSet<u32> {
    let mut out = BTreeSet::new();
    if let Some(Object::Reference(root)) = document.xref().trailer().get("Root") {
        out.insert(root.number);
    }
    let Ok(catalog) = document.catalog() else {
        return out;
    };
    if let Some(Object::Reference(id)) = catalog.get("AcroForm") {
        out.insert(id.number);
    }
    let form = document.get_key(&catalog, "AcroForm");
    if let Some(form) = form.as_dict()
        && let Some(Object::Reference(id)) = form.get("Fields")
    {
        out.insert(id.number);
    }
    out
}

/// The content of every page §12.7.7's `/Templates` name tree holds in this state of the file.
///
/// > If the page is not intended to be displayed by the PDF processor, it shall be referenced
/// > from the name dictionary's Templates tree instead.
///
/// so the tree is reached through §7.7.4's name dictionary, and each of its values is a page. What
/// is kept is the page's **content** rather than its object number, because that is what survives
/// instantiation either way the clause leaves open — the same stream object, or a copy of it.
///
/// A page whose content is empty is not kept, and this is not a saving. Two empty contents match
/// each other, so keeping one would rank every contentless page added after signing as an
/// instantiation of it — a lenient default in exactly the place this module refuses them.
///
/// `document` is the signed revision, which this module opens for itself, so a cut of its tree is
/// recorded on `current`, the document a host holds and reads its cuts from (ADR 9535).
fn templates(document: &Document, current: &Document) -> Vec<Template> {
    let mut out = Vec::new();
    let allowance = Allowance::default();
    let Ok(catalog) = document.catalog() else {
        return out;
    };
    let names = document.get_key(&catalog, "Names");
    let Some(names) = names.as_dict() else {
        return out;
    };
    let tree = document.get_key(names, "Templates");
    let Some(tree) = tree.as_dict() else {
        return out;
    };
    // The tree is the shared reader's to walk (§7.9.6): each node entered once, under the bounds
    // every name tree is read with. Its keys are the names a script would instantiate by, and they
    // decide nothing here.
    let resolve = |object: &Object| document.resolve(object);
    let entries = pdf_syntax::tree::name_entries_within(tree, &resolve, MAX_TEMPLATES);
    if let Some(cut) = entries.cut {
        current.record_cut(cut);
    }
    for (_, value) in &entries.pairs {
        let page = document.resolve(value);
        if let Some(dict) = dictionary_of(&page)
            && let Some(content) = page_content(document, &dict, &allowance)
        {
            out.push(Template {
                content,
                drawn_under: drawn_under(document, &dict),
                annotations: dict.get("Annots").cloned(),
                annotated: annotations_of(document, &dict),
                page: dict,
            });
        }
    }
    out
}

/// One page of the signed revision's `/Templates` tree, as far as it says what it draws.
struct Template {
    /// [`page_content`].
    content: Vec<u8>,
    /// [`drawn_under`].
    drawn_under: Vec<Object>,
    /// Its `/Annots` as the page states it, a reference where it is one.
    annotations: Option<Object>,
    /// The members of that array, in its order.
    annotated: Vec<Object>,
    /// The page dictionary.
    page: Dictionary,
}

/// The members of Table 31's `/Annots` of `page`, references or not, in their order.
fn annotations_of(document: &Document, page: &Dictionary) -> Vec<Object> {
    let annotations = document.get_key(page, "Annots");
    annotations.as_array().unwrap_or_default().to_vec()
}

/// Table 31's entries that an instantiated page may state otherwise than its template.
///
/// `Type` and `Parent` are what makes it a page of the tree (§12.7.7). `Contents`, `Annots` and
/// the entries of [`drawn_under`] are compared by what they hold. The rest say when the page was
/// written and where other structures file it, and none of what it shows: `LastModified`,
/// `Metadata`, `PieceInfo`, `StructParents` and `ID` (ADR 9831).
const A_PAGES_OWN: [&str; 14] = [
    "Type",
    "Parent",
    "Contents",
    "Annots",
    "Resources",
    "MediaBox",
    "CropBox",
    "Rotate",
    "UserUnit",
    "LastModified",
    "Metadata",
    "PieceInfo",
    "StructParents",
    "ID",
];

/// Table 31's entries that decide what a page's content draws and where, each resolved and, for
/// the ones Table 31 marks inheritable, taken from the nearest page tree node that states it.
///
/// The operation adds *the named page* (§12.7.7), and the same content under other resources or
/// in another box is another page.
fn drawn_under(document: &Document, page: &Dictionary) -> Vec<Object> {
    ["Resources", "MediaBox", "CropBox", "Rotate", "UserUnit"]
        .into_iter()
        .map(|key| {
            let mut here = page.clone();
            for _ in 0..MAX_FIELD_ANCESTRY {
                let stated = document.get_key(&here, key);
                if !matches!(stated, Object::Null) {
                    return stated;
                }
                let Some(parent) = document.get_key(&here, "Parent").as_dict().cloned() else {
                    break;
                };
                here = parent;
            }
            Object::Null
        })
        .collect()
}

/// Table 31's `/Contents` as what its streams hold, or `None` where there is nothing to hold.
///
/// §7.7.3.3's table gives the entry:
///
/// > ( Optional ) A content stream (see 7.8.2, "Content streams") that shall describe the contents
/// > of this page. If this entry is absent, the page shall be empty.
///
/// A stream whose data could not be decrypted yields `None` rather than the empty data
/// [`pdf_syntax::Stream::decryption_failed`] leaves behind, for [`restated`]'s reason: two
/// empties are not evidence that two pages say the same thing.
///
/// Each stream is written down by itself: its length, its octets, and then every entry of Table 5
/// that says what the octets stand for. The same octets divided elsewhere are other tokens, since
/// Table 31 adds white space between one stream's data and the next; the same filters on another
/// of the streams decode to another content; and a stream that states `/F` is the content
/// of the file it names, whatever stands in this one (ADR 10358).
fn page_content(document: &Document, page: &Dictionary, allowance: &Allowance) -> Option<Vec<u8>> {
    let contents = document.get_key(page, "Contents");
    let mut bytes: Vec<u8> = Vec::new();
    let mut holds_any = false;
    let mut absorb = |stream: &pdf_syntax::Stream| -> bool {
        if stream.decryption_failed
            || bytes.len().saturating_add(stream.data.len()) > MAX_TEMPLATE_CONTENT
            || !allowance.bytes(stream.data.len())
        {
            return false;
        }
        holds_any |= !stream.data.is_empty();
        bytes.extend_from_slice(&stream.data.len().to_le_bytes());
        bytes.extend_from_slice(&stream.data);
        for key in ["Filter", "DecodeParms", "F", "FFilter", "FDecodeParms"] {
            let stated = document.get_key(&stream.dict, key);
            if !matches!(stated, Object::Null) {
                bytes.extend_from_slice(format!("{key} {stated:?}").as_bytes());
            }
        }
        true
    };
    match &contents {
        Object::Stream(stream) => {
            if !absorb(stream) {
                return None;
            }
        }
        Object::Array(items) => {
            if !allowance.members(items.len()) {
                return None;
            }
            for item in items.iter() {
                let resolved = document.resolve(item);
                let Object::Stream(stream) = &resolved else {
                    return None;
                };
                if !absorb(stream) {
                    return None;
                }
            }
        }
        _ => return None,
    }
    holds_any.then_some(bytes)
}

impl Evidence<'_> {
    /// Whether an added object is a page instantiated from one of the signed revision's templates.
    ///
    /// Four tests, and each is a sentence rather than a heuristic. Table 31 says what a regular
    /// page in the tree is — `/Type` "shall be Page for a page object", `/Parent` "( Required;
    /// shall be an indirect reference ) The page tree node that is the immediate parent of this
    /// page object" — and §12.7.7 says a template is precisely the page that has neither: "\[s]uch
    /// invisible pages shall have an object type of Template rather than Page and shall have no
    /// Parent or B entry". So the object added has to be the *regular* page the operation
    /// produces. The third test is the content with what it is drawn under, which is what
    /// identifies *which* page it is; the fourth is that it states nothing the template does not.
    fn instantiated(&self, page: &Dictionary) -> bool {
        if self.templates.is_empty()
            || name(page, "Type").as_deref() != Some("Page")
            || page.get("Parent").is_none()
        {
            return false;
        }
        let Some(content) = page_content(self.current, page, &self.allowance) else {
            return false;
        };
        let drawn_under = drawn_under(self.current, page);
        // Pages and templates may share all of it, and each page is compared with each template:
        // the comparison pays for what it reads, as it does for the arrays pages share.
        let entries = page
            .iter()
            .filter(|(key, _)| !named_in(&A_PAGES_OWN, key.as_bytes()))
            .map(|(key, _)| self.current.get_key_by_name(page, key))
            .chain(drawn_under.iter().cloned())
            .chain(page.get("Annots").cloned())
            .fold(0_usize, |sum, object| {
                sum.saturating_add(entries_in(&object))
            });
        if !self.allowance.members(entries) {
            return false;
        }
        self.templates.iter().any(|template| {
            template.content.len() == content.len()
                && self.allowance.bytes(content.len())
                && self.allowance.members(entries)
                && template.content == content
                && template
                    .drawn_under
                    .iter()
                    .zip(&drawn_under)
                    .all(|(then, now)| same_value(Some(then), Some(now)))
                && self.states_the_same(template, page)
                && self.annotated_as(template, page)
        })
    }

    /// Whether `page` and `template` agree on every entry but [`A_PAGES_OWN`].
    fn states_the_same(&self, template: &Template, page: &Dictionary) -> bool {
        let keys: BTreeSet<_> = template
            .page
            .iter()
            .chain(page.iter())
            .map(|(key, _)| key)
            .filter(|key| !named_in(&A_PAGES_OWN, key.as_bytes()))
            .collect();
        keys.into_iter().all(|key| {
            same_value(
                Some(&self.signed.get_key_by_name(&template.page, key)),
                Some(&self.current.get_key_by_name(page, key)),
            )
        })
    }

    /// Whether `page` shows its template's annotations, all of them in their order, and otherwise
    /// only ones the update added.
    ///
    /// One the update added is classified by itself, and shown on this page alone
    /// ([`Claims::take_back`]). Any other object both states hold is the template's or was placed
    /// here by nobody: a field filled in where it stands is not thereby one of this page. An array that
    /// is an object of its own is the template's own, as it stood.
    ///
    /// §12.5.2 has an annotation be "referenced from the Annots array of only one page", so a program
    /// may write the template's as an object of the page's: a copy that differs in nothing but the
    /// page and the date is that annotation, and is classified by itself like any other added.
    fn annotated_as(&self, template: &Template, page: &Dictionary) -> bool {
        if let Some(Object::Reference(id)) = page.get("Annots") {
            return !self.buckets.contains_key(&id.number)
                && same_value(template.annotations.as_ref(), page.get("Annots"));
        }
        let is_added = |member: &Object| {
            member
                .as_reference()
                .is_some_and(|id| self.buckets.get(&id.number) == Some(&Bucket::Added))
        };
        let copies = |then: &Object, now: &Object| {
            let then = then
                .as_reference()
                .map(|id| self.signed.get(id))
                .and_then(|then| dictionary_of(&then));
            let now = dictionary_of(&self.current.resolve(now));
            then.zip(now).is_some_and(|(then, now)| {
                changed_keys(&then, &now)
                    .iter()
                    .all(|key| named_in(&["P", "M"], key))
            })
        };
        let mut wanted = template.annotated.iter().peekable();
        for now in annotations_of(self.current, page) {
            let is_new = is_added(&now);
            let is_the_next = wanted.peek().is_some_and(|then| {
                same_value(Some(then), Some(&now)) || is_new && copies(then, &now)
            });
            if is_the_next {
                wanted.next();
            } else if !is_new {
                return false;
            }
        }
        wanted.next().is_none()
    }
}

/// Whether a page tree node changed only by receiving pages this update instantiated.
///
/// Table 30's two entries are the whole of what receiving a page writes: `/Kids`, "\[a]n array of
/// indirect references to the immediate children of this node", and `/Count`, "\[t]he number of
/// leaf nodes (page objects) that are descendants of this node within the page tree". A node that
/// moved anything else, lost a kid, or gained one that is not an instantiated page is not part of
/// this operation and stays [`Kind::Unclassified`] — which is a refusal, not a permission.
///
/// Each page gained names this node as its `/Parent`, which Table 31 has be its immediate one: the
/// page was compared with its template under what it inherits from there. And the count grows by
/// those pages and no others (ADR 10358).
fn extended_by_instantiation(
    evidence: &Evidence<'_>,
    number: u32,
    instantiated: &BTreeSet<u32>,
) -> bool {
    let Some(after) = dictionary_of(&evidence.after(number)) else {
        return false;
    };
    let Some(before) = dictionary_of(&evidence.before(number)) else {
        return false;
    };
    if name(&after, "Type").as_deref() != Some("Pages") {
        return false;
    }
    if !changed_keys(&before, &after)
        .iter()
        .all(|key| named_in(&["Kids", "Count"], key))
    {
        return false;
    }
    let (Some(was), Some(now)) = (
        evidence.kids(evidence.signed, &before),
        evidence.kids(evidence.current, &after),
    ) else {
        return false;
    };
    let held: BTreeSet<ObjectId> = was.iter().filter_map(Object::as_reference).collect();
    // The signed kids in their order, each as often as it was, with instantiated pages between
    // them and each of those once: instantiating adds a page and moves or repeats none.
    // One written in the array itself has no number to be judged under, so it is a signed one or
    // the node is not this.
    let (mut kept, mut added) = (Vec::new(), Vec::new());
    for kid in now {
        steps::step();
        match kid.as_reference().filter(|id| !held.contains(id)) {
            Some(id) => added.push(id),
            None => kept.push(kid),
        }
    }
    let once: BTreeSet<ObjectId> = added.iter().copied().collect();
    let count = |document: &Document, node| document.get_key(node, "Count").as_integer();
    let grew_by = count(evidence.signed, &before)
        .zip(count(evidence.current, &after))
        .and_then(|(then, now)| usize::try_from(now.checked_sub(then)?).ok());
    kept.len() == was.len()
        && kept
            .iter()
            .zip(&was)
            .all(|(now, then)| same_value(Some(then), Some(now)))
        && !added.is_empty()
        && once.len() == added.len()
        && grew_by == Some(added.len())
        && added.iter().all(|kid| {
            instantiated.contains(&kid.number)
                && dictionary_of(&evidence.after(kid.number))
                    .and_then(|page| page.get("Parent").and_then(Object::as_reference))
                    .is_some_and(|parent| parent.number == number)
        })
}

/// The objects Table 31's `/Contents` names, where it names any.
///
/// Table 31 allows the entry both shapes — "\[t]he value shall be either a single stream or an
/// array of streams" — and either may be written indirectly, so an indirect entry contributes its
/// own number *and*, where it resolves to an array, the numbers of the streams in it.
fn content_streams(document: &Document, page: &Dictionary) -> Vec<u32> {
    let numbers = |items: &[Object]| -> Vec<u32> {
        items
            .iter()
            .filter_map(Object::as_reference)
            .map(|id| id.number)
            .collect()
    };
    match page.get("Contents") {
        Some(&Object::Reference(id)) => {
            let mut out = vec![id.number];
            if let Object::Array(items) = document.get(id) {
                out.extend(numbers(&items));
            }
            out
        }
        Some(Object::Array(items)) => numbers(items),
        _ => Vec::new(),
    }
}

/// The object numbers an annotation's `/AP` names, one appearance subdictionary deep.
///
/// §12.5.5: "Each entry in the appearance dictionary may contain either a single appearance
/// stream or an appearance subdictionary . In the latter case, the subdictionary shall define
/// multiple appearance streams corresponding to different appearance states of the annotation."
/// So two levels reach every stream an annotation has and no more. Either dictionary may be an
/// object of its own, and its number is one of these too.
///
/// `shown` is the `/AP` entry. `read` holds the objects read so far, each with the level it was read
/// at and whether it is an appearance there; what one of them names is found the first time and not again. An entry that is not what
/// the clause has at its level ([`is_an_appearance`]) shows nothing, and is not among them.
fn appearances(
    document: &Document,
    shown: Object,
    read: &mut BTreeMap<(u32, u8), bool>,
) -> Vec<u32> {
    let mut found = Vec::new();
    let mut level = vec![shown];
    for depth in 0..3_u8 {
        let mut beneath = Vec::new();
        for entry in level {
            steps::step();
            let number = entry.as_reference().map(|id| id.number);
            if let Some(number) = number
                && let Some(&is_one) = read.get(&(number, depth))
            {
                found.extend(is_one.then_some(number));
                continue;
            }
            let shown = document.resolve(&entry);
            let is_one = is_an_appearance(&shown, depth);
            if let Some(number) = number {
                read.insert((number, depth), is_one);
                found.extend(is_one.then_some(number));
            }
            if !is_one {
                continue;
            }
            if let Object::Dictionary(entries) = shown {
                beneath.extend(entries.iter().map(|(_, value)| value.clone()));
            }
        }
        level = beneath;
    }
    found
}

/// Whether `holds` of every object [`appearances`] names in `shown`, the `/AP` entry or, at a
/// `depth` past 0, an entry of one.
///
/// `asked` keeps the answer for each object at each level, so that a dictionary many annotations
/// share is read once.
fn every_appearance(
    document: &Document,
    shown: &Object,
    holds: &impl Fn(u32) -> bool,
    asked: &mut BTreeMap<(u32, u8), bool>,
    depth: u8,
) -> bool {
    steps::step();
    let place = shown.as_reference().map(|id| (id.number, depth));
    if let Some(answer) = place.and_then(|place| asked.get(&place)) {
        return *answer;
    }
    let mut answer = place.is_none_or(|(number, _)| holds(number));
    if answer
        && depth < 2
        && let Object::Dictionary(entries) = document.resolve(shown)
    {
        answer = entries.iter().all(|(_, entry)| {
            every_appearance(document, entry, holds, asked, depth.saturating_add(1))
        });
    }
    if let Some(place) = place {
        asked.insert(place, answer);
    }
    answer
}

/// Whether object `number` says it is a page, which no appearance draws with and which a reader that
/// finds none in the tree looks for by what it says (ADR 9957).
fn is_a_page(document: &Document, number: u32) -> bool {
    matches!(document.get(document.defined_id(number)), Object::Dictionary(dict)
        if name(&dict, "Type").as_deref() == Some("Page"))
}

/// How many objects [`drawn_with`] follows from the appearance streams it starts at.
///
/// A guard against a hostile file, not a reading: §8.10.1 bounds no resource graph. A graph
/// larger than this leaves the rest [`Kind::Unclassified`], which is the refusing direction.
const MAX_DRAWN_WITH: usize = 4096;

/// The objects an update added that the appearance streams `roots` reach, directly or through
/// each other: their fonts, form `XObject`s, images and the rest of what `/Resources` names.
///
/// `/Parent` and `/P` are not followed — they lead back up to the page and the form, which an
/// appearance draws nothing with.
fn drawn_with(current: &Document, roots: &BTreeSet<u32>, added: &BTreeSet<u32>) -> BTreeSet<u32> {
    fn references(object: &Object, out: &mut Vec<u32>) {
        match object {
            Object::Reference(id) => out.push(id.number),
            Object::Array(items) => items.iter().for_each(|item| references(item, out)),
            Object::Dictionary(dict) => dictionary_references(dict, out),
            Object::Stream(stream) => dictionary_references(&stream.dict, out),
            _ => {}
        }
    }
    fn dictionary_references(dict: &Dictionary, out: &mut Vec<u32>) {
        for (key, value) in dict.iter() {
            if !matches!(key.as_bytes(), b"Parent" | b"P") {
                references(value, out);
            }
        }
    }
    let mut found = BTreeSet::new();
    let mut queue: Vec<u32> = roots.iter().copied().collect();
    let mut visited = 0_usize;
    while let Some(number) = queue.pop() {
        visited = visited.saturating_add(1);
        if visited > MAX_DRAWN_WITH {
            break;
        }
        let mut named = Vec::new();
        references(&current.get(current.defined_id(number)), &mut named);
        for next in named {
            if added.contains(&next)
                && !roots.contains(&next)
                && !found.contains(&next)
                && !is_a_page(current, next)
            {
                found.insert(next);
                queue.push(next);
            }
        }
    }
    found
}

/// Page `/Annots` arrays, form `/Fields` arrays and the catalog, where they changed only by
/// registering what the updates added or by losing annotations, raised to the operation that is.
///
/// Placing a signature field on a page puts its widget in the page's `/Annots` (Table 31) and its
/// field in the form's `/Fields` (Table 224), a store is the catalog's `/DSS` (§12.8.4.3), and
/// creating or deleting an annotation does the first; a reader that ranked the array apart from the
/// member would refuse every second signature on a certified document. So a page whose changed
/// entry is `/Annots`, a form whose changed entries are `/Fields` and the `/SigFlags` that describe
/// its signature fields (Table 225), a catalog that gained `/DSS` or whose inline `/AcroForm`
/// changed only so, and such an array that is an object of its own, takes the weakest operation
/// that covers every member it gained or lost ([`Registered::kind`]). A form loses no field that
/// way, and what an array keeps it keeps in its order, which is the order annotations are drawn in.
/// A catalog may name another metadata stream beside any of these where that one only dates the
/// document ([`Dates`]), and declare a developer extension where the update that declared it adds
/// validation material ([`declared::with_material`]).
/// A form that changed its flags alone, with no signature to account for it, is named as that and
/// permitted by no level ([`Kind::SignatureFlags`]).
/// Anything else stays [`Kind::Unclassified`] (ADRs 3938, 9702, 9962, 10342, 10343 and 10357).
fn extend_containers(evidence: &Evidence<'_>, claims: &mut Claims) -> Containers {
    let mut found = Containers::default();
    let mut raised = Vec::new();
    for number in claims.of_kind(Kind::Unclassified) {
        // An array the update made an object of its own holds what its page or form gained by it.
        let holder = match evidence.buckets.get(&number) {
            Some(Bucket::Added) => evidence.holder_of_a_new_array(number),
            Some(Bucket::Redefined) => Some(number),
            _ => None,
        };
        let registered = holder.and_then(|holder| registered(evidence, holder));
        if let Some(registered) = &registered
            && registered.is_the_flags_alone()
            && !registered.accounts_for_the_flags(evidence, claims)
        {
            raised.push((
                number,
                Claim::refused(Kind::SignatureFlags, Exercise::Unrecognised),
            ));
            continue;
        }
        if let Some(registered) = registered
            && let Some(mut kind) = registered.kind(evidence, claims)
        {
            let is_set_apart = registered.is_set_apart(evidence, number, claims);
            if registered.declares {
                let registers_that_alone = kind == Kind::ValidationMaterial || is_set_apart;
                match declared::with_material(evidence, claims, registers_that_alone) {
                    Sought::Found => {}
                    Sought::Nowhere => continue,
                    Sought::NotFollowed => {
                        let not_followed =
                            Claim::judged(Kind::DeclarationNotFollowed, Exercise::Unrecognised);
                        raised.push((number, not_followed));
                        continue;
                    }
                }
                let own = update_of(evidence.current, number, evidence.tables);
                if registers_that_alone
                    && own.is_some_and(|own| declared::validates(evidence, own, claims))
                {
                    kind = Kind::ExtensionDeclared;
                }
            }
            let exercise = registered
                .exercise(claims)
                .or_else(|| claims.object(number).map(|claim| claim.exercise))
                .unwrap_or(Exercise::Unrecognised);
            raised.push((number, Claim::judged(kind, exercise)));
            found.declares |= registered.declares;
            if is_set_apart {
                found.set_apart.insert(number);
            }
        }
    }
    // Together, so that no container is judged by another.
    for (number, claim) in raised {
        claims.place_object(number, claim);
    }
    found
}

/// What [`extend_containers`] found of the containers it admitted, beside what each is.
#[derive(Default)]
struct Containers {
    /// Those whose other members earlier updates added, so that the one that wrote them last
    /// registered nothing but a store or a timestamp in them.
    set_apart: BTreeSet<u32>,
    /// Whether the catalog is one of them and declares a developer extension more.
    declares: bool,
}

/// What a page, a form or a catalog came to register, and what it no longer does.
#[derive(Default)]
struct Registered {
    /// The members of a page's `/Annots`.
    annotations: Members,
    /// The members of the form's `/Fields`.
    fields: Members,
    /// Whether the catalog gained its document security store, or names another.
    store: bool,
    /// Whether the form's `/SigFlags` moved, and whether they only gained what a signature gives them
    /// ([`gains_a_signatures_flags`]).
    flags: Option<bool>,
    /// The metadata stream the catalog now names, where that is another than it named and says a
    /// new date and nothing else.
    dated: Option<u32>,
    /// Whether the catalog declares a developer extension more ([`declared::only_gains`]).
    declares: bool,
    /// Whether the form's `/XFA` array gained the data of what was filled in ([`data::GivenData`]).
    data: bool,
}

/// Which members two states of one array disagree about.
#[derive(Clone, Default)]
struct Members {
    /// Those only the current state names.
    gained: BTreeSet<ObjectId>,
    /// Those only the signed state named.
    lost: BTreeSet<ObjectId>,
}

impl Members {
    /// Adds what `now` gained and lost beside `was`, or `None` where the members both have are
    /// in another order or named another number of times, or one is gained more than once.
    fn between(&mut self, was: &[ObjectId], now: &[ObjectId]) -> Option<()> {
        let (held, holds): (BTreeSet<ObjectId>, BTreeSet<ObjectId>) =
            (was.iter().copied().collect(), now.iter().copied().collect());
        let both = |member: &&ObjectId| {
            steps::step();
            held.contains(member) && holds.contains(member)
        };
        if !was.iter().filter(both).eq(now.iter().filter(both)) {
            return None;
        }
        // A member gained twice is shown twice, and no more is known of it than of one gained once.
        let gained = now.iter().filter(|member| !held.contains(member)).count();
        if gained != holds.difference(&held).count() {
            return None;
        }
        self.gained.extend(holds.difference(&held));
        self.lost.extend(held.difference(&holds));
        Some(())
    }
}

impl Evidence<'_> {
    /// The objects the array `key` of `dict` names, or none where the entry is absent;
    /// `None` where it is no array, where a member is not an indirect object, and where no more
    /// is left to read.
    fn members(&self, document: &Document, dict: &Dictionary, key: &str) -> Option<Vec<ObjectId>> {
        match document.get_key(dict, key) {
            Object::Null => Some(Vec::new()),
            array => self.all_references(&array),
        }
    }

    /// The objects an array names, where it is one of nothing else.
    ///
    /// By both numbers (§7.3.10): an array that keeps a member's object number and states another
    /// generation has lost that member.
    fn all_references(&self, object: &Object) -> Option<Vec<ObjectId>> {
        let array = object.as_array()?;
        if !self.allowance.members(array.len()) {
            return None;
        }
        array.iter().map(Object::as_reference).collect()
    }

    /// The page, form or catalog that names added object `number`, an array of nothing but
    /// references, as its annotations or its fields, where nothing else does.
    fn holder_of_a_new_array(&self, number: u32) -> Option<u32> {
        if self.ways(number).is_some()
            || self.named.elsewhere.contains(&number)
            || self.named.in_the_store.contains(&number)
            || self.named.properties.contains(&number)
            || !matches!(self.after(number), Object::Array(_))
        {
            return None;
        }
        *self.named.arrays.get(&number)?
    }

    /// The members of Table 30's `/Kids`, every one of them and in their order, references or not;
    /// `None` where no more is left to read.
    fn kids(&self, document: &Document, node: &Dictionary) -> Option<Vec<Object>> {
        let kids = document.get_key(node, "Kids");
        let kids = kids.as_array().unwrap_or_default();
        let entries = kids
            .iter()
            .fold(0_usize, |sum, kid| sum.saturating_add(entries_in(kid)));
        self.allowance.members(entries).then(|| kids.to_vec())
    }
}

/// What changed object `number` came to register, where that is all that changed in it.
///
/// Each entry counts only in the dictionary the standard gives it to: a resource may be named
/// `/DSS` or `/Annots`, and an action names `/Fields` too (ADR 9961).
fn registered(evidence: &Evidence<'_>, number: u32) -> Option<Registered> {
    let (signed, current) = (evidence.signed, evidence.current);
    let (before, after) = (evidence.before(number), evidence.after(number));
    let mut found = Registered::default();
    if let (Object::Array(_), Object::Array(_)) = (&before, &after) {
        let ways = evidence.ways(number).filter(|ways| ways.only_listed())?;
        let moved = match (ways.annots, ways.fields) {
            (true, false) => &mut found.annotations,
            (false, true) => &mut found.fields,
            _ => return None,
        };
        moved.between(
            &evidence.all_references(&before)?,
            &evidence.all_references(&after)?,
        )?;
        return Some(found);
    }
    let (Object::Dictionary(was), Object::Dictionary(now)) = (&before, &after) else {
        return None;
    };
    let fields = |was: &Dictionary, now: &Dictionary| {
        Some((
            evidence.members(signed, was, "Fields")?,
            evidence.members(current, now, "Fields")?,
        ))
    };
    let is_the_form = evidence.is_the_form(number);
    let is_the_catalog = evidence.is_the_catalog(number);
    for key in changed_keys(was, now) {
        match key.as_slice() {
            b"Annots" if evidence.is_a_page(number) => found.annotations.between(
                &evidence.members(signed, was, "Annots")?,
                &evidence.members(current, now, "Annots")?,
            )?,
            b"Fields" if is_the_form => {
                let (was, now) = fields(was, now)?;
                found.fields.between(&was, &now)?;
            }
            b"SigFlags" if is_the_form => {
                found.flags = Some(gains_a_signatures_flags((signed, was), (current, now)));
            }
            b"XFA" if is_the_form && evidence.gives_the_form_data() => found.data = true,
            b"DSS" if is_the_catalog && now.get("DSS").is_some() => found.store = true,
            b"Metadata" if is_the_catalog && evidence.dates.metadata.is_some() => {
                found.dated = evidence.dates.metadata;
            }
            b"Extensions"
                if is_the_catalog
                    && declared::only_gains(was.get("Extensions"), now.get("Extensions")) =>
            {
                found.declares = true;
            }
            // The interactive form dictionary written inside the catalog, held to the same two
            // entries.
            b"AcroForm" if is_the_catalog => {
                let (was, now) = (
                    signed.get_key(was, "AcroForm"),
                    current.get_key(now, "AcroForm"),
                );
                let (was, now) = (was.as_dict()?, now.as_dict()?);
                for inner in changed_keys(was, now) {
                    match inner.as_slice() {
                        b"Fields" => {
                            let (was, now) = fields(was, now)?;
                            found.fields.between(&was, &now)?;
                        }
                        b"SigFlags" => {
                            found.flags =
                                Some(gains_a_signatures_flags((signed, was), (current, now)));
                        }
                        b"XFA" if evidence.gives_the_form_data() => found.data = true,
                        _ => return None,
                    }
                }
            }
            _ => return None,
        }
    }
    Some(found)
}

/// Whether the form's `/SigFlags` gained Table 225's `SignaturesExist` or `AppendOnly`, bits 1 and 2,
/// and lost nothing and gained nothing else.
///
/// An update that signs sets them. One that clears the second takes away the warning that the
/// document "contains signatures that may be invalidated if the PDF file is saved (written) in a way
/// that alters its previous contents", which no signature asks for (ADR 10437).
fn gains_a_signatures_flags(was: (&Document, &Dictionary), now: (&Document, &Dictionary)) -> bool {
    const OF_A_SIGNATURE: i64 = 1 | 1 << 1;
    let flags =
        |(document, form): (&Document, &Dictionary)| match document.get_key(form, "SigFlags") {
            Object::Null => Some(0),
            flags => flags.as_integer(),
        };
    flags(was)
        .zip(flags(now))
        .is_some_and(|(was, now)| was & now == was && (was ^ now) & !OF_A_SIGNATURE == 0)
}

/// Whether an update applied a signature, as the form's `/Fields` or a page's `/Annots` hold one.
fn signs(claims: &Claims) -> bool {
    claims
        .objects()
        .any(|(_, claim)| claim.kind == Kind::Signing && claim.stands == Stands::InAList)
}

impl Registered {
    /// Whether the form's `/SigFlags` moved and nothing else did.
    fn is_the_flags_alone(&self) -> bool {
        let Self {
            annotations,
            fields,
            store,
            data,
            flags,
            dated,
            declares,
        } = self;
        flags.is_some()
            && [annotations, fields]
                .iter()
                .all(|members| members.gained.is_empty() && members.lost.is_empty())
            && !store
            && !data
            && dated.is_none()
            && !declares
    }

    /// Whether the form's `/SigFlags` stand, or moved as they do with a signature or a time-stamp in a
    /// field: the flags describe the signature fields (Table 225).
    fn accounts_for_the_flags(&self, evidence: &Evidence<'_>, claims: &Claims) -> bool {
        self.flags.is_none_or(|only_gained| {
            only_gained && (signs(claims) || !evidence.timestamps.fields.is_empty())
        })
    }

    /// The operation that covers all of it: [`Kind::ValidationMaterial`] where every member gained
    /// is a timestamp's field, [`Kind::Signing`] where each of the others signs, and
    /// [`Kind::Annotation`] where each of the rest, gained or lost, is an annotation.
    fn kind(&self, evidence: &Evidence<'_>, claims: &Claims) -> Option<Kind> {
        if self.data {
            return self.kind_beside_the_data(evidence, claims);
        }
        if !self.fields.lost.is_empty() {
            return None;
        }
        if !self.accounts_for_the_flags(evidence, claims) {
            return None;
        }
        let gains = || self.annotations.gained.iter().chain(&self.fields.gained);
        if gains().next().is_none() && self.annotations.lost.is_empty() {
            return if self.flags.is_some() && signs(claims) && !self.store {
                Some(Kind::Signing)
            } else if self.dated.is_some() {
                Some(Kind::ModificationDate)
            } else {
                (self.store || self.declares || self.flags.is_some())
                    .then_some(Kind::ValidationMaterial)
            };
        }
        let stamps = |member: &ObjectId| evidence.timestamps.fields.contains(&member.number);
        if self.annotations.lost.is_empty() && gains().all(stamps) {
            return Some(if self.dated.is_some() {
                Kind::ModificationDate
            } else {
                Kind::ValidationMaterial
            });
        }
        let current = evidence.current;
        // A signature's dictionary is a value and is signing too, but it is not what these arrays
        // hold.
        let signs = |member: &ObjectId| {
            stamps(member)
                || (claims.kind(member.number) == Some(Kind::Signing)
                    && matches!(
                        evidence.after(member.number),
                        Object::Dictionary(dict) if field_type(current, &dict).is_some()
                    ))
        };
        // A member neither state changed — an existing annotation newly listed, or one dropped from
        // the array and left in the file — is what it says it is where it stands.
        // A field is the form's wherever the update left it: taken off its page it is filled in no
        // more, and shows no more what it was filled in with.
        let was_a_field = |number: u32| {
            evidence.buckets.get(&number) != Some(&Bucket::Added)
                && matches!(
                    evidence.before(number),
                    Object::Dictionary(dict) if field_type(evidence.signed, &dict).is_some()
                )
        };
        let is_an_annotation = |member: &ObjectId| match claims.kind(member.number) {
            Some(Kind::Annotation) => !was_a_field(member.number),
            None | Some(Kind::RestatedUnchanged) => {
                !evidence.is_drawn(member.number)
                    && matches!(
                        evidence.before(member.number),
                        Object::Dictionary(dict)
                            if is_annotation(&dict)
                                && field_type(evidence.signed, &dict).is_none()
                    )
            }
            _ => false,
        };
        if !self.fields.gained.iter().all(signs) {
            return None;
        }
        let (gained, lost) = (&self.annotations.gained, &self.annotations.lost);
        // One that was on a page is on another now, or on both.
        if gained
            .iter()
            .any(|member| signs(member) && evidence.stood_on_a_page(member.number))
        {
            return None;
        }
        if lost.is_empty() && gained.iter().all(signs) {
            Some(Kind::Signing)
        } else if gained
            .iter()
            .all(|member| signs(member) || is_an_annotation(member))
            && lost.iter().all(is_an_annotation)
        {
            Some(Kind::Annotation)
        } else {
            None
        }
    }

    /// What a page did in Table 258's words where its `/Annots` alone moved: what each member it
    /// gained or lost did, if they all did one thing. Creating an annotation places it on a page.
    fn exercise(&self, claims: &Claims) -> Option<Exercise> {
        if self.store || self.data || self.flags.is_some() || !self.fields.gained.is_empty() {
            return None;
        }
        let all = |members: &BTreeSet<ObjectId>, did: Exercise| {
            members.iter().all(|member| {
                claims
                    .object(member.number)
                    .is_some_and(|claim| claim.exercise == did)
            })
        };
        let created = Exercise::Did(Operation::AnnotationCreated);
        let deleted = Exercise::Did(Operation::AnnotationDeleted);
        let (gained, lost) = (&self.annotations.gained, &self.annotations.lost);
        if lost.is_empty() && !gained.is_empty() && all(gained, created) {
            Some(created)
        } else if gained.is_empty() && !lost.is_empty() && all(lost, deleted) {
            Some(deleted)
        } else {
            None
        }
    }

    /// Whether the update that defines container `number` added to it nothing but a store and
    /// timestamps, each other member having come with an update before it.
    ///
    /// The comparison is with the signed revision and an object belongs to the last update that
    /// wrote it, so an array holds what every update registered in it. Such a member is judged in
    /// its own update. One taken away, and one that no update wrote, are judged nowhere but here.
    fn is_set_apart(&self, evidence: &Evidence<'_>, number: u32, claims: &Claims) -> bool {
        let update = |number| update_of(evidence.current, number, evidence.tables);
        let Some(own) = update(number) else {
            return false;
        };
        let came_before = |member: &ObjectId| {
            claims
                .kind(member.number)
                .is_some_and(|kind| matches!(kind, Kind::Signing | Kind::Annotation))
                && update(member.number).is_some_and(|other| other < own)
        };
        !self.data
            && self
                .dated
                .is_none_or(|stream| update(stream).is_some_and(|other| other < own))
            && self.annotations.lost.is_empty()
            && self
                .annotations
                .gained
                .iter()
                .chain(&self.fields.gained)
                .all(|member| {
                    evidence.timestamps.fields.contains(&member.number) || came_before(member)
                })
    }
}

/// Table 226's `/FT`, followed up the `/Parent` chain because the entry is inheritable.
pub(crate) fn field_type(document: &Document, dict: &Dictionary) -> Option<String> {
    let mut here = dict.clone();
    for _ in 0..MAX_FIELD_ANCESTRY {
        if let Some(field) = name(&here, "FT") {
            return Some(field);
        }
        let parent = document.get_key(&here, "Parent");
        here = parent.as_dict()?.clone();
    }
    None
}

/// Whether `value` may be the value of a field other than a signature field: a name (§12.7.5.2), a
/// text string or stream (§12.7.5.3), an array of them (§12.7.5.4), or none. A dictionary is the
/// value of a signature field alone (§12.7.5.5), and an update that writes one here did not fill
/// the field in.
fn can_be_a_value(document: &Document, value: &Object) -> bool {
    match value {
        Object::Dictionary(_) => false,
        Object::Array(members) => members.iter().all(|member| {
            steps::step();
            !matches!(
                document.resolve(member),
                Object::Dictionary(_) | Object::Array(_) | Object::Stream(_)
            )
        }),
        _ => true,
    }
}

/// Whether the entry `key` of the signature field `dict`, holding `value`, says nothing but what its
/// signature says.
///
/// `/DV` (Table 226) is "The default value to which the field reverts when a reset-form action is
/// executed", so it goes with the signature where it is the field's own `/V`, which each caller has found
/// to be a new signature: a reset then leaves the field as it was signed, and with any other value it
/// puts something there that nobody signed by (ADR 10594).
///
/// An entry that no table gives the field or its widget may stand in any dictionary (§7.3.7), and is
/// there "to enable PDF processors to change behaviour based on such data" (Annex E.1). One that holds
/// something is therefore a statement this comparison cannot read, and is refused; an empty string is no
/// data to act on (ADR 10595).
fn goes_with_the_signature(dict: &Dictionary, key: &[u8], value: &Object) -> bool {
    if key == b"DV" {
        return same_value(dict.get("V"), Some(value));
    }
    matches!(value, Object::String(text) if text.is_empty()) && !named_in(&OF_A_TABLE, key)
}

/// Whether a signature field that waited as `was` is `now` signed and nothing else, `moved` being the
/// entries that differ: it holds what a fill writes, may be locked, and gained beside them only what
/// goes with its signature ([`goes_with_the_signature`]) or a `/DR`, whose names are asked as the
/// seal's. An entry that it stated before is not gained.
fn is_signed_alone(was: &Dictionary, now: &Dictionary, moved: &BTreeSet<Vec<u8>>) -> bool {
    let stated = |dict: &Dictionary, key: &[u8]| {
        let mut entries = dict.iter();
        entries
            .find(|(stated, _)| stated.as_bytes() == key)
            .map(|(_, value)| value.clone())
    };
    let is_gained = |key: &[u8]| {
        stated(was, key).is_none()
            && stated(now, key)
                .is_some_and(|value| key == b"DR" || goes_with_the_signature(now, key, &value))
    };
    only_locks(was, now)
        && moved
            .iter()
            .all(|key| named_in(&FILLING_WRITES, key) || key == b"F" || is_gained(key))
}

/// Whether the flags of `now` are those of `was` with none but Table 167's Print, Locked and
/// `LockedContents` added: the seal of a field that is signed is printed and stays where it is, and
/// is seen no more and no less than it was.
fn only_locks(was: &Dictionary, now: &Dictionary) -> bool {
    const PRINT_AND_LOCKED: i64 = (1 << 2) | (1 << 7) | (1 << 9);
    let flags = |dict: &Dictionary| match dict.get("F") {
        None | Some(Object::Null) => Some(0),
        Some(flags) => flags.as_integer(),
    };
    flags(was)
        .zip(flags(now))
        .is_some_and(|(was, now)| was & now == was && (was ^ now) & !PRINT_AND_LOCKED == 0)
}

/// Whether a dictionary of `document` states Table 31's `/Type`, itself or by an object of its own.
fn says_it_is_a_page(document: &Document, dict: &Dictionary) -> bool {
    matches!(document.get_key(dict, "Type"), Object::Name(kind) if kind.as_bytes() == b"Page")
}

/// Whether a dictionary is Table 166's annotation.
///
/// `/Type` is optional there — "if present, shall be Annot for an annotation dictionary" — so the
/// test is the two entries the table marks required instead: `/Subtype`, "The type of annotation
/// that this dictionary describes", and `/Rect`, "The annotation rectangle , defining the location
/// of the annotation on the page in default user space units."
fn is_annotation(dict: &Dictionary) -> bool {
    name(dict, "Type").as_deref() == Some("Annot")
        || (dict.get("Subtype").is_some() && dict.get("Rect").is_some())
}

/// Whether a dictionary is an annotation of another type than the one a field may be merged with.
///
/// ISO 32000-2 §12.5.6.19 merges a field with a widget annotation and with no other. A stamp or a
/// square that states `/FT` shows what a stamp or a square shows, and changing or placing one is
/// neither filling in a form nor signing. A `/Subtype` that is no name says nothing this can read,
/// and is not taken for `Widget`.
fn is_another_annotation(dict: &Dictionary) -> bool {
    dict.get("Subtype").is_some() && name(dict, "Subtype").as_deref() != Some("Widget")
}

/// The keys whose values two states of one dictionary disagree about, either side missing.
fn changed_keys(before: &Dictionary, after: &Dictionary) -> BTreeSet<Vec<u8>> {
    let mut moved = BTreeSet::new();
    for (key, value) in before.iter() {
        if !same_value(after.get_by_name(key), Some(value)) {
            moved.insert(key.as_bytes().to_vec());
        }
    }
    for (key, value) in after.iter() {
        if !same_value(before.get_by_name(key), Some(value)) {
            moved.insert(key.as_bytes().to_vec());
        }
    }
    moved
}

/// Whether an update rewrote an object without changing what it says.
///
/// A stream is compared over its data as well as its dictionary, and a stream whose data could
/// not be decrypted is never restated: [`pdf_syntax::Stream::decryption_failed`] leaves the data
/// empty rather than wrong, and two empties are not evidence of anything.
fn restated(before: &Object, after: &Object) -> bool {
    match (before, after) {
        (Object::Stream(before), Object::Stream(after))
            if before.decryption_failed || after.decryption_failed =>
        {
            false
        }
        (before, after) => reading::same_object(before, after),
    }
}

/// Whether two entries are the same **value**, which for a number is not the same as the same
/// writing of it.
///
/// §7.3.3 is explicit that one number has two written forms:
///
/// > A real number shall not be present when an integer is expected. Wherever a real number is
/// > expected, an integer may be used instead. For example, it is not necessary to write the
/// > number 1.0 in real format; the integer 1 is sufficient.
///
/// So an update that rewrites `396.0` as `396` has changed how the file is written and not what
/// it says, and a comparison that called that a modified annotation would be reporting its own
/// parser. **`prefilled_f1040.pdf` is exactly that file**: of the eight widgets its updates
/// rewrite, one has a rectangle that differs only in this and seven have rectangles that really
/// moved, and the difference decides whether each is a filled field or a modified annotation.
fn same_value(before: Option<&Object>, after: Option<&Object>) -> bool {
    steps::step();
    match (before, after) {
        (Some(Object::Integer(before)), Some(Object::Real(after)))
        | (Some(Object::Real(after)), Some(Object::Integer(before))) => {
            // Exact, not tolerant: an integer PDF can write is one an f64 holds without loss, so
            // this asks whether the two name one number and never whether they are close.
            #[expect(
                clippy::cast_precision_loss,
                reason = "a number too large for f64 to hold exactly is one no `Real` beside \
                          it can equal either"
            )]
            let widened = *before as f64;
            #[expect(
                clippy::float_cmp,
                reason = "the question is whether two writings name one number, which a margin \
                          of error would answer with a different question"
            )]
            let same = widened == *after;
            same
        }
        (Some(Object::Array(before)), Some(Object::Array(after))) => {
            before.len() == after.len()
                && before
                    .iter()
                    .zip(after.iter())
                    .all(|(before, after)| same_value(Some(before), Some(after)))
        }
        (Some(Object::Dictionary(before)), Some(Object::Dictionary(after))) => {
            before.len() == after.len()
                && before
                    .iter()
                    .all(|(key, value)| same_value(after.get_by_name(key), Some(value)))
        }
        (before, after) => before == after,
    }
}

/// The entries `object` holds, at every depth it is written to; a reference is one.
fn entries_in(object: &Object) -> usize {
    steps::step();
    let below: usize = match object {
        Object::Array(array) => array.iter().map(entries_in).sum(),
        Object::Dictionary(dict) => dict.iter().map(|(_, value)| entries_in(value)).sum(),
        Object::Stream(stream) => stream.dict.iter().map(|(_, value)| entries_in(value)).sum(),
        _ => 0,
    };
    below.saturating_add(1)
}

/// Whether a key's bytes are one of a list of names this source spells out.
fn named_in(names: &[&str], key: &[u8]) -> bool {
    names.iter().any(|name| name.as_bytes() == key)
}

/// A dictionary's name-valued entry, as text where the name is one.
fn name(dict: &Dictionary, key: &str) -> Option<String> {
    match dict.get(key) {
        Some(Object::Name(name)) => name.as_str().map(str::to_owned),
        _ => None,
    }
}

/// The dictionary an object carries, a stream's own included.
fn dictionary_of(object: &Object) -> Option<Dictionary> {
    match object {
        Object::Dictionary(dict) => Some(dict.clone()),
        Object::Stream(stream) => Some(stream.dict.clone()),
        _ => None,
    }
}

/// What `level` says about a change of `kind` in an update with this `disposition`.
///
/// The order of the tests is the argument. An update Table 257 disregards is not a change at all,
/// whatever its objects are; an object no table places has not been shown to have changed, so it
/// is refused rather than ranked; an update whose carve-out could not be decided takes its whole
/// contents with it. Only then does the level's own vocabulary apply — and **level 1 needs none
/// of it**, because "\[n]o changes to the document shall be permitted" ranks an unclassified
/// change as surely as a classified one.
fn verdict(level: Modification, kind: Kind, disposition: Disposition) -> Verdict {
    if disposition == Disposition::Disregarded {
        return Verdict::Disregarded;
    }
    if matches!(kind, Kind::Unplaceable | Kind::DeclarationNotFollowed)
        || disposition == Disposition::Mixed
    {
        return Verdict::Unrankable;
    }
    if matches!(
        kind,
        Kind::CrossReferenceStream
            | Kind::ObjectStream
            | Kind::OutsideTheDocument
            | Kind::RestatedUnchanged
    ) {
        return Verdict::Permitted;
    }
    match level {
        // "1 No changes to the document shall be permitted; any change to the document shall
        // invalidate the signature." Nothing is left to classify.
        Modification::None => Verdict::NotPermitted,
        // "2 Permitted changes shall be filling in forms, instantiating page templates, and
        // signing; other changes shall invalidate the signature."
        Modification::FormFilling => match kind {
            Kind::FieldFilledIn
            | Kind::FieldDrawnAgain
            | Kind::Signing
            | Kind::FieldAppearance
            | Kind::TemplateInstantiated
            | Kind::ModificationDate => Verdict::Permitted,
            Kind::Annotation
            | Kind::AnnotationAppearance
            | Kind::SignatureUndone
            | Kind::UnsignedSignatureField
            | Kind::SignatureAtTwoPlaces
            | Kind::SignatureFlags
            | Kind::Unclassified => Verdict::NotPermitted,
            _ => Verdict::Unrankable,
        },
        // "3 Permitted changes shall be the same as for 2, as well as annotation creation,
        // deletion, and modification; other changes shall invalidate the signature."
        Modification::FormFillingAndAnnotation => match kind {
            Kind::FieldFilledIn
            | Kind::FieldDrawnAgain
            | Kind::Signing
            | Kind::FieldAppearance
            | Kind::TemplateInstantiated
            | Kind::Annotation
            | Kind::AnnotationAppearance
            | Kind::ModificationDate => Verdict::Permitted,
            // **Table 257's lists are closed**: "other changes shall invalidate the signature".
            // A change this reader named as none of the operations either level lists is one the
            // level does not permit, not one it could not rank (review 2319 G05, ADR 3938). A
            // replaced catalog stays unranked: the replacement may restate the same document,
            // and this reader does not resolve a whole catalog to an operation.
            Kind::SignatureUndone
            | Kind::UnsignedSignatureField
            | Kind::SignatureAtTwoPlaces
            | Kind::SignatureFlags
            | Kind::Unclassified => Verdict::NotPermitted,
            _ => Verdict::Unrankable,
        },
        // Table 257 states three values and a default of 2. A `/P` that is none of them is an
        // author's statement this reader cannot read, and guessing which way it leans is exactly
        // the lenient default this module refuses.
        Modification::Unknown(_) => Verdict::Unrankable,
    }
}

#[cfg(test)]
mod tests {
    #[path = "every_change_is_permitted_or_reported.rs"]
    mod every_change_is_permitted_or_reported;
    #[path = "field_mdp_signed_name_spec_audit.rs"]
    mod field_mdp_signed_name_spec_audit;
    #[path = "what_a_change_costs.rs"]
    mod what_a_change_costs;
    #[path = "what_a_change_was.rs"]
    mod what_a_change_was;
    #[path = "what_a_lock_covers.rs"]
    mod what_a_lock_covers;
    #[path = "what_a_save_leaves_out.rs"]
    mod what_a_save_leaves_out;
    #[path = "what_a_save_says_besides.rs"]
    mod what_a_save_says_besides;
    #[path = "what_a_signature_brings.rs"]
    mod what_a_signature_brings;
    #[path = "what_an_added_object_needs.rs"]
    mod what_an_added_object_needs;
    #[path = "what_an_added_page_is.rs"]
    mod what_an_added_page_is;
    #[path = "what_an_update_adds.rs"]
    mod what_an_update_adds;
    #[path = "what_goes_with_an_annotation.rs"]
    mod what_goes_with_an_annotation;
    #[path = "what_people_do_to_a_signed_file.rs"]
    mod what_people_do_to_a_signed_file;
    #[path = "what_reads_otherwise.rs"]
    mod what_reads_otherwise;
    #[path = "what_the_document_leads_to.rs"]
    mod what_the_document_leads_to;

    use std::fmt::Write as _;

    use pdf_syntax::Document;

    use super::{
        Comparison, Exercise, Exercised, FieldJudgement, Judgement, NotComparable, NotScoped,
        RIGHTS_NOT_RECOGNISED, Ranked, RightVerdict, RightsJudgement, ScopedTo,
    };
    use crate::signature::{
        FieldMdp, FieldSelection, Modification, Operation, Signature, signatures,
    };

    /// The signature object every fixture here carries, with a `/ByteRange` to be filled in.
    ///
    /// Written at a fixed width so that the four numbers can be patched in place once the file
    /// is assembled and its own offsets are known — which is what a producer does, and the only
    /// way a fixture's range can name its own bytes rather than a guess.
    const SIGNATURE: &str = "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                             /ByteRange [0000000000 0000000000 0000000000 0000000000] \
                             /Contents <00112233445566778899aabbccddeeff> >>";

    /// The catalog every fixture here carries, unless a test states its own.
    const CATALOG: &str = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                           /AcroForm << /Fields [5 0 R] /SigFlags 3 >> >>";

    /// A one-revision document ending at `%%EOF`, with the signature's range naming its own bytes.
    ///
    /// Object 1 is the catalog, 2 the page tree, 3 a page and 4 the signature; a caller adds more
    /// after those.
    fn signed_file(extra: &[&str]) -> Vec<u8> {
        signed_file_under(CATALOG, extra)
    }

    /// The same, with the catalog spelled out — for a fixture that needs a `/Names` tree in it.
    fn signed_file_under(catalog: &str, extra: &[&str]) -> Vec<u8> {
        signed_file_over(
            catalog,
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            SIGNATURE,
            extra,
        )
    }

    /// The same again, with the page tree node and the signature spelled out — for a fixture that
    /// needs a second page, or transform parameters of its own.
    fn signed_file_over(catalog: &str, pages: &str, signature: &str, extra: &[&str]) -> Vec<u8> {
        let mut objects = vec![
            catalog,
            pages,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
            signature,
            "<< /FT /Sig /T (Signature1) /V 4 0 R /Subtype /Widget >>",
        ];
        objects.extend_from_slice(extra);
        signed_objects(&objects, "")
    }

    /// `objects`, numbered from 1 with the signature at 4, under a trailer stating `trailer` too.
    fn signed_objects(objects: &[&str], trailer: &str) -> Vec<u8> {
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
        }
        let xref_at = out.len();
        let size = objects.len().saturating_add(1);
        let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {size} /Root 1 0 R {trailer} >>\nstartxref\n{xref_at}\n%%EOF\n"
        );
        let mut bytes = out.into_bytes();
        fill_in_the_range(&mut bytes);
        bytes
    }

    /// Rewrites the placeholder `/ByteRange` so that it names this file with the value's hole in it.
    fn fill_in_the_range(bytes: &mut Vec<u8>) {
        let text = String::from_utf8(bytes.clone()).expect("the fixture is ASCII");
        let value = text.find("/Contents <").expect("a signature value");
        let start = value.saturating_add("/Contents ".len());
        let end = text[start..]
            .find('>')
            .map(|at| start.saturating_add(at).saturating_add(1))
            .expect("a closing delimiter");
        let range = text.find("/ByteRange [").expect("a placeholder range");
        let at = range.saturating_add("/ByteRange [".len());
        let filled = format!(
            "{:010} {:010} {:010} {:010}",
            0,
            start,
            end,
            text.len().saturating_sub(end)
        );
        bytes.splice(at..at.saturating_add(filled.len()), filled.into_bytes());
    }

    /// Appends §7.5.6's incremental update: the objects given, a section naming them, a trailer.
    ///
    /// `freed` are object numbers the update deletes, which §7.5.6 does by cross-reference entry
    /// rather than by removing bytes.
    fn update(bytes: &mut Vec<u8>, objects: &[(u32, &str)], freed: &[u32], root: u32) {
        update_under(bytes, objects, freed, root, "");
    }

    /// [`update`], its trailer stating `trailer` as well.
    fn update_under(
        bytes: &mut Vec<u8>,
        objects: &[(u32, &str)],
        freed: &[u32],
        root: u32,
        trailer: &str,
    ) {
        let previous = String::from_utf8(bytes.clone())
            .expect("the fixture is ASCII")
            .rfind("startxref\n")
            .map(|at| {
                let tail = &String::from_utf8(bytes.clone()).expect("ascii")[at..];
                tail.lines()
                    .nth(1)
                    .and_then(|line| line.trim().parse::<usize>().ok())
                    .expect("the previous section's offset")
            })
            .expect("a previous section");

        let mut out = String::new();
        let mut placed = Vec::new();
        let mut highest = 0;
        for (number, body) in objects {
            placed.push((*number, bytes.len().saturating_add(out.len())));
            highest = highest.max(*number);
            let _ = write!(out, "{number} 0 obj\n{body}\nendobj\n");
        }
        for number in freed {
            highest = highest.max(*number);
        }
        let xref_at = bytes.len().saturating_add(out.len());
        out.push_str("xref\n");
        for (number, offset) in &placed {
            let _ = write!(out, "{number} 1\n{offset:010} 00000 n \n");
        }
        for number in freed {
            let _ = write!(out, "{number} 1\n0000000000 00001 f \n");
        }
        let size = usize::try_from(highest).unwrap_or(0).saturating_add(1);
        let _ = write!(
            out,
            "trailer\n<< /Size {size} /Root {root} 0 R /Prev {previous} {trailer} >>\n\
             startxref\n{xref_at}\n%%EOF\n"
        );
        bytes.extend_from_slice(out.as_bytes());
    }

    /// The one signature every fixture here carries.
    fn only_signature(document: &Document) -> Signature {
        let found = signatures(document);
        let [signature] = found.as_slice() else {
            panic!("one signature, got {found:?}");
        };
        signature.clone()
    }

    /// A file nobody touched after signing has no change to rank, and the prefix *is* the file.
    ///
    /// The control the next test needs (trap 13): a comparison that reported a difference here
    /// would be reporting its own reconstruction, because the two states are the same bytes.
    #[test]
    fn a_document_unchanged_since_signing_has_no_change_to_rank() {
        let bytes = signed_file(&[]);
        let length = bytes.len();
        let document = Document::open(bytes).expect("a valid file");
        let comparison =
            Comparison::of(&only_signature(&document), &document).expect("two comparable states");

        assert_eq!(comparison.end(), u64::try_from(length).expect("small"));
        assert_eq!(comparison.updates_after(), 0);
        assert!(
            comparison.changes().is_empty(),
            "{:?}",
            comparison.changes()
        );
        assert_eq!(
            comparison.against(Modification::FormFilling),
            Judgement::NoChangeToRank
        );
    }

    /// Every object an incremental update touches is named, by number and by what happened to it.
    ///
    /// The defect this is calibrated against is the one §12.8.2.2.2 exists to catch: bytes
    /// appended after a certification signature that change what the document says. The update
    /// plants one of each — an object added, one redefined, one deleted — and each has to come
    /// back in its own bucket, because Table 257's levels rank those three differently.
    #[test]
    fn an_update_after_signing_names_what_it_added_redefined_and_removed() {
        let mut bytes = signed_file(&["<< /Spare true >>"]);
        let signed_length = bytes.len();
        update(
            &mut bytes,
            &[
                (
                    3,
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 20 20] /Added 7 0 R >>",
                ),
                (7, "<< /Added true >>"),
            ],
            &[6],
            1,
        );
        let document = Document::open(bytes).expect("a valid file");
        let comparison =
            Comparison::of(&only_signature(&document), &document).expect("two comparable states");

        assert_eq!(
            comparison.end(),
            u64::try_from(signed_length).expect("small")
        );
        assert_eq!(comparison.updates_after(), 1);
        let changes = comparison.changes();
        assert_eq!(changes.added.named(), [7], "{changes:?}");
        assert_eq!(changes.redefined.named(), [3], "{changes:?}");
        assert_eq!(changes.removed.named(), [6], "{changes:?}");
        assert!(changes.unplaceable.is_empty(), "{changes:?}");
        assert!(!changes.catalog_moved, "{changes:?}");
        // Table 257's level 1 needs no classification at all: "any change to the document shall
        // invalidate the signature", and three objects changed. The two other levels are the
        // tests below, which is where the kinds have to be told apart.
        assert_eq!(
            comparison.against(Modification::None),
            Judgement::NotPermitted {
                level: Modification::None,
                objects: 3,
            }
        );
    }

    /// A trailer pointing at another catalog is a change no object count would show.
    ///
    /// The whole document hangs off Table 15's `/Root`, and an update may replace it with an
    /// object the signed revision already held — no object added, none redefined, and a different
    /// document.
    #[test]
    fn a_catalog_replaced_after_signing_is_a_change_of_its_own() {
        let mut bytes =
            signed_file(
                &["<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
             /AcroForm << /Fields [5 0 R] /SigFlags 3 >> >>"],
            );
        update(&mut bytes, &[], &[], 6);
        let document = Document::open(bytes).expect("a valid file");
        let comparison =
            Comparison::of(&only_signature(&document), &document).expect("two comparable states");

        let changes = comparison.changes();
        assert!(changes.added.is_empty(), "{changes:?}");
        assert!(changes.redefined.is_empty(), "{changes:?}");
        assert!(changes.removed.is_empty(), "{changes:?}");
        assert!(changes.catalog_moved, "{changes:?}");
        assert!(!changes.is_empty(), "{changes:?}");
        // Refused rather than ranked: replacing the catalog is none of Table 257's operations
        // and is not thereby one of the changes it forbids either — the table ranks *what* was
        // done, and this reader does not resolve a whole catalog to an operation.
        assert_eq!(
            comparison.against(Modification::FormFillingAndAnnotation),
            Judgement::NotClassified {
                level: Modification::FormFillingAndAnnotation,
                objects: 1,
            }
        );
        // Level 1 needs no such resolution, and says so.
        assert_eq!(
            comparison.against(Modification::None),
            Judgement::NotPermitted {
                level: Modification::None,
                objects: 1,
            }
        );
    }

    /// An object neither state can place is counted as such, never as unchanged.
    ///
    /// The plant is a cross-reference entry naming an offset outside the revision that declared
    /// it: both tables say the same thing about object 5 and what they say is not a place in the
    /// signed prefix. Calibrated by comparison with the test above, where object 5's entry is
    /// sound and the same update produces an empty `unplaceable` — so the bucket is reached by
    /// the defect and by nothing else.
    #[test]
    fn an_object_no_table_can_place_is_counted_rather_than_assumed_unchanged() {
        let mut bytes = signed_file(&[]);
        let text = String::from_utf8(bytes.clone()).expect("ascii");
        let table = text.rfind("xref\n0 ").expect("the section");
        let entry = text[table..]
            .match_indices(" 00000 n \n")
            .nth(4)
            .map(|(at, _)| table.saturating_add(at).saturating_sub(10))
            .expect("object 5's entry");
        bytes.splice(entry..entry.saturating_add(10), b"0000999999".to_vec());
        update(&mut bytes, &[(7, "<< /Added true >>")], &[], 1);

        let document = Document::open(bytes).expect("a valid file");
        let comparison =
            Comparison::of(&only_signature(&document), &document).expect("two comparable states");
        let changes = comparison.changes();
        assert_eq!(changes.unplaceable.named(), [5], "{changes:?}");
        assert_eq!(changes.added.named(), [7], "{changes:?}");
        assert!(changes.redefined.is_empty(), "{changes:?}");
    }

    /// A text field widget the signed revision holds, for an update to fill in.
    const EMPTY_FIELD: &str = "<< /FT /Tx /T (Name) /Subtype /Widget /Type /Annot \
                               /Rect [100 200 300 220] /P 3 0 R >>";

    /// The appearance stream §12.7.4.3 has the processor construct for a filled field.
    const APPEARANCE: &str = "<< /Type /XObject /Subtype /Form /BBox [0 0 200 20] /Length 0 >>\n\
                              stream\n\nendstream";

    /// What `rank` said about each object, as text, so a failure names the object and the reason.
    fn detail(comparison: &Comparison, level: Modification) -> Vec<String> {
        comparison
            .rank(level)
            .detail
            .iter()
            .map(
                |Ranked {
                     number,
                     kind,
                     verdict,
                 }| format!("{number} {kind:?} {verdict:?}"),
            )
            .collect()
    }

    /// Filling a field in is Table 257's level 2, and is not its level 1.
    ///
    /// §12.8.2.2.2's Table 257, second of the `/P` row's three values:
    ///
    /// > 2 Permitted changes shall be filling in forms, instantiating page templates, and
    /// > signing; other changes shall invalidate the signature.
    ///
    /// The update writes what filling in writes and nothing else — `/V`, the `/AP` that Table 166
    /// requires beside it, and `/M` — so both halves of the ranking are exercised: the field
    /// itself and the appearance stream that comes with it, which is an object the signed
    /// revision never held and would be unclassifiable on its own evidence.
    #[test]
    fn a_field_filled_in_after_signing_is_what_level_two_permits() {
        let mut bytes = signed_file(&[EMPTY_FIELD]);
        update(
            &mut bytes,
            &[
                (
                    6,
                    "<< /FT /Tx /T (Name) /Subtype /Widget /Type /Annot /Rect [100 200 300 220] \
                     /P 3 0 R /V (Ada) /AP << /N 7 0 R >> /M (D:20260913120000Z) >>",
                ),
                (7, APPEARANCE),
            ],
            &[],
            1,
        );
        let document = Document::open(bytes).expect("a valid file");
        let comparison =
            Comparison::of(&only_signature(&document), &document).expect("two comparable states");

        assert_eq!(
            detail(&comparison, Modification::FormFilling),
            ["6 FieldFilledIn Permitted", "7 FieldAppearance Permitted"]
        );
        for level in [
            Modification::FormFilling,
            Modification::FormFillingAndAnnotation,
        ] {
            assert_eq!(
                comparison.against(level),
                Judgement::WithinWhatIsPermitted {
                    level,
                    objects: 2,
                    disregarded: 0,
                },
                "{level:?}"
            );
        }
        // "1 No changes to the document shall be permitted; any change to the document shall
        // invalidate the signature." The same two objects, and the opposite answer.
        assert_eq!(
            comparison.against(Modification::None),
            Judgement::NotPermitted {
                level: Modification::None,
                objects: 2,
            }
        );
    }

    /// A widget whose rectangle moved is an annotation modified, which level 2 does not permit.
    ///
    /// **The defect this is calibrated against is the one that decides a real file.** A widget
    /// annotation is an annotation whatever else it is, so a reader that ranked by object *type*
    /// would call every filled field an annotation modification and refuse level 2 outright;
    /// one that ranked by "it is a field, so it was filled in" would wave through a
    /// certification-breaking move of the annotation. The pair is this test and the one above:
    /// the same update, differing only in `/Rect`, and the answers differ with it.
    /// `prefilled_f1040.pdf` is where this is not hypothetical — six of its eight rewritten
    /// widgets move their rectangles and two do not.
    #[test]
    fn a_widget_whose_rectangle_moved_is_an_annotation_rather_than_a_filled_field() {
        let mut bytes = signed_file(&[EMPTY_FIELD]);
        update(
            &mut bytes,
            &[
                (
                    6,
                    "<< /FT /Tx /T (Name) /Subtype /Widget /Type /Annot /Rect [100 200 300 221] \
                     /P 3 0 R /V (Ada) /AP << /N 7 0 R >> /M (D:20260913120000Z) >>",
                ),
                (7, APPEARANCE),
            ],
            &[],
            1,
        );
        let document = Document::open(bytes).expect("a valid file");
        let comparison =
            Comparison::of(&only_signature(&document), &document).expect("two comparable states");

        assert_eq!(
            detail(&comparison, Modification::FormFilling),
            [
                "6 Annotation NotPermitted",
                "7 AnnotationAppearance NotPermitted"
            ]
        );
        assert_eq!(
            comparison.against(Modification::FormFilling),
            Judgement::NotPermitted {
                level: Modification::FormFilling,
                objects: 2,
            }
        );
        // "3 Permitted changes shall be the same as for 2, as well as annotation creation,
        // deletion, and modification".
        assert_eq!(
            comparison.against(Modification::FormFillingAndAnnotation),
            Judgement::WithinWhatIsPermitted {
                level: Modification::FormFillingAndAnnotation,
                objects: 2,
                disregarded: 0,
            }
        );
    }

    /// The same rectangle written the other way round is not a change, and §7.3.3 is why.
    ///
    /// > Wherever a real number is expected, an integer may be used instead. For example, it is
    /// > not necessary to write the number 1.0 in real format; the integer 1 is sufficient.
    ///
    /// So `300` and `300.0` are one number, and an update that rewrites one as the other has
    /// changed the file and not the document. The defect is the test above's answer given to
    /// this input: a reader comparing written forms would call this an annotation whose rectangle
    /// moved, and refuse a level-2 certification over a producer's formatting.
    #[test]
    fn a_number_rewritten_in_the_other_form_is_not_a_change_to_the_document() {
        let mut bytes = signed_file(&[EMPTY_FIELD]);
        update(
            &mut bytes,
            &[(
                6,
                "<< /FT /Tx /T (Name) /Subtype /Widget /Type /Annot /Rect [100.0 200 300.0 220] \
                 /P 3 0 R >>",
            )],
            &[],
            1,
        );
        let document = Document::open(bytes).expect("a valid file");
        let comparison =
            Comparison::of(&only_signature(&document), &document).expect("two comparable states");

        assert_eq!(comparison.changes().redefined.named(), [6]);
        assert_eq!(
            detail(&comparison, Modification::None),
            ["6 RestatedUnchanged Permitted"]
        );
        // Level 1 permits no change to the document, and this is not one.
        assert_eq!(
            comparison.against(Modification::None),
            Judgement::WithinWhatIsPermitted {
                level: Modification::None,
                objects: 1,
                disregarded: 0,
            }
        );
    }

    /// The page of [`signed_file`] after an update that hung annotation 6 on it.
    const PAGE_WITH_ANNOTATION_6: &str =
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [6 0 R] >>";

    /// An annotation added after signing is level 3's alone.
    ///
    /// The comment workflow Table 257 separates from the form workflow: level 2 states its
    /// permitted changes and this is not among them, so "other changes shall invalidate the
    /// signature" applies; level 3 names "annotation creation" outright.
    #[test]
    fn an_annotation_created_after_signing_is_level_threes_alone() {
        let mut bytes = signed_file(&[]);
        update(
            &mut bytes,
            &[
                (3, PAGE_WITH_ANNOTATION_6),
                (
                    6,
                    "<< /Type /Annot /Subtype /Text /Rect [10 10 30 30] /Contents (a comment) >>",
                ),
            ],
            &[],
            1,
        );
        let document = Document::open(bytes).expect("a valid file");
        let comparison =
            Comparison::of(&only_signature(&document), &document).expect("two comparable states");

        assert_eq!(
            detail(&comparison, Modification::FormFilling),
            ["3 Annotation NotPermitted", "6 Annotation NotPermitted"]
        );
        assert_eq!(
            comparison.against(Modification::FormFilling),
            Judgement::NotPermitted {
                level: Modification::FormFilling,
                objects: 2,
            }
        );
        assert_eq!(
            comparison.against(Modification::FormFillingAndAnnotation),
            Judgement::WithinWhatIsPermitted {
                level: Modification::FormFillingAndAnnotation,
                objects: 2,
                disregarded: 0,
            }
        );
    }

    /// A change that is none of Table 257's operations is not permitted at any level it states.
    ///
    /// The rule the whole module is written to: an answer of *permitted* that was never arrived
    /// at is worse than no answer. A page whose `/MediaBox` an update rewrote is not filling in a
    /// form, not signing, not a page template this reader can recognise as instantiated and not
    /// an annotation — and Table 257's lists are closed, so levels 2 and 3 do not permit it and
    /// name the object, as level 1 does without needing the vocabulary (review 2319 G05).
    #[test]
    fn a_change_that_is_none_of_the_tables_operations_is_refused_rather_than_permitted() {
        let mut bytes = signed_file(&[]);
        update(
            &mut bytes,
            &[(3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 20 20] >>")],
            &[],
            1,
        );
        let document = Document::open(bytes).expect("a valid file");
        let comparison =
            Comparison::of(&only_signature(&document), &document).expect("two comparable states");

        assert_eq!(
            detail(&comparison, Modification::FormFillingAndAnnotation),
            ["3 Unclassified NotPermitted"]
        );
        for level in [
            Modification::FormFilling,
            Modification::FormFillingAndAnnotation,
        ] {
            assert_eq!(
                comparison.against(level),
                Judgement::NotPermitted { level, objects: 1 },
                "{level:?}"
            );
        }
        // A `/P` Table 257 does not state is a level this reader cannot read at all.
        assert_eq!(
            comparison.against(Modification::Unknown(7)),
            Judgement::NotClassified {
                level: Modification::Unknown(7),
                objects: 1
            }
        );
        assert_eq!(
            comparison.against(Modification::None),
            Judgement::NotPermitted {
                level: Modification::None,
                objects: 1,
            }
        );
    }

    /// **A page's content replaced is a change Table 257's levels 2 and 3 do not permit** (review
    /// 2319 G05): the table's lists are closed, "other changes shall invalidate the signature",
    /// so an object named as none of their operations is not permitted rather than unranked. The
    /// control is the same stream restated byte for byte, which changes nothing in the document.
    #[test]
    fn a_content_stream_redefined_is_not_permitted_and_one_restated_is() {
        const CONTENT: &str = "<< /Length 9 >>\nstream\n1 1 11 11\nendstream";
        for (rewritten, expected) in [
            (
                "<< /Length 9 >>\nstream\n2 2 22 22\nendstream",
                "6 Unclassified NotPermitted",
            ),
            (CONTENT, "6 RestatedUnchanged Permitted"),
        ] {
            let mut bytes = signed_file(&[CONTENT]);
            update(&mut bytes, &[(6, rewritten)], &[], 1);
            let document = Document::open(bytes).expect("a valid file");
            let comparison = Comparison::of(&only_signature(&document), &document)
                .expect("two comparable states");
            for level in [
                Modification::FormFilling,
                Modification::FormFillingAndAnnotation,
            ] {
                assert_eq!(detail(&comparison, level), [expected], "{level:?}");
            }
        }
    }

    /// **A second signature on a certified document is signing, page and form included** (Table
    /// 257's level 2, ADR 3938). Placing it adds the field, puts its widget in the page's
    /// `/Annots` (Table 31) and its field in the form's `/Fields` (Table 224); the two arrays are
    /// part of that operation. The calibration is a text annotation put in the same `/Annots`,
    /// which level 2 does not permit and level 3 does.
    #[test]
    fn a_second_signature_placed_on_a_page_is_signing_and_an_annotation_beside_it_is_not() {
        let catalog = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                       /AcroForm << /Fields [5 0 R 6 0 R] /SigFlags 3 >> >>";
        let widget = "<< /FT /Sig /T (Signature2) /V 8 0 R /Subtype /Widget /Rect [0 0 0 0] \
                      /P 3 0 R >>";
        let value = "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                     /ByteRange [0 1 2 3] /Contents <0badcafe> >>";
        let mut bytes = signed_file(&[]);
        update(
            &mut bytes,
            &[
                (1, catalog),
                (
                    3,
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [6 0 R] >>",
                ),
                (6, widget),
                (8, value),
            ],
            &[],
            1,
        );
        let document = Document::open(bytes).expect("a valid file");
        let comparison =
            Comparison::of(&signatures(&document)[0], &document).expect("two comparable states");
        assert_eq!(
            detail(&comparison, Modification::FormFilling),
            [
                "1 Signing Permitted",
                "3 Signing Permitted",
                "6 Signing Permitted",
                "8 Signing Permitted"
            ]
        );

        let mut bytes = signed_file(&[]);
        update(
            &mut bytes,
            &[
                (1, catalog),
                (
                    3,
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [6 0 R 7 0 R] >>",
                ),
                (6, widget),
                (8, value),
                (7, "<< /Type /Annot /Subtype /Text /Rect [1 1 2 2] >>"),
            ],
            &[],
            1,
        );
        let document = Document::open(bytes).expect("a valid file");
        let comparison =
            Comparison::of(&signatures(&document)[0], &document).expect("two comparable states");
        assert_eq!(
            comparison.against(Modification::FormFilling),
            Judgement::NotPermitted {
                level: Modification::FormFilling,
                objects: 2,
            }
        );
        assert!(matches!(
            comparison.against(Modification::FormFillingAndAnnotation),
            Judgement::WithinWhatIsPermitted { .. }
        ));
    }

    /// An update that adds only a document security store is not a change to the document.
    ///
    /// §12.8.2.2.2's Table 257, above the `/P` row's three values:
    ///
    /// > Changes to a PDF that are incremental updates which include only the data necessary to
    /// > add DSS's … and/or document timestamps … to the document shall not be considered as
    /// > changes to the document as defined in the choices below.
    ///
    /// Level 1 is where this has teeth, because level 1 forbids everything else: three objects
    /// change — the store, the certificate stream it holds, and the catalog that gains §12.8.4.3's
    /// `/DSS` key — and the answer is still that nothing forbidden happened.
    #[test]
    fn an_update_adding_only_a_security_store_is_not_a_change_to_the_document() {
        let mut bytes = signed_file(&[]);
        update(
            &mut bytes,
            &[
                (
                    1,
                    "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> /DSS 6 0 R \
                     /AcroForm << /Fields [5 0 R] /SigFlags 3 >> >>",
                ),
                (6, "<< /Type /DSS /Certs [7 0 R] >>"),
                (7, "<< /Length 0 >>\nstream\n\nendstream"),
            ],
            &[],
            1,
        );
        let document = Document::open(bytes).expect("a valid file");
        let comparison =
            Comparison::of(&only_signature(&document), &document).expect("two comparable states");

        assert_eq!(
            detail(&comparison, Modification::None),
            [
                "1 ValidationMaterial Disregarded",
                "6 ValidationMaterial Disregarded",
                "7 ValidationMaterial Disregarded",
            ]
        );
        assert_eq!(
            comparison.against(Modification::None),
            Judgement::WithinWhatIsPermitted {
                level: Modification::None,
                objects: 0,
                disregarded: 3,
            }
        );
    }

    /// An update carrying a security store **and** something else is refused, not carved out.
    ///
    /// Table 257's condition is that the update "include only the data necessary" for a store or
    /// a timestamp, and this one does not — so the carve-out neither applies nor fails to apply,
    /// and every object of the update is unranked. Calibrated against the test above, which is
    /// the same update with the page left alone: the defect is a carve-out that reads the
    /// clause's "only" as "at least", which would hide a page rewritten under cover of a DSS.
    #[test]
    fn an_update_carrying_a_security_store_and_more_is_refused_rather_than_carved_out() {
        let mut bytes = signed_file(&[]);
        update(
            &mut bytes,
            &[
                (
                    1,
                    "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> /DSS 6 0 R \
                     /AcroForm << /Fields [5 0 R] /SigFlags 3 >> >>",
                ),
                (3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 20 20] >>"),
                (6, "<< /Type /DSS /Certs [7 0 R] >>"),
                (7, "<< /Length 0 >>\nstream\n\nendstream"),
            ],
            &[],
            1,
        );
        let document = Document::open(bytes).expect("a valid file");
        let comparison =
            Comparison::of(&only_signature(&document), &document).expect("two comparable states");

        assert_eq!(
            detail(&comparison, Modification::FormFillingAndAnnotation),
            [
                "1 ValidationMaterial Unrankable",
                "3 Unclassified Unrankable",
                "6 ValidationMaterial Unrankable",
                "7 ValidationMaterial Unrankable",
            ]
        );
        for level in [
            Modification::None,
            Modification::FormFilling,
            Modification::FormFillingAndAnnotation,
        ] {
            assert_eq!(
                comparison.against(level),
                Judgement::NotClassified { level, objects: 4 },
                "{level:?}"
            );
        }
    }

    /// The catalog of a document that holds §12.7.7's template, out of the page tree's reach.
    const CATALOG_WITH_A_TEMPLATE: &str = "<< /Type /Catalog /Pages 2 0 R \
         /Perms << /DocMDP 4 0 R >> /AcroForm << /Fields [5 0 R] /SigFlags 3 >> \
         /Names << /Templates << /Names [(Schedule) 6 0 R] >> >> >>";

    /// §12.7.7's invisible page: "an object type of Template rather than Page … no Parent or B".
    const TEMPLATE: &str = "<< /Type /Template /MediaBox [0 0 10 10] /Contents 7 0 R >>";

    /// The content that tells that template from any other page.
    const TEMPLATE_CONTENT: &str = "<< /Length 9 >>\nstream\n0 0 10 10\nendstream";

    /// Instantiating a page template is Table 257's level 2, and it is told apart by §12.7.7.
    ///
    /// §12.8.2.2.2's Table 257 states three operations in its second value, and this is the one
    /// that had no classifier until now:
    ///
    /// > 2 Permitted changes shall be filling in forms, instantiating page templates, and
    /// > signing; other changes shall invalidate the signature.
    ///
    /// The update does what §12.7.7 says the operation does — a script "can add the named page to
    /// the current document as a regular page" — so a page appears in the tree carrying the content of
    /// a page the signed revision kept in its `/Templates`, and the `/Pages` node that received it
    /// gains a kid and a count. Both are part of the one operation and both are permitted at 2.
    #[test]
    fn a_page_instantiated_from_a_template_is_what_level_two_permits() {
        let mut bytes = signed_file_under(CATALOG_WITH_A_TEMPLATE, &[TEMPLATE, TEMPLATE_CONTENT]);
        update(
            &mut bytes,
            &[
                (2, "<< /Type /Pages /Count 2 /Kids [3 0 R 8 0 R] >>"),
                (
                    8,
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 7 0 R >>",
                ),
            ],
            &[],
            1,
        );
        let document = Document::open(bytes).expect("a valid file");
        let comparison =
            Comparison::of(&only_signature(&document), &document).expect("two comparable states");

        assert_eq!(
            detail(&comparison, Modification::FormFilling),
            [
                "2 TemplateInstantiated Permitted",
                "8 TemplateInstantiated Permitted"
            ]
        );
        for level in [
            Modification::FormFilling,
            Modification::FormFillingAndAnnotation,
        ] {
            assert_eq!(
                comparison.against(level),
                Judgement::WithinWhatIsPermitted {
                    level,
                    objects: 2,
                    disregarded: 0,
                },
                "{level:?}"
            );
        }
        // "1 No changes to the document shall be permitted", and this is a change.
        assert_eq!(
            comparison.against(Modification::None),
            Judgement::NotPermitted {
                level: Modification::None,
                objects: 2,
            }
        );
    }

    /// A signed file whose `/Templates` name tree is object 6, the first of `tree`, after which an
    /// update moved the page's `/MediaBox`.
    fn compared_with_the_templates_tree(tree: &[&str]) -> Document {
        const CATALOG: &str = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                               /AcroForm << /Fields [5 0 R] /SigFlags 3 >> \
                               /Names << /Templates 6 0 R >> >>";
        let mut bytes = signed_file_under(CATALOG, tree);
        update(
            &mut bytes,
            &[(3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 20 20] >>")],
            &[],
            1,
        );
        let document = Document::open(bytes).expect("a valid file");
        let comparison =
            Comparison::of(&only_signature(&document), &document).expect("two comparable states");
        assert_eq!(
            comparison.against(Modification::FormFilling),
            Judgement::NotPermitted {
                level: Modification::FormFilling,
                objects: 1,
            },
            "a page's box is not what form filling moves"
        );
        document
    }

    /// Review 3170's C05: a `/Templates` tree whose one node is its own two kids. §7.9.6 makes the
    /// structure a tree, so the node is entered once and holds no `/Names`; a walk bounded by depth
    /// alone entered it 2^64 times. Nothing was left unread, so no cut is recorded.
    #[test]
    fn a_templates_tree_that_names_itself_twice_is_entered_once() {
        let document = compared_with_the_templates_tree(&["<< /Kids [6 0 R 6 0 R] >>"]);
        assert_eq!(document.cuts(), Vec::new());
    }

    /// A `/Templates` tree deeper than the tree walk follows is cut, and the cut is on the channel
    /// of the document the host holds rather than on the signed revision's own.
    #[test]
    fn a_templates_tree_past_the_walks_depth_is_a_cut_of_the_open_document() {
        let nodes: Vec<String> = (7..=76)
            .map(|next| format!("<< /Kids [{next} 0 R] >>"))
            .collect();
        let nodes: Vec<&str> = nodes.iter().map(String::as_str).collect();
        let document = compared_with_the_templates_tree(&nodes);
        let cuts: Vec<&str> = document.cuts().iter().map(|cut| cut.bound.name).collect();
        assert_eq!(cuts, ["syntax/tree-depth"]);
    }

    /// A page whose content is nobody's template is refused, which is what makes the test above
    /// mean something.
    ///
    /// **The defect this is calibrated against is the whole risk of the classifier**: a reader
    /// that ranked "a page was added at level 2" as an instantiation would wave through any page
    /// composed after signing, which is the change a certification exists to catch. The two tests
    /// are the same update differing in one object's content, and the answers differ with it.
    #[test]
    fn a_page_added_that_is_no_templates_is_refused_rather_than_ranked_as_one() {
        let mut bytes = signed_file_under(CATALOG_WITH_A_TEMPLATE, &[TEMPLATE, TEMPLATE_CONTENT]);
        update(
            &mut bytes,
            &[
                (2, "<< /Type /Pages /Count 2 /Kids [3 0 R 8 0 R] >>"),
                (
                    8,
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 9 0 R >>",
                ),
                (9, "<< /Length 9 >>\nstream\n1 1 11 11\nendstream"),
            ],
            &[],
            1,
        );
        let document = Document::open(bytes).expect("a valid file");
        let comparison =
            Comparison::of(&only_signature(&document), &document).expect("two comparable states");

        assert_eq!(
            detail(&comparison, Modification::FormFilling),
            [
                "2 Unclassified NotPermitted",
                "8 Unclassified NotPermitted",
                "9 Unclassified NotPermitted"
            ]
        );
        for level in [
            Modification::FormFilling,
            Modification::FormFillingAndAnnotation,
        ] {
            assert_eq!(
                comparison.against(level),
                Judgement::NotPermitted { level, objects: 3 },
                "{level:?}"
            );
        }
    }

    /// A template instantiated by *copying* its content is the same operation, and is ranked so.
    ///
    /// §12.7.7 says the operation adds the named page and says nothing about whether an
    /// implementation shares the content stream or copies it, so a reader that insisted on the
    /// shared object would refuse half the conforming instantiations there are. The copy is object
    /// 9 here, byte for byte object 7 — and it is ranked as part of the page it draws rather than
    /// on its own evidence, which it has none of.
    #[test]
    fn a_template_instantiated_by_copying_its_content_is_the_same_operation() {
        let mut bytes = signed_file_under(CATALOG_WITH_A_TEMPLATE, &[TEMPLATE, TEMPLATE_CONTENT]);
        update(
            &mut bytes,
            &[
                (2, "<< /Type /Pages /Count 2 /Kids [3 0 R 8 0 R] >>"),
                (
                    8,
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 9 0 R >>",
                ),
                (9, TEMPLATE_CONTENT),
            ],
            &[],
            1,
        );
        let document = Document::open(bytes).expect("a valid file");
        let comparison =
            Comparison::of(&only_signature(&document), &document).expect("two comparable states");

        assert_eq!(
            detail(&comparison, Modification::FormFilling),
            [
                "2 TemplateInstantiated Permitted",
                "8 TemplateInstantiated Permitted",
                "9 TemplateInstantiated Permitted"
            ]
        );
    }

    /// A document with no `/Templates` tree has instantiated nothing, whatever it added.
    ///
    /// The other control: the same update as the first test, over a file whose catalog states no
    /// name tree. Without it the classifier would be reading the *page* and not the template, and
    /// the first test would pass for the wrong reason.
    #[test]
    fn a_page_added_where_the_signed_revision_held_no_template_is_refused() {
        let mut bytes = signed_file(&[TEMPLATE, TEMPLATE_CONTENT]);
        update(
            &mut bytes,
            &[
                (2, "<< /Type /Pages /Count 2 /Kids [3 0 R 8 0 R] >>"),
                (
                    8,
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 7 0 R >>",
                ),
            ],
            &[],
            1,
        );
        let document = Document::open(bytes).expect("a valid file");
        let comparison =
            Comparison::of(&only_signature(&document), &document).expect("two comparable states");

        assert_eq!(
            comparison.against(Modification::FormFilling),
            Judgement::NotPermitted {
                level: Modification::FormFilling,
                objects: 2,
            }
        );
    }

    /// A page tree node that *lost* a kid is not part of an instantiation, whatever else it did.
    ///
    /// Table 257 permits instantiating a page template; it permits nothing that removes a page.
    /// The plant is the first test's update with object 3 dropped from `/Kids`, which is a page
    /// deleted under cover of a page added.
    #[test]
    fn a_page_tree_node_that_lost_a_page_is_refused_even_beside_an_instantiation() {
        let mut bytes = signed_file_under(CATALOG_WITH_A_TEMPLATE, &[TEMPLATE, TEMPLATE_CONTENT]);
        update(
            &mut bytes,
            &[
                (2, "<< /Type /Pages /Count 1 /Kids [8 0 R] >>"),
                (
                    8,
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 7 0 R >>",
                ),
            ],
            &[],
            1,
        );
        let document = Document::open(bytes).expect("a valid file");
        let comparison =
            Comparison::of(&only_signature(&document), &document).expect("two comparable states");

        assert_eq!(
            detail(&comparison, Modification::FormFilling),
            [
                "2 Unclassified NotPermitted",
                "8 TemplateInstantiated Permitted"
            ]
        );
        assert_eq!(
            comparison.against(Modification::FormFilling),
            Judgement::NotPermitted {
                level: Modification::FormFilling,
                objects: 1,
            }
        );
    }

    /// The transform every `FieldMDP` test here starts from: `/Data` naming the whole document.
    ///
    /// Object 1 is the catalog, which is what `xfa_filled_imm1344e.pdf`'s own `FieldMDP` states —
    /// so the fixture's scope is the corpus's, and not a shape invented for the test.
    fn transform(selection: FieldSelection) -> FieldMdp {
        FieldMdp {
            selection,
            data: Some(pdf_syntax::ObjectId::new(1, 0)),
        }
    }

    /// A catalog whose interactive form holds the signature field **and** a field to fill in.
    ///
    /// Table 224's `/Fields` is "[a]n array of references to the document's root fields", so a
    /// field the array does not reach is no part of the form a `/Data` scopes an analysis to —
    /// which is why the fixture states it rather than leaving the field loose in the file.
    const CATALOG_WITH_A_FIELD: &str = "<< /Type /Catalog /Pages 2 0 R \
         /Perms << /DocMDP 4 0 R >> /AcroForm << /Fields [5 0 R 6 0 R] /SigFlags 3 >> >>";

    /// The update every `FieldMDP` test here ranks: the field named `Name` filled in.
    fn a_filled_field() -> Vec<u8> {
        let mut bytes = signed_file_under(CATALOG_WITH_A_FIELD, &[EMPTY_FIELD]);
        update(
            &mut bytes,
            &[(
                6,
                "<< /FT /Tx /T (Name) /Subtype /Widget /Type /Annot /Rect [100 200 300 220] \
                 /P 3 0 R /V (Ada) >>",
            )],
            &[],
            1,
        );
        bytes
    }

    /// What `against_field_mdp` said about each object, as text a failure can name.
    fn scoped(comparison: &Comparison, transform: &FieldMdp) -> Vec<String> {
        comparison
            .against_field_mdp(transform)
            .expect("a transform scoped to the catalog")
            .detail
            .iter()
            .map(
                |ScopedTo {
                     number,
                     field,
                     included,
                 }| {
                    format!("{number} {} {included:?}", field.as_deref().unwrap_or("-"))
                },
            )
            .collect()
    }

    /// Table 259's `/Fields` selects, and it selects **both ways** over one update.
    ///
    /// This is §12.8.2.1's sentence made to do something — "[t]ransform methods, along with
    /// transform parameters, shall determine which objects are included and excluded in revision
    /// comparison" — and the pair is the calibration (trap 13). One update, one changed field, and
    /// four selections: the two that name it answer that a covered field moved, the two that do
    /// not answer that none did. A reader that ignored `/Fields` would give one answer to all four.
    #[test]
    fn a_field_mdp_transform_selects_by_the_fields_table_259_names() {
        let document = Document::open(a_filled_field()).expect("a valid file");
        let comparison =
            Comparison::of(&only_signature(&document), &document).expect("two comparable states");

        // "All All form fields." — and the field this update wrote is one.
        for selection in [
            FieldSelection::All,
            FieldSelection::Include(vec!["Name".to_owned()]),
            FieldSelection::Exclude(vec!["Other".to_owned()]),
        ] {
            let transform = transform(selection.clone());
            assert_eq!(scoped(&comparison, &transform), ["6 Name Covered"]);
            assert_eq!(
                comparison
                    .against_transform(&transform)
                    .expect("a scoped transform"),
                FieldJudgement::CoveredFieldChanged { objects: 1 },
                "{selection:?}"
            );
        }

        // "Include Only those form fields that specified in Fields" and "Exclude Only those form
        // fields not specified in Fields" (ISO 32000-1's Table 256, which the 2.0 conversion drops
        // — `FieldSelection` says where both readings come from). Neither names this field.
        for selection in [
            FieldSelection::Include(vec!["Other".to_owned()]),
            FieldSelection::Exclude(vec!["Name".to_owned()]),
        ] {
            let transform = transform(selection.clone());
            assert_eq!(scoped(&comparison, &transform), ["6 Name Outside"]);
            assert_eq!(
                comparison
                    .against_transform(&transform)
                    .expect("a scoped transform"),
                FieldJudgement::NoCoveredFieldChanged {
                    outside: 1,
                    excluded: 0,
                },
                "{selection:?}"
            );
        }
    }

    /// An object that is no form field is excluded from this analysis, not permitted by it.
    ///
    /// §12.8.2.4's transform detects "changes to the values of a list of form fields", so a page
    /// rewritten after signing is outside its subject entirely — which is the half of §12.8.2.1's
    /// sentence about objects *excluded*. Table 257's ranking is where that object is answered,
    /// and it does not permit it: the two transforms are asked separately because the standard
    /// states them separately.
    #[test]
    fn a_change_that_is_no_form_field_is_excluded_from_the_transforms_analysis() {
        let mut bytes = signed_file_under(CATALOG_WITH_A_FIELD, &[EMPTY_FIELD]);
        update(
            &mut bytes,
            &[(3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 20 20] >>")],
            &[],
            1,
        );
        let document = Document::open(bytes).expect("a valid file");
        let comparison =
            Comparison::of(&only_signature(&document), &document).expect("two comparable states");

        let transform = transform(FieldSelection::All);
        assert_eq!(scoped(&comparison, &transform), ["3 - Excluded"]);
        assert_eq!(
            comparison
                .against_transform(&transform)
                .expect("a scoped transform"),
            FieldJudgement::NoCoveredFieldChanged {
                outside: 0,
                excluded: 1,
            }
        );
        assert_eq!(
            comparison.against(Modification::FormFilling),
            Judgement::NotPermitted {
                level: Modification::FormFilling,
                objects: 1,
            }
        );
    }

    /// A `/Data` naming one field scopes the analysis to that field's subtree and no further.
    ///
    /// Table 256's entry is "[a]n indirect reference to the object in the document upon which the
    /// object modification analysis should be performed", so what it names is the subject — and a
    /// `/Data` naming the signature field cannot reach the text field beside it, whatever
    /// `/Action /All` would otherwise cover.
    #[test]
    fn a_data_naming_one_field_scopes_the_analysis_to_it() {
        let document = Document::open(a_filled_field()).expect("a valid file");
        let comparison =
            Comparison::of(&only_signature(&document), &document).expect("two comparable states");

        let narrowed = FieldMdp {
            selection: FieldSelection::All,
            // Object 5 is the signature field, which the changed field 6 is not under.
            data: Some(pdf_syntax::ObjectId::new(5, 0)),
        };
        assert_eq!(scoped(&comparison, &narrowed), ["6 Name Excluded"]);
        assert_eq!(
            comparison
                .against_transform(&narrowed)
                .expect("a scoped transform"),
            FieldJudgement::NoCoveredFieldChanged {
                outside: 0,
                excluded: 1,
            }
        );
    }

    /// A transform with no subject is refused by name rather than ranked over everything.
    ///
    /// Table 256 makes `/Data` required for this method and for no other, so a `FieldMDP` without
    /// one has not said what its analysis runs on — and the standing rule of this module is that a
    /// missing input is a refusal rather than a default.
    #[test]
    fn a_field_mdp_transform_with_no_subject_is_refused_by_name() {
        let document = Document::open(a_filled_field()).expect("a valid file");
        let comparison =
            Comparison::of(&only_signature(&document), &document).expect("two comparable states");

        assert_eq!(
            comparison
                .against_field_mdp(&FieldMdp {
                    selection: FieldSelection::All,
                    data: None,
                })
                .expect_err("a transform with no /Data is not scoped"),
            NotScoped::NoData
        );
        assert_eq!(
            comparison
                .against_field_mdp(&FieldMdp {
                    selection: FieldSelection::All,
                    // The page tree root: an object in the document and no part of the form.
                    data: Some(pdf_syntax::ObjectId::new(2, 0)),
                })
                .expect_err("a /Data naming no part of the form is not scoped"),
            NotScoped::DataIsNotTheForm(2)
        );
    }

    /// A widget with no `/T` of its own is its parent field's, which is what §12.7.4.2 says it is.
    ///
    /// > A field dictionary that does not have a partial field name ( T entry) of its own shall
    /// > not be considered a field but simply a Widget annotation.
    ///
    /// So a transform naming `Name` reaches the widget that draws it, and the defect this is
    /// calibrated against is a reader that looked for a `/T` on the changed object, found none,
    /// and excluded from the analysis the very object the update rewrote.
    #[test]
    fn a_widget_with_no_name_of_its_own_belongs_to_the_field_above_it() {
        let mut bytes = signed_file_under(
            CATALOG_WITH_A_FIELD,
            &[
                "<< /FT /Tx /T (Name) /Kids [7 0 R] >>",
                "<< /Subtype /Widget /Type /Annot /Rect [100 200 300 220] /Parent 6 0 R \
                 /P 3 0 R >>",
            ],
        );
        update(
            &mut bytes,
            &[(
                7,
                "<< /Subtype /Widget /Type /Annot /Rect [100 200 300 220] /Parent 6 0 R \
                 /P 3 0 R /AS /Off >>",
            )],
            &[],
            1,
        );
        let document = Document::open(bytes).expect("a valid file");
        let comparison =
            Comparison::of(&only_signature(&document), &document).expect("two comparable states");

        let names_it = transform(FieldSelection::Include(vec!["Name".to_owned()]));
        let does_not = transform(FieldSelection::Include(vec!["Other".to_owned()]));
        assert_eq!(scoped(&comparison, &names_it), ["7 Name Covered"]);
        assert_eq!(scoped(&comparison, &does_not), ["7 Name Outside"]);
        assert_eq!(
            comparison.against_transform(&names_it),
            Ok(FieldJudgement::CoveredFieldChanged { objects: 1 })
        );
        assert_eq!(
            comparison.against_transform(&does_not),
            Ok(FieldJudgement::NoCoveredFieldChanged {
                outside: 1,
                excluded: 0,
            })
        );
    }

    /// A range whose hole holds more than the signature value is refused rather than compared.
    ///
    /// This is the case the refusal exists for: the prefix would parse, the comparison would run,
    /// and the two states would agree over bytes that no digest was taken across. Moving the
    /// hole's near edge back over four bytes of the `/Contents` key is the whole plant — and it
    /// has to be four rather than one, because §7.3.4.3's whitespace "shall be ignored" and a
    /// hole widened over a space alone still holds the value and nothing else.
    #[test]
    fn a_range_hiding_more_than_its_value_is_refused_by_name() {
        let mut bytes = signed_file(&[]);
        let text = String::from_utf8(bytes.clone()).expect("ascii");
        let at = text.find("/ByteRange [").expect("a range") + "/ByteRange [".len();
        let second_at = at.saturating_add(11);
        let second: usize = text[second_at..second_at + 10].parse().expect("a number");
        // Four bytes earlier: the hole then holds "ts <…>", which is the `/Contents` key's own
        // letters — content a reader parses and no digest was taken over.
        let widened = format!("{:010}", second.saturating_sub(4));
        bytes.splice(
            second_at..second_at.saturating_add(10),
            widened.into_bytes(),
        );

        let document = Document::open(bytes).expect("a valid file");
        let refusal = Comparison::of(&only_signature(&document), &document)
            .expect_err("a hole holding more than the value is not comparable");
        assert!(
            matches!(refusal, NotComparable::MoreThanTheValueIsUnsigned(_)),
            "{refusal:?}"
        );
    }

    /// A range stopping short of `%%EOF` names no revision, and is refused rather than guessed at.
    #[test]
    fn a_range_stopping_inside_a_revision_is_refused_by_name() {
        let mut bytes = signed_file(&[]);
        let text = String::from_utf8(bytes.clone()).expect("ascii");
        let at = text.find("/ByteRange [").expect("a range") + "/ByteRange [".len();
        let last_at = at.saturating_add(33);
        let last: usize = text[last_at..last_at + 10].parse().expect("a number");
        let shortened = format!("{:010}", last.saturating_sub(9));
        bytes.splice(last_at..last_at.saturating_add(10), shortened.into_bytes());

        let document = Document::open(bytes).expect("a valid file");
        let refusal = Comparison::of(&only_signature(&document), &document)
            .expect_err("a range stopping mid-revision is not comparable");
        assert!(
            matches!(refusal, NotComparable::NotARevisionBoundary(_)),
            "{refusal:?}"
        );
    }
    /// Table 258's own words for the rights this comparison ranks a change against.
    ///
    /// `/P true` so that the arrays are read at all — the table's default is false, which makes
    /// "any possible restriction … be ignored" — and `/V /2.2`, which is the one version it admits.
    fn ur_signature(parameters: &str) -> String {
        format!(
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
             /Reference [ << /Type /SigRef /TransformMethod /UR3 /TransformParams \
             << /Type /TransformParams {parameters} >> >> ] \
             /ByteRange [0000000000 0000000000 0000000000 0000000000] \
             /Contents <00112233445566778899aabbccddeeff> >>"
        )
    }

    /// A document whose `/UR3` grants `rights`, with an annotation and a second page to change.
    ///
    /// Object 6 is the annotation the signed revision already held and 7 its second page, so an
    /// update can delete either; object 4 is the usage rights signature, reached from the
    /// permissions dictionary as §12.8.1 requires — "not from a signature field" — and from the
    /// field as well, so that the fixture's one signature is the one every test here compares.
    fn rights_file(rights: &str) -> Vec<u8> {
        rights_file_under(&format!("/V /2.2 /P true {rights}"))
    }

    /// The same, with the whole transform parameters dictionary spelled out.
    fn rights_file_under(parameters: &str) -> Vec<u8> {
        let signature = ur_signature(parameters);
        signed_file_over(
            "<< /Type /Catalog /Pages 2 0 R /Perms << /UR3 4 0 R >> \
             /AcroForm << /Fields [5 0 R] /SigFlags 3 >> >>",
            "<< /Type /Pages /Count 2 /Kids [3 0 R 7 0 R] >>",
            signature.as_str(),
            &[
                "<< /Type /Annot /Subtype /Text /Rect [0 0 5 5] >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
            ],
        )
    }

    /// The first page of [`rights_file`] after an update that hung annotation 8 on it.
    const PAGE_WITH_ANNOTATION_8: &str =
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [8 0 R] >>";

    /// The `/UR3` this document's permissions dictionary states, with the rights it grants.
    fn only_rights(document: &Document) -> crate::signature::UsageRights {
        crate::signature::permissions(document)
            .usage_rights
            .expect("a /UR3 with UR transform parameters")
    }

    /// A usage rights signature reached only from `/Perms`, as §12.8.1 places one — "(not from a
    /// signature field)" — granting `/Annots [/Create]`.
    fn rights_only_in_perms() -> Vec<u8> {
        signed_file_over(
            "<< /Type /Catalog /Pages 2 0 R /Perms << /UR3 4 0 R >> >>",
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            ur_signature("/V /2.2 /P true /Annots [/Create]").as_str(),
            &[],
        )
    }

    /// **An update that drops `/UR3` does not unsign the document** (ADR 4063): the signature is
    /// in the revision it signed, its rights are read there, and the current catalog — which no
    /// longer names it — is a later revision's word. The control (trap 13) is the current
    /// catalog's own reading, which has lost both.
    #[test]
    fn a_usage_rights_signature_an_update_dropped_is_read_from_the_revision_it_signed() {
        let mut bytes = rights_only_in_perms();
        let signed = Document::open(bytes.clone()).expect("a valid file");
        let [stated] =
            <[Signature; 1]>::try_from(crate::signature::usage_rights_signatures(&signed))
                .expect("the one /UR3 the signed revision states");
        update(
            &mut bytes,
            &[(1, "<< /Type /Catalog /Pages 2 0 R >>")],
            &[],
            1,
        );
        let document = Document::open(bytes).expect("a valid file");

        let current = crate::signature::permissions(&document);
        assert_eq!(current.usage_rights_signature, None, "the control");
        assert_eq!(current.usage_rights, None, "the control");

        assert_eq!(
            crate::signature::usage_rights_signatures(&document),
            std::slice::from_ref(&stated),
            "found in the revision it signed"
        );
        let comparison = Comparison::of(&stated, &document).expect("two comparable states");
        let rights = crate::signature::usage_rights_of(comparison.signed_revision(), &stated)
            .expect("the rights the signed revision states");
        assert_eq!(rights.annots, ["Create"], "{rights:?}");
        assert_eq!(
            crate::signature::usage_rights_of(&document, &stated),
            None,
            "the current catalog states none"
        );
    }

    /// The same signature in a file never updated is found once, from the current catalog; two
    /// revisions naming it name it once; and a file with no `/UR3` anywhere has none.
    #[test]
    fn a_usage_rights_signature_is_found_once_and_none_is_invented() {
        let document = Document::open(rights_only_in_perms()).expect("a valid file");
        assert_eq!(
            crate::signature::usage_rights_signatures(&document).len(),
            1,
            "named by the current catalog alone"
        );
        let mut bytes = rights_only_in_perms();
        update(
            &mut bytes,
            &[(6, "<< /Type /Annot /Subtype /Text /Rect [1 1 6 6] >>")],
            &[],
            1,
        );
        let document = Document::open(bytes).expect("a valid file");
        assert_eq!(
            crate::signature::usage_rights_signatures(&document).len(),
            1,
            "two revisions naming the same signature name it once"
        );
        let unsigned = signed_file_over(
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            ur_signature("/V /2.2 /P true").as_str(),
            &[],
        );
        let document = Document::open(unsigned).expect("a valid file");
        assert_eq!(crate::signature::usage_rights_signatures(&document), []);
    }

    /// An annotation created under a `/UR3` that names `/Annots [/Create]` is within the rights.
    ///
    /// The positive half, and the one a refusing implementation would pass trivially (trap 13):
    /// the operation the file granted is the operation the update performed, and the answer has to
    /// be the one word this module is otherwise built to withhold.
    #[test]
    fn an_annotation_created_under_a_right_that_names_it_is_within_what_was_granted() {
        let mut bytes = rights_file("/Annots [/Create]");
        update(
            &mut bytes,
            &[
                (3, PAGE_WITH_ANNOTATION_8),
                (8, "<< /Type /Annot /Subtype /Text /Rect [1 1 6 6] >>"),
            ],
            &[],
            1,
        );
        let document = Document::open(bytes).expect("a valid file");
        let comparison =
            Comparison::of(&only_signature(&document), &document).expect("two comparable states");
        let ranking = comparison.against_usage_rights(&only_rights(&document));

        assert_eq!(ranking.granted.named(), [3, 8], "{ranking:?}");
        assert!(ranking.not_granted.is_empty(), "{ranking:?}");
        assert!(ranking.unrecognised.is_empty(), "{ranking:?}");
        assert_eq!(
            ranking.judgement(),
            RightsJudgement::WithinTheRightsGranted { objects: 2 }
        );
        assert_eq!(
            ranking.detail,
            [3, 8].map(|number| Exercised {
                number,
                exercise: Exercise::Did(Operation::AnnotationCreated),
                verdict: RightVerdict::Granted,
            })
        );
    }

    /// The same right, and the three other things an update can do to the same document.
    ///
    /// **The calibration the test above cannot give**: an annotation *deleted* needs `/Annots`
    /// `Delete`, which these parameters do not name, so §12.8.2.3's "modifications to any objects
    /// that are not permitted by the transform parameters" has a member. And a *page* deleted is
    /// neither — Table 258 names no right for it at all, so it is refused by name rather than
    /// called outside, on ADR 1049 §2's argument that a refusal is the answer that is neither a
    /// false alarm nor a lenient default. The page tree node that lost the kid is refused with it.
    #[test]
    fn an_annotation_deleted_is_outside_that_right_and_a_page_deleted_is_refused() {
        let mut bytes = rights_file("/Annots [/Create]");
        update(
            &mut bytes,
            &[
                (2, "<< /Type /Pages /Count 1 /Kids [3 0 R] >>"),
                (3, PAGE_WITH_ANNOTATION_8),
                (8, "<< /Type /Annot /Subtype /Text /Rect [1 1 6 6] >>"),
            ],
            &[6, 7],
            1,
        );
        let document = Document::open(bytes).expect("a valid file");
        let comparison =
            Comparison::of(&only_signature(&document), &document).expect("two comparable states");
        let ranking = comparison.against_usage_rights(&only_rights(&document));

        assert_eq!(ranking.granted.named(), [3, 8], "{ranking:?}");
        assert_eq!(ranking.not_granted.named(), [6], "{ranking:?}");
        assert_eq!(ranking.unrecognised.named(), [2, 7], "{ranking:?}");
        assert_eq!(
            ranking.judgement(),
            RightsJudgement::OutsideTheRightsGranted { objects: 1 }
        );

        // **The control, and it has to move the one object it is about and no other** (trap 13):
        // the same file whose `/UR3` also names `Delete` ranks object 6 as granted, and the page
        // stays refused — which is what says the refusal is about Table 258 rather than about this
        // update.
        let mut bytes = rights_file("/Annots [/Create /Delete]");
        update(
            &mut bytes,
            &[
                (2, "<< /Type /Pages /Count 1 /Kids [3 0 R] >>"),
                (3, PAGE_WITH_ANNOTATION_8),
                (8, "<< /Type /Annot /Subtype /Text /Rect [1 1 6 6] >>"),
            ],
            &[6, 7],
            1,
        );
        let document = Document::open(bytes).expect("a valid file");
        let comparison =
            Comparison::of(&only_signature(&document), &document).expect("two comparable states");
        let ranking = comparison.against_usage_rights(&only_rights(&document));
        assert_eq!(ranking.granted.named(), [3, 6, 8], "{ranking:?}");
        assert!(ranking.not_granted.is_empty(), "{ranking:?}");
        assert_eq!(
            ranking.judgement(),
            RightsJudgement::NotClassified { objects: 2 }
        );
    }

    /// Table 258's two rules about the parameters come before its arrays, and both are ranked.
    ///
    /// `/P` false is the table's default and means "any possible restriction may be ignored", so
    /// an update that deletes an annotation the arrays never named is granted anyway; a `/V` the
    /// table does not admit means "no rights shall be enabled", so the same update is outside even
    /// where the array names the operation.
    #[test]
    fn the_parameters_own_two_rules_decide_before_the_arrays_do() {
        for (rights, expected) in [
            ("/V /2.2 /P false /Annots []", RightVerdict::Granted),
            (
                "/V /1.0 /P true /Annots [/Delete]",
                RightVerdict::NotGranted,
            ),
        ] {
            let mut bytes = rights_file_under(rights);
            update(&mut bytes, &[], &[6], 1);
            let document = Document::open(bytes).expect("a valid file");
            let comparison = Comparison::of(&only_signature(&document), &document)
                .expect("two comparable states");
            let ranking = comparison.against_usage_rights(&only_rights(&document));
            assert_eq!(
                ranking.detail,
                [Exercised {
                    number: 6,
                    exercise: Exercise::Did(Operation::AnnotationDeleted),
                    verdict: expected,
                }],
                "{rights}"
            );
        }
    }

    /// Every one of Table 258's twenty-three rights is either recognised or refused by name.
    ///
    /// The list a reader is shown has to be the table's, not a subset of it that happens to be
    /// what this reader implements — so the eight [`Operation`] carries and the fifteen
    /// [`RIGHTS_NOT_RECOGNISED`] names are held to the table here, and neither may name the other's.
    #[test]
    fn table_258s_rights_are_each_either_recognised_or_refused_and_never_both() {
        let table: &[(&str, &[&str])] = &[
            ("Document", &["FullSave"]),
            (
                "Annots",
                &[
                    "Create",
                    "Delete",
                    "Modify",
                    "Copy",
                    "Import",
                    "Export",
                    "Online",
                    "SummaryView",
                ],
            ),
            (
                "Form",
                &[
                    "Add",
                    "Delete",
                    "FillIn",
                    "Import",
                    "Export",
                    "SubmitStandalone",
                    "SpawnTemplate",
                    "BarcodePlaintext",
                    "Online",
                ],
            ),
            ("Signature", &["Modify"]),
            ("EF", &["Create", "Delete", "Modify", "Import"]),
        ];
        let recognised = [
            Operation::AnnotationCreated,
            Operation::AnnotationDeleted,
            Operation::AnnotationModified,
            Operation::FormFilledIn,
            Operation::FormFieldAdded,
            Operation::FormFieldDeleted,
            Operation::PageTemplateSpawned,
            Operation::SignatureModified,
        ];
        let mut named: usize = 0;
        for (array, names) in table {
            for name in *names {
                let is_recognised = recognised
                    .iter()
                    .any(|operation| operation.array() == *array && operation.name() == *name);
                let is_refused = RIGHTS_NOT_RECOGNISED.contains(&(array, name));
                assert!(
                    is_recognised != is_refused,
                    "/{array} {name}: recognised {is_recognised}, refused {is_refused}"
                );
                named = named.saturating_add(1);
            }
        }
        assert_eq!(named, 23);
        assert_eq!(
            recognised.len().saturating_add(RIGHTS_NOT_RECOGNISED.len()),
            23
        );
    }
}
