//! An sfnt program restated to follow the font directory the TrueType Reference Manual and the
//! OpenType specification give it, where the restatement changes no byte a reader takes a glyph
//! from (ADR 7557), and values inside a table that no reader draws by restated with it (ADRs 7621,
//! 7622, 7677, 7678, 7886, 7909, 8045 and 8078).
//!
//! [`super::judge`] names each departure of a program from the two texts. Six kinds of them are
//! the directory's own: the fields that say where each table is and what it sums to, all of which
//! both texts derive from the tables themselves, so a program can be made to state them without any
//! value of the producer's being chosen:
//!
//! - **`searchRange`, `entrySelector` and `rangeShift`**, which both texts derive from the table
//!   count (the Manual's chapter 6, *Font files*; OpenType, *OpenType font file*);
//! - **records out of tag order**, which both texts have sorted in ascending order of tag;
//! - **a table off its four-byte boundary**, and **padding after a table that is not zero**, which
//!   both texts lay out as a table starting on a boundary and padded to the next with zeros;
//! - **a table's checksum** that is not the sum of its 32-bit words, and **`head`'s
//!   `checkSumAdjustment`** that is not 0xB1B0AFBA less the whole program's sum (OpenType,
//!   *Calculating checksums*). A producer that leaves both at 0, the commonest departure a corpus
//!   shows (ADR 7429), states two numbers each text defines as sums, and nothing else;
//! - **records past `numTables`' true count** (ADR 8110): a tail of records each naming bytes past
//!   the program's end, under a tag with a byte outside the 0x20 to 0x7E OpenType's *Data types*
//!   gives every tag, and standing inside a table an earlier record names. Each is that table's
//!   bytes, not a record: OpenType's directory has "one for each top-level table in the font", so
//!   the count the records state is the count of those before them, and they are left out.
//!
//! None of them is read to draw a glyph: a reader finds a table by its tag and reads the bytes its
//! record gives, and every offset inside a table — `loca`'s into `glyf`, a `cmap` subtable's, a
//! `CFF ` table's — is counted from the table's own start. So the program is laid out again:
//! every table's bytes copied unchanged, in ascending order of tag, each on a four-byte boundary
//! padded with zeros, the search fields derived and every checksum summed by
//! `crate::sfnt::checksummed`.
//!
//! Departures inside a table are restated with it, each because the value written changes no glyph
//! drawn and no metric of a glyph:
//!
//! - **A simple glyph's point flag with bit 7 set** (ADR 8157). OpenType's `glyf` page: "Bit 7 is
//!   reserved: set to zero." `read-fonts` drops the bit when it reads a point (its cubic reading
//!   is behind a feature this tree does not enable), so the bit is cleared in each flag byte the
//!   judge found it set in, the repeat counts untouched, and every glyph is drawn alike
//!   ([`NotFollowed::DrawsOtherwise`] refuses one that is not).
//! - **A component's flag word with bit 4 set** (ADR 7621). The Manual's `glyf` page calls the bit
//!   obsolete and OpenType's reserves it, and both say to set it to zero; neither gives it a
//!   meaning, so no reader draws by it. The bit is cleared and every other bit of the word, and
//!   every other byte of `glyf`, is kept: the outline, the metrics and the instructions are the
//!   producer's as written.
//! - **`cmap`'s encoding records out of order** (ADR 7622). Both `cmap` pages sort the records by
//!   platform and then by encoding, and both leave which subtable to use to the reader, which
//!   finds a record by those two numbers. The records are sorted by them, stably, so two records
//!   naming the same pair keep the producer's order; each record keeps its offset, so every
//!   subtable keeps its bytes and its place, a shared one included. One reader in this tree does
//!   ask the subtables in the order the records list them — the code table's last tier,
//!   `crate::truetype::in_turn` — and the sort is refused where it changes the glyph that tier
//!   gives any of a simple font's 256 codes ([`NotFollowed::CmapOrderDraws`]).
//! - **A format 4 subtable's `searchRange`, `entrySelector` and `rangeShift`** not as its
//!   `segCountX2` derives them (ADR 7678): both `cmap` pages define the three from that count, as
//!   the directory's from the table count, and they are written so at the subtable's own place.
//! - **A format 4 subtable's `length` running past the end of `cmap`** (ADR 7886), where the
//!   subtable is the last in the table and every array its segments read — the four of
//!   `segCountX2`'s entries and each `glyphIdArray` entry an `idRangeOffset` reaches — lies inside
//!   the table. Both `cmap` pages count a subtable's offset from the table's start and give
//!   `length` as the subtable's length in bytes; the bytes past the table's end are the next
//!   table's, or padding, never the subtable's. `length` is written as the bytes the table holds from
//!   the subtable's offset, and every code is asked of the subtable before and after
//!   ([`NotFollowed::CmapLengthDraws`]): `read-fonts` bounds `glyphIdArray` by the table, not by the
//!   field, so no glyph moves. So is a last subtable's `length` short of the four arrays its own
//!   `segCountX2` sizes, where they lie inside the table (ADR 8111): the subtable states its extent
//!   twice, the arrays are whole in the table, and `length` is the one they contradict.
//! - **A format 4 subtable's `reservedPad` other than zero** (ADR 7909). Both `cmap` pages name the
//!   field between `endCode` and `startCode` reserved and give it the value zero; no reader takes a
//!   segment or a glyph from it. It is written as zero, every other byte of `cmap` proved the
//!   source's, and a simple font's codes asked again ([`NotFollowed::CmapOrderDraws`]).
//! - **A format 4 subtable's last segment** whose `idRangeOffset` lands outside the subtable, where
//!   the segment is 0xFFFF to 0xFFFF and its `idDelta` is 1 (ADR 8045). Both `cmap` pages end the
//!   segments there so that the search terminates, have the segment hold no valid mapping if it
//!   holds none, and give it as the segment that maps 0xFFFF to the missing glyph, glyph 0 — the
//!   Manual's own example of it is 0xFFFF to 0xFFFF with `idDelta` 1. With `idRangeOffset` 0 the
//!   producer's `idDelta` gives 0xFFFF + 1, modulo 65536, which is glyph 0, so the field is written
//!   as 0; every other code of the subtable is asked of it before and after, and 0xFFFF must reach
//!   glyph 0 ([`NotFollowed::CmapTerminalDraws`]). A segment with another `idDelta`, or another
//!   segment, is refused: its glyph would be this module's choice.
//! - **A format 4 subtable whose segments share an `endCode`** (ADR 8158), which both `cmap` pages
//!   sort "in order of increasing endCode values". OpenType's `cmap` page states the search that
//!   reads them: "the first endCode that is greater than or equal to the character code". Each
//!   segment is cut to the codes that search reaches it for, a segment it reaches for none is left
//!   out, every `idRangeOffset` counted again from its new place, and the subtables after it moved
//!   up with their records' offsets (`crate::cmap_search`). Every code of the 16 bits is asked of
//!   the source by the text's search and of the restatement through `read-fonts`
//!   ([`NotFollowed::CmapSearchDraws`]). A subtable whose `endCode`s decrease, or one with a cut
//!   `length` or a terminal written at or after it, stays refused by name.
//! - **`loca`'s last entry reaching past `glyf` into the zeros that pad it** (ADR 8078), no further
//!   than `glyf`'s four-byte boundary and into no other table. Both `loca` pages have that entry
//!   end the last glyph's data, which is `glyf`'s, and both font file chapters lay the zeros after
//!   a table as padding, not as the table's; the entry is written as `glyf`'s length and the
//!   program judged again, which reads the last glyph whole inside the table or refuses it.
//!   `skrifa` reads no glyph whose range runs past its table, so the source's last glyph, and each
//!   composite naming it, draws nothing; every glyph the source draws is drawn alike and every
//!   other drawn ([`NotFollowed::GlyfEndDraws`]).
//! - **`maxp`'s `numGlyphs` above the glyphs `loca` and `hmtx` both hold** (ADR 9222). The program
//!   states its glyph count three times: `maxp`'s field, `loca`'s entries — both `loca` pages give
//!   the table one entry more than the count — and `hmtx`'s pairs and bearings, which both `hmtx` pages
//!   number from `numberOfHMetrics` and the count. Where `loca` holds whole entries, its last one is
//!   `glyf`'s length, so every byte of `glyf` lies in a glyph `loca` places, and `hmtx` is exactly
//!   as long as the count `loca` gives asks, the two tables that hold the glyphs agree, and only
//!   `maxp` counts glyphs past them: no table holds an outline, an advance or a bearing for one.
//!   `numGlyphs` is written as `loca`'s count, every other byte of `maxp` kept, and every glyph of
//!   the program's count drawn alike, those past the new count drawing nothing in either
//!   ([`NotFollowed::CountDraws`]); the rest of the program is then restated as below. A `loca`
//!   whose last entry is short of `glyf`'s end, or an `hmtx` that holds metrics for more glyphs,
//!   states glyphs `loca` does not place, and stays refused by the judge's departure.
//! - **`numberOfHMetrics` above the glyph count** (ADR 7677): it is lowered to the count, so every
//!   glyph keeps the pair at its own index; the pairs past it, which no glyph reads, stay in `hmtx`.
//! - **`hmtx` ending inside its bearings** (ADR 7677), where every advance is held and every glyph
//!   whose bearing is missing has no outline: OpenType's `hmtx` page has such a glyph's bearing be
//!   zero, and zeros are appended. A glyph with an outline whose bearing is missing is refused
//!   ([`NotFollowed::BearingUnstated`]): its bearing moves its points in a reader that places a
//!   glyph by `xMin` less the bearing, as `skrifa` does.
//!
//! Every other departure states something inside a table — a glyph description, a `cmap` segment,
//! a field of `head` — or a table the bytes do not hold, and is answered
//! [`NotFollowed::Departs`], naming it; so is a directory naming one tag twice
//! ([`NotFollowed::TableTwice`]), where the texts give each table one record and which of two a
//! reader takes is the reader's.
//!
//! An `OpenType` program's `CFF ` table is judged as the row judges it, as a bare CFF program
//! (Technical Notes #5176 and #5177), and **restated as a bare one is** (ADR 7758): by
//! [`crate::cff::with_layout_followed`] and then [`crate::cff::with_charstrings_followed`], each
//! proving its own glyphs, the table written back in place of the program's under a directory laid
//! out again (`crate::sfnt::with_tables`, every other table's bytes copied and every checksum
//! summed over the new layout). A departure neither restates is answered
//! [`NotFollowed::CompactLayout`], [`NotFollowed::CompactCharstrings`] or
//! [`NotFollowed::CompactUnproved`]: what such a table meant is not in the file either.
//!
//! # What is proved
//!
//! Every table of the restatement is compared with the program's, byte for byte, with six
//! exceptions each proved for what it is: `head`'s `checkSumAdjustment`; in `glyf`, bit 4 of each
//! flag word and bit 7 of each point flag the judge found them set in, and nothing else, every
//! glyph then drawn alike where a point flag's bit was cleared; `cmap`'s records, which must be the
//! program's records sorted, every byte past them the same but the search fields the judge named,
//! derived, the lengths it named, cut, with every code of a cut subtable mapped as before, and the
//! last segments' `idRangeOffset` it named written as 0, with 0xFFFF mapped to glyph 0 and every
//! other code as before; `loca`'s last entry, written as `glyf`'s length, and nothing else of
//! `loca`, after which every glyph is drawn as above; `hhea`'s `numberOfHMetrics`, written as the
//! glyph count below the one stated; and `hmtx`, the program's bytes followed by zeros alone,
//! after which every glyph is drawn through
//! `skrifa` and compared point for point (ADR 3642's proof). A `numGlyphs` written as `loca`'s
//! count is proved first and alone: every table the program's but for that field of `maxp`, and
//! every glyph of the program's count drawn as the program draws it. The restatement is then judged again:
//! a restatement that changed a byte a reader reads, or left a departure, is refused rather than
//! written.

use std::borrow::Cow;
use std::collections::BTreeMap;

use skrifa::raw::tables::cmap::{Cmap, Cmap4};
use skrifa::raw::{FontData, FontRead};

use super::{
    BUDGET, CHECKSUM_ADJUSTMENT, CmapFault, Departure, Fault, GlyphFault, Judged, Reach, Reserved,
    derived_search, judge_within, judged_with_reserved,
};
use crate::cff::conformance as compact;
use crate::cmap_search::{self, Proved, Work, WorkSpent};
use crate::sfnt::{Coverage, be16, laid_out, located, sfnt_records, tables_claimed_within_bound};
use crate::truetype::in_turn;

/// A component's flag bit 4, which the Manual's `glyf` page calls obsolete and OpenType's reserves.
const COMPONENT_BIT_4: u8 = 0x10;

/// A simple glyph's point flag bit 7, which both `glyf` pages reserve (ADR 8157).
const POINT_BIT_7: u8 = 0x80;

/// Where a format 4 subtable's `length` stands in it (both texts' `cmap` pages).
const SUBTABLE_LENGTH: usize = 2;

/// Why a program is not restated.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum NotFollowed {
    /// The first departure this module does not restate, or the first the restated program still
    /// has.
    #[error("{0}")]
    Departs(Departure),
    /// The directory names a table twice, and which of the two is the program's is not stated.
    #[error(
        "the font directory names the '{}' table twice (the TrueType Reference Manual's chapter \
         6, Font files; the OpenType specification's OpenType font file), and which of the two \
         is the program's table is not stated",
        tag_text(*.0)
    )]
    TableTwice([u8; 4]),
    /// The program, or what was restated of it, was not judged whole within the judge's budget:
    /// what follows the place it stopped at may depart as well.
    #[error(
        "the program could not be judged whole within the budget one program is given, so what \
         departs past the place the judgement stopped at is not known"
    )]
    Unjudged,
    /// The directory's records claim the program's bytes many times over, and laying the program
    /// out again would write them once for each.
    #[error(
        "the font directory's records claim the program's bytes more than four times over, and \
         a table's record states that table's own bytes (the TrueType Reference Manual's chapter \
         6, Font files; the OpenType specification's OpenType font file)"
    )]
    TablesOverlap,
    /// The proofs of the format 4 subtables restated by the text's search pass the bound one
    /// program's `cmap` is given.
    #[error(
        "the 'cmap' table names more format 4 subtables whose segments share an endCode than can \
         be proved, code by code, to read alike when restated"
    )]
    CmapSearchPastBound,
    /// The restatement's tables are not the program's, byte for byte.
    #[error(
        "the program laid out again does not hold every table of the program as read byte for \
         byte"
    )]
    TablesChanged,
    /// The first departure of an `OpenType` program's `CFF ` table from Technical Note #5176's
    /// layout.
    #[error("the program's CFF table: {0}")]
    CompactLayout(compact::Departure),
    /// The first departure of an `OpenType` program's `CFF ` table's charstrings from Technical
    /// Note #5177.
    #[error("the program's CFF table's charstrings: {0}")]
    CompactCharstrings(compact::charstrings::Departure),
    /// The restatement of an `OpenType` program's `CFF ` table's charstrings was not judged whole
    /// within the budget, or would draw otherwise.
    #[error("the program's CFF table's charstrings: {0}")]
    CompactUnproved(crate::cff::CharstringsNotFollowed),
    /// Sorting `cmap`'s encoding records would change the glyph the code table's last tier gives
    /// this code, which asks every subtable in the order the records list them.
    #[error(
        "the 'cmap' table's encoding records are not in ascending order of platform and encoding \
         (the 'cmap' pages of the TrueType Reference Manual's chapter 6 and of the OpenType \
         specification), and sorting them would change the glyph code {0} reaches where every \
         subtable is asked in the order the records list them, so the order is kept as the \
         program's"
    )]
    CmapOrderDraws(u32),
    /// A format 4 subtable whose `length` was cut to the end of `cmap` reads another glyph for
    /// this code.
    #[error(
        "the 'cmap' table's format 4 subtable states a length past the end of the table or short \
         of its own arrays (the 'cmap' pages of the TrueType Reference Manual's chapter 6 and of \
         the OpenType specification), and the length written as the table's end reads another \
         glyph for code {0}, \
         so the length is kept as the program's"
    )]
    CmapLengthDraws(u32),
    /// A format 4 subtable whose last segment's `idRangeOffset` was written as 0 reads another
    /// glyph for this code, or does not map 0xFFFF to glyph 0.
    #[error(
        "the 'cmap' table's format 4 subtable's last segment holds an idRangeOffset that lands \
         outside the subtable (the 'cmap' pages of the TrueType Reference Manual's chapter 6 and \
         of the OpenType specification), and the offset written as 0 reads another glyph for code \
         {0}, so the offset is kept as the program's"
    )]
    CmapTerminalDraws(u32),
    /// A format 4 subtable restated by the text's search reads another glyph for this code
    /// through `read-fonts` than the text's search reads in the program.
    #[error(
        "the 'cmap' table's format 4 subtable has segments that share an endCode (the 'cmap' \
         pages of the TrueType Reference Manual's chapter 6 and of the OpenType specification \
         sort them by increasing endCode), and with each segment cut to the codes the OpenType \
         page's search reaches it for, code {0} reads another glyph than that search gives it in \
         the program, so the subtable is kept as the program's"
    )]
    CmapSearchDraws(u32),
    /// `hmtx` omits the bearing of a glyph with an outline, which positions that outline for a
    /// reader that places a glyph by it.
    #[error(
        "the 'hmtx' table ends before the left side bearing of glyph {0}, which has an outline \
         (the 'hmtx' pages of the TrueType Reference Manual's chapter 6 and of the OpenType \
         specification size the table from numberOfHMetrics and the glyph count), and the \
         program states no bearing for it"
    )]
    BearingUnstated(u16),
    /// With `loca`'s last entry written as `glyf`'s length, a glyph before the last is not drawn
    /// as from the program, or the last does not draw.
    #[error(
        "the 'loca' table's last entry reaches past the 'glyf' table into the zeros that pad it \
         (the 'loca' pages of the TrueType Reference Manual's chapter 6 and of the OpenType \
         specification), and with the entry written as the table's length {0}, so the entry is \
         kept as the program's"
    )]
    GlyfEndDraws(String),
    /// With the records past the directory's true count left out, a glyph is not drawn as from
    /// the program.
    #[error(
        "the table directory's numTables counts records past the tables it holds, each naming \
         bytes past the program's end under no tag and standing inside a table (the OpenType \
         specification's font file chapter), and with them left out {0}, so the count is kept \
         as the program's"
    )]
    RecordsDraw(String),
    /// With `numGlyphs` written as the count `loca` and `hmtx` hold, a glyph is not drawn as from
    /// the program.
    #[error(
        "the 'maxp' table's numGlyphs counts glyphs past those the 'loca' and 'hmtx' tables hold \
         (the 'maxp', 'loca' and 'hmtx' pages of the TrueType Reference Manual's chapter 6 and of \
         the OpenType specification), and with the count written as theirs {0}, so the count is \
         kept as the program's"
    )]
    CountDraws(String),
    /// A glyph drawn from the restatement is not drawn as from the program.
    #[error(
        "the program with the bearings its 'hmtx' table omits written as zero draws otherwise: {0}"
    )]
    DrawsOtherwise(String),
}

fn tag_text(tag: [u8; 4]) -> String {
    tag.iter().map(|&byte| char::from(byte)).collect()
}

/// Whether `departure` is one this module restates: the directory's own, and the values inside a
/// table the module comment lists.
fn restated_here(departure: &Departure) -> bool {
    match &departure.fault {
        Fault::SearchFields { .. }
        | Fault::TagOrder
        | Fault::TableUnaligned
        | Fault::PaddingNotZero
        | Fault::Checksum { .. }
        | Fault::ChecksumAdjustment { .. }
        | Fault::Glyph {
            what: GlyphFault::ComponentFlagReserved | GlyphFault::FlagReserved,
            ..
        }
        | Fault::CmapOrder
        | Fault::Cmap {
            what: CmapFault::SearchFields | CmapFault::Cut(4) | CmapFault::ReservedPad,
            ..
        } => true,
        Fault::TableShort { .. } => departure.table == Some(*b"hmtx"),
        Fault::HorizontalMetricsCount { stated, glyphs } => *glyphs > 0 && stated > glyphs,
        _ => false,
    }
}

/// `data` restated to follow the font directory the two texts give it, as the module comment
/// describes; `Ok(None)` where neither it nor its `CFF ` table departs anywhere the judges look.
///
/// # Errors
///
/// [`NotFollowed`] naming the first departure the module does not restate, or the first the
/// restated program still has; a directory naming a table twice, or claiming the program's bytes
/// many times over; a program or a restatement the judge's budget did not reach the end of; a
/// restatement whose tables are not the program's.
pub fn with_format_followed(data: &[u8]) -> Result<Option<Vec<u8>>, NotFollowed> {
    with_format_followed_within(data, BUDGET)
}

/// [`with_format_followed`] with each judgement under another budget, so a test can reach it.
pub(super) fn with_format_followed_within(
    data: &[u8],
    budget: u64,
) -> Result<Option<Vec<u8>>, NotFollowed> {
    let (judged, reserved) = judged_with_reserved(data, budget);
    judged_whole(&judged)?;
    // A directory the judge could not read, or a table past the end, is its departure to name.
    if sfnt_records(data).is_some() && !tables_claimed_within_bound(data) {
        return Err(NotFollowed::TablesOverlap);
    }
    if let Some(counted) = count_held(data, &judged.departures) {
        count_proved(data, &counted)?;
        // `loca` now holds every entry the count asks, so the judge reads the glyphs it could not
        // reach before, and whatever else departs is restated from the counted program.
        // not a repair: a counted program nothing else departs in is written as counted.
        return Ok(Some(
            with_format_followed_within(&counted, budget)?.unwrap_or(counted),
        ));
    }
    let restated = match judged.departures.first() {
        None => None,
        Some(first) => {
            let terminals = terminal_sites(data, &judged.departures);
            let cmap_at = cmap_offset(data);
            let glyf_end = glyf_end_site(data, &judged.departures);
            let held = records_held(data, &judged.departures);
            let lengths = cmap_sites(data, &judged.departures, CmapFault::Cut(4));
            let searched = searched_sites(data, &judged.departures, &lengths, &terminals)?;
            if let Some(kept) = judged.departures.iter().find(|departure| {
                !restated_here(departure)
                    && !at_terminal(departure, cmap_at, &terminals)
                    && !at_searched(departure, cmap_at, &searched)
                    && !at_glyf_end(departure, glyf_end)
                    && !past_held(departure, held)
            }) {
                return Err(NotFollowed::Departs(kept.clone()));
            }
            let sites = Sites {
                reserved: &reserved,
                searches: cmap_sites(data, &judged.departures, CmapFault::SearchFields),
                lengths,
                pads: cmap_sites(data, &judged.departures, CmapFault::ReservedPad),
                terminals,
                searched,
                glyf_end,
                held,
            };
            let restated =
                laid_out_again(data, &sites)?.ok_or_else(|| NotFollowed::Departs(first.clone()))?;
            proved(data, &restated, &sites)?;
            Some(restated)
        }
    };
    // not a repair: a program nothing departs in is written as it is, so it is the one judged.
    let written = restated.as_deref().unwrap_or(data);
    let mut again = match &restated {
        Some(restated) => judge_within(restated, budget),
        None => judged,
    };
    judged_whole(&again)?;
    if let Some(left) = again.departures.first() {
        return Err(NotFollowed::Departs(left.clone()));
    }
    let table = again
        .cff
        .clone()
        .and_then(|range| written.get(range))
        .map(cff_table_followed)
        .transpose()?
        .flatten();
    let spliced = match table {
        Some(table) => {
            // The table goes back in place of the program's, every other table's bytes copied,
            // and every glyph drawn beside the source's.
            let spliced = crate::sfnt::with_tables(written, &[(b"CFF ", table)])
                .ok_or(NotFollowed::TablesChanged)?;
            crate::as_read::sfnt_draws_alike(data, &spliced)
                .map_err(|apart| NotFollowed::DrawsOtherwise(apart.to_string()))?;
            again = judge_within(&spliced, budget);
            judged_whole(&again)?;
            if let Some(left) = again.departures.first() {
                return Err(NotFollowed::Departs(left.clone()));
            }
            Some(spliced)
        }
        // not a repair: a table that conforms, or a program with none, keeps what was written.
        None => None,
    };
    let restated = spliced.or(restated);
    let written = restated.as_deref().unwrap_or(data);
    if let Some(cff) = again.cff.and_then(|range| written.get(range)) {
        let layout = compact::judge(cff);
        if let Some(first) = layout.departures.first() {
            return Err(NotFollowed::CompactLayout(first.clone()));
        }
        let charstrings = compact::charstrings::judge(cff);
        if let Some(first) = charstrings.departures.first() {
            return Err(NotFollowed::CompactCharstrings(first.clone()));
        }
        if layout.past_budget
            || matches!(
                charstrings.reach,
                compact::charstrings::Reach::PastBudget { .. }
            )
        {
            return Err(NotFollowed::CompactUnproved(
                crate::cff::CharstringsNotFollowed::Unjudged,
            ));
        }
    }
    Ok(restated)
}

/// Refuses a judgement its budget stopped: a program it read only in part is not known to follow
/// the format, nor to depart only where it was read.
fn judged_whole(judged: &Judged) -> Result<(), NotFollowed> {
    match judged.reach {
        Reach::Whole { .. } => Ok(()),
        Reach::PastBudget => Err(NotFollowed::Unjudged),
    }
}

/// Every proof the restatement owes the program, each refusing it by name (the module comment's
/// *What is proved*).
///
/// # Errors
///
/// The [`NotFollowed`] naming the first proof `restated` fails.
fn proved(data: &[u8], restated: &[u8], sites: &Sites<'_>) -> Result<(), NotFollowed> {
    if !same_tables(data, restated, sites) {
        return Err(NotFollowed::TablesChanged);
    }
    if metrics_restated(data, restated)
        && let Err(apart) = crate::as_read::sfnt_draws_alike(data, restated)
    {
        return Err(NotFollowed::DrawsOtherwise(apart.to_string()));
    }
    if sites.glyf_end.is_some() {
        last_glyph_drawn(data, restated)?;
    }
    if sites.held.is_some() {
        crate::as_read::sfnt_draws_alike(data, restated)
            .map_err(|apart| NotFollowed::RecordsDraw(apart.to_string()))?;
    }
    if !sites.reserved.points.is_empty() {
        crate::as_read::sfnt_draws_alike(data, restated)
            .map_err(|apart| NotFollowed::DrawsOtherwise(apart.to_string()))?;
    }
    if let Some(code) = first_code_searched_after(data, restated, &sites.searched) {
        return Err(NotFollowed::CmapSearchDraws(code));
    }
    if let Some(code) = first_code_drawn_otherwise(data, restated, &sites.searched) {
        return Err(NotFollowed::CmapOrderDraws(code));
    }
    if let Some(code) = first_code_cut_otherwise(data, restated, &sites.lengths) {
        return Err(NotFollowed::CmapLengthDraws(code));
    }
    if let Some(code) = first_code_ended_otherwise(data, restated, &sites.terminals) {
        return Err(NotFollowed::CmapTerminalDraws(code));
    }
    Ok(())
}

/// An `OpenType` program's `CFF ` table restated as a bare CFF program is (ADR 7758): its layout
/// by [`crate::cff::with_layout_followed`], then its charstrings in the table as laid out by
/// [`crate::cff::with_charstrings_followed`]; `None` where the table conforms.
fn cff_table_followed(table: &[u8]) -> Result<Option<Vec<u8>>, NotFollowed> {
    let laid_out = crate::cff::with_layout_followed(table).map_err(|refused| match refused {
        crate::cff::NotFollowed::Departs(departure) => NotFollowed::CompactLayout(departure),
        crate::cff::NotFollowed::Unjudged => {
            NotFollowed::CompactUnproved(crate::cff::CharstringsNotFollowed::Unjudged)
        }
    })?;
    // not a repair: a table whose layout conforms is judged for its charstrings as it is.
    match crate::cff::with_charstrings_followed(laid_out.as_deref().unwrap_or(table)) {
        Ok(Some(restated)) => Ok(Some(restated)),
        Ok(None) => Ok(laid_out),
        Err(crate::cff::CharstringsNotFollowed::Runs(departure)) => {
            Err(NotFollowed::CompactCharstrings(departure))
        }
        Err(unproved) => Err(NotFollowed::CompactUnproved(unproved)),
    }
}

/// The places inside tables the restatement writes, each found by the judge.
struct Sites<'a> {
    /// Where in `glyf` each component flag word with bit 4 set starts (ADR 7621), and each point
    /// flag with bit 7 set stands (ADR 8157).
    reserved: &'a Reserved,
    /// Where in `cmap` each format 4 subtable's `searchRange` stands, where the three search fields
    /// depart (ADR 7678).
    searches: Vec<usize>,
    /// Where in `cmap` each format 4 subtable starts whose `length` does not lie inside the table
    /// (ADR 7886).
    lengths: Vec<usize>,
    /// Where in `cmap` each format 4 subtable's `reservedPad` stands, where it is not zero (ADR
    /// 7909).
    pads: Vec<usize>,
    /// Where in `cmap` each format 4 subtable starts whose last segment is the missing glyph's and
    /// whose `idRangeOffset` lands outside it, and where that `idRangeOffset` stands (ADR 8045).
    terminals: Vec<(usize, usize)>,
    /// Where in `cmap` each format 4 subtable starts and ends that the text's search restates
    /// (ADR 8158).
    searched: Vec<(usize, usize)>,
    /// `loca`'s last entry, where it reaches past `glyf` only into the zeros that pad it (ADR
    /// 8078).
    glyf_end: Option<GlyfEnd>,
    /// How many records the directory holds, where the records past them to `numTables` are no
    /// table's (ADR 8110).
    held: Option<usize>,
}

/// `loca`'s last entry and the value it is written as (ADR 8078).
#[derive(Debug, Clone, Copy)]
struct GlyfEnd {
    /// Where the entry stands in `loca`.
    entry: usize,
    /// Whether `loca` is in its long format.
    long: bool,
    /// `glyf`'s length, which the entry is written as.
    length: usize,
}

/// How many records the directory holds, where the judge found a table past the program's end and
/// every record from that count to `numTables` is no table's (ADR 8110): its range lies past the
/// program's end, its tag holds a byte outside the 0x20 to 0x7E OpenType's *Data types* gives a
/// tag ("Each byte within the array must have a value in the range 0x20 to 0x7E"), and its sixteen
/// bytes lie inside a table a record before it names. Such a record is that table's bytes read as
/// one: OpenType's `tableRecords` is "one for each top-level table in the font", and the tables
/// the program holds are named by the records before it. `None` for any other table past the end,
/// which stays refused by name.
fn records_held(data: &[u8], departures: &[Departure]) -> Option<usize> {
    /// A table record's length in the directory.
    const RECORD: usize = 16;
    /// Where the table records start.
    const RECORDS_AT: usize = 12;

    if !departures
        .iter()
        .any(|departure| departure.fault == Fault::TableOutside)
    {
        return None;
    }
    let records = sfnt_records(data)?;
    // not a repair: a program longer than `u64` holds no record past its end to leave out.
    let end = u64::try_from(data.len()).ok()?;
    let inside = |&(_, offset, length): &([u8; 4], u64, u64)| {
        offset.checked_add(length).is_some_and(|last| last <= end)
    };
    let held = records.iter().position(|record| !inside(record))?;
    let (kept, past) = records.split_at(held);
    let coverage = Coverage::of(
        kept.iter()
            .map(|&(_, offset, length)| (offset, offset.saturating_add(length))),
    );
    let no_record = |index: usize, (tag, _, _): &([u8; 4], u64, u64)| {
        let Some(at) = held
            .checked_add(index)
            .and_then(|index| index.checked_mul(RECORD))
            .and_then(|at| at.checked_add(RECORDS_AT))
            // not a repair: a record past `u64` is not left out, and the departure stays refused.
            .and_then(|at| u64::try_from(at).ok())
        else {
            return false;
        };
        tag.iter().any(|byte| !(0x20..=0x7E).contains(byte))
            // A table that starts at the record's first byte or before it, and ends at its last or
            // after it.
            && at
                .checked_add(1)
                .and_then(|after| coverage.reached_from_before(after))
                .zip(at.checked_add(16))
                .is_some_and(|(table_end, record_end)| record_end <= table_end)
    };
    (held > 0
        && past
            .iter()
            .enumerate()
            .all(|(index, record)| !inside(record) && no_record(index, record)))
    .then_some(held)
}

/// Whether `departure` is a table past the end at a record past the `held` ones (ADR 8110).
fn past_held(departure: &Departure, held: Option<usize>) -> bool {
    departure.fault == Fault::TableOutside
        && held
            .and_then(|held| held.checked_mul(16))
            .and_then(|at| at.checked_add(12))
            .is_some_and(|first| departure.at >= first)
}

/// `loca`'s last entry, where the judge found it past `glyf` and it reaches no further than the
/// four-byte boundary that ends `glyf`'s padding, every byte between them zero and no other
/// table's (ADR 8078): both `loca` pages have the entry end the last glyph's data, and the
/// bytes past `glyf`'s length are the padding both texts lay after a table, not the table's.
/// `None` for any other departure of `loca`, which stays refused.
fn glyf_end_site(data: &[u8], departures: &[Departure]) -> Option<GlyfEnd> {
    let departure = departures
        .iter()
        .find(|departure| matches!(departure.fault, Fault::LocaPastGlyf(_)))?;
    let Fault::LocaPastGlyf(following) = departure.fault else {
        return None;
    };
    let records = sfnt_records(data)?;
    let tables = tables_of(data)?;
    // not a repair: a record past `usize` locates no table, and the departure stays refused.
    let place = |tag: &[u8; 4]| -> Option<(usize, usize)> {
        let (_, offset, length) = records.iter().find(|(found, ..)| found == tag)?;
        Some((
            usize::try_from(*offset).ok()?,
            usize::try_from(*length).ok()?,
        ))
    };
    let (loca_at, _) = place(b"loca")?;
    let (glyf_at, length) = place(b"glyf")?;
    let glyphs = be16(table_of_bytes(&tables, *b"maxp")?, NUM_GLYPHS)?;
    let long = match be16(table_of_bytes(&tables, *b"head")?, INDEX_TO_LOC_FORMAT)? {
        0 => false,
        1 => true,
        _ => return None,
    };
    let glyph = glyphs.checked_sub(1)?;
    let entry = following.checked_mul(if long { 4 } else { 2 })?;
    let (_, stated) = located(table_of_bytes(&tables, *b"loca")?, long, usize::from(glyph))?;
    let (padding_at, reached) = (glyf_at.checked_add(length)?, glyf_at.checked_add(stated)?);
    let padding = data.get(padding_at..reached)?;
    let others_clear = records.iter().all(|(tag, offset, extent)| {
        tag == b"glyf"
            || usize::try_from(*offset).is_ok_and(|at| {
                at >= reached
                    || usize::try_from(*extent)
                        // not a repair: a record past `usize` is no table ending before the
                        // padding, and the site stands only where every record is read.
                        .ok()
                        .and_then(|extent| at.checked_add(extent))
                        .is_some_and(|end| end <= padding_at)
            })
    });
    (following == usize::from(glyphs)
        && departure.at == loca_at.checked_add(entry)?
        && stated > length
        && stated <= length.checked_next_multiple_of(4)?
        && (long || length % 2 == 0)
        && padding.iter().all(|&byte| byte == 0)
        && others_clear)
        .then_some(GlyfEnd {
            entry,
            long,
            length,
        })
}

/// Whether `departure` is `loca`'s last entry past `glyf` that `end` restates.
fn at_glyf_end(departure: &Departure, end: Option<GlyfEnd>) -> bool {
    end.is_some() && matches!(departure.fault, Fault::LocaPastGlyf(_))
}

/// The program with `maxp`'s `numGlyphs` written as the count `loca` holds, where the judge found
/// `loca` short of the count `maxp` states and both tables that hold the glyphs agree on fewer
/// (ADR 9222): `loca` holds whole entries, the last of them `glyf`'s length, and `hmtx` is exactly
/// as long as `numberOfHMetrics` and that count make it. `None` for any other short `loca`, which
/// stays refused by the judge's departure.
fn count_held(data: &[u8], departures: &[Departure]) -> Option<Vec<u8>> {
    /// The bytes of one `hmtx` pair and of one bearing (both `hmtx` pages).
    const PAIR: usize = 4;
    const BEARING: usize = 2;

    if !departures.iter().any(|departure| {
        departure.table == Some(*b"loca") && matches!(departure.fault, Fault::TableShort { .. })
    }) {
        return None;
    }
    let tables = tables_of(data)?;
    let long = match be16(table_of_bytes(&tables, *b"head")?, INDEX_TO_LOC_FORMAT)? {
        0 => false,
        1 => true,
        _ => return None,
    };
    let width = if long { 4 } else { 2 };
    let loca = table_of_bytes(&tables, *b"loca")?;
    if loca.len().checked_rem(width)? != 0 {
        return None;
    }
    let held = loca.len().checked_div(width)?.checked_sub(1)?;
    let stated = usize::from(be16(table_of_bytes(&tables, *b"maxp")?, NUM_GLYPHS)?);
    let (_, last_end) = located(loca, long, held.checked_sub(1)?)?;
    let glyf = table_of_bytes(&tables, *b"glyf")?;
    let pairs = usize::from(be16(
        table_of_bytes(&tables, *b"hhea")?,
        NUMBER_OF_H_METRICS,
    )?);
    let metrics = pairs
        .checked_mul(PAIR)?
        .checked_add(held.checked_sub(pairs)?.checked_mul(BEARING)?)?;
    if held >= stated
        || pairs == 0
        || last_end != glyf.len()
        || table_of_bytes(&tables, *b"hmtx")?.len() != metrics
    {
        return None;
    }
    let (_, maxp_at, _) = sfnt_records(data)?
        .into_iter()
        .find(|(tag, _, _)| tag == b"maxp")?;
    // not a repair: a table past `usize` is not counted, and `loca`'s departure stays refused.
    let field = usize::try_from(maxp_at).ok()?.checked_add(NUM_GLYPHS)?;
    let mut counted = data.to_vec();
    counted
        .get_mut(field..field.checked_add(2)?)?
        // not a repair: `held` is below `numGlyphs`, a 16-bit field, so it fits; were it not, the
        // count is not written and `loca`'s departure stays refused.
        .copy_from_slice(&u16::try_from(held).ok()?.to_be_bytes());
    // The checksums the field changes are the directory's, which the restatement that follows
    // sums again.
    Some(counted)
}

/// Every table of `counted` the program's but for `maxp`'s `numGlyphs`, written below the
/// program's, and every glyph of the program's count drawn from `counted` as from the program,
/// those past the new count drawing nothing in either (ADR 9222).
///
/// # Errors
///
/// [`NotFollowed::TablesChanged`] where a byte other than the count differs, and
/// [`NotFollowed::CountDraws`] naming the first glyph drawn otherwise.
fn count_proved(data: &[u8], counted: &[u8]) -> Result<(), NotFollowed> {
    let field = NUM_GLYPHS..NUM_GLYPHS.saturating_add(2);
    let outside = |maxp: &[u8]| -> Vec<u8> {
        maxp.iter()
            .enumerate()
            .filter(|(at, _)| !field.contains(at))
            .map(|(_, &byte)| byte)
            .collect()
    };
    let (Some(before), Some(after)) = (tables_of(data), tables_of(counted)) else {
        return Err(NotFollowed::TablesChanged);
    };
    let lowered = |before: &[u8], after: &[u8]| {
        outside(before) == outside(after)
            && be16(after, NUM_GLYPHS)
                .zip(be16(before, NUM_GLYPHS))
                .is_some_and(|(after, before)| after < before)
    };
    let same = before.len() == after.len()
        && before.iter().all(|(tag, bytes)| {
            after.get(tag).is_some_and(|written| match tag {
                b"maxp" => lowered(bytes, written),
                _ => bytes == written,
            })
        });
    if !same {
        return Err(NotFollowed::TablesChanged);
    }
    crate::as_read::sfnt_draws_alike_counted_down(data, counted)
        .map_err(|apart| NotFollowed::CountDraws(apart.to_string()))
}

/// A table of `tables` by its tag.
fn table_of_bytes<'t>(tables: &BTreeMap<[u8; 4], &'t [u8]>, tag: [u8; 4]) -> Option<&'t [u8]> {
    tables.get(&tag).copied()
}

/// `loca` with its last entry written as `glyf`'s length where `end` names it (ADR 8078).
fn loca_ended(loca: &[u8], end: Option<GlyfEnd>) -> Cow<'_, [u8]> {
    let Some(end) = end else {
        return Cow::Borrowed(loca);
    };
    let mut written = loca.to_vec();
    let value: Option<Vec<u8>> = if end.long {
        u32::try_from(end.length)
            // not a repair: a length past the entry's width is not written, `loca` stays as it
            // was, and the judge, asked again, refuses it.
            .ok()
            .map(|value| value.to_be_bytes().to_vec())
    } else {
        u16::try_from(end.length / 2)
            // not a repair: as above, for the short format's halved length.
            .ok()
            .map(|value| value.to_be_bytes().to_vec())
    };
    let width = if end.long { 4 } else { 2 };
    match (
        value,
        written.get_mut(end.entry..end.entry.saturating_add(width)),
    ) {
        (Some(value), Some(field)) => field.copy_from_slice(&value),
        // not a repair: nothing written, and the program is judged again as it stands.
        _ => return Cow::Borrowed(loca),
    }
    Cow::Owned(written)
}

/// Whether `after` is `before` with, at most, `loca`'s last entry written as `end` gives it.
fn only_end_written(before: &[u8], after: &[u8], end: Option<GlyfEnd>) -> bool {
    loca_ended(before, end).as_ref() == after
}

/// Every glyph the program draws drawn from the restatement as from the program, and every glyph
/// it does not draw — the last, whose range ran past `glyf`, and each composite naming it — drawn
/// from the restatement, whose last glyph the judge, asked again, has read whole inside the table
/// (ADR 8078).
fn last_glyph_drawn(data: &[u8], restated: &[u8]) -> Result<(), NotFollowed> {
    crate::as_read::sfnt_draws_alike_or_newly(data, restated)
        .map_err(|apart| NotFollowed::GlyfEndDraws(apart.to_string()))
}

/// Where in `cmap` the judge found `what` in a subtable: each departure's place in the program,
/// less the table's.
fn cmap_sites(data: &[u8], departures: &[Departure], what: CmapFault) -> Vec<usize> {
    // not a repair: a program with no readable `cmap` record has no search fields to derive, and
    // the judge names what departs instead.
    let Some(cmap_at) = cmap_offset(data) else {
        return Vec::new();
    };
    let mut sites: Vec<usize> = departures
        .iter()
        .filter(|departure| matches!(&departure.fault, Fault::Cmap { what: found, .. } if *found == what))
        .filter_map(|departure| departure.at.checked_sub(cmap_at))
        .collect();
    // Two records naming one subtable find its fields twice; they are written once.
    sites.sort_unstable();
    sites.dedup();
    sites
}

/// Where `cmap` starts in `data`, by its record; `None` where no record names it or its offset is
/// past `usize`.
fn cmap_offset(data: &[u8]) -> Option<usize> {
    sfnt_records(data)
        .and_then(|records| records.into_iter().find(|(tag, ..)| tag == b"cmap"))
        // not a repair: an offset past `usize` locates no table, and the judge names the program.
        .and_then(|(_, offset, _)| usize::try_from(offset).ok())
}

/// Where a format 4 subtable of `segments` segments holds its last segment's `endCode`,
/// `startCode`, `idDelta` and `idRangeOffset`, counted from the subtable's start: both `cmap`
/// pages give fourteen bytes of fixed fields, then the four arrays of `segments` entries, with
/// `reservedPad` after the first.
fn last_segment_fields(segments: usize) -> Option<[usize; 4]> {
    let array = segments.checked_mul(2)?;
    let last = array.checked_sub(2)?;
    let ends: usize = 14;
    let starts = ends.checked_add(array)?.checked_add(2)?;
    let deltas = starts.checked_add(array)?;
    let ranges = deltas.checked_add(array)?;
    Some([
        ends.checked_add(last)?,
        starts.checked_add(last)?,
        deltas.checked_add(last)?,
        ranges.checked_add(last)?,
    ])
}

/// Each format 4 subtable of `data`'s `cmap` whose `idRangeOffset` the judge found landing
/// outside it in its last segment, where that segment is 0xFFFF to 0xFFFF and its `idDelta` is 1:
/// the subtable's start and the field's place, both in `cmap` (ADR 8045).
fn terminal_sites(data: &[u8], departures: &[Departure]) -> Vec<(usize, usize)> {
    let fields = cmap_sites(data, departures, CmapFault::RangeOffset(4));
    if fields.is_empty() {
        return Vec::new();
    }
    // not a repair: a program whose tables do not lie inside it has no subtable to write, and the
    // judge names its departures instead.
    let Some(cmap) = tables_of(data).and_then(|tables| tables.get(b"cmap").copied()) else {
        return Vec::new();
    };
    let Some((_, records)) = encoding_records(cmap) else {
        return Vec::new();
    };
    let mut subtables: Vec<usize> = records
        .iter()
        .filter_map(|record| record.last_chunk::<4>())
        // not a repair: an offset past `usize` names no subtable inside the table.
        .filter_map(|offset| usize::try_from(u32::from_be_bytes(*offset)).ok())
        .collect();
    // Two records naming one subtable name its last segment once.
    subtables.sort_unstable();
    subtables.dedup();
    subtables
        .into_iter()
        .filter_map(|subtable| {
            if be16(cmap, subtable)? != 4 {
                return None;
            }
            let segments = usize::from(be16(cmap, subtable.checked_add(6)?)? / 2);
            let [end, start, delta, range] = last_segment_fields(segments)?;
            let field = |within: usize| be16(cmap, subtable.checked_add(within)?);
            let missing_glyph =
                field(end)? == 0xFFFF && field(start)? == 0xFFFF && field(delta)? == 1;
            let range = subtable.checked_add(range)?;
            (missing_glyph && fields.contains(&range)).then_some((subtable, range))
        })
        .collect()
}

/// Whether `departure` is an `idRangeOffset` landing outside its subtable at one of `terminals`.
fn at_terminal(
    departure: &Departure,
    cmap_at: Option<usize>,
    terminals: &[(usize, usize)],
) -> bool {
    matches!(
        departure.fault,
        Fault::Cmap {
            what: CmapFault::RangeOffset(4),
            ..
        }
    ) && cmap_at
        .and_then(|cmap_at| departure.at.checked_sub(cmap_at))
        .is_some_and(|site| terminals.iter().any(|&(_, field)| field == site))
}

/// Every table of `data`, its bytes as its record gives them, laid out under a directory of their
/// own in ascending order of tag; `glyf` with bit 4 cleared in the flag words `sites` names, `cmap`
/// with its records sorted and the format 4 search fields, lengths and pads `sites` names written, `hhea`'s
/// `numberOfHMetrics` lowered to the glyph count where it is above it, and `hmtx` given a zero
/// bearing for each glyph with no outline it omits one for. `Ok(None)` where a record does not lie
/// inside the program or the directory does not lay out.
///
/// # Errors
///
/// [`NotFollowed::TableTwice`] and [`NotFollowed::BearingUnstated`].
fn laid_out_again(data: &[u8], sites: &Sites<'_>) -> Result<Option<Vec<u8>>, NotFollowed> {
    let Some(mut records) = sfnt_records(data) else {
        return Ok(None);
    };
    if let Some(held) = sites.held {
        records.truncate(held);
    }
    let mut tables = BTreeMap::new();
    for (tag, offset, length) in records {
        // not a repair: a record past `usize` lays nothing out (`Ok(None)`), and the caller refuses
        // the program by its first departure.
        let bytes = usize::try_from(offset).ok().and_then(|at| {
            let end = at.checked_add(usize::try_from(length).ok()?)?;
            data.get(at..end)
        });
        let Some(bytes) = bytes else {
            return Ok(None);
        };
        let bytes = match &tag {
            b"glyf" => reserved_cleared(bytes, sites.reserved),
            b"loca" => loca_ended(bytes, sites.glyf_end),
            b"cmap" => searched_written(
                terminals_cleared(
                    pads_cleared(
                        lengths_cut(
                            searches_derived(records_sorted(bytes), &sites.searches),
                            &sites.lengths,
                        ),
                        &sites.pads,
                    ),
                    &sites.terminals,
                ),
                &sites.searched,
            ),
            _ => Cow::Borrowed(bytes),
        };
        if tables.insert(tag, bytes).is_some() {
            return Err(NotFollowed::TableTwice(tag));
        }
    }
    if let Some(hhea) = count_lowered(&tables) {
        tables.insert(*b"hhea", Cow::Owned(hhea));
    }
    if let Some(hmtx) = bearings_appended(&tables)? {
        tables.insert(*b"hmtx", Cow::Owned(hmtx));
    }
    let kept: Vec<(&[u8], &[u8])> = tables
        .iter()
        .map(|(tag, bytes)| (tag.as_slice(), bytes.as_ref()))
        .collect();
    Ok(laid_out(data, &kept))
}

/// Where `numberOfHMetrics` stands in `hhea` (both texts' `hhea` pages).
const NUMBER_OF_H_METRICS: usize = 34;
/// Where `numGlyphs` stands in `maxp` (both texts' `maxp` pages).
const NUM_GLYPHS: usize = 4;
/// Where `indexToLocFormat` stands in `head` (both texts' `head` pages).
const INDEX_TO_LOC_FORMAT: usize = 50;

/// A table among `tables`, as bytes.
fn table_of<'t>(tables: &'t BTreeMap<[u8; 4], Cow<'_, [u8]>>, tag: [u8; 4]) -> Option<&'t [u8]> {
    tables.get(&tag).map(AsRef::as_ref)
}

/// `hhea` with `numberOfHMetrics` written as the glyph count, where it states more pairs than
/// there are glyphs and `hmtx` holds every pair it states (ADR 7677): every glyph keeps the pair
/// at its own index, and the pairs past the count belong to no glyph. `None` where the count is not
/// above the glyph count, or `hmtx` ends before the pairs it states, which a reader that reads the
/// pairs whole (`read-fonts`) then reads as none, so that lowering the count would change every
/// advance it reads.
fn count_lowered(tables: &BTreeMap<[u8; 4], Cow<'_, [u8]>>) -> Option<Vec<u8>> {
    let glyphs = be16(table_of(tables, *b"maxp")?, NUM_GLYPHS)?;
    let hhea = table_of(tables, *b"hhea")?;
    let stated = be16(hhea, NUMBER_OF_H_METRICS)?;
    let held = table_of(tables, *b"hmtx")?.len() / 4;
    if glyphs == 0 || stated <= glyphs || held < usize::from(stated) {
        return None;
    }
    let mut lowered = hhea.to_vec();
    lowered
        .get_mut(NUMBER_OF_H_METRICS..NUMBER_OF_H_METRICS.checked_add(2)?)?
        .copy_from_slice(&glyphs.to_be_bytes());
    Some(lowered)
}

/// `hmtx` with a zero bearing appended for each glyph past the bearings it holds, where every
/// such glyph has no outline (ADR 7677): OpenType's `hmtx` page has such a glyph's bearing be
/// zero, and it positions nothing. `Ok(None)` where the table is long enough, or ends before an
/// advance or inside a bearing, which the judge then names.
///
/// # Errors
///
/// [`NotFollowed::BearingUnstated`] naming the first glyph with an outline whose bearing the table
/// omits.
fn bearings_appended(
    tables: &BTreeMap<[u8; 4], Cow<'_, [u8]>>,
) -> Result<Option<Vec<u8>>, NotFollowed> {
    let counts = || -> Option<(u16, u16, &[u8])> {
        let glyphs = be16(table_of(tables, *b"maxp")?, NUM_GLYPHS)?;
        let pairs = be16(table_of(tables, *b"hhea")?, NUMBER_OF_H_METRICS)?;
        Some((glyphs, pairs, table_of(tables, *b"hmtx")?))
    };
    // not a repair: a program without the three tables has no bearings to supply, and the judge
    // names what it lacks.
    let Some((glyphs, pairs, hmtx)) = counts() else {
        return Ok(None);
    };
    let Some(bearings) = glyphs.checked_sub(pairs) else {
        return Ok(None);
    };
    let advances = usize::from(pairs).saturating_mul(4);
    let needs = advances.saturating_add(usize::from(bearings).saturating_mul(2));
    let Some(beyond) = hmtx.len().checked_sub(advances) else {
        return Ok(None);
    };
    if hmtx.len() >= needs || !beyond.is_multiple_of(2) {
        return Ok(None);
    }
    // The table ends before `needs`, so it holds fewer bearings than `bearings` and `held` is below
    // the glyph count; one that did not fit would hold them all.
    let Ok(held) = u16::try_from(beyond / 2) else {
        return Ok(None);
    };
    let held = pairs.saturating_add(held);
    let empty = |glyph: u16| -> Option<bool> {
        let long = be16(table_of(tables, *b"head")?, INDEX_TO_LOC_FORMAT)? != 0;
        let (start, end) = located(table_of(tables, *b"loca")?, long, usize::from(glyph))?;
        Some(start == end)
    };
    if let Some(glyph) = (held..glyphs).find(|&glyph| empty(glyph) != Some(true)) {
        return Err(NotFollowed::BearingUnstated(glyph));
    }
    let mut appended = hmtx.to_vec();
    appended.resize(needs, 0);
    Ok(Some(appended))
}

/// Each byte of `glyf` the restatement clears a reserved bit in, and the bit: bit 4 in the low byte
/// of each component flag word (ADR 7621), bit 7 of each point flag (ADR 8157).
fn reserved_bits(reserved: &Reserved) -> BTreeMap<usize, u8> {
    let mut bits = BTreeMap::new();
    // The flag word is big-endian, so bit 4 is in its second byte.
    for low in reserved
        .components
        .iter()
        .filter_map(|word| word.checked_add(1))
    {
        bits.insert(low, COMPONENT_BIT_4);
    }
    for &point in &reserved.points {
        bits.insert(point, POINT_BIT_7);
    }
    bits
}

/// `glyf` with each bit [`reserved_bits`] names cleared; the bytes as they are where it names none.
fn reserved_cleared<'a>(glyf: &'a [u8], reserved: &Reserved) -> Cow<'a, [u8]> {
    let bits = reserved_bits(reserved);
    if bits.is_empty() {
        return Cow::Borrowed(glyf);
    }
    let mut cleared = glyf.to_vec();
    for (at, bit) in bits {
        if let Some(byte) = cleared.get_mut(at) {
            *byte &= !bit;
        }
    }
    Cow::Owned(cleared)
}

/// The encoding records of a `cmap` table: where they end, and each eight-byte record.
fn encoding_records(cmap: &[u8]) -> Option<(usize, Vec<&[u8; 8]>)> {
    let count = usize::from(u16::from_be_bytes([*cmap.get(2)?, *cmap.get(3)?]));
    let end = count.checked_mul(8)?.checked_add(4)?;
    Some((end, cmap.get(4..end)?.as_chunks::<8>().0.iter().collect()))
}

/// `cmap` with its encoding records sorted by platform and then encoding, stably, each record's
/// eight bytes moved whole; the bytes as they are where the records are not all inside it.
fn records_sorted(cmap: &[u8]) -> Cow<'_, [u8]> {
    let Some((end, mut records)) = encoding_records(cmap) else {
        return Cow::Borrowed(cmap);
    };
    let (Some(header), Some(rest)) = (cmap.get(..4), cmap.get(end..)) else {
        return Cow::Borrowed(cmap);
    };
    // The key is the record's first four bytes, platform then encoding, each big-endian, so their
    // byte order is their numeric order.
    records.sort_by(|one, other| one.first_chunk::<4>().cmp(&other.first_chunk::<4>()));
    let mut sorted = header.to_vec();
    for record in records {
        sorted.extend_from_slice(record);
    }
    sorted.extend_from_slice(rest);
    Cow::Owned(sorted)
}

/// `cmap` with the three search fields of each format 4 subtable `sites` names written as its
/// `segCountX2` derives them (ADR 7678); the bytes as they are where it names none. A site inside
/// the encoding records, or too near the table's end, is left to be judged again.
fn searches_derived<'a>(cmap: Cow<'a, [u8]>, sites: &[usize]) -> Cow<'a, [u8]> {
    let Some((records_end, _)) = encoding_records(&cmap) else {
        return cmap;
    };
    let mut written = cmap;
    for &site in sites
        .iter()
        .filter(|&&site| site >= records_end.saturating_add(2))
    {
        let Some(doubled) = site.checked_sub(2).and_then(|at| be16(&written, at)) else {
            continue;
        };
        let fields = derived_search(u32::from(doubled / 2), 2);
        let Some(place) = site
            .checked_add(6)
            .and_then(|end| written.to_mut().get_mut(site..end))
        else {
            continue;
        };
        for (slot, field) in place.as_chunks_mut::<2>().0.iter_mut().zip(fields) {
            // not a repair: each field is at most `segCountX2`, a 16-bit value, so it fits.
            *slot = u16::try_from(field).unwrap_or(u16::MAX).to_be_bytes();
        }
    }
    written
}

/// `cmap` with the `length` of each format 4 subtable `sites` names written as the bytes the table
/// holds from the subtable's offset, where the length stated runs past the table's end (ADR 7886)
/// or ends before the four arrays (ADR 8111), no encoding record names a subtable after it, and the four arrays its `segCountX2` sizes lie inside
/// the table (ADR 7886); the bytes as they are elsewhere, for the judge to name again. Whether each
/// `glyphIdArray` entry an `idRangeOffset` reaches lies inside is the judge's to say of the table
/// written.
fn lengths_cut<'a>(cmap: Cow<'a, [u8]>, sites: &[usize]) -> Cow<'a, [u8]> {
    let Some((records_end, records)) = encoding_records(&cmap) else {
        return cmap;
    };
    let offsets: Vec<usize> = records
        .iter()
        .filter_map(|record| record.get(4..).and_then(|offset| offset.first_chunk::<4>()))
        // not a repair: an offset past `usize` is read as after every site, so no subtable before
        // it is taken for the table's last and cut.
        .map(|offset| usize::try_from(u32::from_be_bytes(*offset)).unwrap_or(usize::MAX))
        .collect();
    let held = cmap.len();
    let mut written = cmap;
    for &site in sites.iter().filter(|&&site| site >= records_end) {
        let last = offsets.iter().all(|&offset| offset <= site);
        let format = be16(&written, site);
        let stated = be16(&written, site.saturating_add(SUBTABLE_LENGTH)).map(usize::from);
        let segments =
            be16(&written, site.saturating_add(6)).map(|doubled| usize::from(doubled / 2));
        // The fixed fields, the four arrays of `segments` entries and `reservedPad`.
        let arrays = segments.and_then(|segments| segments.checked_mul(8)?.checked_add(16));
        let Some(cut) = held.checked_sub(site) else {
            continue;
        };
        // A length past the table's end (ADR 7886), or short of the arrays the subtable's own
        // `segCountX2` sizes (ADR 8111): either way the arrays, inside the table, are the subtable's.
        let departs = stated
            .zip(arrays)
            .is_some_and(|(stated, arrays)| stated > cut || stated < arrays);
        if !last || format != Some(4) || !departs || arrays.is_none_or(|arrays| arrays > cut) {
            continue;
        }
        // not a repair: `cut` is below the 16-bit length stated, so it fits the field.
        let Ok(cut) = u16::try_from(cut) else {
            continue;
        };
        let field = site.saturating_add(SUBTABLE_LENGTH);
        if let Some(place) = field
            .checked_add(2)
            .and_then(|end| written.to_mut().get_mut(field..end))
        {
            place.copy_from_slice(&cut.to_be_bytes());
        }
    }
    written
}

/// `cmap` with each format 4 `reservedPad` `sites` names written as zero, the value both `cmap`
/// pages give it (ADR 7909); a site inside the encoding records, or past the table's end, is left
/// to be judged again.
fn pads_cleared<'a>(cmap: Cow<'a, [u8]>, sites: &[usize]) -> Cow<'a, [u8]> {
    let Some((records_end, _)) = encoding_records(&cmap) else {
        return cmap;
    };
    let mut written = cmap;
    for &site in sites.iter().filter(|&&site| site >= records_end) {
        if let Some(place) = site
            .checked_add(2)
            .and_then(|end| written.to_mut().get_mut(site..end))
        {
            place.fill(0);
        }
    }
    written
}

/// `cmap` with the last segment's `idRangeOffset` of each format 4 subtable `terminals` names
/// written as 0, so that the producer's `idDelta` of 1 maps 0xFFFF to glyph 0 (ADR 8045); a site
/// inside the encoding records, or past the table's end, is left to be judged again.
fn terminals_cleared<'a>(cmap: Cow<'a, [u8]>, terminals: &[(usize, usize)]) -> Cow<'a, [u8]> {
    let Some((records_end, _)) = encoding_records(&cmap) else {
        return cmap;
    };
    let mut written = cmap;
    for &(_, field) in terminals.iter().filter(|&&(_, field)| field >= records_end) {
        if let Some(place) = field
            .checked_add(2)
            .and_then(|end| written.to_mut().get_mut(field..end))
        {
            place.fill(0);
        }
    }
    written
}

/// The format 4 subtable at `site` in `cmap`, as `read-fonts` reads it: to the table's end.
fn format_4(cmap: &[u8], site: usize) -> Option<Cmap4<'_>> {
    cmap.get(site..)
        // not a repair: a subtable `read-fonts` cannot read maps no code, which is that reader's
        // own answer, before the cut as after it.
        .and_then(|subtable| Cmap4::read(FontData::new(subtable)).ok())
}

/// The first code a format 4 subtable at one of `sites` maps to another glyph in `restated` than in
/// `data`, every code of the subtable's 16 bits asked through `read-fonts`.
fn first_code_cut_otherwise(data: &[u8], restated: &[u8], sites: &[usize]) -> Option<u32> {
    if sites.is_empty() {
        return None;
    }
    let before = tables_of(data)?.get(b"cmap").copied()?;
    let after = tables_of(restated)?.get(b"cmap").copied()?;
    sites.iter().find_map(|&site| {
        let (was, is) = (format_4(before, site), format_4(after, site));
        (0..=u32::from(u16::MAX)).find(|&code| {
            was.as_ref().and_then(|was| was.map_codepoint(code))
                != is.as_ref().and_then(|is| is.map_codepoint(code))
        })
    })
}

/// The first code a format 4 subtable at one of `terminals` maps otherwise in `restated` than in
/// `data`, every code of the subtable's 16 bits asked through `read-fonts`: 0xFFFF must reach
/// glyph 0 in `restated`, which the source's subtable does not hold an answer for, and every other
/// code the glyph it reached (ADR 8045).
fn first_code_ended_otherwise(
    data: &[u8],
    restated: &[u8],
    terminals: &[(usize, usize)],
) -> Option<u32> {
    if terminals.is_empty() {
        return None;
    }
    let before = tables_of(data)?.get(b"cmap").copied()?;
    let after = tables_of(restated)?.get(b"cmap").copied()?;
    let asked = |subtable: &Option<Cmap4<'_>>, code: u32| {
        subtable
            .as_ref()
            .and_then(|subtable| subtable.map_codepoint(code))
            .map(skrifa::GlyphId::to_u32)
    };
    let terminal = u32::from(u16::MAX);
    terminals.iter().find_map(|&(subtable, _)| {
        let (was, is) = (format_4(before, subtable), format_4(after, subtable));
        (0..=terminal).find(|&code| {
            if code == terminal {
                asked(&is, code) != Some(0)
            } else {
                asked(&was, code) != asked(&is, code)
            }
        })
    })
}

/// The first of a simple font's codes whose glyph, asked of every subtable in the order the
/// records list them ([`in_turn`]), `restated` answers otherwise than `data`, each subtable at one
/// of `searched` read in `data` by the text's search (ADR 8158).
fn first_code_drawn_otherwise(
    data: &[u8],
    restated: &[u8],
    searched: &[(usize, usize)],
) -> Option<u32> {
    let before = tables_of(data)?.get(b"cmap").copied()?;
    let after = tables_of(restated)?.get(b"cmap").copied()?;
    if before == after {
        return None;
    }
    let before = searched_written(Cow::Borrowed(before), searched);
    let before = before.as_ref();
    // not a repair: a table `read-fonts` cannot read maps nothing to the code table's last tier,
    // which reads it the same way, so `None` is that tier's own answer, before as after.
    let before = Cmap::read(FontData::new(before)).ok();
    // not a repair: as above, for the sorted table.
    let after = Cmap::read(FontData::new(after)).ok();
    let asked = |cmap: &Option<Cmap<'_>>, code| cmap.as_ref().and_then(|cmap| in_turn(cmap, code));
    // A simple font's code table holds the 256 single-byte codes, and `in_turn` is asked of no
    // others.
    (0..=255).find(|&code| asked(&before, code) != asked(&after, code))
}

/// Each format 4 subtable of `data`'s `cmap` holding a segment the judge found sharing an
/// `endCode` (ADR 8158) that the text's search restates: its start and end in `cmap`. None where a
/// cut `length` or a terminal is written at or after one, which would be proved at a place the
/// restatement moves; such a subtable stays refused by name.
///
/// # Errors
///
/// [`NotFollowed::CmapSearchDraws`] where a restatement reads a code otherwise than the text's
/// search reads it in the program, and [`NotFollowed::CmapSearchPastBound`] where the subtables
/// pass the bound one program's `cmap` is given.
fn searched_sites(
    data: &[u8],
    departures: &[Departure],
    lengths: &[usize],
    terminals: &[(usize, usize)],
) -> Result<Vec<(usize, usize)>, NotFollowed> {
    let faults = cmap_sites(data, departures, CmapFault::Order(4));
    if faults.is_empty() {
        return Ok(Vec::new());
    }
    // not a repair: a program whose `cmap` or its records cannot be read restates no subtable, and
    // the judge's departure stays refused by name.
    let Some(cmap) = tables_of(data).and_then(|tables| tables.get(b"cmap").copied()) else {
        return Ok(Vec::new());
    };
    let Some(subtables) = cmap_search::subtable_offsets(cmap) else {
        return Ok(Vec::new());
    };
    let mut sites = Vec::new();
    let mut work = Work::new();
    for at in subtables {
        let Some(end) = at
            .checked_add(2)
            .and_then(|field| be16(cmap, field))
            .and_then(|length| at.checked_add(usize::from(length)))
        else {
            continue;
        };
        if !faults.iter().any(|fault| (at..end).contains(fault)) {
            continue;
        }
        match cmap_search::proved(cmap, at, &mut work) {
            Ok(Proved::Alike(_)) => sites.push((at, end)),
            Ok(Proved::Otherwise(code)) => return Err(NotFollowed::CmapSearchDraws(code)),
            Ok(Proved::Unrestated) => {}
            Err(WorkSpent) => return Err(NotFollowed::CmapSearchPastBound),
        }
    }
    sites.sort_unstable();
    if let Some(&(first, _)) = sites.first()
        && (lengths.iter().any(|&site| site >= first)
            || terminals.iter().any(|&(site, _)| site >= first))
    {
        return Ok(Vec::new());
    }
    Ok(sites)
}

/// Whether `departure` is two format 4 segments sharing an `endCode` inside one of `searched`.
fn at_searched(departure: &Departure, cmap_at: Option<usize>, searched: &[(usize, usize)]) -> bool {
    matches!(
        departure.fault,
        Fault::Cmap {
            what: CmapFault::Order(4),
            ..
        }
    ) && cmap_at
        .and_then(|cmap_at| departure.at.checked_sub(cmap_at))
        .is_some_and(|site| searched.iter().any(|&(at, end)| (at..end).contains(&site)))
}

/// `cmap` with each subtable `searched` names restated by the text's search; the bytes as they
/// are where one is not, which the judge, asked again, refuses.
fn searched_written<'a>(cmap: Cow<'a, [u8]>, searched: &[(usize, usize)]) -> Cow<'a, [u8]> {
    if searched.is_empty() {
        return cmap;
    }
    let starts: Vec<usize> = searched.iter().map(|&(at, _)| at).collect();
    match cmap_search::cmap_searched(&cmap, &starts) {
        Some(written) => Cow::Owned(written),
        // not a repair: nothing written, and the program is judged again as it stands.
        None => cmap,
    }
}

/// The first code a subtable at one of `searched` in `data`'s `cmap` reads, by the text's search,
/// as another glyph than its restatement in `restated` reads through `read-fonts`; each found in
/// `restated` by the first record naming the same platform and encoding as one naming it in
/// `data` (ADR 8158).
fn first_code_searched_after(
    data: &[u8],
    restated: &[u8],
    searched: &[(usize, usize)],
) -> Option<u32> {
    if searched.is_empty() {
        return None;
    }
    let before = tables_of(data)?.get(b"cmap").copied()?;
    let after = tables_of(restated)?.get(b"cmap").copied()?;
    let (_, was) = encoding_records(before)?;
    let (_, is) = encoding_records(after)?;
    let offset = |record: &[u8; 8]| {
        record
            .last_chunk::<4>()
            // not a repair: an offset past `usize` names no subtable, and the code 0 refuses.
            .and_then(|offset| usize::try_from(u32::from_be_bytes(*offset)).ok())
    };
    searched.iter().find_map(|&(at, _)| {
        let key = was
            .iter()
            .find(|record| offset(record) == Some(at))?
            .first_chunk::<4>();
        let moved = is
            .iter()
            .find(|record| record.first_chunk::<4>() == key)
            .and_then(|record| offset(record));
        // not a repair: a restatement whose subtable cannot be found is refused at code 0.
        let Some(subtable) = moved.and_then(|moved| after.get(moved..)) else {
            return Some(0);
        };
        cmap_search::first_code_searched_otherwise(before, at, subtable)
    })
}

/// Whether `restated` holds the tags `data` holds, each table the same bytes but for what the
/// restatement writes: `head`'s `checkSumAdjustment`, bit 4 of the `glyf` flag words `sites`
/// names, `loca`'s last entry where `sites` names it, the order of `cmap`'s records and the format 4
/// search fields, lengths and pads `sites` names, `numberOfHMetrics` lowered to the glyph count,
/// and zeros after `hmtx`'s bytes.
fn same_tables(data: &[u8], restated: &[u8], sites: &Sites<'_>) -> bool {
    let (Some(before), Some(after)) = (tables_held(data, sites.held), tables_of(restated)) else {
        return false;
    };
    let glyphs = before.get(b"maxp").and_then(|maxp| be16(maxp, NUM_GLYPHS));
    before.len() == after.len()
        && before.iter().all(|(tag, bytes)| {
            after.get(tag).is_some_and(|written| match tag {
                b"head" => without_adjustment(bytes) == without_adjustment(written),
                b"glyf" => only_reserved_cleared(bytes, written, sites.reserved),
                b"loca" => only_end_written(bytes, written, sites.glyf_end),
                b"cmap" => only_records_sorted(bytes, written, sites),
                b"hhea" => bytes == written || only_count_lowered(bytes, written, glyphs),
                b"hmtx" => only_zeros_appended(bytes, written),
                _ => bytes == written,
            })
        })
}

/// Whether `after` is `before` with `numberOfHMetrics` written as the glyph count, below the
/// count `before` states, and every other byte the same.
fn only_count_lowered(before: &[u8], after: &[u8], glyphs: Option<u16>) -> bool {
    let field = NUMBER_OF_H_METRICS..NUMBER_OF_H_METRICS.saturating_add(2);
    let outside = |table: &[u8]| -> Vec<u8> {
        table
            .iter()
            .enumerate()
            .filter(|(at, _)| !field.contains(at))
            .map(|(_, &byte)| byte)
            .collect()
    };
    let (stated, written) = (
        be16(before, NUMBER_OF_H_METRICS),
        be16(after, NUMBER_OF_H_METRICS),
    );
    before.len() == after.len()
        && outside(before) == outside(after)
        && written.is_some()
        && written == glyphs
        && stated > written
}

/// Whether `after` is `before` followed by zeros alone.
fn only_zeros_appended(before: &[u8], after: &[u8]) -> bool {
    after
        .strip_prefix(before)
        .is_some_and(|appended| appended.iter().all(|&byte| byte == 0))
}

/// Whether `after` is `before` with, at most, each bit [`reserved_bits`] names cleared: every other
/// bit of `glyf` the same.
fn only_reserved_cleared(before: &[u8], after: &[u8], reserved: &Reserved) -> bool {
    let bits = reserved_bits(reserved);
    before.len() == after.len()
        && before
            .iter()
            .zip(after)
            .enumerate()
            .all(|(at, (&was, &is))| {
                was == is || bits.get(&at).is_some_and(|&bit| is == was & !bit)
            })
}

/// Whether `after` is `before` with its encoding records in ascending order of platform and
/// encoding, the same records, the format 4 search fields, lengths and pads `sites` names written, and
/// every other byte the same.
fn only_records_sorted(before: &[u8], after: &[u8], sites: &Sites<'_>) -> bool {
    let (Some((end, _)), Some((after_end, is))) =
        (encoding_records(before), encoding_records(after))
    else {
        return false;
    };
    let keys = |records: &[&[u8; 8]]| -> Vec<[u8; 8]> {
        let mut records: Vec<[u8; 8]> = records.iter().map(|&&record| record).collect();
        records.sort_unstable();
        records
    };
    // `before` with every write but the sort, which `after` must hold past its records, and whose
    // records — offsets moved by a subtable the search restated before them — `after` holds sorted.
    let expected = searched_written(
        terminals_cleared(
            pads_cleared(
                lengths_cut(
                    searches_derived(Cow::Borrowed(before), &sites.searches),
                    &sites.lengths,
                ),
                &sites.pads,
            ),
            &sites.terminals,
        ),
        &sites.searched,
    );
    let Some((expected_end, was)) = encoding_records(&expected) else {
        return false;
    };
    end == after_end
        && expected_end == end
        && before.get(..4) == after.get(..4)
        && expected.get(end..) == after.get(end..)
        && keys(&was) == keys(&is)
        && is
            .windows(2)
            .all(|pair| matches!(pair, [one, other] if one.first_chunk::<4>() <= other.first_chunk::<4>()))
}

/// Whether the restatement wrote `hhea` or `hmtx`, so that every glyph is drawn again to prove
/// none moved (ADR 7677).
fn metrics_restated(data: &[u8], restated: &[u8]) -> bool {
    let (Some(before), Some(after)) = (tables_of(data), tables_of(restated)) else {
        return true;
    };
    [b"hhea", b"hmtx"]
        .iter()
        .any(|tag| before.get(*tag) != after.get(*tag))
}

/// Each table's bytes by its tag; `None` where a record lies outside the program or a tag repeats.
pub(super) fn tables_of(data: &[u8]) -> Option<BTreeMap<[u8; 4], &[u8]>> {
    tables_held(data, None)
}

/// [`tables_of`] over the first `held` records, or every record where `held` is `None` (ADR 8110).
fn tables_held(data: &[u8], held: Option<usize>) -> Option<BTreeMap<[u8; 4], &[u8]>> {
    let mut records = sfnt_records(data)?;
    if let Some(held) = held {
        records.truncate(held);
    }
    let mut tables = BTreeMap::new();
    for (tag, offset, length) in records {
        // not a repair: a record past `usize` reads no tables (`None`), which refuses the
        // restatement.
        let at = usize::try_from(offset).ok()?;
        let end = at.checked_add(usize::try_from(length).ok()?)?;
        if tables.insert(tag, data.get(at..end)?).is_some() {
            return None;
        }
    }
    Some(tables)
}

/// A `head` table's bytes with `checkSumAdjustment` cut out.
fn without_adjustment(head: &[u8]) -> Vec<u8> {
    head.iter()
        .enumerate()
        .filter(|(at, _)| {
            !(CHECKSUM_ADJUSTMENT..CHECKSUM_ADJUSTMENT.saturating_add(4)).contains(at)
        })
        .map(|(_, &byte)| byte)
        .collect()
}
