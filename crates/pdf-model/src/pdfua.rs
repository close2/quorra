//! ISO 14289's identification: which part of PDF/UA a document claims, and the one place every
//! writer of ours settles whether its output still claims it.
//!
//! # The identification
//!
//! ISO 14289-1 section 5 says that "The PDF/UA version and conformance of a file shall be specified
//! in the metadata stream that is the value of the Metadata key in the Catalog using the PDF/UA
//! Identification extension schema defined in Table 1", and ISO 14289-2 section 5 states the same
//! for part 2, under the same namespace ([`crate::xmp::PDFUAID`]), with `pdfuaid:rev` beside
//! `pdfuaid:part`. Both parts say what the identification is not, part 1 in these words: "The
//! values of the pdfuaid:part, pdfuaid:amd and pdfuaid:corr properties do not by themselves
//! determine conformance with any part of this International Standard".
//!
//! So the identification is a *claim*, and [`Claim`] is the reading of it.
//!
//! # The one decision every writer asks
//!
//! A writer of ours that is given a document claiming PDF/UA may write a file that no longer meets
//! the part — an annotation added outside the structure tree, a page carried in untagged, the
//! title removed. `doc/todo/81` rules out the third outcome: the output keeps the identification
//! only while it meets the part, and otherwise loses it with the loss named. So every writer
//! states what it did that it cannot show keeps the part, as a list of [`Unshown`], and asks
//! here: [`settle_update`] for a writer that appends §7.5.6's update, [`settle_packet`] for one
//! that edits the packet's bytes, [`not_carried`] for one that writes no packet at all, and
//! [`carried`] for one that keeps the packet and changes nothing the part reads. Each answers a
//! [`Settlement`], which is [`Settlement::Kept`], [`Settlement::Removed`] or — for a document that
//! claims nothing — [`Settlement::Unclaimed`]; there is no answer that keeps a claim the writer
//! said it could not keep (ADR 4346).
//!
//! # What this module's own check reads
//!
//! [`check`] is the part of each part's requirements a reading of the document's own dictionaries
//! can decide: the identification itself, §14.7's structure tree root and `/MarkInfo`, `dc:title`
//! and `/DisplayDocTitle`, part 1 section 7.4.2's numbered heading sequence
//! ([`numbered_sequence_met`]) and section 7.4.4's one generic `H` per node, the annotations of
//! part 1's section 7.18 — the element each is filed under and its description, a widget described
//! by its field's `/TU` among them (ADR 4580), a link's `/Contents`, `TrapNet`, `PrinterMark` and
//! the media clip data an annotation plays (ADR 4733) — and the tab order of section 7.18.3 and
//! part 2's section 8.9.3.3, part 2 section 8.2.5.2's one `Document` under the structure tree root,
//! the namespaces part 2 section 8.2.4 lets every element end in (`namespaces`, ADR 4734), the file specifications of part 1's section 7.11 — a
//! file attachment annotation's among them — and part 2's section 8.14.1, and the natural language
//! of part 1's section 7.2 and part 2's section 8.4.4 as far as dictionaries and text strings
//! declare it (`language`, ADR 4609), and where part 1's table, list and table of contents
//! elements stand and what they hold, as ISO 32000-1:2008, 14.8.4 describes them (`nesting`, ADR
//! 4642). Beside them it reads part 1 section 7.1's role map and `Suspects` (`role_map`, ADR 4755)
//! and section 7.5's `Scope` where `Headers` and IDs do not determine a table (`headers`, ADR
//! 4756), and part 2's annotation rules of sections 8.9.1, 8.9.2 and 8.9.4
//! (`annotation_semantics`, ADR 4753) and the containment section 8.2.4 binds by ISO/TS 32005's
//! Table 5 (`containment`, ADR 4754). What the pages show — content tagged or an artifact, the fonts it is drawn in — is
//! `content`'s reading of the interpreter's survey (ADR 4687); a writer that moves content says so
//! as an [`Unshown`] rather than leaving that to this check.
//!
//! # Filing what a writer adds
//!
//! [`file_annotation`] files an annotation a writer adds into the structure tree in the same
//! update, so the viewer's save and `attachments --to-page` keep the claim (ADR 4358); [`check`]
//! reads that an annotation's `/StructParent` names an element referencing it.

use std::collections::BTreeMap;
use std::sync::Arc;

use pdf_syntax::{Dictionary, Document, Name as PdfName, Object, ObjectId, Stream, tree};

use crate::xmp::{self, PDFUAID, Xmp};

mod annotation_semantics;
mod containment;
mod content;
mod filing;
mod fonts;
mod forms;
mod headers;
mod language;
mod namespaces;
mod navigation;
mod nesting;
mod role_map;
mod tables;
mod type_rules;
mod xobjects;

pub(crate) use annotation_semantics::{
    contents_unmet, is_markup, kept_out_of_tree, refused_type, rich_text_differs,
};
pub(crate) use filing::{Spoken, differs, spoken};
pub use filing::{Unfiled, file_annotation};
pub use fonts::FontRule;
pub use headers::HeaderBreach;
pub use tables::TableBreach;
pub use xobjects::FormBreach;

/// The four properties of ISO 14289-1's Table 1 and ISO 14289-2's Table 1 together.
const PROPERTIES: [&str; 4] = ["part", "rev", "amd", "corr"];

/// What a document's packet says it is: ISO 14289's identification, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    /// `pdfuaid:part`, as written: "Open Choice of Integer", so a value that is not a number is
    /// still the claim the packet states.
    pub part: String,
    /// `pdfuaid:rev`, which part 2 makes required.
    pub revision: Option<String>,
    /// `pdfuaid:amd`, part 1's optional amendment identifier.
    pub amendment: Option<String>,
    /// `pdfuaid:corr`, part 1's optional corrigenda identifier.
    pub corrigenda: Option<String>,
}

impl Claim {
    /// The claim the document's catalog `/Metadata` states, if any.
    ///
    /// `None` for a document with no packet, one whose packet states no `pdfuaid:part`, and one
    /// whose packet this tree cannot read: an unparsable packet states nothing a reader of
    /// ISO 16684-1's grammar can call an identification.
    #[must_use]
    pub fn of(document: &Document) -> Option<Self> {
        // not a repair: a packet that does not parse states no identification, and `None` is
        // that answer rather than a value read in its place.
        Self::in_packet(&Xmp::document(document)?.ok()?)
    }

    /// The claim `packet` states, if any.
    #[must_use]
    pub fn in_packet(packet: &Xmp) -> Option<Self> {
        let read = |local: &str| {
            packet
                .text(PDFUAID, local)
                .map(|text| text.trim().to_owned())
        };
        Some(Self {
            part: read("part")?,
            revision: read("rev"),
            amendment: read("amd"),
            corrigenda: read("corr"),
        })
    }

    /// The claim's part, where it is the integer Table 1 makes it.
    #[must_use]
    pub fn part_number(&self) -> Option<u32> {
        // not a repair: a part that is no integer is reported as itself by [`Self::part`].
        self.part.parse().ok()
    }

    /// The claim by the name a person knows it: `PDF/UA-1`, or `PDF/UA-2 (2024)`.
    #[must_use]
    pub fn name(&self) -> String {
        match &self.revision {
            Some(revision) => format!("PDF/UA-{} ({revision})", self.part),
            None => format!("PDF/UA-{}", self.part),
        }
    }
}

/// Something a writer did that it cannot show keeps the part the input claimed.
///
/// Each is named by the requirement it may break, so the loss a person is told is a sentence
/// about the standard and not about this program's source.
///
/// It is not `Copy`: [`Unshown::PartNotMet`] carries the findings it was cut over (ADR 7853).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Unshown {
    /// An annotation was added that the structure tree does not hold (part 1 section 7.18.1, part 2
    /// section 8.9.2.1), on a page whose `/Tabs` is not written for it (part 1 section 7.18.3).
    #[error(
        "an annotation was added outside the structure tree (ISO 14289-1 7.18.1, ISO 14289-2 \
         8.9.2.1)"
    )]
    AnnotationsOutsideTree,
    /// An annotation was added with no `/Contents`, and part 1 section 7.18.1 says "Any annotation
    /// that does not have a Contents key in its dictionary shall have an alternative description";
    /// or, in a part 2 file, with less of one than part 2 asks of its type — section 8.9.2.4.8's
    /// ink annotation, "A Contents entry describing the author’s intent shall be provided", and
    /// sections 8.9.2.4.12 and 8.9.2.4.19 (ADR 4765). The description is the person's to write,
    /// not this program's to compose.
    #[error(
        "an annotation was added with no /Contents describing it and no alternative description \
         (ISO 14289-1 7.18.1, ISO 14289-2 8.9.2.4)"
    )]
    AnnotationUndescribed,
    /// An annotation was added that the claimed part refuses by its type or by what its type must
    /// state: part 1 section 7.18.2's `TrapNet`, part 2 section 8.9.1's deprecated types, and part
    /// 2 section 8.9.2.4.10's file specification without `/AFRelationship` (ADR 4765).
    #[error(
        "an annotation was added that the part refuses by its type (ISO 14289-1 7.18.2, ISO \
         14289-2 8.9.1, 8.9.2.4.10)"
    )]
    AnnotationTypeRefused,
    /// A markup annotation was added to a part 2 file stating an `/RC` whose text is not its
    /// `/Contents`, which section 8.9.2.3 asks be "textually equivalent" (ADR 4824). Both are the
    /// person's or the imported file's words, and choosing between them is not this program's.
    #[error(
        "an annotation was added whose rich text and /Contents state different text (ISO \
         14289-2 8.9.2.3)"
    )]
    RichTextNotContents,
    /// An annotation was added whose appearance names a font that embeds no program (part 1
    /// section 7.21.4.1, part 2 section 8.4.5.5.1); the font is the appearance's construction,
    /// and embedding one is not something this save does.
    #[error(
        "an annotation was added whose appearance uses a font that is not embedded (ISO 14289-1 \
         7.21.4.1, ISO 14289-2 8.4.5.5.1)"
    )]
    AppearanceFontNotEmbedded,
    /// A field's value was written with an appearance that shows its text in a font that embeds
    /// no program (part 1 section 7.21.4.1, part 2 section 8.4.5.5.1): the font is the one the
    /// producer's `/DA` names from `/DR`, which ISO 32000-2 §12.7.4.3 has the appearance built
    /// from, and the file holds no program for it (ADR 4989).
    #[error(
        "a field's value was written in its default appearance's font, which is not embedded \
         (ISO 14289-1 7.21.4.1, ISO 14289-2 8.4.5.5.1)"
    )]
    FieldFontNotEmbedded,
    /// A field's value was written in its default appearance's font, which the viewer draws from a
    /// face of this machine's whose licence — its `OS/2` `fsType` — forbids embedding it, so no
    /// program for it can go into the file (part 1 section 7.21.4.1, part 2 section 8.4.5.5.1;
    /// ADR 5493). The face's vendor's restriction, not the document's.
    #[error(
        "a field's value was written in its default appearance's font, drawn from a face of this \
         machine's whose licence (its OS/2 fsType) forbids embedding it (ISO 14289-1 7.21.4.1, \
         ISO 14289-2 8.4.5.5.1)"
    )]
    FieldFontEmbeddingForbidden,
    /// Pages were carried in whose marked content the structure tree does not hold (part 1 section 7.1,
    /// part 2 section 8.2.2).
    #[error(
        "pages were carried in whose content the structure tree does not hold (ISO 14289-1 7.1, \
         ISO 14289-2 8.2.2)"
    )]
    PagesCarriedUntagged,
    /// A page was deleted and the structure elements naming its content were not pruned
    /// (ISO 32000-2 §14.7.5.4).
    #[error(
        "a page was deleted and the structure elements naming its content stay (ISO 32000-2 \
         14.7.5.4)"
    )]
    DeletedContentStillTagged,
    /// `dc:title` was removed or emptied (part 1 section 7.1, part 2 section 8.11.1).
    #[error("dc:title was removed (ISO 14289-1 7.1, ISO 14289-2 8.11.1)")]
    TitleRemoved,
    /// The writer writes no metadata packet, so the identification has no home in its output
    /// (part 1 and part 2 clause 5).
    #[error("this operation writes no metadata stream, which clause 5 makes the claim's home")]
    MetadataNotCarried,
    /// Documents were joined that do not all state the same identification, so the output can
    /// claim no part every one of them was made to meet (part 1 and part 2 clause 5).
    #[error(
        "the joined documents do not all claim the same part of PDF/UA (ISO 14289-1 and ISO \
         14289-2 clause 5), so the output claims none"
    )]
    SourcesClaimDifferently,
    /// A document using the generic heading `H` was joined to one using only numbered headings,
    /// and part 1 section 7.4.4 says "All documents shall be either strongly or weakly
    /// structured, but not both".
    #[error(
        "a document using the generic heading H was joined to one using only numbered headings \
         (ISO 14289-1 7.4.4: strongly or weakly structured, but not both)"
    )]
    HeadingsMixed,
    /// Content was removed from a tagged page, or a mark drawn on one, and the structure tree was
    /// not brought into line with it (part 1 section 7.1, part 2 section 8.2.2).
    #[error(
        "content was removed from or drawn onto a tagged page without the structure tree being \
         brought into line (ISO 14289-1 7.1, ISO 14289-2 8.2.2)"
    )]
    RedactedContentUnreconciled,
    /// A redaction removed part of what a `Figure` or a `Formula` shows and kept the rest, and the
    /// element's alternate description and replacement text went with the removed part, which
    /// they described too (`doc/questions/A1767`). Part 1 section 7.3 says "Figure tags shall
    /// include an alternative representation or replacement text", and a description of what is
    /// left would be text this program composes.
    #[error(
        "a redaction removed part of what a Figure or Formula shows, and its alternate \
         description went with it (ISO 14289-1 7.3 and 7.7, ISO 14289-2 8.2.5.28.2)"
    )]
    FigureUndescribed,
    /// An archival conversion replaced a page's content with a photograph of it. The page is
    /// photographed only where the file states its text nowhere a reader can name it, so no
    /// alternate description of the photograph can be written without inventing it (part 1
    /// section 7.3, part 2 section 8.2.5.28.2), and the elements that named the page's content no
    /// longer name anything on it (part 1 section 7.1, part 2 section 8.2.2).
    #[error(
        "an archival conversion replaced a page's content with a photograph of it, whose text the \
         file states nowhere, so the photograph has no alternate description and the page's \
         elements name nothing on it (ISO 14289-1 7.1 and 7.3, ISO 14289-2 8.2.2 and 8.2.5.28.2)"
    )]
    PagePhotographed,
    /// An archival conversion made a rewrite that changes something the part reads.
    #[error("an archival conversion made the rewrite `{rewrite}`, which changes {reads}")]
    ArchivalRewrite {
        /// The rewrite, by the stable word the conversion's report names it with.
        rewrite: &'static str,
        /// What of the part it changes, with the clause that reads it.
        reads: &'static str,
    },
    /// The document does not meet the part it claims, as [`check`] reads it, so a writer that
    /// changes nothing the part reads still cannot carry the claim into its output (doc/todo/81:
    /// a file never claims a part it does not meet). The findings, and what the rest of the PDF
    /// world tolerates of them, travel with it (ADR 7853).
    #[error(
        "the document does not meet the part it claims, as its own dictionaries state it, so the \
         output cannot claim it either: {0}"
    )]
    PartNotMet(Shortfall),
    /// The output's numbered headings, in its logical order, do not begin at `H1` or descend by
    /// skipping a level, where the source's did not (ISO 14289-1 section 7.4.2,
    /// [`numbered_sequence_met`]): a piece that starts inside a chapter is the standing example.
    #[error(
        "the output's numbered headings do not begin with H1, or descend past a level (ISO \
         14289-1 7.4.2)"
    )]
    HeadingSequence,
    /// Text was written whose natural language nothing in the output determines: the catalog
    /// states no `/Lang`, and this program cannot know what language a person's title or a file's
    /// description is in (ISO 14289-1 section 7.2, "Natural language" ... "shall be determined";
    /// ISO 14289-2 section 8.4.4). [`language_undetermined`] asks it.
    #[error(
        "text was written whose natural language nothing determines: the catalog states no /Lang \
         (ISO 14289-1 7.2, ISO 14289-2 8.4.4)"
    )]
    LanguageUndetermined,
    /// A page was taken out that held some of a table's rows and not all, and the rows left do not
    /// lay out as a table where the source's did ([`table_breaches`]): a cell's `/RowSpan` reaches
    /// a row that went, or a cell of a row that went spanned rows that stay. ISO 32000-1 Table 349
    /// makes `/RowSpan` the number of rows of the enclosing table the cell spans, and rewriting it
    /// would state a table its producer did not (ADR 4681).
    #[error(
        "a page was taken out that held part of a table, and the rows left do not lay out as a \
         table (ISO 32000-1 Tables 337 and 349, ISO 14289-2 8.2.5.26)"
    )]
    TableCut,
}

/// What [`check`] found unmet in a document that claims a part, kept for the person told the claim
/// was cut: every finding, and the ecosystem's tolerance of those that carry one (ADR 7853, the
/// shape ADR 7789 gave a conversion's decided row).
///
/// Never empty: [`Shortfall::of`] is the one way to build it, and it answers `None` where the
/// reading finds nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shortfall {
    unmet: Vec<Unmet>,
}

impl Shortfall {
    /// What of `claim`'s part [`check`] finds unmet in `document`, or `None` where it finds
    /// nothing.
    #[must_use]
    pub fn of(document: &Document, claim: &Claim) -> Option<Self> {
        let unmet = check(document, claim);
        (!unmet.is_empty()).then_some(Self { unmet })
    }

    /// Every finding, in the order [`check`] returned it.
    #[must_use]
    pub fn unmet(&self) -> &[Unmet] {
        &self.unmet
    }

    /// What the rest of the PDF world tolerates of the findings, or `None` where no finding
    /// carries a tolerance ([`Unmet::tolerated`]). It moves no verdict: the claim is cut over a
    /// tolerated finding exactly as over any other.
    #[must_use]
    pub fn tolerated(&self) -> Option<Tolerances> {
        let mut each: Vec<&'static crate::tolerance::Tolerance> = Vec::new();
        let mut places = 0_usize;
        for tolerance in self.unmet.iter().filter_map(Unmet::tolerated) {
            places = places.saturating_add(1);
            if !each.contains(&tolerance) {
                each.push(tolerance);
            }
        }
        (places > 0).then_some(Tolerances {
            wholly: places == self.unmet.len(),
            places,
            each,
        })
    }
}

/// The findings in one sentence: each distinct one once, with how often it was found, then what
/// is tolerated of them. A document with many elements breaching one requirement reads as that
/// requirement and a count, not as a list as long as its tree.
impl std::fmt::Display for Shortfall {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut distinct: Vec<(String, usize)> = Vec::new();
        for finding in &self.unmet {
            let said = finding.to_string();
            match distinct.iter_mut().find(|(seen, _)| *seen == said) {
                Some((_, count)) => *count = count.saturating_add(1),
                None => distinct.push((said, 1)),
            }
        }
        for (index, (said, count)) in distinct.iter().enumerate() {
            let separator = if index == 0 { "" } else { "; " };
            if *count == 1 {
                write!(formatter, "{separator}{said}")?;
            } else {
                write!(formatter, "{separator}{said} ({count} times)")?;
            }
        }
        if let Some(tolerated) = self.tolerated() {
            write!(formatter, " — {tolerated}")?;
        }
        Ok(())
    }
}

/// The tolerances a [`Shortfall`]'s findings carry, as ADR 7789's `Tolerated` carries a decided
/// row's: whether every finding carries one, how many do, and each distinct one with its
/// evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tolerances {
    /// Whether every finding carries a tolerance.
    pub wholly: bool,
    /// How many findings carry one.
    pub places: usize,
    /// Each distinct tolerance, in the order the findings carried it.
    pub each: Vec<&'static crate::tolerance::Tolerance>,
}

/// What a person reads after the findings: the count, each tolerance with the record that argued
/// it, and that the claim is cut all the same — evidence about the ecosystem never weakens a
/// verdict (`doc/questions/A2355`'s amendment).
impl std::fmt::Display for Tolerances {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "tolerated elsewhere at {} finding(s){}: ",
            self.places,
            if self.wholly { ", every finding" } else { "" }
        )?;
        for (index, tolerance) in self.each.iter().enumerate() {
            let separator = if index == 0 { "" } else { "; " };
            write!(
                formatter,
                "{separator}{} ({})",
                tolerance.tolerated, tolerance.argued_in
            )?;
        }
        write!(
            formatter,
            " (evidence about the ecosystem, not a reading of ISO 14289, so the claim is cut all \
             the same)"
        )
    }
}

/// Whether text a writer adds without a language of its own would have none: the catalog states
/// no non-empty `/Lang`, the default ISO 32000-2 §14.9.2.2 makes the language of every text string
/// and content item that declares none. An update that writes `dc:title` as `x-default` alone, or
/// an annotation's `/Contents`, then writes text no reader can say the language of — which a
/// source that tagged each of its own strings does not do (ADR 4582).
#[must_use]
pub fn language_undetermined(document: &Document) -> bool {
    let Ok(catalog) = document.catalog() else {
        return true;
    };
    let lang = document.get_key(&catalog, "Lang");
    lang.as_string().is_none_or(<[u8]>::is_empty)
}

/// Whether `language` is a language tag, which is what ISO 32000-2 §14.9.2.2 makes a language
/// identifier: "a Language-Tag as defined in BCP 47", judged by RFC 5646 section 2.1's grammar
/// through [`crate::structure::well_formed_language_tag`], the one grammar this project keeps
/// (ADR 0724). Well-formedness and not the registry: a tag a person's host states is theirs, and a
/// subtag registered after this program was built is still a tag (ADRs 4941, 5126).
#[must_use]
pub fn is_language_tag(language: &str) -> bool {
    crate::structure::well_formed_language_tag(language)
}

/// How a removed identification left the output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum How {
    /// The `pdfuaid` properties were cut from the packet and every other byte of it kept.
    Identification,
    /// The packet could not be edited, so a packet stating nothing took its place: the whole of
    /// the document's metadata went with the claim.
    WholePacket(xmp::WriteError),
    /// The writer carries no packet into its output, so the identification went with it.
    NotCarried,
}

/// What became of a claim, as one writer settled it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Settlement {
    /// The input claimed no part of PDF/UA.
    Unclaimed,
    /// The output claims what the input did, and the writer did nothing it cannot show keeps it.
    Kept(Claim),
    /// The output claims nothing, and this says what it lost and why.
    Removed {
        /// What the input claimed.
        claim: Claim,
        /// Why the writer could not keep it. Never empty.
        because: Vec<Unshown>,
        /// How the identification left the output.
        how: How,
    },
}

impl Settlement {
    /// The named loss a person is told of, where the claim was removed.
    #[must_use]
    pub fn loss(&self) -> Option<String> {
        let Self::Removed {
            claim,
            because,
            how,
        } = self
        else {
            return None;
        };
        let reasons: Vec<String> = because.iter().map(ToString::to_string).collect();
        let whole = match how {
            How::WholePacket(error) => format!(
                "; the packet could not be edited ({error}), so it was replaced by one stating \
                 nothing"
            ),
            How::Identification | How::NotCarried => String::new(),
        };
        Some(format!(
            "{} identification removed: {}{whole}",
            claim.name(),
            reasons.join("; ")
        ))
    }
}

/// The settlement of a writer that keeps the packet and changes nothing the part reads.
#[must_use]
pub fn carried(document: &Document) -> Settlement {
    Claim::of(document).map_or(Settlement::Unclaimed, Settlement::Kept)
}

/// The settlement of a writer whose output carries no metadata packet.
#[must_use]
pub fn not_carried(claim: Option<Claim>) -> Settlement {
    match claim {
        None => Settlement::Unclaimed,
        Some(claim) => Settlement::Removed {
            claim,
            because: vec![Unshown::MetadataNotCarried],
            how: How::NotCarried,
        },
    }
}

/// `packet` settled: the bytes to write, and what became of its claim.
///
/// For a writer that edits the packet itself — the archive's conversion. Where `because` is empty
/// or the packet claims nothing, the bytes are `packet`'s.
#[must_use]
pub fn settle_packet(packet: &[u8], because: &[Unshown]) -> (Vec<u8>, Settlement) {
    // not a repair: a packet that does not parse claims nothing, and is written as it was.
    let Some(claim) = Xmp::parse(packet).ok().as_ref().and_then(Claim::in_packet) else {
        return (packet.to_vec(), Settlement::Unclaimed);
    };
    if because.is_empty() {
        return (packet.to_vec(), Settlement::Kept(claim));
    }
    let (bytes, how) = match xmp::remove(packet, &identification()) {
        Ok(bytes) => (bytes, How::Identification),
        Err(error) => (xmp::empty_packet(), How::WholePacket(error)),
    };
    (
        bytes,
        Settlement::Removed {
            claim,
            because: because.to_vec(),
            how,
        },
    )
}

/// Settles the claim of a document a §7.5.6 update is about to be appended to.
///
/// `replacements` is the update as the writer built it. The claim read is the one the *output*
/// will state — the packet the update replaces where it replaces one, else the document's own —
/// and where `because` is not empty and there is a claim, the update gains the packet with the
/// claim cut from it, at the object the catalog names. ISO 32000-2 §7.3.8.1 makes every stream an
/// indirect object, so a catalog's `/Metadata` stream always has an object number to write.
#[must_use]
pub fn settle_update(
    document: &Document,
    because: &[Unshown],
    replacements: &mut BTreeMap<ObjectId, Object>,
) -> Settlement {
    let Some((id, base, packet)) = output_packet(document, replacements) else {
        return Settlement::Unclaimed;
    };
    let (bytes, settlement) = settle_packet(&packet, because);
    if matches!(settlement, Settlement::Removed { .. }) {
        replacements.insert(id, metadata_stream(&base, bytes));
    }
    settlement
}

/// The catalog's metadata stream as the update will leave it: its object, its dictionary and its
/// decoded packet.
fn output_packet(
    document: &Document,
    replacements: &BTreeMap<ObjectId, Object>,
) -> Option<(ObjectId, Dictionary, Vec<u8>)> {
    let current = |id: ObjectId| {
        // not a repair: an object the update does not write is the file's.
        replacements
            .get(&id)
            .cloned()
            .unwrap_or_else(|| document.get(id))
    };
    let root = document
        .trailer()
        .get("Root")
        .and_then(Object::as_reference);
    let catalog = root
        .map(|root| pdf_syntax::place_of(root, current).1)
        .as_ref()
        .and_then(Object::as_dict)
        .cloned()
        // not a repair: an unreadable catalog has no packet to settle.
        .or_else(|| document.catalog().ok())?;
    let named = catalog.get("Metadata").and_then(Object::as_reference)?;
    // Where the stream is and not where it is named, so that the packet cut of its claim takes the
    // place of the one that states it (ADR 10362).
    let (id, stream) = pdf_syntax::place_of(named, current);
    let stream = stream.as_stream().cloned()?;
    let packet = document.decoded_stream_data(&stream)?;
    Some((id, stream.dict.clone(), packet.to_vec()))
}

/// The decoded packet of `document`'s catalog `/Metadata`, for a writer that carries it into a file
/// of its own — `split`, `pages` and `merge` — and settles it there with [`settle_packet`].
///
/// `None` where the catalog names no metadata stream or its data cannot be decoded: a packet that
/// cannot be read states no claim ([`Claim::of`]), so there is nothing of the part to carry.
#[must_use]
pub fn catalog_packet(document: &Document) -> Option<Vec<u8>> {
    // not a repair: an unreadable catalog has no packet, which is the answer `None` gives.
    let catalog = document.catalog().ok()?;
    let stream = document.get_key(&catalog, "Metadata");
    let stream = stream.as_stream()?;
    Some(document.decoded_stream_data(stream)?.to_vec())
}

/// Which of part 1 section 7.4's two kinds of heading a document's structure tree uses.
///
/// Part 1 section 7.4.4 says "All documents shall be either strongly or weakly structured, but not
/// both", and lets a strongly structured document use numbered headings too, so the census a
/// writer joining documents needs is which of them use the generic `H` and which use numbered
/// headings alone: a strongly structured document joined to one that may be weakly structured is
/// a document this program cannot show is either.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Headings {
    /// An element whose standard type, after §14.7.3's role map, is the generic `H`.
    pub generic: bool,
    /// An element whose standard type is a numbered heading, `H1` and up.
    pub numbered: bool,
}

impl Headings {
    /// The census of `document`'s structure tree; nothing used where it states none.
    #[must_use]
    pub fn of(document: &Document) -> Self {
        let mut headings = Self::default();
        let Some(tree) = crate::structure::Tree::of(document) else {
            return headings;
        };
        for (_, child) in tree.walk(document).items {
            let crate::structure::Child::Element(element) = child else {
                continue;
            };
            match tree.standard_role(document, &element) {
                Some(crate::structure::StandardType::UnnumberedHeading) => headings.generic = true,
                Some(crate::structure::StandardType::Heading(_)) => headings.numbered = true,
                _ => {}
            }
        }
        headings
    }

    /// The levels of `document`'s numbered headings, `H1` as 1, in §14.8.2's logical reading
    /// order — the structure tree's own, depth first ([`crate::structure::Tree::walk`]).
    #[must_use]
    pub fn numbered_levels(document: &Document) -> Vec<u32> {
        let Some(tree) = crate::structure::Tree::of(document) else {
            return Vec::new();
        };
        tree.walk(document)
            .items
            .into_iter()
            .filter_map(|(_, child)| match child {
                crate::structure::Child::Element(element) => {
                    match tree.standard_role(document, &element) {
                        Some(crate::structure::StandardType::Heading(level)) => Some(level),
                        _ => None,
                    }
                }
                _ => None,
            })
            .collect()
    }

    /// Whether documents of these censuses, joined, use the generic heading in one and numbered
    /// headings alone in another — [`Unshown::HeadingsMixed`].
    #[must_use]
    pub fn mixed(censuses: &[Self]) -> bool {
        censuses.iter().any(|census| census.generic)
            && censuses
                .iter()
                .any(|census| census.numbered && !census.generic)
    }
}

/// Whether numbered heading levels, in logical order, are a sequence ISO 14289-1 section 7.4.2
/// allows a document that is not strongly structured: "If any heading tags are used, H1 shall be
/// the first", and a descending sequence "shall proceed in strict numerical order and shall not
/// skip an intervening heading level".
///
/// So each level is at most one deeper than the one before it, the first counting as following a
/// level 0; a return to any shallower level is free, as the clause's NOTE 3 shows with "H1 H2 H3 H4
/// H3 H4 H3 H4 H2 H3". Section 7.4.3 applies the same to `H7` and up. ISO 14289-2 states no such
/// sequence (its section 8.2.5.12, NOTE 2), so only part 1 asks this.
#[must_use]
pub fn numbered_sequence_met(levels: &[u32]) -> bool {
    let mut previous = 0_u32;
    for level in levels {
        if *level > previous.saturating_add(1) {
            return false;
        }
        previous = *level;
    }
    true
}

/// The one revision of ISO 14289-2 there is: the 2024 edition.
///
/// Part 2 clause 5: "The value of pdfuaid:rev shall be the four digits of the year of publication
/// or revision." A file conforming to this edition states its year. A later revision is a
/// document this reading has not read, and a file claiming one is refused for the reason
/// [`Unmet::UnknownPart`] refuses a part this reading does not know; a year in which no edition
/// was published names nothing (ADR 4861).
const PART_2_REVISION: &str = "2024";

/// The prefix both parts' clause 5 requires: "The required schema namespace prefix is pdfuaid."
const PDFUAID_PREFIX: &str = "pdfuaid";

/// Each identification property the packet spells with a prefix other than the one both parts'
/// clause 5 requires (ADR 4861).
///
/// XMP binds a property by its namespace, and [`Claim`] reads the claim that way; but clause 5
/// identifies one prefix as required, which ISO 16684-1's prefix-is-not-a-name rule leaves a
/// standard free to do, so the spelling is a requirement of its own, read beside the claim.
fn identification_prefixes(document: &Document, unmet: &mut Vec<Unmet>) {
    // not a repair: a packet that does not parse states no identification and is the claim's
    // absence, which [`Claim::of`] has already answered.
    let Some(properties) =
        catalog_packet(document).and_then(|packet| Xmp::parse_detail(&packet).ok())
    else {
        return;
    };
    for property in properties {
        if property.name.namespace == PDFUAID
            && PROPERTIES.contains(&property.name.local.as_str())
            && property.prefix != PDFUAID_PREFIX
        {
            let breach = Unmet::IdentificationPrefix {
                property: property.name.local,
                prefix: property.prefix,
            };
            if !unmet.contains(&breach) {
                unmet.push(breach);
            }
        }
    }
}

/// The four identification properties, by namespace and local name.
fn identification() -> Vec<xmp::Name> {
    PROPERTIES
        .iter()
        .map(|local| xmp::Name {
            namespace: PDFUAID.to_owned(),
            local: (*local).to_owned(),
        })
        .collect()
}

/// ISO 32000-2 §14.3.2's metadata stream holding `packet`, keeping `base`'s other entries.
///
/// Written unfiltered, as the packet it replaces need not have been: a filter would have to be
/// applied again, and a packet is text a person may want to read.
#[must_use]
pub fn metadata_stream(base: &Dictionary, packet: Vec<u8>) -> Object {
    let mut dict = Dictionary::new();
    for (key, value) in base.iter() {
        if !matches!(
            key.as_bytes(),
            b"Filter" | b"DecodeParms" | b"DL" | b"Length"
        ) {
            dict.insert(key.clone(), value.clone());
        }
    }
    dict.insert(
        PdfName::new(&b"Type"[..]),
        Object::Name(PdfName::new(&b"Metadata"[..])),
    );
    dict.insert(
        PdfName::new(&b"Subtype"[..]),
        Object::Name(PdfName::new(&b"XML"[..])),
    );
    // not a repair: `xmp`'s writers refuse a packet past its `MAX_BYTES`, far below `i64::MAX`.
    let length = i64::try_from(packet.len()).unwrap_or(i64::MAX);
    dict.insert(PdfName::new(&b"Length"[..]), Object::Integer(length));
    Object::Stream(Arc::new(Stream {
        dict,
        data: packet.into(),
        decryption_failed: false,
    }))
}

/// One requirement of the claimed part this module's reading finds unmet.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Unmet {
    /// `pdfuaid:part` is not 1 or 2 (part 1 and part 2 clause 5).
    #[error("pdfuaid:part is {0:?}, which names no part this reading knows")]
    UnknownPart(String),
    /// Part 2's `pdfuaid:rev` is absent or not the year of the edition it claims, 2024 (ISO
    /// 14289-2 clause 5; ADR 4861).
    #[error(
        "pdfuaid:rev is not 2024, the year of ISO 14289-2's publication (ISO 14289-2 clause 5)"
    )]
    Revision,
    /// An identification property is spelled with a prefix other than `pdfuaid`, which both
    /// parts' clause 5 requires (ADR 4861).
    #[error(
        "pdfuaid:{property} is spelled with the prefix {prefix:?}, and clause 5 requires pdfuaid"
    )]
    IdentificationPrefix {
        /// The property's local name: `part`, `rev`, `amd` or `corr`.
        property: String,
        /// The prefix the packet spelled it with, empty where it used none.
        prefix: String,
    },
    /// An encrypted part 1 file's encryption dictionary states no `/P`, or one whose tenth bit is
    /// clear (ISO 14289-1 section 7.16; ADR 4864).
    #[error(
        "the encryption dictionary's /P does not set bit 10, which ISO 14289-1 7.16 requires so \
         that assistive technology may extract the content"
    )]
    AccessibilityPermission,
    /// Part 1's XFA form is dynamic: its `config` packet's `dynamicRender` is `required` (ISO
    /// 14289-1 section 7.15; ADR 4862).
    #[error("the XFA form is dynamic: its dynamicRender is \"required\" (ISO 14289-1 7.15)")]
    DynamicXfa,
    /// Part 2's interactive form dictionary holds an XFA resource (ISO 14289-2 section 8.10.1;
    /// ADR 4862).
    #[error("the interactive form dictionary holds an XFA resource (ISO 14289-2 8.10.1)")]
    XfaPresent,
    /// A part 2 `Form` element encloses this many widget annotations, more than one (ISO 14289-2
    /// section 8.10.1; ADR 4862).
    #[error("a Form element encloses {0} widget annotations, more than one (ISO 14289-2 8.10.1)")]
    FormWidgets(usize),
    /// A part 1 file paints a reference `XObject`, a form stating `/Ref` (ISO 14289-1 section
    /// 7.20; ADR 4863).
    #[error("the form XObject {form} is a reference XObject (ISO 14289-1 7.20)")]
    ReferenceXObject {
        /// The form, as `n g R`.
        form: String,
    },
    /// A form holding content items of its own is incorporated into the structure in a way
    /// ISO 32000-2 §14.7.5.2 forbids (part 1 section 7.20, part 2 section 6.2; ADR 4863).
    #[error(
        "the form XObject {form} {breach} (ISO 32000-2 14.7.5.2, by ISO 14289-{part} {})",
        if *part == 1 { "7.20" } else { "6.2" }
    )]
    FormIncorporation {
        /// The part claimed.
        part: u32,
        /// The form, as `n g R`.
        form: String,
        /// How it breaks the subclause.
        breach: FormBreach,
    },
    /// The catalog has no `/StructTreeRoot` (ISO 32000-2 §14.7.2).
    #[error("the catalog states no /StructTreeRoot")]
    NoStructureTree,
    /// Part 2's structure tree root does not hold one `Document` in the PDF 2.0 namespace as its
    /// only child (ISO 14289-2 section 8.2.5.2).
    #[error(
        "the structure tree root's only child is not one Document in the PDF 2.0 namespace (ISO \
         14289-2 8.2.5.2)"
    )]
    DocumentRoot,
    /// `/MarkInfo /Marked` is not true (ISO 32000-2 §14.7.1, Table 353).
    #[error("/MarkInfo /Marked is not true")]
    NotMarked,
    /// The packet states no `dc:title`, or an empty one (part 1 section 7.1, part 2 section 8.11.1).
    #[error("the metadata states no dc:title")]
    NoTitle,
    /// `/ViewerPreferences /DisplayDocTitle` is not true (part 1 section 7.1, part 2 section 8.11.2).
    #[error("/ViewerPreferences /DisplayDocTitle is not true")]
    TitleNotDisplayed,
    /// An annotation part 1 section 7.18.1 binds has no `/StructParent`.
    #[error("page {page}: an annotation is outside the structure tree (ISO 14289-1 7.18.1)")]
    AnnotationUntagged {
        /// The page, counted from 1.
        page: usize,
    },
    /// An annotation's `/StructParent` names no parent-tree entry whose element holds an object
    /// reference to it (ISO 32000-2 §14.7.5.4, Table 358).
    #[error(
        "page {page}: an annotation's /StructParent names no element that references it \
         (ISO 32000-2 14.7.5.4)"
    )]
    AnnotationMisfiled {
        /// The page, counted from 1.
        page: usize,
    },
    /// An annotation part 1 section 7.18.1 binds has neither `/Contents` nor an `/Alt` stating a
    /// description on its element (ADR 4733).
    #[error(
        "page {page}: an annotation has no /Contents and no /Alt stating a description (ISO \
         14289-1 7.18.1)"
    )]
    AnnotationUndescribed {
        /// The page, counted from 1.
        page: usize,
    },
    /// An annotation part 1 section 7.18.1 binds is filed under an element of the wrong type: a
    /// `Link` under ISO 32000-1:2008, 14.8.4.4.2's `Link` (section 7.18.5), a `Widget` under its
    /// Table 340's `Form` (section 7.18.4), and every other under its 14.8.4.4.3's `Annot`
    /// (section 7.18.1).
    #[error(
        "page {page}: a {subtype} annotation is filed under an element that is not {wanted} \
         (ISO 14289-1 {})",
        match *wanted { "Link" => "7.18.5", "Form" => "7.18.4", _ => "7.18.1" }
    )]
    AnnotationElement {
        /// The page, counted from 1.
        page: usize,
        /// The annotation's `/Subtype`.
        subtype: String,
        /// The standard type its element should have.
        wanted: &'static str,
    },
    /// A link annotation part 1 section 7.18.1 binds has no `/Contents` stating a description
    /// (section 7.18.5).
    #[error("page {page}: a link states no description in /Contents (ISO 14289-1 7.18.5)")]
    LinkUndescribed {
        /// The page, counted from 1.
        page: usize,
    },
    /// A `TrapNet` annotation part 1 section 7.18.1 binds (section 7.18.2).
    #[error("page {page}: a TrapNet annotation (ISO 14289-1 7.18.2)")]
    TrapNet {
        /// The page, counted from 1.
        page: usize,
    },
    /// A `PrinterMark` annotation stands in the structure tree, where section 7.18.8 makes it an
    /// incidental artifact.
    #[error("page {page}: a PrinterMark annotation is in the structure tree (ISO 14289-1 7.18.8)")]
    PrinterMarkTagged {
        /// The page, counted from 1.
        page: usize,
    },
    /// A media clip data dictionary an annotation's action plays lacks Table 274's `/CT` or
    /// `/Alt`, which part 1 section 7.18.6.2 requires.
    #[error("page {page}: a media clip data dictionary states no /{entry} (ISO 14289-1 7.18.6.2)")]
    MediaClip {
        /// The page, counted from 1.
        page: usize,
        /// The entry it lacks.
        entry: &'static str,
    },
    /// A part 1 table whose structure `Headers` and `ID` do not determine has a `TH` stating no
    /// `Scope` (ISO 14289-1 section 7.5; ADR 4756).
    #[error(
        "a table that Headers and IDs do not determine has a TH stating no Scope (ISO 14289-1 7.5)"
    )]
    HeaderScope,
    /// A part 2 element stands under a parent ISO/TS 32005 Table 5 does not list it under, or
    /// more often than the table allows (ISO 14289-2 section 8.2.4; ADR 4754).
    #[error(
        "a structure element of type {child:?} under one of type {parent:?} {breach} (ISO/TS \
         32005 Table 5, ISO 14289-2 8.2.4)"
    )]
    Containment {
        /// The parent's type, as Table 5 spells it.
        parent: String,
        /// The child's type, as Table 5 spells it.
        child: String,
        /// What the table finds.
        breach: &'static str,
    },
    /// Part 1's `/MarkInfo /Suspects` is true (ISO 14289-1 section 7.1; ADR 4755).
    #[error("/MarkInfo /Suspects is true (ISO 14289-1 7.1)")]
    Suspects,
    /// A part 1 structure type breaches section 7.1's role-map sentences (ADR 4755).
    #[error("a structure type {element:?} {breach} (ISO 14289-1 7.1)")]
    RoleMap {
        /// The element's own `/S`, or the role map's key.
        element: String,
        /// Which of the section's sentences it breaches.
        breach: &'static str,
    },
    /// A part 2 annotation breaches a sentence of section 8.9.1, 8.9.2 or 8.9.4 (ADR 4753).
    #[error("page {page}: a {subtype} annotation {breach} (ISO 14289-2 {section})")]
    AnnotationRule {
        /// The page, counted from 1.
        page: usize,
        /// The annotation's `/Subtype`.
        subtype: String,
        /// The section whose sentence it breaches.
        section: &'static str,
        /// What the sentence finds.
        breach: &'static str,
    },
    /// A structure element's type or role map breaches part 2 section 8.2.4 (ADR 4734).
    #[error("a structure element of type {element:?} {breach} (ISO 14289-2 8.2.4)")]
    StructureType {
        /// The element's own `/S`.
        element: String,
        /// Which of the section's requirements it breaches.
        breach: &'static str,
    },
    /// A structure element breaches a sentence of part 2 section 8.2.5 about its type, or of part 1
    /// section 7.9 about notes (ADR 4766).
    #[error("a structure element of type {element:?} {breach} (ISO 14289-{part} {section})")]
    TypeRule {
        /// The part whose clause it is.
        part: u32,
        /// The section whose sentence it breaches.
        section: &'static str,
        /// The first breaching element's own `/S`.
        element: String,
        /// What the sentence finds.
        breach: &'static str,
    },
    /// An optional content configuration dictionary breaches part 1 section 7.10 or part 2 section
    /// 8.7 (ADR 4767).
    #[error(
        "an optional content configuration dictionary {breach} (ISO 14289-{part} {})",
        if *part == 1 { "7.10" } else { "8.7" }
    )]
    OptionalContent {
        /// The part whose clause it is.
        part: u32,
        /// What the section finds.
        breach: &'static str,
    },
    /// A destination of this document is not a structure destination (part 2 section 8.8; ADR
    /// 4767).
    #[error("{place} goes to a destination that is not a structure destination (ISO 14289-2 8.8)")]
    Destination {
        /// What states the destination.
        place: &'static str,
    },
    /// A page with annotations states no `/Tabs` the part allows (part 1 section 7.18.3, part 2
    /// section 8.9.3.3).
    #[error("page {page}: annotations with no /Tabs the part allows")]
    TabOrder {
        /// The page, counted from 1.
        page: usize,
    },
    /// Part 1's document is not strongly structured — it uses no generic `H` — and its numbered
    /// headings are not a sequence section 7.4.2 allows ([`numbered_sequence_met`]).
    #[error(
        "the numbered headings do not begin with H1, or descend past a level (ISO 14289-1 7.4.2)"
    )]
    HeadingSequence,
    /// Part 2's catalog states no `/Lang`, or an empty one (ISO 14289-2 section 8.4.4).
    #[error("the catalog states no non-empty /Lang (ISO 14289-2 8.4.4)")]
    NoLanguage,
    /// A `/Lang` is not ISO 32000-2 §14.9.2.2's language identifier, or — part 2 section 8.4.4 —
    /// names no specific language (part 1 section 7.2).
    #[error("{at} states /Lang {value:?}, which is not a language identifier the part admits")]
    LanguageIdentifier {
        /// Where the entry stands.
        at: &'static str,
        /// What it states, or the type of object it is where that is not a string.
        value: String,
    },
    /// The catalog states no default language and a text string declares none of its own (part 1
    /// section 7.2, part 2 section 8.4.4).
    #[error("{of} is text in no declared language, and the catalog states no /Lang")]
    LanguageUndetermined {
        /// Which strings.
        of: &'static str,
    },
    /// A node of part 1's structure tree has more than one child whose standard type is the
    /// generic `H` (ISO 14289-1 7.4.4).
    #[error("an element has more than one generic H child (ISO 14289-1 7.4.4)")]
    GenericHeadings,
    /// A table, list or table of contents element of part 1 stands where, or holds what, ISO
    /// 32000-1:2008, 14.8.4's Tables 333, 336 and 337 do not describe it (part 1 sections 7.1, 7.5
    /// and 7.6; ADR 4642).
    #[error("a structure element of type {element} {breach} (ISO 32000-1 14.8.4, ISO 14289-1 7.1)")]
    Nesting {
        /// The element's standard type, after role mapping.
        element: &'static str,
        /// What of the table's description it departs from.
        breach: &'static str,
    },
    /// A font or `CMap` a page's resources name breaches one of part 1 section 7.21's or part 2
    /// section 8.4.5's rules its dictionaries decide (ADR 4650).
    #[error("the font {font} {rule} (ISO 14289-{part} {})", rule.clause(*part))]
    Font {
        /// The part whose clause it is.
        part: u32,
        /// The font's object, or the resource name of a direct one.
        font: String,
        /// The rule.
        rule: FontRule,
    },
    /// Page content stands in no tagged sequence and no artifact (part 1 section 7.1 with ISO
    /// 32000-1:2008 14.8.2.2.2, part 2 section 8.3.1).
    #[error(
        "page {page}: {what} is neither tagged nor marked as an artifact (ISO 14289-{part} {})",
        if *part == 2 { "8.3.1" } else { "7.1" }
    )]
    ContentUnmarked {
        /// The part claimed.
        part: u32,
        /// The page, counted from 1.
        page: usize,
        /// What kind of mark it is.
        what: &'static str,
    },
    /// Page content stands in an artifact sequence and a tagged one at once (part 1 section 7.1,
    /// part 2 section 8.2.2 with ISO 32000-2 §14.8.2.2.1).
    #[error(
        "page {page}: {what} is an artifact and tagged content at once (ISO 14289-{part} {})",
        if *part == 2 { "8.2.2" } else { "7.1" }
    )]
    ArtifactTagged {
        /// The part claimed.
        part: u32,
        /// The page, counted from 1.
        page: usize,
        /// What kind of mark it is.
        what: &'static str,
    },
    /// A `Figure` states no `/Alt` and no `/ActualText` (part 1 section 7.3, part 2 section
    /// 8.2.5.28.2), or a part 1 `Formula` no `/Alt` (part 1 section 7.7).
    #[error(
        "a {element} element states no alternate description (ISO 14289-{part} {})",
        match (*part, *element) { (2, _) => "8.2.5.28.2", (_, "Formula") => "7.7", _ => "7.3" }
    )]
    Undescribed {
        /// The part claimed.
        part: u32,
        /// The element's standard type.
        element: &'static str,
    },
    /// A table's cells overlap, reach past it, or — in part 2 — leave its rows or row groups
    /// irregular (ADR 4651).
    #[error("a table {breach}")]
    Table {
        /// What the table's grid shows.
        breach: TableBreach,
    },
    /// A part 2 table's header cells are not determined as ISO 32000-2 §14.8.5.7 specifies (ISO
    /// 14289-2 section 8.2.5.26; ADR 4822).
    #[error("a table {breach}")]
    TableHeaders {
        /// What the table's header cells show.
        breach: HeaderBreach,
    },
    /// A file specification in `/EmbeddedFiles` lacks an entry the part requires (part 1 section 7.11's
    /// `/F` and `/UF`, part 2 section 8.14.1's `/Desc`), or one a file attachment annotation names
    /// lacks part 2 section 8.9.2.4.10's `/AFRelationship`.
    #[error("the embedded file {name:?} states no /{entry}")]
    FileSpecification {
        /// The name tree's key.
        name: String,
        /// The entry it lacks.
        entry: &'static str,
    },
}

impl Unmet {
    /// The ecosystem's tolerance of this finding, where one has been argued (ADR 7509).
    ///
    /// **None is argued for any finding of this reading now**: the one arm that carried one, a
    /// `Caption` or `BlockQuote` holding a content item, is no longer a breach (ADR 8781). The
    /// method stays because a writer's report asks it of every finding, and a later argued arm
    /// answers here without a change of shape. **It moves no verdict** where one is given:
    /// [`check`] returns every breach it found, and a writer cuts or refuses a claim over a
    /// tolerated one exactly as over any other. `None` means no tolerance has been argued, not
    /// that the departure is breakage.
    #[must_use]
    pub fn tolerated(&self) -> Option<&'static crate::tolerance::Tolerance> {
        None
    }
}

/// What a part 1 structure tree holds that a validator should warn of and no more (ADR 8781): a
/// `BlockQuote` holding a content item directly, which ISO 32000-1:2008 14.8.4.2 forbids a
/// grouping element and which the PDF Association's Reuse working group concluded
/// (`pdf-association/pdf-issues` #873) a validator should report as a warning, because it is a
/// technical error of PDF 1.7 that producers have long made and assistive technology presents.
///
/// A warning cuts no claim: [`check`] does not return it and [`Shortfall`] does not hold it. It is
/// returned beside them for a host that tells a person what a file does that its part does not
/// quite allow. A `Caption` holding a content item is neither returned here nor by [`check`]: the
/// same conclusion finds a warning for it hard to justify.
#[must_use]
pub fn warnings(document: &Document, claim: &Claim) -> Vec<Unmet> {
    if claim.part_number() == Some(1) {
        nesting::warnings(document)
    } else {
        Vec::new()
    }
}

/// Every breach of a table's grid that `part` asks of `document`'s structure tree, each kind once
/// (ADR 4651): the reading [`check`] makes of tables, asked alone by a writer that changed a table's
/// rows and must show it kept the part (ADR 4681).
#[must_use]
pub fn table_breaches(document: &Document, part: u32) -> Vec<TableBreach> {
    let mut unmet = Vec::new();
    tables::tables(document, part, &mut unmet);
    unmet
        .into_iter()
        .filter_map(|unmet| match unmet {
            Unmet::Table { breach } => Some(breach),
            _ => None,
        })
        .collect()
}

/// What of `claim`'s part this module's reading finds unmet in `document`; empty where it finds
/// nothing. See the module documentation for what the reading covers and what it does not.
#[must_use]
pub fn check(document: &Document, claim: &Claim) -> Vec<Unmet> {
    let mut unmet = Vec::new();
    let Some(part @ (1 | 2)) = claim.part_number() else {
        unmet.push(Unmet::UnknownPart(claim.part.clone()));
        return unmet;
    };
    if part == 2 && claim.revision.as_deref() != Some(PART_2_REVISION) {
        unmet.push(Unmet::Revision);
    }
    identification_prefixes(document, &mut unmet);
    let Ok(catalog) = document.catalog() else {
        unmet.push(Unmet::NoStructureTree);
        return unmet;
    };
    if document
        .get_key(&catalog, "StructTreeRoot")
        .as_dict()
        .is_none()
    {
        unmet.push(Unmet::NoStructureTree);
    } else if part == 2 && !single_document_root(document) {
        unmet.push(Unmet::DocumentRoot);
    }
    let marked = document.get_key(&catalog, "MarkInfo");
    let marked = marked
        .as_dict()
        .map(|info| document.get_key(info, "Marked"));
    if !matches!(marked, Some(Object::Boolean(true))) {
        unmet.push(Unmet::NotMarked);
    }
    let title = Xmp::document(document)
        .and_then(Result::ok)
        .and_then(|packet| packet.title().map(str::to_owned));
    if title.is_none_or(|title| title.trim().is_empty()) {
        unmet.push(Unmet::NoTitle);
    }
    let preferences = document.get_key(&catalog, "ViewerPreferences");
    let displayed = preferences
        .as_dict()
        .map(|preferences| document.get_key(preferences, "DisplayDocTitle"));
    if !matches!(displayed, Some(Object::Boolean(true))) {
        unmet.push(Unmet::TitleNotDisplayed);
    }
    if part == 1
        && !Headings::of(document).generic
        && !numbered_sequence_met(&Headings::numbered_levels(document))
    {
        unmet.push(Unmet::HeadingSequence);
    }
    if part == 1 && !one_generic_heading_per_node(document) {
        unmet.push(Unmet::GenericHeadings);
    }
    if part == 1 {
        nesting::nesting(document, &mut unmet);
        role_map::role_map(document, &catalog, &mut unmet);
        headers::headers(document, &mut unmet);
    } else {
        namespaces::namespaces(document, &mut unmet);
        containment::containment(document, &mut unmet);
        navigation::destinations(document, &catalog, &mut unmet);
        headers::part_2(document, &mut unmet);
    }
    if part == 1 {
        security(document, &mut unmet);
    } else {
        forms::widgets_per_form(document, &mut unmet);
    }
    forms::xfa(document, part, &mut unmet);
    type_rules::type_rules(document, part, &mut unmet);
    navigation::optional_content(document, &catalog, part, &mut unmet);
    tables::tables(document, part, &mut unmet);
    fonts::fonts(document, part, &mut unmet);
    content::content(document, part, &mut unmet);
    content::descriptions(document, part, &mut unmet);
    language::language(document, &catalog, part, &mut unmet);
    annotations(document, part, &mut unmet);
    file_specifications(document, &catalog, part, &mut unmet);
    unmet
}

/// ISO 14289-1 section 7.16: "An encrypted conforming file shall contain a P key in its
/// encryption dictionary (ISO 32000-1:2008, 7.6.3.2, Table 21). The 10th bit position of the P key
/// shall be true." Bit positions count from 1 at the low-order bit, as ISO 32000-1's Table 22
/// numbers them, so the tenth is the value 512 (ADR 4864).
fn security(document: &Document, unmet: &mut Vec<Unmet>) {
    let encryption = document.get_key(document.trailer(), "Encrypt");
    let Some(encryption) = encryption.as_dict() else {
        return;
    };
    let extraction_for_access =
        matches!(document.get_key(encryption, "P"), Object::Integer(p) if p & (1 << 9) != 0);
    if !extraction_for_access {
        unmet.push(Unmet::AccessibilityPermission);
    }
}

/// ISO 14289-2 section 8.2.5.2: "The structure tree root (defined in ISO 32000-2:2020, 14.7.2) shall
/// contain a single Document structure element as its only child, as specified in ISO
/// 32000-2:2020, Annex L and ISO/TS 32005. The namespace for that element shall be specified as
/// the PDF 2.0 namespace, in accordance with ISO 32000-2:2020, 14.8.6."
///
/// The type is read after §14.8.6.2's role mapping, which is how Annex L reads it too.
fn single_document_root(document: &Document) -> bool {
    let Some(tree) = crate::structure::Tree::of(document) else {
        return false;
    };
    let children = tree.children(document, None);
    let [crate::structure::Child::Element(element)] = children.as_slice() else {
        return false;
    };
    tree.standard_role(document, element) == Some(crate::structure::StandardType::Document)
        && tree.in_pdf_2_0_namespace(document, element)
}

/// ISO 14289-1 section 7.4.4: each node of the tag tree contains at most one child `H`.
///
/// The same section lets a strongly structured document use numbered headings as well, so a
/// document using both the generic `H` and `H1` and up is not by that alone in breach of its
/// sentence that a document be strongly or weakly structured and not both (ADR 4609).
///
/// [`crate::structure::Tree::walk`] gives each element with its depth, depth first, so the
/// siblings counted at a depth are the run since the last item at a shallower one.
fn one_generic_heading_per_node(document: &Document) -> bool {
    let Some(tree) = crate::structure::Tree::of(document) else {
        return true;
    };
    let mut generic_at: Vec<u32> = Vec::new();
    for (depth, child) in tree.walk(document).items {
        generic_at.truncate(depth.saturating_add(1));
        generic_at.resize(depth.saturating_add(1), 0);
        let crate::structure::Child::Element(element) = child else {
            continue;
        };
        if tree.standard_role(document, &element)
            == Some(crate::structure::StandardType::UnnumberedHeading)
        {
            generic_at[depth] = generic_at[depth].saturating_add(1);
            if generic_at[depth] > 1 {
                return false;
            }
        }
    }
    true
}

/// Table 167's bits that part 1 section 7.18.1 and part 2 section 8.9.2.2 read.
const HIDDEN: i64 = 1 << 1;

/// Part 1 sections 7.18.1 to 7.18.8, and part 2 sections 8.9.1 to 8.9.4, page by page (ADRs 4733,
/// 4753).
fn annotations(document: &Document, part: u32, unmet: &mut Vec<Unmet>) {
    let tree = crate::structure::Tree::of(document);
    let referenced = if part == 2 {
        annotation_semantics::referenced_streams(document, tree.as_ref())
    } else {
        std::collections::BTreeSet::new()
    };
    for (index, page) in crate::Pages::new(document).every().into_iter().enumerate() {
        let Some(page) = page else { continue };
        let page_number = index.saturating_add(1);
        let annots = document.get_key(&page.dict, "Annots");
        let Some(annots) = annots.as_array() else {
            continue;
        };
        if annots.is_empty() {
            continue;
        }
        let tabs = document.get_key(&page.dict, "Tabs");
        let tabs = tabs.as_name().map(PdfName::as_bytes);
        let allowed = if part == 1 {
            matches!(tabs, Some(b"S"))
        } else {
            matches!(tabs, Some(b"A" | b"W" | b"S"))
        };
        if !allowed {
            unmet.push(Unmet::TabOrder { page: page_number });
        }
        let mut found = Found::default();
        for entry in annots {
            let annot = document.resolve(entry);
            let Some(annot) = annot.as_dict() else {
                continue;
            };
            let subtype = document.get_key(annot, "Subtype");
            let subtype = subtype.as_name().map_or_else(String::new, |name| {
                String::from_utf8_lossy(name.as_bytes()).into_owned()
            });
            if part == 1 && exempt_in_part_1(document, page.crop_box, annot, &subtype) {
                continue;
            }
            let filed = |key| {
                entry
                    .as_reference()
                    .and_then(|id| filed_element(document, key, id))
            };
            let key = document.get_key(annot, "StructParent").as_integer();
            if part == 1 && subtype == "PrinterMark" {
                // Section 7.18.8: an incidental artifact, "as if" a hidden page element — so
                // outside the tree, and bound by nothing else section 7.18 asks of an annotation.
                found.once(
                    key.and_then(filed).is_some(),
                    Unmet::PrinterMarkTagged { page: page_number },
                );
                continue;
            }
            let element = match key {
                // Part 2 section 8.9.2.2 lets any annotation be an artifact outside the tree, so its
                // absence from the tree is not, by itself, a reading this check can make.
                None => {
                    found.once(part == 1, Unmet::AnnotationUntagged { page: page_number });
                    None
                }
                Some(key) => {
                    let element = filed(key);
                    found.once(
                        entry.as_reference().is_some() && element.is_none(),
                        Unmet::AnnotationMisfiled { page: page_number },
                    );
                    element
                }
            };
            relationship(document, annot, part, page_number, unmet);
            let alternative = element
                .as_ref()
                .is_some_and(|element| stated(&document.get_key(element, "Alt")));
            let described = annot.get("Contents").is_some()
                || alternative
                || field_alternative_name(document, annot);
            if part == 1 {
                let annotation = Annotation {
                    annot,
                    subtype: &subtype,
                    element: element.as_ref(),
                    described,
                    page: page_number,
                };
                section_7_18(document, tree.as_ref(), &annotation, &mut found);
            } else {
                let placed = annotation_semantics::Placed {
                    annot,
                    subtype: &subtype,
                    element: element.as_ref(),
                    page: page_number,
                };
                annotation_semantics::section_8_9(
                    document,
                    tree.as_ref(),
                    &referenced,
                    &placed,
                    &mut found,
                );
            }
        }
        unmet.extend(found.0);
    }
}

/// Whether part 1 section 7.18.1's first sentence exempts the annotation from "the requirements of
/// this clause", read as all of clause 7.18, whose general subclause it opens (ADR 4733): a popup,
/// a hidden annotation, or one whose rectangle is outside the crop box. Part 2 has no such sentence,
/// and its section 8.9.2.4.9 reads popups (ADR 4753).
fn exempt_in_part_1(
    document: &Document,
    crop_box: [f32; 4],
    annot: &Dictionary,
    subtype: &str,
) -> bool {
    let hidden = document
        .get_key(annot, "F")
        .as_integer()
        .is_some_and(|flags| flags & HIDDEN != 0);
    let outside = rect(document, annot).is_some_and(|[x0, y0, x1, y1]| {
        let [c0, d0, c1, d1] = crop_box;
        x1 < c0 || x0 > c1 || y1 < d0 || y0 > d1
    });
    subtype == "Popup" || hidden || outside
}

/// One annotation part 1 section 7.18.1's first sentence does not exempt, as
/// [`section_7_18`] reads it.
struct Annotation<'a> {
    annot: &'a Dictionary,
    subtype: &'a str,
    /// The element its `/StructParent` files it under, where one does.
    element: Option<&'a Dictionary>,
    /// Whether it has `/Contents`, an `/Alt` stating a description, or a field's `/TU`.
    described: bool,
    /// The page, counted from 1.
    page: usize,
}

/// Part 1 sections 7.18.1, 7.18.2, 7.18.4, 7.18.5 and 7.18.6.2 of one annotation (ADR 4733).
fn section_7_18(
    document: &Document,
    tree: Option<&crate::structure::Tree>,
    annotation: &Annotation<'_>,
    found: &mut Found,
) {
    found.once(
        !annotation.described,
        Unmet::AnnotationUndescribed {
            page: annotation.page,
        },
    );
    found.once(
        annotation.subtype == "TrapNet",
        Unmet::TrapNet {
            page: annotation.page,
        },
    );
    found.once(
        annotation.subtype == "Link" && !stated(&document.get_key(annotation.annot, "Contents")),
        Unmet::LinkUndescribed {
            page: annotation.page,
        },
    );
    if let (Some(element), Some(tree)) = (annotation.element, tree) {
        let wanted = match annotation.subtype {
            "Link" => ("Link", crate::structure::StandardType::Link),
            "Widget" => ("Form", crate::structure::StandardType::Form),
            _ => ("Annot", crate::structure::StandardType::Annotation),
        };
        found.once(
            tree.standard_role(document, element).as_ref() != Some(&wanted.1),
            Unmet::AnnotationElement {
                page: annotation.page,
                subtype: annotation.subtype.to_owned(),
                wanted: wanted.0,
            },
        );
    }
    for entry in media_clips(document, annotation.annot) {
        found.once(
            true,
            Unmet::MediaClip {
                page: annotation.page,
                entry,
            },
        );
    }
}

/// What one page's annotations show of part 1 section 7.18 and part 2 section 8.9, each breach
/// once, in the order first met.
#[derive(Default)]
struct Found(Vec<Unmet>);

impl Found {
    /// Records `unmet` where `breached`, unless the page has it already.
    fn once(&mut self, breached: bool, unmet: Unmet) {
        if breached && !self.0.contains(&unmet) {
            self.0.push(unmet);
        }
    }
}

/// Whether `object` is a text string with something in it. Section 7.18.1 asks an annotation
/// without `/Contents` for "an alternative description", and section 7.18.5 a link for "an
/// alternate description via their Contents key": an empty string describes nothing (ADR 4733).
fn stated(object: &Object) -> bool {
    object.as_string().is_some_and(|text| !text.is_empty())
}

/// More actions, renditions or media clips than this behind one annotation is a file built to
/// make the walk the cost (`CLAUDE.md` principle 3).
const MAX_PLAYED: usize = 256;

/// Part 1 section 7.18.6.2: "In the media clip data dictionary, the optional CT and Alt keys (ISO
/// 32000-1:2008, 13.2.4.2, Table 274) are required."
///
/// The dictionaries read are the ones `annot` plays: its `/A` and each `/AA` action and their
/// `/Next` chains (§12.6.3), a rendition action's `/R` (§12.6.4.13), a selector rendition's `/R`
/// array and a media rendition's `/C` (§13.2.3), and a media clip section's `/D` (§13.2.4.3). The
/// keys are asked to be present, which is what the sentence says.
fn media_clips(document: &Document, annot: &Dictionary) -> Vec<&'static str> {
    let mut missing = Vec::new();
    let mut queue: Vec<Object> = vec![document.get_key(annot, "A")];
    if let Some(additional) = document.get_key(annot, "AA").as_dict() {
        queue.extend(
            additional
                .iter()
                .map(|(_, action)| document.resolve(action)),
        );
    }
    for _ in 0..MAX_PLAYED {
        let Some(object) = queue.pop() else { break };
        if let Some(items) = object.as_array() {
            queue.extend(items.iter().map(|item| document.resolve(item)));
            continue;
        }
        let Some(dict) = object.as_dict() else {
            continue;
        };
        let kind = document.get_key(dict, "S");
        match kind.as_name().map(PdfName::as_bytes) {
            Some(b"Rendition") => {
                queue.push(document.get_key(dict, "R"));
                queue.push(document.get_key(dict, "Next"));
            }
            Some(b"MR") => queue.push(document.get_key(dict, "C")),
            Some(b"SR") => queue.push(document.get_key(dict, "R")),
            Some(b"MCS") => queue.push(document.get_key(dict, "D")),
            Some(b"MCD") => {
                for entry in ["CT", "Alt"] {
                    if dict.get(entry).is_none() && !missing.contains(&entry) {
                        missing.push(entry);
                    }
                }
            }
            _ => queue.push(document.get_key(dict, "Next")),
        }
    }
    missing
}

/// Whether `annot` is a widget whose field states §12.7.4.1's `/TU`.
///
/// Part 1 section 7.18.1 asks an annotation without `/Contents` for "an alternative description as
/// required in ISO 32000-1:2008, 14.9.3", and that clause — ISO 32000-2 §14.9.3 too — names the
/// field's one: "An alternative name may be specified for an interactive form field ... This
/// alternative name, if provided, shall be specified using the TU entry of the field dictionary."
/// The part's corrigendum lists 7.18.1's fourth paragraph as clarified for widget annotations. A
/// widget is its field where the two are merged (§12.7.4.1), and otherwise its `/Parent` is the
/// field; `/TU` is not among the inheritable entries, so no further ancestor is read.
fn field_alternative_name(document: &Document, annot: &Dictionary) -> bool {
    let widget = document
        .get_key(annot, "Subtype")
        .as_name()
        .is_some_and(|subtype| subtype.as_bytes() == b"Widget");
    if !widget {
        return false;
    }
    let named = |field: &Dictionary| {
        document
            .get_key(field, "TU")
            .as_string()
            .is_some_and(|name| !name.is_empty())
    };
    if annot.get("T").is_some() {
        return named(annot);
    }
    let parent = document.get_key(annot, "Parent");
    parent.as_dict().is_some_and(named)
}

/// Part 2 section 8.9.2.4.10, which requires the file specification dictionary a file attachment
/// annotation references to include an `/AFRelationship` entry, and part 1 section 7.11, which
/// names a file attachment annotation's file beside `/EmbeddedFiles` as an embedded file whose
/// specification contains `/F` and `/UF`.
fn relationship(
    document: &Document,
    annot: &Dictionary,
    part: u32,
    page: usize,
    unmet: &mut Vec<Unmet>,
) {
    let attachment = document
        .get_key(annot, "Subtype")
        .as_name()
        .is_some_and(|subtype| subtype.as_bytes() == b"FileAttachment");
    if !attachment {
        return;
    }
    let specification = document.get_key(annot, "FS");
    if part == 1 {
        let Some(specification) = specification.as_dict() else {
            return;
        };
        if specification.get("EF").is_none() {
            return;
        }
        for entry in ["F", "UF"] {
            if specification.get(entry).is_none() {
                unmet.push(Unmet::FileSpecification {
                    name: format!("the file attachment annotation on page {page}"),
                    entry,
                });
            }
        }
        return;
    }
    if specification
        .as_dict()
        .is_some_and(|specification| specification.get("AFRelationship").is_none())
    {
        unmet.push(Unmet::FileSpecification {
            name: format!("the file attachment annotation on page {page}"),
            entry: "AFRelationship",
        });
    }
}

/// The element §14.7.5.4's parent tree gives for an object's `/StructParent` `key`, where that
/// element's `/K` holds Table 358's object reference to `annotation`.
fn filed_element(document: &Document, key: i64, annotation: ObjectId) -> Option<Dictionary> {
    // not a repair: an unreadable catalog has no parent tree to name an element.
    let catalog = document.catalog().ok()?;
    let root = document.get_key(&catalog, "StructTreeRoot");
    let parent_tree = document.get_key(root.as_dict()?, "ParentTree");
    let resolve = |object: &Object| document.resolve(object);
    let element = tree::lookup(
        parent_tree.as_dict()?,
        &tree::TreeKey::Number(key),
        &resolve,
    )?;
    let element = element.as_dict()?.clone();
    let kids = match document.get_key(&element, "K") {
        Object::Array(items) => items,
        other => vec![other].into(),
    };
    kids.iter()
        .any(|kid| {
            let kid = document.resolve(kid);
            kid.as_dict().is_some_and(|reference| {
                reference.get("Obj").and_then(Object::as_reference) == Some(annotation)
            })
        })
        .then_some(element)
}

/// An annotation's `/Rect`, normalised to `[x0, y0, x1, y1]`.
fn rect(document: &Document, annot: &Dictionary) -> Option<[f32; 4]> {
    let rect = document.get_key(annot, "Rect");
    let values: Vec<f32> = rect
        .as_array()?
        .iter()
        .filter_map(Object::as_number)
        .map(|value| {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a rectangle's coordinates compared with a page box held as f32"
            )]
            let value = value as f32;
            value
        })
        .collect();
    let [a, b, c, d] = values.as_slice() else {
        return None;
    };
    Some([a.min(*c), b.min(*d), a.max(*c), b.max(*d)])
}

/// Part 1 section 7.11's `/F` and `/UF`, and part 2 section 8.14.1's `/Desc`, on each specification of the
/// `/EmbeddedFiles` tree.
fn file_specifications(
    document: &Document,
    catalog: &Dictionary,
    part: u32,
    unmet: &mut Vec<Unmet>,
) {
    let names = document.get_key(catalog, "Names");
    let Some(names) = names.as_dict() else {
        return;
    };
    let embedded = document.get_key(names, "EmbeddedFiles");
    let Some(embedded) = embedded.as_dict() else {
        return;
    };
    let required: &[&'static str] = if part == 1 { &["F", "UF"] } else { &["Desc"] };
    for (key, value) in tree::name_pairs(embedded, &|object| document.resolve(object)) {
        let specification = document.resolve(&value);
        let Some(specification) = specification.as_dict() else {
            continue;
        };
        for entry in required {
            if specification.get(entry).is_none() {
                unmet.push(Unmet::FileSpecification {
                    name: pdf_syntax::text_string(&key),
                    entry,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests;
