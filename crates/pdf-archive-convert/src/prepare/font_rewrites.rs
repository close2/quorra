//! The fonts family of the preparations: the font objects the two Unicode requirements failed at,
//! the writing direction of each program whose metrics are restated, and the substitutions a
//! font the document does not embed is recorded under.
//!
//! They are one family because each answers a row whose requirement identifier begins `fonts/`,
//! and each starts from the same population, the font objects the validator's report names. The
//! module is not called `fonts` because the parent already reads `super::fonts`, the font
//! rewriter these preparations feed. The family's headings are `decision/fonts`'s, section 3 of
//! `doc/pdfa-blocking-issues.md`.

use super::super::ArchivePlan;
use super::super::decision::{Authorisations, Because, Loss, REMEDIES};
use super::super::fonts::{self, Directions, Metrics, Substitutes};
use super::super::rewrite::Rewrite;
use super::super::sites;
use super::super::to_unicode::unknown::UNICODE_REQUIREMENTS;
use super::{NOT_ASKED_FOR, Spare};
use pdf_archive::survey::Survey;
use pdf_syntax::Document;
use pdf_syntax::object::ObjectId;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// The resource entries that leave the file beside the pictures: `fenced`'s where every page it asks
/// for was kept as one, and none otherwise.
fn left_out_beside(
    fenced: &super::super::fenced::Fenced,
    substitutes: Option<&Substitutes>,
) -> super::super::unreferenced::Removal {
    let photographed: BTreeSet<usize> = substitutes
        .into_iter()
        .flat_map(|substitutes| &substitutes.photographed)
        .map(|taken| taken.page.saturating_sub(1))
        .collect();
    if fenced.pages.keys().all(|page| photographed.contains(page)) {
        fenced.entries_left_out()
    } else {
        super::super::unreferenced::Removal::default()
    }
}

/// Every font object the two Unicode requirements were found to fail at.
///
/// The population the derivation runs over, read off the validator's report rather than out of
/// the document: ISO 19005-2 section 6.2.11.7.2 excuses four kinds of font and which fonts those
/// are is the validator's reading, not this converter's. **Every distinct place**,
/// [`super::super::sites::places_failed`]'s, and not the thirty-two [`Outcome::Failed`](pdf_archive::Outcome::Failed) keeps
/// (`doc/adr/2616`).
///
/// # Errors
///
/// [`super::super::sites::PLACES_CUT_SHORT`]'s sentence where either requirement's place list is itself a
/// prefix, so that a derivation over it would leave fonts without a map.
pub(super) fn unicode_fonts(input: &pdf_archive::Report) -> Result<Vec<ObjectId>, &'static str> {
    let mut out: Vec<ObjectId> = Vec::new();
    for judgement in input
        .failures()
        .filter(|judgement| UNICODE_REQUIREMENTS.contains(&judgement.id))
    {
        let places = sites::places_failed(judgement).map_err(|_| sites::PLACES_CUT_SHORT)?;
        out.extend(places.iter().filter_map(|place| place.object));
    }
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

/// How many substituted fonts the `xmpMM:History` entry names before it stops listing them.
const MOST_FONTS_NAMED: usize = 8;

/// Why a font is refused rather than substituted when the caller asked for that.
///
/// `doc/pdf-a-conversion-limits.md` section 4.9's `--no-substitute`, and the sentence says which
/// of the four kinds of *no* this is — the one the caller can take back.
const SUBSTITUTION_DECLINED: &str = "this document renders a font it does not embed, and \
     --no-substitute was asked for. The default is to embed one of the faces this program ships \
     and report which, on the argument that a file whose font is not embedded has no appearance \
     of its own; the flag is for a curator who would rather be told the font is missing than be \
     given a stand-in. Drop the flag, or supply the font itself with --font";

/// Which of the two metric restatements a document's failures ask for.
///
/// Separate questions rather than one, because the two requirements are separate: ISO 19005-2
/// states only the horizontal one, so a part 2 target must leave a disagreeing `vmtx` exactly
/// where its producer left it.
pub(super) fn metric_directions(failed: &BTreeSet<&'static str>) -> Directions {
    Directions {
        widths: wanted_by(failed, Rewrite::RestateFontMetrics),
        vertical: wanted_by(failed, Rewrite::RestateVerticalFontMetrics),
    }
}

/// Whether any requirement the document failed is answered by this rewrite.
pub(crate) fn wanted_by(failed: &BTreeSet<&'static str>, rewrite: Rewrite) -> bool {
    REMEDIES.iter().any(|remedy| {
        failed.contains(remedy.requirement) && remedy.answer.rewrites().contains(&Some(rewrite))
    })
}

/// What the two font rewrites need, worked out from one content walk.
pub(super) struct PreparedFonts {
    /// The faces to embed where the file embedded none, or why none can be.
    pub(super) substitutes: Result<Substitutes, Because>,
    /// The programs whose stated advances are to be restated, or why none can be.
    pub(super) metrics: Result<Metrics, Because>,
    /// The resource entries that leave the file beside the pictures, on the pages that never draw
    /// with them; none where a page asked for was not kept as a picture (ADR 11609).
    pub(super) left_out: super::super::unreferenced::Removal,
    /// The `xmpMM:History` parameters the substitution has to record, empty where there is none.
    pub(super) recorded: String,
}

/// The sites asked what a picture may take beside its page.
///
/// Each one that keeps a picture is, and a picture taken for a forbidden annotation's marks is those
/// rows' own, whichever row failed inside the marks (ADR 9871).
fn sites_that_keep_a_picture(
    plan: &ArchivePlan,
    pictured: &[&'static str],
    blended: bool,
    with_marks: bool,
) -> Vec<&'static str> {
    let mut sites = pictured.to_vec();
    if blended {
        sites.push(super::super::fenced::blended_row(plan.target.part()));
    }
    if with_marks {
        sites.extend(super::SUBTYPE_REQUIREMENTS);
    }
    sites
}

/// What one preparation keeps as pictures of its pages.
#[derive(Clone, Copy)]
pub(super) struct KeptAsPictures<'a> {
    /// The rows whose pages are kept so ([`Provenance::pictured`](super::Provenance::pictured)).
    pub(super) rows: &'a [&'static str],
    /// The annotations those pictures are drawn with
    /// ([`Provenance::along`](super::Provenance::along)).
    pub(super) along: Option<&'a super::super::fenced::TakenAlong>,
    /// The streams section 5.1 refuses, whose pages that row is answered on (ADR 11609).
    pub(super) refused: &'a BTreeSet<ObjectId>,
    /// The pictures drawn so far ([`Provenance::pictures`](super::Provenance::pictures)).
    pub(super) drawn: Option<&'a fonts::Pictures>,
}

/// What is accepted of an embedded face: the font row's losses where it failed, and the descendant
/// row's where only that one did; each decision asks its own site for them.
fn losses_of_the_faces(plan: &ArchivePlan, failed: &BTreeSet<&'static str>) -> Authorisations {
    plan.authorised_at(if failed.contains(fonts::EMBEDDED_PROGRAMS) {
        fonts::EMBEDDED_PROGRAMS
    } else {
        fonts::DESCENDANT_ROW
    })
}

/// Works out both font rewrites, from one walk of the document's content.
///
/// **The content walk is made once and only where a font rewrite asked for it.** Both
/// preparations need the codes the content streams showed — which glyph a width belongs to is a
/// question about what was drawn — and `pdf_archive::check` has already made this walk for its
/// own rules without keeping it. Walking a second time is the cost of that seam; a document
/// whose fonts all conform pays none of it.
///
/// `failed` is every failed row with the raised ones, and `kept` what this preparation keeps as
/// pictures.
pub(super) fn prepare_fonts(
    (plan, failed, kept): (&ArchivePlan, &BTreeSet<&'static str>, KeptAsPictures<'_>),
    document: &Document,
    spare: &mut Spare,
    wants_substitutes: bool,
    wants_metrics: Directions,
    // What the checker read: the survey and the input's report; what the repairs that keep a
    // page's text wrote, so that their pages are not fenced; and whether a `/DefaultCMYK` is
    // written beside photographs of the pages a mark is blended in four components on
    // (`doc/adr/3358`).
    (survey, input, written, blended): (
        Option<&Survey>,
        &pdf_archive::Report,
        super::super::fenced::Written<'_>,
        bool,
    ),
    defined: &BTreeMap<Vec<u8>, ObjectId>,
) -> PreparedFonts {
    let (pictured, along) = (kept.rows, kept.along);
    // **The pages another site keeps as pictures** (A694 item 1, ADR 9870), which ask for the same
    // preparation a font asks for even when no font failed.
    let fenced = match survey {
        Some(survey) if blended || !pictured.is_empty() => {
            // What was written as drawn answers a row only where that row admits it (ADR 9869).
            let drawn_admitted_at =
                |row: &str| plan.authorised_at(row).grants(Loss::ContentAsDrawn);
            let mut fenced = super::super::fenced::pages(
                document,
                (input, pictured, along, kept.refused),
                survey,
                written,
                &drawn_admitted_at,
            );
            if blended {
                fenced.blended(survey, plan.target.part());
            }
            fenced
        }
        _ => super::super::fenced::Fenced::default(),
    };
    let faces = losses_of_the_faces(plan, failed);
    let of_the_fonts = plan.authorised_at(fonts::EMBEDDED_PROGRAMS);
    let keeps_pictures = !fenced.pages.is_empty();
    let keepers = sites_that_keep_a_picture(plan, pictured, blended, along.is_some());
    let taken_with_a_picture = |loss: Loss| {
        of_the_fonts.grants(loss)
            || keepers
                .iter()
                .any(|row| plan.authorised_at(row).grants(loss))
    };
    let none_drawn = fonts::Pictures::default();
    let substitutes = match (wants_substitutes || keeps_pictures, survey) {
        (true, _) if !plan.substitute_fonts => Err(Because::Declined(SUBSTITUTION_DECLINED)),
        (true, Some(survey)) => fonts::embed_faces(
            document,
            survey,
            spare,
            &fonts::Routes {
                input,
                supplied: &plan.supplied_fonts,
                pack: plan.cjk_pack.as_ref(),
                lgc: plan.lgc_pack.as_ref(),
                target: plan.target,
                counting: plan.counting(),
                gate: fonts::Gate::new(
                    plan.target,
                    (
                        plan.pictures_at(fonts::EMBEDDED_PROGRAMS),
                        taken_with_a_picture(Loss::TaggingOfPhotographedPages),
                        keeps_pictures
                            || of_the_fonts.grants(Loss::OptionalContentOfPhotographedPages),
                        plan.authorised.grants(Loss::PictureIncomplete),
                    ),
                    &fenced,
                    kept.drawn.unwrap_or(&none_drawn),
                )
                .with_characters(plan.authorised_at_any(&UNICODE_REQUIREMENTS), plan.target),
                defined,
                write_fitting: !faces.grants(Loss::SubstituteStretch),
                shipped_over_the_machines: faces.grants(Loss::MachineFace),
            },
        ),
        _ => Err(Because::NotBuiltYet(NOT_ASKED_FOR)),
    };
    // Once every font is in, the names the routes gave the descendants are known, and the Type 0
    // fonts above them can be named from them (`doc/adr/2846`).
    let substitutes = substitutes.map(|mut substitutes| {
        fonts::restate_font_names(document, input, &mut substitutes, written.unreferenced);
        substitutes
    });
    let metrics = match (wants_metrics.widths || wants_metrics.vertical, survey) {
        (true, Some(survey)) => {
            fonts::restate_metrics(document, survey, wants_metrics, plan.target, spare)
        }
        _ => Err(Because::NotBuiltYet(NOT_ASKED_FOR)),
    };
    let left_out = left_out_beside(&fenced, substitutes.as_ref().ok());
    let mut recorded = substitutes.as_ref().map_or_default(Substitutes::recorded);
    // A twin code named for its character in a program the file embeds is a restated encoding,
    // and the file's history says which, as it does for a substituted face (`doc/adr/3153`).
    if let Ok(metrics) = &metrics {
        for font in metrics
            .done
            .iter()
            .filter(|font| !font.twin_codes.is_empty())
        {
            if !recorded.is_empty() {
                recorded.push_str("; ");
            }
            let _ = write!(
                recorded,
                "{} (resource {}), whose embedded program is kept: {}",
                font.requested,
                font.resource,
                fonts::twin_codes_named(&font.twin_codes)
            );
        }
    }
    PreparedFonts {
        substitutes,
        metrics,
        left_out,
        recorded,
    }
}

/// The `parameters` field of the substitution's recorded action: which face went where.
///
/// Empty where nothing was substituted. Each font is named by what the file asked for, what was
/// embedded and which of section 4.9's two metric routes it took, because those three are what
/// section 4.9 asks a converter to report per font and a provenance entry a reader can act on
/// has to carry them in the file rather than only in the run's own report. The resource name the
/// content selected it by is stated beside the `/BaseFont`, as the run's report states it, because
/// two fonts asking for one face are otherwise two identical sentences a later reader cannot
/// tell apart.
pub(crate) fn substituted_fonts_recorded(fonts: &[fonts::SubstitutedFont]) -> String {
    if fonts.is_empty() {
        return String::new();
    }
    let named: Vec<String> = fonts
        .iter()
        .take(MOST_FONTS_NAMED)
        .map(|font| {
            let described = font
                .described
                .map_or_default(|described| format!(" ({})", described.describe()));
            // Every loss the font's embedding incurred is in the file's own history as well as
            // the run's report, the fitting with the scale it removed (`doc/adr/2262`).
            let lost = if font.losses.is_empty() {
                String::new()
            } else {
                format!(", losing {}", font.losses.words())
            };
            let fitting = match font.fitting {
                Some(fonts::Fitting::Removed(fitting)) => {
                    format!(" (the face had been drawn at the horizontal scale {fitting})")
                }
                // A modified program is said to be one in the file's own history, with the scale
                // its outlines were given (`doc/adr/2769`).
                Some(fonts::Fitting::Written(written)) => format!(
                    " (its outlines given the horizontal scale {written} this viewer draws the \
                     face at)"
                ),
                None => String::new(),
            };
            // The widths of a font the file described by nothing are this viewer's layout of
            // the name, which the file's own history says in as many words (`doc/adr/2504`).
            let layout = if font.losses.contains(Loss::LayoutFromThisViewer) {
                " (the file states no widths for this font; the widths written are the layout \
                 this viewer drew it with)"
            } else {
                ""
            };
            // `doc/questions/A48`'s condition: each empty glyph is in the file's own history,
            // naming the clause it answers (`doc/adr/2458`).
            let mut empty = if font.empty_glyphs.is_empty() {
                String::new()
            } else {
                format!("; {}", fonts::empty_glyphs_given(font))
            };
            if !font.empty_cids.is_empty() {
                empty.push_str("; ");
                empty.push_str(&fonts::empty_cids_given(
                    &font.empty_cids,
                    font.descendant_written,
                ));
            }
            // A code named for the character it means is a restated encoding, and the file's
            // history says which (`doc/adr/2723`).
            let twins = if font.twin_codes.is_empty() {
                String::new()
            } else {
                format!("; {}", fonts::twin_codes_named(&font.twin_codes))
            };
            // A cut program's front is removed from the file, and the file's history says so
            // (`doc/adr/2636`).
            let cut = font
                .cut_program
                .as_ref()
                .map_or_default(|cut| format!("; {}", cut.describe()));
            // Which face the window drew and what kept it out, where another stands in its place
            // (ADR 10018).
            let left = font
                .machine_face_left
                .as_ref()
                .map_or_default(|left| format!("; {}", left.describe()));
            format!(
                "{} (resource {}) {} and {} was embedded in its place, {}, taking \
                 the {} route{described}{lost}{fitting}{layout}{empty}{twins}{cut}{left}",
                font.requested,
                font.resource,
                font.what_the_file_held(),
                font.face,
                font.authority.describe(),
                font.route.word()
            )
        })
        .collect();
    let rest = fonts.len().saturating_sub(named.len());
    let tail = if rest == 0 {
        String::new()
    } else {
        format!(", and {rest} more")
    };
    format!(
        "fonts were substituted so that this file carries the programs ISO 19005-2 clause \
         6.2.11.4.1 requires: {}{tail}. The glyph widths the font dictionaries state were not \
         changed, so no mark moved; the shapes drawn are the substituted faces'",
        named.join("; ")
    )
}
