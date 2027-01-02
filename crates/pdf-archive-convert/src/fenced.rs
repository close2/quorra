//! The pages that hold a fault the target refuses, found so that a site naming the step
//! `picture:page` can keep each of them as a picture (`doc/adr/2516`, ADR 9870, owner answer A694
//! item 1).
//!
//! # Why a page, and which pages
//!
//! ADR 0816's fence is that the converter never edits a producer's content stream, so a rule a
//! content stream fails (an operator the base standard does not define, a hexadecimal string with a
//! byte that is no digit, an inline image's `/I`) has no repair on the page. The last
//! resort is a picture of the page: it survives as the marks the window draws, and the fault is not
//! in them. The page is photographed by `fonts::photographed`
//! and the requirement stops being failed because the content stream that failed it is no longer
//! in the output.
//!
//! # When it is asked
//!
//! **Last.** A site's picture is taken only where nothing before it answered this document, so the
//! rows are handed in by the caller once a preparation without them has been decided
//! (`super::with_the_pictures_last`): a page whose fault another step answers keeps its text.
//!
//! This module only says **which pages**. A requirement is covered when every place the validator
//! kept for it names a page or an object that only pages reach, and the list is whole; an object
//! an annotation reaches, or a list past the validator's bound, is left to its refusal. The output
//! is held to the target afterwards (`super::hold_the_output_to_the_target`), so a page missed here
//! makes the file refused rather than wrong.

use crate::every_page::EveryPage;
use crate::unreferenced::Removal;
use std::cell::LazyCell;
use std::collections::{BTreeMap, BTreeSet};

use pdf_archive::Report;
use pdf_archive::repairs::BASE_STANDARD;
use pdf_archive::report::Outcome;
use pdf_archive::survey::Survey;
use pdf_model::Pages;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};
use pdf_syntax::repair::Site;

mod held;
mod reaching;
pub(super) mod staying;

use held::{Holding, Taken};

pub(super) use reaching::{From, Photographs, Reaching};

/// The operator row, whose pages the survey names exactly.
pub(super) const OPERATORS: &str = "graphics/only-operators-the-base-standard-defines";

/// ISO 19005-2 section 6.1.6's row for a hexadecimal string holding a byte that is no digit.
pub(super) const STRAY_BYTES: &str = "file-structure/hexadecimal-string-holds-only-digits";

/// The rows a page's content stream fails and that nothing repairs on the page, besides
/// [`OPERATORS`] (ISO 19005-2 section 6.2.2, ISO 19005-4 section 6.2.2): an inline image's
/// interpolation, a hexadecimal string holding a byte that is no digit, a glyph procedure whose
/// width the procedure contradicts, an `/ActualText` holding a Private Use character, a bound
/// name that is not UTF-8 (ISO 19005-2 section 6.1.8), and a transfer function other than the
/// identity, stated by a graphics state's `/TR` or `/TR2` or by a halftone (ISO 19005-2 section
/// 6.2.5, ISO 19005-4 section 6.2.5).
///
/// **And the four page-only faults the owner's answer A1176 adds** (`doc/adr/3996`): an inline
/// image under `LZWDecode` or `Crypt` (ISO 19005-2 section 6.1.10, ISO 19005-4 section 6.1.9), an
/// `ri` operand naming no intent ISO 32000-2 defines (ISO 19005-2 section 6.2.6) where
/// `content-as-drawn` did not write it as the intent §8.6.5.8 draws, a composite font whose `CMap`
/// is neither embedded nor predefined (ISO 19005-2 section 6.2.11.3.3, ISO 19005-4 section
/// 6.2.10.3.3), and a content stream nesting `q` past ISO 19005-2 section 6.1.13's limit. A limit
/// an *object* passes is not a page's, and keeps its refusal. A value written in a content stream
/// past the same subclause's bounds is [`VALUES`], whose pages are found apart from these, because
/// `super::integer_reals` answers its integers losing nothing and a page holding only those keeps
/// its text (ADR 7293).
pub(super) const ROWS: [&str; 14] = [
    OPERATORS,
    "graphics/inline-image-interpolation-is-off",
    STRAY_BYTES,
    "fonts/type3-glyph-procedures-state-their-width",
    "fonts/actual-text-states-no-private-use",
    "file-structure/bound-names-are-valid-utf8",
    TRANSFER,
    SECOND_TRANSFER,
    HALFTONE_TRANSFER,
    INLINE_IMAGE_FILTERS,
    RENDERING_INTENT_OPERATOR,
    CMAP_EMBEDDED,
    CMAP_PREDEFINED,
    "implementation-limits/graphics-state-nesting",
];

/// The other sites `picture:page` answers: a fault in a font, an image, a colour space, a halftone,
/// a graphics state or a group that a page's content draws with, or in a stream it is made of
/// (ADR 9870), in the order of their names.
///
/// The picture takes the page's `/Contents`, `/Resources` and `/Group`, so an object only those
/// reach leaves the file with them ([`held_pages`]). **The rows not here are the ones a picture
/// leaves failing**, each for one of four reasons: the fault is the document's (its catalog, page
/// tree, structure, metadata, attachments, encryption, signatures), the way the file is written, an
/// annotation's or a form field's, whose appearance a picture of the page's content leaves, or the
/// output intent's, by which the picture itself is read. The `DeviceRGB` and `DeviceGray` rows are
/// among the last: the archive's intent answers them, and the picture is drawn under it.
pub(super) const HELD_BY_A_PAGE: &[&str] = &[
    "file-structure/no-external-stream-data",
    "file-structure/stream-filters-are-standard",
    "fonts/charset-lists-every-glyph-in-the-program",
    "fonts/cid-system-info-agrees-with-the-cmap",
    "fonts/cid-to-gid-map-only-on-embedded-type2",
    "fonts/cid-to-gid-map-present",
    "fonts/cidfonttype0-glyphs-selected-by-cid",
    "fonts/cidset-lists-every-cid-in-the-program",
    "fonts/compact-font-programs-follow-their-format",
    "fonts/compact-font-reals-state-a-number",
    "fonts/descendant-fonts-holds-one-cidfont",
    "fonts/embedded-cmap-states-its-own-write-mode",
    "fonts/embedded-programs-define-every-glyph-shown",
    "fonts/encoding-cmap-maps-codes-to-cids",
    "fonts/font-maps-read-as-written",
    "fonts/font-programs-filed-by-their-format",
    "fonts/no-notdef-glyph-shown",
    "fonts/non-symbolic-truetype-differences-are-listed-names",
    "fonts/non-symbolic-truetype-differences-need-the-unicode-cmap",
    "fonts/non-symbolic-truetype-program-maps-every-code",
    "fonts/non-symbolic-truetype-uses-a-standard-encoding",
    "fonts/sfnt-programs-follow-their-format",
    "fonts/simple-font-states-its-widths",
    "fonts/symbolic-truetype-program-has-a-usable-cmap",
    "fonts/symbolic-truetype-states-no-encoding",
    "fonts/to-unicode-maps-every-shown-code",
    "fonts/to-unicode-present",
    "fonts/to-unicode-values-are-usable",
    "fonts/truetype-codes-reach-glyphs-by-the-standard-route",
    "fonts/type1-programs-follow-their-format",
    "fonts/vertical-metrics-agree-with-the-program",
    "fonts/widths-agree-with-the-program",
    "fonts/widths-array-covers-character-range",
    "graphics/a-transparent-page-has-a-blending-space",
    "graphics/a-transparent-page-has-a-blending-space-or-an-output-intent",
    "graphics/content-streams-have-an-explicit-resources-dictionary",
    "graphics/graphics-state-blend-modes-are-defined",
    "graphics/halftone-type-is-one-or-five",
    "graphics/icc-profiles-carry-the-tags-a-permitted-edition-requires",
    "graphics/icc-profiles-carry-the-tags-their-version-requires",
    "graphics/icc-profiles-claim-a-permitted-edition",
    "graphics/icc-profiles-conform-to-the-base-standard",
    "graphics/image-interpolation-is-off",
    "graphics/indexed-and-pattern-base-spaces-obey-the-colour-rules",
    "graphics/indexed-and-pattern-base-spaces-obey-the-colour-rules-of-part-four",
    "graphics/jpeg2000-bit-depth",
    "graphics/jpeg2000-channel-count",
    "graphics/jpeg2000-colour-specification-method",
    "graphics/jpeg2000-no-ciejab-colour-space",
    "graphics/jpeg2000-one-best-colour-space-specification",
    "graphics/jpeg2000-uses-the-baseline-feature-set",
    "graphics/named-resources-are-defined",
    "graphics/no-form-xobject-opi",
    "graphics/no-halftone-name",
    "graphics/no-halftone-origin-in-a-graphics-state",
    "graphics/no-halftone-phase-in-a-graphics-state",
    "graphics/no-icc-space-duplicating-the-output-intent-profile",
    "graphics/no-image-alternates-or-opi",
    "graphics/no-overprint-mode-one-under-icc-cmyk",
    "graphics/no-postscript-passthrough-in-a-form-xobject",
    "graphics/no-postscript-xobjects",
    "graphics/no-reference-xobjects",
    "graphics/rendering-intent-entries-name-one-of-four",
    "graphics/separation-alternate-space-does-not-duplicate-a-current-profile",
    "graphics/separation-alternate-spaces-obey-the-colour-rules",
    "graphics/separation-alternate-spaces-obey-the-colour-rules-of-part-four",
    "graphics/separations-of-one-name-agree",
    "graphics/spot-colourants-appear-in-the-colorants-dictionary",
    "graphics/transparency-group-colour-spaces-obey-the-colour-rules",
    "graphics/transparency-group-colour-spaces-obey-the-colour-rules-of-part-four",
    "implementation-limits/character-identifiers",
    "implementation-limits/devicen-colourants",
    "implementation-limits/integer-values",
    "implementation-limits/name-lengths",
    "implementation-limits/real-values",
    "implementation-limits/string-lengths",
];

/// The rows whose place may be a page object for its `/Group` or its `/Resources`, which the
/// picture takes with the page's content: a group's own rows, and those of an `ICCBased` array
/// written inside the page (ADR 11649). Any other row naming a page object names something of the
/// page that stays.
const OF_WHAT_A_PICTURE_TAKES: [&str; 8] = [
    "graphics/a-transparent-page-has-a-blending-space",
    "graphics/a-transparent-page-has-a-blending-space-or-an-output-intent",
    "graphics/transparency-group-colour-spaces-obey-the-colour-rules",
    "graphics/transparency-group-colour-spaces-obey-the-colour-rules-of-part-four",
    "graphics/icc-profiles-carry-the-tags-a-permitted-edition-requires",
    "graphics/icc-profiles-carry-the-tags-their-version-requires",
    "graphics/icc-profiles-claim-a-permitted-edition",
    "graphics/icc-profiles-conform-to-the-base-standard",
];

/// Whether the step `picture:page` is built at `site`.
pub(super) fn pictured_by_its_own_step(site: &str) -> bool {
    site == super::fonts::EMBEDDED_PROGRAMS
        || PICTURED_BY_THE_FONT_ROW.contains(&site)
        || HELD_BY_A_PAGE.contains(&site)
}

/// The sites whose pages the font row's `discard` was once read as keeping as pictures, which a
/// file written against that reading is told to name
/// (`super::Configuration::admitted_only_elsewhere`).
pub(super) const PICTURED_BY_THE_FONT_ROW: [&str; 18] = {
    let mut sites = [OPERATORS; 18];
    let mut at = 0_usize;
    while at < ROWS.len() {
        sites[at] = ROWS[at];
        at = at.saturating_add(1);
    }
    sites[14] = VALUES;
    sites[15] = BASE_STANDARD;
    sites[16] = BLENDED_PART_TWO;
    sites[17] = BLENDED_PART_FOUR;
    sites
};

/// ISO 19005-2 section 6.1.10's and ISO 19005-4 section 6.1.9's inline image filter row.
pub(super) const INLINE_IMAGE_FILTERS: &str = "file-structure/inline-image-filters";

/// ISO 19005-2 section 6.2.6's row for the `ri` operator's operand.
pub(super) const RENDERING_INTENT_OPERATOR: &str =
    "graphics/rendering-intent-operator-names-one-of-four";

/// Why a picture was not taken though its site names one, where no page refused it.
pub(super) const NO_PAGE_TAKES_IT: &str = "no picture was taken: a picture of a page takes its \
     content and what only that content draws with, and this fault is at a place no page's content \
     holds, or that an annotation's appearance draws with too, which a picture of the page's \
     content leaves in the file";

/// The row whose places name a composite font naming a `CMap` neither embedded nor predefined.
const CMAP_EMBEDDED: &str = "fonts/cmap-embedded-or-predefined";

/// The row whose places name an embedded `CMap` whose `/UseCMap` names one that is not predefined.
const CMAP_PREDEFINED: &str = "fonts/cmap-uses-only-predefined-cmaps";

/// What the failed fenced rows hold on the document's pages.
#[derive(Debug, Default)]
pub(super) struct Fenced {
    /// The pages (zero-based) each failed row holds a fault on, keyed by page. Every page here is
    /// kept as a picture, so none has an empty set: a page no row holds a fault on is absent.
    pub(super) pages: BTreeMap<usize, BTreeSet<&'static str>>,
    /// For each row, the resource entries that name what fails it on the pages that never draw with
    /// it, which leave the file beside the pictures (ADR 11609).
    unnamed: BTreeMap<&'static str, Removal>,
    /// The spellings of the operators no standard defines that the content streams used: the one
    /// kind of operator the interpreter reports and the photograph may still be taken over, since
    /// no reader draws anything for it.
    pub(super) operators: BTreeSet<String>,
    /// The annotations each page's picture is drawn with, whose marks no other step keeps
    /// ([`TakenAlong`]).
    pub(super) along: BTreeMap<usize, BTreeSet<ObjectId>>,
    /// [`TakenAlong::staying`].
    pub(super) staying: BTreeMap<ObjectId, staying::Unshown>,
    /// The rows of [`TakenAlong::of_the_marks`] the pictures answer.
    pub(super) of_the_marks: BTreeSet<&'static str>,
}

/// The rows whose pages [`Fenced::blended`] adds: the `DeviceCMYK` row of ISO 19005-2 and of ISO
/// 19005-4 section 6.2.4.3, answered on every other page by the `/DefaultCMYK` (`doc/adr/3358`,
/// ADR 6821).
pub(super) const BLENDED: [&str; 2] = [BLENDED_PART_TWO, BLENDED_PART_FOUR];

/// ISO 19005-2 section 6.2.4.3's `DeviceCMYK` row.
const BLENDED_PART_TWO: &str = "graphics/device-cmyk-needs-a-default-or-a-cmyk-output-intent";

/// ISO 19005-4 section 6.2.4.3's `DeviceCMYK` row.
const BLENDED_PART_FOUR: &str =
    "graphics/device-cmyk-needs-a-default-a-blending-space-or-a-cmyk-output-intent";

/// The one of [`BLENDED`] that is `part`'s own row.
pub(super) const fn blended_row(part: pdf_archive::Part) -> &'static str {
    match part {
        pdf_archive::Part::Two => BLENDED_PART_TWO,
        pdf_archive::Part::Four => BLENDED_PART_FOUR,
    }
}

/// The annotations a picture may take along: those a target forbids and the window shows, which the
/// output removes from their page whatever becomes of their marks (ADR 9871), and those that stay
/// whose own appearance holds the fault ([`staying`]).
///
/// A picture leaves a page's `/Annots`, so an annotation's marks are in it only where they are
/// drawn into it, and that is asked for only where neither step before the picture keeps them: a
/// fault in the appearance itself, which the page would then hold as well, or an appended page this
/// conversion cannot write.
#[derive(Debug, Default)]
pub(super) struct TakenAlong {
    /// Each page's (zero-based) annotations no annotation that stays lies under, so that drawing
    /// them into the picture keeps what the window painted over what.
    pub(super) shown: BTreeMap<usize, BTreeSet<ObjectId>>,
    /// Those of [`Self::shown`] the output keeps, each with what becomes of the appearances its page
    /// does not show; the one it does draws nothing.
    pub(super) staying: BTreeMap<ObjectId, staying::Unshown>,
    /// Those of [`Self::shown`] whose marks were to go onto an appended page none could be written
    /// as, each with each page it is on, and the row that asked for it. An annotation the picture leaves out is
    /// not here: a page kept as a picture for it would lose its text and its marks both (ADR 9946).
    pub(super) unplaced: BTreeMap<(ObjectId, usize), &'static str>,
    /// The failed rows whose own site keeps no page as a picture, and which these annotations'
    /// site answers where the fault is in nothing but their marks ([`stands_in_marks_alone`]).
    pub(super) of_the_marks: Vec<&'static str>,
}

impl TakenAlong {
    /// `page`'s dictionary with only the annotations `taken` says yes to.
    fn page_with(
        &self,
        document: &Document,
        (index, page): (usize, &Dictionary),
        taken: bool,
    ) -> Dictionary {
        let none = BTreeSet::new();
        page_with_annotations(document, page, |id| {
            self.shown.get(&index).unwrap_or(&none).contains(&id) == taken
        })
    }
}

/// `page` with the annotations `keep` says yes to and no other, in the order the page lists them.
pub(super) fn page_with_annotations(
    document: &Document,
    page: &Dictionary,
    keep: impl Fn(ObjectId) -> bool,
) -> Dictionary {
    let mut page = page.clone();
    let kept: Vec<Object> = pdf_model::page_annots(document, &page)
        .as_array()
        .into_iter()
        .flatten()
        .filter(|one| one.as_reference().is_some_and(&keep))
        .cloned()
        .collect();
    page.insert(Name::new(&b"Annots"[..]), Object::Array(kept.into()));
    page
}

impl Fenced {
    /// Adds what `row` is answered by: the pages kept as pictures for it, and the entries the other
    /// pages' resources lose.
    fn take(&mut self, row: &'static str, taken: Taken) {
        for page in taken.pages {
            self.pages.entry(page).or_default().insert(row);
        }
        if !taken.unnamed.at.is_empty() {
            self.unnamed.entry(row).or_default().take_in(taken.unnamed);
        }
    }

    /// The rows no page is a picture for: every page that holds what fails them only names it, so the
    /// entries that do leave the file and nothing else changes.
    fn answered_by_entries(&self) -> BTreeSet<&'static str> {
        self.unnamed
            .keys()
            .filter(|row| !self.pages.values().any(|held| held.contains(*row)))
            .copied()
            .collect()
    }

    /// Every entry the pages that keep their content name an object by that only pictures draw with.
    pub(super) fn entries_left_out(&self) -> Removal {
        let mut every = Removal::default();
        for of_a_row in self.unnamed.values() {
            every.take_in(of_a_row.clone());
        }
        every.answers = self.answered_by_entries();
        every
    }

    /// Adds the pages a `DeviceCMYK` mark is blended in four components on under a non-zero
    /// overprint mode, under `part`'s row of [`BLENDED`] (`super::overprint::blended_pages`,
    /// `doc/adr/3358`, ADR 6821).
    ///
    /// Unlike [`ROWS`], this row is not answered by the photographs alone: they take the pages
    /// where writing the mode 0 would move the window, and the default answers the rest. A mark
    /// in an annotation's appearance on such a page is not taken by the photograph, and the
    /// output, held to the target afterwards, is then refused rather than wrong.
    pub(super) fn blended(&mut self, survey: &Survey, part: pdf_archive::Part) {
        let row = blended_row(part);
        for page in super::overprint::blended_pages(survey) {
            self.pages.entry(page).or_default().insert(row);
        }
    }
}

/// What the repairs that keep a page's text wrote, whose pages are not photographed for it.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Written<'a> {
    /// The runs, operators and intents written as this reader draws them.
    pub(super) drawn: Option<&'a super::as_drawn::Drawn>,
    /// Whether the Type 3 widths are restated in their procedures (`doc/adr/2907`).
    pub(super) type3_restated: bool,
    /// The inline images' `/I` written false.
    pub(super) inline_smoothing: Option<&'a super::inline_smoothing::Unsmoothed>,
    /// The inline images' LZW data written as Flate.
    pub(super) inline_filters: Option<&'a super::inline_filters::Reencoded>,
    /// The named resource entries the output leaves out (`doc/adr/8437`).
    pub(super) unreferenced: Option<&'a Removal>,
    /// The names, strings and numbers written within the part's bounds (`super::limits`).
    pub(super) limits: Option<&'a super::limits::Limits>,
    /// The inks of more than one definition told apart (`super::inks`).
    pub(super) inks: Option<&'a super::inks::Inks>,
}

impl Written<'_> {
    /// Whether what a page's content states is written as `row` has it, so that the page keeps
    /// its text: every name, string and number within its bound (ADR 10628), or each definition of an
    /// ink under a name of its own (ADR 10630).
    fn names_and_values_answer(self, row: &str) -> bool {
        self.limits.is_some_and(|limits| limits.answers(row))
            || (row == super::inks::ROW && self.inks.is_some_and(super::inks::Inks::answers))
    }

    /// The pages a row that names its pages still holds a fault on: the ones left by the rewrite
    /// that answers an inline image row ([`inline_image_pages`]) where it was made, and every page
    /// the row names otherwise.
    fn pages_left(
        self,
        document: &Document,
        judgement: &pdf_archive::Judgement,
    ) -> Option<BTreeSet<usize>> {
        match (judgement.id, self.inline_filters, self.inline_smoothing) {
            (INLINE_IMAGE_FILTERS, Some(reencoded), _) => inline_image_pages(
                document,
                judgement,
                reencoded.left.keys(),
                super::inline_filters::names_lzw,
            ),
            (super::inline_smoothing::SITE, _, Some(unsmoothed)) => {
                inline_image_pages(document, judgement, unsmoothed.left.keys(), |_| true)
            }
            _ => named_pages(judgement),
        }
    }
}

/// Every page a row names, or `None` where a place names none or the list is not whole.
fn named_pages(judgement: &pdf_archive::Judgement) -> Option<BTreeSet<usize>> {
    match &judgement.outcome {
        Outcome::Failed { places, total } if places.len() == *total => {
            places.iter().map(|finding| finding.place.page).collect()
        }
        _ => None,
    }
}

/// The pages an inline image row's faults are still on after its rewrite, or `None` where they are
/// not all known.
///
/// `left` is the streams holding an image the rewrite could not write and `answers` whether it
/// answers the image at one place. A stream drawn on no page the row names is on some page this
/// reading missed, so every page the row names is then photographed.
fn inline_image_pages<'a>(
    document: &Document,
    judgement: &pdf_archive::Judgement,
    mut left: impl Iterator<Item = &'a ObjectId>,
    answers: impl Fn(&pdf_archive::Where) -> bool,
) -> Option<BTreeSet<usize>> {
    let Outcome::Failed { places, .. } = &judgement.outcome else {
        return None;
    };
    let unanswered = !judgement.named.places().iter().all(&answers);
    let first = left.next().copied();
    if first.is_none() && !unanswered && !judgement.named.cut_short() {
        return Some(BTreeSet::new());
    }
    let named = named_pages(judgement)?;
    let mut pages: BTreeSet<usize> = places
        .iter()
        .filter(|finding| !answers(&finding.place))
        .filter_map(|finding| finding.place.page)
        .collect();
    if let Some(first) = first {
        let streams = std::iter::once(first).chain(left.copied());
        let drawn = Reaching::of(document, From::Drawn).pages(streams);
        let on: BTreeSet<usize> = drawn.intersection(&named).copied().collect();
        if on.is_empty() {
            return Some(named);
        }
        pages.extend(on);
    }
    Some(pages)
}

/// The pages each failed row of `pictured` holds a fault on.
///
/// `pictured` is the rows whose site keeps its page as a picture and that nothing before it
/// answered. A row whose pages are not all known is absent from every value, so the requirement
/// keeps the refusal it had. Where `drawn_admitted_at` holds of the operators' row, `super::as_drawn`
/// wrote the number this reader draws in place of every run it salvages in the streams it could
/// read, so an operator that is such a run, in such a stream, holds no page: its page converts as
/// text (`doc/adr/2638`). A run in a stream it could not read is still in the output, and its page
/// is photographed (ADR 2803).
///
/// **An operator in a stream an annotation's appearance reaches holds no page either**, and its
/// row keeps the refusal (ADR 2803): a photograph replaces the page's `/Contents` and
/// `/Resources` and leaves its `/Annots`, so ISO 32000-2 §12.5.5's appearance stream, and every
/// form, pattern, glyph procedure and soft mask group it names, is still in the output with the
/// operator in it.
///
/// **An inline image a rewrite wrote holds no page**: its `/I` written `false`, or its LZW data
/// written as Flate, keeps the page's text, so only a page holding one the rewrite could not write
/// — another filter, a dictionary that does not read — is photographed (ADR 9855).
pub(super) fn pages(
    document: &Document,
    (input, pictured, along, refused): (
        &Report,
        &[&'static str],
        Option<&TakenAlong>,
        &BTreeSet<ObjectId>,
    ),
    survey: &Survey,
    written: Written<'_>,
    drawn_admitted_at: &dyn Fn(&str) -> bool,
) -> Fenced {
    let none = TakenAlong::default();
    let asked = |pictured: &[&'static str], along| {
        pages_with(
            document,
            (input, pictured, along, refused),
            survey,
            written,
            drawn_admitted_at,
        )
    };
    let Some(along) = along else {
        return asked(pictured, &none);
    };
    let named: Vec<&'static str> = pictured
        .iter()
        .copied()
        .filter(|row| !along.of_the_marks.contains(row))
        .collect();
    let mut found = asked(&named, &none);
    let mut with = asked(pictured, along);
    found.staying.clone_from(&along.staying);
    let content = LazyCell::new(|| Reaching::of(document, From::Everything));
    for row in &along.of_the_marks {
        // No page holding it is a fault nothing here draws, which no picture takes.
        if !with.pages.values().any(|held| held.contains(row)) {
            continue;
        }
        if input
            .failures()
            .find(|judgement| judgement.id == *row)
            .is_some_and(|judgement| stands_in_marks_alone(judgement, &content))
        {
            found.of_the_marks.insert(row);
        } else {
            for held in with.pages.values_mut() {
                held.remove(row);
            }
            with.unnamed.remove(row);
        }
    }
    if named.contains(&OPERATORS) || found.of_the_marks.contains(&OPERATORS) {
        found.operators.extend(with.operators);
    }
    for (row, unnamed) in with.unnamed {
        found.unnamed.entry(row).or_default().take_in(unnamed);
    }
    let unplaced = along
        .unplaced
        .iter()
        .map(|(&(_, page), &row)| (page, BTreeSet::from([row])));
    for (page, rows) in with.pages.into_iter().chain(unplaced) {
        // A page every row was taken from above holds nothing a site asked a picture for, and an
        // entry here is a page kept as one.
        if rows.is_empty() {
            continue;
        }
        let own = found.pages.entry(page).or_default();
        if rows.is_subset(own) {
            continue;
        }
        own.extend(rows);
        if let Some(shown) = along.shown.get(&page) {
            found.along.insert(page, shown.clone());
        }
    }
    found
}

/// Whether every object `judgement` names is one no page's content or resources reach, by a walk
/// that was not cut short, so that a row answered at its own site is not answered here at another's.
fn stands_in_marks_alone(
    judgement: &pdf_archive::Judgement,
    content: &LazyCell<Reaching, impl FnOnce() -> Reaching>,
) -> bool {
    let Outcome::Failed { places, total } = &judgement.outcome else {
        return false;
    };
    let named = &judgement.named;
    if named.cut_short() || (named.elsewhere() && places.len() != *total) {
        return false;
    }
    let Some(placed) = places
        .iter()
        .map(|finding| finding.place.object)
        .collect::<Option<Vec<ObjectId>>>()
    else {
        return false;
    };
    let mut objects = placed
        .into_iter()
        .chain(named.objects().iter().copied())
        .peekable();
    objects.peek().is_some() && !content.cut && content.pages(objects).is_empty()
}

/// [`pages`], with the annotations of `along` read as part of their page's content.
fn pages_with(
    document: &Document,
    (input, pictured, along, refused): (&Report, &[&'static str], &TakenAlong, &BTreeSet<ObjectId>),
    survey: &Survey,
    written: Written<'_>,
    drawn_admitted_at: &dyn Fn(&str) -> bool,
) -> Fenced {
    let Written {
        drawn,
        type3_restated,
        unreferenced,
        ..
    } = written;
    let mut found = Fenced::default();
    let pages_of = EveryPage::of(document);
    let annotations_reach = LazyCell::new(|| reached_from_annotations(document, along));
    let reaching = LazyCell::new(|| Reaching::with(document, From::Resources, along));
    let holding = LazyCell::new(|| Holding::of(document, along));
    for judgement in input.failures() {
        if !pictured.contains(&judgement.id) {
            continue;
        }
        let Some(row) = ROWS.iter().copied().find(|row| *row == judgement.id) else {
            if let Some(row) = HELD_BY_A_PAGE.iter().find(|row| **row == judgement.id) {
                found.take(row, held_pages(judgement, &holding).unwrap_or_default());
            }
            continue;
        };
        let drawn = drawn.filter(|_| drawn_admitted_at(row));
        // A string holding a byte this reader skipped, written without it where the page draws
        // the same, holds no page (`doc/adr/3735`).
        if (row == STRAY_BYTES && drawn.is_some_and(|drawn| drawn.strays_written))
            || written.names_and_values_answer(row)
        {
            continue;
        }
        let taken = if row == OPERATORS {
            let unwritten = || {
                survey.unlisted_operators().iter().filter(|unlisted| {
                    !drawn.is_some_and(|drawn| {
                        drawn.answers(&unlisted.spelling)
                            && !drawn.left(document, &pages_of, unlisted)
                    })
                })
            };
            let reached = &*annotations_reach;
            if unwritten().any(|unlisted| {
                unlisted
                    .place
                    .object
                    .is_some_and(|object| reached.contains(&object))
            }) {
                continue;
            }
            for unlisted in unwritten() {
                found
                    .operators
                    .insert(String::from_utf8_lossy(&unlisted.spelling).into_owned());
            }
            Taken::pages(unwritten().map(|unlisted| unlisted.page).collect())
        } else {
            let reached = &*annotations_reach;
            let left = if let Some(applies) = transfer_function_of(row) {
                transfer_pages(document, judgement, (reached, &reaching), applies).map(Taken::pages)
            } else if row == BOUND_NAMES {
                bound_name_pages(document, survey, judgement, (reached, unreferenced), along)
                    .map(Taken::pages)
            } else if (row == RENDERING_INTENT_OPERATOR
                && drawn.is_some_and(super::as_drawn::Drawn::intents_written))
                || (row == TYPE3_WIDTHS && type3_restated)
            {
                // Written as the intent §8.6.5.8 draws (`super::as_drawn`, `doc/adr/3997`), or the
                // widths restated in the procedures where the profile granted that loss
                // (`super::type3_widths`, `doc/adr/2907`): the pages keep their text and take no
                // photograph.
                continue;
            } else if row == CMAP_EMBEDDED || row == CMAP_PREDEFINED {
                // Reported at the font or at the `CMap` stream, and a stream is reached through the
                // font's `/Encoding`, which only the walk of everything follows.
                held_pages(judgement, &holding)
            } else if row == TYPE3_WIDTHS {
                type3_pages(judgement, &holding)
            } else {
                written.pages_left(document, judgement).map(Taken::pages)
            };
            let Some(left) = left else {
                continue;
            };
            left
        };
        found.take(row, taken);
    }
    if pictured.contains(&BASE_STANDARD)
        && let Some(taken) = base_standard_pages(
            document,
            input,
            drawn.filter(|_| drawn_admitted_at(BASE_STANDARD)),
            refused,
            (survey, &holding),
        )
    {
        found.take(BASE_STANDARD, taken);
    }
    if pictured.contains(&VALUES) && input.failures().any(|judgement| judgement.id == VALUES) {
        let reached = &*annotations_reach;
        for page in value_pages(document, survey, reached, written.limits).unwrap_or_default() {
            found.pages.entry(page).or_default().insert(VALUES);
        }
    }
    found
}

/// ISO 19005-2 section 6.1.13's row for the values written inside a content stream.
///
/// Not among [`ROWS`], because an integer past the part's bound is answered losing nothing where
/// it is a number's operand (`super::integer_reals`, `doc/adr/3533`): a page is photographed for
/// this row only where one of its streams states a value no period answers — a real, a string or
/// a name past its bound, or an integer where a real may not stand — so that a page whose values
/// the lossless rewrite reaches keeps its text (A1176, ADR 7293).
pub(super) const VALUES: &str = super::integer_reals::ROW;

/// The pages (zero-based) whose photographs take off every content stream stating a value of
/// [`VALUES`] that `super::integer_reals` cannot write as a real.
///
/// The walk is `super::integer_reals`' own, so the two halves of the row are told apart by one
/// reading of the streams; the photographs are then known before that rewrite settles, which
/// leaves out every stream they take (`super::integer_reals::Walked::settle`).
///
/// `None`, so the row keeps its refusal, where such a stream is one an annotation's appearance
/// reaches (a photograph leaves `/Annots`) or is drawn on no page.
fn value_pages(
    document: &Document,
    survey: &Survey,
    annotations_reach: &BTreeSet<ObjectId>,
    limits: Option<&super::limits::Limits>,
) -> Option<BTreeSet<usize>> {
    // The sentence is not read: a walk without a survey is the one refusal, and a survey is here.
    let walked = super::integer_reals::walk(
        document,
        Some(survey),
        &super::content_edits::ContentEdits::default(),
        (super::integer_reals::Bound::TheParts, limits),
        super::decision::Because::NotThisTarget(super::decision::LIMITS_IN_A_CONTENT_STREAM),
    )
    .ok()?;
    let unanswered = walked.unanswered();
    if unanswered.is_empty() {
        return Some(BTreeSet::new());
    }
    if unanswered
        .iter()
        .any(|stream| annotations_reach.contains(stream))
    {
        return None;
    }
    let drawn = Reaching::of(document, From::Drawn);
    unanswered
        .iter()
        .all(|stream| drawn.reached(*stream))
        .then(|| drawn.pages(unanswered.iter().copied()))
}

/// The holders of every repair this reader made inside a content stream that breaches ISO 19005-2
/// and ISO 19005-4 section 5.1 and that no rewrite of this converter writes out
/// (`super::base_standard::written_out_by_a_rewrite`), where the input failed that row: each a
/// page's own content or a form, pattern or glyph procedure some page's resources reach. `None`
/// where a repair names no holder.
fn content_repair_holders(
    document: &Document,
    input: &Report,
    drawn: Option<&super::as_drawn::Drawn>,
) -> Option<BTreeSet<ObjectId>> {
    if !input
        .failures()
        .any(|judgement| judgement.id == BASE_STANDARD)
    {
        return Some(BTreeSet::new());
    }
    document
        .repairs()
        .iter()
        .filter(|logged| {
            pdf_archive::repairs::breaches_row(logged.class.name, BASE_STANDARD)
                && !super::base_standard::written_out_by_a_rewrite(logged.class.name)
        })
        .filter_map(|logged| match logged.at {
            Site::Content(Some(holder))
                if super::as_drawn::WRITTEN_OUT_WHERE_DRAWN_THE_SAME
                    .contains(&logged.class.name)
                    && drawn.is_some_and(|drawn| {
                        drawn.wrote_out_of(document, holder, logged.class.name)
                    }) =>
            {
                None
            }
            Site::Content(holder) => Some(holder),
            _ => None,
        })
        .collect()
}

/// **What has to go for section 5.1 to be answered by pictures** (`doc/adr/3557`, ADR 11609), over the
/// three kinds of fault it finds that no rewrite of this converter answers:
///
/// - a repair this reader made inside a page's content stream, or inside a form, pattern or glyph
///   procedure the page holds. It is in the output only while that stream is, and what the window drew
///   is the page with the repair made (A694 item 3);
/// - a stream of `refused`, whose data the base standard does not admit and this reader does not
///   read whole: a function, an image, whatever a page draws with.
///
/// - a content stream stating an integer too wide for 64 bits where no real may stand, at a part
///   whose own rows bound no value (ADR 11612): `super::integer_reals` writes every other one.
///
/// All are asked of [`Holding::taking`]. `None`, so the row keeps its refusal by the fault's name,
/// where a repair names no holder, or where one is held by no page or by an annotation that stays.
///
/// An operator [`super::as_drawn`] wrote out of every stream of its holder, where the page draws
/// the same, is answered there and photographs nothing (`doc/adr/3558`).
fn base_standard_pages(
    document: &Document,
    input: &Report,
    drawn: Option<&super::as_drawn::Drawn>,
    refused: &BTreeSet<ObjectId>,
    (survey, holding): (&Survey, &Holding<'_>),
) -> Option<Taken> {
    let holders = content_repair_holders(document, input, drawn)?;
    let mut unwritten = BTreeSet::new();
    if super::base_standard::integers_repaired(document, input)
        && !input.failures().any(|judgement| judgement.id == VALUES)
    {
        let walked = super::integer_reals::walk(
            document,
            Some(survey),
            &super::content_edits::ContentEdits::default(),
            (super::integer_reals::Bound::TheReaders, None),
            super::decision::Because::NotThisTarget(super::decision::LIMITS_IN_A_CONTENT_STREAM),
        )
        .ok()?;
        unwritten.clone_from(walked.unanswered());
    }
    if holders.is_empty() && refused.is_empty() && unwritten.is_empty() {
        return Some(Taken::default());
    }
    let (own, mut below): (BTreeSet<ObjectId>, BTreeSet<ObjectId>) = holders
        .into_iter()
        .partition(|holder| holding.index_of.contains_key(holder));
    below.extend(refused);
    below.append(&mut unwritten);
    let mut taken = holding.taking(&below)?;
    taken
        .pages
        .extend(own.iter().filter_map(|holder| holding.index_of.get(holder)));
    Some(taken)
}

/// The row whose places name a font, a `CIDFont` or a font descriptor where the name a font is
/// bound by is not UTF-8 (ISO 19005-2 section 6.1.8).
const BOUND_NAMES: &str = "file-structure/bound-names-are-valid-utf8";

/// The pages a bound-name row's faults are on, or `None` where they are not all known.
///
/// A name inside a content stream is reported at its page. A font's name is reported at the
/// object stating it — the font, its `CIDFont` or its descriptor — and where the file embeds the
/// program the name is that program's, so renaming it would make the dictionary name a font the
/// program does not (`doc/pdf-a-conversion-limits.md` section 4.7). A photograph of every page
/// whose resources reach the font takes the font out of the output with those resources: a
/// picture carries the glyphs and not their names (`doc/adr/3127`). Only a font's parts are
/// answered so: a colourant or a structure type is named from places a page's photograph does
/// not take. A font an annotation's appearance reaches keeps the refusal (ADR 2803).
///
/// **A simple font the pages render and the file embeds no program for is left to the
/// substitution** (`doc/adr/3210`): the program it embeds names the font
/// (`super::fonts::names::embedded_program_name`), which keeps the page's text, and a font it
/// refuses is photographed around where the gate allows, which takes the name with it. Where
/// every place is such a font, the row holds no page and the substitution's restatement answers
/// it.
///
/// **A font only a named resource entry no content stream states reaches holds no page either**
/// (`doc/adr/8437`): `super::unreferenced`'s removal takes it out of the output with the entry,
/// and the page keeps its content.
fn bound_name_pages(
    document: &Document,
    survey: &Survey,
    judgement: &pdf_archive::Judgement,
    (annotations_reach, unreferenced): (&BTreeSet<ObjectId>, Option<&Removal>),
    along: &TakenAlong,
) -> Option<BTreeSet<usize>> {
    let Outcome::Failed { places, total } = &judgement.outcome else {
        return None;
    };
    if places.len() != *total {
        return None;
    }
    let mut pages = BTreeSet::new();
    let mut holders = BTreeSet::new();
    for finding in places {
        match (finding.place.object, finding.place.page) {
            (Some(holder), _) if is_a_font_part(document, holder) => {
                holders.insert(holder);
            }
            (None, Some(page)) => {
                pages.insert(page);
            }
            _ => return None,
        }
    }
    let substituted = substituted_parts(document, survey);
    let stated = holders.len();
    holders.retain(|holder| !substituted.contains(holder));
    if let Some(removal) = unreferenced {
        let kept = super::fonts::reached_by_the_output(document, Some(removal));
        holders.retain(|holder| kept.contains(holder));
    }
    if holders.is_empty() {
        return (stated == 0 || !pages.is_empty()).then_some(pages);
    }
    if with_font_parts(document, annotations_reach.clone())
        .intersection(&holders)
        .next()
        .is_some()
    {
        return None;
    }
    let reaching = Reaching::with(document, From::ResourcesAndFontParts, along);
    if !holders.iter().all(|holder| reaching.reached(*holder)) {
        return None;
    }
    pages.extend(reaching.pages(holders));
    Some(pages)
}

/// The font dictionaries, and the descriptors that are objects of their own, of every simple font
/// the pages render whose descriptor names no program: the fonts the substitution embeds a
/// program into and names by it ([`bound_name_pages`]).
fn substituted_parts(document: &Document, survey: &Survey) -> BTreeSet<ObjectId> {
    let mut parts = BTreeSet::new();
    for used in survey.fonts() {
        let Some(font) = used.id else {
            continue;
        };
        let simple = document
            .get_key(&used.dict, "Subtype")
            .as_name()
            .is_some_and(|name| matches!(name.as_bytes(), b"TrueType" | b"Type1" | b"MMType1"));
        let named = used.dict.get("FontDescriptor");
        let descriptor = document.get_key(&used.dict, "FontDescriptor");
        let Some(stated) = descriptor.as_dict() else {
            continue;
        };
        let no_program = ["FontFile", "FontFile2", "FontFile3"]
            .iter()
            .all(|key| document.get_key(stated, key).is_null());
        if simple && no_program {
            parts.insert(font);
            parts.extend(named.and_then(Object::as_reference));
        }
    }
    parts
}

/// Whether `object` is a font dictionary or a font descriptor, Table 109's and Table 120's `/Type`.
fn is_a_font_part(document: &Document, object: ObjectId) -> bool {
    document.get(object).as_dict().is_some_and(|dict| {
        document
            .get_key(dict, "Type")
            .as_name()
            .is_some_and(|name| matches!(name.as_bytes(), b"Font" | b"FontDescriptor"))
    })
}

/// The parts [`with_font_parts`] adds for the one object `font`, none where it is no font.
fn font_parts(document: &Document, font: ObjectId) -> Vec<Object> {
    let object = document.get(font);
    let Some(dict) = object.as_dict() else {
        return Vec::new();
    };
    let mut parts: Vec<Object> = document
        .get_key(dict, "DescendantFonts")
        .as_array()
        .map_or_default(<[Object]>::to_vec);
    parts.extend(dict.get("FontDescriptor").cloned());
    parts
}

/// `reached` with each font's parts: a Type 0 font's descendant `CIDFont` (§9.7.6.1's
/// `/DescendantFonts`) and every font's descriptor, which the resource walk does not follow.
fn with_font_parts(document: &Document, mut reached: BTreeSet<ObjectId>) -> BTreeSet<ObjectId> {
    let mut fonts: Vec<ObjectId> = reached.iter().copied().collect();
    while let Some(font) = fonts.pop() {
        for part in font_parts(document, font) {
            if let Some(id) = part.as_reference()
                && reached.insert(id)
            {
                fonts.push(id);
            }
        }
    }
    reached
}

/// The row whose places name a Type 3 font rather than a page (ISO 19005-4 section 6.2.10.5).
const TYPE3_WIDTHS: &str = "fonts/type3-glyph-procedures-state-their-width";

/// The pages a Type 3 width row's faults are on, or `None` where they are not all known.
///
/// ISO 19005-4 section 6.2.10.5's glyph procedure width is reported at its font, which no page
/// holds; so the pages are the ones whose resources reach the font, and every one of them is
/// photographed, which leaves the font in no page of the output (A1176, `doc/adr/3996`). The
/// validator keeps every
/// object it named past the places it lists (`pdf_archive::Named`), and a font written directly
/// in a resource dictionary is reported at its page. A font an annotation's appearance reaches
/// keeps the refusal, as an operator there does, because a photograph leaves `/Annots` (ADR
/// 2803, ADR 2847).
fn type3_pages(judgement: &pdf_archive::Judgement, holding: &Holding<'_>) -> Option<Taken> {
    let Outcome::Failed { places, total } = &judgement.outcome else {
        return None;
    };
    let named = &judgement.named;
    if named.cut_short() || (named.elsewhere() && places.len() != *total) {
        return None;
    }
    let pages: BTreeSet<usize> = places
        .iter()
        .filter(|finding| finding.place.object.is_none())
        .map(|finding| finding.place.page)
        .collect::<Option<_>>()?;
    let objects: BTreeSet<ObjectId> = named.objects().iter().copied().collect();
    let mut taken = holding.taking(&objects)?;
    taken.pages.extend(pages);
    Some(taken)
}

/// What has to go for a row of [`HELD_BY_A_PAGE`] to be answered by pictures, or `None` where a
/// picture of the pages would leave a fault in the file or they are not all known ([`type3_pages`]'
/// two conditions).
fn held_pages(judgement: &pdf_archive::Judgement, holding: &Holding<'_>) -> Option<Taken> {
    let Outcome::Failed { places, total } = &judgement.outcome else {
        return None;
    };
    let named = &judgement.named;
    if named.cut_short() || (named.elsewhere() && places.len() != *total) {
        return None;
    }
    let mut pages: BTreeSet<usize> = places
        .iter()
        .filter(|finding| finding.place.object.is_none())
        .map(|finding| finding.place.page)
        .collect::<Option<_>>()?;
    let mut below: BTreeSet<ObjectId> = BTreeSet::new();
    for &object in named.objects() {
        match holding.index_of.get(&object) {
            Some(&index) if OF_WHAT_A_PICTURE_TAKES.contains(&judgement.id) => {
                pages.insert(index);
            }
            Some(_) => return None,
            None => {
                below.insert(object);
            }
        }
    }
    let mut taken = holding.taking(&below)?;
    taken.pages.extend(pages);
    (!taken.pages.is_empty() || !taken.unnamed.at.is_empty()).then_some(taken)
}

/// Every reference written in `object`, at any depth of its own arrays and dictionaries, none of
/// them followed.
fn references_of(object: &Object) -> Vec<Object> {
    let mut found = Vec::new();
    let mut inside: Vec<&Object> = vec![object];
    while let Some(next) = inside.pop() {
        match next {
            Object::Reference(_) => found.push(next.clone()),
            Object::Array(items) => inside.extend(items.iter()),
            Object::Dictionary(dict) => inside.extend(dict.iter().map(|(_, value)| value)),
            Object::Stream(stream) => inside.extend(stream.dict.iter().map(|(_, value)| value)),
            _ => {}
        }
    }
    found
}

/// The row whose places name a graphics state stating `/TR` (ISO 19005-2 section 6.2.5, ISO
/// 19005-4 section 6.2.5).
const TRANSFER: &str = "graphics/no-transfer-function-in-a-graphics-state";

/// The row whose places name a graphics state stating a `/TR2` other than `Default` (the same
/// sections).
const SECOND_TRANSFER: &str = "graphics/second-transfer-function-is-default";

/// The row whose places name the graphics state (`HT`) or the type 5 halftone (a colourant's
/// name) whose halftone states a `TransferFunction` where ISO 32000-2 §10.6.5.6 requires none, or
/// omits one it requires (ISO 19005-2 section 6.2.5; ISO 19005-4 section 6.2.5 as its erratum
/// leaves it).
const HALFTONE_TRANSFER: &str = "graphics/halftone-transfer-function-only-where-required";

/// Whether one finding of a transfer row names a function this reader applies (`Some(true)`), the
/// name `Identity` (`Some(false)`), or a place the photograph cannot answer (`None`).
type Applies = fn(&Document, &pdf_archive::Finding) -> Option<bool>;

/// The reading of a transfer row's findings, where `row` is one.
fn transfer_function_of(row: &str) -> Option<Applies> {
    match row {
        TRANSFER => Some(|document, finding| state_applies(document, finding, "TR")),
        SECOND_TRANSFER => Some(|document, finding| state_applies(document, finding, "TR2")),
        HALFTONE_TRANSFER => Some(halftone_applies),
        _ => None,
    }
}

/// Whether a graphics state's `key` is a function other than the identity.
///
/// ISO 32000-2 §8.4.5's Table 57: for `TR`, "\[t]he name Identity may be used to represent the
/// Identity function", and `TR2` is "\[s]ame as TR except that the value may also be the name
/// Default"; the validator reports no `Default`, so every other value is a function.
fn state_applies(document: &Document, finding: &pdf_archive::Finding, key: &str) -> Option<bool> {
    let state = finding.place.object?;
    let identity = document
        .get(state)
        .as_dict()
        .and_then(|dict| dict.get(key))
        .and_then(Object::as_name)
        .is_some_and(|name| name.as_bytes() == b"Identity");
    Some(!identity)
}

/// Whether the halftone a finding names states a function other than the identity, or omits the
/// one it is required to state.
///
/// The finding names the object holding the halftone and the key it is held under: `HT` on a
/// graphics state, a colourant's name on a type 5 halftone. ISO 32000-2 §10.5's second bullet has
/// the halftone's function "override the corresponding one specified by the current transfer
/// function parameter in the graphics state", so a function there is applied as a state's is. A
/// component omitting the function §10.6.5.6 requires of it is drawn as this reader draws it, and
/// the photograph is that drawing, so it is answered as a function is: nothing in the file says
/// what the omitted function would be, and the photograph claims nothing about it.
fn halftone_applies(document: &Document, finding: &pdf_archive::Finding) -> Option<bool> {
    let holder = document.get(finding.place.object?);
    let key = finding.place.name.as_deref()?;
    let halftone = document.resolve(holder.as_dict()?.get(key)?);
    let dict = match &halftone {
        Object::Dictionary(dict) => dict,
        Object::Stream(stream) => &stream.dict,
        _ => return None,
    };
    let identity = dict
        .get("TransferFunction")
        .and_then(Object::as_name)
        .is_some_and(|name| name.as_bytes() == b"Identity");
    Some(!identity)
}

/// The pages a transfer row's graphics states or halftones are reached from, or `None` where the
/// photograph does not answer the row.
///
/// ISO 32000-2 §10.5 has every processor apply the function — "the PDF processor shall apply the
/// transfer function after performing any needed conversions between colour spaces" — so the
/// window shows its result, and the page this reader draws with it applied is what the photograph
/// holds (`doc/adr/1964` section 3, `doc/adr/2889`, `doc/adr/2893`). The pages are the ones whose
/// resources reach an object stating a function other than the identity, as `reads` reads it.
/// Where every one names `Identity` the removal moves no colour and answers the row itself, so
/// nothing is photographed; an `Identity` any other page reaches would be left in the output by a
/// photograph of these, so the row keeps that answer's refusal. An object an annotation's
/// appearance reaches keeps it too, as a Type 3 font does (ADR 2847), and so does a place that
/// names no object.
fn transfer_pages(
    document: &Document,
    judgement: &pdf_archive::Judgement,
    (annotations_reach, reaching): (&BTreeSet<ObjectId>, &Reaching),
    reads: Applies,
) -> Option<BTreeSet<usize>> {
    let Outcome::Failed { places, total } = &judgement.outcome else {
        return None;
    };
    if places.len() != *total {
        return None;
    }
    let mut functions: BTreeSet<ObjectId> = BTreeSet::new();
    let mut identity: BTreeSet<ObjectId> = BTreeSet::new();
    for finding in places {
        let holder = finding.place.object?;
        if reads(document, finding)? {
            functions.insert(holder);
        } else {
            identity.insert(holder);
        }
    }
    if functions.is_empty() {
        return None;
    }
    let pages = reaching.pages_taking(&functions, annotations_reach)?;
    let left = identity.is_disjoint(annotations_reach)
        && reaching.pages(identity.iter().copied()).is_subset(&pages);
    left.then_some(pages)
}

/// How many objects [`reached_from_annotations`] visits before it stops; past it the walk keeps
/// what it found, and an operator in a stream it did not reach is photographed over and still
/// held to the target afterwards, which refuses a file the photograph left failing.
const MOST_REACHED: usize = 1 << 16;

/// Every stream an annotation's appearance reaches: the appearance streams themselves (§12.5.5's
/// Table 168) and, through each one's `/Resources`, every form `XObject`, pattern, Type 3 glyph
/// procedure and soft mask group below them.
fn reached_from_annotations(document: &Document, along: &TakenAlong) -> BTreeSet<ObjectId> {
    let mut queue: Vec<Object> = Vec::new();
    for (index, page) in Pages::new(document).every().into_iter().enumerate() {
        let Some(page) = page else {
            continue;
        };
        let staying = along.page_with(document, (index, &page.dict), false);
        queue.extend(super::rewrite::appearance_streams(document, &staying));
    }
    reached_from(document, queue)
}

/// Every object `queue`'s references reach through `/Resources`, glyph procedures and soft mask
/// groups, bounded at [`MOST_REACHED`].
fn reached_from(document: &Document, mut queue: Vec<Object>) -> BTreeSet<ObjectId> {
    let mut reached = BTreeSet::new();
    while let Some(next) = queue.pop() {
        if reached.len() >= MOST_REACHED {
            break;
        }
        let Some(id) = next.as_reference() else {
            continue;
        };
        if !reached.insert(id) {
            continue;
        }
        queue.extend(followed(document, id));
    }
    reached
}

/// What the walk follows from the object `id`: a halftone's components, a font's glyph procedures
/// and what its own `/Resources` names.
fn followed(document: &Document, id: ObjectId) -> Vec<Object> {
    #[cfg(test)]
    super::counted::one(super::counted::Work::ObjectReached);
    let mut below = Vec::new();
    let object = document.get(id);
    let dict = match &object {
        Object::Stream(stream) => &stream.dict,
        Object::Dictionary(dict) => dict,
        _ => return below,
    };
    // A type 5 halftone's components (ISO 32000-2 §10.6.5.6's Table 132), where this object is
    // one: the halftone row names the type 5 halftone, and its components are below it.
    if document.get_key(dict, "HalftoneType").as_integer() == Some(5) {
        below.extend(dict.iter().map(|(_, component)| component.clone()));
    }
    // A Type 3 font's glyph procedures, where this object is one.
    if let Some(procedures) = document.get_key(dict, "CharProcs").as_dict() {
        below.extend(procedures.iter().map(|(_, procedure)| procedure.clone()));
    }
    if let Some(resources) = document.get_key(dict, "Resources").as_dict() {
        resource_entries(document, resources, &mut below);
    }
    below
}

/// The entries of one resource dictionary the walk follows: its forms, patterns and fonts, and the
/// soft mask groups its graphics states name.
fn resource_entries(document: &Document, resources: &Dictionary, queue: &mut Vec<Object>) {
    for category in ["XObject", "Pattern", "Font"] {
        if let Some(entries) = document.get_key(resources, category).as_dict() {
            queue.extend(entries.iter().map(|(_, entry)| entry.clone()));
        }
    }
    if let Some(states) = document.get_key(resources, "ExtGState").as_dict() {
        // The states themselves, for the transfer rows that name them, and each state's
        // halftone (Table 57's `HT`), for the halftone row that names a type 5 halftone.
        queue.extend(states.iter().map(|(_, state)| state.clone()));
        for (_, state) in states.iter() {
            let state = document.resolve(state);
            queue.extend(state.as_dict().and_then(|state| state.get("HT").cloned()));
            let group = state
                .as_dict()
                .map(|state| document.get_key(state, "SMask"))
                .and_then(|mask| mask.as_dict().and_then(|mask| mask.get("G").cloned()));
            queue.extend(group);
        }
    }
}
