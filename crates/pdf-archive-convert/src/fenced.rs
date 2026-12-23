//! The pages that hold a fault of their content stream the target refuses, found so that
//! `at-least-a-scan` can photograph them (`doc/adr/2516`, owner answer A694 item 1).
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
//! This module only says **which pages**. A requirement is covered when every place the validator
//! kept for it names a page and the list is whole; one that reports an object, or a list past the
//! validator's bound, is left to its refusal, because the page that reaches the object is not
//! known from the report. The output is held to the target afterwards (`super::hold_the_output_to_the_target`),
//! so a page missed here makes the file refused rather than wrong.

use crate::every_page::EveryPage;
use std::cell::LazyCell;
use std::collections::{BTreeMap, BTreeSet};

use pdf_archive::Report;
use pdf_archive::repairs::BASE_STANDARD;
use pdf_archive::report::Outcome;
use pdf_archive::survey::Survey;
use pdf_model::Pages;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object, ObjectId};
use pdf_syntax::repair::Site;

mod reaching;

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

/// ISO 19005-2 section 6.1.10's and ISO 19005-4 section 6.1.9's inline image filter row.
pub(super) const INLINE_IMAGE_FILTERS: &str = "file-structure/inline-image-filters";

/// ISO 19005-2 section 6.2.6's row for the `ri` operator's operand.
pub(super) const RENDERING_INTENT_OPERATOR: &str =
    "graphics/rendering-intent-operator-names-one-of-four";

/// The row whose places name a composite font naming a `CMap` neither embedded nor predefined.
const CMAP_EMBEDDED: &str = "fonts/cmap-embedded-or-predefined";

/// The row whose places name an embedded `CMap` whose `/UseCMap` names one that is not predefined.
const CMAP_PREDEFINED: &str = "fonts/cmap-uses-only-predefined-cmaps";

/// What the failed fenced rows hold on the document's pages.
#[derive(Debug, Default)]
pub(super) struct Fenced {
    /// The pages (zero-based) each failed row holds a fault on, keyed by page.
    pub(super) pages: BTreeMap<usize, BTreeSet<&'static str>>,
    /// The spellings of the operators no standard defines that the content streams used: the one
    /// kind of operator the interpreter reports and the photograph may still be taken over, since
    /// no reader draws anything for it.
    pub(super) operators: BTreeSet<String>,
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
const fn blended_row(part: pdf_archive::Part) -> &'static str {
    match part {
        pdf_archive::Part::Two => BLENDED_PART_TWO,
        pdf_archive::Part::Four => BLENDED_PART_FOUR,
    }
}

impl Fenced {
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
    pub(super) unreferenced: Option<&'a super::unreferenced::Removal>,
}

impl Written<'_> {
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

/// Whether a fenced row failed at a place no inline image rewrite wrote: what is left of
/// [`ROWS`] once those two rows' own rewrites have been made.
pub(super) fn left_by_the_inline_rewrites(input: &Report, written: Written<'_>) -> bool {
    input.failures().any(|judgement| {
        ROWS.contains(&judgement.id)
            && !match judgement.id {
                INLINE_IMAGE_FILTERS => written
                    .inline_filters
                    .is_some_and(|reencoded| reencoded.obstacle().is_none()),
                super::inline_smoothing::SITE => written
                    .inline_smoothing
                    .is_some_and(|unsmoothed| unsmoothed.left.is_empty()),
                _ => false,
            }
    })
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

/// The pages each failed fenced row holds a fault on.
///
/// A row whose pages are not all known is absent from every value, so the requirement keeps the
/// refusal it had. Where `drawn` is given, `super::as_drawn` wrote the number this reader draws
/// in place of every run it salvages in the streams it could read, so an operator that is such a
/// run, in such a stream, holds no page: its page converts as text (`doc/adr/2638`). A run in a
/// stream it could not read is still in the output, and its page is photographed (ADR 2803).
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
    input: &Report,
    survey: &Survey,
    written: Written<'_>,
) -> Fenced {
    let Written {
        drawn,
        type3_restated,
        unreferenced,
        ..
    } = written;
    let mut found = Fenced::default();
    let pages_of = EveryPage::of(document);
    let mut annotations_reach: Option<BTreeSet<ObjectId>> = None;
    let reaching = LazyCell::new(|| Reaching::of(document, From::Resources));
    for judgement in input.failures() {
        let Some(row) = ROWS.iter().copied().find(|row| *row == judgement.id) else {
            continue;
        };
        // A string holding a byte this reader skipped, written without it where the page draws
        // the same, holds no page (`doc/adr/3735`).
        if row == STRAY_BYTES && drawn.is_some_and(|drawn| drawn.strays_written) {
            continue;
        }
        let pages: BTreeSet<usize> = if row == OPERATORS {
            let unwritten = || {
                survey.unlisted_operators().iter().filter(|unlisted| {
                    !drawn.is_some_and(|drawn| {
                        drawn.answers(&unlisted.spelling)
                            && !drawn.left(document, &pages_of, unlisted)
                    })
                })
            };
            let reached =
                annotations_reach.get_or_insert_with(|| reached_from_annotations(document));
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
            unwritten().map(|unlisted| unlisted.page).collect()
        } else {
            let reached =
                annotations_reach.get_or_insert_with(|| reached_from_annotations(document));
            let left = if let Some(applies) = transfer_function_of(row) {
                transfer_pages(document, judgement, (reached, &reaching), applies)
            } else if row == BOUND_NAMES {
                bound_name_pages(document, survey, judgement, (reached, unreferenced))
            } else if (row == RENDERING_INTENT_OPERATOR
                && drawn.is_some_and(super::as_drawn::Drawn::intents_written))
                || (row == TYPE3_WIDTHS && type3_restated)
            {
                // Written as the intent §8.6.5.8 draws (`super::as_drawn`, `doc/adr/3997`), or the
                // widths restated in the procedures where the profile granted that loss
                // (`super::type3_widths`, `doc/adr/2907`): the pages keep their text and take no
                // photograph.
                continue;
            } else if row == TYPE3_WIDTHS || row == CMAP_EMBEDDED || row == CMAP_PREDEFINED {
                type3_pages(judgement, reached, &reaching)
            } else {
                written.pages_left(document, judgement)
            };
            let Some(left) = left else {
                continue;
            };
            left
        };
        for page in pages {
            found.pages.entry(page).or_default().insert(row);
        }
    }
    if let Some(pages) = content_repair_pages(document, input, drawn, &reaching) {
        for page in pages {
            found.pages.entry(page).or_default().insert(BASE_STANDARD);
        }
    }
    if input.failures().any(|judgement| judgement.id == VALUES) {
        let reached = annotations_reach.get_or_insert_with(|| reached_from_annotations(document));
        for page in value_pages(document, survey, reached).unwrap_or_default() {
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
) -> Option<BTreeSet<usize>> {
    // The sentence is not read: a walk without a survey is the one refusal, and a survey is here.
    let walked = super::integer_reals::walk(
        document,
        Some(survey),
        &super::content_edits::ContentEdits::default(),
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

/// Whether the input failed section 5.1 on a repair inside a content stream that a photograph is
/// the one answer to, so that a profile granting `page-as-image` asks for the survey the
/// photographs are found in (`doc/adr/3557`).
pub(super) fn content_repaired(document: &Document, input: &Report) -> bool {
    content_repair_holders(document, input, None).is_none_or(|holders| !holders.is_empty())
}

/// **The pages section 5.1's content repairs sit on** (`doc/adr/3557`): a repair this reader made
/// inside a page's content stream, or inside a form, pattern or glyph procedure the page's
/// resources reach, is in the output only while that stream is, and a photograph takes the page's
/// `/Contents` and `/Resources` away with it. What the window drew is the page with the repair
/// made (A694 item 3).
///
/// `None`, so the row keeps its refusal by the repair's name, where a repair names no holder, or
/// where its stream is one an annotation's appearance reaches (a photograph leaves `/Annots`), or
/// reached from no page at all.
///
/// An operator [`super::as_drawn`] wrote out of every stream of its holder, where the page draws
/// the same, is answered there and photographs nothing (`doc/adr/3558`).
fn content_repair_pages(
    document: &Document,
    input: &Report,
    drawn: Option<&super::as_drawn::Drawn>,
    reaching: &LazyCell<Reaching, impl FnOnce() -> Reaching>,
) -> Option<BTreeSet<usize>> {
    let holders = content_repair_holders(document, input, drawn)?;
    if holders.is_empty() {
        return Some(BTreeSet::new());
    }
    let every = Pages::new(document).every();
    let index_of: BTreeMap<ObjectId, usize> = every
        .iter()
        .enumerate()
        .filter_map(|(index, page)| Some((page.as_ref()?.id?, index)))
        .collect();
    let (own, below): (BTreeSet<ObjectId>, BTreeSet<ObjectId>) = holders
        .into_iter()
        .partition(|holder| index_of.contains_key(holder));
    let mut pages: BTreeSet<usize> = own
        .iter()
        .filter_map(|holder| index_of.get(holder).copied())
        .collect();
    if !below.is_empty() {
        pages.extend(reaching.pages_taking(&below, &reached_from_annotations(document))?);
    }
    Some(pages)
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
    (annotations_reach, unreferenced): (&BTreeSet<ObjectId>, Option<&super::unreferenced::Removal>),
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
    let reaching = Reaching::of(document, From::ResourcesAndFontParts);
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

/// The pages a Type 3 width row's or a `CMap` row's faults are on, or `None` where they are not all
/// known.
///
/// ISO 19005-4 section 6.2.10.5's glyph procedure width is reported at its font, which no page
/// holds, and the `CMap` rows at the font or at the `CMap` stream it names; so the pages are the ones
/// whose resources reach the object, and every one of them is photographed, which leaves the
/// object in no page of the output (A1176, `doc/adr/3996`). The validator keeps every
/// object it named past the places it lists (`pdf_archive::Named`), and a font written directly
/// in a resource dictionary is reported at its page. A font an annotation's appearance reaches
/// keeps the refusal, as an operator there does, because a photograph leaves `/Annots` (ADR
/// 2803, ADR 2847).
fn type3_pages(
    judgement: &pdf_archive::Judgement,
    annotations_reach: &BTreeSet<ObjectId>,
    reaching: &Reaching,
) -> Option<BTreeSet<usize>> {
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
    let objects: BTreeSet<ObjectId> = named.objects().iter().copied().collect();
    pages.extend(reaching.pages_taking(&objects, annotations_reach)?);
    Some(pages)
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
fn reached_from_annotations(document: &Document) -> BTreeSet<ObjectId> {
    let mut queue: Vec<Object> = Vec::new();
    for page in Pages::new(document).every().into_iter().flatten() {
        queue.extend(super::rewrite::appearance_streams(document, &page.dict));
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
