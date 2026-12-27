//! A font no rewrite of its own program brings to ISO 19005, written with a program built from
//! the outlines the window drew (ADR 9901).
//!
//! ISO 19005-2 section 6.2.11 and ISO 19005-4 section 6.2.10 ask of a font that its program be
//! embedded, follow its own specification, define every glyph shown at the width the dictionary
//! states, and name what each code is. A producer's font can break one of them in a way no edit of
//! its own bytes mends — one glyph the file shows at two widths, a program no rewrite of this
//! converter restates — while the window draws it without trouble. This module writes such a font
//! again from what was drawn: one glyph for each code shown, its outline as drawn, its width and
//! its characters as the file states them ([`written`]).
//!
//! **After every route that keeps the producer's program and before the picture.** The conversion
//! is made first as it always was. This runs only where that conversion refused the document for
//! its fonts, or would photograph a page for one, and only where the caller authorised
//! [`Loss::ProgramRedrawn`] and answered no failing row of the font's `stop` (ADR 9921). The named fonts are written into a second file over the source's
//! objects ([`super::as_drawn::second_file`]) and that file is converted in the source's place,
//! so every other rule of the conversion — its text, its history, its own verdict on the output —
//! holds a redrawn font as it holds the producer's. A font whose producer's program the
//! conversion can keep beside the redrawn ones is put back ([`fewest`]).
//!
//! **What it costs.** A document the first conversion carries pays the comparison of a loss and
//! nothing else: no page is walked. One it does not carry pays one more walk of its text and at
//! most [`MOST_CONVERSIONS`] conversions more, over at most [`MOST_FONTS`] fonts of at most a CFF's
//! 65 534 glyphs each and [`MOST_PROGRAM_BYTES`] of program together.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use pdf_archive::survey::{SelectedFont, Survey};
use pdf_archive::{Level, Target};
use pdf_font::LoadedFont;
use pdf_model::appearance::SubsetNames;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object, ObjectId, Stream};

use pdf_transform::{MemorySinks, Refusal, Report, Sinks};

use super::decision::{Decision, Losses};
use super::fonts::{FontsByValue, PhotographedPage, base_font};
use super::prepare::Spare;
use super::shown_fonts::each_font_once;
use super::to_unicode::unknown::Counting;
use super::transfer::references;
use super::{ArchivePlan, Conversion, Loss, Pass, Rewrite, Run};

#[path = "redrawn/written.rs"]
mod written;

/// The most fonts one document has redrawn; past it the document keeps the answer it had.
///
/// Every font redrawn holds its outlines in memory until the output is written, and a document
/// may name a font for each of its objects. A document of more than this many fonts that no other
/// route carries has not been met; the bound is a choice, and it is said where it is reached.
pub(crate) const MOST_FONTS: usize = 256;

/// The most bytes the programs of one document's redrawn fonts take together, before compression:
/// what one program alone is allowed.
pub(crate) const MOST_PROGRAM_BYTES: usize = 64 << 20;

/// The most conversions one document is given beyond its first: one with every named font
/// redrawn, one to write the output, and the rest to put producers' programs back.
///
/// Finding one font among `n` by halves takes `2 log₂ n` conversions, so this finds one among
/// [`MOST_FONTS`]; where it is reached, the fonts not yet tried stay redrawn.
pub(crate) const MOST_CONVERSIONS: usize = 18;

/// How deep a direct font is looked for inside one object. A resource dictionary's fonts sit at
/// most a few values down; the bound is what a hostile nesting costs.
const MOST_DEPTH: usize = 32;

/// The most objects one font is read through for the object a finding named.
const MOST_OBJECTS_OF_ONE: usize = 64;

/// One font the archive holds redrawn, as the report and the file's own history name it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedrawnFont {
    /// The font's object in the source, where it was one of its own.
    pub object: Option<ObjectId>,
    /// The `/BaseFont` the source states.
    pub font: String,
    /// The `/BaseFont` its `CIDFont` states in the archive.
    pub written: String,
    /// How many glyphs its program holds beside `.notdef`: one for each code the document shows.
    pub glyphs: usize,
    /// How many of those codes state a character.
    pub characters: usize,
    /// How many of those codes this viewer counted on to a character for, past the end of a range of
    /// the source's `/ToUnicode`, and the archive gives none ([`Loss::UnknownCharacter`], ADR 10302).
    pub counted: usize,
    /// How many codes its map states the character this viewer counted on to for, because it cannot keep
    /// the count ([`Loss::CountedCharacter`], ADR 10626).
    pub counted_written: usize,
    /// How many of those glyphs this viewer could not draw from the source's program: the archive
    /// shows no mark, or the program's `.notdef`, where the window did (ADR 10003).
    pub undrawn: usize,
    /// How many of those glyphs the source's program states no outline for, each a composite that
    /// contains itself: the archive shows no mark there, and no reader could have drawn one from
    /// the source, so nothing is lost with the program (ADR 10222).
    pub unshaped: usize,
    /// Whether the outlines are a stand-in's, because the source's own program is absent or could
    /// not be read.
    pub stand_in: bool,
    /// The losses beside [`Loss::ProgramRedrawn`]: what the font written states as the file's and
    /// this reader chose (`READINGS`).
    pub readings: Losses,
}

/// What redrawing came to for one document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Redrawing {
    /// The fonts the archive holds redrawn.
    pub fonts: Vec<RedrawnFont>,
    /// The fonts that needed it and no outline answers, by the `/BaseFont` each states, with why.
    pub not_redrawn: Vec<(String, &'static str)>,
    /// Whether the document was refused for its fonts alone and nobody authorised
    /// [`Loss::ProgramRedrawn`], the loss this answer takes: a report that did not say so would
    /// leave its reader no way to learn of it.
    pub withheld: bool,
    /// The requirements that still stopped the document with its fonts redrawn, where that did not
    /// carry it.
    pub still_stopped: BTreeSet<&'static str>,
    /// What else ended the redrawing short of its best answer, as a sentence for the report: the
    /// bound on conversions, or an answer no better than the first (ADR 10005).
    pub ended: Option<&'static str>,
}

/// The source with fonts redrawn, for the conversion that is made of it in the source's place.
pub(super) struct Redrawn {
    /// The second file.
    pub(super) document: Document,
    /// The fonts redrawn in it.
    pub(super) fonts: Vec<RedrawnFont>,
    /// The objects they are in it.
    pub(super) at: BTreeSet<ObjectId>,
}

impl Redrawn {
    /// What was done, as the file's own history says it.
    pub(super) fn sentence(&self) -> String {
        sentence(&self.fonts)
    }
}

/// What was done, as one sentence for the report and the file's own history.
pub(super) fn sentence(fonts: &[RedrawnFont]) -> String {
    let named = fonts
        .iter()
        .map(|font| {
            let object = font.object.map_or_else(
                || "written inside a resource dictionary".to_owned(),
                |id| format!("{} {} R", id.number, id.generation),
            );
            let of = if font.stand_in {
                ", drawn from a face standing for its own"
            } else {
                ""
            };
            let undrawn = if font.undrawn == 0 {
                String::new()
            } else {
                format!(
                    ", {} glyph(s) this viewer could not draw and the archive does not show",
                    font.undrawn
                )
            };
            let unshaped = if font.unshaped == 0 {
                String::new()
            } else {
                format!(
                    ", {} glyph(s) the producer's program gives no shape, each made of itself",
                    font.unshaped
                )
            };
            let counted = if font.counted == 0 {
                String::new()
            } else {
                format!(
                    ", {} code(s) whose character this viewer counted on to past the end of a \
                     ToUnicode range and the archive does not give",
                    font.counted
                )
            };
            let written = if font.counted_written == 0 {
                String::new()
            } else {
                format!(
                    ", {} code(s) given the character this viewer counted on to past the end of a \
                     ToUnicode range",
                    font.counted_written
                )
            };
            let beside = if font.readings.is_empty() {
                String::new()
            } else {
                format!(", at the further loss(es) {}", font.readings.words())
            };
            format!(
                "{} ({object}) as {}, {} glyph(s), {} stating a character{counted}{written}{undrawn}{unshaped}{of}{beside}",
                font.font, font.written, font.glyphs, font.characters
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    format!(
        "{} font(s) no rewrite of their own programs brings to the archive's rules were written \
         with programs built from the outlines this viewer drew, at the widths and with the text \
         the source states, at the loss program-redrawn: {named}",
        fonts.len()
    )
}

/// The losses a font drawn from outlines takes beside [`Loss::ProgramRedrawn`]: the shapes of a face
/// that is not the producer's (ADR 9922), and the readings of this viewer's that any other route
/// writes down as the file's own where the file states nothing a reader can use. A caller who
/// withheld one of them withheld it from this route too (ADR 9903).
const READINGS: [Loss; 6] = [
    Loss::StandInOutlines,
    Loss::FontMapsAsRead,
    Loss::CidToGidMapAsRead,
    Loss::RefusedMapAsDrawn,
    Loss::GlyphsFromToUnicode,
    Loss::LayoutFromThisViewer,
];

/// The [`READINGS`] the answer to one failed requirement takes: those its decision names, and at a
/// row refused outright the one the row is about.
fn readings_at(decided: &super::Decided) -> Losses {
    let losses = match &decided.decision {
        Decision::Authorised { losses, .. } | Decision::Unauthorised { losses, .. } => *losses,
        Decision::Refused(_) => match decided.requirement {
            "fonts/font-maps-read-as-written" => Losses::one(Loss::FontMapsAsRead),
            "fonts/cid-to-gid-map-present" => Losses::one(Loss::CidToGidMapAsRead),
            _ => Losses::default(),
        },
        _ => Losses::default(),
    };
    READINGS
        .into_iter()
        .filter(|reading| answers(decided.requirement) && losses.contains(*reading))
        .fold(Losses::default(), Losses::with)
}

/// The [`READINGS`] one font takes: another face's outlines, the widths this viewer laid it out by
/// where the file states none, and a glyph of another face chosen through `/ToUnicode`.
fn readings_of(document: &Document, used: &SelectedFont, font: &LoadedFont) -> Losses {
    let mut losses = Losses::default();
    if font.supplied_widths().is_some() {
        losses = losses.with(Loss::LayoutFromThisViewer);
    }
    if font.is_substituted() {
        losses = losses.with(Loss::StandInOutlines);
    }
    if font.is_substituted()
        && super::fonts::descendant(document, &used.dict).is_some_and(|descendant| {
            super::fonts::rekeyed::applies(document, &used.dict, &descendant)
        })
    {
        losses = losses.with(Loss::GlyphsFromToUnicode);
    }
    losses
}

/// What the first conversion of a document came to, where redrawing may answer it.
pub(super) enum Asked<'a> {
    /// It refused, or its output still fails, the font rows named.
    Refused(BTreeSet<&'static str>),
    /// It proceeds by photographing these pages.
    Photographed(&'a [PhotographedPage]),
}

impl<'a> Asked<'a> {
    /// What `conversion`'s decisions ask, before anything is written: `None` where they carry the
    /// document without a photograph taken for a font, and where something beside the fonts is
    /// refused that no picture answers.
    pub(super) fn by_the_decisions(
        plan: &ArchivePlan,
        conversion: &Conversion,
        photographed: &'a [PhotographedPage],
    ) -> Option<Self> {
        if conversion.proceeds() {
            return photographed
                .iter()
                .any(pictured_for_a_font)
                .then_some(Self::Photographed(photographed));
        }
        // A signature's own decision stops the conversion beside the rows, and no font answers it.
        if conversion
            .signatures
            .as_ref()
            .is_some_and(|signed| !signed.decision.proceeds())
        {
            return None;
        }
        Self::rows(
            plan,
            conversion
                .decided
                .iter()
                .filter(|decided| !decided.decision.proceeds())
                .map(|decided| decided.requirement),
        )
    }

    /// What the verdict on `conversion`'s output asks, where that output does not stand.
    pub(super) fn by_the_output(plan: &ArchivePlan, conversion: &Conversion) -> Option<Self> {
        Self::rows(
            plan,
            conversion.achieved.as_ref()?.still_failing.iter().copied(),
        )
    }

    /// The font rows among `rows`, where there is one and every other row's site keeps its page as
    /// a picture: a picture that left one row unanswered was not taken for any
    /// (`super::with_the_pictures_last`), so such a row may yet be answered beside the fonts.
    fn rows(plan: &ArchivePlan, rows: impl Iterator<Item = &'static str>) -> Option<Self> {
        let (fonts, others): (BTreeSet<_>, BTreeSet<_>) = rows.partition(|row| answers(row));
        (!fonts.is_empty() && others.iter().all(|row| plan.pictures_at(row)))
            .then_some(Self::Refused(fonts))
    }

    /// The font rows it is asked for.
    fn font_rows(&self) -> BTreeSet<&str> {
        match self {
            Self::Refused(rows) => rows.iter().copied().collect(),
            Self::Photographed(pages) => pages
                .iter()
                .flat_map(|page| page.requirements.iter().map(String::as_str))
                .filter(|row| answers(row))
                .collect(),
        }
    }
}

/// Whether `page` was photographed for a font: one the window could not draw, or one that fails a
/// row an outline may answer.
fn pictured_for_a_font(page: &PhotographedPage) -> bool {
    !page.fonts.is_empty() || page.requirements.iter().any(|row| answers(row))
}

/// Whether a font written from its outlines can meet the requirement `row`: every row ISO 19005
/// states of a font, but the one that reads a Type 3 font's glyph procedures and the two that read
/// the text beside the font; and the bound on a `CMap`'s character identifiers, because the font
/// written numbers its glyphs from the first (ADR 10631).
pub(super) fn answers(row: &str) -> bool {
    row == "implementation-limits/character-identifiers"
        || row.starts_with("fonts/")
            && !matches!(
                row,
                "fonts/type3-glyph-procedures-state-their-width"
                    | "fonts/actual-text-covers-private-use-characters"
                    | "fonts/actual-text-states-no-private-use"
            )
}

/// Converts `document` with the fonts `asked` names redrawn, or `None` where that does not carry
/// it: the first conversion's answer then stands, with why each font it needed was not redrawn.
///
/// `first` is that conversion and `input` the verdict it decided over, whose lists may be a prefix of
/// what it named where `prefix` is set. `constructed` is the appearances it constructed, whose text
/// a font redrawn has to hold as well as the pages' (ADR 10004). On `Some` the output is in `sinks` and `report` says so.
///
/// # Errors
///
/// [`Refusal::Sink`] where the output stands and could not be written.
pub(super) fn instead(
    run: Run<'_>,
    (document, input, prefix, constructed): (
        &Document,
        &pdf_archive::Report,
        bool,
        &BTreeMap<ObjectId, Object>,
    ),
    first: &mut Conversion,
    asked: &Asked<'_>,
    sinks: &dyn Sinks,
    report: &mut Report,
) -> Result<Option<Conversion>, Refusal> {
    // A tool the configuration names answers before this does: its result may keep the program.
    if !report.requested.is_empty() {
        return Ok(None);
    }
    let plan = run.plan;
    if !plan.authorised.grants(Loss::ProgramRedrawn) {
        first.redrawn.withheld = matches!(asked, Asked::Refused(_));
        return Ok(None);
    }
    let rows = asked.font_rows();
    if rows.iter().any(|row| plan.stopped.stops_at(row)) {
        return Ok(None);
    }
    // Each row's own reading is asked at that row, and what a font takes beside at the rows it is
    // redrawn for and the font row, whose losses they are (ADR 9869).
    if first.decided.iter().any(|decided| {
        let at = plan.authorised_at(decided.requirement);
        readings_at(decided).iter().any(|loss| !at.grants(loss))
    }) {
        return Ok(None);
    }
    let asked_at: Vec<&str> = rows
        .iter()
        .copied()
        .chain([super::fonts::EMBEDDED_PROGRAMS])
        .collect();
    let of_the_fonts = plan.authorised_at_any(&asked_at);
    let withheld = |losses: Losses| losses.iter().any(|loss| !of_the_fonts.grants(loss));
    let survey = Survey::with_appearances(document, constructed);
    let fonts = named_by(document, (input, prefix), (&survey, constructed), asked);
    if fonts.is_empty() {
        return Ok(None);
    }
    let mut drawn = Vec::new();
    let mut declined = Vec::new();
    if fonts.len() > MOST_FONTS {
        declined.push((base_font(document, &fonts[0].dict), TOO_MANY_FONTS));
    } else {
        // Where U+FFFD may stand for a character nobody states, the archive's own map holds it.
        let of_characters =
            plan.authorised_at_any(&super::to_unicode::unknown::UNICODE_REQUIREMENTS);
        let every_character = matches!(plan.target, Target::Two(Level::U | Level::A))
            && !of_characters.grants(Loss::UnknownCharacter);
        let asked = (&withheld as &dyn Fn(Losses) -> bool, every_character);
        draw_each(
            (document, plan.target, plan.counting()),
            &fonts,
            asked,
            &mut drawn,
            &mut declined,
        );
    }
    let source = run.documents.get(run.at).unwrap_or(document);
    let proved = proved((document, source), plan.target, &mut drawn, &mut declined);
    first.redrawn.not_redrawn = declined;
    let Some(proved) = proved else {
        return Ok(None);
    };
    let mut trials = Trials {
        run,
        document,
        source,
        first,
        asked,
        drawn: &drawn,
        left: MOST_CONVERSIONS,
        pictured: None,
        stopped: BTreeSet::new(),
        ended: None,
    };
    let all: Vec<usize> = (0..drawn.len()).collect();
    // One font of a refused document has nothing to be put back, and its conversion is the output's.
    let redrawn = if all.len() == 1 && matches!(asked, Asked::Refused(_)) {
        proved
    } else {
        drop(proved);
        if !trials.stands(&all) {
            let stopped = std::mem::take(&mut trials.stopped);
            first.redrawn.ended = trials.ended;
            first.redrawn.still_stopped = stopped;
            return Ok(None);
        }
        let chosen = fewest(all, |redrawn| trials.stands(redrawn));
        // Only the bound is said of an answer that stands: a set of fonts that does not is what
        // the search is for.
        first.redrawn.ended = trials.ended.filter(|ended| *ended == CONVERSIONS_SPENT);
        let Some(redrawn) = redrawn_file((document, source), &drawn, &chosen) else {
            first.redrawn.ended = Some(NO_SECOND_FILE);
            return Ok(None);
        };
        redrawn
    };
    let mut second = report.clone();
    let conversion = match over(run, &redrawn, sinks, &mut second) {
        Ok(conversion) => conversion,
        Err(refusal @ Refusal::Sink { .. }) => return Err(refusal),
        // The first conversion's own refusal stands, and it names the document as it is.
        Err(_) => {
            first.redrawn.ended = Some(NOT_CONVERTED);
            return Ok(None);
        }
    };
    if second.outputs.len() == report.outputs.len() {
        first.redrawn.still_stopped = stopped_at(&conversion);
        return Ok(None);
    }
    *report = second;
    Ok(Some(reported(first, conversion, redrawn.fonts)))
}

/// Converts `redrawn` in the source's place, writing to `sinks` and `report`, with every step the
/// source's own conversion has but this one.
fn over(
    run: Run<'_>,
    redrawn: &Redrawn,
    sinks: &dyn Sinks,
    report: &mut Report,
) -> Result<Conversion, Refusal> {
    let run = Run {
        redrawn: Some(redrawn),
        ..run
    };
    super::run_every_step(run, sinks, report, Pass::Source)
}

/// The requirements `conversion` refused, or found its output still failing.
fn stopped_at(conversion: &Conversion) -> BTreeSet<&'static str> {
    let refused = conversion
        .decided
        .iter()
        .filter(|decided| !decided.decision.proceeds())
        .map(|decided| decided.requirement);
    let failing = conversion
        .achieved
        .iter()
        .flat_map(|achieved| achieved.still_failing.iter().copied());
    refused.chain(failing).collect()
}

/// Writes each of `fonts` from its outlines into `drawn`, or into `declined` with why not.
///
/// `every_character` is whether the target asks a character of every code shown, as ISO 19005-2
/// section 6.2.11.7.2 does at Level U and A. A font that states none for one of them is then
/// declined by itself: redrawn it would fail the target, and would take from the document the
/// answer the other fonts give it (ADR 10026).
fn draw_each<'a>(
    (document, target, counting): (&Document, Target, Counting),
    fonts: &'a [SelectedFont],
    (withheld, every_character): (&dyn Fn(Losses) -> bool, bool),
    drawn: &mut Vec<Drawn<'a>>,
    declined: &mut Vec<(String, &'static str)>,
) {
    let mut spare = Spare {
        next: document.next_object_number_searched(),
    };
    let mut names = SubsetNames::default();
    let mut room = MOST_PROGRAM_BYTES;
    for used in fonts {
        let one = |spare: &mut Spare, names: &mut SubsetNames| {
            let font = LoadedFont::load(document, &used.dict, &used.name)
                .map_err(|_| written::NOTHING_DRAWN)?;
            if let Some(why) = written::obstacle(document, used, &font) {
                return Err(why);
            }
            let readings = readings_of(document, used, &font);
            if withheld(readings) {
                return Err(READING_WITHHELD);
            }
            let written =
                written::written((document, target, counting), used, &font, (spare, names))?;
            if every_character && written.characters.saturating_add(written.counts) < written.codes
            {
                return Err(CHARACTER_NOT_STATED);
            }
            let readings = if written.lost.is_empty() {
                readings
            } else if withheld(Losses::one(Loss::UnknownCharacter)) {
                return Err(COUNT_NOT_KEPT);
            } else {
                readings.with(Loss::UnknownCharacter)
            };
            let readings = if written.counted.is_empty() {
                readings
            } else if withheld(Losses::one(Loss::CountedCharacter)) {
                return Err(COUNT_NOT_KEPT);
            } else {
                readings.with(Loss::CountedCharacter)
            };
            let readings = if written.undrawn == 0 {
                readings
            } else if withheld(Losses::one(Loss::UnreadableProgram)) {
                return Err(GLYPHS_NOT_DRAWN);
            } else {
                readings.with(Loss::UnreadableProgram)
            };
            Ok(Drawn {
                used,
                font,
                written,
                readings,
            })
        };
        match one(&mut spare, &mut names) {
            Ok(one) => match room.checked_sub(one.written.bytes) {
                Some(left) => {
                    room = left;
                    drawn.push(one);
                }
                None => declined.push((base_font(document, &used.dict), PROGRAMS_TOO_LARGE)),
            },
            Err(why) => declined.push((base_font(document, &used.dict), why)),
        }
    }
}

/// One font drawn: what the source holds and what is written for it.
struct Drawn<'a> {
    /// The source's font and what the document shows in it.
    used: &'a SelectedFont,
    /// The source's font as the window loads it.
    font: LoadedFont,
    /// What is written for it.
    written: written::Written,
    /// What of it is this reader's own reading.
    readings: Losses,
}

/// The conversions tried in memory to find which fonts have to be redrawn.
struct Trials<'a, 'd> {
    /// How one is run.
    run: Run<'a>,
    /// The document converted.
    document: &'a Document,
    /// The source as it was opened, which names a font's object.
    source: &'a Document,
    /// Its first conversion.
    first: &'a Conversion,
    /// What that asked.
    asked: &'a Asked<'a>,
    /// The fonts drawn.
    drawn: &'a [Drawn<'d>],
    /// How many conversions are left.
    left: usize,
    /// How many pages the document kept as pictures with every font redrawn, once that is known: a
    /// producer's program is not put back at the price of a page's text.
    pictured: Option<usize>,
    /// What stopped the conversion tried last.
    stopped: BTreeSet<&'static str>,
    /// What beside a requirement kept a set of fonts from standing, the bound once it is met.
    ended: Option<&'static str>,
}

impl Trials<'_, '_> {
    /// Whether the document converts with the fonts at `redrawn` redrawn and every other keeping
    /// its producer's program. One conversion is kept back for the output.
    fn stands(&mut self, redrawn: &[usize]) -> bool {
        let decisions = self.run.decisions.for_a_trial();
        let left = self.left.checked_sub(1).filter(|left| *left > 0);
        let Some(left) = left.filter(|_| decisions.allow(1)) else {
            self.ended = Some(CONVERSIONS_SPENT);
            return false;
        };
        self.left = left;
        let run = Run {
            decisions,
            ..self.run
        };
        let Some(redrawn) = redrawn_file((self.document, self.source), self.drawn, redrawn) else {
            self.ended = Some(NO_SECOND_FILE);
            return false;
        };
        let sinks = MemorySinks::new();
        let mut report = Report::default();
        let Ok(conversion) = over(run, &redrawn, &sinks, &mut report) else {
            self.ended = Some(NOT_CONVERTED);
            return false;
        };
        self.stopped = stopped_at(&conversion);
        let pictured = conversion.photographed.len();
        let stands = !report.outputs.is_empty()
            && carried(self.run.plan, self.first, &conversion, self.asked)
            && self.pictured.is_none_or(|most| pictured <= most);
        if stands && self.pictured.is_none() {
            self.pictured = Some(pictured);
        }
        self.ended = (!stands && self.stopped.is_empty()).then_some(NO_BETTER);
        stands
    }
}

/// The fewest of `all` found that `stands` for, by putting halves back: a half whose producers'
/// programs can all be kept is kept whole, and one that cannot is halved again.
///
/// `all` is known to stand. A set that does not is never answered, whatever `stands` says of the
/// rest, because a half is put back only where the document stood without it.
fn fewest(all: Vec<usize>, mut stands: impl FnMut(&[usize]) -> bool) -> Vec<usize> {
    let mut redrawn = all.clone();
    let mut halves = vec![all];
    while let Some(group) = halves.pop() {
        // The whole is what the first conversion was, so only its parts are asked about.
        if group.len() < redrawn.len() {
            let without: Vec<usize> = redrawn
                .iter()
                .copied()
                .filter(|font| !group.contains(font))
                .collect();
            if stands(&without) {
                redrawn = without;
                continue;
            }
        }
        if group.len() > 1 {
            let (front, back) = group.split_at(group.len().div_ceil(2));
            halves.push(back.to_vec());
            halves.push(front.to_vec());
        }
    }
    redrawn
}

/// Whether `second` carries the document better than `first` did: every requirement `first`
/// refused beside the fonts is answered, and where `first` would have photographed pages, fewer
/// are, at no loss `first` did not take but the redrawing's own, which the caller granted, and
/// what a row costs at a step its site names before the picture. The site names that step first
/// because it keeps more (ADR 9870), so it is no price against the page's text.
fn carried(plan: &ArchivePlan, first: &Conversion, second: &Conversion, asked: &Asked<'_>) -> bool {
    let Asked::Photographed(pages) = asked else {
        return true;
    };
    let photograph = [
        Loss::TextAsImage,
        Loss::PageAsImage,
        Loss::PictureIncomplete,
        Loss::TaggingOfPhotographedPages,
        Loss::OptionalContentOfPhotographedPages,
    ];
    let before = pages
        .iter()
        .flat_map(PhotographedPage::losses)
        .chain(first.losses().iter())
        .chain(photograph)
        .fold(Losses::default(), Losses::with);
    let before_a_picture = second
        .decided
        .iter()
        .filter(|decided| plan.pictures_at(decided.requirement))
        .flat_map(|decided| match &decided.decision {
            Decision::Authorised { losses, .. } => losses.iter().collect::<Vec<_>>(),
            _ => Vec::new(),
        })
        .fold(Losses::default(), Losses::with);
    second.photographed.len() < pages.len()
        && second.losses().iter().all(|loss| {
            before.contains(loss)
                || before_a_picture.contains(loss)
                || matches!(loss, Loss::ProgramRedrawn | Loss::UnreadableProgram)
                || READINGS.contains(&loss)
        })
}

/// `second` as the report of the source's conversion: what it decided, and beside it each
/// requirement the source failed that the redrawn fonts ended.
fn reported(first: &Conversion, mut second: Conversion, fonts: Vec<RedrawnFont>) -> Conversion {
    let held: BTreeSet<&'static str> = second
        .decided
        .iter()
        .map(|decided| decided.requirement)
        .collect();
    let objects: Vec<ObjectId> = fonts.iter().filter_map(|font| font.object).collect();
    let ended: Vec<super::Decided> = first
        .decided
        .iter()
        .filter(|decided| !held.contains(decided.requirement))
        .map(|decided| {
            if answers(decided.requirement) || !decided.decision.proceeds() {
                super::Decided {
                    decision: Decision::Authorised {
                        losses: readings_at(decided).with(Loss::ProgramRedrawn),
                        rewrite: Rewrite::FontRedrawn,
                    },
                    changed: fonts.len(),
                    objects: objects.clone(),
                    ..decided.clone()
                }
            } else {
                // Writing the second file met it: a cross-reference table rebuilt by scanning is
                // written whole there. The first conversion proceeded at it, as every row beside
                // the fonts did where this runs.
                decided.clone()
            }
        })
        .collect();
    second
        .conformed
        .retain(|id| !ended.iter().any(|decided| decided.requirement == *id));
    second.decided.extend(ended);
    second.redrawn = Redrawing {
        fonts,
        not_redrawn: first.redrawn.not_redrawn.clone(),
        withheld: false,
        still_stopped: BTreeSet::new(),
        ended: first.redrawn.ended,
    };
    second
}

/// The fonts of `survey` that `asked` is about, each once with everything the document shows in
/// it.
///
/// A row names a font by its object, by an object the font is read through — its descriptor, its
/// program, its `CMap` — or, for one written directly in a resource dictionary, by the page and the
/// name it was selected by. A photographed page names beside them the fonts the window could not
/// draw, by `/BaseFont`. Where a row found more places than its verdict keeps, every font of the
/// document is asked about, and [`fewest`] puts back those that need nothing.
///
/// A row only the output fails, and not the source, names no font of the source. What the output
/// has and the source has not is the text of the appearances `constructed`, so the fonts asked
/// about are those that text adds to (ADR 10004).
fn named_by(
    document: &Document,
    (input, prefix): (&pdf_archive::Report, bool),
    (survey, constructed): (&Survey, &BTreeMap<ObjectId, Object>),
    asked: &Asked<'_>,
) -> Vec<SelectedFont> {
    let rows = asked.font_rows();
    let judgements: Vec<_> = input
        .failures()
        .filter(|judgement| rows.contains(judgement.id))
        .collect();
    let every = prefix && !judgements.is_empty()
        || judgements
            .iter()
            .any(|judgement| judgement.named.cut_short() || judgement.named.places_cut_short());
    let objects: BTreeSet<ObjectId> = judgements
        .iter()
        .flat_map(|judgement| judgement.named.objects().iter().copied())
        .collect();
    let places: BTreeSet<(Option<usize>, &str)> = judgements
        .iter()
        .flat_map(|judgement| judgement.named.places())
        .filter(|place| place.object.is_none())
        .filter_map(|place| Some((place.page, place.name.as_deref()?)))
        .collect();
    let undrawn: BTreeSet<&str> = match asked {
        Asked::Refused(_) => BTreeSet::new(),
        Asked::Photographed(pages) => pages
            .iter()
            .flat_map(|page| page.fonts.iter().map(String::as_str))
            .collect(),
    };
    let in_the_output_alone = matches!(asked, Asked::Refused(_))
        && !constructed.is_empty()
        && rows
            .iter()
            .any(|row| !judgements.iter().any(|judgement| judgement.id == *row));
    let of_the_pages = in_the_output_alone.then(|| Survey::of(document));
    let of_the_pages: Option<BTreeMap<ObjectId, &SelectedFont>> =
        of_the_pages.as_ref().map(|pages| {
            pages
                .fonts()
                .filter_map(|used| Some((used.id?, used)))
                .collect()
        });
    let is_added_to = |used: &SelectedFont| {
        used.id
            .zip(of_the_pages.as_ref())
            .is_some_and(|(id, pages)| {
                pages.get(&id).is_none_or(|before| {
                    used.shown
                        .keys()
                        .any(|text| !before.shown.contains_key(text))
                })
            })
    };
    let is_named = |used: &SelectedFont| {
        every
            || is_added_to(used)
            || places.contains(&(Some(used.page), used.name.as_str()))
            || undrawn.contains(base_font(document, &used.dict).as_str())
            || objects_of(document, used)
                .iter()
                .any(|id| objects.contains(id))
    };
    let mut ids = BTreeSet::new();
    let mut direct: FontsByValue<()> = FontsByValue::new();
    for used in survey.fonts().filter(|used| is_named(used)) {
        match used.id {
            Some(id) => {
                ids.insert(id);
            }
            None if direct.find(&used.dict).is_none() => direct.push(used.dict.clone(), ()),
            None => {}
        }
    }
    each_font_once(survey)
        .into_iter()
        .filter(|used| match used.id {
            Some(id) => ids.contains(&id),
            None => direct.find(&used.dict).is_some(),
        })
        .map(std::borrow::Cow::into_owned)
        .collect()
}

/// The objects a font is read through, its own first.
fn objects_of(document: &Document, used: &SelectedFont) -> BTreeSet<ObjectId> {
    let mut met: BTreeSet<ObjectId> = used.id.into_iter().collect();
    let mut left = vec![(Object::Dictionary(used.dict.clone()), 0usize)];
    while let Some((object, depth)) = left.pop() {
        if depth > MOST_DEPTH || met.len() > MOST_OBJECTS_OF_ONE {
            continue;
        }
        let below = depth.saturating_add(1);
        match object {
            Object::Reference(id) => {
                if met.insert(id) {
                    left.push((document.get(id), below));
                }
            }
            Object::Array(items) => {
                left.extend(items.iter().map(|item| (item.clone(), below)));
            }
            Object::Dictionary(dict) => {
                left.extend(dict.iter().map(|(_, value)| (value.clone(), below)));
            }
            Object::Stream(stream) => {
                left.extend(stream.dict.iter().map(|(_, value)| (value.clone(), below)));
            }
            _ => {}
        }
    }
    met
}

/// The second file with every font of `drawn` redrawn, once each is proved to show what the
/// source's shows; one that does not goes to `declined` and out of `drawn`, and the others stay.
/// `None` where none is left, or where no second file can be written, which is why of each.
///
/// Once for the document: what [`written::stands`] reads of a font is the objects written for it,
/// which are the same in every file [`redrawn_file`] writes.
fn proved(
    (document, source): (&Document, &Document),
    target: Target,
    drawn: &mut Vec<Drawn<'_>>,
    declined: &mut Vec<(String, &'static str)>,
) -> Option<Redrawn> {
    if drawn.is_empty() {
        return None;
    }
    let mut decline = |one: &Drawn<'_>, why: &'static str| {
        declined.push((base_font(document, &one.used.dict), why));
    };
    let all: Vec<usize> = (0..drawn.len()).collect();
    let Some(file) = redrawn_file((document, source), drawn, &all) else {
        for one in drawn.iter() {
            decline(one, NO_SECOND_FILE);
        }
        drawn.clear();
        return None;
    };
    drawn.retain(|one| {
        let stands = written::stands(
            (document, target),
            &one.font,
            one.used,
            &file.document,
            &one.written,
        );
        if !stands {
            decline(one, NOT_PROVED);
        }
        stands
    });
    if drawn.len() == all.len() {
        return Some(file);
    }
    let left: Vec<usize> = (0..drawn.len()).collect();
    (!left.is_empty())
        .then(|| redrawn_file((document, source), drawn, &left))
        .flatten()
}

/// The second file with the fonts of `drawn` at `chosen` redrawn; `None` where no second file can
/// be written — a source opened by a password is not reopened without it.
fn redrawn_file(
    (document, source): (&Document, &Document),
    drawn: &[Drawn<'_>],
    chosen: &[usize],
) -> Option<Redrawn> {
    let chosen: Vec<&Drawn<'_>> = chosen.iter().filter_map(|at| drawn.get(*at)).collect();
    let mut at: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut direct: FontsByValue<ObjectId> = FontsByValue::new();
    for one in &chosen {
        at.extend(one.written.objects.clone());
        if one.used.id.is_none() {
            direct.push(one.used.dict.clone(), one.written.font);
        }
    }
    for id in left_behind(document, &chosen, &at) {
        at.insert(id, Object::Null);
    }
    if !direct.is_empty() {
        for number in document.xref().object_numbers() {
            let id = document.defined_id(number);
            if at.contains_key(&id) {
                continue;
            }
            if let Some(object) = naming(&document.get(id), &direct, 0) {
                at.insert(id, object);
            }
        }
    }
    Some(Redrawn {
        document: super::as_drawn::second_file(document, &at)?,
        at: chosen.iter().map(|one| one.written.font).collect(),
        fonts: chosen
            .iter()
            .map(|one| RedrawnFont {
                // A font the conversion gave a number of its own first (`super::numbered`) is
                // named as the source holds it.
                object: one.used.id.filter(|id| !source.get(*id).is_null()),
                font: base_font(document, &one.used.dict),
                written: one.written.name.clone(),
                glyphs: one.written.codes,
                characters: one.written.characters,
                counted: one.written.lost.len(),
                counted_written: one.written.counted.len(),
                undrawn: one.written.undrawn,
                unshaped: one.written.unshaped,
                stand_in: one.font.is_substituted(),
                readings: one.readings,
            })
            .collect(),
    })
}

/// The objects of the source's fonts that nothing names once the fonts of `chosen` are the ones at
/// `at`: the descendant, the program or the `CMap` that was replaced, which a rule asked of every
/// object of the file would still find.
fn left_behind(
    document: &Document,
    chosen: &[&Drawn<'_>],
    at: &BTreeMap<ObjectId, Object>,
) -> BTreeSet<ObjectId> {
    let mut left: BTreeSet<ObjectId> = chosen
        .iter()
        .flat_map(|one| objects_of(document, one.used))
        .filter(|id| !at.contains_key(id))
        .collect();
    let mut queue = VecDeque::new();
    references(&Object::Dictionary(document.trailer().clone()), &mut queue);
    let others = document
        .xref()
        .object_numbers()
        .map(|number| document.defined_id(number));
    for id in others.filter(|id| !left.contains(id)) {
        match at.get(&id) {
            Some(object) => references(object, &mut queue),
            None => references(&document.get(id), &mut queue),
        }
    }
    while let Some(id) = queue.pop_front() {
        if left.remove(&id) {
            references(&document.get(id), &mut queue);
        }
    }
    left
}

/// `object` with a reference to its redrawn font wherever it holds one of `direct` by value;
/// `None` where it holds none.
fn naming(object: &Object, direct: &FontsByValue<ObjectId>, depth: usize) -> Option<Object> {
    if depth > MOST_DEPTH {
        return None;
    }
    let below = depth.saturating_add(1);
    let entries = |dict: &Dictionary| {
        let mut out: Option<Dictionary> = None;
        for (key, value) in dict.iter() {
            if let Some(value) = naming(value, direct, below) {
                out.get_or_insert_with(|| dict.clone())
                    .insert(key.clone(), value);
            }
        }
        out
    };
    match object {
        // Only a dictionary stating a subtype can be a font (Tables 109, 117 and 119).
        Object::Dictionary(dict) => {
            if dict.get("Subtype").is_some()
                && let Some(id) = direct.find(dict)
            {
                return Some(Object::Reference(*id));
            }
            entries(dict).map(Object::Dictionary)
        }
        Object::Stream(stream) => entries(&stream.dict).map(|dict| {
            Object::Stream(std::sync::Arc::new(Stream {
                dict,
                data: stream.data.clone(),
                decryption_failed: stream.decryption_failed,
            }))
        }),
        Object::Array(items) => {
            let mut out: Option<Vec<Object>> = None;
            for (position, item) in items.iter().enumerate() {
                if let Some(item) = naming(item, direct, below)
                    && let Some(place) = out.get_or_insert_with(|| items.to_vec()).get_mut(position)
                {
                    *place = item;
                }
            }
            out.map(|items| Object::Array(items.into()))
        }
        _ => None,
    }
}

/// Why no font is redrawn in a document naming more than [`MOST_FONTS`].
const TOO_MANY_FONTS: &str = "it is one of more than 256 fonts of this document that need it, the \
     most this converter redraws in one document";
/// Why a font that needs one of [`READINGS`] the caller withheld is not redrawn.
const READING_WITHHELD: &str = "its shapes would be another face's, or its widths or its choice of \
     glyphs this viewer's, because the file does not state them, and that is a loss of its own \
     that nothing authorised (stand-in-outlines, layout-from-this-viewer or \
     glyphs-from-to-unicode)";
/// Why a font past [`MOST_PROGRAM_BYTES`] is not redrawn.
const PROGRAMS_TOO_LARGE: &str = "the programs redrawn before it in this document take the 64 MiB \
     this converter writes of them";

/// Why a font showing a code the file states no character for is not redrawn at a target that asks
/// one of every code.
const CHARACTER_NOT_STATED: &str = "the document shows a code in it that the file states no \
     character for, and this target asks a character of every code shown: written as the file's, \
     one would be this viewer's guess (ISO 19005-2 section 6.2.11.7.2, which Level B does not ask)";

/// Why a font whose map keeps no count of the producer's is not redrawn where nobody authorised
/// [`Loss::CountedCharacter`] nor [`Loss::UnknownCharacter`].
const COUNT_NOT_KEPT: &str = "this viewer reads a character for a code shown in it by counting on \
     past the end of a ToUnicode range, and the map of a font written from outlines could not keep \
     that, which is a loss of its own that nothing authorised (counted-character, which writes the \
     character, or unknown-character, which leaves it out)";

/// Why a font holding a glyph this viewer refused is not redrawn where nobody authorised
/// [`Loss::UnreadableProgram`].
const GLYPHS_NOT_DRAWN: &str = "this viewer could not draw every glyph the document shows in it, \
     so the font written would lack a shape the producer's program describes, and that is a loss \
     of its own that nothing authorised (unreadable-program)";
/// Why a font is not redrawn in a document no second file can be written of.
const NO_SECOND_FILE: &str = "no second file could be written of this document to hold it: a file \
     read by scanning is not written whole where it is encrypted or past the size this converter \
     writes, and one opened by a password or stating no file identifier is not reopened";
/// Why a font [`written::stands`] refused is not redrawn.
const NOT_PROVED: &str = "read back, the font written did not show every character as the source's \
     does, so it was not used";
/// What ends the search for producers' programs to put back at [`MOST_CONVERSIONS`].
const CONVERSIONS_SPENT: &str = "the 18 conversions one document is given were spent before every \
     font was tried with its own program, so a font written from its outlines may have been able \
     to keep it";
/// What is said where the redrawn document converts to no better an answer.
const NO_BETTER: &str = "with its fonts written from the outlines the document would keep as many \
     pages as pictures or take a loss it does not take now, so it was left as it was";
/// What is said where the redrawn document does not convert at all.
const NOT_CONVERTED: &str = "the document could not be converted again with its fonts written from \
     the outlines";

#[cfg(test)]
mod tests {
    use super::*;

    /// The set that has to be redrawn, found by halves in no more conversions than the bound keeps
    /// for it: `2 log₂ n` for one font among `n`.
    #[test]
    fn halves_find_the_fonts_that_have_to_be_redrawn() {
        for needed in [vec![0], vec![200], vec![255], vec![3, 4], vec![0, 255]] {
            let mut asked = 0usize;
            let found = fewest((0..MOST_FONTS).collect(), |redrawn| {
                asked += 1;
                needed.iter().all(|font| redrawn.contains(font))
            });
            assert_eq!(found, needed);
            if needed.len() == 1 {
                assert!(asked <= MOST_CONVERSIONS - 2, "{asked} conversions");
            }
        }
    }

    /// A set the bound stopped short of trying is left redrawn, never answered as kept.
    #[test]
    fn an_untried_font_stays_redrawn() {
        assert_eq!(fewest(vec![0, 1, 2], |_| false), vec![0, 1, 2]);
    }

    #[test]
    fn a_direct_font_is_named_wherever_it_stands_by_value() {
        let name = |text: &str| Object::Name(pdf_syntax::object::Name::new(text.as_bytes()));
        let dict = |entries: &[(&str, Object)]| {
            let mut dict = Dictionary::new();
            for (key, value) in entries {
                dict.insert(pdf_syntax::object::Name::new(key.as_bytes()), value.clone());
            }
            dict
        };
        let font = dict(&[("Type", name("Font")), ("Subtype", name("TrueType"))]);
        let other = dict(&[("Type", name("Font")), ("Subtype", name("Type1"))]);
        let id = ObjectId::new(9, 0);
        let mut direct = FontsByValue::new();
        direct.push(font.clone(), id);
        let page = |f1: Object| {
            Object::Dictionary(dict(&[(
                "Resources",
                Object::Dictionary(dict(&[(
                    "Font",
                    Object::Dictionary(dict(&[
                        ("F1", f1),
                        ("F2", Object::Dictionary(other.clone())),
                    ])),
                )])),
            )]))
        };
        assert_eq!(
            naming(&page(Object::Dictionary(font)), &direct, 0),
            Some(page(Object::Reference(id)))
        );
        assert_eq!(naming(&page(Object::Null), &direct, 0), None);
    }
}
