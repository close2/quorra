//! The content-stream fences of the decision table: the rows refused because the bytes their
//! requirement fails are inside a content stream the producer wrote, whatever the identifier's
//! prefix, and the gate [`super::decide`] keeps in front of the whole table for a syntax failure
//! inside one. `doc/pdfa-blocking-issues.md` section 5 is the same family.
//!
//! Whichever of [`super::REMEDIES`], [`super::CONDITIONAL`], [`super::SHAPES`] and
//! [`super::refused_by_name_rows`] this family has rows for reads them beside every other family's, and
//! the dispatch in [`super`] reads only those four tables, so where a row is written decides
//! nothing about its answer (`doc/adr/2634`).

use pdf_archive::Judgement;
use pdf_archive::Outcome;

use super::super::prepare::Prepared;
use super::super::rewrite::Rewrite;
use super::{
    Answer, Authorisations, Because, Conditional, Decision, Loss, Losses, Remedy, answer_of,
};

/// The operator row, where a run this reader draws as a number is answered by writing the number.
const OPERATORS: &str = "graphics/only-operators-the-base-standard-defines";

/// This family's rows of [`super::REMEDIES`].
pub(super) const REMEDIES: &[Remedy] = &[
    // ISO 19005-2 section 6.2.2, ISO 19005-4 section 6.2.2, where the operator is a run ISO
    // 32000-2 §7.3.3 spells as no number and this reader draws a number for (`doc/adr/1004`):
    // the number written in its place, at the loss `content-as-drawn` (`doc/adr/2638`). Every
    // other operator keeps the fence's refusal, so [`run_written_as_drawn`] routes on what
    // `super::super::as_drawn` found, as [`CONDITIONAL`] says.
    Remedy {
        requirement: OPERATORS,
        answer: Answer::Mechanical(Rewrite::RunWrittenAsDrawn),
    },
    // ISO 19005-4 section 6.2.10.8: an `/ActualText` holding a Private Use character, where an
    // object states it, is removed at the loss `actual-text-private-use`; ISO 32000-2 §14.9.4
    // makes the entry optional, and the content is then read as its own text
    // (`super::super::actual_text`, `doc/adr/2889`). An entry inline in a content stream is the
    // fence's, and its page the photograph's.
    Remedy {
        requirement: "fonts/actual-text-states-no-private-use",
        answer: Answer::Loses(Loss::ActualTextPrivateUse, Rewrite::ActualTextRemoved),
    },
    // ISO 19005-4 section 6.2.10.5: a Type 3 glyph procedure's `d0` or `d1` width written as its
    // font's `/Widths` states it, which ISO 32000-2 §9.6.4's Table 111 asks the operand to agree
    // with and §9.2.4 already lays the page out by, at the loss `type3-width-as-drawn`; a
    // procedure two fonts reach at two widths is copied for the second (`super::super::type3_widths`,
    // `doc/adr/2907`, `doc/questions/A865`).
    Remedy {
        requirement: "fonts/type3-glyph-procedures-state-their-width",
        answer: Answer::Loses(Loss::Type3WidthAsDrawn, Rewrite::Type3WidthRestated),
    },
];

/// This family's rows of [`super::CONDITIONAL`].
pub(super) const CONDITIONAL: &[(&str, Conditional)] = &[(
    OPERATORS,
    Conditional::PerDocument(Losses::one(Loss::ContentAsDrawn)),
)];

/// The operator row's answer: the number written in place of every run where the profile
/// authorised `content-as-drawn` and every operator the survey found is such a run, the reason
/// the rewrite could not be made where it could not, and the fence's refusal otherwise, which is
/// what a profile that authorised nothing meets.
pub(super) fn run_written_as_drawn(authorised: Authorisations, prepared: &Prepared) -> Decision {
    if !authorised.grants(Loss::ContentAsDrawn) {
        return Decision::Refused(Because::TheFence(RUN_NOT_GRANTED));
    }
    match &prepared.as_drawn {
        Ok(drawn) if drawn.answers_every_operator => {
            prepared.obstacle(Rewrite::RunWrittenAsDrawn).map_or_else(
                || {
                    answer_of(
                        Answer::Loses(Loss::ContentAsDrawn, Rewrite::RunWrittenAsDrawn),
                        authorised,
                        prepared,
                    )
                },
                Decision::Refused,
            )
        }
        // A document whose unlisted operators are not all runs, or hold none, is the fence's as
        // where the loss is not granted: the remedy has nothing to answer there.
        Ok(_) => Decision::Refused(Because::TheFence(CONTENT_STREAM_IS_THE_PRODUCERS)),
        Err(because) if crate::as_drawn::reached_no_run(because) => {
            Decision::Refused(Because::TheFence(CONTENT_STREAM_IS_THE_PRODUCERS))
        }
        Err(because) => Decision::Refused(because.clone()),
    }
}

/// ISO 19005-2 section 6.1.6's row for a hexadecimal string holding a byte that is neither a
/// digit nor white space, inside a content stream, where the profile grants `content-as-drawn` and
/// `super::super::as_drawn` wrote every such string as this reader read it, the byte gone, where
/// the page draws the same (`doc/adr/3735`). §7.3.4.3 gives the byte no value and this reader
/// skips it, so the reading is this reader's and the loss is stated. `None` elsewhere.
pub(super) fn stray_bytes_written(
    judgement: &Judgement,
    authorised: Authorisations,
    prepared: &Prepared,
) -> Option<Decision> {
    (judgement.id == crate::fenced::STRAY_BYTES
        && authorised.grants(Loss::ContentAsDrawn)
        && prepared
            .as_drawn
            .as_ref()
            .is_ok_and(|drawn| drawn.strays_written))
    .then(|| {
        answer_of(
            Answer::Loses(Loss::ContentAsDrawn, Rewrite::RunWrittenAsDrawn),
            authorised,
            prepared,
        )
    })
}

/// ISO 19005-2 section 6.2.6's row for an `ri` operand naming no intent ISO 32000-2 defines, where
/// the profile grants `content-as-drawn` and `super::super::as_drawn` wrote every such operand as
/// `RelativeColorimetric`, the intent §8.6.5.8 says a processor uses for a name it does not
/// recognise, where the page draws the same (owner answer A1176, `doc/adr/3997`). The producer's
/// name is gone, which is the loss. `None` elsewhere, and the photograph is asked next.
pub(super) fn intents_written(
    judgement: &Judgement,
    authorised: Authorisations,
    prepared: &Prepared,
) -> Option<Decision> {
    (judgement.id == crate::fenced::RENDERING_INTENT_OPERATOR
        && authorised.grants(Loss::ContentAsDrawn)
        && prepared
            .as_drawn
            .as_ref()
            .is_ok_and(crate::as_drawn::Drawn::intents_written))
    .then(|| {
        answer_of(
            Answer::Loses(Loss::ContentAsDrawn, Rewrite::RunWrittenAsDrawn),
            authorised,
            prepared,
        )
    })
}

/// This family's rows of [`super::refused_by_name_rows`].
pub(super) const REFUSED_BY_NAME: &[(&str, Because)] = &[
    // ISO 19005-2 section 6.7.3.2 asks for space characters *inside show strings*, which is the
    // producer's page and ADR 0816's fence.
    (
        "logical-structure/word-boundaries",
        Because::TheFence(WORD_BOUNDARIES_ARE_ON_THE_PAGE),
    ),
    // ISO 19005-2 section 6.2.11.7.3's `/ActualText` is a marked-content property list or a
    // structure element's entry over a *span of a content stream*, so supplying one means
    // deciding where the span starts and ends inside the producer's page.
    (
        "fonts/actual-text-covers-private-use-characters",
        Because::TheFence(ACTUAL_TEXT_IS_ON_THE_PAGE),
    ),
    // The rules a content stream's own bytes fail, which this verb carries byte for byte. An
    // inline image's `/I` is not among them: `doc/questions/A978` answers it with
    // `super::super::inline_smoothing`, a row of `colour_and_graphics::REMEDIES`; nor is an
    // inline image's LZW data, which ADR 8453 answers with `super::super::inline_filters`.
    (
        "graphics/rendering-intent-operator-names-one-of-four",
        Because::TheFence(RENDERING_INTENT_OPERAND),
    ),
];

/// Why show strings with no spaces between words are not repaired.
const WORD_BOUNDARIES_ARE_ON_THE_PAGE: &str = "word boundaries are asked for inside the show \
     strings themselves, so supplying them means editing the producer's content stream and \
     re-deciding the glyph positioning that goes with it. ADR 0816's fence is where that stops. \
     PDF/A-2u and PDF/A-2b do not state this requirement";

/// Why a Private Use character's `/ActualText` is not supplied.
const ACTUAL_TEXT_IS_ON_THE_PAGE: &str = "an ActualText entry covers a span of a content stream, \
     so writing one means deciding where inside the producer's page that span begins and ends — \
     and its value means deciding what a character in the Private Use Area was for, which is the \
     evidence Level A exists to require rather than something to be manufactured";

/// Why a rule a content stream's own bytes fail is not repaired.
const CONTENT_STREAM_IS_THE_PRODUCERS: &str = "this requirement is failed by bytes inside a \
     content stream, which this verb carries from the source byte for byte. Meeting it means \
     editing the producer's page, and ADR 0816's fence is where that stops — \
     doc/pdf-a-conversion-limits.md section 5.2, whose list of exceptions is closed: \
     doc/questions/A50's operator spellings, applied only where a deprecation rule names one; the \
     final hexadecimal digit §7.3.4.3 assumes (doc/adr/1176); doc/questions/A978's inline image /I \
     written false under the loss image-smoothing; an integer past the bound written as the real \
     of the same value (doc/adr/3533); and, under the loss content-as-drawn, the number this \
     reader draws written in place of a run that is no number (doc/adr/2638) and an operator no \
     table defines taken out with its operands inside a BX/EX compatibility section, where \
     §7.8.2 has every reader ignore both (doc/adr/8302); and an inline image's LZWDecode data \
     written as FlateDecode inside its BI … EI, the decoded bytes the same (doc/adr/8453) — and none of them answers these bytes. A profile granting page-as-image photographs the \
     page, which leaves the stream out of the output (doc/questions/A1176), at every target but \
     PDF/A-2a, which asks for the structure of what a page shows, and at PDF/A-2u only where every \
     character shown has a Unicode value (doc/adr/9981)";

/// Why an operator the base standard does not define stays where nothing granted the loss its one
/// write takes: whether the operators are runs is surveyed only for a conversion that may write
/// them, so the sentence names the write by its condition.
const RUN_NOT_GRANTED: &str = "a content stream of this file holds an operator ISO 32000-2 does \
     not define, and the stream crosses this verb byte for byte: meeting the requirement means \
     editing the producer's page, which ADR 0816's fence stops — doc/pdf-a-conversion-limits.md \
     section 5.2. Where every such operator is a run this reader draws as a number, --authorise \
     content-as-drawn, or a profile granting it, writes that number in its place (doc/adr/2638), \
     and takes out with its operands one inside a BX/EX compatibility section, which §7.8.2 has \
     every reader ignore (doc/adr/8302); nothing here granted that loss, so whether these operators are such runs was not asked. A \
     profile granting page-as-image photographs the page, which leaves the stream out of the \
     output (doc/questions/A1176), at every target but PDF/A-2a, which asks for the structure of \
     what a page shows, and at PDF/A-2u only where every character shown has a Unicode value \
     (doc/adr/9981)";

/// Why an unrecognised `ri` operand is not restated, where an `/RI` entry's answer differs.
const RENDERING_INTENT_OPERAND: &str = "the rendering intent operator's operand names an intent \
     ISO 32000-2 does not define. §8.6.5.8 says what a processor does with such a name — it uses \
     RelativeColorimetric — so the answer is known, and the operand is inside a content stream \
     this verb carries byte for byte, which is ADR 0816's fence. The same name in a graphics \
     state's RI entry or an image dictionary's Intent entry is not refused for this reason: that \
     is an object, which this converter restates as RelativeColorimetric with nobody's \
     authorisation, naming the rewrite rendering-intent in its report. A profile granting \
     content-as-drawn writes the operand as RelativeColorimetric \
     where the page draws the same, and one granting page-as-image photographs the page at \
     PDF/A-2b and PDF/A-4 (doc/questions/A1176)";

/// The row whose repair ISO 32000-2 §7.3.4.3 states the result of.
pub(in super::super) const ODD_HEXADECIMAL_DIGITS: &str =
    "file-structure/hexadecimal-string-digits";

/// Whether this document fails [`ODD_HEXADECIMAL_DIGITS`] inside a content stream.
///
/// Asked by [`super::super::prepare`] so that the repair is worked out for the documents that need it
/// and for no others: the same failure named at an object is answered by the whole-file rewrite,
/// which writes every string in §7.3.4.3's even-digit form anyway.
pub(crate) fn odd_hexadecimal_digits_on_a_page(input: &pdf_archive::Report) -> bool {
    input
        .failures()
        .any(|judgement| judgement.id == ODD_HEXADECIMAL_DIGITS && in_a_content_stream(judgement))
}

/// A syntax rule the whole-file rewrite cannot reach, because the syntax is on a page.
pub(super) const SYNTAX_INSIDE_CONTENT: &str = "this failure is inside a content stream, which this verb \
     carries byte for byte; correcting \
     it would edit the producer's page, and ADR 0816's fence is where that stops — \
     doc/pdf-a-conversion-limits.md section 5.2";

/// Whether any place the validator kept names a page rather than an object.
///
/// `pdf_archive` records an object's own syntax at `Where::object` and a content stream's at
/// `Where::page`, so this is the question "was it on a page" asked of the report rather than of
/// the document. The list is capped, so a document failing in both kinds past the cap could be
/// read the other way; stage 3's own verdict is what catches that, and it refuses to write a
/// file that does not conform.
pub(super) fn in_a_content_stream(judgement: &Judgement) -> bool {
    let Outcome::Failed { places, .. } = &judgement.outcome else {
        return false;
    };
    places
        .iter()
        .any(|finding| finding.place.page.is_some() && finding.place.object.is_none())
}
