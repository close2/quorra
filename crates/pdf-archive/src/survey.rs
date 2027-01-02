//! One walk of a document's content, answering the questions several requirements share.
//!
//! # Why one walk rather than several
//!
//! A handful of ISO 19005 requirements are not about a dictionary at all. They are about what a
//! page's content *does*: which font a text-showing operator ran with, which colour space was in
//! force when a colour was set, whether anything on the page was involved in a transparency
//! operation. Every one of those needs the same traversal — every page's `/Contents`, the form
//! `XObject`s it invokes, the patterns it paints with, the glyph procedures of the Type 3 fonts
//! it selects, and the appearance streams of its annotations — carrying the same two pieces of
//! context: the resource dictionary in force, and the graphics state.
//!
//! So the traversal is written once, here, and the requirements read its product. The
//! alternative — a walk per rule — would have each rule re-deriving the resource dictionary in
//! force, and the rules would drift apart in exactly the place they must agree.
//!
//! # What is walked, and what is deliberately not
//!
//! Walked: each page's content streams; the form `XObject`s reached through `Do`; the tiling
//! patterns selected through `scn`/`SCN`; the glyph procedures of a Type 3 font a show operator
//! ran with; the appearance streams under a page annotation's `/AP`; and the transparency group of
//! a soft mask a `gs` sets, which §11.6.5.1 makes a form `XObject` and whose colours ISO 19005-2
//! and ISO 19005-4 section 6.2.4.3 exempt nowhere (ADR 2263). And one entry that is not content: a
//! page 3D annotation's stream naming `DeviceRGB` as its `ColorSpace`, which ISO 32000-2's erratum
//! #18 has the page's `DefaultRGB` stand in for (ADR 6486).
//!
//! Not walked: the image an `SMask` entry names, and the content of a shading's function. A colour
//! reached only through one of those is not reported, which is this crate's standing direction of
//! error — **under-report rather than mis-report**, because a requirement that invents a failure
//! tells a user their conforming file does not conform.
//!
//! The soft-mask image is the one of the two the standard has since answered, and a round that
//! widens the walk to it has to bring the answer along: `TechNote 0010` A026 resolves that
//! `DeviceGray` as the `ColorSpace` of a soft-mask image dictionary needs neither a default space
//! nor an output intent, so reaching one without exempting it would turn today's silence into a
//! false failure. `crate::table::graphics`'s `device_gray_under_part_two` carries the reading.
//!
//! # Two clause numbers this file uses that the two base standards disagree about
//!
//! Every `§` here is an ISO 32000-2 number, and this walk serves rows that bind a **PDF/A-2**
//! target, whose base standard is ISO 32000-1:2008. Two of the numbers below resolve in that
//! edition to a different subclause, which is worse than not resolving at all:
//!
//! - **§14.7.5.4**, *finding structure elements from content items* — the `/MCID` route this
//!   file walks for `/ActualText` — is **14.7.4.4** in ISO 32000-1:2008, whose own 14.7.5.4 is
//!   *User properties*.
//! - **§9.6.4**, *Type 3 fonts*, is **9.6.5** there, whose own 9.6.4 is *Font subsets*.
//!
//! `crate::table::fonts`'s module comment carries the whole of clause 9.6's mapping and why it
//! shifted, and `crate::editions` holds every shift the crate cites in one table, under a test.
//! Everything else this file cites agrees in both editions, with one exception that is
//! not an error: **§Q.2 has no counterpart in ISO 32000-1:2008 at all**, which is precisely why
//! ISO 19005-2 states the transparency method in an Annex A of its own and why
//! `graphics/transparency-determined-by-the-parts-own-method` cites that annex rather than this
//! one (ADR 0972).
//!
//! # What it costs, and where the fix landed
//!
//! **A survey is one pass over the document's content, and it used to be walked once per
//! requirement that read one.** `examples/survey_cost` measured that: ISO 32000-2's own
//! specification — 1 023 pages, 8 029 592 content-stream tokens — cost 574 ms to read the tokens
//! of and 1.0 s to survey, and a whole PDF/A-4 report over it took 19 s because thirteen of its
//! requirements each asked for a survey of their own.
//!
//! **That fix has been made, and it is [`crate::Examination`]**: a predicate is handed the
//! examination rather than the document, and the survey is an `OnceCell` on it, so a report
//! walks the content once however many of its requirements read it. `examples/cost` prints the
//! survey as its own line for that reason. Caching on the document instead was considered and
//! rejected: a `&Document` has no identity a cache can key on that a later document cannot
//! reuse, and a validator that answers about the wrong file is worse than a slow one.
//!
//! What *is* still done here is to keep the pass itself honest. Observations are deduplicated
//! as they are made — the same specification selects a device colour space 317 127 times and
//! says 2 565 distinct things by doing so, because [`Where`] names a page rather than an
//! operator — and
//! §8.6.5.6's defaults are resolved once per content stream rather than once per colour operator,
//! since the resource dictionary in force cannot change within one.
//!
//! # What the marked-content stack costs, and what it bought
//!
//! [`Survey::of`] carries §14.6.1's open sequences on a stack, reads each `BDC` operand as
//! §14.6.2's property list, and records against every string a text-showing operator drew what
//! stood between it and §14.9.4's replacement text ([`Replacement`]). That is the one thing here
//! that reads a construction the walk used to step over, so it was measured with
//! `examples/cost` on ISO 32000-2's own specification — 1 023 pages and 8 029 592
//! content-stream tokens.
//!
//! **About 6%, and the ratio is what to trust rather than either figure.** Back to back in one
//! sitting, fastest of five runs each, the survey went from 547 ms to 580 ms; the same
//! comparison earlier the same day, on a quieter machine and fastest of three, put it at 521 ms
//! and 596 ms. The spread between sittings is twice the difference either measured, which is
//! the honest thing to write down rather than the one number that flattered the change.
//!
//! The 6% divides in half, measured by taking each side out on the quieter machine: about
//! 36 ms of the 75 was building the property lists
//! (`pdf_model::content::reader::inline_dictionary`, which is the interpreter's own reader of
//! that construction rather than a second one), and about 40 ms was the walk reading the
//! operands *inside* them for ISO 19005-2 section 6.1.13's limits — which the token walk used
//! to see for itself and would otherwise have stopped seeing. Neither half is optional: the
//! first is the only route to a `BDC` property list, and dropping the second would have
//! narrowed one rule silently while widening another.
//!
//! What it bought: the three corpus documents this crate had been missing under
//! ISO 19005-2 section 6.2.11.7.3 and section 6.7.4, and — because the property list is now
//! read rather than guessed at — an `/ActualText` value that is no longer paired with its name
//! by adjacency alone.
//!
//! # What the three per-token measurements cost, and what they bought
//!
//! [`ContentLiterals`], [`Survey::deepest_graphics_state_nesting`],
//! [`Survey::unlisted_operators`] and [`Survey::inline_actual_texts`] are the only things here
//! that touch *every* token rather than every observation, so they were measured before and after
//! with `examples/cost` on ISO 32000-2's own specification — 1 023 pages and 8 029 592
//! content-stream tokens, the largest document this tree holds. **The fastest of ten runs was
//! 640 ms before and 643 ms after**, so what they add — five comparisons on each operand and
//! thirty-nine more arms on a `match` the walk already ran — is below what this instrument can
//! resolve on this machine. It is not free; it is smaller than the run-to-run spread, which is
//! the honest thing to record rather than a figure the noise would have invented either way.
//!
//! What it bought, and this is the part worth reading twice:
//!
//! - Three rows that were `Unchecked` — ISO 19005-2 section 6.1.13's limits on the values written
//!   *inside* a content stream, its `q`/`Q` nesting limit, and section 6.2.2's ban on an operator
//!   the base standard does not define — and eleven corpus documents this crate had been missing.
//!   The three predicates that read them cost 40 ns, 360 ns and 500 ns on that same document,
//!   because all the work is here and none of it is repeated.
//! - **A requirement that had been decoding these streams a second time stopped.**
//!   `fonts/actual-text-states-no-private-use` needs ISO 32000-2 §14.9.4's entry where a producer
//!   wrote it into a `BDC` operator's operands, which is no object; it was decoding and lexing
//!   every content stream again to find one, at 118 ms on top of its object walk, and was the
//!   dearest single requirement in a whole part 4 report. Reading the two fields here instead
//!   took it to 44 ms and out of the ten dearest altogether.
//!
//! That second one is the pattern to reach for. **A rule that decodes a content stream is a rule
//! that should be reading this file**, and the arithmetic is one-sided: a field costs one pass a
//! few nanoseconds a token, and a second walk costs a whole pass per requirement that wants one.
//!
//! # The bounds, and why they are here
//!
//! A content stream is untrusted input. Three bounds keep a hostile document from turning this
//! walk into an unbounded one: a token budget, a form nesting depth, and a cap on how many
//! streams one walk opens. Reaching any of them stops the walk, and reaching these or any other
//! bound of this module is recorded on the document as a cut, so that a report says it did not
//! read the file whole rather than calling every row over the unread part met (ADR 9583).
//!
//! # Where the walk's concerns live
//!
//! This file keeps [`Survey`], the observation types a requirement reads, the walk's state
//! (`Walk`, `State`, `Context`) and the tests. The walk's methods are one module per concern
//! under `survey/`: `pages` (a page, its group, its annotations), `operators` (the stream loop),
//! `fonts`, `xobjects` (forms, images, nested streams), `begun` (which starts of a nested stream
//! are the same), `graphics_state`, `colour_spaces`,
//! `painting`, `patterns`, `records` (an observation recorded once), `literals` (values inside
//! the stream) and `marked_content`. ADR 2176 gives the cut.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use pdf_model::Pages;
use pdf_model::content::grammar::Spaces;
use pdf_model::content::ledger::Ledger;
use pdf_model::content::reader::{ContentReader, PartLexing};
use pdf_syntax::{Cut, Dictionary, Document, Name, Object, ObjectId, Site, Stream, Token};

use crate::finding::Where;
use crate::repairs;

mod begun;
mod colour_spaces;
mod fonts;
pub use fonts::standard_font_definition;
mod graphics_state;
mod literals;
mod marked_content;
mod operators;
mod pages;
mod painting;
mod patterns;
mod records;
mod xobjects;

/// How many content-stream tokens one document's walk may read.
///
/// `examples/token_window_census` counted 225 775 555 content-stream tokens across 39 976
/// documents, so this is four orders of magnitude above what an ordinary document costs and is
/// here to stop a hostile one, not a large one. Reaching it, or any bound below, is recorded as
/// a cut ([`Walk::cut`]).
const TOKEN_BUDGET: u64 = 20_000_000;

/// How many bytes of a content stream cost its walk what one token does.
///
/// A stream is walked once in each state it is begun in, and one that is almost all white space
/// states few tokens however long it is: charged by the token alone, a megabyte of spaces invoked
/// under twenty thousand marked-content identifiers cost 181 thousand million instructions, nine a
/// byte, and no bound saw them. A page's own content is walked once for each page naming it, so it
/// is charged alike. Charged for its length as well, the whole budget is at most 640 MB of any
/// content (ADR 9583, ADR 9659).
const BYTES_PER_TOKEN: usize = 32;

/// How deep a chain of form `XObject`s, patterns and glyph procedures is followed: as deep as
/// this project's interpreter draws one (`pdf_model::content`'s `MAX_FORM_DEPTH`), so that no
/// stream the reader paints is one the survey passes over.
const MAX_FORM_DEPTH: u32 = 64;

/// How many nested content streams one document's walk may open.
///
/// A stream is counted each time it is walked: once a page, and again on a page that begins it in
/// a state its walk can tell from an earlier one ([`Walk::visited`]). So the count grows with the
/// pages of an ordinary file — a Type 3 font of sixty glyphs shown on seventy pages is over four
/// thousand walks — and the figure is what ISO 32000-2's own 1 023 pages would come to with over
/// a hundred nested streams on each (ADR 9583).
const MAX_STREAMS: usize = 1 << 17;

/// How deep a `q` stack is kept. ISO 19005-2 section 6.1.13 limits a conforming file to 28.
const MAX_NESTING: usize = 512;

/// How deep a colour space array may nest before [`classify`] gives up.
const MAX_SPACE_DEPTH: usize = 16;

/// How many bytes of distinct shown strings one survey keeps, across every font in it.
///
/// [`SelectedFont::shown`] is what the two rules about a *code* rest on — ISO 19005-2 section
/// 6.2.11.8 and section 6.2.11.4.1, and their part 4 numbers — and it is the one thing this walk
/// keeps that a document can make large honestly rather than only maliciously. So it is bounded in
/// bytes, and a font whose strings did not fit says so ([`SelectedFont::shown_complete`]) and is
/// recorded as a cut: a rule that asked "does any code reach `.notdef`" of half a page's text
/// may answer *yes*, and its silence is no answer about the page.
///
/// Four mebibytes is two orders of magnitude above what an ordinary document's *distinct*
/// strings come to — they are deduplicated, and a page of prose repeats itself heavily — and it
/// is a fixed ceiling rather than a per-font one so that no count of fonts can multiply it.
///
/// **What keeping them costs**, measured with `examples/cost` on ISO 32000-2's own specification
/// — 1 023 pages, 8 029 592 content-stream tokens, and the largest document this tree holds: the
/// survey goes from about 480 ms to about 660 ms, which is 5% of that document's whole PDF/A-4
/// report. It is a ceiling that file reaches, so its later fonts are marked incomplete and the
/// two rules that need every code stay silent about them — which is the bound doing its job
/// rather than failing at it.
const SHOWN_BUDGET: usize = 4 << 20;

/// How many bytes of distinct `/ActualText` strings one survey keeps.
///
/// ISO 32000-2 §14.9.4's entry is a text string a producer writes, so it is the second thing
/// here a document can make large honestly rather than only maliciously. An entry that does not
/// fit is **dropped whole rather than truncated**, and that is the point of the bound rather
/// than an implementation detail: a text string is UTF-16BE, and half of one can split a
/// surrogate pair into a character the file never states — which the rule that reads these would
/// then report as a private-use character. Under-reporting is this crate's direction of error;
/// inventing a code point is not.
///
/// A quarter of [`SHOWN_BUDGET`], because these are entries a producer writes by hand where
/// those are every string a page draws.
const ACTUAL_TEXT_BUDGET: usize = 1 << 20;

/// How deep a dictionary a content stream wrote inline is read for its operands.
///
/// `pdf_model::content::reader::inline_dictionary` bounds what it *builds*; this bounds what
/// this walk then reads out of it, and the two are separate numbers because they answer to
/// separate callers.
const MAX_INLINE_DEPTH: u32 = 8;

/// How many marked-content sequences one walk keeps open at once.
///
/// §14.6.1 makes `BMC`/`BDC` … `EMC` nest, and a hostile stream can open them and never close
/// one. A sequence opened past this is not followed: the text it encloses is taken as covered by
/// replacement text, and the bound is recorded as a cut, so the rule that reads the coverage is
/// not reported met over it (ADR 9583).
const MAX_MARK_DEPTH: usize = 64;

/// How many marked-content identifiers one shown string keeps.
///
/// Each identifier kept is one showing, and one showing no replacement text covers is a failure
/// whatever the others had, so a prefix can fail a file and cannot pass it. A string shown under
/// more sequences than this therefore records [`Replacement::elided`], which the rule reading the
/// list turns into a cut where the prefix shows nothing ([`identifiers_dropped`]).
const MAX_IDENTIFIERS: usize = 8;

/// How many *distinct* observations of one kind a survey keeps.
///
/// The lists below are deduplicated, so a page that sets `DeviceRGB` ten thousand times under
/// one resource dictionary contributes one entry — which is all a report can point at, since
/// [`Where`] names a page and not an operator. This cap is the second bound, for a document
/// that manufactures distinct observations rather than repeated ones. ISO 32000-2 has 1 023
/// pages and 1 018 transparency groups, so it is two orders of magnitude above a large
/// document's honest need.
const MAX_OBSERVATIONS: usize = 100_000;

/// One of ISO 32000-2 §8.6.4's three device colour spaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeviceFamily {
    /// `DeviceGray`, one component.
    Gray,
    /// `DeviceRGB`, three components.
    Rgb,
    /// `DeviceCMYK`, four components.
    Cmyk,
}

impl DeviceFamily {
    /// The name a report prints for this family.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Gray => "DeviceGray",
            Self::Rgb => "DeviceRGB",
            Self::Cmyk => "DeviceCMYK",
        }
    }

    /// The `/DefaultGray`, `/DefaultRGB` or `/DefaultCMYK` key §8.6.5.6 pairs with this family.
    #[must_use]
    pub const fn default_key(self) -> &'static str {
        match self {
            Self::Gray => "DefaultGray",
            Self::Rgb => "DefaultRGB",
            Self::Cmyk => "DefaultCMYK",
        }
    }

    /// Where this family sits in a fixed array of three, for the defaults a context carries.
    const fn index(self) -> usize {
        match self {
            Self::Gray => 0,
            Self::Rgb => 1,
            Self::Cmyk => 2,
        }
    }

    /// The four-character ICC colour space signature a destination profile of this family has.
    #[must_use]
    pub const fn profile_signature(self) -> &'static [u8] {
        match self {
            Self::Gray => b"GRAY",
            Self::Rgb => b"RGB ",
            Self::Cmyk => b"CMYK",
        }
    }
}

/// What a colour space is, as far as ISO 19005's colour subclauses need to tell them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpaceKind {
    /// One of the three device colour spaces, which ISO 19005 section 6.2.4.3 restricts.
    Device(DeviceFamily),
    /// A CIE-based space — `CalGray`, `CalRGB`, `Lab` or `ICCBased` — with the device family
    /// its component count corresponds to, where it has one.
    ///
    /// `Lab` carries `None`: it has three components and is not an RGB-based space, and
    /// ISO 32000-2 §11.3.4 excludes it from being a blending colour space at all.
    Independent(Option<DeviceFamily>),
    /// A `Separation`, `DeviceN` or `NChannel` space, whose components are colourants.
    Colourant,
    /// A `Pattern` space with no underlying space, or bytes this crate could not read as one.
    Unknown,
}

impl SpaceKind {
    /// Whether this space is device-independent, which is what every licence in section 6.2.4.3
    /// turns on.
    #[must_use]
    pub const fn is_independent(self) -> bool {
        matches!(self, Self::Independent(_))
    }

    /// Whether this space is a device-independent one whose components are of `family`.
    #[must_use]
    pub fn is_independent_family(self, family: DeviceFamily) -> bool {
        self == Self::Independent(Some(family))
    }
}

/// How a device colour space was reached from the space a content stream actually named.
///
/// The three ISO 19005 subclauses that restrict colour do not restrict the same population. section
/// 6.2.4.3 is about the device space itself, wherever it turns up; section 6.2.4.4 is about the
/// alternate space of a `Separation` or `DeviceN`; section 6.2.4.5 is about the space underlying an
/// `Indexed` or a `Pattern`. One walk finds all three, so each use carries the route that says
/// which subclauses it answers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Route {
    /// The content named the device colour space itself.
    Direct,
    /// It is the base of an `Indexed` space or the underlying space of a `Pattern`: section
    /// 6.2.4.5.
    Underlying,
    /// It is the alternate space of a `Separation` or `DeviceN` space: section 6.2.4.4.
    Alternate,
}

impl Route {
    /// The route reached by descending into an `Indexed` base or a `Pattern`'s underlying space.
    ///
    /// An alternate space stays an alternate space: descending further does not stop section
    /// 6.2.4.4 from being the clause that put the restriction there.
    const fn under(self) -> Self {
        match self {
            Self::Alternate => Self::Alternate,
            Self::Direct | Self::Underlying => Self::Underlying,
        }
    }
}

/// §8.6.5.6's default colour space for one family, under each part's reading of that clause.
///
/// Two readings rather than one, because `TechNote 0010` A028 names ISO 19005-2 and ISO 19005-3
/// and does not name ISO 19005-4. The working group resolved that parts 2 and 3 are read as if
/// section 6.2.2 required any default colour space to be defined in the *explicitly associated*
/// resources dictionary, and as if a processor ignored what that dictionary does not define.
/// Part 4's own section 6.2.2 states the resource sentences in its own words and says nothing
/// about defaults, so it keeps the base standard's reading, where a form `XObject` with no
/// `Resources` entry of its own is read against the dictionary it falls back on.
///
/// `crate::clarification` carries the record; `crate::table::graphics` is where each part picks
/// the field its own clause reads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct DefaultSpace {
    /// What the resources in force name, which is what ISO 19005-4 reads.
    pub in_force: Option<SpaceKind>,
    /// The same, where those resources are the stream's own explicitly associated dictionary.
    ///
    /// `None` where the stream states no `Resources` entry of its own — there is then no
    /// explicitly associated dictionary at all, so A028 leaves no default in force.
    pub explicit: Option<SpaceKind>,
}

impl DefaultSpace {
    /// The default a stream reads, given whether the dictionary it was read from was its own.
    const fn read(in_force: Option<SpaceKind>, explicitly_associated: bool) -> Self {
        Self {
            in_force,
            explicit: if explicitly_associated {
                in_force
            } else {
                None
            },
        }
    }
}

/// One place a content stream, or a 3D stream's `ColorSpace` entry, selected a device colour space,
/// with what licensed it there.
///
/// The licences are recorded rather than judged, because the two owned parts license the same
/// use differently: ISO 19005-2 section 6.2.4.3 admits a default space or the output intent, and
/// ISO 19005-4 section 6.2.4.3 admits the current transparency blending space as well.
#[derive(Debug, Clone)]
pub struct DeviceColour {
    /// Which device colour space was selected.
    pub family: DeviceFamily,
    /// The zero-based index of the page whose content selected it.
    pub page: usize,
    /// Where a report points a reader.
    pub place: Where,
    /// What kind of site selected it, for the sentence a finding prints.
    pub what: &'static str,
    /// How it was reached from the space the content named.
    pub via: Route,
    /// §8.6.5.6's matching default colour space, under each part's reading of that clause.
    pub default: DefaultSpace,
    /// ISO 32000-2 §11.3.4's current transparency blending colour space, where there is one.
    pub blending: Option<SpaceKind>,
    /// Whether only ISO 32000-2 makes this site a use of a colour space.
    ///
    /// True of a 3D stream's `ColorSpace` entry alone. ISO 32000-2 Table 311 defines that entry
    /// ("PDF 2.0"), and ISO 32000-1:2008's Table 300 lists no such key for a 3D stream, so in a
    /// PDF/A-2 file, whose base standard that edition is, the name there selects nothing. A row of
    /// ISO 19005-2 therefore passes over such a use and a row of ISO 19005-4 judges it.
    pub only_in_iso_32000_2: bool,
}

/// One transparency group's `CS` entry, which ISO 19005 makes subject to the colour subclauses.
#[derive(Debug, Clone)]
pub struct GroupSpace {
    /// What the `CS` entry names.
    pub kind: SpaceKind,
    /// The zero-based index of the page the group is on or is painted onto.
    pub page: usize,
    /// Where a report points a reader.
    pub place: Where,
    /// §8.6.5.6's matching default colour space, where the entry names a device space.
    pub default: DefaultSpace,
    /// The transparency blending space current where the group is painted: the enclosing group's
    /// or the page group's. `None` for the page group itself, and for a soft mask's group, which
    /// is painted into no other (§11.5.3).
    pub enclosing: Option<SpaceKind>,
}

/// A resource a content stream named that the resource dictionary in force does not define.
///
/// ISO 19005-4 section 6.2.2 requires the associated resource dictionary to define every named
/// resource its content stream references. ISO 19005-2 states no such sentence in its own text —
/// and binds it anyway, because `TechNote 0010` A002 is the working group resolving that parts 2
/// and 3 are read as if it did. So both parts' rows read this; `crate::table::graphics`'s
/// `named_resources_are_defined` carries the argument.
#[derive(Debug, Clone)]
pub struct MissingResource {
    /// The zero-based index of the page whose content named it.
    pub page: usize,
    /// The subdictionary of the resources it should have been in — `Font`, `XObject`, and so on.
    pub category: &'static str,
    /// The name the content stream used.
    pub name: String,
    /// What kind of stream named it, for the sentence a finding prints.
    pub what: &'static str,
}

/// A resource one content stream named that the resources it was read against did not define.
///
/// [`MissingResource`] is one record per name per page, which is what a finding about the page
/// needs; this is one per name per stream, which is what a rewrite that adds the entry needs,
/// because it has to know whose dictionary to add it to (`doc/adr/2500`).
#[derive(Debug, Clone)]
pub struct MissingInStream {
    /// The zero-based index of the page whose rendering reached the stream.
    pub page: usize,
    /// The subdictionary of the resources it should have been in.
    pub category: &'static str,
    /// The name the content stream used.
    pub name: Vec<u8>,
    /// What kind of stream named it, as [`OpenedStream::what`] states.
    pub what: &'static str,
    /// The stream object whose content named it; `None` for a page's own `/Contents` and for a
    /// soft mask's group, which the walk holds resolved rather than by reference.
    pub object: Option<ObjectId>,
    /// Whether the dictionary it was looked up in was the stream's own, rather than the page's
    /// that ISO 32000-2 §7.8.3 hands a form stating none.
    pub own_resources: bool,
}

/// A text-showing operator that ran under a font name nothing defined and was more than its glyphs.
///
/// This reader draws no glyph for such a name and does not advance past its string (`doc/adr/0255`).
/// A font that draws no glyph and has every width zero reproduces that wherever its own advance is
/// zero. ISO 32000-2 §9.4.4 makes a glyph's displacement `tx = ((w0 - Tj/1000) × Tfs + Tc + Tw) ×
/// Th`: a `TJ` adjustment and the line a `'` or `"` starts move the position by amounts that do not
/// depend on the font, so the reader and the empty font move alike, and a character or word spacing
/// other than zero moves the empty font where the reader stood still. That difference is a mark
/// only where a later glyph is placed from the text matrix it left: a show under a font that is
/// defined, before `BT`, `ET`, `Td`, `TD`, `Tm`, `T*`, `'` or `"` set the matrix again from the
/// line matrix or a new text object began (§9.4.2, Table 106). So such a show is recorded here
/// only when a defined font shows after it in that span, and a show that adds its glyphs to the
/// clipping path (§9.3.6) always is (`doc/adr/2500`, `doc/adr/2746`).
#[derive(Debug, Clone)]
pub struct MovingShow {
    /// The zero-based index of the page whose rendering reached the stream.
    pub page: usize,
    /// The font name the content stream used.
    pub name: Vec<u8>,
    /// The stream object whose content ran it, as [`MissingInStream::object`] states.
    pub object: Option<ObjectId>,
}

/// The glyph procedures of one Type 3 font that one page's text-showing operators selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GlyphsShown {
    /// Exactly these procedures, by object.
    These(BTreeSet<ObjectId>),
    /// A code shown could not be followed to a procedure: ISO 32000-2 §9.6.4's `Encoding` stated
    /// no `Differences` entry for it, the procedure was not an object of its own, or the walk kept
    /// no more of the strings shown. Every procedure counts as shown.
    Unknown,
}

/// One `/Lang` a marked-content property list stated, with the page that stated it.
///
/// ISO 19005-2 section 6.7.4 binds a `/Lang` in three places — the catalog, a structure element
/// and a property list — and only this one is written inside a content stream. A property list
/// named through the resources (ISO 32000-2 §14.6.2) is an object as well, and is recorded here
/// too: the requirement that reads this walks the *structure tree* for the other two places, so
/// a `/Properties` entry is reached by nothing else.
#[derive(Debug, Clone)]
pub struct MarkedLanguage {
    /// The zero-based index of the page whose content stated it.
    pub page: usize,
    /// The value as the property list wrote it, or the name of its type where it is not a text
    /// string — §14.9.2.2 makes a language identifier a text string, so that is a failure of
    /// its own and one a report has to be able to describe.
    pub value: Result<Vec<u8>, &'static str>,
}

/// One content stream the walk opened, and the two facts ISO 19005 section 6.2.2 turns on.
///
/// The clause requires a content stream that references other objects to have a resource
/// dictionary *explicitly* associated with it, and ISO 32000-2 §7.8.3 is where "associated"
/// is defined: a page's content stream is associated with the dictionary the page dictionary's
/// `Resources` entry designates **or one it inherits**, while a form `XObject`, a pattern, an
/// annotation appearance and a Type 3 font's glyph procedures are each required to carry the
/// entry themselves. So the two facts are: did this stream name a resource at all, and was the
/// dictionary it was read against stated on it rather than inherited.
#[derive(Debug, Clone)]
pub struct OpenedStream {
    /// The zero-based index of the page whose rendering reached it.
    pub page: usize,
    /// The object it is, where the walk reached it as one.
    ///
    /// `None` for a page's own `/Contents`, which §7.7.3.3 lets be an array of streams and which
    /// is therefore not one object. Every other content stream a walk opens — a form `XObject`,
    /// a tiling pattern, a Type 3 glyph procedure, an annotation appearance — is a stream
    /// object, and this is how a rule that wants to read the bytes again finds them without
    /// walking the resource dictionaries a second time.
    pub object: Option<ObjectId>,
    /// Where a report points a reader.
    pub place: Where,
    /// What kind of content stream it is, for the sentence a finding prints.
    pub what: &'static str,
    /// Whether it named at least one resource, whether or not the resources defined it.
    pub referenced: bool,
    /// Whether the resource dictionary it was read against was its own rather than inherited.
    pub own_resources: bool,
    /// Whether every `Do` that reached it on this page looked its name up in the page's own
    /// `XObject` table, and nothing else did: a form's own table, an annotation's appearance, a
    /// soft mask and a pattern are other ways to a stream, and any of them clears this.
    ///
    /// It is what lets a rewrite give one page its own copy of the stream by changing that
    /// table's entry, because then no other route to the stream is left naming the original.
    pub through_page_table: bool,
    /// The colour spaces' components this walk began the stream in: §8.4.1's initial state for a
    /// page's content and an annotation's appearance, the spaces in force at the `Do` for a form
    /// `XObject` (ISO 32000-2 §8.10.1). A stream reached on several pages has a record for each.
    pub began_in: Spaces,
    /// The text leading Tl (§9.3.5) this walk began the stream with, in the single precision the
    /// reader holds it in, where the walk can state it: for a form `XObject` reached by `Do`, the
    /// leading in force at the `Do`, which §8.10.1 has the form inherit (`doc/adr/3893`). `None`
    /// for every other stream, for a form whose invoking leading the walk does not state, and
    /// for one invoked on the same page under two leadings.
    pub leading: Option<f32>,
}

/// The profile stream of an `ICCBased` colour space: ISO 32000-2 §8.6.5.5, Table 66.
#[derive(Debug, Clone)]
pub struct IccProfile {
    /// The object the profile stream is, where the colour space array reaches it by reference.
    ///
    /// ISO 19005-4 section 6.2.4.2 makes two profiles identical when the colour space and the
    /// output intent reach the same embedded stream by indirect reference, so the reference itself
    /// — not what it resolves to — is one of the two things this carries.
    pub id: Option<ObjectId>,
    /// The stream, so a profile written directly into the array is comparable too.
    pub stream: Arc<Stream>,
    /// Which device family the stream dictionary's `N` corresponds to: §8.6.5.5, Table 66.
    pub family: Option<DeviceFamily>,
}

/// What the array of an `ICCBased` colour space names where it leads to no stream: the object the
/// file does not hold or that is no stream, or `None` where the array names no object at all.
///
/// Two arrays naming one object are one space, whichever resource each is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MissingProfile(pub Option<ObjectId>);

impl MissingProfile {
    /// What the array's second element names, where `items` is an `ICCBased` array and that
    /// element leads to no stream.
    ///
    /// ISO 32000-2 §8.6.5.5:
    ///
    /// > An ICCBased colour space shall be an array: \[/ICCBased stream ]
    #[must_use]
    pub fn of(document: &Document, items: &[Object]) -> Option<Self> {
        let family = document.resolve(items.first()?);
        if family.as_name()?.as_bytes() != b"ICCBased" {
            return None;
        }
        let named = items.get(1);
        if named.is_some_and(|named| matches!(document.resolve(named), Object::Stream(_))) {
            return None;
        }
        Some(Self(named.and_then(Object::as_reference)))
    }
}

/// How the content uses an `ICCBased` space that leads to no profile.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UsedWithoutAProfile {
    /// How many numbers `sc`, `scn`, `SC` and `SCN` gave it, each count once. Empty where the
    /// space was selected and no colour set in it.
    pub operands: BTreeSet<usize>,
    /// Whether anything but a `cs` or `CS` operator naming it uses it: an image, a shading, or
    /// another space whose base or alternate it is.
    pub elsewhere: bool,
}

/// One place a content stream selected an `ICCBased` colour space.
///
/// ISO 19005-4 section 6.2.4.2's last requirement binds a profile that is *used*, which is the
/// whole difference between the corpus's `6-2-4-2-t03-fail-a` and its `t03-pass-b`: the same
/// profile sits in the same resource dictionary in both, and only one of them names it from
/// content.
///
/// A 3D stream's `ColorSpace` entry is such a site as well, on the page its annotation is on (ADR
/// 6525). Only ISO 32000-2 defines that entry, and no ISO 19005-2 row reads these selections, so
/// a selection carries no part of its own as a [`DeviceColour`] does.
#[derive(Debug, Clone)]
pub struct IccSelection {
    /// The zero-based index of the page whose content selected it.
    pub page: usize,
    /// Where a report points a reader.
    pub place: Where,
    /// What kind of site selected it, for the sentence a finding prints.
    pub what: &'static str,
    /// How the space carrying the profile was reached from the space the content named.
    ///
    /// The same reason [`DeviceColour::via`] carries one: section 6.2.4.2's restrictions reach a
    /// `Separation`'s alternate space only because section 6.2.4.4 sends them there, so a report
    /// has to be able to cite the clause that actually put the restriction where it found it.
    pub via: Route,
    /// The profile the selected space is formed from.
    pub profile: IccProfile,
    /// The profile of ISO 32000-2 §11.3.4's current blending colour space, where that space is
    /// itself an `ICCBased` one.
    pub blending: Option<IccProfile>,
    /// What the `/DefaultCMYK` of the resources in force names, where they state one: the space a
    /// `DeviceCMYK` written in this one's place would be drawn in (§8.6.5.6).
    pub default_cmyk: Option<SpaceKind>,
}

/// One painting operator that marked the page in an `ICCBased` CMYK colour space.
///
/// ISO 32000-2 §8.6.7 is why the record is made at the operator rather than at the selection:
///
/// > Non-zero overprint mode shall apply only to painting operations that use the current colour
/// > in the graphics state when the current colour space is DeviceCMYK (or is implicitly
/// > converted to DeviceCMYK ; see (8.6.5.7, "Implicit conversion of CIE-Based colour spaces").
/// > It shall not, however, apply to the painting of images or shadings (8.7.4, "Shading
/// > patterns").
///
/// So each side of a painting operator is its own record: a stream may have an `ICCBased` CMYK
/// space in force for stroking and never stroke with it.
#[derive(Debug, Clone)]
pub struct IccCmykPaint {
    /// The zero-based index of the page the mark was made on.
    pub page: usize,
    /// Where a report points a reader.
    pub place: Where,
    /// What kind of content stream painted, for the sentence a finding prints.
    pub what: &'static str,
    /// Whether the space in force was the stroking one rather than the non-stroking one.
    pub stroking: bool,
    /// Whether Table 58's `OP` — or `op`, for the non-stroking side — was then true.
    pub overprinting: bool,
    /// Table 51's overprint mode, as `OPM` last set it. Its initial value is 0.
    pub mode: i64,
    /// Whether the content selected `DeviceCMYK` and a `/DefaultCMYK` made the mark an
    /// `ICCBased` one, and under which reading of the default.
    ///
    /// ISO 32000-2 §8.6.5.6 has "its value ... used as the colour space for the operation
    /// currently being performed", and its NOTE (2020) that the current colour space is then the
    /// default rather than `DeviceCMYK` — so such a mark is in an `ICCBased` CMYK space for
    /// section 6.2.4.2 as much as one that named the profile. `None` for a mark that named it.
    pub through_default: Option<ThroughDefault>,
}

/// How a `/DefaultCMYK` reached a mark, for the two parts' readings of §8.6.5.6.
///
/// [`DefaultSpace`] says why there are two: `TechNote 0010` A028 reads parts 2 and 3 as if a
/// default had to be in the stream's own explicitly associated resources, and part 4 keeps the
/// base standard's reading of the dictionary in force.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThroughDefault {
    /// The stream's own resources state the default: every part reads the mark as `ICCBased`.
    ExplicitlyAssociated,
    /// Only resources the stream falls back on state it: part 4 reads the mark as `ICCBased`,
    /// and parts 2 and 3 read it as the `DeviceCMYK` mark the content selected.
    Inherited,
}

/// One painting operator that marked the page in `DeviceCMYK` with overprinting on and a
/// non-zero overprint mode — the marks ISO 32000-2 §8.6.7's mode acts on.
///
/// > Non-zero overprint mode shall apply only to painting operations that use the current colour
/// > in the graphics state when the current colour space is DeviceCMYK
///
/// So this is the population a change of the mode reaches, where [`IccCmykPaint`] is the one
/// ISO 19005-2 section 6.2.4.2 forbids it for. `DeviceCMYK` is reached as §11.7.4.3's NOTE 2
/// reaches it: stated, through `k` or `K`, as the alternate a `Separation` or `DeviceN` space
/// reverts to, or as an `Indexed` space's base. A space reverting depends on the device's
/// colourants, so every `Separation` but `All` and `None` and every `DeviceN` over a `DeviceCMYK`
/// alternate is counted: the walk over-reports here rather than under, because a caller reads
/// this to learn whether a change of the mode is free (ADR 1978).
#[derive(Debug, Clone)]
pub struct ProcessCmykOverprint {
    /// The zero-based index of the page the mark was made on.
    pub page: usize,
    /// Whether the space in force was the stroking one rather than the non-stroking one.
    pub stroking: bool,
    /// The graphics state parameter dictionary whose `OPM` set the mode, where it is an object
    /// of its own; `None` where it was written directly into a resource dictionary.
    pub mode_set_by: Option<ObjectId>,
    /// Whether §11.3.4's current blending colour space had four components: a page group or
    /// transparency group in `DeviceCMYK` or an `ICCBased` CMYK space, where §11.7.4.3's special
    /// blend mode composites the mark in the group's own components.
    pub in_four_components: bool,
}

/// An extreme one document's content streams reached, with the page that reached it.
///
/// Every field of [`ContentLiterals`] is one of these, and so is the deepest `q` nesting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Extreme<T> {
    /// The value itself.
    pub value: T,
    /// The zero-based index of the page whose content reached it.
    pub page: usize,
}

/// How far a document's content-stream operands reach in each direction.
///
/// # Why extremes rather than every operand that breaks a limit
///
/// The rule that reads this — ISO 19005-2 section 6.1.13, applied to the values written *inside* a
/// content stream — is a set of bounds, and a bound is broken by the operand furthest out.
/// Keeping the extreme of each kind answers it in six words of state, where keeping every
/// breach would need the walk to know the standard's numbers and would let a hostile document
/// choose how much memory a survey costs.
///
/// It costs a report one finding per kind rather than one per operand. That is what a reader
/// can act on anyway: the page and the value are what send them to the right place, and a file
/// whose content states one out-of-range integer usually states thousands.
///
/// A real number is kept as its **magnitude**, because both of section 6.1.13's real-number bounds
/// are stated as magnitudes and a signed extreme would answer neither.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ContentLiterals {
    /// The largest integer any operand stated.
    ///
    /// Wider than `i64` because ISO 32000-2 §7.3.3 bounds an integer's spelling by nothing, and
    /// a content stream that writes 34 digits has written an integer past every part's limit
    /// (ADR 3393); one past even `i128` is held at `i128::MAX`, which is past them all as well.
    pub largest_integer: Option<Extreme<i128>>,
    /// The smallest integer any operand stated, held at `i128::MIN` the same way.
    pub smallest_integer: Option<Extreme<i128>>,
    /// The largest magnitude any real operand stated.
    pub largest_real_magnitude: Option<Extreme<f64>>,
    /// The smallest non-zero magnitude any real operand stated.
    pub smallest_real_magnitude: Option<Extreme<f64>>,
    /// The length in bytes of the longest string operand.
    pub longest_string: Option<Extreme<usize>>,
    /// The length in bytes of the longest name operand, its escapes already expanded.
    pub longest_name: Option<Extreme<usize>>,
}

/// One content-stream keyword that ISO 32000's operator summary does not list.
///
/// See `keyword` for what "does not list" is decided against, and why the walk filters here
/// rather than reporting every operator it read.
#[derive(Debug, Clone)]
pub struct UnlistedOperator {
    /// The zero-based index of the page whose content read it.
    pub page: usize,
    /// Where a report points a reader.
    pub place: Where,
    /// What kind of content stream it stood in, for the sentence a finding prints.
    pub what: &'static str,
    /// The keyword itself, as it was written.
    pub spelling: Vec<u8>,
}

/// A font a content stream selected, and whether anything was drawn with it.
#[derive(Debug, Clone)]
pub struct SelectedFont {
    /// The font dictionary itself.
    pub dict: Dictionary,
    /// The object it is, where it is an indirect one.
    pub id: Option<ObjectId>,
    /// The zero-based index of the page whose content reached it first.
    pub page: usize,
    /// The resource name it was selected by, for the report.
    pub name: String,
    /// Whether a text-showing operator ran with it in a rendering mode other than 3.
    pub rendered: bool,
    /// The distinct byte strings text-showing operators drew with it, in any rendering mode,
    /// each with what stood between it and §14.9.4's replacement text.
    ///
    /// **Any mode, deliberately**, because the clause that most needs this says so: ISO 19005-2
    /// Section 6.2.11.8 and ISO 19005-4 section 6.2.10.9 forbid a reference to `.notdef` from a
    /// text-showing operator *regardless of text rendering mode*. A caller that wants only the
    /// rendered ones has [`Self::rendered`] beside it; one that filtered these by it would miss the
    /// case the corpus tests.
    ///
    /// Bytes rather than codes, because a code's length is the font's own `CMap`'s answer
    /// (ISO 32000-2 §9.7.6.2) and this walk holds no fonts — `pdf_font::LoadedFont::decode` is
    /// what turns these into codes, in the crate that already loads the font to ask about it.
    ///
    /// **A map rather than a set** because ISO 19005-2 section 6.2.11.7.3 asks about a
    /// *character* and not about a font: whether a character mapped into the Private Use Area
    /// is covered by a replacement text depends on where in the marked-content nesting the
    /// string holding it was drawn. [`Replacement`] is that, kept beside the string rather than
    /// in a second map, so the bytes are stored once.
    pub shown: BTreeMap<Vec<u8>, Replacement>,
    /// Whether [`Self::shown`] is all of what was drawn, or a prefix cut off by `SHOWN_BUDGET`.
    ///
    /// A rule may fail a font on a prefix, since a fault in it is a fault of the font; what it
    /// may not do is call the font sound, and the cut the survey records at the budget is what
    /// says so in the report. A rewrite that has to know every code asks this flag.
    pub shown_complete: bool,
}

impl SelectedFont {
    /// The strings of [`Self::shown`] that some showing drew in a rendering mode other than 3.
    pub fn painted(&self) -> impl Iterator<Item = &Vec<u8>> {
        self.shown
            .iter()
            .filter(|(_, replacement)| replacement.painted)
            .map(|(text, _)| text)
    }
}

/// What stood between one string a font drew and ISO 32000-2 §14.9.4's replacement text.
///
/// §14.9.4 puts an `ActualText` in two places and the walk can only see one of them: the
/// property list of an enclosing marked-content sequence is here in the content stream, while a
/// structure element's entry is an object away — reached from §14.7.5.4's `/MCID` through the
/// page's parent tree, which is a document walk and not a content walk. So this records what
/// the content stream said and leaves the second route to the requirement that reads it.
///
/// **A showing an enclosing sequence covered outright contributes nothing.** Where an open
/// sequence stated `/ActualText` in its property list — or stated a property list this walk
/// could not read, which is the same answer for the purpose of not inventing a failure — that
/// showing of the string is settled where it stands and adds only [`Self::painted`] here, and
/// [`Self::unreplaced`] where no list was read to state the entry.
#[expect(
    clippy::struct_excessive_bools,
    reason = "four independent facts of one string's showings, each asked by a requirement of its own"
)]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Replacement {
    /// Whether some showing of the string was in a text rendering mode other than 3.
    ///
    /// Kept for each string and not for the font alone, because a font may paint one string and
    /// lay another down invisibly, and ISO 19005-2 section 6.2.11.4.1 and ISO 19005-4 sections
    /// 6.2.10.4.1 and 6.2.10.5 excuse the glyphs referenced in mode 3 only (ADR 9585).
    pub painted: bool,
    /// Whether some showing of the string stood inside no marked-content sequence at all.
    ///
    /// The one case no later lookup can change: nothing encloses the string, so no property
    /// list and no structure element is attached to it.
    pub bare: bool,
    /// The `/MCID`s of the sequences enclosing the showings that were not settled inline, each
    /// with the content stream whose parent tree entry it indexes.
    pub identifiers: Vec<MarkedIdentifier>,
    /// Whether an identifier was dropped for `MAX_IDENTIFIERS`, so the list above is a prefix.
    pub elided: bool,
    /// Whether some showing of the string stood in no sequence whose property list was read to state
    /// an `/ActualText`: inside none, inside one that states no such entry, or inside one whose list
    /// could not be read.
    ///
    /// Where it is false, whoever reads the text back meets the replacement at every showing. What
    /// a structure element's own entry covers is not known to this walk, so such a showing counts.
    pub unreplaced: bool,
}

/// One `/MCID`, and the content stream it stands in.
///
/// The stream travels with the identifier because ISO 32000-2 §14.7.5.4 makes the identifier an
/// index into the parent tree entry of the content stream the sequence stands in: a page's own
/// `StructParents`, and a form `XObject`'s own where the sequence is inside one (ADR 9586).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MarkedIdentifier {
    /// The zero-based index of the page the sequence was drawn on.
    pub page: usize,
    /// The nested stream the sequence stands in; `None` for the page's own content.
    pub stream: Option<ObjectId>,
    /// The identifier.
    pub mcid: i64,
}

/// How one selected font is told from another.
///
/// By object where the resources name one, because two pages sharing a font share its object.
/// A font dictionary written directly into a resource dictionary has no object, so it is told
/// apart by the page and resource name that reached it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum FontKey {
    /// A font that is an indirect object.
    Indirect(ObjectId),
    /// A font written directly into a resource dictionary, on this page under this name.
    Direct(usize, Vec<u8>),
}

/// What a walk keeps about itself while it runs, which no requirement reads.
#[derive(Debug, Default)]
struct Running {
    /// The bounds already recorded as cuts, so that each is recorded once, where the walk first
    /// reached it ([`Walk::cut`]).
    cuts: BTreeSet<&'static str>,
    /// Whether the stream being walked, or one it invoked, has shown text so far.
    shows_text: bool,
}

/// What one document's content streams do, as the requirements that read content need it.
#[derive(Debug, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a fact of its own about the walk, and any of them may hold beside any other"
)]
pub struct Survey {
    /// The fonts the content selected, keyed so that a shared font is one entry.
    fonts: BTreeMap<FontKey, SelectedFont>,
    /// The text shown under a resource name nothing defines and that is one of §9.6.2.2's
    /// fourteen, by name.
    undefined_fonts: BTreeMap<Vec<u8>, SelectedFont>,
    /// The strings each font a resource defines has shown, by the font's key, while the walk
    /// runs; `Walk::settle_shown` empties it into each font's [`SelectedFont::shown`].
    ///
    /// A hash map while the walk runs, because a text-showing operator looks every string up:
    /// over ADR 6085's thirty dearest documents at part 4 that is 2.18 million look-ups into maps
    /// of about 3 670 strings each, and in [`SelectedFont::shown`]'s tree each is a search of a
    /// few dozen byte comparisons where hashed it is one — 0.45 % of that report's instructions
    /// (ADR 6390). The tree is what every reader of a survey takes, so the walk hands each map to
    /// it once, when it is done.
    shown_index: BTreeMap<FontKey, HashMap<Vec<u8>, Replacement>>,
    /// What the walk keeps about itself while it runs.
    running: Running,
    /// [`Self::shown_index`] for the fonts nothing defines, by resource name.
    undefined_index: BTreeMap<Vec<u8>, HashMap<Vec<u8>, Replacement>>,
    /// Every device colour space selection the walk reached.
    colours: Vec<DeviceColour>,
    /// Every transparency group `CS` entry the walk reached.
    groups: Vec<GroupSpace>,
    /// The pages the method finds transparency on.
    transparent: BTreeSet<usize>,
    /// Every named resource a content stream referenced and its resources did not define.
    missing: Vec<MissingResource>,
    /// The same misses once per stream that made them, for the rewrite that supplies them.
    missing_in: Vec<MissingInStream>,
    /// The text-showing operators that ran under a font name nothing defined and moved more than
    /// the glyphs' widths.
    moving_shows: Vec<MovingShow>,
    /// For each page and each Type 3 font stating no `/Resources`, the glyph procedures that
    /// page's text-showing operators selected (`doc/adr/2746`).
    type3_glyphs: BTreeMap<(usize, ObjectId), GlyphsShown>,
    /// Every inline image the walk read, with the page that draws it.
    inline_images: Vec<(usize, Dictionary)>,
    /// Every operand the rendering intent operator was given, with the page it ran on.
    rendering_intents: Vec<(usize, Vec<u8>)>,
    /// Every content stream the walk opened, in the order it opened them.
    streams: Vec<OpenedStream>,
    /// What lexing each content stream found, by object, from the first reading of it that read
    /// every byte as the hexadecimal walk and the exemption's names would (ADR 6221): those two
    /// take it here instead of lexing the stream again.
    lexed: BTreeMap<ObjectId, PartLexing>,
    /// Every `ICCBased` colour space selection the walk reached.
    icc: Vec<IccSelection>,
    /// How the content uses each `ICCBased` space that leads to no profile.
    without_a_profile: BTreeMap<MissingProfile, UsedWithoutAProfile>,
    /// Every painting operator that marked the page in an `ICCBased` CMYK colour space.
    icc_paints: Vec<IccCmykPaint>,
    /// Every painting operator that marked the page in `DeviceCMYK` under a non-zero overprint
    /// mode with overprinting on.
    process_overprints: Vec<ProcessCmykOverprint>,
    /// The graphics state parameter dictionaries whose non-zero `OPM` was in force at an
    /// `ICCBased` CMYK mark with overprinting on, `None` standing for one written directly into a
    /// resource dictionary.
    icc_overprint_modes: BTreeSet<Option<ObjectId>>,
    /// Whether one of those marks was painted inside a page or group blending in four components.
    icc_overprint_blended: bool,
    /// Whether one of the walk's bounds stopped it, so that every list here may be a prefix.
    stopped_short: bool,
    /// Whether a bound, the walk's or a content reader's, left content unread, so that a font may
    /// show what no list here holds.
    content_unread: bool,
    /// How far the operands of the content streams reached, in each direction.
    literals: ContentLiterals,
    /// The deepest `q` nesting any one content stream reached.
    nesting: Option<Extreme<usize>>,
    /// Every keyword the content used that ISO 32000's operator summary does not list.
    unlisted: Vec<UnlistedOperator>,
    /// Every `/ActualText` string a content stream wrote into a marked-content operator.
    actual_texts: Vec<(usize, Vec<u8>)>,
    /// Whether any content stream named `/ActualText` at all, whatever it gave the name.
    names_actual_text: bool,
    /// Every `/Lang` a marked-content property list stated.
    languages: Vec<MarkedLanguage>,
    /// How many pages the walk covered, so a caller can iterate them.
    pages: usize,
}

impl Survey {
    /// Walks one document's content and reports what it found.
    #[must_use]
    pub fn of(document: &Document) -> Self {
        Self::walked(document, None).0
    }

    /// The same walk, keeping every named resource it looked up.
    ///
    /// The survey is unchanged by the keeping; what comes back beside it is the walk's half of
    /// the cross-check `doc/questions/A61` asked for — one [`Ledger`] in the interpreter's own
    /// shape, so that `tests/cross_check.rs` can hold the two to each other. ADR 1055.
    #[must_use]
    pub fn ledgered(document: &Document) -> (Self, Ledger) {
        let (survey, ledger) = Self::walked(document, Some(Ledger::new()));
        (survey, ledger.unwrap_or_default())
    }

    /// The same walk over a document a conversion is about to give appearance streams it does
    /// not hold yet: each of `constructed`'s streams is walked as the normal appearance of the
    /// annotation its key names, on the page whose `/Annots` lists that annotation, beside every
    /// appearance the annotation already states.
    ///
    /// ISO 32000-2 §12.5.5 makes an annotation's normal appearance content the document renders,
    /// so a font a constructed appearance shows its text in is a font the written file renders,
    /// and a reader of this survey that decides what that file holds — which glyphs a subset
    /// keeps, which codes a `ToUnicode` map states — has to see it before the file exists
    /// (ADR 6629). A stream is read as given: one that names a stream by reference names an
    /// object `document` holds. A font it names as a direct dictionary is the construction's own,
    /// written where no rewrite of `document`'s objects reaches it, and is read as no font: the
    /// text shown in it is recorded nowhere, and the fonts `document` holds beside it are read as
    /// everywhere else (ADR 6686).
    #[must_use]
    pub fn with_appearances(document: &Document, constructed: &BTreeMap<ObjectId, Object>) -> Self {
        Self::walked_with(document, None, constructed).0
    }

    /// One walk, with or without a ledger.
    fn walked(document: &Document, ledger: Option<Ledger>) -> (Self, Option<Ledger>) {
        Self::walked_with(document, ledger, &BTreeMap::new())
    }

    /// One walk, with or without a ledger, and with the appearances a conversion will write.
    fn walked_with(
        document: &Document,
        ledger: Option<Ledger>,
        constructed: &BTreeMap<ObjectId, Object>,
    ) -> (Self, Option<Ledger>) {
        let walk = Walk::over(document, ledger, constructed);
        (walk.survey, walk.ledger)
    }
}

impl<'a> Walk<'a> {
    /// The whole walk of `document`'s pages, with the walk's own state kept beside the survey it
    /// made.
    fn over(
        document: &'a Document,
        ledger: Option<Ledger>,
        constructed: &BTreeMap<ObjectId, Object>,
    ) -> Self {
        let mut walk = Walk {
            document,
            visited: BTreeMap::new(),
            reached: BTreeMap::new(),
            walking: Vec::new(),
            opened: 0,
            budget: TOKEN_BUDGET,
            shown_budget: SHOWN_BUDGET,
            actual_text_budget: ACTUAL_TEXT_BUDGET,
            marks: Vec::new(),
            seen: BTreeSet::new(),
            page_resources: Arc::default(),
            displacing: None,
            type3_codes: BTreeMap::new(),
            ledger,
            survey: Survey::default(),
        };
        let pages = Pages::new(document);
        walk.survey.pages = pages.len();
        for (index, page) in crate::every_page(document).enumerate() {
            let Some(page) = page else {
                continue;
            };
            walk.page(&page, index, constructed);
        }
        walk.settle_shown();
        walk
    }
}

impl Survey {
    /// The fonts the content streams selected.
    pub fn fonts(&self) -> impl Iterator<Item = &SelectedFont> {
        self.fonts.values()
    }

    /// The fonts a conversion would define for the resource names that are one of §9.6.2.2's
    /// fourteen and that no resource dictionary defines, with the text shown under each.
    pub fn undefined_standard_fonts(&self) -> impl Iterator<Item = &SelectedFont> {
        self.undefined_fonts.values()
    }

    /// Every device colour space selection, in the order the walk reached them.
    #[must_use]
    pub fn device_colours(&self) -> &[DeviceColour] {
        &self.colours
    }

    /// Every transparency group colour space the walk reached.
    #[must_use]
    pub fn group_spaces(&self) -> &[GroupSpace] {
        &self.groups
    }

    /// Every named resource a content stream referenced that its resources did not define.
    #[must_use]
    pub fn missing_resources(&self) -> &[MissingResource] {
        &self.missing
    }

    /// Every named resource a content stream referenced that its resources did not define, once
    /// for each stream that did.
    #[must_use]
    pub fn missing_in_streams(&self) -> &[MissingInStream] {
        &self.missing_in
    }

    /// The text-showing operators that ran under a font name nothing defined and did more than
    /// show glyphs, once for each stream and name.
    #[must_use]
    pub fn moving_shows(&self) -> &[MovingShow] {
        &self.moving_shows
    }

    /// The glyph procedures of Type 3 font `font`, an object stating no `/Resources`, that the
    /// text-showing operators of page `page` selected; `None` where the page showed no text in it.
    ///
    /// ISO 32000-2 §9.6.4 reads such a font's glyph procedures against the resources of the page
    /// that shows them, so a name one procedure looks up can be defined on one page and not on
    /// another, and what the reader drew for it on a page turns on whether the page showed that
    /// glyph at all (`doc/adr/2746`).
    #[must_use]
    pub fn type3_glyphs_shown(&self, page: usize, font: ObjectId) -> Option<&GlyphsShown> {
        self.type3_glyphs.get(&(page, font))
    }

    /// Every inline image the walk read, as the image dictionary an `XObject` would have had.
    ///
    /// `pdf_model::inline_image` expands §8.9.7's abbreviations on the way, so `/I` arrives as
    /// `Interpolate` and `/CS` as `ColorSpace` — the rules read one spelling rather than two.
    #[must_use]
    pub fn inline_images(&self) -> &[(usize, Dictionary)] {
        &self.inline_images
    }

    /// Every operand ISO 32000-2 §8.6.5.8's rendering intent operator was given.
    #[must_use]
    pub fn rendering_intents(&self) -> &[(usize, Vec<u8>)] {
        &self.rendering_intents
    }

    /// Every content stream the walk opened, with what ISO 19005 section 6.2.2 asks about each.
    #[must_use]
    pub fn opened_streams(&self) -> &[OpenedStream] {
        &self.streams
    }

    /// What lexing each content stream found, by object, where the walk read the stream whole and
    /// as one stream of its own (ADR 6221). A stream missing here is lexed by whoever asks.
    pub(crate) const fn lexed(&self) -> &BTreeMap<ObjectId, PartLexing> {
        &self.lexed
    }

    /// Keeps what `reader` found lexing each part it read exactly, unless an earlier reading of the
    /// object already did — every exact reading of one object found the same (ADR 6221) — where
    /// [`keeps_lexing`] says it may be kept.
    fn keep_lexing(&mut self, reader: &mut ContentReader<'_, true>, document: &Document) {
        let lexing = reader.take_lexing();
        if !keeps_lexing(document) {
            return;
        }
        for part in lexing {
            self.lexed.entry(part.object).or_insert(part);
        }
    }

    /// Every `ICCBased` colour space a content stream selected.
    #[must_use]
    pub fn icc_selections(&self) -> &[IccSelection] {
        &self.icc
    }

    /// How the content uses each `ICCBased` space whose array leads to no stream.
    ///
    /// Such a space states no number of components, and this reader draws each colour set in it as
    /// the device space of as many numbers as the operator gives: what those numbers are is then
    /// all the file says of it.
    #[must_use]
    pub const fn spaces_without_a_profile(&self) -> &BTreeMap<MissingProfile, UsedWithoutAProfile> {
        &self.without_a_profile
    }

    /// Every painting operator that marked a page in an `ICCBased` CMYK colour space.
    #[must_use]
    pub fn icc_cmyk_paints(&self) -> &[IccCmykPaint] {
        &self.icc_paints
    }

    /// Every painting operator that marked a page in `DeviceCMYK` with overprinting on and a
    /// non-zero overprint mode.
    #[must_use]
    pub fn process_cmyk_overprints(&self) -> &[ProcessCmykOverprint] {
        &self.process_overprints
    }

    /// The graphics state parameter dictionaries that set the non-zero overprint mode in force
    /// at an `ICCBased` CMYK mark painted with overprinting on — the marks ISO 19005-2 section
    /// 6.2.4.2 forbids the mode for — by object, `None` standing for a dictionary written directly
    /// into a resource dictionary.
    ///
    /// Kept apart from [`Self::icc_cmyk_paints`] rather than as a field of each, so that the
    /// requirement's findings stay one per page and kind of stream however many dictionaries set
    /// the mode there.
    #[must_use]
    pub const fn icc_overprint_mode_sources(&self) -> &BTreeSet<Option<ObjectId>> {
        &self.icc_overprint_modes
    }

    /// Whether one of the marks [`Self::icc_overprint_mode_sources`] is about was painted inside a
    /// page or group blending in four components, where ISO 32000-2 §8.6.5.7's implicit
    /// conversion is what a processor compositing in that press may do — and "\[w]hen this type of
    /// implicit conversion is done", that clause says, "\[t]he non-zero overprint mode (see 8.6.7,
    /// "Overprint control") shall determine the interpretation of colour component values in the
    /// space".
    #[must_use]
    pub const fn icc_overprint_in_four_components(&self) -> bool {
        self.icc_overprint_blended
    }

    /// Whether a bound — the token budget, the form depth, the count of streams or of
    /// observations, or a content reader's own on one stream ([`Self::content_unread`]) — stopped
    /// the walk before it had read everything.
    ///
    /// The walk under-reports when that happens. Each such bound is recorded on the document as a
    /// cut, which is how a report says so; this is the same answer for a caller that reads an
    /// empty list as an absence.
    #[must_use]
    pub const fn stopped_short(&self) -> bool {
        self.stopped_short || self.content_unread
    }

    /// Whether a bound left content of the document unread: one of the walk's own on tokens,
    /// streams and nesting, or a content reader's on one stream. The bounds on how many
    /// observations are kept are not among them, since they are reached with every stream read
    /// ([`Self::stopped_short`]).
    ///
    /// Text may stand in what was not read. Every font listed here answers for that itself, its
    /// [`SelectedFont::shown_complete`] being `false`; this is the question for a caller that
    /// finds a font in no list and would take that for a font nothing shows (ADR 10002).
    #[must_use]
    pub const fn content_unread(&self) -> bool {
        self.content_unread
    }

    /// Whether the method finds transparency on this page.
    ///
    /// **Which method, for which part, is not one answer.** ISO 32000-2 Annex Q states it and is
    /// PDF/A-4's base standard; ISO 19005-2 states it itself, in its own normative Annex A, and
    /// *its* base standard has no Annex Q at all — ISO 32000-1:2008 states no such method. The
    /// two texts give the same steps and the same four graphics-state conditions, so one walk
    /// serves both; what would have been wrong is to say that a PDF/A-2 page's transparency is
    /// decided by a clause of a standard that part does not cite. ADR 0964 found the same shape
    /// one clause over, in the ICC edition rule, and this comment is written the way that one had
    /// to be corrected.
    #[must_use]
    pub fn page_is_transparent(&self, page: usize) -> bool {
        self.transparent.contains(&page)
    }

    /// How far the operands written inside the content streams reach, in each direction.
    #[must_use]
    pub const fn content_literals(&self) -> &ContentLiterals {
        &self.literals
    }

    /// The deepest `q` nesting any single content stream reached, and the page it was on.
    ///
    /// **Within one stream, deliberately.** ISO 32000-2 §8.10.1 makes a form `XObject`'s content
    /// run inside the graphics state the `Do` operator saved, so a `q` inside a form is nested
    /// inside whatever the invoking stream had open, and a depth summed across the invocation
    /// would be the graphics state stack's true depth. This does not sum it, for the reason
    /// every bound in this file is set the way it is: the walk follows a form once per page and
    /// a stream reached from two places has two depths, so a summed figure would depend on which
    /// invocation the walk happened to take — and a rule that failed a conforming file on that
    /// would be worse than one that missed a nesting split across two streams.
    ///
    /// **`TechNote 0010` A004 is the working group saying the same thing as a reading of the
    /// limit**, rather than as a caution: parts 1 to 3 are read as if the nesting limit assumed
    /// each content stream considered in isolation, ignoring the cumulative effect of nested form
    /// `XObject`s. So the figure this keeps is the one the limit is about, and the paragraph above
    /// is why it would have been kept that way regardless.
    ///
    /// Capped at `MAX_NESTING`, which is an order of magnitude above the limit any rule reads
    /// it against.
    #[must_use]
    pub const fn deepest_graphics_state_nesting(&self) -> Option<Extreme<usize>> {
        self.nesting
    }

    /// Every keyword the content streams used that ISO 32000's operator summary does not list.
    #[must_use]
    pub fn unlisted_operators(&self) -> &[UnlistedOperator] {
        &self.unlisted
    }

    /// Every `/ActualText` string a content stream wrote inline, with the page that drew it.
    ///
    /// ISO 32000-2 §14.6.2 lets a marked-content property list be written straight into the
    /// `BDC` operator's operands rather than named as a resource, and such an entry is no object:
    /// nothing that walks the cross-reference table can see it. This is where it is seen, because
    /// the walk is reading those operands anyway.
    ///
    /// Read out of the property list itself: the entry is the value of an `ActualText` key,
    /// wherever inside the dictionary that key stands. This used to be a *shallow* pairing — the
    /// name operand and the string after it — which was sound only because nothing else in a
    /// content stream spells that name; the walk now builds the dictionary anyway, for
    /// §14.7.5.4's `/MCID`, so the entry is read rather than inferred.
    ///
    /// Bounded by `ACTUAL_TEXT_BUDGET`, and an entry that did not fit is absent rather than
    /// short. A caller that needs to know whether the document states one *at all* asks
    /// [`Self::names_actual_text`], which no bound can make wrong.
    #[must_use]
    pub fn inline_actual_texts(&self) -> &[(usize, Vec<u8>)] {
        &self.actual_texts
    }

    /// Every `/Lang` a marked-content property list stated, in the order the walk read them.
    ///
    /// Deduplicated by page and value, because [`Where`] names a page rather than an operator
    /// and a page that states the same identifier in a hundred sequences says one thing.
    #[must_use]
    pub fn marked_languages(&self) -> &[MarkedLanguage] {
        &self.languages
    }

    /// Whether any content stream named `/ActualText`, whatever it gave the name.
    ///
    /// Wider than [`Self::inline_actual_texts`] on purpose, and a `bool` so that no budget can
    /// narrow it: the rule that reads this stays *silent* where a document states an
    /// `ActualText` anywhere, so an answer that missed one would turn a silence into a finding
    /// against a file that has what the clause asks for.
    #[must_use]
    pub const fn names_actual_text(&self) -> bool {
        self.names_actual_text
    }

    /// How many pages the walk covered.
    #[must_use]
    pub const fn pages(&self) -> usize {
        self.pages
    }
}

/// Who wrote a stream the walk reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
enum WrittenBy {
    /// The document: every stream it holds.
    #[default]
    Document,
    /// A conversion, which will write the stream as an appearance the document does not hold yet.
    /// A font such a stream names as a direct dictionary is the construction's own, written where
    /// no rewrite of the document's objects reaches it (ADR 6686).
    Construction,
}

/// The part of the graphics state this walk needs.
#[derive(Clone, Default)]
struct State {
    /// Whether the stream is being walked inside a soft mask's group, every stream that group
    /// invokes included: the route [`Walk::visited`] keys by (ADR 3790).
    within: Within,
    /// Who wrote the stream: the document, or a conversion that will construct it
    /// ([`Survey::with_appearances`]), every stream it invokes included.
    written_by: WrittenBy,
    /// Whether §8.6.8's colour operators are ignored: in an uncoloured tiling pattern's cell,
    /// after a `d1`, and in every stream either invokes.
    uncoloured: bool,
    /// The resource name of the current font, from `Tf`.
    font: Option<Vec<u8>>,
    /// The current font where the last to set it was a `gs` whose graphics state states `/Font`
    /// (ISO 32000-2 §8.4.5's Table 57), with the name of that graphics state resource: the
    /// dictionary, and its object where it is one. A later `Tf` clears it (ADR 3411).
    font_set_by_gs: Option<(Dictionary, Option<ObjectId>, Vec<u8>)>,
    /// ISO 32000-2 §9.3.6's text rendering mode, from `Tr`.
    mode: i64,
    /// Whether `Tc` set a character spacing other than zero (§9.3.2).
    char_spaced: bool,
    /// Whether `Tw` set a word spacing other than zero (§9.3.3).
    word_spaced: bool,
    /// What the fill colour space is, as far as this walk tells them apart.
    fill: Selected,
    /// The same for the stroke colour space.
    stroke: Selected,
    /// Which of the two CMYK spaces §8.6.7 tells apart the fill colour space is, if either.
    fill_cmyk: Cmyk,
    /// The same for the stroke colour space.
    stroke_cmyk: Cmyk,
    /// ISO 32000-2 §8.6.7's overprint parameters, which decide what a mark does to the
    /// colourants it does not name.
    overprint: Overprint,
    /// ISO 32000-2 §11.3.4's current blending colour space, where a group established one.
    blending: Blending,
    /// Which of Annex Q.2's four conditions the current graphics state meets.
    transparency: Transparency,
    /// The current colour spaces' components, as the grammar counts them, which a form `XObject`
    /// and a Type 3 glyph description start in (ISO 32000-2 §8.10.1, §9.6.4).
    spaces: Spaces,
    /// The state the stream being walked began in, which a tiling pattern's cell starts in:
    /// §8.7.3.1's step b) "\[i]nstalls the graphics state that was in effect at the beginning of
    /// the pattern's parent content stream" — its colour spaces, and Annex Q.2's conditions with
    /// the rest of it (ADR 3790). `None` before a stream has begun.
    began: Option<Arc<State>>,
    /// The text leading Tl (ISO 32000-2 §9.3.5) in the single precision the reader holds it in,
    /// where the walk can state it, which a form `XObject` inherits with the rest of the state at
    /// its `Do` (§8.10.1, `doc/adr/3893`). `None` where it cannot: in a stream whose invoking
    /// leading the walk does not state, after a `TL` or `TD` the reader may not have run as
    /// written, and once a stack deeper than the reader's has lost it.
    leading: Leading,
}

/// A nested stream one stream's walk reached ([`Walk::reached`]).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Reached {
    /// The reached stream's record in [`Survey::streams`].
    record: usize,
    /// Whether it began in the leading its parent began in, which is then the parent's start
    /// and not a `TL` of the parent's own — the equal value of a `TL` restating it is counted
    /// the same, which can only clear a record that would have held.
    leading: bool,
}

/// What the walk knows of the text leading Tl (ISO 32000-2 §9.3.5), `doc/adr/3893`.
#[derive(Clone, Copy, Default, PartialEq)]
enum Leading {
    /// Not stated: in a stream whose invoking leading the walk does not state, or after a `TL` or
    /// `TD` the reader may not have run as written.
    #[default]
    Unstated,
    /// The leading in force, in the single precision the reader holds it in.
    Stated(f32),
    /// Not stated for the rest of the stream: a `q` was met with as many states saved as the
    /// reader keeps, past which the walk keeps no account of which `Q` restores what, so a `Q`
    /// does not bring a leading back.
    Lost,
}

impl Leading {
    /// The leading, where the walk states it.
    const fn stated(self) -> Option<f32> {
        match self {
            Self::Stated(value) => Some(value),
            Self::Unstated | Self::Lost => None,
        }
    }
}

/// How many saved states the reader keeps (`pdf_model::content`'s `MAX_STATE_DEPTH`), past which
/// it refuses a `q`, and so past which [`State::leading`] is no longer stated.
const MOST_SAVED_LEADINGS: usize = 256;

impl State {
    /// §9.3.1 Table 103's `TL`: "Initial value: 0", the leading a page's content starts with.
    const INITIAL_LEADING: Leading = Leading::Stated(0.0);

    /// The leading after a `TL` (`moves` false) or a `TD` (`moves` true) whose last operands
    /// are `numbers`, `None` where the reader may not have run it as written (`doc/adr/3893`).
    fn set_leading(&mut self, moves: bool, numbers: Option<&[Option<f64>]>) {
        if self.leading == Leading::Lost {
            return;
        }
        // Table 106: `TD` sets the leading to `-ty`, the second of its two operands.
        let operand = match (moves, numbers) {
            (true, Some(&[_, ty])) => ty,
            (false, Some(&[.., value])) => value,
            _ => None,
        };
        // The reader narrows each operand to single precision (`pdf_model::content::run`).
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the reader's own narrowing, which the walk must match to state its leading"
        )]
        let narrowed = operand
            .map(|value| value as f32)
            .filter(|value| value.is_finite());
        self.leading = narrowed.map_or(Leading::Unstated, |value| {
            Leading::Stated(if moves { -value } else { value })
        });
    }
}

/// Which walk a stream is reached in: the page's own, or the one inside a soft mask's group whose
/// findings are taken back from the page (ADR 2994, ADR 3790).
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Within {
    /// Painted on the page, directly or through what the page invokes.
    #[default]
    Page,
    /// Evaluated inside a soft mask's group.
    MaskGroup,
}

/// ISO 32000-2 Annex Q.2's four conditions, each as the last `gs` that stated its key left it.
///
/// Q.2 tests the graphics state of an element "to be rendered", so the conditions travel with
/// the state, are saved and restored by `q` and `Q` with it, and mark a page only where a
/// rendering operator meets them. A key a `gs` does not state keeps the value an earlier one gave
/// it, as §8.4.5 has every graphics state parameter dictionary set only the parameters it names.
#[derive(Clone, Copy, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one field per condition Annex Q.2 lists, each set by its own key; an enum would \
              invent a grouping the annex does not have"
)]
struct Transparency {
    /// `SMask` names a dictionary.
    soft_mask: bool,
    /// `ca` is below one.
    fill_alpha: bool,
    /// `CA` is below one.
    stroke_alpha: bool,
    /// `BM` selects a mode other than `Normal`.
    blend: bool,
}

impl Transparency {
    /// Whether any of the four conditions holds.
    const fn any(self) -> bool {
        self.soft_mask || self.fill_alpha || self.stroke_alpha || self.blend
    }
}

impl State {
    /// Records whether `Tw` (`word`) or `Tc` was set to a value other than zero.
    fn set_spacing(&mut self, word: bool, nonzero: bool) {
        if word {
            self.word_spaced = nonzero;
        } else {
            self.char_spaced = nonzero;
        }
    }
}

/// Which kind of CMYK space a side's colour space is, for ISO 32000-2 §8.6.7's overprint mode.
///
/// The two are exclusive: an `ICCBased` space is reached at the top or as an `Indexed` base, and
/// `DeviceCMYK` by name, so no space is both.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Cmyk {
    /// Neither: the mode reaches no mark painted in it.
    #[default]
    Neither,
    /// An `ICCBased` space whose profile has four components, which ISO 19005-2 section 6.2.4.2
    /// forbids the mode for.
    Icc,
    /// A selection that reaches `DeviceCMYK`, made where a `/DefaultCMYK` in force is an
    /// `ICCBased` CMYK space, which §8.6.5.6 puts in its place for the marks painted in it.
    Remapped(ThroughDefault),
    /// `DeviceCMYK`, or a space reaching it as [`ProcessCmykOverprint`] says: the marks the mode
    /// acts on.
    Process,
}

/// ISO 32000-2 §8.6.7's overprint parameters, as §8.4.5's Table 58 sets them.
///
/// [`Default`] is §8.4.1's Table 51: the overprint parameters start false and the overprint mode
/// starts at 0, so a stream that never runs `gs` paints with all three at their initial values.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Overprint {
    /// Table 58's `OP`, the overprint parameter for stroking.
    stroke: bool,
    /// Table 58's `op`, the overprint parameter for every other painting operation.
    fill: bool,
    /// Table 51's overprint mode, as `OPM` last set it.
    mode: i64,
    /// The graphics state parameter dictionary object whose `OPM` set the mode, if any.
    mode_set_by: Option<ObjectId>,
}

/// ISO 32000-2 §11.3.4's current blending colour space, as much of it as the rules need.
///
/// Two fields rather than one because the colour subclauses ask two different questions of the same
/// space: section 6.2.4.3 asks which family it is device independent in, and section 6.2.4.2 asks
/// which profile it is, so that a colour space using the same profile can be told from one that
/// does not.
#[derive(Clone, Default)]
struct Blending {
    /// What kind of space it is.
    kind: Option<SpaceKind>,
    /// Its profile, where the space is an `ICCBased` one.
    profile: Option<IccProfile>,
}

/// What kind of colour space a `cs` or `CS` operator left in force.
///
/// Three cases rather than the space itself, because only three things are asked of it: whether
/// a `scn` operand names a pattern, whether a painting operator is painting in ISO 32000-2
/// §8.6.8's initial `DeviceGray`, and — recorded at selection time — which device space it was.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Selected {
    /// The initial colour space of §8.4.1's graphics state, which no operator has replaced.
    ///
    /// Table 51 gives the colour space parameter an initial value of `DeviceGray`, so a
    /// painting operator that runs before any `cs`, `g`, `rg` or `k` is painting in a device
    /// colour space the file never named — and ISO 19005 section 6.2.4.3 restricts a use, not a
    /// mention.
    #[default]
    Initial,
    /// A `Pattern` space, so the last name operand of `scn` names a pattern resource.
    Pattern,
    /// Any other space an operator selected.
    Plain,
    /// An `ICCBased` space that leads to no profile stream, whose operands are counted
    /// ([`Survey::spaces_without_a_profile`]).
    WithoutAProfile(MissingProfile),
}

/// The operators this walk acts on. Everything else is a boundary that clears the operands.
enum Operator {
    /// `q`
    Save,
    /// `Q`
    Restore,
    /// `Tf`
    SetFont,
    /// `BT`, `ET`, `Td`, `TD`, `Tm` or `T*`: each begins or ends a text object or sets the text
    /// matrix from the line matrix, so no later glyph is placed from where a show left it.
    Position {
        /// Whether it is `TD`, which Table 106 gives "the same effect as this code: - t y TL
        /// t x t y Td", so that it sets the text leading too.
        sets_leading: bool,
    },
    /// `TL`, which sets the text leading (ISO 32000-2 §9.3.5).
    SetLeading,
    /// `Tr`
    SetRenderMode,
    /// `Tj`, `TJ`, `'` or `"`.
    Show {
        /// Whether the operator starts a line first, as `'` and `"` do, setting the text
        /// matrix from the line matrix (ISO 32000-2 §9.4.3, Table 107).
        starts_line: bool,
        /// Whether the operator sets the word and character spacing from its operands, which
        /// `"` does (ISO 32000-2 §9.4.3, Table 107).
        sets_spacing: bool,
    },
    /// `Tc` or `Tw`, with which of the two.
    SetSpacing {
        /// Whether it is `Tw`, the word spacing.
        word: bool,
    },
    /// `Do`
    Invoke,
    /// `gs`
    SetGraphicsState,
    /// `cs` or `CS`, with which of the two.
    SetSpace { stroking: bool },
    /// `sc`, `scn`, `SC` or `SCN`, with which of the two.
    SetColour { stroking: bool },
    /// `g`, `G`, `rg`, `RG`, `k` or `K`.
    SetDeviceColour {
        /// Which device space the operator names.
        family: DeviceFamily,
        /// Whether it is the upper-case, stroking form.
        stroking: bool,
    },
    /// `sh`
    Shade,
    /// `ri`
    SetRenderingIntent,
    /// A path-painting operator, and which of fill and stroke it marks with.
    Paint {
        /// Whether it fills.
        fill: bool,
        /// Whether it strokes.
        stroke: bool,
    },
    /// `BI`, whose data is not a token stream.
    InlineImage,
    /// `BMC` or `BDC`, which open one of §14.6.1's marked-content sequences.
    ///
    /// The two are one case because what they open is the same; the difference is only whether
    /// a property list stands between the tag and the operator, which the operands say.
    BeginMarked,
    /// `EMC`, which closes the innermost open sequence.
    EndMarked,
    /// `DP`, §14.6.1's marked-content *point* with a property list.
    ///
    /// A point encloses nothing, so it opens no sequence and covers no string. It is here for
    /// its property list alone, which ISO 19005-2 section 6.7.4 binds exactly as a sequence's.
    MarkedPoint,
    /// Any other operator.
    Other,
}

impl Operator {
    /// The operator's own keyword, or the family's name where this walk keeps one case for
    /// several keywords — enough for the ledger to say what made a selection.
    const fn label(&self) -> &'static str {
        match self {
            Self::Save => "q",
            Self::Restore => "Q",
            Self::SetFont => "Tf",
            Self::SetRenderMode => "Tr",
            Self::Show { .. } => "a text-showing operator",
            Self::Invoke => "Do",
            Self::SetGraphicsState => "gs",
            Self::SetSpace { stroking: true } => "CS",
            Self::SetSpace { stroking: false } => "cs",
            Self::SetColour { stroking: true } => "SC or SCN",
            Self::SetColour { stroking: false } => "sc or scn",
            Self::SetDeviceColour { .. } => "a device colour operator",
            Self::Shade => "sh",
            Self::SetRenderingIntent => "ri",
            Self::Paint { .. } => "a path-painting operator",
            Self::InlineImage => "BI",
            Self::BeginMarked => "BMC or BDC",
            Self::EndMarked => "EMC",
            Self::MarkedPoint => "DP",
            // `Tc` and `Tw` share the word the ledger's twin spells for the operators a walk does
            // not select a resource through.
            Self::SetSpacing { .. } | Self::Position { .. } | Self::SetLeading | Self::Other => {
                "an operator this walk ignores"
            }
        }
    }
}

/// One step of the walk: an operand worth keeping, an operator, or the end.
enum Step {
    /// A name operand.
    Name(Vec<u8>),
    /// An integer operand.
    Integer(i64),
    /// An integer operand too large for `i64`, which the reader hands over as the run it is
    /// (`ContentReader::with_runs_as_written`), saturated at `i128`'s bounds.
    WideInteger(i128),
    /// A real operand, kept for its magnitude alone; see [`ContentLiterals`].
    Real(f64),
    /// A string operand, which only a text-showing operator takes.
    Text(Vec<u8>),
    /// An operator, which consumes the operands before it, and what its table says it takes
    /// (`pdf_model::content::grammar`, ADR 3541).
    Operator(Operator, Option<pdf_model::content::grammar::Signature>),
    /// A keyword ISO 32000's operator summary does not list, which consumes them too.
    Unlisted(Vec<u8>),
    /// A dictionary operand's `<<`, which only §14.6.2's property list is written as.
    ///
    /// The tokens of it are not steps: [`Walk::run`] reads them into a dictionary with
    /// `pdf_model::content::reader::inline_dictionary`, which is the interpreter's own reader of
    /// this construction rather than a second one.
    Dictionary,
    /// An array's `[` or `]`, which the grammar counts as the interpreter does: a keyword between
    /// them is no operator (`pdf_model::content::grammar`, ADR 3629).
    ArrayBracket {
        /// Whether it is the `[`.
        opens: bool,
    },
    /// An operand of a kind no rule here reads.
    Other,
    /// The content stream ended.
    End,
}

/// Whether what the survey's readers found lexing is kept, for the hexadecimal walk and
/// the exemption's names to take (ADR 6221).
///
/// Not in an encrypted document: a reader here decrypts a page's `/Contents` under the role
/// it is reached in (ADR 3241), and those two decode the stream through
/// `Document::decoded_stream_data`, which need not choose the same crypt filter — so the bytes
/// lexed here are not known to be theirs.
fn keeps_lexing(document: &Document) -> bool {
    !document.is_encrypted()
}

/// Reads one token and reduces it to what the walk needs.
fn next_step(reader: &mut ContentReader<'_, true>) -> Step {
    reader.with_token(|token| match token {
        None => Step::End,
        Some(Token::Name(name)) => Step::Name(name),
        Some(Token::Integer(value)) => Step::Integer(value),
        Some(Token::Real(value)) => Step::Real(value),
        Some(Token::String(text)) => Step::Text(text),
        Some(Token::Keyword(word)) => keyword_step(word),
        Some(Token::DictOpen) => Step::Dictionary,
        Some(Token::ArrayOpen) => Step::ArrayBracket { opens: true },
        Some(Token::ArrayClose) => Step::ArrayBracket { opens: false },
        Some(_) => Step::Other,
    })
}

/// One bare keyword, as an operator, an operand, or a word no operator summary lists.
fn keyword_step(word: &[u8]) -> Step {
    if let Some(operator) = keyword(word) {
        return Step::Operator(operator, pdf_model::content::grammar::signature(word));
    }
    // §7.3.2's booleans and §7.3.9's null are *objects*, and the lexer hands every keyword over
    // the same way — so they arrive here looking like operators and are not. A `BDC` property
    // list written inline is where a content stream states one.
    if matches!(word, b"true" | b"false" | b"null") {
        return Step::Other;
    }
    if let Some(value) = wide_integer(word) {
        return Step::WideInteger(value);
    }
    Step::Unlisted(word.to_vec())
}

/// The integer a keyword spells where it is ISO 32000-2 §7.3.3's integer form — "one or more
/// decimal digits optionally preceded by a sign" — and `None` for any other word.
///
/// The reader hands such a run over as a keyword only where `i64` cannot hold it, so this is
/// what reads the digits back: `i128` holds the 34 of `475121`'s content stream, and a longer
/// run is held at the bound of its sign, which every limit of ISO 19005-2 section 6.1.13 is far
/// inside (ADR 3393).
fn wide_integer(word: &[u8]) -> Option<i128> {
    let digits = word
        .strip_prefix(b"-")
        .or_else(|| word.strip_prefix(b"+"))
        .unwrap_or(word);
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let negative = word.first() == Some(&b'-');
    let text = std::str::from_utf8(word).ok()?;
    Some(
        text.parse::<i128>()
            .unwrap_or(if negative { i128::MIN } else { i128::MAX }),
    )
}

/// Which operator a content-stream keyword is, or `None` where no operator summary lists it.
///
/// # Why every operator is named here, including the ones this walk ignores
///
/// The arms below fall into two halves. The first is the operators the survey *acts* on. The second
/// names every remaining operator of the base standard's operator summary and does nothing with it
/// — and it is there because the `None` case is itself an answer somebody asks for: ISO 19005-2
/// Section 6.2.2 and ISO 19005-4 section 6.2.2 forbid a content stream to use an operator the base
/// standard does not define, and [`Survey::unlisted_operators`] is how that is reported.
///
/// **The two editions' summaries hold the same operators**, checked entry by entry: ISO 32000-2
/// Annex A's Table A.1 and ISO 32000-1:2008 Annex A's Table A.1 each list the same 73, differing
/// only in how they annotate `F` — obsolete in the first edition, deprecated in the second. So
/// one table serves both parts of ISO 19005, and a caller does not have to ask which edition its
/// target points at. Were a later edition to add or drop one, this would become two tables and
/// the reporting would have to carry which.
///
/// Deciding it *here* rather than in the requirement is a measured choice. A rule that judged the
/// operators would need the walk to report every one it read, and deduplicating a set of
/// operators per page over ISO 32000-2's own eight million content tokens costs more than the
/// whole survey does; filtering in the one `match` the walk already runs costs the arms below and
/// an allocation per word that no summary lists, which an ordinary document never pays at all.
fn keyword(word: &[u8]) -> Option<Operator> {
    let operator = match word {
        b"q" => Operator::Save,
        b"Q" => Operator::Restore,
        b"Tf" => Operator::SetFont,
        b"Tr" => Operator::SetRenderMode,
        b"BT" | b"ET" | b"Td" | b"Tm" | b"T*" => Operator::Position {
            sets_leading: false,
        },
        b"TD" => Operator::Position { sets_leading: true },
        b"TL" => Operator::SetLeading,
        b"Tj" | b"TJ" => Operator::Show {
            starts_line: false,
            sets_spacing: false,
        },
        b"'" => Operator::Show {
            starts_line: true,
            sets_spacing: false,
        },
        b"\"" => Operator::Show {
            starts_line: true,
            sets_spacing: true,
        },
        b"Tc" => Operator::SetSpacing { word: false },
        b"Tw" => Operator::SetSpacing { word: true },
        b"Do" => Operator::Invoke,
        b"gs" => Operator::SetGraphicsState,
        b"cs" => Operator::SetSpace { stroking: false },
        b"CS" => Operator::SetSpace { stroking: true },
        b"sc" | b"scn" => Operator::SetColour { stroking: false },
        b"SC" | b"SCN" => Operator::SetColour { stroking: true },
        b"g" => device_colour(DeviceFamily::Gray, false),
        b"G" => device_colour(DeviceFamily::Gray, true),
        b"rg" => device_colour(DeviceFamily::Rgb, false),
        b"RG" => device_colour(DeviceFamily::Rgb, true),
        b"k" => device_colour(DeviceFamily::Cmyk, false),
        b"K" => device_colour(DeviceFamily::Cmyk, true),
        b"sh" => Operator::Shade,
        b"ri" => Operator::SetRenderingIntent,
        b"f" | b"F" | b"f*" => Operator::Paint {
            fill: true,
            stroke: false,
        },
        b"S" | b"s" => Operator::Paint {
            fill: false,
            stroke: true,
        },
        b"B" | b"B*" | b"b" | b"b*" => Operator::Paint {
            fill: true,
            stroke: true,
        },
        b"BI" => Operator::InlineImage,
        b"BDC" | b"BMC" => Operator::BeginMarked,
        b"EMC" => Operator::EndMarked,
        b"DP" => Operator::MarkedPoint,
        // The rest of Table A.1, in the order the table prints them. Nothing here changes the
        // state this walk carries; they are listed so that the fall-through means what it says.
        b"BX" | b"c" | b"cm" | b"d" | b"d0" | b"d1" | b"EI" | b"EX" | b"h" | b"i" | b"ID"
        | b"j" | b"J" | b"l" | b"m" | b"M" | b"MP" | b"n" | b"re" | b"Ts" | b"Tz" | b"v" | b"w"
        | b"W" | b"W*" | b"y" => Operator::Other,
        _ => return None,
    };
    Some(operator)
}

/// One of the six operators that names a device colour space and sets a colour in it.
const fn device_colour(family: DeviceFamily, stroking: bool) -> Operator {
    Operator::SetDeviceColour { family, stroking }
}

/// One open marked-content sequence, as much of its property list as the rules here read.
///
/// ISO 32000-2 §14.6.1's sequences nest, and what encloses a string is what decides whether
/// §14.9.4's replacement text covers it — so this is a stack entry and not a flag.
#[derive(Clone, Copy, Default)]
struct Mark {
    /// Whether this sequence settles the question for what it encloses.
    ///
    /// True where its property list states `/ActualText`, and **also** where the list is one
    /// this walk could not read — a named property list the resources do not define, or a value
    /// that is no dictionary. The two are one field because they have one consequence: a rule
    /// that may not invent a failure has to stay silent for both.
    settles: bool,
    /// Whether its property list was read and states an `/ActualText` text string.
    replaces: bool,
    /// §14.7.5.4's `/MCID`, where the property list states one, with the stream it stands in.
    identifier: Option<MarkedIdentifier>,
    /// How many sequences opened under this one were not given a stack entry of their own.
    ///
    /// [`MAX_MARK_DEPTH`] bounds the stack, and a bound that simply dropped an open sequence
    /// would leave its `EMC` to close somebody else's. So the drop is counted here and the
    /// `EMC` spends the count instead — and [`Mark::settles`] is set at the same moment, which
    /// makes everything under the bound silent rather than reported against a sequence this
    /// walk stopped following.
    suppressed: u32,
}

/// What one code of a Type 3 font selects, as §9.6.4's `Encoding` and `CharProcs` state it.
#[derive(Clone, Copy)]
enum Glyph {
    /// The glyph procedure, an object of its own.
    Procedure(ObjectId),
    /// No procedure: the name the code maps to is not in `CharProcs`, so nothing runs.
    Absent,
    /// The code cannot be followed: no `Differences` entry names it, or the procedure is
    /// written directly in `CharProcs`.
    Unknown,
}

/// The state one document's walk carries across its content streams.
struct Walk<'a> {
    /// The document being walked.
    document: &'a Document,
    /// Which nested streams have been walked, on which page and in which starting state, so one
    /// reached twice in the same state is read once ([`begun`]).
    ///
    /// Each record keeps the spaces its own walk began in, and `as_drawn` judges a stream begun
    /// in two in neither (ADR 3697).
    visited: BTreeMap<begun::Visit, begun::Visited>,
    /// For each record of [`Survey::streams`], the nested streams its walk reached, opened or
    /// met again, and whether each began in its starting leading.
    ///
    /// A stream invoked a second time on one page in the same starting state is not walked again
    /// ([`Self::visited`]), so what the second invocation changes about the leading it starts
    /// in is also a change for every stream it reached in that leading, and this is how the
    /// revisit finds them (2391-Y19).
    ///
    /// Each parent holds a stream once for each way it began it, however often it was invoked:
    /// a form whose content is `/In Do` repeated is one entry, so what a revisit walks is
    /// bounded by the records and not by the invocations (2474-G03).
    reached: BTreeMap<usize, BTreeSet<Reached>>,
    /// The nested streams being walked where the walk stands, innermost last: each one's record,
    /// and the leading it began in.
    walking: Vec<(Option<usize>, Leading)>,
    /// How many nested streams have been opened.
    opened: usize,
    /// How many more tokens may be read.
    budget: u64,
    /// How many more bytes of distinct shown strings may be kept; see [`SHOWN_BUDGET`].
    shown_budget: usize,
    /// How many more bytes of `/ActualText` may be kept; see [`ACTUAL_TEXT_BUDGET`].
    actual_text_budget: usize,
    /// The marked-content sequences open where the walk is standing, outermost first.
    ///
    /// One stack for the whole walk rather than one per stream, because a form `XObject`
    /// invoked between a `BDC` and its `EMC` draws *inside* that sequence: §8.10.1 runs its
    /// content where the `Do` stands. Each stream remembers the depth it found and truncates
    /// back to it when it ends, so an unbalanced stream cannot close its caller's sequences.
    marks: Vec<Mark>,
    /// Which observations have already been recorded, so that a repeat costs nothing.
    ///
    /// A page that paints ten thousand red rectangles selects `DeviceRGB` ten thousand times
    /// under one resource dictionary, and every one of those observations carries the same
    /// answer to every question a requirement asks. Keeping them all cost ISO 32000-2's own
    /// specification 317 127 colour records where 25 distinct ones say the same thing; the set
    /// is what turns that into an allocation nobody pays for.
    seen: BTreeSet<Observation>,
    /// ISO 32000-2 §7.8.3's resource dictionary of the page being walked, inherited entries in.
    ///
    /// What a form `XObject` or a Type 3 font stating no `/Resources` of its own is read against
    /// — the page's, which the clause names, and not the stream that invoked it, which is the
    /// same dictionary only until a form is nested in a form. Set by [`Walk::page`] and read by
    /// [`Walk::form`] and [`Walk::type3`]; a tiling pattern gets neither (ADR 1059). Shared with
    /// the page that holds it rather than copied from it (ADR 2588).
    page_resources: Arc<Dictionary>,
    /// A show the last operator ran under an undefined font with a spacing in force, which moved
    /// the position where the reader did not; the stream's loop takes it and records it only if a
    /// later glyph is placed from that position ([`MovingShow`]).
    displacing: Option<MovingShow>,
    /// For each Type 3 font stating no `/Resources`, the glyph procedure each of its 256 codes
    /// selects, worked out once per font ([`Survey::type3_glyphs_shown`]).
    type3_codes: BTreeMap<ObjectId, Vec<Glyph>>,
    /// Every named resource looked up, where [`Survey::ledgered`] asked for them.
    ///
    /// `None` for every other caller, and then the cost is one test per lookup. The ledger is
    /// `pdf_model`'s type rather than one of this crate's so that the two walks record the same
    /// fact in the same shape, which is what makes them comparable at all.
    ledger: Option<Ledger>,
    /// What has been found so far.
    survey: Survey,
}

/// What makes one observation different from another, for the set above.
///
/// Deliberately *not* the witness: two `DeviceRGB` selections on one page differ in where they
/// stand in the content stream and in nothing a requirement or a report can read, because
/// [`Where`] names a page rather than an operator.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Observation {
    /// A device colour space selection.
    Colour(
        usize,
        DeviceFamily,
        Route,
        &'static str,
        DefaultSpace,
        Option<SpaceKind>,
    ),
    /// A transparency group's colour space.
    Group(usize, SpaceKind, DefaultSpace, Option<SpaceKind>),
    /// A named resource the resources in force did not define.
    Missing(usize, &'static str, String),
    /// The same, for one content stream: the page, the category, the name and the stream object.
    MissingIn(usize, &'static str, Vec<u8>, Option<ObjectId>),
    /// A text-showing operator under a missing font that moved more than the widths: the page,
    /// the font name and the stream object.
    MovingShow(usize, Vec<u8>, Option<ObjectId>),
    /// A rendering intent operator's operand.
    Intent(usize, Vec<u8>),
    /// An `ICCBased` colour space selection, by the route, the profile and the blending profile.
    Icc(
        usize,
        &'static str,
        Route,
        Option<ObjectId>,
        Option<ObjectId>,
        Option<SpaceKind>,
    ),
    /// A painting operator marking in an `ICCBased` CMYK space, with the overprint parameters
    /// and the default that made it one, if one did.
    Overprint(usize, &'static str, bool, bool, i64, Option<ThroughDefault>),
    /// A painting operator marking in `DeviceCMYK` under a non-zero mode with overprinting on,
    /// by the graphics state that set the mode and whether four components were blending.
    ProcessOverprint(usize, bool, Option<ObjectId>, bool),
    /// A keyword no operator summary lists, by the page, the kind of stream and the stream that used it.
    Operator(usize, &'static str, Option<ObjectId>, Vec<u8>),
    /// An `/ActualText` value written inline, by the page that drew it.
    ActualText(usize, Vec<u8>),
    /// A `/Lang` a marked-content property list stated, by the page that stated it.
    Language(usize, Result<Vec<u8>, &'static str>),
}

/// Which of [`ContentLiterals`]' two length extremes an operand widens.
#[derive(Debug, Clone, Copy)]
enum Extent {
    /// A string operand's length in bytes.
    String,
    /// A name operand's length in bytes, its escapes already expanded.
    Name,
}

/// The content stream [`Walk::run`] is reading.
///
/// Two of the fields travel together because [`Walk::look_up`] needs both: the description a
/// finding prints, and the entry in [`Survey::streams`] to mark when the stream names a resource.
#[derive(Clone, Copy)]
struct Origin {
    /// What kind of content stream it is, for the sentence a finding prints.
    what: &'static str,
    /// Its entry in [`Survey::streams`], where one fitted within [`MAX_OBSERVATIONS`].
    record: Option<usize>,
    /// Whether the resources [`Walk::run`] reads it against are its own explicitly associated
    /// dictionary rather than one it fell back on. See [`DefaultSpace`].
    explicitly_associated: bool,
    /// The stream object, where it is one; `None` for a page's own content.
    object: Option<ObjectId>,
}

/// What the open marked-content sequences say of every string one text-showing operator draws.
struct Enclosure<'m> {
    /// Whether no sequence was read to state an `/ActualText` ([`Replacement::unreplaced`]).
    unreplaced: bool,
    /// Whether nothing encloses the strings ([`Replacement::bare`]).
    bare: bool,
    /// The sequences whose identifiers are still to be asked: none where one settled the question.
    sequences: &'m [Mark],
}

impl<'m> Enclosure<'m> {
    /// Reads `marks`, the stack of open sequences.
    fn of(marks: &'m [Mark]) -> Self {
        let settled = marks.iter().any(|mark| mark.settles);
        Self {
            unreplaced: !marks.iter().any(|mark| mark.replaces),
            bare: !settled && !marks.iter().any(|mark| mark.identifier.is_some()),
            sequences: if settled { &[] } else { marks },
        }
    }
}

/// Widens what is known about one string by one showing of it.
///
/// See [`Replacement`].
fn widen(replacement: &mut Replacement, painted: bool, enclosure: &Enclosure<'_>) {
    replacement.painted |= painted;
    replacement.unreplaced |= enclosure.unreplaced;
    replacement.bare |= enclosure.bare;
    for identifier in enclosure
        .sequences
        .iter()
        .filter_map(|mark| mark.identifier)
    {
        if replacement.identifiers.contains(&identifier) {
            continue;
        }
        if replacement.identifiers.len() >= MAX_IDENTIFIERS {
            replacement.elided = true;
            break;
        }
        replacement.identifiers.push(identifier);
    }
}

/// The cut a requirement records where it needed the identifiers [`MAX_IDENTIFIERS`] dropped from
/// one string ([`Replacement::elided`]).
///
/// Not recorded by the walk, because most strings shown under that many sequences — a bullet, a
/// page number — hold no character any requirement asks an identifier for.
pub(crate) fn identifiers_dropped() -> Cut {
    // not a repair: a bound of this crate's own, and a usize past u64 does not exist on any target.
    let limit = u64::try_from(MAX_IDENTIFIERS).unwrap_or(u64::MAX);
    Cut {
        bound: &repairs::SURVEY_IDENTIFIERS,
        at: Site::WholeFile,
        spent: limit.saturating_add(1),
        limit,
    }
}

/// The operands standing before an operator that this walk keeps.
struct Operands<'a> {
    /// The names, at most the first two.
    names: &'a [Vec<u8>],
    /// Every string operand, which is what a text-showing operator draws.
    strings: &'a [Vec<u8>],
    /// How many numbers stand among the operands.
    numbers: usize,
    /// The last integer.
    integer: Option<i64>,
    /// Whether any numeric operand was other than zero: what `Tc` and `Tw` set, and what `"`
    /// sets them to.
    nonzero: bool,
    /// Whether [`Self::strings`] holds every string operand, which it does not once the walk's
    /// budget for kept strings ran out.
    strings_complete: bool,
    /// §14.6.2's property list, where one was written into the operands rather than named.
    property: Option<&'a Dictionary>,
    /// Whether the last operand is a name and another operand stands before it, which is where
    /// `BDC` names a property list (ADR 3396).
    named_property: bool,
    /// The last two numbers, oldest first, `None` for one the reader does not read as a double:
    /// what `TL` and `TD` set the leading from. `None` where the grammar found the operator not
    /// run as written, every repair but §9.4.1's and §7.8.2's operands left over denying it (ADR
    /// 3801).
    setting_leading: Option<&'a [Option<f64>]>,
}

impl Operands<'_> {
    /// The first name operand, which `Tf`, `Do`, `gs`, `cs` and `sh` each take.
    fn first(&self) -> Option<&Vec<u8>> {
        self.names.first()
    }

    /// The last name operand, which is where `scn` states a pattern.
    fn last(&self) -> Option<&Vec<u8>> {
        self.names.last()
    }
}

/// What stood where a marked-content operator's property list belongs.
///
/// The read case is a [`Cow`] so that the common one costs nothing: a property list written into
/// the operands is already built and is lent, where one named through the resources has to be
/// resolved out of the document and is owned.
enum PropertyList<'a> {
    /// None was written: `BMC`, or a `BDC` whose operands state no list.
    Absent,
    /// One this walk read, whether it was written inline or named through the resources.
    Read(Cow<'a, Dictionary>),
    /// One it could not: a name the resources do not define, or a value that is no dictionary.
    Unreadable,
}

/// Where in the document the walk is standing.
struct Context<'a> {
    /// The resource dictionary in force.
    resources: &'a Dictionary,
    /// §8.6.5.6's three default colour spaces, as the resources in force state them.
    ///
    /// Read once when the stream is opened rather than once per colour operator, and that is a
    /// measured decision: ISO 32000-2's own specification selects a device colour space 317 127
    /// times over its 1 023 pages, and resolving `/ColorSpace` out of the resources at each of
    /// them clones a dictionary that cannot have changed — the resource dictionary in force is
    /// fixed for the length of one content stream. Indexed by [`DeviceFamily::index`].
    defaults: [DefaultSpace; 3],
    /// The zero-based index of the page the content is drawn on.
    page: usize,
    /// How many nested streams deep the walk is.
    depth: u32,
    /// What kind of content stream is being read, for the sentence a finding prints.
    what: &'static str,
    /// The stream's entry in [`Survey::streams`], for [`Walk::look_up`] to mark.
    record: Option<usize>,
    /// The stream object, where it is one; `None` for a page's own content.
    object: Option<ObjectId>,
    /// How deep [`Walk::marks`] was when this content stream began; see [`Walk::run`].
    marks_base: usize,
}

/// Whether a dictionary's `BM` entry sets a blend mode other than `Normal`.
///
/// ISO 32000-2 Annex Q.2's fourth condition, applied to the two dictionaries that carry the
/// entry: a graphics state parameter dictionary (§8.4.5) and, since PDF 2.0, an annotation
/// (§12.5.2). `Compatible` is treated as `Normal` because §11.3.5 defines it as that mode under
/// its older name, so a file that states it has not asked for a blend at all.
///
/// The array form decides by the one mode it selects, which ISO 32000-2 §11.6.3 fixes:
///
/// > If encountered, a PDF processor shall use the first blend mode in the array that it
/// > recognizes (or Normal if it recognizes none of them).
///
/// A later entry is never the mode in force, so it cannot make the element transparent.
fn blends(document: &Document, dict: &Dictionary) -> bool {
    let other_than_normal =
        |mode: &[u8]| mode != b"Normal".as_slice() && mode != b"Compatible".as_slice();
    match &document.get_key(dict, "BM") {
        Object::Array(modes) => modes
            .iter()
            .find_map(|mode| {
                document
                    .resolve(mode)
                    .as_name()
                    .map(|name| name.as_bytes().to_vec())
                    .filter(|name| crate::table::graphics::BLEND_MODES.contains(&name.as_slice()))
            })
            .is_some_and(|mode| other_than_normal(&mode)),
        stated => stated
            .as_name()
            .is_some_and(|mode| other_than_normal(mode.as_bytes())),
    }
}

/// Whether a number-valued entry is present and less than one, for Annex Q.2's `ca` and `CA`.
fn below_one(object: &Object) -> bool {
    object.as_number().is_some_and(|value| value < 1.0)
}

/// Whether a colour space nests past [`MAX_SPACE_DEPTH`], which is recorded as a cut.
fn space_too_deep(document: &Document, depth: usize) -> bool {
    let deep = depth > MAX_SPACE_DEPTH;
    if deep {
        document.record_cut(Cut {
            bound: &repairs::SURVEY_SPACE_DEPTH,
            at: Site::WholeFile,
            // not a repair: both are this walk's own counts, never a value the file states, and a
            // usize past u64 does not exist on any target.
            spent: u64::try_from(depth).unwrap_or(u64::MAX),
            limit: u64::try_from(MAX_SPACE_DEPTH).unwrap_or(u64::MAX),
        });
    }
    deep
}

/// Resolves a colour space operand to the object that defines it.
///
/// A `cs` operand is either one of §8.6.8's four family names — which name the space directly, and
/// are [`pdf_model::colour::reserved`]'s to list — or a key into the `/ColorSpace` subdictionary of
/// the resources (§7.8.3). A key that reaches nothing is answered as it stands, so that a name this
/// reader draws as a device family all the same, `/RGB`, is still classified as that family.
fn resolve_space(
    document: &Document,
    object: &Object,
    resources: &Dictionary,
    depth: usize,
) -> Object {
    if space_too_deep(document, depth) {
        return Object::Null;
    }
    let resolved = document.resolve(object);
    let Some(name) = resolved.as_name() else {
        return resolved;
    };
    if pdf_model::colour::reserved(name.as_bytes()) {
        return resolved;
    }
    let table = document.get_key(resources, "ColorSpace");
    let Some(entry) = table.as_dict().and_then(|table| table.get_by_name(name)) else {
        return resolved;
    };
    resolve_space(document, entry, resources, depth.saturating_add(1))
}

/// Whether a resolved colour space is a `Pattern` space: §8.7.3.
fn is_pattern(document: &Document, space: &Object) -> bool {
    match space {
        Object::Name(name) => name.as_bytes() == b"Pattern",
        Object::Array(items) => items
            .first()
            .map(|first| document.resolve(first))
            .and_then(|first| first.as_name().map(|name| name.as_bytes() == b"Pattern"))
            .unwrap_or(false),
        _ => false,
    }
}

/// What a colour space object is, for the requirements that tell device spaces from CIE-based
/// ones.
///
/// Names are looked up in the resources' `/ColorSpace` subdictionary, an `Indexed` space answers
/// with its base and a `Pattern` space with its underlying space, because ISO 19005 section 6.2.4.5
/// makes the requirements of section 6.2.4 apply to exactly those.
pub(crate) fn classify(
    document: &Document,
    space: &Object,
    resources: &Dictionary,
    depth: usize,
) -> SpaceKind {
    if space_too_deep(document, depth) {
        return SpaceKind::Unknown;
    }
    let space = resolve_space(document, space, resources, 0);
    match &space {
        Object::Name(name) => match name.as_bytes() {
            b"DeviceGray" | b"G" => SpaceKind::Device(DeviceFamily::Gray),
            b"DeviceRGB" | b"RGB" => SpaceKind::Device(DeviceFamily::Rgb),
            b"DeviceCMYK" | b"CMYK" => SpaceKind::Device(DeviceFamily::Cmyk),
            _ => SpaceKind::Unknown,
        },
        Object::Array(items) => classify_array(document, items, resources, depth),
        _ => SpaceKind::Unknown,
    }
}

/// Every device colour space one colour space object reaches, and by which route.
///
/// A device space names itself; an `Indexed` or `Pattern` space is asked for the space beneath it,
/// which ISO 19005 section 6.2.4.5 makes subject to the same restrictions; a `Separation` or
/// `DeviceN` space is asked for its alternate, which section 6.2.4.4 makes subject to section
/// 6.2.4.3.
pub(crate) fn device_uses(
    document: &Document,
    space: &Object,
    resources: &Dictionary,
) -> Vec<(DeviceFamily, Route)> {
    let mut found = Vec::new();
    collect_uses(document, space, resources, Route::Direct, 0, &mut found);
    found
}

/// The device colour space a `JPXDecode` image that states no `/ColorSpace` effectively uses,
/// where it uses one: ISO 19005-2 section 6.2.8.3 and ISO 19005-4 section 6.2.7.3's second route
/// to the device colour requirements (ADR 1399).
///
/// The colour specification read is the one those subclauses have a conforming reader use: the
/// only one, or the one marked best at an `APPROX` of 1 — and where the data marks none or
/// several of them, the first, which ISO/IEC 15444-1:2000 I.5.3.3 has a JP2 reader use and whose
/// ambiguity the one-best row reports. It is a device space in two cases:
///
/// - **Enumerated CMYK (12)**, which ITU-T T.801 Table M.25 defines as ink coverages for a
///   printing device rather than as a calibrated space, and which §7.4.9 admits by name.
/// - **No specification a processor is obliged to support**: none at all, a method other than
///   the enumerated and the two ICC ones, or an enumerated space off T.801 M.9.2.4's list and not
///   CMYK. §7.4.9's last sentence then decides: "If no supported colour space is found, the
///   colour space used shall be DeviceGray , DeviceRGB , or DeviceCMYK , depending on the whether
///   the number of ordinary channels in the JPEG 2000 data is 1, 3, or 4."
///
/// A stencil mask has no colour space, and data that is not JPEG 2000 is reported by its own rows.
#[expect(
    clippy::doc_markdown,
    reason = "the comment quotes §7.4.9 verbatim, and a quotation is not marked up"
)]
fn jpeg2000_device_family(document: &Document, stream: &Stream) -> Option<DeviceFamily> {
    /// T.801 M.9.2.4's enumerated spaces, which a processor is obliged to support.
    const OBLIGED: [u32; 8] = [14, 16, 17, 18, 19, 20, 21, 24];
    /// ISO 32000-2 §7.4.9's enumerated CMYK.
    const CMYK: u32 = 12;
    if document.get_key(&stream.dict, "ImageMask") == Object::Boolean(true) {
        return None;
    }
    let image = document.image_stream(stream)?;
    if image.codec.as_deref() != Some(b"JPXDecode".as_slice()) {
        return None;
    }
    let headers = pdf_model::jpeg2000::Headers::parse(&image.data).ok()?;
    let stated = headers
        .first_layer
        .as_ref()
        .map(|layer| layer.colour.as_slice())
        .filter(|colour| !colour.is_empty())
        .unwrap_or(&headers.colour);
    let best: Vec<_> = stated
        .iter()
        .filter(|colour| colour.approximation == 1)
        .collect();
    let selected = match best.as_slice() {
        [only] => Some(*only),
        _ => stated.first(),
    };
    let supported = selected.is_some_and(|colour| match colour.enumerated {
        Some(space) => space == CMYK || OBLIGED.contains(&space),
        None => matches!(
            colour.method,
            pdf_model::jpeg2000::ColourSpecification::RESTRICTED_ICC
                | pdf_model::jpeg2000::ColourSpecification::ANY_ICC
        ),
    });
    if selected.and_then(|colour| colour.enumerated) == Some(CMYK) {
        return Some(DeviceFamily::Cmyk);
    }
    if supported {
        return None;
    }
    match headers.colour_channels()? {
        1 => Some(DeviceFamily::Gray),
        3 => Some(DeviceFamily::Rgb),
        4 => Some(DeviceFamily::Cmyk),
        _ => None,
    }
}

/// One colour space object's contribution to [`device_uses`].
fn collect_uses(
    document: &Document,
    space: &Object,
    resources: &Dictionary,
    route: Route,
    depth: usize,
    found: &mut Vec<(DeviceFamily, Route)>,
) {
    if space_too_deep(document, depth) {
        return;
    }
    let space = resolve_space(document, space, resources, 0);
    let deeper = depth.saturating_add(1);
    let items = match &space {
        Object::Name(_) => {
            if let SpaceKind::Device(family) = classify(document, &space, resources, depth) {
                found.push((family, route));
            }
            return;
        }
        Object::Array(items) => items,
        _ => return,
    };
    let Some(family) = items.first().map(|first| document.resolve(first)) else {
        return;
    };
    let Some(family) = family.as_name().map(|name| name.as_bytes().to_vec()) else {
        return;
    };
    match family.as_slice() {
        b"DeviceGray" | b"G" => found.push((DeviceFamily::Gray, route)),
        b"DeviceRGB" | b"RGB" => found.push((DeviceFamily::Rgb, route)),
        b"DeviceCMYK" | b"CMYK" => found.push((DeviceFamily::Cmyk, route)),
        b"Indexed" | b"I" | b"Pattern" => {
            if let Some(base) = items.get(1) {
                collect_uses(document, base, resources, route.under(), deeper, found);
            }
        }
        // §8.6.6.4, Table 74: the alternate space is the third element of both arrays.
        b"Separation" | b"DeviceN" => {
            if let Some(alternate) = items.get(2) {
                collect_uses(
                    document,
                    alternate,
                    resources,
                    Route::Alternate,
                    deeper,
                    found,
                );
            }
        }
        _ => {}
    }
}

/// The array form of a colour space: §8.6, Table 61.
fn classify_array(
    document: &Document,
    items: &[Object],
    resources: &Dictionary,
    depth: usize,
) -> SpaceKind {
    let Some(family) = items.first().map(|first| document.resolve(first)) else {
        return SpaceKind::Unknown;
    };
    let Some(family) = family.as_name().map(|name| name.as_bytes().to_vec()) else {
        return SpaceKind::Unknown;
    };
    let deeper = depth.saturating_add(1);
    match family.as_slice() {
        b"DeviceGray" | b"G" => SpaceKind::Device(DeviceFamily::Gray),
        b"DeviceRGB" | b"RGB" => SpaceKind::Device(DeviceFamily::Rgb),
        b"DeviceCMYK" | b"CMYK" => SpaceKind::Device(DeviceFamily::Cmyk),
        b"CalGray" => SpaceKind::Independent(Some(DeviceFamily::Gray)),
        b"CalRGB" => SpaceKind::Independent(Some(DeviceFamily::Rgb)),
        // §8.6.5.4's Lab has three components and is not an RGB-based space, and §11.3.4 bars
        // it from being a blending space at all — so it is independent of no family.
        b"Lab" => SpaceKind::Independent(None),
        b"ICCBased" => SpaceKind::Independent(icc_components(document, items.get(1))),
        b"Indexed" | b"I" => items.get(1).map_or(SpaceKind::Unknown, |base| {
            classify(document, base, resources, deeper)
        }),
        b"Pattern" => items.get(1).map_or(SpaceKind::Unknown, |base| {
            classify(document, base, resources, deeper)
        }),
        b"Separation" | b"DeviceN" => SpaceKind::Colourant,
        _ => SpaceKind::Unknown,
    }
}

/// Which family an `ICCBased` space's component count corresponds to: §8.6.5.5, Table 66's `N`.
fn icc_components(document: &Document, stream: Option<&Object>) -> Option<DeviceFamily> {
    let stream = document.resolve(stream?);
    let Object::Stream(stream) = stream else {
        return None;
    };
    icc_family(document, &stream.dict)
}

/// The same, from the profile stream's dictionary.
fn icc_family(document: &Document, dict: &Dictionary) -> Option<DeviceFamily> {
    match document.get_key(dict, "N").as_integer() {
        Some(1) => Some(DeviceFamily::Gray),
        Some(3) => Some(DeviceFamily::Rgb),
        Some(4) => Some(DeviceFamily::Cmyk),
        _ => None,
    }
}

/// Every `ICCBased` profile one colour space object reaches, and by which route.
///
/// The `ICCBased` twin of [`device_uses`], and deliberately the same shape: the three subclauses
/// that restrict a colour space restrict it wherever it stands, and each of the three routes is a
/// different clause's business. Section 6.2.4.5 sends the base of an `Indexed` and the underlying
/// space of a `Pattern` to the rest of section 6.2.4; section 6.2.4.4 sends a `Separation`'s or
/// `DeviceN`'s alternate space there in the same words.
///
/// **The alternate used to be left out, and that was a misreading.** The argument for leaving it
/// out was that a colourant space paints through its tint transform rather than in the alternate
/// directly, so an alternate profile is a use that never happened. But ISO 32000-2 §8.6.6.4 is
/// explicit that the tint transform's output *is* interpreted in the alternate space, which is why
/// the sibling rule over device colours has always counted an alternate `DeviceCMYK` as a use of
/// `DeviceCMYK` — and ISO 19005-4 section 6.2.4.4 says in one sentence that the alternate space
/// shall obey all the restrictions of section 6.2.4.2 and section 6.2.4.3, without distinguishing
/// them. The corpus's `6-2-4-4-t01-fail-i` and `-fail-j` are exactly this case, and were missed for
/// as long as the two halves of section 6.2.4.4 were read differently.
fn icc_uses(
    document: &Document,
    space: &Object,
    resources: &Dictionary,
) -> Vec<(IccProfile, Route)> {
    let mut found = Vec::new();
    collect_icc(document, space, resources, Route::Direct, 0, &mut found);
    found
}

/// One colour space object's contribution to [`icc_uses`].
fn collect_icc(
    document: &Document,
    space: &Object,
    resources: &Dictionary,
    route: Route,
    depth: usize,
    found: &mut Vec<(IccProfile, Route)>,
) {
    if space_too_deep(document, depth) {
        return;
    }
    let space = resolve_space(document, space, resources, 0);
    let Object::Array(items) = &space else {
        return;
    };
    let Some(family) = items.first().map(|first| document.resolve(first)) else {
        return;
    };
    let Some(family) = family.as_name().map(|name| name.as_bytes().to_vec()) else {
        return;
    };
    let deeper = depth.saturating_add(1);
    match family.as_slice() {
        b"ICCBased" => {
            if let Some(profile) = icc_entry(document, items.get(1)) {
                found.push((profile, route));
            }
        }
        b"Indexed" | b"I" | b"Pattern" => {
            if let Some(base) = items.get(1) {
                collect_icc(document, base, resources, route.under(), deeper, found);
            }
        }
        // §8.6.6.4, Table 74: the alternate space is the third element of both arrays.
        b"Separation" | b"DeviceN" => {
            if let Some(alternate) = items.get(2) {
                collect_icc(
                    document,
                    alternate,
                    resources,
                    Route::Alternate,
                    deeper,
                    found,
                );
            }
        }
        _ => {}
    }
}

/// The `ICCBased` array without a profile stream that one colour space object reaches, and by
/// which route: [`icc_uses`]' walk, for the arrays that one passes over.
fn use_without_a_profile(
    document: &Document,
    space: &Object,
    resources: &Dictionary,
) -> Option<(MissingProfile, Route)> {
    let (mut space, mut route) = (space.clone(), Route::Direct);
    for depth in 0.. {
        if space_too_deep(document, depth) {
            return None;
        }
        let Object::Array(items) = resolve_space(document, &space, resources, 0) else {
            return None;
        };
        if let Some(missing) = MissingProfile::of(document, &items) {
            return Some((missing, route));
        }
        let family = items.first().map(|first| document.resolve(first));
        let below = match family
            .as_ref()
            .and_then(Object::as_name)
            .map(Name::as_bytes)
        {
            Some(b"Indexed" | b"I" | b"Pattern") => {
                route = route.under();
                items.get(1)
            }
            // §8.6.6.4, Table 74: the alternate space is the third element of both arrays.
            Some(b"Separation" | b"DeviceN") => {
                route = Route::Alternate;
                items.get(2)
            }
            _ => None,
        };
        space = below?.clone();
    }
    None
}

/// The second element of an `ICCBased` array, as the profile it names.
fn icc_entry(document: &Document, entry: Option<&Object>) -> Option<IccProfile> {
    let entry = entry?;
    let id = crate::named(document, entry);
    let Object::Stream(stream) = document.resolve(entry) else {
        return None;
    };
    let family = icc_family(document, &stream.dict);
    Some(IccProfile { id, stream, family })
}

/// The profile an `ICCBased` colour space is formed from, where the space is one.
///
/// The single-answer form [`record_group_space`](Walk::record_group_space) needs for §11.3.4's
/// blending colour space, which is a device or CIE-based space and never a colourant one — so
/// unlike [`icc_uses`] it does not follow an alternate, and the two are not the same question.
fn icc_profile(
    document: &Document,
    space: &Object,
    resources: &Dictionary,
    depth: usize,
) -> Option<IccProfile> {
    if space_too_deep(document, depth) {
        return None;
    }
    let space = resolve_space(document, space, resources, 0);
    let Object::Array(items) = &space else {
        return None;
    };
    let family = items.first().map(|first| document.resolve(first))?;
    let family = family.as_name()?.as_bytes().to_vec();
    match family.as_slice() {
        b"ICCBased" => {
            let entry = items.get(1)?;
            let id = crate::named(document, entry);
            let Object::Stream(stream) = document.resolve(entry) else {
                return None;
            };
            let family = icc_family(document, &stream.dict);
            Some(IccProfile { id, stream, family })
        }
        b"Indexed" | b"I" | b"Pattern" => {
            icc_profile(document, items.get(1)?, resources, depth.saturating_add(1))
        }
        _ => None,
    }
}

/// Whether §11.3.4's current blending colour space has four components: `DeviceCMYK`, or an
/// `ICCBased` CMYK space, the two a page or group composites in a press through.
const fn blends_in_four_components(blending: &Blending) -> bool {
    matches!(
        blending.kind,
        Some(
            SpaceKind::Device(DeviceFamily::Cmyk)
                | SpaceKind::Independent(Some(DeviceFamily::Cmyk))
        )
    )
}

/// Whether a resolved colour space paints in `DeviceCMYK` as ISO 32000-2 §11.7.4.3's NOTE 2 reads
/// "current colour space": stated, the base of an `Indexed` space, or the alternate a
/// `Separation` or `DeviceN` space reverts to.
///
/// A `Separation` naming `All` or `None` never reverts (§8.6.6.4), so it is not counted; any other
/// reverts where the device lacks its colourants, which is a fact about the device, so it is
/// (ADR 1978).
fn reaches_process_cmyk(document: &Document, space: &Object, depth: usize) -> bool {
    if space_too_deep(document, depth) {
        return false;
    }
    let space = document.resolve(space);
    if let Some(name) = space.as_name() {
        return matches!(name.as_bytes(), b"DeviceCMYK" | b"CMYK");
    }
    let Object::Array(items) = &space else {
        return false;
    };
    let family = items.first().map(|first| document.resolve(first));
    let next = depth.saturating_add(1);
    match family
        .as_ref()
        .and_then(Object::as_name)
        .map(Name::as_bytes)
    {
        Some(b"Indexed" | b"I") => items
            .get(1)
            .is_some_and(|base| reaches_process_cmyk(document, base, next)),
        Some(b"Separation") => {
            let colourant = items.get(1).map(|name| document.resolve(name));
            let never_reverts = colourant
                .as_ref()
                .and_then(Object::as_name)
                .is_some_and(|name| matches!(name.as_bytes(), b"All" | b"None"));
            !never_reverts
                && items
                    .get(2)
                    .is_some_and(|alternate| reaches_process_cmyk(document, alternate, next))
        }
        Some(b"DeviceN") => items
            .get(2)
            .is_some_and(|alternate| reaches_process_cmyk(document, alternate, next)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use pdf_syntax::{Dictionary, Document, Object};

    use super::{DeviceFamily, Replacement, Route, SpaceKind, Survey, Walk, classify, device_uses};
    use pdf_model::content::grammar::Spaces;
    use std::collections::{BTreeMap, BTreeSet};

    /// A file assembled from object bodies, with a cross-reference table over them.
    ///
    /// The walk's whole subject is what a real content stream does, so the shortest honest
    /// fixture is a real file the real parser opens.
    fn document_of(objects: &[&str]) -> Document {
        use std::fmt::Write as _;
        let mut out = String::from("%PDF-2.0\n");
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            let number = index.saturating_add(1);
            let _ = writeln!(out, "{number} 0 obj {body} endobj");
        }
        let start = out.len();
        let size = objects.len().saturating_add(1);
        let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer << /Size {size} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
        );
        Document::open(out.into_bytes()).unwrap_or_else(|_| Document::empty())
    }

    /// One page whose content and resources are the test's, with a stream of the right length.
    fn page_with(content: &str, page_extra: &str, more: &[&str]) -> Document {
        let stream = format!(
            "<< /Length {} >> stream\n{content}\nendstream",
            content.len()
        );
        let page = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 4 0 R {page_extra} >>"
        );
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            page,
            stream,
        ];
        objects.extend(more.iter().map(|body| (*body).to_owned()));
        let borrowed: Vec<&str> = objects.iter().map(String::as_str).collect();
        document_of(&borrowed)
    }

    /// An array object written as source, for the classifier's tests.
    fn parsed(document: &Document, index: usize) -> Object {
        document.get(pdf_syntax::ObjectId::new(
            u32::try_from(index).unwrap_or(1),
            0,
        ))
    }

    /// Section 6.2.4.4's alternate space and section 6.2.4.5's base are found, and each says how it
    /// was reached — which is what makes the three subclauses three rows over one walk.
    #[test]
    fn a_device_space_carries_the_route_that_reached_it() {
        let document = document_of(&[
            "<< /Type /Catalog >>",
            "[/Indexed /DeviceRGB 1 <00>]",
            "[/Separation /Spot /DeviceCMYK 5 0 R]",
            "[/ICCBased 6 0 R]",
            "<< /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >>",
            "<< /N 3 /Length 0 >> stream\n\nendstream",
        ]);
        let resources = Dictionary::new();
        assert_eq!(
            device_uses(&document, &parsed(&document, 2), &resources),
            vec![(DeviceFamily::Rgb, Route::Underlying)],
            "an Indexed base is section 6.2.4.5's underlying space"
        );
        assert_eq!(
            device_uses(&document, &parsed(&document, 3), &resources),
            vec![(DeviceFamily::Cmyk, Route::Alternate)],
            "a Separation's third element is section 6.2.4.4's alternate space"
        );
        assert!(
            device_uses(&document, &parsed(&document, 4), &resources).is_empty(),
            "an ICCBased space is not a device space at all"
        );
        assert_eq!(
            classify(&document, &parsed(&document, 4), &resources, 0),
            SpaceKind::Independent(Some(DeviceFamily::Rgb)),
            "three components make it the RGB-based space section 6.2.4.3's second licence names"
        );
    }

    /// A name is a key into the resources' `/ColorSpace`, and one that reaches nothing is a
    /// resource ISO 19005-4 section 6.2.2 says the dictionary should have defined.
    #[test]
    fn a_colour_space_name_is_resolved_through_the_resources_and_a_miss_is_reported() {
        let document = page_with(
            "/CS0 cs 0 0 0 sc /Missing cs",
            "/Resources << /ColorSpace << /CS0 /DeviceRGB >> >>",
            &[],
        );
        let survey = Survey::of(&document);
        assert_eq!(
            survey
                .device_colours()
                .iter()
                .filter(|colour| colour.family == DeviceFamily::Rgb)
                .count(),
            1,
            "the named space is DeviceRGB"
        );
        let missing: Vec<&str> = survey
            .missing_resources()
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        assert_eq!(missing, vec!["Missing"]);
    }

    /// §14.6.2's named property list is a resource of the `/Properties` category (§7.8.3's
    /// Table 34), so a `BDC` or `DP` naming one the resources do not define is a miss, and an
    /// inline list or a defined name is not (`doc/adr/2684`).
    #[test]
    fn a_property_list_name_nothing_defines_is_reported_undefined() {
        let document = page_with(
            "/OC /MC0 BDC EMC /OC /Here BDC EMC /Span << /MCID 0 >> BDC EMC /Pt /Gone DP",
            "/Resources << /Properties << /Here 5 0 R >> >>",
            &["<< /Type /OCMD >>"],
        );
        let survey = Survey::of(&document);
        let missing: Vec<(&str, &str)> = survey
            .missing_resources()
            .iter()
            .map(|entry| (entry.category, entry.name.as_str()))
            .collect();
        assert_eq!(missing, vec![("Properties", "MC0"), ("Properties", "Gone")]);
        assert!(
            survey
                .opened_streams()
                .iter()
                .all(|opened| opened.referenced),
            "a named property list is a resource the stream references"
        );
    }

    /// ISO 32000-2 §7.3.9 makes a reference to a nonexistent object null and a null entry the
    /// same as none, so a name whose entry is either is reported as one the resources do not
    /// define, and a name whose reference reaches an object is not (`doc/adr/2550`).
    #[test]
    fn a_name_whose_entry_is_null_or_names_no_object_is_reported_undefined() {
        let document = page_with(
            "/Here gs /Gone gs /Null gs",
            "/Resources << /ExtGState << /Here 5 0 R /Gone 99 0 R /Null null >> >>",
            &["<< /Type /ExtGState >>"],
        );
        let survey = Survey::of(&document);
        let missing: Vec<&str> = survey
            .missing_resources()
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        assert_eq!(missing, vec!["Gone", "Null"]);
    }

    /// §8.6.5.6's default is read from the resources in force, and only its own family's key.
    #[test]
    fn the_default_in_force_is_reported_beside_the_colour_it_would_license() {
        let document = page_with(
            "1 0 0 rg 0 0 1 1 re B",
            "/Resources << /ColorSpace << /DefaultRGB [/CalRGB << /WhitePoint [1 1 1] >>] >> >>",
            &[],
        );
        let survey = Survey::of(&document);
        let rgb = survey
            .device_colours()
            .iter()
            .find(|colour| colour.family == DeviceFamily::Rgb)
            .expect("the rg operator selects DeviceRGB");
        let calibrated = Some(SpaceKind::Independent(Some(DeviceFamily::Rgb)));
        assert_eq!(rgb.default.in_force, calibrated);
        assert_eq!(
            rgb.default.explicit, calibrated,
            "the page states its own Resources, so the two readings agree"
        );
        let gray = survey
            .device_colours()
            .iter()
            .find(|colour| colour.family == DeviceFamily::Gray)
            .expect("B strokes as well as fills, in §8.6.8's initial DeviceGray");
        assert_eq!(gray.default.in_force, None, "no DefaultGray is in force");
    }

    /// `TechNote 0010` A028: a form `XObject` stating no `Resources` reads no default at all.
    ///
    /// The two fields of [`DefaultSpace`] part company exactly here, which is the whole reason
    /// the type has two: the page's `DefaultGray` is what the resources in force say, and it is
    /// not defined in any dictionary explicitly associated with the form's own content stream.
    #[test]
    fn a_form_that_states_no_resources_reads_no_default_colour_space() {
        let inner = "0 g 0 0 1 1 re f";
        let form = format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] /Length {} >> \
             stream\n{inner}\nendstream",
            inner.len()
        );
        let document = page_with(
            "/Fm0 Do",
            "/Resources << /ColorSpace << /DefaultGray [/CalGray << /WhitePoint [1 1 1] >>] >> \
             /XObject << /Fm0 5 0 R >> >>",
            &[&form],
        );
        let survey = Survey::of(&document);
        let gray = survey
            .device_colours()
            .iter()
            .find(|colour| colour.family == DeviceFamily::Gray)
            .expect("the form's `g` operator selects DeviceGray");
        assert_eq!(
            gray.default.in_force,
            Some(SpaceKind::Independent(Some(DeviceFamily::Gray))),
            "the page's dictionary is what §8.6.5.6 alone would read"
        );
        assert_eq!(
            gray.default.explicit, None,
            "A028: the form has no explicitly associated resources dictionary"
        );
    }

    /// §11.6.5.1's mask group is a transparency group `XObject`, so a colour it paints is a use of
    /// that colour space, found from the `gs` that sets the mask (ADR 2263) — and only from there:
    /// the same page without the `gs` reaches no `DeviceRGB` at all.
    #[test]
    fn a_soft_masks_group_is_walked_from_the_graphics_state_that_sets_it() {
        let inner = "1 0 0 rg 0 0 1 1 re f";
        let group = format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] /Group << /S /Transparency \
             /CS /DeviceGray >> /Length {} >> stream\n{inner}\nendstream",
            inner.len()
        );
        let resources = "/Resources << /ExtGState << /GS0 << /SMask << /S /Luminosity \
                         /G 5 0 R >> >> >> >>";
        let rgb = |content: &str| {
            let document = page_with(content, resources, &[&group]);
            Survey::of(&document)
                .device_colours()
                .iter()
                .filter(|colour| colour.family == DeviceFamily::Rgb)
                .count()
        };
        assert_eq!(
            rgb("/GS0 gs 0 g 0 0 1 1 re f"),
            1,
            "the mask's `rg` is found"
        );
        assert_eq!(
            rgb("0 g 0 0 1 1 re f"),
            0,
            "no mask is set, so none is walked"
        );
    }

    /// A stream with its `/Length` stated, its dictionary's other entries `entries`.
    fn stream_object(entries: &str, data: &str) -> String {
        format!(
            "<< {entries} /Length {} >> stream\n{data}\nendstream",
            data.len()
        )
    }

    /// Annex Q.5 on the route Table 57's `/Font` opens (2271-B01, ADR 3790): a Type 3 font a
    /// `gs` selects is used for rendering like one `Tf` selects, so a glyph procedure painting
    /// at `ca` 0.5 makes the page transparent on either route.
    #[test]
    fn a_type3_font_a_graphics_state_selects_has_its_glyphs_walked() {
        let font = "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1 1] /FontMatrix [1 0 0 1 0 0] \
                    /CharProcs << /a 6 0 R >> /Encoding << /Differences [97 /a] >> /FirstChar 97 \
                    /LastChar 97 /Widths [1] /Resources << /ExtGState << /H << /ca 0.5 >> >> >> >>";
        let glyph = stream_object("", "1 0 0 0 0 0 d0 /H gs 0 0 1 1 re f");
        let resources = "/Resources << /ExtGState << /GS0 << /Font [5 0 R 12] >> >> /Font << \
                         /F1 5 0 R >> >>";
        for content in ["/GS0 gs BT (a) Tj ET", "BT /F1 12 Tf (a) Tj ET"] {
            let document = page_with(content, resources, &[font, &glyph]);
            assert!(
                Survey::of(&document).page_is_transparent(0),
                "the glyph procedure is not walked after {content}"
            );
        }
    }

    /// Annex Q.3 for a form a soft mask's group draws and the page then draws itself (2271-B02,
    /// ADR 3790): the mask's walk takes back what it found, so the page's own walk of the form
    /// must still happen, and the form's `ca` 0.5 makes the page transparent.
    #[test]
    fn a_form_a_mask_group_drew_is_walked_again_for_the_page() {
        let group = stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 1 1] /Group << /S /Transparency /CS \
             /DeviceGray >> /Resources << /XObject << /Fm 6 0 R >> >>",
            "/Fm Do",
        );
        let form = stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 1 1] /Resources << /ExtGState << /T << \
             /ca 0.5 >> >> >>",
            "/T gs 0 0 1 1 re f",
        );
        let resources = "/Resources << /ExtGState << /GS0 << /SMask << /S /Luminosity /G 5 0 R \
                         >> >> >> /XObject << /Fm 6 0 R >> >>";
        let masked_first = page_with("q /GS0 gs Q /Fm Do", resources, &[&group, &form]);
        assert!(Survey::of(&masked_first).page_is_transparent(0));
        let only_the_mask = page_with("q /GS0 gs Q", resources, &[&group, &form]);
        assert!(
            !Survey::of(&only_the_mask).page_is_transparent(0),
            "a mask set and nothing painted under it marks no element (ADR 2994)"
        );
    }

    /// §8.7.3.1's step b) for Annex Q.2's pattern route (2271-B03, ADR 3790): a tiling cell is
    /// painted under the state its parent stream began in, so a `ca` 0.5 in force at `scn` and
    /// restored to 1 before the fill leaves no element transparent; one in force when the
    /// parent began is the cell's.
    #[test]
    fn a_tiling_cell_is_judged_from_the_state_its_parent_began_in() {
        let pattern = stream_object(
            "/PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 1 1] /XStep 1 /YStep 1 \
             /Resources << >>",
            "0 0 1 1 re f",
        );
        let form = stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 1 1] /Resources << /Pattern << /P0 5 0 R \
             >> /ExtGState << /Whole << /ca 1 >> >> >>",
            "/Pattern cs /P0 scn /Whole gs 0 0 1 1 re f",
        );
        let resources = "/Resources << /ExtGState << /Half << /ca 0.5 >> /Whole << /ca 1 >> >> \
                         /Pattern << /P0 5 0 R >> /XObject << /Fm 6 0 R >> >>";
        let restored = page_with(
            "/Half gs /Pattern cs /P0 scn /Whole gs 0 0 1 1 re f",
            resources,
            &[&pattern, &form],
        );
        assert!(!Survey::of(&restored).page_is_transparent(0));
        let inherited = page_with("/Half gs /Fm Do", resources, &[&pattern, &form]);
        assert!(
            Survey::of(&inherited).page_is_transparent(0),
            "the form began at ca 0.5, and so does its pattern's cell"
        );
    }

    /// The leading each form record states for `page`, the form `/Fm` being object 5.
    fn form_leadings(page: &str) -> Vec<Option<f32>> {
        let form = stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 1 1] /Resources << >>",
            "T* 0 0 1 1 re f",
        );
        let document = page_with(page, "/Resources << /XObject << /Fm 5 0 R >> >>", &[&form]);
        Survey::of(&document)
            .opened_streams()
            .iter()
            .filter(|opened| opened.what == "a form XObject")
            .map(|opened| opened.leading)
            .collect()
    }

    /// ISO 32000-2 §8.10.1 has a form inherit the graphics state at its `Do`, Table 103's text
    /// leading with it (`doc/adr/3893`): 0 at a page's start, what `TL` sets, `-ty` after Table
    /// 106's `TD`, what §8.4.2's `Q` restores, each in single precision; none after two leadings,
    /// a `TL` the reader repaired (§7.8.2's wrong type, ADR 3801's condition) or one whose operand
    /// is no number the lexer reads whole.
    #[test]
    fn a_form_records_the_leading_in_force_at_its_do() {
        let cases: [(&str, &[Option<f32>]); 9] = [
            ("/Fm Do", &[Some(0.0)]),
            ("14 TL /Fm Do", &[Some(14.0)]),
            ("1 2 14.5 TL /Fm Do", &[Some(14.5)]),
            ("10 100 TD /Fm Do", &[Some(-100.0)]),
            ("14 TL q 30 TL Q /Fm Do", &[Some(14.0)]),
            ("0.1 TL /Fm Do", &[Some(0.1)]),
            ("14 TL /Fm Do 20 TL /Fm Do", &[None]),
            ("14 TL /N TL /Fm Do", &[None]),
            ("14 TL 12pt TL /Fm Do", &[None]),
        ];
        for (page, expected) in cases {
            assert_eq!(form_leadings(page), expected, "{page}");
        }
    }

    /// A form nested in a form inherits the leading in force at the inner `Do`, which the outer
    /// form's own `TL` set.
    #[test]
    fn a_nested_form_inherits_the_leading_its_parent_states() {
        let inner = stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 1 1] /Resources << >>",
            "T* 0 0 1 1 re f",
        );
        let outer = stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 1 1] /Resources << /XObject << /In 5 0 R              >> >>",
            "7 TL /In Do",
        );
        let document = page_with(
            "14 TL /Out Do",
            "/Resources << /XObject << /Out 6 0 R >> >>",
            &[&inner, &outer],
        );
        let leadings: Vec<_> = Survey::of(&document)
            .opened_streams()
            .iter()
            .filter(|opened| opened.what == "a form XObject")
            .map(|opened| (opened.object, opened.leading))
            .collect();
        assert_eq!(
            leadings,
            [
                (Some(pdf_syntax::ObjectId::new(6, 0)), Some(14.0)),
                (Some(pdf_syntax::ObjectId::new(5, 0)), Some(7.0)),
            ]
        );
    }

    /// The form records `page` leaves, the outer form `/Out` (object 6) stating `outer` and
    /// invoking the inner form `/In` (object 5), whose content is `T* 0 0 1 1 re f`.
    fn nested_leadings(
        outer: &str,
        page: &str,
    ) -> Vec<(Option<pdf_syntax::ObjectId>, Option<f32>)> {
        let inner = stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 1 1] /Resources << >>",
            "T* 0 0 1 1 re f",
        );
        let outer = stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 1 1] /Resources << /XObject << /In 5 0 R \
             >> >>",
            outer,
        );
        let document = page_with(
            page,
            "/Resources << /XObject << /Out 6 0 R >> >>",
            &[&inner, &outer],
        );
        Survey::of(&document)
            .opened_streams()
            .iter()
            .filter(|opened| opened.what == "a form XObject")
            .map(|opened| (opened.object, opened.leading))
            .collect()
    }

    /// ISO 32000-2 §8.10.1 (2391-Y19): a form invoked twice on one page under two leadings
    /// begins in neither, and so does a form it invokes in the leading it began in, which the
    /// walk did not follow a second time; one whose leading the outer form set itself keeps it.
    #[test]
    fn a_second_leading_reaches_the_forms_its_form_invokes() {
        let (outer, inner) = (
            Some(pdf_syntax::ObjectId::new(6, 0)),
            Some(pdf_syntax::ObjectId::new(5, 0)),
        );
        assert_eq!(
            nested_leadings("/In Do", "14 TL /Out Do 20 TL /Out Do"),
            [(outer, None), (inner, None)],
            "the inner form inherits 14 and then 20"
        );
        assert_eq!(
            nested_leadings("7 TL /In Do", "14 TL /Out Do 20 TL /Out Do"),
            [(outer, None), (inner, Some(7.0))],
            "the outer form's own TL is in force at the inner Do both times"
        );
        assert_eq!(
            nested_leadings("/In Do", "14 TL /Out Do /Out Do"),
            [(outer, Some(14.0)), (inner, Some(14.0))],
            "one leading twice is one leading"
        );
    }

    /// 2474-G03: a page that invokes one form under two leadings again and again, over a form
    /// that invokes another many times, holds the form's every invocation of the other as one
    /// entry — where each invocation added one to a list every revisit walked whole.
    /// [`Walk::clear_leading`] walks from a record only as it clears it, so with one entry
    /// the clearing is one step a record.
    #[test]
    fn revisits_under_other_leadings_clear_each_record_once() {
        const INNER_CALLS: usize = 2_000;
        const PAGE_PAIRS: usize = 2_000;
        let inner = stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 1 1] /Resources << >>",
            "T* 0 0 1 1 re f",
        );
        let outer = stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 1 1] /Resources << /XObject << /In 5 0 R \
             >> >>",
            &"/In Do ".repeat(INNER_CALLS),
        );
        let document = page_with(
            &"14 TL /Out Do 20 TL /Out Do ".repeat(PAGE_PAIRS),
            "/Resources << /XObject << /Out 6 0 R >> >>",
            &[&inner, &outer],
        );
        let walk = Walk::over(&document, None, &BTreeMap::new());
        let entries: usize = walk.reached.values().map(BTreeSet::len).sum();
        assert_eq!(
            entries, 1,
            "the outer form reached the inner one, in its start, once"
        );
        let forms: Vec<_> = walk
            .survey
            .opened_streams()
            .iter()
            .filter(|opened| opened.what == "a form XObject")
            .map(|opened| opened.leading)
            .collect();
        assert_eq!(forms, [None, None], "both forms begin in neither leading");
    }

    /// What each form of [`nested_leadings`]'s shape began in, its inner form stroking
    /// `1 0 0 SC`: the colour spaces of every record.
    fn nested_spaces(outer: &str, page: &str) -> Vec<(Option<pdf_syntax::ObjectId>, Spaces)> {
        let inner = stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 1 1] /Resources << >>",
            "1 0 0 SC 0 0 1 1 re S",
        );
        let outer = stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 1 1] /Resources << /XObject << /In 5 0 R \
             >> >>",
            outer,
        );
        let document = page_with(
            page,
            "/Resources << /XObject << /Out 6 0 R >> >>",
            &[&inner, &outer],
        );
        Survey::of(&document)
            .opened_streams()
            .iter()
            .filter(|opened| opened.what == "a form XObject")
            .map(|opened| (opened.object, opened.began_in))
            .collect()
    }

    /// ISO 32000-2 §8.10.1 with §8.6.8 (ADR 4111): a form invoked a second time on one page in
    /// other colour spaces is walked again, and so is a form it invokes in spaces that differ
    /// from the first walk's — here the stroking space the outer form leaves inherited while it
    /// sets its own fill — so each start is judged and recorded. A form begun twice in the same
    /// spaces is walked once. The space a page begins in is another start than the same one
    /// selected by an operator, since only the first is recorded where it paints (ADR 9584).
    #[test]
    fn a_form_begun_in_other_spaces_is_walked_again_with_what_it_hands_them_to() {
        let (outer, inner) = (
            Some(pdf_syntax::ObjectId::new(6, 0)),
            Some(pdf_syntax::ObjectId::new(5, 0)),
        );
        let spaces = |stroke, fill| Spaces {
            stroke: Some(stroke),
            fill: Some(fill),
        };
        assert_eq!(
            nested_spaces("/DeviceRGB cs /In Do", "/Out Do /DeviceCMYK CS /Out Do"),
            [
                (outer, spaces(1, 1)),
                (inner, spaces(1, 3)),
                (outer, spaces(4, 1)),
                (inner, spaces(4, 3))
            ],
            "the inner form strokes in DeviceGray and then in DeviceCMYK"
        );
        assert_eq!(
            nested_spaces(
                "/DeviceRGB cs /In Do",
                "/DeviceGray CS /Out Do /DeviceGray CS /Out Do"
            ),
            [(outer, spaces(1, 1)), (inner, spaces(1, 3))],
            "one space twice is one walk"
        );
        assert_eq!(
            nested_spaces(
                "/DeviceRGB cs /DeviceRGB CS /In Do",
                "/Out Do /DeviceCMYK CS /Out Do"
            ),
            [
                (outer, spaces(1, 1)),
                (inner, spaces(3, 3)),
                (outer, spaces(4, 1))
            ],
            "the outer form sets both spaces itself, so the inner one begins in one state"
        );
    }

    /// ISO 32000-2 Annex Q.2's conditions, and the one that is not a condition.
    #[test]
    fn annex_q_finds_transparency_in_a_graphics_state_and_not_in_a_normal_blend() {
        let transparent = page_with(
            "/GS0 gs 0 0 1 1 re f",
            "/Resources << /ExtGState << /GS0 << /ca 0.5 >> >> >>",
            &[],
        );
        assert!(Survey::of(&transparent).page_is_transparent(0));

        let opaque = page_with(
            "/GS0 gs 0 0 1 1 re f",
            "/Resources << /ExtGState << /GS0 << /ca 1 /BM /Normal >> >> >>",
            &[],
        );
        assert!(!Survey::of(&opaque).page_is_transparent(0));
    }

    /// Annex Q.2 judges the state an element is painted under, and §8.4.5 has a `gs` set only
    /// the parameters its dictionary names: a later `ca 1` puts the fill alpha back, while a
    /// `gs` that names no alpha leaves the earlier one in force.
    #[test]
    fn annex_q_reads_the_state_each_gs_leaves_at_the_painting_operator() {
        let states = "/Resources << /ExtGState << /Half << /ca 0.5 >> /Whole << /ca 1 >> \
                      /Width << /LW 2 >> >> >>";
        let reset = page_with("/Half gs /Whole gs 0 0 1 1 re f", states, &[]);
        assert!(
            !Survey::of(&reset).page_is_transparent(0),
            "the painted path's fill alpha is one again"
        );
        let kept = page_with("/Half gs /Width gs 0 0 1 1 re f", states, &[]);
        assert!(
            Survey::of(&kept).page_is_transparent(0),
            "a gs naming no alpha leaves the half alpha in force"
        );
        let unpainted = page_with("/Half gs 0 0 1 1 re n", states, &[]);
        assert!(
            !Survey::of(&unpainted).page_is_transparent(0),
            "a path ended without painting renders no element"
        );
    }

    /// Annex Q.3: a form `XObject` that is a transparency group puts transparency on the page
    /// it is placed on, whatever its own content does.
    #[test]
    fn a_transparency_group_xobject_makes_its_page_transparent() {
        let document = page_with(
            "/Fm0 Do",
            "/Resources << /XObject << /Fm0 5 0 R >> >>",
            &["<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] \
               /Group << /S /Transparency /CS /DeviceRGB >> /Length 0 >> stream\n\nendstream"],
        );
        let survey = Survey::of(&document);
        assert!(survey.page_is_transparent(0));
        assert_eq!(
            survey.group_spaces().len(),
            1,
            "the group's CS is recorded so section 6.2.9's third paragraph can judge it"
        );
        assert_eq!(
            survey.group_spaces()[0].kind,
            SpaceKind::Device(DeviceFamily::Rgb)
        );
    }

    /// Annex Q.2's last paragraph: every annotation's appearance is processed as a form
    /// `XObject`, so a translucent graphics state inside one puts transparency on a page whose
    /// own content has none.
    #[test]
    fn annex_q_finds_transparency_inside_an_annotation_appearance() {
        let marks = "/GS0 gs 0 0 5 5 re f";
        let appearance = |state: &str| {
            format!(
                "<< /Type /XObject /Subtype /Form /BBox [0 0 5 5] \
                 /Resources << /ExtGState << /GS0 << {state} >> >> >> /Length {} >>\n\
                 stream\n{marks}\nendstream",
                marks.len()
            )
        };
        let annotation =
            "<< /Type /Annot /Subtype /Square /Rect [0 0 5 5] /F 4 /AP << /N 6 0 R >> >>";
        let translucent = appearance("/CA 0.25");
        let document = page_with("", "/Annots [5 0 R]", &[annotation, &translucent]);
        assert!(Survey::of(&document).page_is_transparent(0));

        let opaque = appearance("/CA 1");
        let document = page_with("", "/Annots [5 0 R]", &[annotation, &opaque]);
        assert!(
            !Survey::of(&document).page_is_transparent(0),
            "an alpha of one is not below one, so the appearance adds no transparency"
        );
    }

    /// Annex Q.2's pattern sentence: a Type 1 pattern is processed as a form `XObject`, so a
    /// blend mode set inside a tiling cell's content is transparency on the page it fills.
    #[test]
    fn annex_q_processes_a_tiling_pattern_as_a_form() {
        let cell = "/GS0 gs 0 0 1 1 re f";
        for (mode, expected) in [("/Multiply", true), ("/Normal", false)] {
            let pattern = format!(
                "<< /Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 1 1] \
                 /XStep 1 /YStep 1 /Resources << /ExtGState << /GS0 << /BM {mode} >> >> >> \
                 /Length {} >>\nstream\n{cell}\nendstream",
                cell.len()
            );
            let document = page_with(
                "/Pattern cs /P0 scn 0 0 10 10 re f",
                "/Resources << /Pattern << /P0 5 0 R >> >>",
                &[&pattern],
            );
            assert_eq!(
                Survey::of(&document).page_is_transparent(0),
                expected,
                "with {mode}"
            );
        }
    }

    /// Annex Q.4's two conditions on an image `XObject`: an `/SMask` that is a stream, and an
    /// `/SMaskInData` greater than zero — and the zero that is not one.
    #[test]
    fn annex_q_finds_transparency_in_an_images_mask_and_its_codestream_alpha() {
        let image = |extra: &str| {
            format!(
                "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray \
                 /BitsPerComponent 8 {extra} /Length 1 >>\nstream\n\x00\nendstream"
            )
        };
        let mask = "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray \
                    /BitsPerComponent 8 /Length 1 >>\nstream\n\x00\nendstream";
        let resources = "/Resources << /XObject << /Im0 5 0 R >> >>";
        for (extra, expected) in [
            ("/SMask 6 0 R", true),
            ("/SMaskInData 1", true),
            ("/SMaskInData 0", false),
            ("", false),
        ] {
            let body = image(extra);
            let document = page_with("/Im0 Do", resources, &[body.as_str(), mask]);
            assert_eq!(
                Survey::of(&document).page_is_transparent(0),
                expected,
                "with {extra:?}"
            );
        }
    }

    /// Annex Q.5: a Type 3 font's glyph procedures are processed as form `XObject`s, so a blend
    /// mode set inside one is transparency on the page that shows the glyph.
    #[test]
    fn annex_q_processes_a_type_3_glyph_procedure_as_a_form() {
        let glyph = "1 0 0 0 1 1 d1 /GS0 gs 0 0 1 1 re f";
        let procedure = format!("<< /Length {} >>\nstream\n{glyph}\nendstream", glyph.len());
        for (mode, expected) in [("/Screen", true), ("/Normal", false)] {
            let font = format!(
                "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1 1] \
                 /FontMatrix [1 0 0 1 0 0] /CharProcs << /a 6 0 R >> \
                 /Encoding << /Differences [97 /a] >> /FirstChar 97 /LastChar 97 \
                 /Widths [1] /Resources << /ExtGState << /GS0 << /BM {mode} >> >> >> >>"
            );
            let document = page_with(
                "BT /F1 1 Tf (a) Tj ET",
                "/Resources << /Font << /F1 5 0 R >> >>",
                &[font.as_str(), &procedure],
            );
            assert_eq!(
                Survey::of(&document).page_is_transparent(0),
                expected,
                "with {mode}"
            );
        }
    }

    /// ISO 32000-2 §11.6.6: an isolated group's own `CS` becomes the blending space, and a
    /// non-isolated one inherits the page's instead.
    #[test]
    fn only_an_isolated_group_replaces_the_blending_colour_space() {
        let page_group = "/Group << /S /Transparency /CS [/CalRGB << /WhitePoint [1 1 1] >>] >>";
        let form = |isolated: &str| {
            format!(
                "<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] \
                 /Group << /S /Transparency /CS /DeviceCMYK {isolated} >> \
                 /Length 9 >> stream\n1 0 0 rg\nendstream"
            )
        };
        for (isolated, expected) in [
            ("/I true", SpaceKind::Device(DeviceFamily::Cmyk)),
            ("", SpaceKind::Independent(Some(DeviceFamily::Rgb))),
        ] {
            let body = form(isolated);
            let document = page_with(
                "/Fm0 Do",
                &format!("/Resources << /XObject << /Fm0 5 0 R >> >> {page_group}"),
                &[body.as_str()],
            );
            let survey = Survey::of(&document);
            let inside = survey
                .device_colours()
                .iter()
                .find(|colour| colour.family == DeviceFamily::Rgb)
                .expect("the form's rg operator");
            assert_eq!(inside.blending, Some(expected), "with {isolated:?}");
        }
    }

    /// ISO 32000-2 §11.5.3 and Table 142: a luminosity soft mask's group is composited in its own
    /// `CS`, isolated or not, so a colour painted inside it blends there, and a colour painted on
    /// the page beside it does not.
    #[test]
    fn a_soft_masks_group_is_the_blending_space_of_what_it_paints_isolated_or_not() {
        let group = "<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] \
                     /Group << /S /Transparency /CS /DeviceCMYK >> \
                     /Length 3 >> stream\n0 g\nendstream";
        let document = page_with(
            "1 0 0 rg 0 0 1 1 re f /M gs 0 0 1 1 re f",
            "/Resources << /ExtGState << /M << /SMask << /S /Luminosity /G 5 0 R >> >> >> >>",
            &[group],
        );
        let survey = Survey::of(&document);
        let inside = survey
            .device_colours()
            .iter()
            .find(|colour| colour.family == DeviceFamily::Gray)
            .expect("the mask group's g operator");
        assert_eq!(inside.blending, Some(SpaceKind::Device(DeviceFamily::Cmyk)));
        let beside = survey
            .device_colours()
            .iter()
            .find(|colour| colour.family == DeviceFamily::Rgb)
            .expect("the page's rg operator");
        assert_eq!(beside.blending, None);
    }

    /// §8.6.8's initial colour space is a `DeviceGray` the file never named, and a page that
    /// paints without selecting one is painting in it.
    #[test]
    fn painting_without_selecting_a_space_is_a_use_of_the_initial_one() {
        let document = page_with("0 0 1 1 re f", "", &[]);
        let survey = Survey::of(&document);
        assert!(
            survey
                .device_colours()
                .iter()
                .any(|colour| colour.family == DeviceFamily::Gray && colour.via == Route::Direct),
            "the initial DeviceGray is what the fill was painted in"
        );
    }

    /// A text-showing operator run before any `Tf` uses the fill colour space as it would with a
    /// font (`doc/adr/3445`): section 6.2.4.3 asks which space an operator paints in, and mode
    /// 3, which paints nothing, uses none.
    #[test]
    fn text_shown_with_no_font_selected_uses_the_fill_colour_space() {
        for (content, used) in [("BT (a) Tj ET", true), ("BT 3 Tr (a) Tj ET", false)] {
            let document = page_with(content, "", &[]);
            let survey = Survey::of(&document);
            assert_eq!(
                survey
                    .device_colours()
                    .iter()
                    .any(|colour| colour.family == DeviceFamily::Gray),
                used,
                "{content}"
            );
        }
    }

    /// A font is recorded only where a show operator ran with it, which is the population
    /// `super::super::table::fonts`' embedding rule needs.
    #[test]
    fn a_font_is_rendered_only_when_a_show_operator_ran_with_it() {
        let document = page_with(
            "BT /F0 12 Tf (a) Tj 3 Tr /F1 12 Tf (b) Tj ET",
            "/Resources << /Font << /F0 5 0 R /F1 6 0 R >> >>",
            &[
                "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
                "<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>",
            ],
        );
        let survey = Survey::of(&document);
        let rendered: Vec<(&str, bool)> = survey
            .fonts()
            .map(|font| (font.name.as_str(), font.rendered))
            .collect();
        assert!(rendered.contains(&("F0", true)));
        assert!(
            rendered.contains(&("F1", false)),
            "rendering mode 3 marks nothing"
        );
    }

    /// A name that is not a colour space family is looked up, and `Name` is compared by bytes.
    /// ISO 19005 section 6.2.2 turns on two facts per stream, and ISO 32000-2 §7.8.3 is where the
    /// second of them is defined: only a page dictionary may reach its resources by
    /// inheritance, and even there the entry is not explicit.
    #[test]
    fn a_stream_is_reported_with_whether_it_named_a_resource_and_owned_its_dictionary() {
        // The page states its own resources; the form does not, and names a colour space
        // through them; the second form states none and names nothing.
        let document = page_with(
            "/X0 Do /X1 Do",
            "/Resources << /XObject << /X0 5 0 R /X1 6 0 R >> \
             /ColorSpace << /CS0 /DeviceRGB >> >>",
            &[
                "<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] /Length 12 >> stream\n\
                 /CS0 cs 0 sc\nendstream",
                "<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] /Length 8 >> stream\n\
                 0 0 1 rg\nendstream",
            ],
        );
        let survey = Survey::of(&document);
        let opened: Vec<(&str, bool, bool)> = survey
            .opened_streams()
            .iter()
            .map(|stream| (stream.what, stream.referenced, stream.own_resources))
            .collect();
        assert_eq!(
            opened,
            vec![
                ("the page content", true, true),
                ("a form XObject", true, false),
                ("a form XObject", false, false),
            ]
        );
    }

    /// A page that inherits its resources from an ancestor of the page tree has no `Resources`
    /// entry of its own, which is what ISO 32000-2 §7.8.3's first bullet permits and ISO 19005
    /// Section 6.2.2 withdraws.
    #[test]
    fn a_page_that_inherits_its_resources_does_not_own_them() {
        let document = document_of(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 \
             /Resources << /ColorSpace << /CS0 /DeviceRGB >> >> >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 4 0 R >>",
            "<< /Length 12 >> stream\n/CS0 cs 0 sc\nendstream",
        ]);
        let survey = Survey::of(&document);
        let opened = survey.opened_streams();
        assert_eq!(opened.len(), 1);
        assert!(opened[0].referenced, "the content names /CS0");
        assert!(
            !opened[0].own_resources,
            "the entry is on the page tree node rather than on the page"
        );
    }

    /// ISO 32000-2 §8.6.7 makes overprint mode act on a mark rather than on a selection, and
    /// Table 58 pairs `OP` with stroking and `op` with everything else.
    #[test]
    fn an_icc_cmyk_mark_carries_the_overprint_parameters_of_the_side_that_painted() {
        // Both spaces are the four-component ICCBased one; only the fill is painted.
        let document = page_with(
            "/GS0 gs /CS0 CS /CS0 cs 0 0 0 0 scn 0 0 1 1 re f",
            "/Resources << /ColorSpace << /CS0 [/ICCBased 5 0 R] >> \
             /ExtGState << /GS0 << /OP true /op false /OPM 1 >> >> >>",
            &["<< /N 4 /Length 4 >> stream\nabcd\nendstream"],
        );
        let survey = Survey::of(&document);
        let marks: Vec<(bool, bool, i64)> = survey
            .icc_cmyk_paints()
            .iter()
            .map(|paint| (paint.stroking, paint.overprinting, paint.mode))
            .collect();
        assert_eq!(
            marks,
            vec![(false, false, 1)],
            "the stroking space was never stroked with, and `op` governs the fill"
        );
    }

    /// ISO 32000-2 §8.6.7's mode reaches a `DeviceCMYK` mark, whether `k` states the space or a
    /// `Separation` reverts to it, and names the graphics state that set it; an `ICCBased` mark
    /// under the same state names it among the sources the converter changes (ADR 1978).
    #[test]
    fn a_process_cmyk_mark_under_overprint_mode_one_names_the_state_that_set_the_mode() {
        let document = page_with(
            "/GS0 gs 0 0 0 1 k 0 0 1 1 re f /CS1 cs 1 scn 0 0 1 1 re f \
             /CS0 cs 0 0 0 1 scn 0 0 1 1 re f /CS2 cs 1 scn 0 0 1 1 re f",
            "/Resources << /ColorSpace << /CS0 [/ICCBased 5 0 R] \
             /CS1 [/Separation /Black /DeviceCMYK 6 0 R] \
             /CS2 [/Separation /All /DeviceCMYK 6 0 R] >> /ExtGState << /GS0 7 0 R >> >>",
            &[
                "<< /N 4 /Length 4 >> stream\nabcd\nendstream",
                "<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0 0] /C1 [0 0 0 1] /N 1 >>",
                "<< /Type /ExtGState /OP true /OPM 1 >>",
            ],
        );
        let survey = Survey::of(&document);
        let state = Some(pdf_syntax::ObjectId::new(7, 0));
        let marks: Vec<(bool, Option<pdf_syntax::ObjectId>, bool)> = survey
            .process_cmyk_overprints()
            .iter()
            .map(|mark| (mark.stroking, mark.mode_set_by, mark.in_four_components))
            .collect();
        assert_eq!(
            marks,
            vec![(false, state, false)],
            "the k fill and the Black separation are one observation; All never reverts"
        );
        assert_eq!(
            survey
                .icc_overprint_mode_sources()
                .iter()
                .collect::<Vec<_>>(),
            vec![&state]
        );
        assert!(!survey.stopped_short());
    }

    /// Table 58: an `OP` entry with no `op` beside it sets both overprint parameters.
    #[test]
    fn an_overprint_entry_without_its_lower_case_twin_sets_both_parameters() {
        let document = page_with(
            "/GS0 gs /CS0 cs 0 0 0 0 scn 0 0 1 1 re f",
            "/Resources << /ColorSpace << /CS0 [/ICCBased 5 0 R] >> \
             /ExtGState << /GS0 << /OP true /OPM 1 >> >> >>",
            &["<< /N 4 /Length 4 >> stream\nabcd\nendstream"],
        );
        let survey = Survey::of(&document);
        let marks: Vec<(bool, bool, i64)> = survey
            .icc_cmyk_paints()
            .iter()
            .map(|paint| (paint.stroking, paint.overprinting, paint.mode))
            .collect();
        assert_eq!(marks, vec![(false, true, 1)]);
    }

    /// The selection is what ISO 19005-4 section 6.2.4.2's last requirement binds, so a profile
    /// that only sits in a resource dictionary is not one.
    #[test]
    fn an_icc_space_is_recorded_where_the_content_selects_it_and_not_where_it_only_sits() {
        let selected = page_with(
            "/CS0 cs 0 0 0 0 scn",
            "/Resources << /ColorSpace << /CS0 [/ICCBased 5 0 R] >> >>",
            &["<< /N 4 /Length 4 >> stream\nabcd\nendstream"],
        );
        let survey = Survey::of(&selected);
        assert_eq!(survey.icc_selections().len(), 1);
        assert_eq!(
            survey.icc_selections()[0].profile.family,
            Some(DeviceFamily::Cmyk)
        );
        let unused = page_with(
            "0 0 0 0 k",
            "/Resources << /ColorSpace << /CS0 [/ICCBased 5 0 R] >> >>",
            &["<< /N 4 /Length 4 >> stream\nabcd\nendstream"],
        );
        assert!(Survey::of(&unused).icc_selections().is_empty());
    }

    /// The names a `cs` operand may be without a resource entry are ISO 32000-2 §8.6.8's four: the
    /// three device families and `Pattern`, which take no parameters. Every other family is an array
    /// that a `ColorSpace` resource has to supply, and so is a resource name, as Table 92's three
    /// abbreviations are outside an inline image (§8.9.7, review 3171's G05).
    #[test]
    fn the_family_names_are_the_ones_the_base_standard_lets_a_stream_use_directly() {
        for direct in [&b"DeviceGray"[..], b"DeviceRGB", b"DeviceCMYK", b"Pattern"] {
            assert!(
                pdf_model::colour::reserved(direct),
                "{}",
                String::from_utf8_lossy(direct)
            );
        }
        for resource in [
            &b"CS0"[..],
            b"CalGray",
            b"CalRGB",
            b"Lab",
            b"ICCBased",
            b"Indexed",
            b"Separation",
            b"DeviceN",
            b"devicergb",
            b"G",
            b"RGB",
            b"CMYK",
        ] {
            assert!(
                !pdf_model::colour::reserved(resource),
                "{}",
                String::from_utf8_lossy(resource)
            );
        }
    }

    /// The three cases the operator table has to tell apart, and the one that is neither.
    #[test]
    fn a_keyword_is_an_operator_the_walk_acts_on_an_operator_it_ignores_or_neither() {
        let listed = page_with("q 1 0 0 1 0 0 cm 0 0 5 5 re f BX EX Q", "", &[]);
        assert!(
            Survey::of(&listed).unlisted_operators().is_empty(),
            "every one of these is in ISO 32000's operator summary, whether or not this walk \
             acts on it"
        );
        let unlisted = page_with("q BX UnknownOperator EX Q", "", &[]);
        let survey = Survey::of(&unlisted);
        assert_eq!(
            survey
                .unlisted_operators()
                .iter()
                .map(|found| found.spelling.clone())
                .collect::<Vec<_>>(),
            vec![b"UnknownOperator".to_vec()],
            "the compatibility brackets exempt nothing, which is what section 6.2.2 says in as \
            many \
             words"
        );
        // §7.3.2's booleans and §7.3.9's null reach the walk as keywords and are operands.
        let objects = page_with("/OC << /Off true /On false /Nul null >> BDC EMC", "", &[]);
        assert!(Survey::of(&objects).unlisted_operators().is_empty());
    }

    /// A run that opens with a number and spells none under ISO 32000-2 §7.3.3 is one token by
    /// §7.2.3, and so a keyword, which section 6.2.2 judges as the operator it is (ADR 2619).
    #[test]
    fn a_run_that_opens_with_a_number_and_spells_none_is_an_unlisted_operator() {
        let document = page_with("0 0 m 454\u{85} 3NT-DE290.58 m 12 w 1.5 0 l S", "", &[]);
        let survey = Survey::of(&document);
        let spelled: Vec<&[u8]> = survey
            .unlisted_operators()
            .iter()
            .map(|unlisted| unlisted.spelling.as_slice())
            .collect();
        assert_eq!(
            spelled,
            vec!["454\u{85}".as_bytes(), b"3NT-DE290.58".as_slice()],
            "a number the clause spells is no operator, and each run that spells none is one"
        );
    }

    /// One unlisted operator on one page in one stream is one observation, however often it is
    /// written.
    #[test]
    fn an_unlisted_operator_is_reported_once_however_often_a_page_uses_it() {
        let repeated = page_with("Xyzzy Xyzzy Xyzzy Plugh", "", &[]);
        let survey = Survey::of(&repeated);
        assert_eq!(survey.unlisted_operators().len(), 2);
    }

    /// ISO 19005-2 section 6.2.2 binds every content stream, so each form of a page that breaks it is named,
    /// however many times each is invoked.
    #[test]
    fn an_unlisted_operator_is_reported_in_each_form_of_a_page_that_uses_it() {
        let form = "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /Length 5 >> stream\nXyzzy\nendstream";
        let survey = Survey::of(&page_with(
            "/A Do /B Do /A Do",
            "/Resources << /XObject << /A 5 0 R /B 6 0 R >> >>",
            &[form, form],
        ));
        let named: Vec<u32> = survey
            .unlisted_operators()
            .iter()
            .filter_map(|unlisted| unlisted.place.object.map(|id| id.number))
            .collect();
        assert_eq!(named, [5, 6]);
    }

    /// §14.6.2's `tag properties BDC` names its property list in the last operand, so a tag
    /// written as a number leaves the name after it a named resource the dictionary must define;
    /// one name alone, or a name before a number, names none (ADR 3396).
    #[test]
    fn a_bdc_names_its_property_list_in_its_last_operand_whatever_the_tag_is() {
        let missing = |content: &str| -> Vec<String> {
            Survey::of(&page_with(content, "", &[]))
                .missing_resources()
                .iter()
                .map(|missing| missing.name.clone())
                .collect()
        };
        assert_eq!(missing("123 /oc1 BDC EMC"), vec!["oc1".to_owned()]);
        assert_eq!(missing("/Span /oc2 BDC EMC"), vec!["oc2".to_owned()]);
        assert_eq!(missing("/oc1 BMC EMC"), Vec::<String>::new());
        assert_eq!(missing("/oc1 123 BDC EMC"), Vec::<String>::new());
    }

    /// ISO 32000-2 §7.3.3 makes a run of digits an integer however long it is, so 34 of them
    /// are an integer past section 6.1.13's bound, not a real inside the real bound; and the
    /// run is no operator either (ADR 3393).
    #[test]
    fn an_integer_too_large_for_sixty_four_bits_is_kept_as_an_integer() {
        let document = page_with(
            "1234567890123456789012345678901234 -98765432109876543210987654321098765 0 0 0 cm \
             99999999999999999999.0 w",
            "",
            &[],
        );
        let survey = Survey::of(&document);
        let literals = survey.content_literals();
        assert_eq!(
            literals.largest_integer.map(|held| held.value),
            Some(1_234_567_890_123_456_789_012_345_678_901_234)
        );
        assert_eq!(
            literals.smallest_integer.map(|held| held.value),
            Some(-98_765_432_109_876_543_210_987_654_321_098_765)
        );
        assert_eq!(
            literals.largest_real_magnitude.map(|held| held.value),
            Some(1e20),
            "a run with a period is a real however large"
        );
        assert!(survey.unlisted_operators().is_empty());
    }

    /// The extremes section 6.1.13's limits are read against, taken from the operands themselves.
    #[test]
    fn the_operands_extremes_are_kept_in_each_direction() {
        let document = page_with("7 -3 0.5 0 -12.25 /LongEnough (text) Tj", "", &[]);
        let survey = Survey::of(&document);
        let literals = survey.content_literals();
        assert_eq!(literals.largest_integer.map(|held| held.value), Some(7));
        assert_eq!(literals.smallest_integer.map(|held| held.value), Some(-3));
        assert_eq!(
            literals.largest_real_magnitude.map(|held| held.value),
            Some(12.25),
            "the largest magnitude, so that a bound stated as a magnitude can read it"
        );
        assert_eq!(
            literals.smallest_real_magnitude.map(|held| held.value),
            Some(0.5),
            "and the smallest non-zero one: a literal 0 is exactly representable and breaks no \
             limit, so it is not the extreme this keeps"
        );
        assert_eq!(literals.longest_string.map(|held| held.value), Some(4));
        assert_eq!(
            literals.longest_name.map(|held| held.value),
            Some(10),
            "measured on the decoded name, as the sibling rule over the objects measures it"
        );
    }

    /// §14.9.4's entry written into a `BDC` operator's operands, which is no object at all.
    #[test]
    fn an_actual_text_written_inline_is_kept_with_the_page_that_drew_it() {
        let inline = page_with("/Span << /ActualText (ffi) >> BDC EMC", "", &[]);
        let survey = Survey::of(&inline);
        assert!(survey.names_actual_text());
        assert_eq!(
            survey.inline_actual_texts(),
            [(0usize, b"ffi".to_vec())],
            "the string after the name is the entry, whatever dictionary stands around it"
        );

        // The name alone is the wider fact, and the rule that reads it needs the wider one:
        // a property list naming a resource states an `ActualText` this walk cannot value.
        let named_only = page_with("/Span /P0 BDC EMC /ActualText", "", &[]);
        let survey = Survey::of(&named_only);
        assert!(survey.names_actual_text());
        assert_eq!(survey.inline_actual_texts(), []);

        let neither = page_with("/Span << /Lang (en) >> BDC EMC", "", &[]);
        let survey = Survey::of(&neither);
        assert!(!survey.names_actual_text());
        assert_eq!(survey.inline_actual_texts(), []);
    }

    /// ISO 19005-4 section 6.3.3 sends an appearance dictionary's graphics to clause 6.2, and
    /// this is what carries that delegation: §12.5.5 makes an appearance stream a form
    /// `XObject`, and the walk follows every `/AP` entry of every page annotation into one.
    #[test]
    fn a_colour_selected_only_inside_an_annotation_appearance_is_recorded() {
        let marks = "1 0 0 rg 0 0 5 5 re f";
        let appearance = format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 5 5] /Resources << >> /Length {} >>\n\
             stream\n{marks}\nendstream",
            marks.len()
        );
        let annotation =
            "<< /Type /Annot /Subtype /Square /Rect [0 0 5 5] /F 4 /AP << /N 6 0 R >> >>";
        let document = page_with("", "/Annots [5 0 R]", &[annotation, &appearance]);
        let survey = Survey::of(&document);
        let families: Vec<DeviceFamily> = survey
            .device_colours()
            .iter()
            .map(|colour| colour.family)
            .collect();
        assert_eq!(
            families,
            vec![DeviceFamily::Rgb],
            "the page's own content selects nothing, so this is the appearance stream's"
        );
    }

    /// §14.6.1's sequences nest, and what encloses a shown string is what may replace it.
    #[test]
    fn a_shown_string_carries_the_marked_content_that_encloses_it() {
        let settled = Replacement {
            painted: true,
            ..Replacement::default()
        };
        let page_identifier = |mcid| super::MarkedIdentifier {
            page: 0,
            stream: None,
            mcid,
        };
        let font = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>";
        let resources = "/Resources << /Font << /F1 5 0 R >> \
                         /Properties << /P0 << /MCID 7 >> /P1 << /ActualText (ab) >> >> >>";
        let shown = |content: &str| {
            let document = page_with(&format!("BT /F1 12 Tf {content} ET"), resources, &[font]);
            let survey = Survey::of(&document);
            survey
                .fonts()
                .flat_map(|used| used.shown.values().cloned())
                .collect::<Vec<Replacement>>()
        };

        assert_eq!(
            shown("(x) Tj"),
            vec![Replacement {
                painted: true,
                bare: true,
                identifiers: Vec::new(),
                elided: false,
                unreplaced: true,
            }],
            "nothing encloses it, so nothing can replace it"
        );
        assert_eq!(
            shown("/Span << /MCID 3 >> BDC (x) Tj EMC"),
            vec![Replacement {
                painted: true,
                bare: false,
                identifiers: vec![page_identifier(3)],
                elided: false,
                unreplaced: true,
            }],
            "§14.7.5.4's identifier is the route to the structure element, and it is kept"
        );
        assert_eq!(
            shown("/Span /P0 BDC (x) Tj EMC"),
            vec![Replacement {
                painted: true,
                bare: false,
                identifiers: vec![page_identifier(7)],
                elided: false,
                unreplaced: true,
            }],
            "§14.6.2's property list may be named through the resources instead"
        );
        assert_eq!(
            shown("/Span << /ActualText (ab) >> BDC /Span << /MCID 3 >> BDC (x) Tj EMC EMC"),
            vec![settled.clone()],
            "an enclosing sequence states the entry, so the showing is settled where it stands"
        );
        assert_eq!(
            shown("/Span /P1 BDC (x) Tj EMC"),
            vec![settled.clone()],
            "and the same where that sequence named its property list"
        );
        assert_eq!(
            shown("/Span /Absent BDC (x) Tj EMC"),
            vec![Replacement {
                unreplaced: true,
                ..settled.clone()
            }],
            "a property list this walk cannot read settles it too, because a rule that may not \
             invent a failure has to stay silent for both; nobody read a replacement there"
        );
        assert_eq!(
            shown("/Artifact BMC (x) Tj EMC"),
            vec![Replacement {
                painted: true,
                bare: true,
                identifiers: Vec::new(),
                elided: false,
                unreplaced: true,
            }],
            "`BMC` opens a sequence with no property list at all, which can replace nothing"
        );
        assert_eq!(
            shown("/Span << /MCID 3 >> BDC EMC (x) Tj"),
            vec![Replacement {
                painted: true,
                bare: true,
                identifiers: Vec::new(),
                elided: false,
                unreplaced: true,
            }],
            "the sequence closed before the string was shown"
        );
    }

    /// ISO 19005-2 section 6.7.4 binds a `/Lang` in a property list as well as in an element.
    #[test]
    fn a_language_in_a_marked_content_property_list_is_recorded_once_per_page_and_value() {
        let inline = "/Span << /Lang (en-GB) >> BDC EMC ";
        let document = page_with(
            &format!("{inline}{inline}/Span /P0 BDC EMC /Span << /Lang /en >> DP"),
            "/Resources << /Properties << /P0 << /Lang (de) >> >> >>",
            &[],
        );
        let survey = Survey::of(&document);
        let stated: Vec<(usize, Result<Vec<u8>, &str>)> = survey
            .marked_languages()
            .iter()
            .map(|found| (found.page, found.value.clone()))
            .collect();
        assert_eq!(
            stated,
            vec![
                (0, Ok(b"en-GB".to_vec())),
                (0, Ok(b"de".to_vec())),
                (0, Err("name")),
            ],
            "the repeat says nothing new, a named property list is read like an inline one, and \
             a value that is no text string is kept as what it is"
        );
    }

    /// The depth is the stack's after the push, so one `q` is one level.
    #[test]
    fn the_deepest_q_nesting_is_the_stack_at_its_deepest() {
        let document = page_with("q q q Q Q q Q Q", "", &[]);
        assert_eq!(
            Survey::of(&document)
                .deepest_graphics_state_nesting()
                .map(|held| held.value),
            Some(3)
        );
        let flat = page_with("0 0 5 5 re f", "", &[]);
        assert_eq!(Survey::of(&flat).deepest_graphics_state_nesting(), None);
    }

    /// A page showing `a` in its font and then invoking the first of `depth` forms, each invoking
    /// the next and the last showing `b` in the same font.
    fn a_font_shown_again_under_forms(depth: usize) -> Document {
        let resources = |next: usize| {
            format!("/Resources << /Font << /F1 5 0 R >> /XObject << /X {next} 0 R >> >>")
        };
        let mut objects = vec!["<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned()];
        for at in 0..depth {
            let content = if at.saturating_add(1) == depth {
                "BT /F1 9 Tf (b) Tj ET"
            } else {
                "/X Do"
            };
            objects.push(format!(
                "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] {} /Length {} >> \
                 stream\n{content}\nendstream",
                resources(at.saturating_add(7)),
                content.len()
            ));
        }
        let more: Vec<&str> = objects.iter().map(String::as_str).collect();
        page_with("BT /F1 9 Tf (a) Tj ET /X Do", &resources(6), &more)
    }

    /// A bound of the content reader's own, here on the elements of one array, stops the walk short as
    /// one of the walk's does: what lies past it is in no list (ADR 10273).
    #[test]
    fn a_content_readers_bound_stops_the_walk_short() {
        for (elements, whole) in [(3, true), (70_000, false)] {
            let content = format!("/Span << /X [{}] >> BDC EMC", "1 ".repeat(elements));
            let survey = Survey::of(&page_with(&content, "", &[]));
            assert_eq!(survey.content_unread(), !whole, "{elements}");
            assert_eq!(survey.stopped_short(), !whole, "{elements}");
        }
    }

    /// A stream past the nesting bound is not read, so what it shows in a font is in no list, and
    /// the font's strings are a prefix wherever they were read: what the walk did not open may
    /// show any font of the document (ADR 10002).
    #[test]
    fn content_left_unread_leaves_no_fonts_strings_complete() {
        let bound = usize::try_from(super::MAX_FORM_DEPTH).expect("a small bound");
        for (depth, read) in [(3, true), (bound.saturating_add(2), false)] {
            let survey = Survey::of(&a_font_shown_again_under_forms(depth));
            let font = survey.fonts().next().expect("the page selects one font");
            assert_eq!(font.shown.contains_key(b"b".as_slice()), read, "{depth}");
            assert_eq!(font.shown_complete, read, "{depth}");
            assert_eq!(survey.content_unread(), !read, "{depth}");
        }
    }
}
