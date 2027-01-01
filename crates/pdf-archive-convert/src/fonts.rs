//! The font programs a conversion embeds, and the advances it restates inside them.
//!
//! `doc/pdf-a-conversion-limits.md` section 4.9 is the specification for both, and the two are
//! one subject because they need the same construction: a program whose stated advances are the
//! numbers the font *dictionary* already states.
//!
//! # The two things done here, and the one that is never done
//!
//! - **A font the file never embedded** (ISO 19005-2 section 6.2.11.4.1, ISO 19005-4 section
//!   6.2.10.4.1) gets one of the faces this program ships, embedded and reported. Section 4.9's
//!   argument for making that the default rather than a refusal is that a PDF whose font is not
//!   embedded *has no appearance of its own* — every reader picks a face at display time and they
//!   pick different ones — so embedding one removes an indeterminacy rather than creating one,
//!   and `doc/questions/A47` settled it.
//! - **A font whose program disagrees with its dictionary** (ISO 19005-2 section 6.2.11.5,
//!   ISO 19005-4 section 6.2.10.5) has the *program* restated, never the dictionary.
//!
//! Section 4.9 sets out three routes to make the two statements agree and ranks them, and getting
//! the last two the wrong way round moves every line of the document:
//!
//! 1. **A metric-compatible face**, whose own advances already are the file's numbers. Free, and
//!    it is the commonest case by far, because the faces this program ships are metric-compatible
//!    with §9.6.2.2's fourteen.
//! 2. **The program's advances restated** to the numbers the file already states.
//!    [`pdf_font::restate`] is that, and ISO 32000-2 §9.2.4 is why it costs nothing on the page:
//!
//!    > Storing this information in the font dictionary, although redundant, enables a PDF
//!    > processor to determine glyph positioning without having to look inside the font program.
//!
//! 3. **`/Widths` restated to match the program.** **Never.** `/Widths` is what positions the
//!    glyphs, so this is the one of the three that moves the text — and nothing in this file
//!    writes a `/Widths`, a `/W` or a `/DW`, which is what makes that true by construction rather
//!    than by care.
//!
//! # The same agreement going down the page
//!
//! ISO 19005-4 section 6.2.10.5's third paragraph asks it again of a composite font shown in
//! writing mode 1, between §9.7.4.3's `/DW2` and `/W2` and the program's `vmtx`. Part 2 states no
//! such rule, so the two are separate `Rewrite`s: at a PDF/A-2 target nothing asks for the
//! vertical one and `doc/adr/0947`'s first rule is that nothing else may happen.
//!
//! **Route 3 is forbidden there by a clause rather than by an inference.** §9.9.1:
//!
//! > The "vhea" and "vmtx" tables that specify vertical metrics shall never be used by a PDF
//! > processor. The only way to specify vertical metrics in PDF shall be by means of the DW2 and
//! > W2 entries in a CIDFont dictionary.
//!
//! So restating the program is unobservable to any conforming reader, and restating the
//! dictionary would move every glyph on a vertical line on the authority of a table nothing may
//! consult. **Both restatements replace the same stream**, which is why [`Metrics`] holds one
//! replacement per program object and a set per requirement saying which asked for it: a font
//! disagreeing in both directions is restated twice into one set of bytes, and a map per rewrite
//! would drop the second write in silence.
//!
//! # Why the face is the compiled-in one and never the machine's
//!
//! [`pdf_font::standard::shipped_face`] rather than `pdf_font::substitute::find`, and the
//! difference is two requirements rather than a preference. ISO 19005-2 section 6.2.11.4.1
//! admits only a program that may lawfully be embedded for unlimited universal rendering, which
//! a face installed on somebody's machine generally may not be; and an archived file that
//! depended on which machine converted it would be the indeterminacy the format exists against.
//!
//! **Where no shipped face covers a document's characters, this refuses by name** rather than
//! embedding a face that draws the wrong thing — `doc/questions/A47`'s "refuse rather than
//! guess", which is also section 2.1's line about a substitution that answers *what does this
//! glyph look like* being unable to answer *which character is this code*.

mod as_read;
mod assumed_names;
mod bystanders;
mod cff_notdef_glyph;
mod cid_cff_notdef_glyph;
mod cid_notdef_glyph;
mod composite;
mod described;
pub(crate) mod embedded_cmap;
mod empty;
mod fresh_cid;
mod lgc_pack;
mod machine_bar;
mod machine_cid;
mod made_symbolic;
mod names;
mod no_descendant;
mod notdef_format;
mod notdef_glyph;
mod notices;
mod pack;
mod photographed;
pub(super) mod rekeyed;
mod shared_programs;
mod sharers;
mod truetype_cmap;
mod twin_codes;
mod untagged;

pub use machine_bar::MachineFaceLeft;

pub use lgc_pack::{LgcFace, LgcPack};
pub use pack::{CjkPack, Collection, PackFiles, PackGap};

pub use described::Described;
pub(super) use described::{state_laid_out_widths, undrawn};
pub(super) use names::{
    ROW as UTF8_NAMES_ROW, bound_name_objects, reached, reached_by_the_output,
    restate as restate_font_names,
};
pub(super) use notdef_format::notdef_not_given;
pub(super) use photographed::recorded as recorded_pages;
pub use photographed::{
    DOTS_PER_INCH, FixedGroup, FixedGroups, MAX_GROUP_NAME_CHARS, MAX_GROUPS_NAMED,
    MAX_MISSING_NAMED, MAX_TEXT_CHARS, PhotographedPage,
};
pub(super) use photographed::{Gate, Pictures, elided, every_page, leaves_named, taken_away};
pub(super) use truetype_cmap::ANSWERED as TRUETYPE_CMAP_ROWS;
pub(super) use truetype_cmap::NOTDEF_ROWS as TRUETYPE_NOTDEF_ROWS;
pub(super) use truetype_cmap::STANDARD_ROUTE_ROWS as TRUETYPE_ENCODING_ROWS;
pub(super) use truetype_cmap::{CmapRestated, restated as truetype_cmaps_restated};
pub(super) use truetype_cmap::{NOTDEF_NOT_GIVEN, notdef_fonts_have_truetype_programs};

use std::borrow::Cow;
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use pdf_archive::survey::{SelectedFont, Survey};
use pdf_font::standard::{ShippedFace, SuppliedFace};
use pdf_font::substitute::Format;
use pdf_font::{Code, LoadedFont};
use pdf_model::content::ledger::Outcome;
use pdf_syntax::Document;
use pdf_syntax::filter::Damage;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_syntax::serialize::flate_encode;

use super::COMPRESSION_LEVEL;
use super::decision::{Because, Loss, Losses};
use super::prepare::Spare;
use super::shown_fonts::{self, distinct_codes};
use super::to_unicode::unknown::{Counting, UnknownCharacters, losses_of};

/// The tolerance both parts allow between a dictionary's width and its program's, in ems.
///
/// ISO 19005-2 section 6.2.11.5 and ISO 19005-4 section 6.2.10.5 state the same number: a
/// thousandth of a text space unit. It is restated here rather than taken from `pdf_archive`
/// because this decides *whether a rewrite is needed*, which is a different question from
/// whether the file conforms, and a converter that read the validator's constant would silently
/// follow it if it ever came to mean something else.
const CONSISTENT: f32 = 0.001;

/// Which of section 4.9's two permitted metric routes one font took.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricRoute {
    /// Route 1: the face's own advances already are the numbers the dictionary states.
    FaceMetrics,
    /// Route 2: the program's advances were restated to the dictionary's numbers.
    RestatedProgram,
}

impl MetricRoute {
    /// A stable word for the report's machine-readable form.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::FaceMetrics => "face-metrics",
            Self::RestatedProgram => "restated-program",
        }
    }

    /// What the route did, in one clause for a person.
    #[must_use]
    pub const fn describe(self) -> &'static str {
        match self {
            Self::FaceMetrics => {
                "the face's own advances are the widths the file states, so nothing was restated"
            }
            Self::RestatedProgram => {
                "the program's advances were restated to the widths the file already states, \
                 which is what keeps every glyph where the content stream put it"
            }
        }
    }
}

/// One font this conversion embedded a face into, named for the report.
///
/// `doc/pdf-a-conversion-limits.md` section 4.9 asks for exactly these four things per font: the
/// face requested, the face used, which metric route was taken, and — through
/// [`super::Conversion::recorded`] — an `xmpMM:History` entry saying so. Beside them, what
/// embedding it lost, so that the report and the history name every loss per font.
// `Eq` is deliberately absent: `fitting` is the reader's own horizontal scale, a real number, and
// a type holding one has no reflexive equality to claim (`doc/adr/1210`'s reason).
#[derive(Debug, Clone, PartialEq)]
pub struct SubstitutedFont {
    /// The resource name the content stream selected the font by.
    pub resource: String,
    /// The `/BaseFont` the document asked for.
    pub requested: String,
    /// The face this conversion embedded in its place.
    pub face: String,
    /// Whose face it was — this program's, or the operator's.
    pub authority: FaceAuthority,
    /// Which of section 4.9's two metric routes it took.
    pub route: MetricRoute,
    /// What this conversion wrote around the program for a font that stated no descriptor, or
    /// `None` where the file's own descriptor received it (`doc/adr/2146`).
    pub described: Option<Described>,
    /// What embedding this font lost: `machine-face` where the viewer drew it from a face of this
    /// machine's (`doc/adr/2162`), `substitute-stretch` where it drew the shipped face narrowed to
    /// the file's widths (`doc/adr/2262`), and nothing where the output draws what the viewer did.
    pub losses: Losses,
    /// The horizontal scale the viewer drew the shipped face at, where it drew one, and what
    /// embedding did with it.
    pub fitting: Option<Fitting>,
    /// The codes the file's own encoding sent to `.notdef`, or named by a name no route reaches
    /// ([`Self::unreached_glyphs`]), that were given an empty glyph in the embedded program, which
    /// `doc/questions/A48` allows on condition that each is reported and recorded (`doc/adr/2458`).
    pub empty_glyphs: Vec<u8>,
    /// The codes of [`Self::empty_glyphs`] the file's encoding names by a glyph name no route
    /// reaches a glyph by — neither the Adobe Glyph List nor a face's `post` table — rather than
    /// sending them to `.notdef`: the window drew nothing for them (`doc/adr/2880`,
    /// `doc/adr/3493`).
    pub unreached_glyphs: Vec<u8>,
    /// The CIDs a composite font's pages show that the window drew no glyph for, each sent by the
    /// `/CIDToGIDMap` to a glyph that draws nothing rather than to `.notdef` (`doc/adr/2824`),
    /// reported and recorded on `doc/questions/A48`'s condition.
    pub empty_cids: Vec<u16>,
    /// Whether the font was a Type 0 font naming no `CIDFont`, and the one this conversion wrote
    /// for it sends every CID to a glyph that draws nothing (ADR 3109); [`Self::empty_cids`] are
    /// then the CIDs its pages show.
    pub descendant_written: bool,
    /// The codes Annex D encodes twice that the font's encoding now names for the character ISO
    /// 32000-1 says each means, so that each reaches a glyph of its own (`doc/adr/2723`).
    pub twin_codes: Vec<u8>,
    /// The program the file held only the front of, which this substitution dropped, where the
    /// font had one (`doc/adr/2636`).
    pub cut_program: Option<CutProgram>,
    /// The machine's face the window drew the font from, and why the archive holds another, where
    /// [`Self::losses`] names `machine-face` (ADR 10018).
    pub machine_face_left: Option<MachineFaceLeft>,
    /// The font this entry substituted, as a content stream's lookup finds it — its object, or
    /// its dictionary where a resource dictionary states it directly — so that an entry whose
    /// font no object of the output holds is not reported (`doc/adr/2454`).
    pub(crate) font: Outcome,
}

/// A font program the file does not hold whole — its decode stops short of the data its filters
/// describe, or it decodes whole and is not a program in the format it is filed under — dropped
/// so that a face takes the font's place (`doc/adr/2636`).
///
/// Also a program this reader refused over the map its `CIDFont` selects glyphs by, which the
/// window drew as nothing and the conversion writes drawing that nothing (ADR 7382).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CutProgram {
    /// The descriptor key the program stood under: `FontFile`, `FontFile2` or `FontFile3`.
    pub key: &'static str,
    /// Where the decode stopped — [`pdf_syntax::filter::Damage::Truncated`],
    /// [`pdf_syntax::filter::Damage::Corrupt`] or [`pdf_syntax::filter::Damage::CheckValue`] —
    /// or `None` where it decoded whole and this reader's parse of the program's format refused
    /// the bytes ([`pdf_archive::program_unparsed`]).
    pub damage: Option<Damage>,
    /// Whether the window draws the font as nothing — its widths alone (`doc/adr/1094`) — rather
    /// than from the substitute face it draws an unreadable program from (`doc/adr/2870`): the
    /// font then reaches no substitute, which for a composite font is one with neither a
    /// `/ToUnicode` nor a character collection this reader carries (ISO 32000-2 §9.7.4.2).
    pub drawn_as_nothing: bool,
    /// The `/CIDToGIDMap` the program's Type 2 `CIDFont` states — a solidus, then the name's bytes
    /// read as UTF-8 — where it is a name other than `Identity` and this reader refused the font
    /// over it rather than over the program's bytes, drawing none of them: the program decodes
    /// whole and is a program in its format, and the loss is `refused-map-as-drawn` (ADR 7382,
    /// `doc/questions/A2370`).
    pub refused_map: Option<String>,
}

impl SubstitutedFont {
    /// What the file held for this font before the face was embedded, as the verb phrase the
    /// report and the file's own history put after the font's name: nothing, or a program this
    /// conversion removed (`doc/adr/2636`), whose reason `CutProgram::describe` gives (ADR 3338).
    #[must_use]
    pub fn what_the_file_held(&self) -> &'static str {
        if self.cut_program.is_some() {
            "carried a program this conversion removed"
        } else {
            "was not embedded"
        }
    }
}

impl CutProgram {
    /// What was dropped and why, in one clause, for the report and for the file's own
    /// `xmpMM:History` alike.
    #[must_use]
    pub fn describe(&self) -> String {
        let drawn = if self.drawn_as_nothing {
            "this reader drew none of its glyphs, so none of the glyphs the page shows in the \
             program written draws a mark either"
        } else {
            "this reader drew the font from a substitute face, as it draws a font that embeds no \
             program, and the face written is that substitute"
        };
        if let Some(value) = &self.refused_map {
            return format!(
                "its CIDFont states the CIDToGIDMap {value}, which ISO 32000-2 Table 115 does not \
                 admit (if the value is a name, it shall be Identity), and this reader drew none of \
                 the {} program's glyphs through it; the producer's program was removed at the \
                 loss refused-map-as-drawn, and {drawn}",
                self.key
            );
        }
        match self.damage {
            Some(damage @ (Damage::Truncated | Damage::Corrupt)) => format!(
                "its {} stream's data does not decode whole ({damage:?}), so the file held only the \
                 front of its program, which ISO 32000-2 section 9.9 does not count as embedded; \
                 that front was removed, and {drawn}",
                self.key
            ),
            // The decode reached its end: what the file holds is a whole program its own check,
            // or its filter's alphabet, disowns, not the front of one (ADRs 3326, 3338).
            Some(Damage::CheckValue) => format!(
                "its {} stream's data decodes to its end and the check value the stream carries \
                 over the decoded program disagrees with it (CheckValue), so the program is not \
                 the one its producer wrote, which ISO 32000-2 section 9.9 does not count as \
                 embedded; those bytes were removed, and {drawn}",
                self.key
            ),
            Some(damage) => format!(
                "its {} stream's data decodes to its end past what its filter's format does not \
                 admit ({damage:?}), so the program is not certainly the one its producer wrote, \
                 which ISO 32000-2 section 9.9 does not count as embedded; those bytes were \
                 removed, and {drawn}",
                self.key
            ),
            None => format!(
                "its {} stream's data decodes whole and is not a program in the format it is filed \
                 under, which ISO 32000-2 section 9.9 does not count as embedded; those bytes were \
                 removed, and {drawn}",
                self.key
            ),
        }
    }
}

/// What an empty glyph given in place of `.notdef` is, in one clause naming the codes and the
/// clause, for the report and for the file's own `xmpMM:History` alike (`doc/questions/A48`).
///
/// A font made symbolic reaches its empty glyphs through its `cmap` rather than by a name
/// (`doc/adr/3125`), and the clause says which.
#[must_use]
pub(super) fn empty_glyphs_given(font: &SubstitutedFont) -> String {
    let reached = if font.described == Some(Described::MadeSymbolic) {
        "reached through the symbolic font's cmap and given no /ToUnicode entry"
    } else {
        "named outside the Adobe Glyph List"
    };
    let on_notdef: Vec<u8> = font
        .empty_glyphs
        .iter()
        .copied()
        .filter(|code| !font.unreached_glyphs.contains(code))
        .collect();
    let mut clauses = Vec::new();
    if !on_notdef.is_empty() {
        clauses.push(format!(
            "the codes {} reached .notdef under the file's own encoding, which ISO 19005-2 section \
             6.2.11.8 and ISO 19005-4 section 6.2.10.9 forbid a text-showing operator to \
             reference, and were each given a glyph that draws nothing at the width the font \
             dictionary states, {reached} so that no character is stated for them",
            empty::listed(&on_notdef)
        ));
    }
    // The file's own `/ToUnicode` may state a character for such a code; it is the producer's
    // and is kept, and the glyph this conversion gives states none of its own (`doc/adr/3493`).
    if !font.unreached_glyphs.is_empty() {
        clauses.push(format!(
            "the codes {} are named by the file's own encoding with glyph names that neither the \
             Adobe Glyph List nor any face's post table reaches, so this viewer drew nothing for \
             them (doc/adr/2880); they were each given a glyph that draws nothing at the width \
             the font dictionary states, {reached} so that this conversion states no character \
             for them (doc/adr/3493)",
            empty::listed(&font.unreached_glyphs)
        ));
    }
    clauses.join("; ")
}

/// What an empty glyph given to a CID the window drew nothing for is, in one clause naming the
/// CIDs and the clause, for the report and for the file's own `xmpMM:History` alike
/// (`doc/adr/2824`, on `doc/questions/A48`'s condition).
#[must_use]
pub(super) fn empty_cids_given(cids: &[u16], descendant_written: bool) -> String {
    let listed = cids
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    if descendant_written {
        return format!(
            "the Type 0 font named no CIDFont, so this viewer drew nothing for it and moved past \
             each code by the default width its widths alone give; the CIDFont written for it \
             states that width and sends every CID, the CIDs {listed} its pages show among them, \
             by its CIDToGIDMap to a glyph that draws nothing at that width, rather than to \
             .notdef, which ISO 19005-2 section 6.2.11.8 and ISO 19005-4 section 6.2.10.9 forbid \
             a text-showing operator to reference; what each code means is still the font's \
             ToUnicode"
        );
    }
    format!(
        "the CIDs {listed} were drawn by this viewer as nothing, the face it drew the font from having no \
         glyph for them, and are each sent by the CIDToGIDMap to a glyph that draws nothing at the \
         width the CIDFont states, rather than to .notdef, which ISO 19005-2 section 6.2.11.8 and \
         ISO 19005-4 section 6.2.10.9 forbid a text-showing operator to reference; what each CID \
         means is still its character collection's and the font's ToUnicode"
    )
}

/// What naming a font's twin codes restated, for the report and the file's own `xmpMM:History`
/// alike (`doc/adr/2723`).
#[must_use]
pub(super) fn twin_codes_named(codes: &[u8]) -> String {
    twin_codes::described(codes)
}

/// Whose font program a substitution embedded.
///
/// **Two, and the difference is a licence rather than a preference.** ISO 32000-2 §9.9.1:
///
/// > One of the conditions may be that the font program cannot be embedded, in which case it
/// > should not be incorporated into a PDF file.
///
/// ISO 19005-2 section 6.2.11.4.1 admits only a program that may lawfully be embedded for
/// unlimited universal rendering. For a face this program ships, that is a fact the project
/// checked once and recorded in `data/standard-fonts/PROVENANCE.md`; for a face an operator
/// names on the command line it is a fact **only the operator can state**, and naming the file
/// is the statement. So the two are kept apart everywhere they are reported — in the run's own
/// report and in the output's `xmpMM:History` — rather than both appearing as *a face was
/// embedded* (`doc/rfc/0007`'s `supply`, `doc/adr/1209`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaceAuthority {
    /// One of the faces this program ships, whose licence the project checked once.
    Shipped,
    /// A program the operator named with `--font`, on the operator's own authority.
    Operator,
    /// The face of the converting machine's the viewer drew the font from, whose own `OS/2`
    /// `fsType` permits embedding it (`doc/adr/2773`).
    Machine,
}

impl FaceAuthority {
    /// A stable word for the report's machine-readable form.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Shipped => "shipped",
            Self::Operator => "operator",
            Self::Machine => "machine",
        }
    }

    /// Whose the face was, in one clause for a person reading the file's own provenance.
    #[must_use]
    pub const fn describe(self) -> &'static str {
        match self {
            Self::Shipped => "a face this program ships",
            Self::Operator => {
                "a program the converting operator named, who states it may lawfully be embedded \
                 for unlimited, universal rendering"
            }
            Self::Machine => {
                "the face installed on the converting machine that this viewer drew the font from, \
                 whose own OS/2 fsType permits embedding it"
            }
        }
    }
}

/// What a substitution did with the horizontal scale the viewer drew the shipped face at
/// (ADR 0358).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fitting {
    /// Embedding the face unmodified removed it: the figure the loss `substitute-stretch` is
    /// about (`doc/adr/2262`).
    Removed(f32),
    /// It was written into the embedded program's outlines, so that the output draws what the
    /// viewer did and nothing is lost (`doc/adr/2769`).
    Written(f32),
}

/// One face a substitution may embed: this program's, the one an operator named, or the machine's
/// face the viewer drew the font from.
///
/// **One type rather than two paths**, because everything after the choice is the same: §9.9's
/// Table 124 decides which key carries it, [`face_widths`] asks it for the glyph each shown code
/// selects, and [`pdf_font::restate`] makes its advances the numbers the dictionary already
/// states so that no glyph moves. What differs is only where the bytes came from and who said
/// they could be embedded, which is [`FaceAuthority`].
enum Face {
    /// [`pdf_font::standard::shipped_face`]'s answer.
    Shipped(ShippedFace),
    /// [`pdf_font::standard::supplied_face`]'s answer, over bytes the operator named.
    Supplied(SuppliedFace, String),
    /// The same answer over the bytes of the machine's face the viewer drew the font from, with
    /// the face's own name and its licence for the report, and the shipped face it stands in
    /// for, which the restatement's proof is given (`doc/adr/2773`).
    Machine(SuppliedFace, String, Box<ShippedFace>),
    /// The same answer over the bytes of a face of the Latin-Greek-Cyrillic pack, where the
    /// shipped face lacks a code the page shows (`doc/adr/2934`).
    Pack(SuppliedFace, LgcFace),
}

impl Face {
    /// The program's bytes.
    fn program(&self) -> &[u8] {
        match self {
            Self::Shipped(face) => face.program,
            Self::Supplied(face, _) | Self::Machine(face, ..) | Self::Pack(face, _) => {
                &face.program
            }
        }
    }

    /// Which reader the bytes belong to, which §9.9's Table 124 turns into a `/FontFile` key.
    const fn format(&self) -> Format {
        match self {
            Self::Shipped(face) => face.format,
            Self::Supplied(face, _) | Self::Machine(face, ..) | Self::Pack(face, _) => face.format,
        }
    }

    /// The glyph a code selects in this face, where it selects one.
    fn glyph(&self, code: u8) -> Option<u16> {
        match self {
            Self::Shipped(face) => face.glyph(code),
            Self::Supplied(face, _) | Self::Machine(face, ..) | Self::Pack(face, _) => {
                face.glyph(code)
            }
        }
    }

    /// The face's own name, for a report that has to say which face was embedded.
    fn describe(&self) -> String {
        match self {
            Self::Shipped(face) => face.describe().to_owned(),
            Self::Supplied(_, named) | Self::Machine(_, named, _) => named.clone(),
            Self::Pack(_, face) => face.describe().to_owned(),
        }
    }

    /// Whose face it was.
    const fn authority(&self) -> FaceAuthority {
        match self {
            // The pack is this program's second download, its licence read once (ADR 2630).
            Self::Shipped(_) | Self::Pack(..) => FaceAuthority::Shipped,
            Self::Supplied(..) => FaceAuthority::Operator,
            Self::Machine(..) => FaceAuthority::Machine,
        }
    }
}

/// One font whose own embedded program had its advances restated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestatedFont {
    /// The resource name the content stream selected the font by.
    pub resource: String,
    /// The `/BaseFont` the document states.
    pub requested: String,
    /// How many of the program's glyphs had their advance restated.
    pub glyphs: usize,
    /// How many had their `vmtx` advance height restated, going down the page.
    ///
    /// ISO 19005-4 section 6.2.10.5's third paragraph, and zero for every font a page does not
    /// set vertically — which is nearly all of them. The two counts are separate because the
    /// two requirements are: a document can fail either without the other.
    pub heights: usize,
    /// The codes ISO 32000-2 Annex D encodes twice that the encoding now names for the character
    /// ISO 32000-1 says each means, each reaching a copy of its twin's glyph (`doc/adr/3153`).
    pub twin_codes: Vec<u8>,
}

/// The requirement the embedding answers.
pub(super) const EMBEDDED_PROGRAMS: &str = "fonts/font-programs-embedded";

/// The row whose Type 0 fonts state no one readable `CIDFont` (ISO 32000-2 §9.7.6.1), which the
/// embedded faces answer as they answer [`EMBEDDED_PROGRAMS`].
pub(super) const DESCENDANT_ROW: &str = "fonts/descendant-fonts-holds-one-cidfont";

/// Why a program is not cut to the glyphs a font showed where the survey kept only part of that.
const SHOWN_NOT_ALL_READ: &str = "this document holds more content, or more distinct text, than this \
     conversion's survey reads and keeps, so the survey may hold only part of what this font \
     showed, and a program cut to the \
     glyphs it saw would leave out the glyph of a code drawn later and that code would reach no \
     glyph; ISO 19005-2 section 6.2.11.4.1 and ISO 19005-4 section 6.2.10.4.1 require every glyph \
     shown to be embedded";

/// Refuses a route that cuts a program to the glyphs `used` showed where the survey did not keep
/// every string it showed (`pdf_archive::survey::SelectedFont::shown_complete`, `doc/adr/5625`).
///
/// # Errors
///
/// [`Because::NotBuiltYet`] with [`SHOWN_NOT_ALL_READ`].
fn every_string_read(used: &SelectedFont) -> Result<(), Because> {
    if used.shown_complete {
        Ok(())
    } else {
        Err(Because::NotBuiltYet(SHOWN_NOT_ALL_READ))
    }
}

/// Why a face or a program is not asked only about the codes the survey kept.
const SHOWN_NOT_ALL_ASKED: &str = "this document holds more content, or more distinct text, than this \
     conversion's survey reads and keeps, so the survey may hold only part of what this font \
     showed, and a face or a program \
     asked only about the codes it saw could leave a code drawn later reaching no glyph or at a \
     width the program does not state; ISO 19005-2 sections 6.2.11.5 and 6.2.11.8 and ISO 19005-4 \
     sections 6.2.10.5 and 6.2.10.9 ask that of every code shown";

/// Refuses a route that asks a whole face, or the file's own program, about the codes `used`
/// showed — for a glyph, for a width or for a vertical advance — where the survey did not keep
/// every string it showed (`doc/adr/5645`).
///
/// # Errors
///
/// [`Because::NotBuiltYet`] with [`SHOWN_NOT_ALL_ASKED`].
fn every_code_asked(used: &SelectedFont) -> Result<(), Because> {
    if used.shown_complete {
        Ok(())
    } else {
        Err(Because::NotBuiltYet(SHOWN_NOT_ALL_ASKED))
    }
}

/// Font dictionaries told apart by value, each held with what is known of it.
///
/// **Found by a digest, then by equality.** A walk that meets every direct font of the file and
/// asks whether it is one of these would, compared with each in turn, cost a file of `n` direct
/// fonts of which `k` are held `n × k` comparisons of whole dictionaries (`doc/adr/5647`). The
/// digest is computed over the same parts equality reads, so two equal dictionaries share it.
#[derive(Debug)]
pub(super) struct FontsByValue<T> {
    /// Each font as the file wrote it, and what is known of it, in the order met.
    held: Vec<(Dictionary, T)>,
    /// The positions in `held` of the fonts of each digest.
    by_digest: BTreeMap<u64, Vec<usize>>,
}

/// The fonts written directly inside a resource dictionary that this conversion writes out as
/// objects of their own, each with the object.
pub(super) type DirectFonts = FontsByValue<ObjectId>;

/// No font written out, for a conversion that substitutes none.
pub(super) static NO_DIRECT_FONTS: DirectFonts = DirectFonts::new();

impl<T> Default for FontsByValue<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> FontsByValue<T> {
    /// No font.
    pub(super) const fn new() -> Self {
        Self {
            held: Vec::new(),
            by_digest: BTreeMap::new(),
        }
    }

    /// Holds `font` with `known`.
    pub(super) fn push(&mut self, font: Dictionary, known: T) {
        let position = self.held.len();
        self.by_digest
            .entry(digest_of(&font))
            .or_default()
            .push(position);
        self.held.push((font, known));
    }

    /// Whether no font is held.
    pub(super) fn is_empty(&self) -> bool {
        self.held.is_empty()
    }

    /// Each font and what is known of it, in the order met.
    pub(super) fn iter(&self) -> std::slice::Iter<'_, (Dictionary, T)> {
        self.held.iter()
    }

    /// What is known of `font`, where a dictionary equal to it is held.
    pub(super) fn find(&self, font: &Dictionary) -> Option<&T> {
        self.by_digest
            .get(&digest_of(font))?
            .iter()
            .filter_map(|position| self.held.get(*position))
            .find(|(held, _)| {
                #[cfg(test)]
                crate::counted::one(crate::counted::Work::FontCompared);
                held == font
            })
            .map(|(_, known)| known)
    }
}

/// A digest of `font` that two equal dictionaries share.
fn digest_of(font: &Dictionary) -> u64 {
    use std::hash::{Hash, Hasher};

    /// How deep the digest reads; past it, values add only their kind, which equal values share.
    const DEPTH: usize = 16;

    fn value(object: &Object, depth: usize, state: &mut std::collections::hash_map::DefaultHasher) {
        std::mem::discriminant(object).hash(state);
        if depth > DEPTH {
            return;
        }
        let deeper = depth.saturating_add(1);
        match object {
            Object::Null | Object::Stream(_) => {}
            Object::Boolean(flag) => flag.hash(state),
            Object::Integer(integer) => integer.hash(state),
            // Adding zero makes `-0.0` the `0.0` it equals.
            Object::Real(real) => (real + 0.0).to_bits().hash(state),
            Object::String(bytes) => bytes.hash(state),
            Object::Name(name) => name.hash(state),
            Object::Array(items) => {
                items.len().hash(state);
                for item in items.iter() {
                    value(item, deeper, state);
                }
            }
            Object::Dictionary(dict) => dictionary(dict, deeper, state),
            Object::Reference(id) => id.hash(state),
        }
    }

    fn dictionary(
        dict: &Dictionary,
        depth: usize,
        state: &mut std::collections::hash_map::DefaultHasher,
    ) {
        dict.len().hash(state);
        for (key, entry) in dict.iter() {
            key.hash(state);
            value(entry, depth, state);
        }
    }

    let mut state = std::collections::hash_map::DefaultHasher::new();
    dictionary(font, 0, &mut state);
    state.finish()
}

/// The font programs to embed, and the fonts they belong to.
#[derive(Debug, Default)]
pub(super) struct Substitutes {
    /// The target the conversion is for, which decides what a map beside an encoding holds; `None`
    /// where nothing is embedded yet.
    target: Option<(pdf_archive::Target, Counting)>,
    /// The report's line for each map written beside an encoding whose names this reader assumed
    /// ([`assumed_names`]), by the font it is for.
    pub(super) said: Vec<(Outcome, String)>,
    /// The fonts where such a name answers for a code this reader counted on to a character for, which
    /// the archive then does not give.
    pub(super) unknown: Vec<(Outcome, UnknownCharacters)>,
    /// The annotations the photographs were drawn with, whose marks are in them and which no page
    /// of the output lists (`super::fenced::TakenAlong`).
    pub(super) along: BTreeSet<ObjectId>,
    /// Those of `along` that stay on their page, and the form that draws nothing each is given for
    /// the appearance shown (`super::fenced::staying`).
    pub(super) emptied: Option<(
        BTreeMap<ObjectId, super::fenced::staying::Unshown>,
        ObjectId,
    )>,
    /// The font objects this conversion itself added, which `gains` writes whole into `written`
    /// where it would otherwise restate an object of the source (`doc/adr/2522`).
    added_fonts: BTreeSet<ObjectId>,
    /// The `/FontFile` entry each descriptor object gains.
    pub(super) at: BTreeMap<ObjectId, Embedding>,
    /// The stream objects this conversion adds, in the source's numbering.
    pub(super) written: BTreeMap<ObjectId, Object>,
    /// The program streams a font's descriptor named that the face written for it replaces: a
    /// program the file holds only the front of, or one this reader does not parse in its format
    /// (`doc/adr/2636`). No descriptor of the output names them, so no requirement on a program
    /// reaches them (ADR 7557).
    pub(super) dropped: BTreeSet<ObjectId>,
    /// The descendant `CIDFont` objects that gain a `/CIDToGIDMap` of `Identity`.
    ///
    /// §9.7.4.2 makes a Type 2 `CIDFont`'s `/CIDToGIDMap` what maps a CID to a glyph index of the
    /// embedded program, and Table 115 makes the entry required once a program is embedded — so
    /// a dictionary that stated none while its program was elsewhere owes one the moment this
    /// conversion writes a program in. `Identity` is the only value written, which is what the
    /// glyphs were chosen under (`doc/adr/1222`).
    pub(super) identity_cid_to_gid: BTreeSet<ObjectId>,
    /// What was done, per font.
    pub(super) done: Vec<SubstitutedFont>,
    /// The entries each font dictionary that stated no descriptor gains — `/FontDescriptor`, the
    /// widths it is laid out by, and where its face asks for one a `TrueType` `/Subtype` and an
    /// encoding §9.6.5.4 admits (`doc/adr/2146`).
    pub(super) described: BTreeMap<ObjectId, Dictionary>,
    /// Each font written directly inside a resource dictionary that gains entries, and the object
    /// it is written out as, entries included; the rewriter puts a reference to that object where
    /// the dictionary stood (`doc/adr/2162`).
    pub(super) direct: DirectFonts,
    /// The program stream each shipped face was written to, so that one document's fonts naming
    /// the same face share one copy of it.
    pub(super) programs: BTreeMap<&'static str, ObjectId>,
    /// The program stream each program written into a file's own descriptor was written to, so
    /// that two descriptors given the same bytes name one stream (`doc/adr/9774`).
    embedded: shared_programs::Embedded,
    /// What the CJK pack's route wrote into each descriptor, so that a font met again widens the
    /// one subset rather than writing a second (`doc/adr/2302`).
    packed: BTreeMap<ObjectId, pack::Packed>,
    /// What the re-keying route wrote into each descriptor, so that a font met again widens the
    /// one program rather than writing a second (`doc/adr/2378`).
    rekeyed: BTreeMap<ObjectId, rekeyed::Rekeyed>,
    /// The `Adobe-Identity` fonts no face can be keyed to, held until the pages that show them are
    /// known (`doc/adr/2394`).
    deferred: Vec<photographed::Deferred>,
    /// The content and resources each photographed page object is given, by the page's object.
    pub(super) photographs: BTreeMap<ObjectId, photographed::Photograph>,
    /// Every page photographed, for the report and the file's history.
    pub(super) photographed: Vec<PhotographedPage>,
    /// The page tree nodes whose `/Resources` no page inherits once every page below them is
    /// photographed, each of which the output writes without the entry (ISO 32000-2 §7.7.3.4: a
    /// page stating its own resources inherits none; `doc/adr/3193`).
    pub(super) inherited_by_none: BTreeSet<ObjectId>,
    /// The structure elements among [`Self::written`]: the source's own, without the leaves that
    /// named a photographed page (`untagged`). Every other edit of an element starts from them.
    pub(super) untagged_elements: BTreeSet<ObjectId>,
    /// The font objects the pages selected that no object of the output holds once the
    /// photographs have taken their pages' content and resources (`photographed::taken_away`,
    /// `doc/adr/3193`).
    pub(super) photographed_away: BTreeSet<ObjectId>,
    /// The content-stream requirements whose every page this conversion photographed, which the
    /// decision of each reads to know the page it fails on is no longer in the output.
    pub(super) fenced: BTreeSet<&'static str>,
    /// Those of them the site of the annotations' marks answers, no page's content holding the
    /// fault (`super::fenced::TakenAlong::of_the_marks`).
    pub(super) of_the_marks: BTreeSet<&'static str>,
    /// The program streams whose decode stopped short after every byte of the program, each
    /// written again whole at its own object (`doc/adr/3256`).
    pub(super) written_whole: BTreeSet<ObjectId>,
    /// The program streams this reader repaired to draw, each written again at its own object as
    /// the program it read (`as_read`, ADR 3569).
    pub(super) written_as_read: BTreeSet<ObjectId>,
    /// Every subset name this conversion writes, so that ISO 32000-2 §9.9.2's "different subsets
    /// of the same font in the same PDF file shall have different tags" holds across the whole
    /// converted file: the embedding's subsets here, and the appearances constructed after it
    /// name theirs through the same record (ADR 2838).
    pub(super) names: pdf_model::appearance::SubsetNames,
    /// Whether every place ISO 19005-2 section 6.1.8 (ISO 19005-4 section 6.1.7) failed at is a
    /// font or a descriptor whose font names the output writes as valid UTF-8, the Type 0 fonts'
    /// restated by Table 119 from their descendants' (`names`, `doc/adr/2846`).
    pub(super) font_names_restated: bool,
    /// The `TrueType` fonts embedded over a face Table 124 admits under the file's own
    /// dictionary whose stated encoding and `/Flags` reach, through the face's `cmap`, another
    /// glyph than the window drew for a code the page shows. Each is owed the `cmap` restatement
    /// that sends every code to the face's own glyph (`truetype_cmap`, `doc/adr/2744`; for the
    /// machine's face ADR 10175),
    /// and the substitution stands only where that restatement is prepared for it
    /// ([`owed_routes_restated`], `doc/adr/6685`).
    pub(super) owed_route: BTreeSet<ObjectId>,
    /// The Type 2 `CIDFont` objects whose `/CIDToGIDMap` is a name other than `Identity` that
    /// this substitution wrote drawing the nothing the window drew, each given a map stream of
    /// its own in place of the producer's name (ADR 7382); `sites::cid_to_gid_maps` answers
    /// `fonts/cid-to-gid-map-present` for these and no others of their kind.
    pub(super) refused_maps: BTreeSet<ObjectId>,
}

/// Why a face whose written route reaches other glyphs than the window drew is not embedded.
pub(super) const ROUTE_NOT_RESTATED: &str = "a font this file does not embed is drawn from a face \
     ISO 32000-2's Table 124 admits under the font's own dictionary, and once that face is \
     embedded the encoding and flags the file states reach, through the face's cmap, a glyph other \
     than the one this viewer drew for a code the page shows (§9.6.5.4); the cmap restatement that \
     would send each code back to the face's own glyph was not prepared for it, so the face is not \
     embedded: the conversion would change the page";

/// `substitutes`, refused where a font it embedded is owed a `cmap` restatement that `restated`
/// does not carry (`doc/adr/6685`).
///
/// The substitution writes the face and the file's own encoding route; the restatement writes
/// the route that reaches the face's glyphs, held glyph by glyph to the shipped face's own code
/// table. Each proves its own half, and a written font whose route alone would move a letter is
/// written only beside the restatement that moves it back.
pub(super) fn owed_routes_restated(
    substitutes: Result<Substitutes, Because>,
    restated: &Result<CmapRestated, Because>,
) -> Result<Substitutes, Because> {
    let substitutes = substitutes?;
    let carried = |id: &ObjectId| {
        restated
            .as_ref()
            .is_ok_and(|restated| restated.descriptors.contains_key(id))
    };
    if substitutes.owed_route.iter().all(carried) {
        Ok(substitutes)
    } else {
        Err(Because::NotBuiltYet(ROUTE_NOT_RESTATED))
    }
}

impl Substitutes {
    /// The descriptor object this conversion wrote for the `CIDFont` `descendant` alone, where it
    /// gave it one: what a font met again on another page is widened in.
    fn own_descriptor(&self, descendant: ObjectId) -> Option<ObjectId> {
        self.described
            .get(&descendant)?
            .get("FontDescriptor")?
            .as_reference()
    }

    /// Whether `font` was given the machine's face the window drew it from.
    fn gave_the_windows_face(&self, font: ObjectId) -> bool {
        self.done.iter().any(|done| {
            done.authority == FaceAuthority::Machine && done.font == Outcome::Reference(font)
        })
    }

    /// Whether every program this preparation writes is one written as read (ADR 3569): no face
    /// embedded, described or photographed, so nothing was substituted.
    pub(super) fn wrote_only_as_read(&self) -> bool {
        !self.written_as_read.is_empty()
            && self.at.is_empty()
            && self.added_fonts.is_empty()
            && self.described.is_empty()
            && self.direct.is_empty()
            && self.photographs.is_empty()
            && self.done.is_empty()
    }

    /// Every loss the embedding incurs, over every font it embedded a face into: what the one
    /// decision at `fonts/font-programs-embedded` carries (`doc/adr/2262`).
    pub(super) fn losses(&self) -> Losses {
        let losses = self
            .done
            .iter()
            .flat_map(|font| font.losses.iter())
            .fold(self.losses_of_assumed_names(), Losses::with);
        self.photograph_losses().iter().fold(losses, Losses::with)
    }

    /// What the names this reader gave the codes of a face cost ([`assumed_names`]).
    fn losses_of_assumed_names(&self) -> Losses {
        losses_of(self.unknown.iter().map(|(_, lost)| lost))
    }

    /// The losses the fonts themselves incur: those of every face embedded, and of each page only a
    /// font asked a photograph of. A page another site's fault asked a picture of is that site's,
    /// whatever font it shows (ADR 9869).
    pub(super) fn losses_of_the_fonts(&self) -> Losses {
        let faces = self
            .done
            .iter()
            .flat_map(|font| font.losses.iter())
            .fold(self.losses_of_assumed_names(), Losses::with);
        faces.and(self.losses_of_pages(|page| page.requirements.is_empty()))
    }

    /// Whether every font this preparation could give no face is shown only on pages another site's
    /// fault asked a picture of, and nothing else was written for a font.
    pub(super) fn only_on_photographed_pages(&self) -> bool {
        self.done.is_empty()
            && self.written_as_read.is_empty()
            && self.photographed.iter().any(|page| !page.fonts.is_empty())
            && self
                .photographed
                .iter()
                .all(|page| page.fonts.is_empty() || !page.requirements.is_empty())
    }

    /// The losses of the pages kept as pictures for a fault of one of `rows`.
    pub(super) fn losses_of_pictures(&self, rows: &[&str]) -> Losses {
        self.losses_of_pages(|page| {
            page.requirements
                .iter()
                .any(|requirement| rows.contains(&requirement.as_str()))
        })
    }

    /// The losses of the photographed pages `counted` holds of.
    fn losses_of_pages(&self, counted: impl Fn(&PhotographedPage) -> bool) -> Losses {
        self.photographed
            .iter()
            .filter(|page| counted(page))
            .flat_map(PhotographedPage::losses)
            .fold(Losses::default(), Losses::with)
    }

    /// Every loss the photographed pages incur: `text-as-image` for any, `page-as-image` where the
    /// wider gate admitted one, and `tagging-of-photographed-pages` where one lost a leaf of the
    /// document's structure tree (`doc/questions/A707`).
    pub(super) fn photograph_losses(&self) -> Losses {
        self.losses_of_pages(|_| true)
    }

    /// What the file's `xmpMM:History` states the embedding and the photographs did.
    pub(super) fn recorded(&self) -> String {
        let fonts = super::prepare::substituted_fonts_recorded(&self.done);
        let pages = photographed::recorded(&self.photographed);
        match (fonts.is_empty(), pages.is_empty()) {
            (_, true) => fonts,
            (true, false) => pages,
            (false, false) => format!("{fonts}; {pages}"),
        }
    }

    /// The keys the output's copy of object `id` is written without because of the photographs:
    /// a photographed page's content, resources and group, and the `/Resources` of a page tree
    /// node no page inherits from any longer (`doc/adr/3193`).
    pub(super) fn keys_away(&self, id: ObjectId) -> &'static [&'static str] {
        if self.photographs.contains_key(&id) {
            &photographed::PHOTOGRAPHED_AWAY
        } else if self.inherited_by_none.contains(&id) {
            &["Resources"]
        } else {
            &[]
        }
    }
}

/// The font programs to replace, by the stream object each is.
///
/// **One replacement per program object, whichever of the two requirements asked for it.** A
/// font whose dictionary disagrees with its program in both directions is one stream, restated
/// twice, and two maps keyed by the same object would have let the second rewrite be dropped
/// silently. The two sets say which requirement each replacement answers, so the report counts
/// them apart without the rewriter having to write the stream twice.
#[derive(Debug, Default)]
pub(super) struct Metrics {
    /// Notice streams allocated for rewritten programs.
    pub(super) written: BTreeMap<ObjectId, Object>,
    /// The replacement stream for each font program object.
    pub(super) at: BTreeMap<ObjectId, Object>,
    /// The programs whose `/Widths`, `/W` or `/DW` disagreement was answered.
    pub(super) horizontal: BTreeSet<ObjectId>,
    /// The programs whose `/DW2` or `/W2` disagreement was answered.
    pub(super) vertical: BTreeSet<ObjectId>,
    /// The dictionaries whose `/FontDescriptor` now names a copy of the descriptor they shared,
    /// each with that copy and the restated program it names, both among [`Self::written`].
    pub(super) descriptors: BTreeMap<ObjectId, (ObjectId, ObjectId)>,
    /// What was done, per font.
    pub(super) done: Vec<RestatedFont>,
    /// The font dictionaries whose `/Encoding` names a twin code for its character, each with
    /// the encoding written (`twin_codes`, `doc/adr/3153`).
    pub(super) encodings: BTreeMap<ObjectId, Object>,
    /// The program object written for each restatement made so far, so that two fonts asking the
    /// same one of the same program share it (`doc/adr/9774`).
    restated: BTreeMap<shared_programs::Restatement, ObjectId>,
}

/// Which of ISO 19005-4 section 6.2.10.5's two disagreements a conversion was asked to answer.
///
/// **Both are asked separately and neither implies the other**, which is `doc/adr/0947`'s first
/// rule: a part 2 target states no vertical requirement at all, so restating a `vmtx` there
/// would be changing a program nothing had asked to be changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Directions {
    /// Whether `fonts/widths-agree-with-the-program` failed.
    pub(super) widths: bool,
    /// Whether `fonts/vertical-metrics-agree-with-the-program` failed.
    pub(super) vertical: bool,
}

/// One `/FontFile` entry a font descriptor gains.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Embedding {
    /// Which of §9.9's three keys carries it (Table 124).
    pub(super) key: &'static str,
    /// The stream object holding the program.
    pub(super) at: ObjectId,
}

impl Embedding {
    /// Writes the one program entry, removing descriptions of the formerly absent program.
    pub(super) fn write_into(self, out: &mut Dictionary) {
        // §9.9's Table 124 admits at most one of the three keys:
        //
        // > At most, only one of the FontFile , FontFile2 , and FontFile3 entries shall be
        // > present.
        //
        // This descriptor *states* none — the preparation's population is a descriptor whose
        // every such key resolves to null — but it may well hold one of the keys with
        // nothing behind it, which §7.3.7 makes the same thing and Table 124's sentence
        // counts all the same. So the other two go before this one is written.
        for key in ["FontFile", "FontFile2", "FontFile3"] {
            if key != self.key {
                out.remove(key);
            }
        }
        // **`/CharSet` and `/CIDSet` describe a program, and the program they describe was
        // never in this file.** §9.8.1's Table 122 makes both optional and makes each a list
        // of what the *embedded* program contains; ISO 19005-2 section 6.2.11.4.2 then
        // requires the list to be complete. A producer who wrote one for a font they did not
        // embed wrote a description of a font nobody had, so carrying it forward beside a
        // face this converter chose would leave the file asserting something false about its
        // own bytes — and would fail the very clause that checks the assertion, which is how
        // the corpus found this. Removing a description of an absent program takes nothing
        // from the document that a reader could have used.
        out.remove("CharSet");
        out.remove("CIDSet");
        out.insert(Name::new(self.key.as_bytes()), Object::Reference(self.at));
    }
}

/// Where one font's program is, and what reads it.
struct Embedded {
    /// The stream object the key names.
    at: ObjectId,
    /// Which reader the bytes belong to.
    format: Filed,
    /// Whether §9.9's Table 124 makes `/Length1` part of the entry, which a rewrite must restate.
    length1: bool,
}

/// The format of a program the file embeds, as §9.9's Table 124 files it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Filed {
    /// An sfnt or a bare CFF, which [`pdf_font::restate::with_widths`] restates.
    Read(Format),
    /// A Type 1 program under `/FontFile`, in the three sections §9.9.1's Table 125 measures,
    /// which [`pdf_font::restate::type1_with_widths`] restates (`doc/adr/2685`).
    Type1,
}

// ----------------------------------------------------------------------------------------------
// Route 2 over a program the file already carries: ISO 19005-2 6.2.11.5, ISO 19005-4 6.2.10.5.
// ----------------------------------------------------------------------------------------------

/// Restates the advances of every embedded program that disagrees with its own dictionary.
///
/// The population is the validator's own: a font a content stream rendered, whose program this
/// tree reads, and whose dictionary states a width for a shown code that the program does not
/// state within [`CONSISTENT`]. Nothing else is touched — a program that already agrees crosses
/// the conversion byte for byte, which is `doc/adr/0947`'s first rule.
pub(super) fn restate_metrics(
    document: &Document,
    survey: &Survey,
    wants: Directions,
    target: pdf_archive::Target,
    spare: &mut Spare,
) -> Result<Metrics, Because> {
    let mut metrics = Metrics::default();
    let fonts = shown_fonts::each_font_once(survey);
    let mut drawing = sharers::Sharers::new(document, &fonts);
    for (position, used) in fonts.iter().map(Cow::as_ref).enumerate() {
        if !used.rendered {
            continue;
        }
        let Some((font, embedded)) = own_program(document, used) else {
            continue;
        };
        // **Only the glyphs that actually disagree**, which is `doc/adr/0947`'s first rule read
        // one level down: nothing is changed that no failed requirement asked for, and a glyph
        // whose two statements already agree asked for nothing. A glyph the program states no
        // advance for is left alone too — that answer is a fact about this reader rather than
        // about the file, and `pdf_archive` passes over the same case for the same reason.
        let (widths, twins) = if wants.widths {
            widths_to_restate(document, used, (&font, &embedded), target)?
        } else {
            (BTreeMap::new(), None)
        };
        let heights = if wants.vertical {
            heights_to_restate(&font, used)?
        } else {
            BTreeMap::new()
        };
        if widths.is_empty() && heights.is_empty() && twins.is_none() {
            continue;
        }
        let bytes = document
            .get(embedded.at)
            .as_stream()
            .and_then(|stream| document.decoded_stream_data(stream))
            .ok_or(Because::NotBuiltYet(PROGRAM_NOT_DECODED))?;
        let filed = std::sync::Arc::clone(&bytes);
        let bytes = as_read::to_restate(document, used, embedded.format, bytes)?;
        let widths = match embedded.format {
            Filed::Type1 => with_seac_partners(&bytes, widths, &font, used),
            Filed::Read(_) => widths,
        };
        // A font asking for what an earlier one was given draws from the program written for that
        // one: the same bytes restated alike are the same program (`doc/adr/9774`).
        let asked = twins.is_none().then(|| {
            shared_programs::Restatement::new(
                &embedded,
                std::sync::Arc::ptr_eq(&filed, &bytes),
                &widths,
                &heights,
            )
        });
        let held = asked
            .as_ref()
            .and_then(|asked| metrics.restated.get(asked))
            .copied();
        let at = if let Some(at) = held {
            if at != embedded.at {
                let holder = name_the_copy(document, used, &embedded, at, spare, &mut metrics)?;
                drawing.redirect(holder);
            }
            at
        } else {
            let mut stream = restated_stream(
                document,
                &embedded,
                &bytes,
                twins.as_ref(),
                (&widths, &heights),
            )?;
            notices::attach(document, &bytes, &mut stream, spare, &mut metrics.written)?;
            // **A program another font shares is restated in a copy where restating it in place
            // would change what the other font draws**: §9.6.3's widths of the other dictionary
            // agreed with the program as it was, and ISO 19005-2 section 6.2.11.5 would fail them
            // against the new advances. The copy is this font's own descriptor and program, the
            // file's own objects with the advances restated, so nothing a page shows is new
            // (`doc/adr/2640`).
            if metrics.at.contains_key(&embedded.at)
                || drawing.another_differs(embedded.at, position, &widths, &heights)
            {
                let program = spare
                    .take(document)
                    .ok_or(Because::NotBuiltYet(SHARED_PROGRAM_NOT_COPIED))?;
                let holder =
                    name_the_copy(document, used, &embedded, program, spare, &mut metrics)?;
                drawing.redirect(holder);
                metrics.written.insert(program, stream);
                program
            } else {
                metrics.at.insert(embedded.at, stream);
                embedded.at
            }
        };
        if let Some(asked) = asked {
            metrics.restated.insert(asked, at);
        }
        note_restated(document, used, (at, &widths, &heights), twins, &mut metrics);
    }
    if metrics.at.is_empty() && metrics.descriptors.is_empty() {
        return Err(Because::NotBuiltYet(NO_PROGRAM_TO_RESTATE));
    }
    Ok(metrics)
}

/// Records that `used` draws from the program restated at `at`, and in which directions.
fn note_restated(
    document: &Document,
    used: &SelectedFont,
    (at, widths, heights): (ObjectId, &BTreeMap<u16, f32>, &BTreeMap<u16, f32>),
    twins: Option<EmbeddedTwins>,
    metrics: &mut Metrics,
) {
    if !widths.is_empty() || twins.is_some() {
        metrics.horizontal.insert(at);
    }
    if !heights.is_empty() {
        metrics.vertical.insert(at);
    }
    let twin_codes = match twins {
        Some(twins) => {
            metrics.encodings.insert(twins.font, twins.encoding);
            twins.codes
        }
        None => Vec::new(),
    };
    metrics.done.push(RestatedFont {
        resource: used.name.clone(),
        requested: base_font(document, &used.dict),
        glyphs: widths.len(),
        heights: heights.len(),
        twin_codes,
    });
}

/// The vertical displacement to restate each glyph of an embedded program to: [`widths_to_restate`]'s
/// question going down the page, asked only of a font a `CMap` sets vertically.
///
/// §9.7.5.1's `/WMode` is what [`pdf_font::LoadedFont::is_vertical`] answers, and it is the
/// condition ISO 19005-4 section 6.2.10.5's third paragraph states.
fn heights_to_restate(
    font: &LoadedFont,
    used: &SelectedFont,
) -> Result<BTreeMap<u16, f32>, Because> {
    if !font.is_vertical() {
        return Ok(BTreeMap::new());
    }
    Ok(shown_heights(font, used)?
        .into_iter()
        .filter(|(_, (stated, program))| program.is_some_and(|own| disagrees(*stated, own)))
        .map(|(glyph, (stated, _))| (glyph, stated))
        .collect())
}

/// The stream of `embedded`'s program with `widths` and `heights` stated in it, over the copy
/// holding the twin codes' glyphs where there are any, read back and proved.
fn restated_stream(
    document: &Document,
    embedded: &Embedded,
    bytes: &[u8],
    twins: Option<&EmbeddedTwins>,
    (widths, heights): (&BTreeMap<u16, f32>, &BTreeMap<u16, f32>),
) -> Result<Object, Because> {
    let Object::Stream(stream) = document.get(embedded.at) else {
        return Err(Because::NotBuiltYet(PROGRAM_NOT_DECODED));
    };
    let (restated, lengths) = match embedded.format {
        Filed::Read(format) => {
            let mut restated = twins.map_or_else(|| bytes.to_vec(), |twins| twins.program.clone());
            if !widths.is_empty() {
                restated = pdf_font::restate::with_widths(&restated, format, widths)
                    .map_err(|_| not_restatable(format))?;
            }
            if !heights.is_empty() {
                restated = pdf_font::restate::with_vertical_advances(&restated, format, heights)
                    .map_err(|_| Because::NotBuiltYet(VERTICAL_NOT_RESTATABLE))?;
            }
            restated = renamed_modified(&restated, format)?;
            proves(&restated, format, widths, heights)?;
            (restated, None)
        }
        Filed::Type1 => {
            let restated = type1_restated(document, &stream.dict, bytes, widths, heights)?;
            (restated.program, Some(restated.lengths))
        }
    };
    program_stream(Some(&stream.dict), &restated, embedded.length1)
        .and_then(|written| cff_notdef_glyph::with_lengths(written, lengths))
        .ok_or(Because::NotBuiltYet(PROGRAM_NOT_ENCODED))
}

/// Writes a copy of `used`'s descriptor naming `program`, a restated copy of the program it named,
/// and points the dictionary that names the descriptor at it; the program's own object is left to
/// the fonts that still share it. Returns the dictionary.
fn name_the_copy(
    document: &Document,
    used: &SelectedFont,
    embedded: &Embedded,
    program: ObjectId,
    spare: &mut Spare,
    metrics: &mut Metrics,
) -> Result<ObjectId, Because> {
    let not_copied = Because::NotBuiltYet(SHARED_PROGRAM_NOT_COPIED);
    let holder = holder_of(document, used).ok_or(not_copied.clone())?;
    let descriptor = descriptor_of(document, used).ok_or(not_copied.clone())?;
    let mut copy = document
        .get(descriptor)
        .as_dict()
        .cloned()
        .ok_or(not_copied.clone())?;
    let key = ["FontFile", "FontFile2", "FontFile3"]
        .into_iter()
        .find(|key| copy.get(key).and_then(Object::as_reference) == Some(embedded.at))
        .ok_or(not_copied.clone())?;
    let copied = spare.take(document).ok_or(not_copied)?;
    copy.insert(Name::new(key.as_bytes()), Object::Reference(program));
    metrics.written.insert(copied, Object::Dictionary(copy));
    metrics.descriptors.insert(holder, (copied, program));
    Ok(holder)
}

/// The indirect dictionary that names a rendered font's descriptor: the font's own for a simple
/// font, its one descendant's for a `Type0` (§9.7.6.2), where either is an indirect object.
fn holder_of(document: &Document, used: &SelectedFont) -> Option<ObjectId> {
    if name_of(document, &used.dict, "Subtype").as_deref() != Some("Type0") {
        return used.id;
    }
    let array = document.get_key(&used.dict, "DescendantFonts");
    document
        .resolve(&array)
        .as_array()?
        .first()
        .and_then(Object::as_reference)
}

/// Reads the rewritten program back, and refuses it unless every glyph named actually moved.
///
/// **ADR 0988's rule, and it is a rule because a rewrite that silently missed a site would
/// convert a document into one that still fails the requirement it was converted for.** The
/// program is asked, through the same two readers a caller holding nothing but bytes has, what
/// it now states for each glyph the restatement named; a number that is not the one asked for
/// stops the conversion rather than reaching a file.
fn proves(
    program: &[u8],
    format: Format,
    widths: &BTreeMap<u16, f32>,
    heights: &BTreeMap<u16, f32>,
) -> Result<(), Because> {
    for (glyph, width) in widths {
        let stated = pdf_font::restate::advance(program, format, *glyph)
            .ok_or(Because::NotBuiltYet(RESTATEMENT_NOT_PROVED))?;
        if disagrees(stated, *width) {
            return Err(Because::NotBuiltYet(RESTATEMENT_NOT_PROVED));
        }
    }
    for (glyph, displacement) in heights {
        let stated = pdf_font::restate::vertical_advance(program, format, *glyph)
            .ok_or(Because::NotBuiltYet(RESTATEMENT_NOT_PROVED))?;
        if disagrees(stated, *displacement) {
            return Err(Because::NotBuiltYet(RESTATEMENT_NOT_PROVED));
        }
    }
    Ok(())
}

/// A Type 1 program with its advances restated and proved, and the three lengths its stream is
/// to state (`doc/adr/2685`).
///
/// Adobe Type 1 Font Format section 6.4 puts a glyph's advance in the `hsbw` or `sbw` that opens
/// its charstring, which [`pdf_font::restate::type1_with_widths`] rewrites. A Type 1 program is a
/// simple font's, which §9.7.4.3's vertical metrics never reach, so `heights` is always empty; a
/// non-empty one is refused rather than dropped. The stream's `/Length1` and `/Length2` are what
/// divide the decoded program into its sections, so a stream that states neither is refused as
/// one whose sections cannot be found.
///
/// A dictionary stating a `/FontDescriptor` and not all of `/FirstChar`, `/LastChar` and
/// `/Widths` is restated too: `fonts/simple-font-states-its-widths` writes those three entries
/// as the advances this reader lays the glyphs by, which are the ones `widths` holds the program
/// to, so the dictionary and the program agree once both are written (`doc/adr/2686`).
fn type1_restated(
    document: &Document,
    stream: &Dictionary,
    bytes: &[u8],
    widths: &BTreeMap<u16, f32>,
    heights: &BTreeMap<u16, f32>,
) -> Result<pdf_font::type1::AdvancesRestated, Because> {
    if !heights.is_empty() {
        return Err(Because::NotBuiltYet(VERTICAL_NOT_RESTATABLE));
    }
    let stated = |key: &str| usize::try_from(document.get_key(stream, key).as_integral()?).ok();
    let lengths = stated("Length1")
        .zip(stated("Length2"))
        .ok_or(Because::NotBuiltYet(PROGRAM_NOT_RESTATABLE))?;
    let restated = pdf_font::restate::type1_with_widths(bytes, lengths, widths)
        .map_err(|_| Because::NotBuiltYet(PROGRAM_NOT_RESTATABLE))?;
    for (glyph, width) in widths {
        let stated = pdf_font::restate::type1_advance(&restated.program, *glyph)
            .ok_or(Because::NotBuiltYet(RESTATEMENT_NOT_PROVED))?;
        if disagrees(stated, *width) {
            return Err(Because::NotBuiltYet(RESTATEMENT_NOT_PROVED));
        }
    }
    Ok(restated)
}

/// `widths` with the other half of each `seac` pair one of whose glyphs it restates, at the same
/// width, where this font shows no code of that other glyph (ADR 7974).
///
/// Adobe Type 1 Font Format section 6.4 (pages 50 and 51) has the `hsbw` or `sbw` beginning an
/// accented glyph be the same as its base glyph's. A width restated for one of them alone would
/// write a program departing there, which the producer's did not. The other glyph's advance moves
/// no mark of this font: §9.2.4 places each shown glyph by the dictionary's width, the outline
/// starts from the sidebearing, which is kept, and this font shows no code of it. Where the font
/// shows both at different widths, or the program's charstrings do not read, the pair is left as
/// it is, and `fonts/type1-programs-follow-their-format` names the departure.
fn with_seac_partners(
    program: &[u8],
    mut widths: BTreeMap<u16, f32>,
    font: &LoadedFont,
    used: &SelectedFont,
) -> BTreeMap<u16, f32> {
    let Ok(bases) = pdf_font::type1::seac_bases(program) else {
        return widths;
    };
    if bases.is_empty() || widths.is_empty() {
        return widths;
    }
    // A font whose shown glyphs are not read one width apiece (twin codes, ADR 2723) is given no
    // partner: which glyphs it shows is not known here.
    let Ok(shown) = shown_widths(font, used, &[]) else {
        return widths;
    };
    for (accented, base) in bases {
        let partner = match (widths.get(&accented), widths.get(&base)) {
            (Some(width), None) => Some((base, *width)),
            (None, Some(width)) => Some((accented, *width)),
            _ => None,
        };
        if let Some((glyph, width)) = partner
            && !shown.contains_key(&glyph)
        {
            widths.insert(glyph, width);
        }
    }
    widths
}

/// The vertical displacement the dictionary states and the one the program states, per glyph.
///
/// [`shown_widths`]'s counterpart for ISO 19005-4 section 6.2.10.5's third paragraph, keyed by
/// glyph for the same reason and refusing two disagreeing statements for one glyph for the same
/// reason: `vmtx` holds one advance height per glyph, so a dictionary asking for two of them is
/// a document no rewrite of the program can satisfy.
///
/// Only §9.7.4.3's displacement `w1` is compared, and deliberately not its position vector `v`:
/// `vmtx` states the first outright and derives nothing about the second, which is the same
/// reading `pdf_archive`'s own rule makes and the reason the two agree about which files fail.
fn shown_heights(
    font: &LoadedFont,
    used: &SelectedFont,
) -> Result<BTreeMap<u16, (f32, Option<f32>)>, Because> {
    every_code_asked(used)?;
    let mut heights: BTreeMap<u16, (f32, Option<f32>)> = BTreeMap::new();
    for code in distinct_codes(font, used) {
        let Some(glyph) = font.glyph_index(code) else {
            continue;
        };
        let (displacement, _) = font.vertical_metrics(code);
        let Some(stated) = displacement.get(1).copied() else {
            continue;
        };
        match heights.entry(glyph) {
            Entry::Vacant(slot) => {
                slot.insert((stated, font.program_vertical_advance(code)));
            }
            Entry::Occupied(held) if disagrees(held.get().0, stated) => {
                return Err(Because::TheFence(TWO_HEIGHTS_FOR_ONE_GLYPH));
            }
            Entry::Occupied(_) => {}
        }
    }
    Ok(heights)
}

/// The width the dictionary states and the one the program states, per glyph of a shown code.
///
/// Keyed by glyph rather than by code because that is what the program states an advance for,
/// and because two codes reaching one glyph is the case a restatement cannot serve: a program
/// holds one advance per glyph, so a dictionary asking for two of them is a document no rewrite
/// of the program can satisfy and one this refuses rather than half-corrects.
///
/// The codes in `set_aside` are passed over: each is given a glyph of its own by the caller.
fn shown_widths(
    font: &LoadedFont,
    used: &SelectedFont,
    set_aside: &[u8],
) -> Result<BTreeMap<u16, (f32, Option<f32>)>, Because> {
    // A width past the survey's prefix is never compared, so a restatement cut from the prefix
    // could leave a shown glyph disagreeing (`doc/adr/5645`).
    every_code_asked(used)?;
    let mut widths: BTreeMap<u16, (f32, Option<f32>)> = BTreeMap::new();
    for code in distinct_codes(font, used) {
        if single_byte(code).is_some_and(|byte| set_aside.contains(&byte)) {
            continue;
        }
        let Some(glyph) = font.glyph_index(code) else {
            continue;
        };
        let stated = font.advance(code);
        match widths.entry(glyph) {
            Entry::Vacant(slot) => {
                slot.insert((stated, program_statement(font, code, stated)));
            }
            Entry::Occupied(held) if disagrees(held.get().0, stated) => {
                return Err(Because::TheFence(TWO_WIDTHS_FOR_ONE_GLYPH));
            }
            Entry::Occupied(_) => {}
        }
    }
    Ok(widths)
}

/// The width to restate each glyph of an embedded program to, and the twin codes given copies.
///
/// **A code Annex D encodes twice, at a width of its own**, is named for the character ISO
/// 32000-1 says it means and reaches a copy of its twin's glyph in the program (`twin_codes`,
/// `doc/adr/2723`, `doc/adr/3153`); every other two codes reaching one glyph at two widths keep
/// the fence.
fn widths_to_restate(
    document: &Document,
    used: &SelectedFont,
    (font, embedded): (&LoadedFont, &Embedded),
    target: pdf_archive::Target,
) -> Result<(BTreeMap<u16, f32>, Option<EmbeddedTwins>), Because> {
    match shown_widths(font, used, &[]) {
        Ok(found) => Ok((disagreeing(found), None)),
        Err(refusal @ Because::TheFence(TWO_WIDTHS_FOR_ONE_GLYPH)) => {
            let twins = embedded_twins(document, used, font, embedded, target).ok_or(refusal)?;
            Ok((twins.widths.clone(), Some(twins)))
        }
        Err(refusal) => Err(refusal),
    }
}

/// The width to restate each glyph to, of the glyphs whose two statements disagree.
fn disagreeing(widths: BTreeMap<u16, (f32, Option<f32>)>) -> BTreeMap<u16, f32> {
    widths
        .into_iter()
        .filter(|(_, (width, program))| program.is_some_and(|own| disagrees(*width, own)))
        .map(|(glyph, (width, _))| (glyph, width))
        .collect()
}

/// An embedded `glyf` program whose twin codes reach a copy of their twin's glyph, with the
/// encoding that names them and the widths the program is then restated to.
struct EmbeddedTwins {
    /// The program with each copy appended and its Unicode `cmap` subtables sending the
    /// character to it.
    program: Vec<u8>,
    /// The widths to restate: every disagreeing glyph of the other shown codes, and each copy
    /// whose stated width is not the zero advance it was written with.
    widths: BTreeMap<u16, f32>,
    /// The font dictionary whose `/Encoding` is restated.
    font: ObjectId,
    /// That `/Encoding`.
    encoding: Object,
    /// The codes renamed.
    codes: Vec<u8>,
}

/// The twin route over a program the file embeds: the construction `twin_codes` gives a
/// substituted face (`doc/adr/2723`), taken where the file's own subset `TrueType` program shows
/// both codes of a pair (`doc/adr/3153`).
///
/// ISO 32000-2 §9.6.5.4 sends a non-symbolic `TrueType` font's code through its encoding's glyph
/// name, the Adobe Glyph List and the (3, 1) subtable, so code 173 under `WinAnsiEncoding`
/// (`hyphen`) reaches the hyphen's glyph; named `softhyphen`, it reaches the glyph the subtable
/// gives U+00AD, which [`twin_codes::split`] makes a byte-for-byte copy of the hyphen's. What a
/// reader draws is unchanged — the same outline at the width the dictionary states — and ISO
/// 19005-2 section 6.2.11.5 then asks each glyph's advance to equal one number. `None` where the
/// program is not a `glyf` sfnt, the font dictionary is not an object of its own whose
/// `/Encoding` can be restated, or [`twin_codes::renamed`] declines the codes.
fn embedded_twins(
    document: &Document,
    used: &SelectedFont,
    font: &LoadedFont,
    embedded: &Embedded,
    target: pdf_archive::Target,
) -> Option<EmbeddedTwins> {
    if embedded.format != Filed::Read(Format::Sfnt) {
        return None;
    }
    let at = used.id?;
    let bytes = document
        .get(embedded.at)
        .as_stream()
        .and_then(|stream| document.decoded_stream_data(stream))?;
    if pdf_font::embed::has_cff_outlines(&bytes) {
        return None;
    }
    let renamed = twin_codes::renamed(
        document,
        &used.dict,
        &shown_bytes(font, used),
        |code| font.advance(Code::single_byte(code)),
        target,
    )?;
    // Each copy is written at advance 0, and restated with the program's other glyphs where the
    // dictionary states another width for its code.
    let asked: Vec<(u8, u16, u16)> = renamed
        .codes
        .iter()
        .map(|code| Some((*code, font.glyph_index(Code::single_byte(*code))?, 0)))
        .collect::<Option<_>>()?;
    let twin_codes::Split { program, reached } = twin_codes::split(&bytes, &asked)?;
    let mut widths = disagreeing(shown_widths(font, used, &renamed.codes).ok()?);
    for (code, copy) in reached {
        let stated = font.advance(Code::single_byte(code));
        if disagrees(stated, 0.0) {
            widths.insert(copy, stated);
        }
    }
    Some(EmbeddedTwins {
        program,
        widths,
        font: at,
        encoding: renamed.encoding,
        codes: renamed.codes,
    })
}

/// The program's statement of a code's advance that the dictionary's `stated` is judged by.
///
/// `hmtx`'s, unless it agrees and an `OpenType` program's `CFF ` table states a width that does
/// not: `pdf_archive`'s width rule asks both of the program's statements, so a glyph either
/// disagrees with is one to restate, and [`pdf_font::restate::with_widths`] restates both.
fn program_statement(font: &LoadedFont, code: Code, stated: f32) -> Option<f32> {
    let program = font.program_advance(code)?;
    if disagrees(stated, program) {
        return Some(program);
    }
    Some(
        font.program_charstring_advance(code)
            .filter(|charstring| disagrees(stated, *charstring))
            .unwrap_or(program),
    )
}

/// Whether two statements of one advance are further apart than ISO 19005 allows.
///
/// ISO 19005-2 section 6.2.11.5 admits a difference of exactly one unit at the usual
/// `0.001` matrix, and `f32` stores 0.544 and 0.543 0.00100005 apart; the margin is the
/// operands' own rounding, four `f32` epsilons of each magnitude, as the validator allows it.
fn disagrees(stated: f32, program: f32) -> bool {
    let margin =
        4.0 * f64::from(f32::EPSILON) * (f64::from(stated.abs()) + f64::from(program.abs()));
    (f64::from(stated) - f64::from(program)).abs() > f64::from(CONSISTENT) + margin
}

// ----------------------------------------------------------------------------------------------
// Section 4.9's default: a face embedded where the file embedded none.
// ----------------------------------------------------------------------------------------------

/// Embeds a shipped face into every rendered font whose descriptor carries no program.
///
/// # What is refused, and each refusal is by name
///
/// - **A composite font nobody named a program for.** §9.7.4.2 makes a CID an index into the
///   glyphs of the font that defined it, so a substitute cannot be addressed by one at all;
///   section 2.1 is the reading. A program the operator *did* name goes into the descendant
///   `CIDFont`'s descriptor, which is [`composite`]'s and carries its own refusals.
/// - **A font with no descriptor** is the standard 14 stated by name alone, and [`described`]
///   writes the descriptor, the widths and the program the viewer draws it with, or refuses by
///   name where the result would not be the page this reader shows (`doc/adr/2146`); a font
///   dictionary written directly inside its resource dictionary is written out as an object of
///   its own to hold them ([`gains`], `doc/adr/2162`). A descriptor written directly inside the
///   font dictionary is copied into the new descriptor object as one beside it is
///   (`doc/adr/3209`).
/// - **A dictionary whose subtype the face's format may not go in**, which §9.9's Table 124
///   decides rather than this converter.
/// - **A code the face has no glyph for**, which is `doc/questions/A47`'s "refuse rather than
///   guess" and is what keeps both parts' `.notdef` clause satisfied without anything being
///   invented.
///
/// # Photographing around a font (A694 item 1)
///
/// A font that any of the routes below refuses — except one whose refusal is about the font's own
/// widths — is held for the photographed page instead, whichever gate the profile opened, and the
/// pass is made again without it: a route that failed part-way has written objects for the font
/// that nothing should now point at, and a pass that never began the font writes none. Past
/// [`MAX_FONTS_PHOTOGRAPHED_AROUND`] fonts every font after the refused one that needs a face is held
/// with it, so a document of hostile fonts costs that many passes and one more, and is refused for
/// none of them (ADR 10389).
///
/// # A machine's face whose `cmap` cannot be written
///
/// A font that needs a `cmap` written for the face it was given refuses the document where that
/// `cmap` cannot be written. The machine's has another to stand in its place where the profile
/// accepts that, so the pass is made again without it, and the report says which face the window
/// drew and why it is not in the file (ADR 10221). Each font is taken back once, so the passes end.
pub(super) fn embed_faces(
    document: &Document,
    survey: &Survey,
    spare: &mut Spare,
    routes: &Routes<'_>,
) -> Result<Substitutes, Because> {
    let gate = routes.gate;
    let fonts = shown_fonts::each_font_once(survey);
    let mut around: BTreeMap<Asked, Because> = BTreeMap::new();
    let mut without: BTreeMap<ObjectId, Because> = BTreeMap::new();
    // The refusal of the first font held for the photographed page.
    let mut before: Option<Because> = None;
    loop {
        let mut failing = None;
        let pass = embed_pass(
            document,
            (survey, &fonts),
            spare,
            routes,
            (&around, &without),
            &mut failing,
        );
        let refusal = match pass {
            Ok(substitutes) => {
                let mut taken_back = if routes.shipped_over_the_machines {
                    truetype_cmap::machine_faces_without_one(
                        document,
                        routes.input,
                        survey,
                        spare,
                        &substitutes,
                    )
                } else {
                    BTreeMap::new()
                };
                taken_back.retain(|id, _| !without.contains_key(id));
                if taken_back.is_empty() {
                    return Ok(substitutes);
                }
                without.append(&mut taken_back);
                continue;
            }
            Err(refusal) => refusal,
        };
        let held = gate.offered && photographable(&refusal);
        let Some(font) = failing.filter(|font| held && !around.contains_key(font)) else {
            // Through the narrow gate a page is a picture only where no reader can read it, and
            // where it is not, the font's own refusal says what an operator can do about it.
            return Err(match before.take() {
                Some(first) if !gate.anywhere => first,
                _ => refusal,
            });
        };
        before.get_or_insert_with(|| refusal.clone());
        if around.len() >= MAX_FONTS_PHOTOGRAPHED_AROUND {
            for asked in the_rest_after(&font, &fonts) {
                around
                    .entry(asked)
                    .or_insert(Because::NotBuiltYet(PAST_THE_FONTS_HELD));
            }
        }
        around.insert(font, refusal);
    }
}

/// The fonts [`embed_pass`] comes to after `font`.
fn the_rest_after<'a>(
    font: &Asked,
    fonts: &'a [Cow<'_, SelectedFont>],
) -> impl Iterator<Item = Asked> + 'a {
    let after = fonts
        .iter()
        .position(|used| Asked::Defined(selected(used)) == *font)
        .map_or(0, |at| at.saturating_add(1));
    fonts
        .iter()
        .skip(after)
        .map(|used| Asked::Defined(selected(used)))
}

/// What a font is held for that [`embed_faces`] comes to past its bound.
const PAST_THE_FONTS_HELD: &str = "this document shows more fonts that no face goes in for than \
    this program tries one after another, so the fonts after those that need a face are not tried; \
    a page that shows one is kept as a picture where every loss of that is authorised";

/// What the routes of [`embed_pass`] are given besides the document.
#[derive(Clone, Copy)]
pub(super) struct Routes<'a> {
    /// What the checker found in the source: the fonts whose `cmap` this conversion writes are the
    /// ones it names ([`truetype_cmap::machine_faces_without_one`]).
    pub(super) input: &'a pdf_archive::Report,
    /// The programs the operator named.
    pub(super) supplied: &'a BTreeMap<String, std::sync::Arc<[u8]>>,
    /// The CJK pack, where one was found.
    pub(super) pack: Option<&'a CjkPack>,
    /// The Latin-Greek-Cyrillic pack, where one was found (`doc/adr/2934`).
    pub(super) lgc: Option<&'a LgcPack>,
    /// The target the conversion is for.
    pub(super) target: pdf_archive::Target,
    /// What becomes of a code this reader counted on to a character for ([`super::ArchivePlan::counting`]).
    pub(super) counting: Counting,
    /// What decides whether pages are photographed.
    pub(super) gate: Gate<'a>,
    /// The standard-fourteen definitions the conversion itself added, by name.
    pub(super) defined: &'a BTreeMap<Vec<u8>, ObjectId>,
    /// Whether the viewer's fitting of a shipped face is written into the program embedded
    /// (`doc/adr/2769`): so where the profile withholds the loss `substitute-stretch`, and not
    /// where it authorises it, which keeps the unmodified face `doc/questions/A566` chose.
    pub(super) write_fitting: bool,
    /// Whether the shipped face may stand where the machine's face the viewer drew a font from does
    /// not go in: where the profile authorises the loss `machine-face`. The machine's face is tried
    /// first under every profile (ADR 10018).
    pub(super) shipped_over_the_machines: bool,
}

/// How many fonts one conversion photographs around ([`embed_faces`]): far more than a document of
/// real fonts shows, at a quarter of a second for as many (ADR 9977).
const MAX_FONTS_PHOTOGRAPHED_AROUND: usize = 256;

/// Whether a refusal of one font is one a photograph of the pages showing it answers.
///
/// Not a font whose widths the file states twice (`TWO_WIDTHS_FOR_ONE_GLYPH`): that is the font
/// refiling of the list's R10, a different remedy that photographing would hide rather than
/// answer, and `A694` item 1 names R08 and R03 alone.
fn photographable(refusal: &Because) -> bool {
    !matches!(refusal, Because::TheFence(TWO_WIDTHS_FOR_ONE_GLYPH))
}

/// One pass over the rendered fonts, leaving in `failing` the font a refusal came from, and `None` for
/// a refusal that is no font's.
///
/// `fonts` is the survey's, equal direct dictionaries one entry ([`shown_fonts::each_font_once`]),
/// so each is asked about every code any page shows in it.
#[expect(
    clippy::too_many_lines,
    reason = "one ordered preparation: select, prove, allocate, attach and report each font"
)]
fn embed_pass(
    document: &Document,
    (survey, fonts): (&Survey, &[Cow<'_, SelectedFont>]),
    spare: &mut Spare,
    routes: &Routes<'_>,
    (around, without): (&BTreeMap<Asked, Because>, &BTreeMap<ObjectId, Because>),
    failing: &mut Option<Asked>,
) -> Result<Substitutes, Because> {
    let Routes {
        supplied,
        pack,
        lgc,
        gate,
        defined,
        shipped_over_the_machines,
        ..
    } = *routes;
    let mut substitutes = Substitutes {
        target: Some((routes.target, routes.counting)),
        ..Substitutes::default()
    };
    let mut drawn_whole = false;
    // **The standard fourteen this conversion itself defined**, each an object of its own that
    // every definition of its name references: the face is embedded once for the name, from the
    // text drawn under it in every stream (`doc/adr/2522`).
    for drawn in survey.undefined_standard_fonts() {
        let Some(id) = defined.get(drawn.name.as_bytes()) else {
            continue;
        };
        let used = SelectedFont {
            id: Some(*id),
            ..drawn.clone()
        };
        let asked = Asked::Undefined(drawn.name.as_bytes().to_vec());
        if let Some(refusal) = around.get(&asked) {
            photographed::defer(
                document,
                (&used, asked),
                refusal.clone(),
                gate.anywhere,
                &mut substitutes,
            );
            continue;
        }
        *failing = Some(asked);
        substitutes.added_fonts.insert(*id);
        // The same search as for a font the file defines without a descriptor: the operator's face,
        // the one the window drew, the pack's where the shipped one lacks a code, and the shipped
        // one (ADR 10389).
        let subtype = name_of(document, &used.dict, "Subtype").unwrap_or_default();
        embed_simple(
            document,
            &used,
            (None, &subtype),
            spare,
            routes,
            true,
            &mut substitutes,
        )?;
    }
    for used in fonts.iter().map(Cow::as_ref) {
        // A Type 0 font naming no `CIDFont` is given one that draws nothing, in any mode, since
        // the row it answers binds every font a page uses (ADR 3109).
        if no_descendant::lacks_one(document, used) {
            if let Some(refusal) = around.get(&Asked::Defined(selected(used))) {
                photographed::defer(
                    document,
                    of_the_file(used),
                    refusal.clone(),
                    gate.anywhere,
                    &mut substitutes,
                );
                continue;
            }
            *failing = Some(Asked::Defined(selected(used)));
            no_descendant::written(document, used, spare, &mut substitutes)?;
            continue;
        }
        if !used.rendered {
            continue;
        }
        let cut = if needs_a_program(document, &used.dict) {
            None
        } else {
            match cut_program(document, used) {
                Shortfall::Cut(cut) => {
                    if let Some(program) = program_at(document, used, cut.key) {
                        substitutes.dropped.insert(program);
                    }
                    Some(cut)
                }
                Shortfall::DrawnWhole => {
                    drawn_whole = true;
                    continue;
                }
                Shortfall::WrittenWhole(at, stream) => {
                    substitutes.written_whole.insert(at);
                    substitutes.written.insert(at, stream);
                    continue;
                }
                Shortfall::WrittenAsRead(at, stream) => {
                    substitutes.written_as_read.insert(at);
                    substitutes.written.insert(at, stream);
                    continue;
                }
                Shortfall::NotAsRead => {
                    if let Some(refusal) = around.get(&Asked::Defined(selected(used))) {
                        photographed::defer(
                            document,
                            of_the_file(used),
                            refusal.clone(),
                            gate.anywhere,
                            &mut substitutes,
                        );
                        continue;
                    }
                    *failing = Some(Asked::Defined(selected(used)));
                    return Err(Because::NotBuiltYet(as_read::NOT_WRITTEN_AS_READ));
                }
                Shortfall::None => continue,
            }
        };
        if !around.is_empty()
            && let Some(refusal) = around.get(&Asked::Defined(selected(used)))
        {
            photographed::defer(
                document,
                of_the_file(used),
                refusal.clone(),
                gate.anywhere,
                &mut substitutes,
            );
            continue;
        }
        *failing = Some(Asked::Defined(selected(used)));
        let subtype = name_of(document, &used.dict, "Subtype").unwrap_or_default();
        if subtype == "Type3" {
            continue;
        }
        if subtype == "Type0" {
            let before = substitutes.done.len();
            // A composite font the window drew as nothing is written drawing nothing, ahead of
            // every route that would embed a face drawing its text (`doc/adr/2830`); one the
            // window drew from a substitute takes the route a font naming no program takes
            // (`doc/adr/2870`).
            if let Some(cut) = cut.as_ref().filter(|cut| cut.drawn_as_nothing) {
                // A program refused over its map is lost for that, not for its bytes (ADR 7382).
                let loss = if cut.refused_map.is_some() {
                    Loss::RefusedMapAsDrawn
                } else {
                    Loss::UnreadableProgram
                };
                machine_cid::drawn_as_nothing(document, used, loss, spare, &mut substitutes)?;
                if cut.refused_map.is_some()
                    && let Some(at) = rekeyed::descendant_object(document, &used.dict)
                {
                    substitutes.refused_maps.insert(at);
                }
                for entry in substitutes.done.iter_mut().skip(before) {
                    entry.cut_program = Some(cut.clone());
                }
                continue;
            }
            composite::embed(
                document,
                used,
                spare,
                supplied,
                (pack, lgc),
                &mut substitutes,
            )?;
            for entry in substitutes.done.iter_mut().skip(before) {
                entry.cut_program.clone_from(&cut);
            }
            continue;
        }
        machine_bar::machine_face_first(
            document,
            used,
            (
                shipped_over_the_machines,
                used.id.and_then(|id| without.get(&id)),
            ),
            &mut substitutes,
            |machine_first, substitutes| {
                embed_simple(
                    document,
                    used,
                    (cut.clone(), &subtype),
                    spare,
                    routes,
                    machine_first,
                    substitutes,
                )
            },
        )?;
    }
    *failing = None;
    // Once every font is in, the descriptors the routes renamed are known, and so are the fonts
    // that name one without being part of the decision (`doc/adr/2476`).
    bystanders::keep_their_own_descriptors(document, spare, &mut substitutes)?;
    // Last: a page is photographed whole, so whether it may be is a question about everything it
    // shows rather than about one font (`doc/adr/2394`).
    photographed::photograph(document, gate, spare, &mut substitutes)?;
    substitutes.photographed_away = taken_away(
        document,
        &substitutes,
        survey.fonts().filter_map(|used| used.id),
    );
    substitutes.fenced = gate.fenced.pages.values().flatten().copied().collect();
    substitutes
        .of_the_marks
        .clone_from(&gate.fenced.of_the_marks);
    if substitutes.at.is_empty()
        && substitutes.added_fonts.is_empty()
        && substitutes.described.is_empty()
        && substitutes.direct.is_empty()
        && substitutes.photographs.is_empty()
        && substitutes.written_whole.is_empty()
        && substitutes.written_as_read.is_empty()
    {
        return Err(Because::NotBuiltYet(if drawn_whole {
            CUT_PROGRAM_DRAWN_WHOLE
        } else {
            NO_FONT_TO_EMBED
        }));
    }
    Ok(substitutes)
}

/// One simple font given a program: the operator's face, the machine's face the window drew it from
/// where `machine_first` asks for that one, the pack's, or the one this program ships.
///
/// `cut` is the program the file held and this conversion drops, where there was one.
#[expect(
    clippy::too_many_lines,
    reason = "one ordered preparation: select, prove, allocate, attach and report one font"
)]
fn embed_simple(
    document: &Document,
    used: &SelectedFont,
    (cut, subtype): (Option<CutProgram>, &str),
    spare: &mut Spare,
    routes: &Routes<'_>,
    machine_first: bool,
    substitutes: &mut Substitutes,
) -> Result<(), Because> {
    let Routes {
        supplied,
        lgc,
        target,
        write_fitting,
        ..
    } = *routes;
    let requested = base_font(document, &used.dict);
    if document.get_key(&used.dict, "FontDescriptor").is_null() {
        // The operator's face first, as beside a descriptor of the file's: it goes in with a
        // descriptor measured off that face (`doc/adr/10101`).
        if let Some((named, program)) = named_program(supplied, &requested) {
            return described::described_from_operator(
                document,
                used,
                spare,
                substitutes,
                (named, program),
            );
        }
        return described::describe(
            document,
            used,
            spare,
            substitutes,
            (target, write_fitting),
            (machine_first, lgc),
        );
    }
    // The descriptor as the file states it, an object of its own or written directly inside
    // the font dictionary. ISO 32000-2 §9.6.2.1's Table 109 makes the entry an indirect
    // reference, and the descriptor this route writes is always a new object of its own
    // ([`embed_at_descriptor`]), so one written inside the font is copied into that object
    // as one written beside it is, and the written font names it by reference
    // (`doc/adr/3209`).
    let descriptor = document
        .get_key(&used.dict, "FontDescriptor")
        .as_dict()
        .cloned()
        .ok_or(Because::NotBuiltYet(DESCRIPTOR_NOT_A_DICTIONARY))?;
    // Every reading of the font from here on is of the font a cut program leaves: the
    // descriptor's names and the dictionary's widths, and no program (`doc/adr/2636`). The
    // writes go to the font and the descriptor the file holds.
    let dropped = cut.as_ref().map(|_| program_dropped(document, used));
    let reading = dropped.as_ref().unwrap_or(used);
    // **The operator's face first, and only where the operator named one.** ISO 19005-2
    // section 6.2.11.4.1 admits a program that may lawfully be embedded for unlimited
    // universal rendering, which ISO 32000-2 §9.9.1 makes a fact about a licence — so it is
    // the operator's to state and never this program's to find. `--font` is the statement,
    // and it is never a default: a font nobody named takes the shipped route exactly as
    // before (`doc/adr/1209`, `doc/questions/A47`). Then the machine's face the viewer drew the
    // font from, where that face's own licence permits (`doc/adr/2773`, `doc/adr/10018`).
    let operators = named_program(supplied, &requested).map(|(_, program)| program);
    let (font, by_the_window) = loaded_for_a_face(document, reading, operators, lgc)?;
    // A font the window drew as nothing is written drawing nothing, so no face of the machine's
    // is carried for it (`doc/adr/2830`); one it drew from a substitute is the font a file
    // naming no program states, and may carry the face it was drawn from (`doc/adr/2870`).
    let emptied = cut.as_ref().is_some_and(|cut| cut.drawn_as_nothing);
    let machine = (machine_first && !emptied && by_the_window).then_some(&font);
    let face = face_for(
        document,
        supplied,
        &requested,
        reading,
        (machine, &font, lgc),
    )?;
    let (row, restated) = row_for(document, reading, subtype, &face)?;
    // **A code the file's encoding sends to `.notdef`, under a `glyf` face**: the font is made
    // symbolic and the code reaches a glyph drawing nothing (`made_symbolic`, `doc/adr/3125`),
    // at the targets the empty glyph is offered at, for the shipped face or the machine's the
    // window drew, where the dictionary keeps its kind.
    // Under a Compact Font Format face the dictionary restated as `Type1` names the empty
    // glyph in its restated encoding, as the route writing a descriptor does (`doc/adr/2458`).
    let empty_allowed = empty::offered(target)
        && !emptied
        && matches!(face, Face::Shipped(_) | Face::Machine(..))
        && match face.format() {
            // An `OpenType` face with `CFF ` outlines goes under the `Type1` dictionary it is
            // restated as, and names its empty glyphs as a bare one does (`doc/adr/3493`).
            Format::Sfnt if pdf_font::embed::has_cff_outlines(face.program()) => restated
                .as_ref()
                .is_some_and(|restatement| restatement.described == Described::RestatedAsType1),
            Format::Sfnt => restated
                .as_ref()
                .is_none_or(|restatement| restatement.described == Described::RestatedAsTrueType),
            Format::BareCff => restated
                .as_ref()
                .is_none_or(|restatement| restatement.described == Described::RestatedAsType1),
            _ => false,
        };
    // **A code Annex D encodes twice, at a width of its own**: named for the character ISO
    // 32000-1 says it means, it reaches the face's glyph for that character, and the face
    // is read again under the restated encoding (`twin_codes`, `doc/adr/2723`). Not beside a
    // restatement of the dictionary's kind, which writes an encoding of its own.
    // Under a shipped Compact Font Format face, which is name-keyed and holds no glyph for
    // the character, the code is held to its twin's glyph under the encoding as stated and
    // the program gains a copy of that glyph under the name, where the dictionary keeps its
    // kind or is restated as `Type1`, whose encoding is the file's (`doc/adr/3154`).
    let (face, font, found, twins) = match face_widths(&font, &face, reading, (&[], empty_allowed))
    {
        Ok(found) => (face, font, found, None),
        Err(refusal @ Because::TheFence(TWO_WIDTHS_FOR_ONE_GLYPH))
            if matches!(face, Face::Shipped(_))
                && face.format() == Format::BareCff
                && restated.as_ref().is_none_or(|restatement| {
                    restatement.described == Described::RestatedAsType1
                }) =>
        {
            let twins = twin_codes::renamed(
                document,
                &reading.dict,
                &shown_bytes(&font, reading),
                |code| font.advance(Code::single_byte(code)),
                target,
            )
            .ok_or(refusal.clone())?;
            let found =
                face_widths(&font, &face, reading, (&twins.codes, false)).map_err(|_| refusal)?;
            (face, font, found, Some(twins))
        }
        Err(refusal @ Because::TheFence(TWO_WIDTHS_FOR_ONE_GLYPH)) if restated.is_none() => {
            let twins = twin_codes::renamed(
                document,
                &reading.dict,
                &shown_bytes(&font, reading),
                |code| font.advance(Code::single_byte(code)),
                target,
            )
            .ok_or(refusal.clone())?;
            let renamed = SelectedFont {
                dict: twins.dict.clone(),
                ..reading.clone()
            };
            let (font, by_the_window) = loaded_for_a_face(document, &renamed, operators, lgc)?;
            let machine = (machine_first && !emptied && by_the_window).then_some(&font);
            let face = face_for(
                document,
                supplied,
                &requested,
                &renamed,
                (machine, &font, lgc),
            )?;
            let found =
                face_widths(&font, &face, &renamed, (&twins.codes, false)).map_err(|_| refusal)?;
            (face, font, found, Some(twins))
        }
        // The empty glyph states no character, which Levels U and A ask of every glyph shown
        // (`empty::offered`): the target's refusal, naming the targets that take it.
        Err(Because::NotBuiltYet(empty::NOTDEF_BESIDE_A_DESCRIPTOR)) if !empty::offered(target) => {
            return Err(Because::NotThisTarget(empty::NO_CHARACTER_AT_THIS_LEVEL));
        }
        Err(refusal) => return Err(refusal),
    };
    let FaceWidths {
        mut widths,
        route,
        splits,
        empty,
        unreached,
    } = found;
    // A renamed code that still reaches its twin's glyph is given a copy of it (`twin_codes`).
    let copied = if splits.is_empty() {
        None
    } else {
        Some(
            split_twins(&face, &splits, &mut widths)
                .ok_or(Because::TheFence(TWO_WIDTHS_FOR_ONE_GLYPH))?,
        )
    };
    // Which face the viewer drew the font from decides what embedding the shipped one loses:
    // the restatement's proof has already held the font to it (`doc/adr/2162`). The unrestated
    // route, whose own comparison is of advances, reads the same answer off the font as
    // loaded: the fitting it removes from the shipped face (`doc/adr/2262`), or a machine's
    // face it embeds over, which is the loss `machine-face` there exactly as on the other two
    // routes (`doc/adr/2279`). An operator's face is the operator's statement and costs
    // neither.
    let drawn = match (&face, &restated) {
        (Face::Supplied(..), _) => None,
        // Neither the producer's face nor the one the window drew: `machine-face`.
        (Face::Pack(..), _) => Some(described::Drawn::FromAMachineFace),
        (Face::Shipped(_) | Face::Machine(..), Some(restatement)) => Some(restatement.drawn),
        (Face::Shipped(shipped), None) => described::drawn_by_the_viewer(&font, shipped),
        // The face embedded is the one the viewer drew: `machine_face` took its bytes from
        // the font as loaded.
        (Face::Machine(..), None) => Some(described::Drawn::FromTheShippedFace),
    };
    // The fitting written into the face where the profile keeps it (`doc/adr/2769`), before
    // the advances are restated: the scale moves outlines only, and the advances are then
    // made the file's widths exactly as for a face embedded unscaled.
    let base = copied.as_deref().unwrap_or(face.program());
    let fitting_written = described::with_the_fitting(
        base,
        face.format(),
        drawn,
        &font,
        write_fitting || matches!(face, Face::Machine(..)),
    );
    let program = match (route, &fitting_written) {
        (MetricRoute::FaceMetrics, None) => face.program().to_vec(),
        (MetricRoute::FaceMetrics, Some((scaled, _))) => {
            renamed_modified_face(scaled, face.format(), face.authority())?
        }
        (_, scaled) => {
            let base = scaled
                .as_ref()
                .map_or(base, |(scaled, _)| scaled.as_slice());
            let modified =
                pdf_font::restate::with_widths(base, face.format(), &widths).map_err(|_| {
                    Because::NotBuiltYet(match face.authority() {
                        FaceAuthority::Machine => MACHINE_FACE_NOT_RESTATABLE,
                        FaceAuthority::Shipped | FaceAuthority::Operator => FACE_NOT_RESTATABLE,
                    })
                })?;
            renamed_modified_face(&modified, face.format(), face.authority())?
        }
    };
    // The face made symbolic where a shown code reached `.notdef`, and renamed as its licence
    // asks of a modified copy; each empty glyph's advance is held below as every other is.
    let mut named_empty: BTreeMap<u8, String> = BTreeMap::new();
    let (program, made) = if empty.is_empty() {
        (program, None)
    } else if face.format() == Format::BareCff || pdf_font::embed::has_cff_outlines(face.program())
    {
        let advances: BTreeMap<u8, f32> = empty
            .iter()
            .map(|byte| (*byte, font.advance(Code::single_byte(*byte)) * 1000.0))
            .collect();
        let (rebuilt, names) = empty::written(&program, face.format(), &advances)?;
        named_empty = names;
        let renamed = renamed_modified_face(&rebuilt, face.format(), face.authority())?;
        (renamed, None)
    } else {
        let mut made = made_symbolic::restated(&font, &program, &empty, &|byte| face.glyph(byte))?;
        for (code, glyph) in &made.given {
            widths.insert(*glyph, font.advance(Code::single_byte(*code)));
        }
        made.program = renamed_modified_face(&made.program, face.format(), face.authority())?;
        (made.program.clone(), Some(made))
    };
    // **The invariant the whole supply rests on, proved rather than trusted.** Section 4.9
    // ranks restating the program above restating `/Widths` because `/Widths` is what
    // positions the glyphs; a face whose advances do not read back as the file's numbers
    // would move every line of the page, so the program is asked again through the same two
    // readers a caller holding nothing but bytes has.
    proves(&program, face.format(), &widths, &BTreeMap::new())?;
    // The proofs below read the output as it is written, and a font stating no `/Widths` is
    // written with the ones the window lays it out by (Table 109's all-or-none, below), so
    // the restatement they read states them too: without them the read-back font advances by
    // `/MissingWidth` where the window used the published metrics (ADR 2899).
    let restated = restated.map(|mut restatement| {
        if document.get_key(&used.dict, "Widths").is_null() {
            state_laid_out_widths(&mut restatement.entries, &font);
        }
        // Every code names the glyph it named, and each code on `.notdef` its empty glyph.
        if !named_empty.is_empty() {
            let (key, value) = empty::encoding_entry(&font, &named_empty);
            restatement.entries.insert(key, value);
        }
        // A twin code's name is part of the font the restatement's proof reads back.
        if let Some(twins) = &twins {
            restatement
                .entries
                .insert(Name::new(&b"Encoding"[..]), twins.encoding.clone());
        }
        restatement
    });
    // A machine's face the dictionary already admits is held to the viewer's drawing by the
    // same proof a restatement is, over the file's own descriptor (`doc/adr/2773`).
    // A pack's face is held to its own code table: the same program on both sides
    // (`doc/adr/2934`), with a restatement's entries where the dictionary was re-filed
    // (`doc/adr/2938`). It is then cut to the glyphs the page shows, the whole face being
    // some 0.7 MB, and the subset is held to the whole (`doc/adr/2939`). A font the window
    // drew as nothing keeps the whole face, whose glyphs are emptied below.
    let mut subset_name = None;
    let program = if let Face::Pack(pack_face, _) = &face {
        // Read back as it is written: the twin codes' encoding and the laid-out widths too,
        // so that the glyphs the subset keeps are the ones the written font reaches.
        let (mut pack_entries, pack_gains) = restated.as_ref().map_or_else(
            || (Dictionary::new(), Dictionary::new()),
            |restatement| (restatement.entries.clone(), restatement.descriptor.clone()),
        );
        if let Some(twins) = &twins {
            pack_entries.insert(Name::new(&b"Encoding"[..]), twins.encoding.clone());
        }
        if document.get_key(&used.dict, "Widths").is_null() {
            state_laid_out_widths(&mut pack_entries, &font);
        }
        let whole = described::pack_face_proved(
            document,
            reading,
            (&font, &|code| pack_face.glyph(code)),
            (&pack_entries, &pack_gains),
            row,
            &program,
            &|code| font.advance(code),
        )?;
        let subset = if emptied {
            None
        } else {
            described::pack_face_subset(
                document,
                reading,
                &font,
                (&pack_entries, &pack_gains),
                row,
                (&program, &whole),
            )?
        };
        match subset {
            Some(subset) => {
                subset_name = Some(Object::Name(Name::new(subset.name.as_bytes())));
                subset.program
            }
            None => program,
        }
    } else {
        program
    };
    if let (Face::Machine(_, _, shipped), None, None) = (&face, &restated, &made) {
        match described::machine_face_proved(
            document,
            reading,
            (&font, shipped),
            row,
            (
                &program,
                fitting_written.as_ref().map(|(_, stretch)| *stretch),
            ),
        ) {
            Ok(()) => {}
            // The file's `/Flags` and `/Encoding` reach other glyphs through the face's `cmap`
            // (§9.6.5.4), as they may in a shipped face below, and the same restatement is owed
            // (ADR 10175).
            Err(refusal)
                if described::drew_differently(&refusal)
                    && row.key == "FontFile2"
                    && let Some(id) = used.id =>
            {
                substitutes.owed_route.insert(id);
            }
            Err(refusal) => return Err(refusal),
        }
    }
    // A font made symbolic is proved as it is written, below; the restatement's own proof
    // reads the non-symbolic encoding it no longer states.
    if let Some(restatement) = &restated
        && !matches!(face, Face::Pack(..))
        && made.is_none()
    {
        described::restatement_proved(
            document,
            reading,
            restatement,
            (
                &program,
                fitting_written.as_ref().map(|(_, stretch)| *stretch),
            ),
        )?;
    }
    // **A font the window drew as nothing is written drawing nothing.** Its program did not
    // decode whole, or is no program in its format, and the window reached no substitute
    // either, so it drew none of its glyphs and advanced by the dictionary's widths alone
    // (`doc/adr/1094`); the face the route above chose and proved carries the encoding, the
    // advances and the dictionary's kind, and every glyph a shown code reaches in it is
    // emptied, so the page shows what the window showed rather than text it never drew
    // (`doc/adr/2830`). Where the window drew a substitute, the face is written whole: it is
    // the face the window drew (`doc/adr/2870`).
    let program = if emptied {
        let mut written_entries = restated
            .as_ref()
            .map_or_else(Dictionary::new, |restatement| restatement.entries.clone());
        if let Some(twins) = &twins {
            written_entries.insert(Name::new(&b"Encoding"[..]), twins.encoding.clone());
        }
        if document.get_key(&used.dict, "Widths").is_null() {
            state_laid_out_widths(&mut written_entries, &font);
        }
        let gains = restated
            .as_ref()
            .map_or_else(Dictionary::new, |restatement| {
                restatement.descriptor.clone()
            });
        described::drawn_as_nothing(
            document,
            (used, reading),
            (&written_entries, &gains),
            row,
            &program,
        )?
    } else {
        program
    };
    let digest = shared_programs::digest(&program);
    let at = if let Some(at) = substitutes.embedded.find(row, &digest) {
        at
    } else {
        let at = spare
            .take(document)
            .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
        let mut stream = program_stream(
            subtype_dictionary(row).as_ref(),
            &program,
            row.key == "FontFile2",
        )
        .ok_or(Because::NotBuiltYet(PROGRAM_NOT_ENCODED))?;
        if let Face::Pack(..) = face {
            notices::attach_notice(
                document,
                lgc_pack::LICENCE,
                &mut stream,
                spare,
                &mut substitutes.written,
            )?;
        } else {
            notices::attach(
                document,
                face.program(),
                &mut stream,
                spare,
                &mut substitutes.written,
            )?;
        }
        substitutes.written.insert(at, stream);
        substitutes.embedded.insert(row, digest, at);
        at
    };
    // A subset is named by §9.9.2 in both places the clause names (`doc/adr/2939`), and a
    // font whose own name is no UTF-8 by the program embedded for it (`doc/adr/3210`).
    let program_name = subset_name
        .or_else(|| names::embedded_program_name(document, &used.dict, &program).map(Object::Name));
    let mut descriptor_gains = restated
        .as_ref()
        .map_or_else(Dictionary::new, |restatement| {
            restatement.descriptor.clone()
        });
    if let Some(name) = &program_name {
        descriptor_gains.insert(Name::new(&b"FontName"[..]), name.clone());
    }
    if made.is_some() {
        let stated = document
            .get_key(&descriptor, "Flags")
            .as_integral()
            .unwrap_or(0);
        descriptor_gains.insert(Name::new(&b"Flags"[..]), made_symbolic::flags(stated));
    }
    // The copy carries section 5.1's answer for its extent as the file's own object does, the
    // entry the file left unstated read from the program now in it (ADR 6573).
    let extent =
        super::base_standard::descriptor_extents::written_over(document, &descriptor, &program);
    for (key, value) in extent.iter() {
        descriptor_gains.insert(key.clone(), value.clone());
    }
    let own = embed_at_descriptor(
        document,
        &descriptor,
        Embedding { key: row.key, at },
        Some(&descriptor_gains),
        spare,
        substitutes,
    )?;
    let mut entries = restated
        .as_ref()
        .map_or_else(Dictionary::new, |restatement| restatement.entries.clone());
    entries.insert(Name::new(&b"FontDescriptor"[..]), Object::Reference(own));
    if let Some(name) = program_name {
        entries.insert(Name::new(&b"BaseFont"[..]), name);
    }
    if let Some(twins) = &twins {
        entries.insert(Name::new(&b"Encoding"[..]), twins.encoding.clone());
    }
    // Table 109 makes a font's `/FirstChar`, `/LastChar`, `/Widths` and `/FontDescriptor` all
    // present or all absent for the fourteen, and a font that states a descriptor and no widths
    // has its glyphs positioned by the viewer's own: the output states those numbers.
    if document.get_key(&used.dict, "Widths").is_null() {
        state_laid_out_widths(&mut entries, &font);
    }
    // The symbolic font states no `/Encoding` (§7.3.9: a null value is no entry, and the
    // rewriter removes the key), and keeps as `/ToUnicode` the characters its encoding named.
    // A Compact Font Format face names each empty glyph in the encoding (`doc/adr/3126`).
    if !named_empty.is_empty() {
        if restated.is_none() {
            let (key, value) = empty::encoding_entry(&font, &named_empty);
            entries.insert(key, value);
        }
        empty::named_proved(
            document,
            reading,
            (&font, &|byte| face.glyph(byte)),
            &named_empty,
            (&descriptor, &descriptor_gains, row, &entries),
            &program,
        )?;
    }
    if let Some(made) = &made {
        let written_descriptor =
            made_symbolic::proof_descriptor(document, &descriptor, &descriptor_gains);
        made_symbolic::written(
            document,
            (reading, &font),
            made,
            (&written_descriptor, row),
            &mut entries,
            (spare, substitutes),
        )?;
    }
    // **A face the dictionary already admits is read back as it is written** (review 2380
    // finding V05): every other route above has held its font to the window's drawing, and
    // here the encoding and `/Flags` the file states choose the glyphs in a program they were
    // never written for. A font made symbolic, or given empty glyphs by name, was proved
    // as written above; a pack's face by its own code table; one drawn as nothing by
    // `drawn_as_nothing`.
    let mut shown_names_stated = false;
    if restated.is_none() && made.is_none() && named_empty.is_empty() && !emptied {
        match (&face, drawn) {
            (Face::Shipped(shipped), Some(drawn)) => {
                let proved = |entries: &Dictionary| {
                    described::same_kind_face_proved(
                        document,
                        reading,
                        (&font, shipped, drawn),
                        row,
                        (entries, &descriptor_gains),
                        (
                            &program,
                            fitting_written.as_ref().map(|(_, stretch)| *stretch),
                        ),
                    )
                };
                match proved(&entries) {
                    Ok(()) => {}
                    // A `Type1` dictionary stating no `/Encoding` over a face with no encoding
                    // of its own: §9.6.5.2 hands a reader the program's standard built-in
                    // encoding where the window drew by the font's own. The names the window
                    // drew each shown code from are stated, and the font is written only if
                    // the read-back then reaches those glyphs (`doc/adr/6773`).
                    Err(refusal)
                        if described::drew_differently(&refusal)
                            && row.key != "FontFile2"
                            && entries.get("Encoding").is_none() =>
                    {
                        let mut stated = entries.clone();
                        let Some(encoding) =
                            described::shown_names_stated(document, reading, &font)
                        else {
                            return Err(refusal);
                        };
                        stated.insert(Name::new(&b"Encoding"[..]), Object::Dictionary(encoding));
                        if proved(&stated).is_err() {
                            return Err(refusal);
                        }
                        entries = stated;
                        shown_names_stated = true;
                    }
                    // A `TrueType` dictionary over a `glyf` face: §9.6.5.4's route is the
                    // `cmap`'s, which the restatement of `truetype_cmap` restates to the
                    // shipped face's own code table, so the difference is owed to it.
                    Err(refusal)
                        if described::drew_differently(&refusal)
                            && row.key == "FontFile2"
                            && let Some(id) = used.id =>
                    {
                        substitutes.owed_route.insert(id);
                    }
                    Err(refusal) => return Err(refusal),
                }
            }
            (Face::Supplied(..), _) => described::operator_face_proved(
                document,
                reading,
                (&font, &|byte| face.glyph(byte)),
                row,
                (&entries, &descriptor_gains),
                &program,
            )?,
            // A machine's face is proved above (`doc/adr/2773`), a pack's by its own code
            // table, and a shipped face the window drew from no program draws nothing it
            // could be held to.
            (Face::Shipped(_) | Face::Machine(..) | Face::Pack(..), _) => {}
        }
    }
    let (mut losses, fitting) = match (drawn, &fitting_written) {
        // No shape is drawn, so no face's shapes and no fitting are lost or written: the loss
        // is the program the file held and the substitute another reader may have drawn.
        _ if emptied => (Losses::one(Loss::UnreadableProgram), None),
        (_, Some((_, stretch))) => (Losses::default(), Some(Fitting::Written(*stretch))),
        (None, None) => (Losses::default(), None),
        (Some(drawn), None) => described::losses_of(drawn, &font),
    };
    // A font outside the fourteen that states no `/Widths` is laid out by this viewer's
    // choice on the file's defect (Table 109; `doc/questions/A859`, ADR 2898), and the array
    // written above is that layout, so it is the loss `layout-from-this-viewer` as it is on
    // the no-descriptor route.
    if font.supplied_widths().is_some() {
        losses = losses.with(Loss::LayoutFromThisViewer);
    }
    substitutes.done.push(SubstitutedFont {
        resource: used.name.clone(),
        requested,
        face: face.describe(),
        authority: face.authority(),
        route,
        described: if made.is_some() {
            Some(Described::MadeSymbolic)
        } else if shown_names_stated {
            Some(Described::ShownNamesStated)
        } else {
            restated.as_ref().map(|restatement| restatement.described)
        },
        losses,
        fitting,
        empty_glyphs: made.as_ref().map_or_else(
            || named_empty.keys().copied().collect(),
            |made| made.given.keys().copied().collect(),
        ),
        unreached_glyphs: unreached.into_iter().collect(),
        empty_cids: Vec::new(),
        descendant_written: false,
        twin_codes: twins.map_or_default(|twins| twins.codes),
        cut_program: cut,
        machine_face_left: None,
        font: selected(used),
    });
    if !entries.is_empty() {
        gains(document, used, entries, spare, substitutes)?;
    }
    Ok(())
}

/// Gives each simple font its own descriptor: even unused aliases must keep their old value.
///
/// `gains` is what a restated dictionary's descriptor states beside the program — the
/// non-symbolic `/Flags` of `doc/adr/2278` — written into this font's copy alone.
fn embed_at_descriptor(
    document: &Document,
    descriptor: &Dictionary,
    embedding: Embedding,
    gains: Option<&Dictionary>,
    spare: &mut Spare,
    substitutes: &mut Substitutes,
) -> Result<ObjectId, Because> {
    let mut own = descriptor.clone();
    embedding.write_into(&mut own);
    for (key, value) in gains.into_iter().flat_map(Dictionary::iter) {
        own.insert(key.clone(), value.clone());
    }
    let at = spare
        .take(document)
        .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
    substitutes.written.insert(at, Object::Dictionary(own));
    Ok(at)
}

/// Records the entries a font dictionary gains, wherever the dictionary is written.
///
/// A font that is an object of its own gains them at that object. **One written directly inside
/// its resource dictionary is first written out as an object of its own**, the entries included,
/// and the rewriter puts an indirect reference to it where the dictionary stood. ISO 32000-2
/// §7.3.10 makes the two spellings one value:
///
/// > Except where documented to the contrary, any object value may be a direct or an indirect
/// > reference; the semantics are equivalent.
///
/// Nothing documents the contrary for an entry of a resource dictionary's `/Font` subdictionary,
/// so the page selects the same font by the same name and no reader can draw the difference
/// (`doc/adr/2162`).
///
/// Where the face is selected by names nobody stated, a map beside it says so
/// ([`assumed_names`]).
pub(super) fn gains(
    document: &Document,
    used: &SelectedFont,
    mut entries: Dictionary,
    spare: &mut Spare,
    substitutes: &mut Substitutes,
) -> Result<(), Because> {
    assumed_names::said_unknown(document, used, &mut entries, spare, substitutes)?;
    if let Some(font) = used.id {
        if substitutes.added_fonts.contains(&font) {
            let mut written = used.dict.clone();
            gain(&mut written, &entries);
            substitutes
                .written
                .insert(font, Object::Dictionary(written));
        } else {
            substitutes.described.insert(font, entries);
        }
        return Ok(());
    }
    let at = spare
        .take(document)
        .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
    let mut written = used.dict.clone();
    gain(&mut written, &entries);
    // The font is a font by where it stood, and the object written for it states the `/Type`
    // §9.6.2.1's Table 109 requires with its one value, which the rewriter's own walk leaves to
    // this object rather than change the value it finds the font by (`doc/adr/2608`).
    written.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"Font"[..])),
    );
    substitutes.written.insert(at, Object::Dictionary(written));
    substitutes.direct.push(used.dict.clone(), at);
    Ok(())
}

/// `entries` written into a font dictionary, a null value removing its key: §7.3.9 makes a null
/// value the same as no entry, and a route that removes one says so with it (`doc/adr/3125`).
fn gain(written: &mut Dictionary, entries: &Dictionary) {
    for (key, value) in entries.iter() {
        if matches!(value, Object::Null) {
            if let Ok(key) = std::str::from_utf8(key.as_bytes()) {
                written.remove(key);
            }
        } else {
            written.insert(key.clone(), value.clone());
        }
    }
}

/// The Table 124 row a face goes under, and the restatement of the dictionary it needs, if any.
///
/// **A dictionary of the other kind from its face is restated as the face's kind**, where Table
/// 124 admits the face under no key of the dictionary's own `/Subtype` and the face is one this
/// program ships; the restatement is held to the page the viewer draws before anything is
/// written (`doc/adr/2147`). The machine's face the viewer drew is restated the same way, its
/// proof held to that face (`doc/adr/2773`). An operator's face is not restated: the refusal names
/// the pairing and the kind of face that resolves it.
fn row_for(
    document: &Document,
    used: &SelectedFont,
    subtype: &str,
    face: &Face,
) -> Result<(Table124, Option<described::Restatement>), Because> {
    if let Some(row) = key_for(subtype, face.program()) {
        return Ok((row, None));
    }
    let unadmitted = || Because::NotBuiltYet(no_row(subtype, face.format(), face.program()));
    let restatement = match face {
        Face::Shipped(shipped) => described::restated_kind(document, used, subtype, shipped, None)?,
        Face::Machine(machine, _, shipped) => {
            described::restated_kind(document, used, subtype, shipped, Some(&machine.program))?
        }
        // Every pack face is a bare Compact Font Format program, re-filed under `Type1` for a
        // `TrueType` dictionary (`doc/adr/2938`).
        Face::Pack(pack, _) => described::pack_restated(document, used, subtype, &pack.program)?,
        Face::Supplied(..) => return Err(unadmitted()),
    }
    .ok_or_else(unadmitted)?;
    Ok((restatement.row, Some(restatement)))
}

/// `used` as this program's window draws it, or, where no face this machine offers draws a code the
/// font declares, as `face` draws it.
///
/// What the machine offers decides what the window draws, and not whether a face the profile allows
/// draws the font: on a machine without fonts a font of Greek letters alone loads over no face of
/// this program's, and the pack's holds every one (ADR 10389).
fn loaded_over(
    document: &Document,
    used: &SelectedFont,
    face: &std::sync::Arc<[u8]>,
) -> Result<LoadedFont, pdf_font::FontError> {
    match LoadedFont::load(document, &used.dict, &used.name) {
        Err(pdf_font::FontError::NoSubstitute { .. }) => {
            LoadedFont::load_standing_in(document, &used.dict, &used.name, face)
        }
        loaded => loaded,
    }
}

/// [`loaded_over`] the face the search for one would come to, the operator's or the pack's, and
/// whether it is the window's own drawing.
fn loaded_for_a_face(
    document: &Document,
    used: &SelectedFont,
    named: Option<&std::sync::Arc<[u8]>>,
    lgc: Option<&LgcPack>,
) -> Result<(LoadedFont, bool), Because> {
    let not_read = |error| Because::not_built_yet_from(FONT_NOT_READ, error);
    let refused = match LoadedFont::load(document, &used.dict, &used.name) {
        Ok(font) => return Ok((font, true)),
        Err(refused @ pdf_font::FontError::NoSubstitute { .. }) => refused,
        Err(error) => return Err(not_read(error)),
    };
    let face = match named {
        Some(program) => std::sync::Arc::clone(program),
        None => match pack_face(document, used, lgc)? {
            Some((face, _)) => face.program,
            None => {
                return Err(Because::not_built_yet_from(
                    NO_SHIPPED_FACE_COVERS_IT,
                    refused,
                ));
            }
        },
    };
    LoadedFont::load_standing_in(document, &used.dict, &used.name, &face)
        .map(|font| (font, false))
        .map_err(not_read)
}

/// The face a substitution embeds for `reading`: the operator's where they named one for
/// `requested`; where `drawn` is given, the machine's face the viewer drew it from, where it drew
/// it from one and that face's licence permits embedding it; this program's otherwise, and where
/// this program's lacks a code the page shows, the Latin-Greek-Cyrillic pack's face for the same
/// request where the pack is installed and that face draws every one (`doc/adr/2934`).
fn face_for(
    document: &Document,
    supplied: &BTreeMap<String, std::sync::Arc<[u8]>>,
    requested: &str,
    reading: &SelectedFont,
    (drawn, font, lgc): (Option<&LoadedFont>, &LoadedFont, Option<&LgcPack>),
) -> Result<Face, Because> {
    let named = named_program(supplied, requested);
    if named.is_none()
        && let Some(font) = drawn
        && let Ok(shipped) =
            pdf_font::standard::stood_in_for(document, &reading.dict, &reading.name)
        && let Some(face) = machine_face(document, reading, font, &shipped)?
    {
        return Ok(face);
    }
    if let Some((named, program)) = named {
        return Ok(Face::Supplied(
            pdf_font::standard::supplied_face(
                document,
                &reading.dict,
                &reading.name,
                std::sync::Arc::clone(program),
            )
            .map_err(|_| Because::NotBuiltYet(SUPPLIED_FACE_NOT_READ))?,
            named,
        ));
    }
    let shipped = pdf_font::standard::shipped_face(document, &reading.dict, &reading.name);
    if let Some((face, wanted)) = pack_answers(document, reading, font, shipped.as_ref().ok(), lgc)?
    {
        return Ok(Face::Pack(face, wanted));
    }
    Ok(Face::Shipped(shipped.map_err(|_| {
        Because::NotBuiltYet(NO_SHIPPED_FACE_COVERS_IT)
    })?))
}

/// The Latin-Greek-Cyrillic pack's face for `reading`, where the shipped face lacks a code the
/// page shows and the pack's face draws every one (`doc/adr/2934`).
///
/// The shipped face answers where it draws every code the page shows; where it draws none of the
/// codes the font declares it is no face at all, and either way the pack's face is asked next.
fn pack_answers(
    document: &Document,
    reading: &SelectedFont,
    font: &LoadedFont,
    shipped: Option<&ShippedFace>,
    lgc: Option<&LgcPack>,
) -> Result<Option<(SuppliedFace, LgcFace)>, Because> {
    let lacking = |glyph: &dyn Fn(u8) -> Option<u16>| {
        shown_bytes(font, reading).into_iter().any(|byte| {
            !empty::reaches_notdef(font, Code::single_byte(byte))
                && glyph(byte).is_none_or(|glyph| glyph == pdf_font::NOTDEF_GLYPH)
        })
    };
    let shipped_lacks = shipped.is_none_or(|shipped| lacking(&|byte| shipped.glyph(byte)));
    if shipped_lacks
        && let Some((face, wanted)) = pack_face(document, reading, lgc)?
        && !lacking(&|byte| face.glyph(byte))
    {
        return Ok(Some((face, wanted)));
    }
    Ok(None)
}

/// The Latin-Greek-Cyrillic pack's face for the style `reading` asks, where the pack is installed
/// and holds one (`doc/adr/2934`); a file of the pack that is not the builder's program is refused
/// by name rather than passed over.
fn pack_face(
    document: &Document,
    reading: &SelectedFont,
    lgc: Option<&LgcPack>,
) -> Result<Option<(SuppliedFace, LgcFace)>, Because> {
    let Some(pack) = lgc else {
        return Ok(None);
    };
    let descriptor = document
        .get_key(&reading.dict, "FontDescriptor")
        .as_dict()
        .cloned();
    let request =
        pdf_font::substitute::Request::derive(document, &reading.dict, descriptor.as_ref());
    let Some(wanted) = LgcFace::for_request(request) else {
        return Ok(None);
    };
    let program = match pack.program(wanted) {
        Ok(program) => program,
        Err(PackGap::Absent) => return Ok(None),
        Err(PackGap::NotThisPack) => return Err(Because::NotBuiltYet(LGC_PACK_NOT_THIS_PACK)),
    };
    match pdf_font::standard::supplied_face(document, &reading.dict, &reading.name, program) {
        Ok(face) => Ok(Some((face, wanted))),
        // A face that draws nothing the font declares is no answer, and the search goes on.
        Err(pdf_font::FontError::NoSubstitute { .. }) => Ok(None),
        Err(_) => Err(Because::NotBuiltYet(LGC_PACK_FACE_NOT_READ)),
    }
}

/// The machine's face the viewer drew `font` from, as a face to embed, where it drew it from one
/// and the face's own licence permits embedding it (`doc/adr/2773`).
///
/// **The same face, never a second lookup.** The bytes are the ones the font was loaded with
/// ([`LoadedFont::substitute_program`]), so what goes into the file is the program the window drew
/// and not whatever a later search of the machine would answer; and its code table is built by the
/// route the viewer built its own by ([`pdf_font::standard::supplied_face`] and the viewer both
/// take `substitute_code_table`), which the proofs downstream hold to the drawing in any case.
///
/// **The licence is the face's own `OS/2` `fsType`**, which the OpenType specification defines as
/// the font vendor's statement of what embedding the face permits: installable, editable and
/// preview-and-print embedding each let a document carry the face and any reader render it, which
/// is what ISO 19005-2 section 6.2.11.4.1 and ISO 19005-4 section 6.2.10.4.1 ask of an embedded
/// program; restricted-licence embedding, and outlines a bitmap-only face withholds, do not
/// ([`pdf_font::embed::may_be_embedded`]). Such a face is answered `None`, and the font takes the
/// shipped face and names the loss `machine-face`, which a profile withholding it stops on.
///
/// `None` too where the viewer drew the shipped face or no substitute at all, and where the face is
/// a collection, which no row of Table 124 admits as it stands.
fn machine_face(
    document: &Document,
    reading: &SelectedFont,
    font: &LoadedFont,
    shipped: &ShippedFace,
) -> Result<Option<Face>, Because> {
    let Some(program) = font.substitute_program() else {
        return Ok(None);
    };
    if program == shipped.program
        || program.starts_with(b"ttcf")
        || !pdf_font::embed::may_be_embedded(program)
    {
        return Ok(None);
    }
    let named = machine_face_named(program);
    let face = pdf_font::standard::supplied_face(
        document,
        &reading.dict,
        &reading.name,
        std::sync::Arc::from(program),
    )
    .map_err(|_| Because::NotBuiltYet(MACHINE_FACE_NOT_READ))?;
    Ok(Some(Face::Machine(face, named, Box::new(*shipped))))
}

/// How the report names a machine's face: its PostScript name and the licence its `fsType` states.
fn machine_face_named(program: &[u8]) -> String {
    use pdf_font::embed::Licence;
    use skrifa::MetadataProvider as _;
    let licence = match pdf_font::embed::permission(program).licence {
        Licence::Installable => "installable",
        Licence::Editable => "editable",
        Licence::PreviewAndPrint => "preview-and-print",
        Licence::Restricted => "restricted",
    };
    let name = skrifa::FontRef::new(program)
        .ok()
        .and_then(|face| {
            face.localized_strings(skrifa::string::StringId::POSTSCRIPT_NAME)
                .english_or_first()
                .map(|name| name.chars().collect::<String>())
        })
        .unwrap_or_else(|| "a face stating no PostScript name".to_owned());
    format!("{name}, a face of the converting machine's (OS/2 fsType: {licence} embedding)")
}

/// The face's program with each split code reaching a copy of its glyph, and each copy's advance
/// added to `widths`; `None` where the face is neither a `glyf` program [`twin_codes::split`]
/// rewrites nor a bare Compact Font Format one [`twin_codes::split_compact`] does.
fn split_twins(
    face: &Face,
    splits: &[(u8, u16, f32)],
    widths: &mut BTreeMap<u16, f32>,
) -> Option<Vec<u8>> {
    // Each copy starts at advance 0 and is given the dictionary's width by the restatement every
    // split takes (`MetricRoute::RestatedProgram`), whose read-back `proves` checks.
    let asked: Vec<(u8, u16, u16)> = splits
        .iter()
        .map(|(code, glyph, _)| (*code, *glyph, 0))
        .collect();
    let twin_codes::Split { program, reached } = match face.format() {
        Format::Sfnt => twin_codes::split(face.program(), &asked)?,
        Format::BareCff => twin_codes::split_compact(face.program(), &asked)?,
        _ => return None,
    };
    for (code, copy) in reached {
        let (_, _, width) = splits.iter().find(|(split, ..)| *split == code)?;
        widths.insert(copy, *width);
    }
    Some(program)
}

/// The single-byte codes a simple font's shown text holds.
fn shown_bytes(font: &LoadedFont, used: &SelectedFont) -> Vec<u8> {
    let codes: BTreeSet<u8> = distinct_codes(font, used)
        .into_iter()
        .filter_map(single_byte)
        .collect();
    codes.into_iter().collect()
}

/// The widths the face has to state for the codes this document shows, and which route that is.
///
/// Route 1 where every one of them already agrees with the dictionary to within [`CONSISTENT`] —
/// which is what "metric-compatible" means and what the faces this program ships are, for
/// §9.6.2.2's fourteen — and route 2 otherwise. A code the face has no glyph for is a refusal
/// rather than a width: showing it would reference `.notdef`, which ISO 19005-2 section 6.2.11.8
/// and ISO 19005-4 section 6.2.10.9 forbid.
///
/// A code of `splittable` that reaches a glyph another code already holds at another width is
/// returned as a split — the code, the glyph and its own width — rather than refused, and is
/// asked after every other code so that the glyph's own advance is the other code's
/// (`twin_codes`, `doc/adr/2723`).
///
/// Where `empty_allowed`, a code the file's own encoding sends to `.notdef`, or whose name the
/// file's route takes to no glyph of any face, is returned among the empty codes rather than
/// refused: the font is then made the symbolic font §9.6.5.4 describes, and the code reaches a
/// glyph that draws nothing (`made_symbolic`, `doc/adr/3125`, `doc/adr/3493`).
fn face_widths(
    font: &LoadedFont,
    face: &Face,
    used: &SelectedFont,
    (splittable, empty_allowed): (&[u8], bool),
) -> Result<FaceWidths, Because> {
    // A code past the survey's prefix is never asked of the face, so one the face lacks would
    // reach `.notdef` and one whose width disagrees would go unrestated (`doc/adr/5645`).
    every_code_asked(used)?;
    let mut widths: BTreeMap<u16, f32> = BTreeMap::new();
    let mut route = MetricRoute::FaceMetrics;
    let mut splits: Vec<(u8, u16, f32)> = Vec::new();
    let mut empty: BTreeSet<u8> = BTreeSet::new();
    let mut unreached_codes: BTreeSet<u8> = BTreeSet::new();
    let mut codes = distinct_codes(font, used);
    codes.sort_by_key(|code| single_byte(*code).is_some_and(|byte| splittable.contains(&byte)));
    {
        for code in codes {
            let byte = single_byte(code).ok_or(Because::NotBuiltYet(NOT_A_SIMPLE_CODE))?;
            // A code the file's own encoding sends to `.notdef` reaches it in any program, so no
            // face resolves it under the encoding; the empty glyph `doc/questions/A48` allows is
            // written on the route that writes the descriptor (`empty`, `doc/adr/2458`), and on
            // this one by making the font symbolic where the caller allows it (`doc/adr/3125`).
            let on_notdef = empty::reaches_notdef(font, code);
            // A code the file's own route takes to no glyph of any face — a name neither the Adobe
            // Glyph List nor a face's `post` table answers — is one the window drew as nothing
            // (`LoadedFont::unreached_in_substitute`, `doc/adr/2880`), so the same empty glyph
            // draws what it drew (`doc/adr/3493`).
            let unreached = font.unreached_in_substitute(code).is_some();
            if (on_notdef || unreached) && empty_allowed {
                empty.insert(byte);
                if !on_notdef {
                    unreached_codes.insert(byte);
                }
                continue;
            }
            let missing = if on_notdef {
                Because::NotBuiltYet(empty::NOTDEF_BESIDE_A_DESCRIPTOR)
            } else {
                Because::NotBuiltYet(match face.authority() {
                    FaceAuthority::Shipped => NO_SHIPPED_FACE_COVERS_IT,
                    FaceAuthority::Operator => NO_SUPPLIED_FACE_COVERS_IT,
                    FaceAuthority::Machine => NO_MACHINE_FACE_COVERS_IT,
                })
            };
            let glyph = face
                .glyph(byte)
                .filter(|glyph| *glyph != pdf_font::NOTDEF_GLYPH)
                .ok_or(missing)?;
            let stated = font.advance(code);
            match widths.entry(glyph) {
                Entry::Vacant(slot) => {
                    slot.insert(stated);
                }
                Entry::Occupied(held) if disagrees(*held.get(), stated) => {
                    if !splittable.contains(&byte) {
                        return Err(Because::TheFence(TWO_WIDTHS_FOR_ONE_GLYPH));
                    }
                    if !splits.iter().any(|(split, ..)| *split == byte) {
                        splits.push((byte, glyph, stated));
                    }
                    route = MetricRoute::RestatedProgram;
                    continue;
                }
                Entry::Occupied(_) => {}
            }
            #[cfg(test)]
            crate::counted::one(crate::counted::Work::AdvanceAsked);
            if pdf_font::restate::advance(face.program(), face.format(), glyph)
                .is_none_or(|own| disagrees(stated, own))
            {
                route = MetricRoute::RestatedProgram;
            }
        }
    }
    Ok(FaceWidths {
        widths,
        route,
        splits,
        empty,
        unreached: unreached_codes,
    })
}

/// What [`face_widths`] finds: the advance each glyph is to state, the route, each code that is
/// to reach a copy of its glyph — the code, the glyph, its own width — each code the file's
/// encoding sends to `.notdef` or names by a name no route reaches that is to reach a glyph drawing
/// nothing, and which of those were the latter.
struct FaceWidths {
    widths: BTreeMap<u16, f32>,
    route: MetricRoute,
    splits: Vec<(u8, u16, f32)>,
    empty: BTreeSet<u8>,
    unreached: BTreeSet<u8>,
}

/// The program an operator named for one `/BaseFont`, where they named one.
///
/// **The subset tag is passed over, and §9.9.2 is why.** A subset's `/BaseFont` "shall begin
/// with a tag followed by a plus sign (+) followed by the PostScript name of the font from which
/// the subset was created", and the tag "shall consist of exactly six uppercase letters" chosen
/// arbitrarily — so an operator naming a face cannot be expected to know which six letters this
/// document's producer picked, and two subsets of one face in one file have different ones. The
/// exact name is tried first all the same, so an operator who does write the tag gets the font
/// they asked for and nothing else.
///
/// The returned name is what the operator typed, because that is what the report has to say: it
/// is the operator's statement about a licence, and paraphrasing it would be reporting this
/// program's reading of it instead.
fn named_program<'a>(
    supplied: &'a BTreeMap<String, std::sync::Arc<[u8]>>,
    base_font: &str,
) -> Option<(String, &'a std::sync::Arc<[u8]>)> {
    if let Some(program) = supplied.get(base_font) {
        return Some((base_font.to_owned(), program));
    }
    let untagged = subset_tag_removed(base_font)?;
    supplied
        .get(untagged)
        .map(|program| (untagged.to_owned(), program))
}

/// The PostScript name inside a §9.9.2 subset `/BaseFont`, where the name carries a tag.
fn subset_tag_removed(base_font: &str) -> Option<&str> {
    let (tag, name) = base_font.split_once('+')?;
    let six_upper = tag.len() == 6 && tag.bytes().all(|byte| byte.is_ascii_uppercase());
    (six_upper && !name.is_empty()).then_some(name)
}

/// A simple font's code as the one byte §9.10.3 makes it, or nothing for a wider one.
fn single_byte(code: Code) -> Option<u8> {
    u8::try_from(code.value()).ok()
}

// ----------------------------------------------------------------------------------------------
// Reading the document: where a program is, and what a rewritten one looks like.
// ----------------------------------------------------------------------------------------------

/// One rendered font loaded from **its own** embedded program, with where that program is.
///
/// The same population `pdf_archive`'s font rules take, and for the same reasons: a font with no
/// program has nothing to restate, and a font whose program this tree could not read is one
/// whose bytes it must not rewrite.
fn own_program(document: &Document, used: &SelectedFont) -> Option<(LoadedFont, Embedded)> {
    let embedded = embedded_program(document, &descriptor_dict(document, used)?)?;
    #[cfg(test)]
    super::counted::one(super::counted::Work::ProgramLoaded);
    let font = LoadedFont::load(document, &used.dict, &used.name).ok()?;
    (!font.is_substituted()).then_some((font, embedded))
}

/// The descriptor of a rendered font that is not Type 3, read through a `Type0`'s descendant,
/// where the descriptor is an object of its own.
fn descriptor_of(document: &Document, used: &SelectedFont) -> Option<ObjectId> {
    descriptor_entry(document, used)?.as_reference()
}

/// The descriptor of a rendered font that is not Type 3, read through a `Type0`'s descendant,
/// whether it is an object of its own or written directly inside the font.
///
/// **What the descriptor says does not depend on where it is written**: ISO 32000-2 §7.3.10
/// makes a direct value and a reference to it one value except where a clause documents the
/// contrary, so a descriptor written inside its font still names the program the font draws
/// from, and that program — a stream, and so always an object of its own (§7.3.8.1) — is what
/// the restatement rewrites (`doc/adr/2722`).
fn descriptor_dict(document: &Document, used: &SelectedFont) -> Option<Dictionary> {
    document
        .resolve(&descriptor_entry(document, used)?)
        .as_dict()
        .cloned()
}

/// The `/FontDescriptor` entry of a rendered font that is not Type 3, as written.
fn descriptor_entry(document: &Document, used: &SelectedFont) -> Option<Object> {
    let subtype = name_of(document, &used.dict, "Subtype")?;
    if subtype == "Type3" {
        return None;
    }
    let holder = if subtype == "Type0" {
        descendant(document, &used.dict)?
    } else {
        used.dict.clone()
    };
    holder.get("FontDescriptor").cloned()
}

/// The `/FontFile` entry a descriptor states, and which reader its bytes belong to.
///
/// §9.9's Table 124 is the mapping from key and `/Subtype` to format: `/FontFile` a Type 1
/// program in its own encrypted form, whose three lengths a rewrite states again, `/FontFile2`
/// an sfnt, and `/FontFile3` what its `/Subtype` names.
fn embedded_program(document: &Document, dict: &Dictionary) -> Option<Embedded> {
    if let Some(at) = dict.get("FontFile").and_then(Object::as_reference) {
        return Some(Embedded {
            at,
            format: Filed::Type1,
            length1: false,
        });
    }
    if let Some(at) = dict.get("FontFile2").and_then(Object::as_reference) {
        return Some(Embedded {
            at,
            format: Filed::Read(Format::Sfnt),
            length1: true,
        });
    }
    let at = dict.get("FontFile3").and_then(Object::as_reference)?;
    let stream = document.get(at);
    let subtype = name_of(document, &stream.as_stream()?.dict, "Subtype")?;
    let format = match subtype.as_str() {
        "Type1C" | "CIDFontType0C" => Format::BareCff,
        "OpenType" => Format::Sfnt,
        _ => return None,
    };
    Some(Embedded {
        at,
        format: Filed::Read(format),
        length1: false,
    })
}

/// The dictionary that states a font's descriptor: a Type 0 font's descendant, or the font.
fn descriptor_holder(document: &Document, dict: &Dictionary) -> Option<Dictionary> {
    match name_of(document, dict, "Subtype").as_deref() {
        Some("Type0") => descendant(document, dict),
        _ => Some(dict.clone()),
    }
}

/// Whether the program a rendered font's descriptor states is one the file holds only the front
/// of, or one whose whole bytes are not a program in the format it is filed under, and for the
/// first whether this reader draws from it all the same.
///
/// ISO 32000-2 §9.9 embeds a program "as data contained in a PDF stream object", and a decode
/// that stops short has handed over the front of one: `fonts/font-programs-embedded` fails it as
/// it fails a font that names none (`doc/adr/2619`), by the reading
/// [`pdf_archive::program_stopping_short`] makes here too. So it is answered as that font is: the
/// front is dropped and a face takes the font's place under the descriptor's names and the
/// dictionary's widths (`doc/adr/2636`) — the face the window draws such a font from
/// (`doc/adr/2870`), or, where the window reaches no substitute and draws the font from its widths
/// alone, every glyph the page shows in it emptied (`doc/adr/2830`). Not where this reader draws
/// the program whole all the same — a truncation reaching the extent §9.9's Table 125 states — because dropping it would
/// change shapes the window drew, and writing the stream whole is a remedy of its own.
fn cut_program(document: &Document, used: &SelectedFont) -> Shortfall {
    let Some(descriptor) = descriptor_holder(document, &used.dict).and_then(|holder| {
        document
            .get_key(&holder, "FontDescriptor")
            .as_dict()
            .cloned()
    }) else {
        return Shortfall::None;
    };
    let Some((key, damage)) = pdf_archive::program_stopping_short(document, &descriptor) else {
        // Bytes that decode whole and are not a program in the format they are filed under are
        // no program either, and this reader draws none of them by the reading that finds them.
        return pdf_archive::program_unparsed(document, &used.dict, &used.name).map_or_else(
            || {
                refused_map(document, used, &descriptor).map_or_else(
                    || as_read::shortfall(document, used, &descriptor),
                    Shortfall::Cut,
                )
            },
            |(key, _)| {
                Shortfall::Cut(CutProgram {
                    key,
                    damage: None,
                    drawn_as_nothing: drawn_as_nothing(document, used),
                    refused_map: None,
                })
            },
        );
    };
    if LoadedFont::load(document, &used.dict, &used.name).is_ok() {
        descriptor
            .get(key)
            .and_then(Object::as_reference)
            .and_then(|at| written_whole(document, key, at))
            .map_or(Shortfall::DrawnWhole, |(at, stream)| {
                Shortfall::WrittenWhole(at, stream)
            })
    } else {
        Shortfall::Cut(CutProgram {
            key,
            damage: Some(damage),
            drawn_as_nothing: drawn_as_nothing(document, used),
            refused_map: None,
        })
    }
}

/// The program of a composite font whose Type 2 `CIDFont` states a `/CIDToGIDMap` name other
/// than `Identity`, where this reader refused the font for it and the window drew it as nothing,
/// as the program the conversion drops and writes drawing that nothing (ADR 7382).
///
/// The map glyph selection reads a CID through is typed by ISO 32000-2 §9.7.4.1's Table 115:
///
/// > If the value of CIDToGIDMap is a name, it shall be Identity , indicating that the mapping between CIDs and glyph indices is the identity mapping.
///
/// The standard says nothing of what a reader does with any other name. This reader refuses the
/// font (`pdf_font::composite`), which is no unreadable program (ADR 2870), so the text is drawn
/// from the dictionary's widths alone (ADR 1094). `doc/questions/A2370` chose that nothing as
/// what the archive holds: no mapping is chosen for the producer, and the producer's value is
/// named in the report and the file's own history. `None` for any other font, and where the
/// window reaches a substitute, which the conversion has no answer for here.
fn refused_map(
    document: &Document,
    used: &SelectedFont,
    descriptor: &Dictionary,
) -> Option<CutProgram> {
    if name_of(document, &used.dict, "Subtype").as_deref() != Some("Type0") {
        return None;
    }
    let descendant = descendant(document, &used.dict)?;
    if name_of(document, &descendant, "Subtype").as_deref() != Some("CIDFontType2") {
        return None;
    }
    let map = document.get_key(&descendant, "CIDToGIDMap");
    let stated = map.as_name()?;
    if stated.as_bytes() == b"Identity" {
        return None;
    }
    let key = ["FontFile2", "FontFile3"]
        .into_iter()
        .find(|key| !document.get_key(descriptor, key).is_null())?;
    if LoadedFont::load(document, &used.dict, &used.name).is_ok()
        || !drawn_as_nothing(document, used)
    {
        return None;
    }
    Some(CutProgram {
        key,
        damage: None,
        drawn_as_nothing: true,
        refused_map: Some(format!("/{}", String::from_utf8_lossy(stated.as_bytes()))),
    })
}

/// Whether the window draws a font whose program it refused from its widths alone.
fn drawn_as_nothing(document: &Document, used: &SelectedFont) -> bool {
    drawn_by_the_window(document, used).is_none()
}

/// The font as the window draws it: loaded, or — where its program is present and unreadable —
/// the substitute the window draws in its place, by asking the question the window asks:
/// [`LoadedFont::substitute_for_unreadable`] over the refusal [`LoadedFont::load`] gives
/// (`doc/adr/2870`). `None` where the window draws the font from its widths alone or not at all.
pub(super) fn drawn_by_the_window(document: &Document, used: &SelectedFont) -> Option<LoadedFont> {
    match LoadedFont::load(document, &used.dict, &used.name) {
        Ok(font) => Some(font),
        Err(refusal) => {
            LoadedFont::substitute_for_unreadable(document, &used.dict, &used.name, &refusal)
        }
    }
}

/// The program stream a rendered font's descriptor names under `key`, the descendant's for a
/// composite font.
fn program_at(document: &Document, used: &SelectedFont, key: &str) -> Option<ObjectId> {
    let holder = descriptor_holder(document, &used.dict)?;
    let descriptor = document
        .get_key(&holder, "FontDescriptor")
        .as_dict()
        .cloned()?;
    descriptor.get(key).and_then(Object::as_reference)
}

/// What [`cut_program`] found of a rendered font's embedded program.
enum Shortfall {
    /// The decode did not stop short, or there is no program to decode.
    None,
    /// The decode stopped short, or the bytes are not a program in their format, and this reader
    /// draws none of the program: the substitution's, whether the window draws the font from a
    /// substitute or from its widths alone.
    Cut(CutProgram),
    /// The decode stopped short and this reader draws the program all the same, but not past the
    /// extent §9.9's Table 125 states for it, or the stream states none: the refusal
    /// [`CUT_PROGRAM_DRAWN_WHOLE`]'s.
    DrawnWhole,
    /// The decode stopped short after every byte of the program, and the stream at this object is
    /// [`written_whole`]'s.
    WrittenWhole(ObjectId, Object),
    /// The program decodes whole and this reader repaired it to draw it, and the stream at this
    /// object is the program as it was read ([`as_read`], ADR 3569).
    WrittenAsRead(ObjectId, Object),
    /// The program decodes whole and this reader repaired it to draw it, and it cannot be
    /// written as read: [`as_read::NOT_WRITTEN_AS_READ`]'s refusal.
    NotAsRead,
}

/// A program stream whose decode stopped short after every byte of the program, written again
/// whole: the bytes the decode gave, re-encoded as one `FlateDecode`, under the producer's
/// dictionary (`doc/adr/3256`).
///
/// **Only where the stream states the program's extent and the decode reaches it exactly.**
/// §9.9's Table 125 states it for the two keys whose programs it measures — `/Length1` for a
/// `/FontFile2`, and `/Length1`, `/Length2` and `/Length3` for a `/FontFile` — and these bytes,
/// being that many, are the program the producer described, whole; it is what this reader drew,
/// so writing it again changes no shape. A `/FontFile3` states no extent, and a decode stopping
/// at a length no entry states may have stopped inside the program: neither is answered here, and
/// the refusal stands.
///
/// What the decode stopped short in is the encoding's own framing — `F001u_3_7j`'s stream ends two
/// bytes into RFC 1950's Adler-32 after all 28 976 bytes its `/Length1` states — and it is the
/// framing alone that is written new: `/Length`, `/Filter` and `/DecodeParms` change together, and
/// every other key, the three lengths included, is the producer's.
fn written_whole(document: &Document, key: &str, at: ObjectId) -> Option<(ObjectId, Object)> {
    let Object::Stream(stream) = document.get(at) else {
        return None;
    };
    let decoded = document.decoded_stream_data_reported(&stream).ok()?;
    if !decoded.damage.is_some_and(Damage::stops_short) {
        return None;
    }
    let stated = |name: &str| {
        document
            .get_key(&stream.dict, name)
            .as_integral()
            .and_then(|length| usize::try_from(length).ok())
    };
    let extent = match key {
        "FontFile2" => stated("Length1")?,
        "FontFile" => stated("Length1")?
            .checked_add(stated("Length2")?)?
            .checked_add(stated("Length3")?)?,
        _ => return None,
    };
    if decoded.data.len() != extent {
        return None;
    }
    let encoded = flate_encode(&decoded.data, COMPRESSION_LEVEL)?;
    let mut dict = stream.dict.clone();
    dict.remove("DecodeParms");
    dict.insert(
        Name::new(&b"Filter"[..]),
        Object::Name(Name::new(&b"FlateDecode"[..])),
    );
    dict.insert(
        Name::new(&b"Length"[..]),
        Object::Integer(i64::try_from(encoded.len()).ok()?),
    );
    Some((
        at,
        Object::Stream(std::sync::Arc::new(Stream {
            dict,
            data: encoded.into(),
            decryption_failed: false,
        })),
    ))
}

/// A simple font as it reads with its cut program dropped: the descriptor written into the font
/// without §9.9's three keys, so that each reading of it loads the face a font naming no program
/// is drawn from.
fn program_dropped(document: &Document, used: &SelectedFont) -> SelectedFont {
    // The window's own copy (`pdf_font::without_program`), so the font read here is the font the
    // window draws a substitute for (`doc/adr/2870`).
    let dict = pdf_font::without_program(document, &used.dict).unwrap_or_else(|| {
        let mut dict = used.dict.clone();
        dict.insert(
            Name::new(&b"FontDescriptor"[..]),
            Object::Dictionary(Dictionary::new()),
        );
        dict
    });
    SelectedFont {
        dict,
        ..used.clone()
    }
}

/// Whether a rendered font's descriptor states no program at all.
fn needs_a_program(document: &Document, dict: &Dictionary) -> bool {
    let Some(holder) = descriptor_holder(document, dict) else {
        return false;
    };
    let Some(descriptor) = document
        .get_key(&holder, "FontDescriptor")
        .as_dict()
        .cloned()
    else {
        // A rendered font with no descriptor at all still fails the embedding requirement, and
        // is refused by name in [`embed_faces`] rather than passed over here.
        return true;
    };
    // **Resolved rather than counted**, which §7.3.7 makes the difference between a key and a
    // statement: "A dictionary entry whose value is null (see 7.3.9, "Null object") shall be
    // treated the same as if the entry does not exist", and §7.3.10 puts a dangling reference in
    // the same place. So `/FontFile3 19 0 R` where object 19 is null embeds no program, and this
    // is the corpus's `6-2-11-4-1-t01-fail-a` exactly.
    //
    // A program under a filter no reader of the standard decodes was never read, and the archive
    // leaves it out under `undecodable-stream` (`super::undecodable`, `doc/adr/2689`), so it is
    // no program here either. Where that loss is not granted the filter row refuses the document.
    ["FontFile", "FontFile2", "FontFile3"].iter().all(|key| {
        let program = descriptor.get(key).cloned().unwrap_or(Object::Null);
        document.resolve(&program).is_null()
            || super::undecodable::decodes_through_no_known_filter(document, &program)
    })
}

// One row of §9.9's Table 124 — a descriptor key, and the stream `/Subtype` that goes with it —
// as the validator reads it, so that the writer and the second verdict name the same rows.
pub(super) use pdf_archive::Table124Row as Table124;

/// Which of §9.9's keys this converter writes a program of its own under, in a dictionary of this
/// subtype.
///
/// **Table 124 decides it and this converter does not**: the rows are the validator's own
/// reading, `pdf_archive::table_124_rows`, asked of the bytes the writer is about to embed, so a
/// filing written here is one the output's second verdict admits. Where more than one row admits
/// the program the first is taken, which for a `glyf` program is `/FontFile2` before
/// `/FontFile3` `/OpenType`.
///
/// Two of the table's distinctions decide refusals here, and the reading names them. **`MMType1`
/// is in the `Type1C` row and not in the `OpenType` one**, so a multiple-master dictionary takes
/// a bare CFF and not a wrapped one. And **a `glyf` program has no row under a `Type1`
/// dictionary at all** — every key Table 124 opens to a `Type1` dictionary carries CFF — so a
/// face this program ships that happens to be `glyf`-based cannot go there whatever else is true
/// of it.
///
/// Every pairing the table does not state is `None`, which becomes a refusal naming the pairing
/// rather than a file the table does not admit (ADR 2327).
fn key_for(subtype: &str, program: &[u8]) -> Option<Table124> {
    pdf_archive::table_124_rows(subtype, program)?
        .first()
        .copied()
}

/// Which refusal a pairing Table 124 admits no row for earns, which is the pairing itself.
///
/// One case is worth naming apart from the rest, because it is the one an operator is most
/// likely to have walked into and the one a `--font` cannot fix by naming a different file of the
/// same face: **a `glyf`-based program under a `Type1` or `MMType1` dictionary**. Every key Table
/// 124 opens to those two carries Compact Font Format — `/FontFile` a Type 1 program, `/FontFile3`
/// `/Type1C` a bare CFF, `/FontFile3` `/OpenType` an sfnt carrying a `CFF ` table — so no
/// TrueType-flavoured face qualifies however complete it is, and the answer is a CFF-flavoured
/// face rather than another sfnt.
fn no_row(subtype: &str, format: Format, program: &[u8]) -> &'static str {
    let glyf = format == Format::Sfnt
        && pdf_font::embedding::sfnt_tables(program).is_some_and(|tables| tables.carries(b"glyf"));
    match subtype {
        "Type1" | "MMType1" if glyf => GLYF_UNDER_A_TYPE1_DICTIONARY,
        _ => NO_SHIPPED_FORMAT,
    }
}

/// The stream dictionary a `/FontFile3` needs, which §9.9's Table 125 makes `/Subtype` on.
///
/// Table 125 rather than Table 124: the key is the descriptor's and the subtype is the *stream
/// dictionary's*, which is what "Additional entries in an embedded font stream dictionary" lists.
/// Table 126 is §10.6.5's predefined spot functions and names nothing here.
fn subtype_dictionary(row: Table124) -> Option<Dictionary> {
    row.subtype.map(|subtype| {
        let mut dict = Dictionary::new();
        dict.insert(
            Name::new(&b"Subtype"[..]),
            Object::Name(Name::new(subtype.as_bytes())),
        );
        dict
    })
}

/// A font program as a stream, compressed, with the lengths §9.9's Table 125 requires.
///
/// `/Length1` is the program's own length before any filter, which Table 125 makes required of a
/// `/FontFile2`; a rewritten program is a different length from the one the producer wrote, so a
/// conversion that left the producer's number would be handing a reader a lie about its own
/// bytes. Every other key of the source's stream dictionary is carried, because a `/FontFile3`'s
/// `/Subtype` is one of them and losing it would leave a program no reader could classify.
pub(super) fn program_stream(
    from: Option<&Dictionary>,
    program: &[u8],
    length1: bool,
) -> Option<Object> {
    let mut dict = from.cloned().unwrap_or_default();
    dict.remove("Length1");
    dict.remove("Length2");
    dict.remove("Length3");
    if length1 {
        dict.insert(
            Name::new(&b"Length1"[..]),
            Object::Integer(i64::try_from(program.len()).ok()?),
        );
    }
    let data = flate_encode(program, COMPRESSION_LEVEL)?;
    dict.insert(
        Name::new(&b"Filter"[..]),
        Object::Name(Name::new(&b"FlateDecode"[..])),
    );
    dict.insert(
        Name::new(&b"Length"[..]),
        Object::Integer(i64::try_from(data.len()).ok()?),
    );
    dict.remove("DecodeParms");
    Some(Object::Stream(std::sync::Arc::new(Stream {
        dict,
        data: data.into(),
        decryption_failed: false,
    })))
}

/// Owner A550: a metric-modified Liberation face cannot retain its reserved identity.
fn renamed_modified(program: &[u8], format: Format) -> Result<Vec<u8>, Because> {
    pdf_font::fitted::renamed(program, format).map_err(|_| Because::NotBuiltYet(NOT_RENAMED))
}

/// A modified program renamed as its face's licence asks of a modified copy (ADR 5517).
///
/// A face of this machine's keeps none of its identity: its licence may reserve any of its names,
/// and no record it carries says which, so every identity record is this program's
/// ([`pdf_font::modified_name::own_as`], ADR 5493's construction), its style and legal records
/// kept. A face this program ships, its pack's or an operator's is renamed as A550 asks of a
/// modified Liberation face ([`renamed_modified`]).
fn renamed_modified_face(
    program: &[u8],
    format: Format,
    authority: FaceAuthority,
) -> Result<Vec<u8>, Because> {
    match authority {
        FaceAuthority::Machine => pdf_font::modified_name::own_as(program, format)
            .ok_or(Because::NotBuiltYet(MACHINE_FACE_NOT_RENAMED)),
        FaceAuthority::Shipped | FaceAuthority::Operator => renamed_modified(program, format),
    }
}

/// Why a modified copy of a machine's face is not written: its names could not be made this
/// program's own.
const MACHINE_FACE_NOT_RENAMED: &str = "the machine's face this viewer drew the font from would be written modified, and a modified copy keeps none of the names its licence may reserve, but its name table or its CFF table's names cannot be read or rewritten safely, so the program is not written";

/// Why a modified program is not written: its face's reserved name could not be taken out.
const NOT_RENAMED: &str = "a modified font's name table cannot be read or rewritten safely to remove Liberation's reserved font name, so the program is not written";

/// A composite font's one descendant `CIDFont`, which §9.7.6.2 makes the array's only entry.
pub(super) fn descendant(document: &Document, dict: &Dictionary) -> Option<Dictionary> {
    let array = document.get_key(dict, "DescendantFonts");
    let first = document.resolve(&array).as_array()?.first().cloned()?;
    document.resolve(&first).as_dict().cloned()
}

/// A dictionary's name-valued key as a string.
fn name_of(document: &Document, dict: &Dictionary, key: &str) -> Option<String> {
    document
        .get_key(dict, key)
        .as_name()
        .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
}

/// A selected font as a content stream's lookup finds it: its object, or for a direct entry its
/// dictionary as `Debug` prints it, which is how the ledger names one (`Ledger::select`).
fn selected(used: &SelectedFont) -> Outcome {
    used.id.map_or_else(
        || Outcome::Direct(format!("{:?}", Object::Dictionary(used.dict.clone()))),
        Outcome::Reference,
    )
}

/// A font of the file and the way its pages select it.
fn of_the_file(used: &SelectedFont) -> (&SelectedFont, Asked) {
    (used, Asked::Defined(selected(used)))
}

/// The font a refusal is about, as the pages that show it select it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Asked {
    /// One the file defines.
    Defined(Outcome),
    /// One of the standard fourteen a content stream names and no resource dictionary defines, by
    /// that name.
    Undefined(Vec<u8>),
}

impl Asked {
    /// Whether `selection` is of this font.
    fn is_selected_by(&self, selection: &pdf_model::content::ledger::Selection) -> bool {
        selection.category == "Font"
            && match self {
                Self::Defined(outcome) => selection.outcome == *outcome,
                Self::Undefined(name) => {
                    selection.outcome == Outcome::Missing && selection.name == *name
                }
            }
    }
}

/// The `/BaseFont` a font dictionary names, for a report that has to say what was asked for.
pub(super) fn base_font(document: &Document, dict: &Dictionary) -> String {
    name_of(document, dict, "BaseFont").unwrap_or_else(|| "an unnamed font".to_owned())
}

// ----------------------------------------------------------------------------------------------
// The refusals, each of which says which of the three kinds of *no* it is.
// ----------------------------------------------------------------------------------------------

/// Why nothing was restated: no failed requirement asked for it, or none of the fonts needed it.
const NO_PROGRAM_TO_RESTATE: &str = "no font in this document has an embedded program whose \
     stated advances this conversion had to restate";

/// Why no face was embedded.
const NO_FONT_TO_EMBED: &str = "no font a content stream renders in this document lacks an \
     embedded program";

/// Why a program whose decode stops short is not dropped where this reader draws it all the same
/// (`doc/adr/2636`), nor written whole again (`doc/adr/3256`).
const CUT_PROGRAM_DRAWN_WHOLE: &str = "a font a content stream renders has an embedded program \
     whose stream's data stops short of what its filter describes, so ISO 32000-2 section 9.9 \
     does not count it as embedded; but the part the file holds is a program this reader \
     loads and draws from, so dropping it for a substitute face would change the shapes this \
     viewer shows, and the stream states no length of the program that the part reaches exactly \
     (Table 125's Length1, or Length1 to Length3), so writing it whole again could state a program \
     the file does not hold";

/// Why a program this tree cannot decode is not restated.
const PROGRAM_NOT_DECODED: &str = "the embedded font program whose advances would have to be \
     restated could not be decoded from its stream, so there are no bytes to restate";

/// Why a program another font shares is not restated where restating it in place would break
/// that font and no copy can be written.
const SHARED_PROGRAM_NOT_COPIED: &str = "this font's embedded program is shared with another \
     font whose widths agree with it as it is, so restating it in place would make that font's \
     widths disagree instead, and the copy this font would be given cannot be made: the \
     dictionary naming its descriptor is not an indirect object, the descriptor does not name \
     the program under FontFile2 or FontFile3, or no object number is free for the copy";

/// Why a Type 1 or bare CFF program whose advances are stated somewhere unreachable is not
/// restated.
const PROGRAM_NOT_RESTATABLE: &str = "this font's embedded program states a glyph's advance \
     somewhere this converter does not rewrite — a Type 1 charstring that does not open with \
     hsbw or sbw over plain numbers or whose stream does not state the lengths of its sections, \
     or a CFF charstring whose width is inside a subroutine that is reached in a way \
     pdf_font::restate does not follow. The alternative is restating /Widths to match the \
     program, and doc/pdf-a-conversion-limits.md section 4.9 calls that one never: /Widths is \
     what positions the glyphs, so it is the one change that would move every line of the page";

/// The refusal for a program in `format` whose advances cannot be restated: an sfnt's sentence
/// is its own (ADR 3642).
fn not_restatable(format: Format) -> Because {
    Because::NotBuiltYet(match format {
        Format::Sfnt => SFNT_NOT_RESTATABLE,
        _ => PROGRAM_NOT_RESTATABLE,
    })
}

/// Why a TrueType or OpenType program whose advances cannot be restated is not restated.
const SFNT_NOT_RESTATABLE: &str = "this font's embedded TrueType or OpenType program cannot have \
     its advances restated: its hhea, maxp or hmtx does not state an advance for every glyph it \
     holds, a glyph whose side bearing hmtx omits has no box in glyf to take it from, the \
     restated program does not draw every glyph as the original did, or an OpenType program's \
     CFF charstring states its width inside a subroutine reached in a way pdf_font::restate does \
     not follow. The alternative is restating /Widths to match the program, and \
     doc/pdf-a-conversion-limits.md section 4.9 calls that one never: /Widths is what positions \
     the glyphs, so it is the one change that would move every line of the page";

/// Why a program that will not compress into a stream is not written.
const PROGRAM_NOT_ENCODED: &str = "the font program this conversion built is longer than a \
     stream's /Length can state";

/// Why a program whose vertical advances are stated where this does not rewrite is not restated.
const VERTICAL_NOT_RESTATABLE: &str = "this font's embedded program states the advance height \
     this conversion would have to restate somewhere it cannot be overwritten in place — a bare \
     CFF program, which carries no vmtx at all, or a glyph in the tail of a vmtx whose advance \
     the table states only by inheritance from the last of its long vertical metrics. Giving \
     that glyph an advance of its own means lengthening the table, which would restate every \
     other glyph in the tail at the same time and none of those was asked for. The alternative \
     is restating /DW2 and /W2 to match the program, and ISO 32000-2 §9.9.1 forbids it outright: \
     a PDF processor shall never use vhea and vmtx, so a dictionary rewritten to agree with them \
     would move every glyph on a vertical line on the authority of a table no reader may read";

/// Why a restatement that did not land where it said it would is withdrawn.
const RESTATEMENT_NOT_PROVED: &str = "the font program this conversion restated does not read \
     back stating the advance it was given for every glyph named, so the rewrite is withdrawn \
     rather than written: a program that missed a site would leave the document failing the \
     requirement it was converted for, and saying nothing about it";

/// Why a document whose dictionary asks two widths of one glyph is refused.
const TWO_WIDTHS_FOR_ONE_GLYPH: &str = "two of this font's codes reach the same glyph and its \
     dictionary states different widths for them. A font program states one advance per glyph, \
     so no rewrite of this program can satisfy both, and restating /Widths is no remedy, because \
     it is what positions the glyphs (doc/pdf-a-conversion-limits.md section 4.9)";

/// Why a document whose dictionary asks two vertical displacements of one glyph is refused.
const TWO_HEIGHTS_FOR_ONE_GLYPH: &str = "two of this font's codes reach the same glyph and its \
     DW2 or W2 entries displace them differently going down the page. A font program states one \
     advance height per glyph, so no rewrite of this program can satisfy both, and restating DW2 \
     and W2 is no remedy, because ISO 32000-2 §9.7.4.3 makes them what positions a glyph on a \
     vertical line";

/// Why a composite font nobody supplied a program for is not given a substitute.
const COMPOSITE_NOT_SUBSTITUTED: &str = "this document renders a composite font it does not \
     embed, and no program was named for it. ISO 32000-2 §9.7.4.2 makes a CID an index into the \
     glyphs of the font that defined it, so a code of this font names a glyph of a program that \
     is not here and names nothing in any other face — a substitute could be given the right \
     shapes only by deciding which character each code was for, which is the evidence the file \
     never carried. doc/pdf-a-conversion-limits.md section 2.1 is the reading. Supplying the \
     producer's own program resolves it, because its CIDs then index the glyphs they were \
     written for: --font <base-font>=<path> naming either this font's BaseFont or its descendant \
     CIDFont's writes the program into the descendant's own descriptor, against §9.7.4.3's /W \
     and /DW";

/// Why a font whose `/FontDescriptor` is no dictionary is not given a substitute.
const DESCRIPTOR_NOT_A_DICTIONARY: &str = "this rendered font states a FontDescriptor that is not \
     a dictionary, and ISO 32000-2 \u{a7}9.6.2.1's Table 109 makes the entry a font descriptor \
     dictionary; a program is embedded by writing it into a copy of that dictionary, so there is \
     no descriptor here to write it beside";

/// Why no face covers a document's characters.
const NO_SHIPPED_FACE_COVERS_IT: &str = "this document renders a font it does not embed, and no \
     face this program ships has a glyph for every code it shows - neither the face compiled in \
     nor, where the font is a serif or an upright fixed-pitch one and the Latin-Greek-Cyrillic \
     pack is installed (doc/lgc-pack.md), that pack's face. doc/questions/A47 is explicit \
     that where no shipped face covers a document's characters the answer is to refuse rather \
     than guess: embedding a face that draws nothing for those codes would reference the .notdef \
     glyph, which ISO 19005-2 section 6.2.11.8 and ISO 19005-4 section 6.2.10.9 forbid outright. \
     Naming the face with --font <base-font>=<path> resolves it: ISO 19005-2 section 6.2.11.4.1 \
     admits only a program that may lawfully be embedded for unlimited, universal rendering, \
     which ISO 32000-2 \u{a7}9.9.1 makes a fact about a licence that only you can state";

/// Why a pack face whose bytes are not the builder's is not embedded.
const LGC_PACK_NOT_THIS_PACK: &str = "this document renders a font it does not embed and shows a \
     code the face this program ships has no glyph for, and the Latin-Greek-Cyrillic pack's file \
     for the face it asks is not the program tools/lgc-pack.py writes: its SHA-256 is not the one \
     this program carries, so it is refused as not this pack rather than embedded (doc/lgc-pack.md)";

/// Why a pack face that does not read is not embedded.
const LGC_PACK_FACE_NOT_READ: &str = "this document renders a font it does not embed and shows a \
     code the face this program ships has no glyph for, and the Latin-Greek-Cyrillic pack's face \
     for it could not be read as the bare Compact Font Format program ISO 32000-2 \u{a7}9.9's \
     Table 124 admits under a Type1 font dictionary";

/// Why a program the operator named is not embedded.
const SUPPLIED_FACE_NOT_READ: &str = "the font program named with --font for this document's \
     BaseFont could not be read as either of the two formats ISO 32000-2 \u{a7}9.9's Table 124 \
     admits under a simple font dictionary - an sfnt (TrueType or OpenType) or a bare Compact \
     Font Format program - or its glyphs could not be matched to the codes this document's own \
     Encoding names. A font collection (ttcf) is refused for the same reason \u{a7}9.9.1 gives \
     for CFF: an embedded font file shall consist of exactly one font";

/// Why a face the operator named that does not cover the document's codes is not embedded.
const NO_MACHINE_FACE_COVERS_IT: &str = "the machine's face this viewer drew a font from has no \
     glyph, by the route a reader of the embedded font takes, for every code the document shows; \
     embedding it would reference the .notdef glyph for the rest, which ISO 19005-2 section \
     6.2.11.8 and ISO 19005-4 section 6.2.10.9 forbid (doc/adr/2773)";
const MACHINE_FACE_NOT_READ: &str = "the machine's face this viewer drew a font from could not be \
     read again as a program whose glyphs match the codes this document's own encoding names, so \
     it is not embedded in place of the face it stands for (doc/adr/2773)";
const NO_SUPPLIED_FACE_COVERS_IT: &str = "the font program named with --font has no glyph for \
     every code this document shows. Embedding it would reference the .notdef glyph for the \
     rest, which ISO 19005-2 section 6.2.11.8 and ISO 19005-4 section 6.2.10.9 forbid outright, \
     so the face is not embedded rather than embedded with holes in it. Naming a face with the \
     document's whole repertoire resolves it";

/// Why a face of the wrong format for the dictionary is not embedded.
const NO_SHIPPED_FORMAT: &str = "the face this conversion would embed is not in a format ISO \
     32000-2 §9.9's Table 124 admits under this font dictionary's own Subtype. Every pairing the \
     table states is written here — a glyf-based sfnt into a /FontFile2 under a TrueType or \
     CIDFontType2 dictionary, a bare Compact Font Format program into a /FontFile3 with Subtype \
     Type1C under a Type1 or MMType1 one and with Subtype CIDFontType0C under a CIDFontType0 \
     one, and an sfnt carrying a CFF table and a cmap into a /FontFile3 with Subtype OpenType \
     under a Type1 or CIDFontType0 one — and this program and this dictionary are none of them. \
     Naming a program of the format the table admits with --font <base-font>=<path> resolves it";

/// Why a `glyf`-based face is not embedded under a `Type1` or `MMType1` dictionary.
const GLYF_UNDER_A_TYPE1_DICTIONARY: &str = "this document states a Type1 or MMType1 font \
     dictionary, and the face that would be embedded into it is a TrueType-flavoured sfnt — one \
     carrying a glyf table. ISO 32000-2 §9.9's Table 124 opens three keys to those two \
     dictionaries and all three carry Compact Font Format: /FontFile a Type 1 program, \
     /FontFile3 with Subtype Type1C a bare CFF, and /FontFile3 with Subtype OpenType an sfnt \
     whose CFF table has a Top DICT without CIDFont operators. A glyf-based face is admitted by \
     none of them, however complete it is, so naming a different file of the same face does not \
     resolve it — naming a CFF-flavoured one with --font <base-font>=<path> does";

/// Why a face whose advances cannot be restated is not embedded.
const FACE_NOT_RESTATABLE: &str = "the face this program ships would have to have its advances \
     restated to the widths this file states, and one of the glyphs it shows states its advance \
     in a place pdf_font::restate does not rewrite";

/// [`FACE_NOT_RESTATABLE`] for the machine's face the viewer drew (`doc/adr/2773`).
const MACHINE_FACE_NOT_RESTATABLE: &str = "the machine's face this viewer drew the font from \
     would have to have its advances restated to the widths this file states, as ISO 19005-2 \
     section 6.2.11.5 asks, and one of its glyphs states its advance in a place pdf_font::restate \
     does not rewrite (doc/adr/2773)";

/// Why a font this reader cannot load is not given a substitute.
const FONT_NOT_READ: &str = "embedding a face means knowing which of its glyphs each code the \
     page shows selects, and this font's own encoding could not be read";

/// Why a composite code reaching this path is refused.
const NOT_A_SIMPLE_CODE: &str = "this font's dictionary states a simple font's subtype and its \
     content streams show a code wider than the one byte ISO 32000-2 §9.10.3 gives one, so which \
     glyph of a face the code selects is not a question this converter can answer";

/// Why an object number could not be found for a font program.
const NO_SPARE_OBJECT: &str = "no unused object number could be found for the font program this \
     conversion would embed";

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use pdf_archive::survey::{Replacement, SelectedFont};
    use pdf_font::LoadedFont;
    use pdf_syntax::object::{Dictionary, ObjectId};
    use pdf_syntax::{Document, Limits};

    use super::{Face, SHOWN_NOT_ALL_ASKED, SHOWN_NOT_ALL_READ, Table124};
    use crate::decision::Because;

    /// A one-page file whose object 3 is `font`, and that font's dictionary.
    pub(super) fn one_font(font: &str) -> (Document, Dictionary) {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
            font,
        ];
        let mut bytes = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            offsets.push(bytes.len());
            bytes.extend_from_slice(
                format!("{} 0 obj\n{object}\nendobj\n", index.saturating_add(1)).as_bytes(),
            );
        }
        let xref = bytes.len();
        bytes.extend_from_slice(b"xref\n0 4\n0000000000 65535 f \n");
        for offset in offsets {
            bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        bytes.extend_from_slice(
            format!("trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
        );
        let document = Document::open_with_limits(bytes, Limits::DEFAULT).expect("it opens");
        let dict = document
            .get(ObjectId::new(3, 0))
            .as_dict()
            .cloned()
            .expect("object 3 is a dictionary");
        (document, dict)
    }

    /// The survey's record of `dict` showing `text`, the record whole or a prefix.
    pub(super) fn showing(dict: &Dictionary, text: &[u8], complete: bool) -> SelectedFont {
        SelectedFont {
            dict: dict.clone(),
            id: Some(ObjectId::new(3, 0)),
            page: 0,
            name: "F1".to_owned(),
            rendered: true,
            shown: BTreeMap::from([(text.to_vec(), Replacement::default())]),
            shown_complete: complete,
        }
    }

    /// ISO 19005-2 section 6.2.11.4.1: the Latin-Greek-Cyrillic pack's subset is cut to the
    /// glyphs the survey saw, so a font whose shown strings the survey kept only part of is
    /// refused before anything is cut (`doc/adr/5625`).
    #[test]
    fn the_pack_faces_subset_is_not_cut_from_part_of_what_was_shown() {
        let (document, dict) = one_font(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /FirstChar 65 \
                      /LastChar 65 /Widths [667] >>",
        );
        let font = LoadedFont::metrics_only(&document, &dict, "F1").expect("its metrics read");
        let row = Table124 {
            key: "FontFile3",
            subtype: Some("Type1C"),
        };
        let subset = super::described::pack_face_subset(
            &document,
            &showing(&dict, b"A", false),
            &font,
            (&Dictionary::new(), &Dictionary::new()),
            row,
            (b"", &font),
        );
        assert_eq!(
            subset.map(|subset| subset.is_some()),
            Err(Because::NotBuiltYet(SHOWN_NOT_ALL_READ))
        );
    }

    /// ISO 19005-2 sections 6.2.11.5 and 6.2.11.8: the whole shipped face is asked for a glyph
    /// and a width of each code the survey saw, so a font whose shown strings it kept only part
    /// of is refused, and the same font with all of them read is answered (`doc/adr/5645`).
    #[test]
    fn the_whole_face_is_not_asked_about_part_of_what_was_shown() {
        let (document, dict) = one_font(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /FirstChar 65 \
                      /LastChar 65 /Widths [667] >>",
        );
        let font = LoadedFont::metrics_only(&document, &dict, "F1").expect("its metrics read");
        let face = Face::Shipped(
            pdf_font::standard::shipped_face(&document, &dict, "F1").expect("Helvetica is shipped"),
        );
        let asked = |complete| {
            super::face_widths(&font, &face, &showing(&dict, b"A", complete), (&[], false))
        };
        assert_eq!(
            asked(false).err(),
            Some(Because::NotBuiltYet(SHOWN_NOT_ALL_ASKED))
        );
        assert!(asked(true).is_ok());
    }

    /// ISO 19005-2 section 6.2.11.5: the file's own program is compared with the dictionary's
    /// widths and vertical advances over the codes the survey saw, so a prefix is refused rather
    /// than compared (`doc/adr/5645`).
    #[test]
    fn the_files_own_program_is_not_compared_over_part_of_what_was_shown() {
        let (document, dict) = one_font(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /FirstChar 65 \
                      /LastChar 65 /Widths [667] >>",
        );
        let font = LoadedFont::metrics_only(&document, &dict, "F1").expect("its metrics read");
        let refused = Some(Because::NotBuiltYet(SHOWN_NOT_ALL_ASKED));
        let prefix = showing(&dict, b"A", false);
        assert_eq!(super::shown_widths(&font, &prefix, &[]).err(), refused);
        assert_eq!(super::shown_heights(&font, &prefix).err(), refused);
        let whole = showing(&dict, b"A", true);
        assert!(super::shown_widths(&font, &whole, &[]).is_ok());
        assert!(super::shown_heights(&font, &whole).is_ok());
    }

    /// A font whose written route reaches other glyphs than the window drew stands only beside the
    /// `cmap` restatement prepared for it (`doc/adr/6685`).
    #[test]
    fn a_font_owed_its_route_stands_only_beside_its_restatement() {
        let font = ObjectId::new(6, 0);
        let owing = || {
            let mut substitutes = super::Substitutes::default();
            substitutes.owed_route.insert(font);
            Ok(substitutes)
        };
        let refused = |restated: &Result<super::CmapRestated, Because>| {
            super::owed_routes_restated(owing(), restated).err()
        };
        let not_asked = Err(Because::NotBuiltYet("not asked"));
        assert_eq!(
            refused(&not_asked),
            Some(Because::NotBuiltYet(super::ROUTE_NOT_RESTATED))
        );
        let mut other = super::CmapRestated::default();
        other
            .descriptors
            .insert(ObjectId::new(9, 0), ObjectId::new(10, 0));
        assert_eq!(
            refused(&Ok(other)),
            Some(Because::NotBuiltYet(super::ROUTE_NOT_RESTATED))
        );
        let mut carried = super::CmapRestated::default();
        carried.descriptors.insert(font, ObjectId::new(10, 0));
        assert_eq!(refused(&Ok(carried)), None);
        assert!(
            super::owed_routes_restated(Ok(super::Substitutes::default()), &not_asked).is_ok(),
            "a substitution owing nothing needs no restatement"
        );
    }

    /// A string shows a code as often as its text has the letter, and the face answers a code the
    /// same way every time, so what the face is asked is the distinct codes.
    #[test]
    fn a_face_is_asked_once_for_each_code_however_often_it_is_shown() {
        let widths = "600 ".repeat(26);
        let (document, dict) = one_font(&format!(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Courier /FirstChar 65 /LastChar 90 \
             /Widths [{widths}] >>"
        ));
        let font = LoadedFont::metrics_only(&document, &dict, "F1").expect("its metrics read");
        let face = Face::Shipped(
            pdf_font::standard::shipped_face(&document, &dict, "F1").expect("Courier is shipped"),
        );
        let mut used = showing(&dict, b"A", true);
        for first in b'A'..=b'Z' {
            for second in b'A'..=b'Z' {
                used.shown
                    .insert(vec![first, second, first], Replacement::default());
            }
        }
        let (found, asked) = crate::counted::during(crate::counted::Work::AdvanceAsked, || {
            super::face_widths(&font, &face, &used, (&[], false))
        });
        assert_eq!(found.expect("Courier has them").widths.len(), 26);
        assert_eq!(asked, 26);
    }
}
