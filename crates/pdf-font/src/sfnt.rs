//! An sfnt's table directory: what it says the program holds, and the repairs a `glyf` and
//! `loca` pair sometimes need.
//!
//! Everything here reads bytes a document supplied, and two of these functions *write* at
//! offsets computed from those bytes — which is why [`repaired_font_program`] is public. It is
//! the door `fuzz/fuzz_targets/sfnt.rs` knocks on, because a repair is a parser and gets
//! fuzzed (ADR 0175).
//!
//! §9.6.5.4's route from a character code to a glyph in the same container is
//! [`crate::truetype`]'s, and the tests of both modules are there: the fixtures that build an
//! sfnt serve them equally, and one copy of that builder is easier to keep right than two.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::RepairClass;

use crate::cmap_search::{Work, WorkSpent, segments_stated};
use crate::repair;

/// The glyph at which a `glyf` composite reached from `glyph` includes itself, or `None` where
/// every component chain from it ends.
///
/// Table 124 has a `/FontFile2` program "shall conform to the TrueType Reference Manual", and that
/// manual's `maxp` table (version 1.0, the one a `glyf` program states) gives the deepest nesting
/// of its composite glyphs as a finite count of levels. A composite whose components reach it
/// again has no such depth, so it describes no outline at all, and what it would draw is not the
/// program's statement but whatever depth a rasteriser gives up at (ADR 1411).
///
/// A walk of the component graph with each glyph finished once, so it costs at most one visit
/// per glyph the program holds; asked only where a code reached no outline, which is where the
/// sentence it supplies is wanted.
///
/// Public for the reason [`repaired_font_program`] is: it walks a graph read out of a document's
/// bytes, so it is a parser, and `fuzz/fuzz_targets/sfnt.rs` asks it directly.
#[must_use]
pub fn composite_cycle(data: &[u8], glyph: u16) -> Option<u16> {
    use skrifa::raw::TableProvider;
    use skrifa::raw::tables::glyf::Glyph;

    // not a repair: this asks of the outlines and supplies no value to what is drawn; a program
    // with no readable `glyf` and `loca` holds no composite to reach itself, and one that does
    // not open at all was refused, and logged, where it was loaded (`font/program-unreadable`).
    let font = skrifa::FontRef::new(data).ok()?;
    let glyf = font.glyf().ok()?;
    let loca = font.loca(None).ok()?;
    let components = |of: u16| -> Vec<u16> {
        match loca.get_glyf(skrifa::GlyphId::from(of), &glyf) {
            Ok(Some(Glyph::Composite(composite))) => composite
                .components()
                .map(|component| component.glyph.to_u16())
                .collect(),
            _ => Vec::new(),
        }
    };
    // `on_path` is the chain from `glyph` to the glyph being expanded, and `state` says of every
    // glyph index whether it is on that chain or finished — every one of its components walked —
    // so that none is walked twice and the question "is it on the path" is one lookup. Scanning
    // the path instead is quadratic in its depth, which the file chooses: two billion comparisons
    // for one code over a chain of 65 535 composites (`doc/todo/10`).
    let mut state = vec![Walk::Unseen; usize::from(u16::MAX) + 1];
    let mark = |state: &mut [Walk], glyph: u16, to: Walk| {
        if let Some(slot) = state.get_mut(usize::from(glyph)) {
            *slot = to;
        }
    };
    mark(&mut state, glyph, Walk::OnPath);
    let mut on_path: Vec<(u16, Vec<u16>)> = vec![(glyph, components(glyph))];
    while let Some((_, pending)) = on_path.last_mut() {
        let Some(next) = pending.pop() else {
            if let Some((done, _)) = on_path.pop() {
                mark(&mut state, done, Walk::Finished);
            }
            continue;
        };
        match state.get(usize::from(next)) {
            Some(Walk::OnPath) => return Some(next),
            Some(Walk::Finished) => {}
            _ => {
                mark(&mut state, next, Walk::OnPath);
                on_path.push((next, components(next)));
            }
        }
    }
    None
}

/// Where [`composite_cycle`]'s walk stands with one glyph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Walk {
    /// Not reached yet.
    Unseen,
    /// On the chain from the glyph asked about to the one being expanded.
    OnPath,
    /// Every component chain from it ends, and it has been left.
    Finished,
}

/// How many bytes an `sfnt`'s own table directory says the program has, when that is more than
/// it has.
///
/// `None` for a program that is whole, which is the ordinary case.
///
/// # Why this is worth a check of its own
///
/// A truncated program does not fail in a way that names itself. `skrifa` reads the directory,
/// finds a record pointing past the end, and reports the *table* as missing — so two corpus
/// documents would be refused with "units per em is zero", which is what `metrics()` answers
/// when it cannot find `head`. Both are simply short:
/// `bug1050040.pdf` holds 45 240 bytes of a program whose directory describes 59 210, and
/// `issue11651.pdf` holds 512 bytes of a ten-table font. §9.9 Table 124 requires the program to
/// "include these tables: \"glyf\", \"head\", \"hhea\", \"hmtx\", \"loca\", and \"maxp\"", and every
/// one of them is *named* in these directories — what is absent is the bytes.
///
/// **A report is only as good as the condition it fires on** (trap 11), and this is the same
/// rule about a report's *wording*: a diagnosis nobody can act on is a silence with a sentence
/// in front of it.
pub(crate) fn truncation(data: &[u8]) -> Option<(String, u64)> {
    /// Offset of the first table record, after the twelve-byte directory header.
    const RECORDS: usize = 12;
    /// Bytes per table record: tag, checksum, offset, length.
    const RECORD: usize = 16;
    /// The one table of §9.9 Table 124's six whose absence stops the program drawing at all.
    ///
    /// **The condition was narrowed four times and each time by a document**, which is trap 11
    /// on a report's condition rather than on its wording. Counting every record refused two
    /// pages that draw: `issue3405r.pdf` carries a junk record for a table nobody reads,
    /// putting the program's end at 3.3 GB. Counting `glyf`, then `loca` and `hmtx`, then
    /// `maxp` refused a third, `issue13316_reduced.pdf`, which was reduced by cutting its font
    /// short — all four are read *per glyph* or not at all, so a cut costs the glyphs beyond
    /// it and no more, the same graceful loss §9.7.6.3 describes for an undefined character.
    ///
    /// `head` is different in kind: it carries the units per em and `indexToLocFormat`, so
    /// without it there is no scale to place a glyph at and no way to read `loca`. That is
    /// what this tree was already refusing — as "units per em is zero", which is what
    /// `metrics()` answers when it cannot find the table. The refusal is unchanged; what is
    /// new is that it says why.
    const REQUIRED: [&[u8; 4]; 1] = [b"head"];

    let count = usize::from(u16::from_be_bytes([*data.get(4)?, *data.get(5)?]));
    for index in 0..count {
        let at = RECORDS.checked_add(index.checked_mul(RECORD)?)?;
        let field = |offset: usize| -> Option<u32> {
            let bytes =
                data.get(at.checked_add(offset)?..at.checked_add(offset)?.checked_add(4)?)?;
            Some(u32::from_be_bytes([
                *bytes.first()?,
                *bytes.get(1)?,
                *bytes.get(2)?,
                *bytes.get(3)?,
            ]))
        };
        let tag = data.get(at..at.checked_add(4)?)?;
        if !REQUIRED.iter().any(|required| *required == tag) {
            continue;
        }
        let end = u64::from(field(8)?).checked_add(u64::from(field(12)?))?;
        if end > data.len() as u64 {
            return Some((String::from_utf8_lossy(tag).into_owned(), end));
        }
    }
    None
}

/// Repairs a byte-swapped `indexToLocFormat`, returning the corrected bytes.
///
/// # Why this is a derivation and not a heuristic
///
/// `issue2537r.pdf` embeds a 60-glyph Helvetica-Bold subset whose `head` table states
/// `indexToLocFormat` as **0x0100**. The field is defined by ISO/IEC 14496-22 to be 0 (short
/// offsets) or 1 (long); 0x0100 is 1 written in the wrong byte order and is neither. `skrifa`
/// reads it strictly and reaches the wrong offsets, so the page drew `.notdef` boxes where
/// three references draw `LINE UP` — and reported nothing, because the font loaded and
/// produced *some* glyphs.
///
/// The file says which format it is, twice, in its own table directory, and that is what this
/// function reads rather than guessing:
///
/// - the last `loca` entry is the length of `glyf` — 2056 here under the long reading and 0
///   under the short one, against a `glyf` table of 2056 bytes;
/// - `loca` holds `numGlyphs + 1` entries, so its length is `2 × (n + 1)` or `4 × (n + 1)` —
///   244 here, which is the long form for 60 glyphs and twice the short form's 122.
///
/// Both agree, and only one format satisfies either. So this is the same shape as the LZW
/// finding of ADR 0036: **a file that states one fact twice can check
/// itself**, and no other implementation's behaviour is involved.
///
/// **A stated 0 or 1 is read the same way.** The two tests decide the format whatever the field
/// says, so a `head` stating the width that neither test supports while the other width satisfies
/// both is corrected to it: `issue2537r.pdf`'s wrong byte order and a field naming the wrong one
/// of the two are one departure.
///
/// Returns `None` when the field already states the format both tests agree on, when the
/// tables it needs are absent or short, or when *neither* reading satisfies both tests — in
/// which case the font is broken in a way this cannot name, and `skrifa`'s own answer stands.
pub(crate) fn repaired_loca_format(data: &[u8], tables: &Directory) -> Option<Vec<u8>> {
    /// Offset of `indexToLocFormat` within the `head` table.
    const INDEX_TO_LOC: usize = 50;

    let be16 = |at: usize| be16(data, at);
    let be32 = |at: usize| be32(data, at);

    let (head, head_length) = *tables.get(b"head".as_slice())?;
    // **The field must lie inside the table that owns it.** A directory is bytes a document
    // supplied, so nothing stops one naming a `head` that overlaps the directory itself — and
    // the patch below writes two bytes at a computed offset. `fuzz/fuzz_targets/sfnt.rs` found
    // exactly that: a `head` pointing into the table directory, where correcting
    // `indexToLocFormat` scribbled over a table's *tag* and handed the caller a font whose
    // directory this repair had damaged. Confining the write to `head`'s own stated extent is
    // the condition that makes "this rewrites two tables" true rather than intended.
    if head_length < INDEX_TO_LOC.checked_add(2)? {
        return None;
    }
    let stated = be16(head.checked_add(INDEX_TO_LOC)?)?;

    let (loca, loca_length) = *tables.get(b"loca".as_slice())?;
    let (_, glyf_length) = *tables.get(b"glyf".as_slice())?;
    let (maxp, _) = *tables.get(b"maxp".as_slice())?;
    let glyphs = usize::from(be16(maxp.checked_add(4)?)?);
    let entries = glyphs.checked_add(1)?;

    // Short offsets are stored halved, which is why the last one is doubled to compare.
    let short = be16(loca.checked_add(entries.checked_sub(1)?.checked_mul(2)?)?)
        .map(|value| usize::from(value).checked_mul(2));
    // not a repair: a width conversion that declines where the value does not fit; nothing is
    // substituted.
    let long = be32(loca.checked_add(entries.checked_sub(1)?.checked_mul(4)?)?)
        .and_then(|value| usize::try_from(value).ok());
    let fits = |width: usize, last: Option<usize>| {
        last == Some(glyf_length) && entries.checked_mul(width) == Some(loca_length)
    };

    let corrected: u16 = if fits(2, short.flatten()) {
        0
    } else if fits(4, long) {
        1
    } else {
        return None;
    };
    // A stated 0 or 1 that the two tests agree on stands, which is every well-formed font. One
    // they contradict — `loca` four bytes an entry and its last long entry `glyf`'s length,
    // under a `head` that says two — is the same fact stated twice against a third statement,
    // and the two that agree are read: ISO/IEC 14496-22 makes `loca` exactly `numGlyphs + 1`
    // entries of the stated width, so a table that only the other width fills is the other.
    if corrected == stated {
        return None;
    }

    let mut repaired = data.to_vec();
    let slot = repaired.get_mut(
        head.checked_add(INDEX_TO_LOC)?..head.checked_add(INDEX_TO_LOC)?.checked_add(2)?,
    )?;
    slot.copy_from_slice(&corrected.to_be_bytes());
    Some(repaired)
}

/// A big-endian `u16` at a byte offset, or `None` past the end.
pub(crate) fn be16(data: &[u8], at: usize) -> Option<u16> {
    let bytes = data.get(at..at.checked_add(2)?)?;
    Some(u16::from_be_bytes([*bytes.first()?, *bytes.get(1)?]))
}

/// A big-endian `u32` at a byte offset, or `None` past the end.
pub(crate) fn be32(data: &[u8], at: usize) -> Option<u32> {
    let bytes = data.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes([
        *bytes.first()?,
        *bytes.get(1)?,
        *bytes.get(2)?,
        *bytes.get(3)?,
    ]))
}

/// How many times over the tables of one program may hold its bytes, all of them together.
///
/// Each table of a font has bytes of its own, so a font's come to once; a directory whose lengths
/// are misstated may claim some of them again, and the repairs here read such fonts. Sixteen
/// bytes of a record can claim the whole program, though, and everything that lays a program out
/// or sums its checksums does so record by record, so past four times the directory is not taken
/// apart (ADR 9560).
const MOST_TIMES_OVER: usize = 4;

/// Adds up the bytes of a program its table records claim, each record's as far as the program's
/// end, up to [`MOST_TIMES_OVER`] of it.
struct Claimed {
    program: usize,
    left: usize,
}

impl Claimed {
    const fn of(data: &[u8]) -> Self {
        Self {
            program: data.len(),
            left: bytes_claimable(data),
        }
    }

    /// Whether the tables may claim `length` bytes from `offset` as well as those before.
    fn claims(&mut self, offset: usize, length: usize) -> bool {
        let held = length.min(self.program.saturating_sub(offset));
        let left = self.left.checked_sub(held);
        // not a repair: a claim refused leaves nothing for the next, and the caller declines.
        self.left = left.unwrap_or(0);
        left.is_some()
    }
}

/// Whether the tables `data`'s directory names claim no more than [`MOST_TIMES_OVER`] of the
/// program between them; `false` as well where the directory does not read.
pub(crate) fn tables_claimed_within_bound(data: &[u8]) -> bool {
    let mut claimed = Claimed::of(data);
    sfnt_records(data).is_some_and(|records| {
        records.iter().all(|&(_, offset, length)| {
            // not a repair: a record past `usize` starts past the program and claims none of it.
            let place = |value: u64| usize::try_from(value).unwrap_or(usize::MAX);
            claimed.claims(place(offset), place(length))
        })
    })
}

/// Whether `data`'s directory reads and claims the program's bytes past [`MOST_TIMES_OVER`]: the
/// bound of this reader's that [`sfnt_tables`] stops at, told from a directory at fault.
pub(crate) fn directory_past_bound(data: &[u8]) -> bool {
    sfnt_records(data).is_some() && !tables_claimed_within_bound(data)
}

/// The most bytes the table records of a program may claim between them.
pub(crate) const fn bytes_claimable(data: &[u8]) -> usize {
    data.len().saturating_mul(MOST_TIMES_OVER)
}

/// Ranges sorted by where they start, each with the furthest end any up to it reaches, so that
/// whether one of them covers a place is one search and not a look at each.
pub(crate) struct Coverage<T> {
    /// Each start, ascending, and the furthest end among the ranges starting no later.
    furthest: Vec<(T, T)>,
}

impl<T: Copy + Ord> Coverage<T> {
    /// The coverage of `ranges`, each a start and an end.
    pub(crate) fn of(ranges: impl Iterator<Item = (T, T)>) -> Self {
        let mut furthest: Vec<(T, T)> = ranges.collect();
        furthest.sort_unstable();
        let mut reached = None;
        for (_, end) in &mut furthest {
            let most = reached.map_or(*end, |before: T| before.max(*end));
            *end = most;
            reached = Some(most);
        }
        Self { furthest }
    }

    /// The furthest end among the ranges starting before `place`; `None` where none does.
    pub(crate) fn reached_from_before(&self, place: T) -> Option<T> {
        let before = self.furthest.partition_point(|(start, _)| {
            #[cfg(test)]
            crate::cost::add("sfnt records compared", 1);
            *start < place
        });
        before
            .checked_sub(1)
            .and_then(|last| self.furthest.get(last))
            .map(|(_, end)| *end)
    }
}

/// What an sfnt's table directory states: each tag's offset and length.
pub(crate) type Directory = BTreeMap<[u8; 4], (usize, usize)>;

/// An sfnt's table directory; `None` where it does not read, names a tag twice, starts a table
/// inside itself, or claims the program's bytes more than [`MOST_TIMES_OVER`].
pub(crate) fn sfnt_tables(data: &[u8]) -> Option<Directory> {
    let count = be16(data, 4)?;
    let directory = 12usize.checked_add(usize::from(count).checked_mul(16)?)?;
    let mut tables = BTreeMap::new();
    let mut claimed = Claimed::of(data);
    for index in 0..usize::from(count) {
        let entry = 12usize.checked_add(index.checked_mul(16)?)?;
        // An array rather than a vector, which would be an allocation for each table (ADR 9719).
        let tag = *data.get(entry..)?.first_chunk::<4>()?;
        // not a repair: a width conversion that declines where the value does not fit; nothing is
        // substituted.
        let offset = usize::try_from(be32(data, entry.checked_add(8)?)?).ok()?;
        let length = usize::try_from(be32(data, entry.checked_add(12)?)?).ok()?;
        // **No table begins inside the table directory.** The directory is bytes a document
        // supplied and the two repairs *write* at offsets computed from it, so a `head`
        // pointing at the directory turns "correct `indexToLocFormat`" into "scribble on a
        // table's tag" — which `fuzz/fuzz_targets/sfnt.rs` produced within a minute of being
        // seeded with real fonts. Refusing the whole directory rather than the one entry is
        // deliberate: a font that overlaps itself is not one this can reason about, and
        // `skrifa`'s own answer for it stands.
        if offset < directory || !claimed.claims(offset, length) {
            return None;
        }
        // **A tag names one table.** A directory that repeats one leaves this map holding the
        // *last* entry while [`rewritten_sfnt`] patches the *first*, so the repair would write
        // one entry and read another — and `repaired_font_program` would find work to do on
        // its own output, for ever. The fuzz target's idempotence assertion is what caught it;
        // refusing the font is the same answer as the overlap above, and for the same reason.
        if tables.insert(tag, (offset, length)).is_some() {
            return None;
        }
    }
    Some(tables)
}

/// A copy of an sfnt with some tables replaced, by **appending** the new data and repointing.
///
/// Appending rather than rebuilding the file keeps every other table where it was, which is what
/// lets a caller go on using offsets it read before the repair — `repaired_loca_order` patches
/// `head` afterwards for exactly that reason. The old bytes stay in the file unreferenced, which
/// costs the size of the table being replaced and nothing else; `checkSumAdjustment` is left
/// alone, as it is by every producer that edits a font in place.
fn rewritten_sfnt(data: &[u8], replacements: &[(&[u8; 4], Vec<u8>)]) -> Option<Vec<u8>> {
    let count = usize::from(be16(data, 4)?);
    let mut out = data.to_vec();
    for (tag, bytes) in replacements {
        // Which directory entry names this table, found by tag rather than by position: the
        // directory is sorted by tag and a caller has no business assuming where one sits.
        // not a repair: an index computation guarded against overflow, this reader's arithmetic.
        let entry = (0..count).find(|index| {
            12usize
                .checked_add(index.checked_mul(16).unwrap_or(usize::MAX))
                .and_then(|at| data.get(at..at.checked_add(4)?))
                .is_some_and(|found| found == tag.as_slice())
        })?;
        let at = 12usize.checked_add(entry.checked_mul(16)?)?;
        // not a repair: a count or offset this writer computes, narrowed to the field's width; it
        // declines on overflow.
        let offset = u32::try_from(out.len()).ok()?;
        let length = u32::try_from(bytes.len()).ok()?;
        out.extend_from_slice(bytes);
        // Every table in an sfnt begins on a four-byte boundary.
        while !out.len().is_multiple_of(4) {
            out.push(0);
        }
        out.get_mut(at.checked_add(8)?..at.checked_add(12)?)?
            .copy_from_slice(&offset.to_be_bytes());
        out.get_mut(at.checked_add(12)?..at.checked_add(16)?)?
            .copy_from_slice(&length.to_be_bytes());
    }
    Some(out)
}

/// Corrects a `loca` record whose stated length holds fewer than `numGlyphs + 1` offsets.
///
/// # What the file says twice
///
/// §9.9 Table 124 sends a `/FontFile2` to the TrueType Reference Manual and an OpenType
/// `/FontFile3` to ISO/IEC 14496-22,
/// and both define `loca` as holding one offset per glyph plus a terminator — so a font states
/// that table's extent twice over: once in its directory record's `length`, and once as
/// `numGlyphs + 1` in `maxp`. `3867363.pdf` embeds a 3254-glyph `CourierNew` subset whose
/// record says **6510** bytes where long offsets for 3255 entries need 13 020, and whose
/// `hmtx` record carries the length `loca` should have had. The bytes at `loca`'s offset are a
/// whole table: 3255 ascending long offsets ending exactly at `glyf`'s length, with `glyf`
/// beginning on the four-byte boundary after them. Nothing is missing but the number.
///
/// The record cannot be believed and the glyphs be drawn: `skrifa` reads `loca` for
/// `numGlyphs`, finds a table too short to hold them and produces **no outline for any glyph**
/// — a full-page statistics report drew as a blank sheet against three references that draw
/// it, which is where this was found (ADR 0468).
///
/// # Why it is a derivation and not a guess
///
/// The same shape as [`repaired_loca_format`] one field over: a `loca` is checkable against
/// `glyf` without believing either number. The extended read is accepted only when every one
/// of the `numGlyphs + 1` offsets it exposes ascends and the last is `glyf`'s length — which
/// is what a `loca` *is* — and only when those bytes lie inside the program. A run of
/// arbitrary bytes satisfying both by accident is not a thing this can produce.
///
/// Returns `None` for a record that already holds the entries the file says it has, which is
/// every well-formed font and costs one comparison.
pub(crate) fn repaired_loca_extent(data: &[u8], tables: &Directory) -> Option<Vec<u8>> {
    /// Offset of `indexToLocFormat` within the `head` table.
    const INDEX_TO_LOC: usize = 50;
    /// Offset of a table record's `length` field within the record.
    const LENGTH: usize = 12;

    let (head, head_length) = *tables.get(b"head".as_slice())?;
    let (maxp, _) = *tables.get(b"maxp".as_slice())?;
    let (loca_at, loca_length) = *tables.get(b"loca".as_slice())?;
    let (_, glyf_length) = *tables.get(b"glyf".as_slice())?;

    if head_length < INDEX_TO_LOC.checked_add(2)? {
        return None;
    }
    let width = match be16(data, head.checked_add(INDEX_TO_LOC)?)? {
        0 => 2usize,
        1 => 4,
        // Neither format, which is [`repaired_loca_format`]'s subject and not this one's.
        _ => return None,
    };
    let glyphs = usize::from(be16(data, maxp.checked_add(4)?)?);
    let entries = glyphs.checked_add(1)?;
    let needed = entries.checked_mul(width)?;
    if loca_length >= needed {
        return None;
    }

    // Short offsets are stored halved; the entries are compared in `glyf`'s own units either
    // way, which is what lets one test serve both formats.
    // not a repair: a width conversion that declines where the value does not fit; nothing is
    // substituted.
    let offset = |index: usize| -> Option<usize> {
        let at = loca_at.checked_add(index.checked_mul(width)?)?;
        if width == 4 {
            usize::try_from(be32(data, at)?).ok()
        } else {
            Some(usize::from(be16(data, at)?).checked_mul(2)?)
        }
    };
    let mut previous = 0usize;
    for index in 0..entries {
        let at = offset(index)?;
        if at < previous {
            return None;
        }
        previous = at;
    }
    if previous != glyf_length {
        return None;
    }

    let count = usize::from(be16(data, 4)?);
    // not a repair: an index computation guarded against overflow, this reader's arithmetic.
    let entry = (0..count).find(|index| {
        12usize
            .checked_add(index.checked_mul(16).unwrap_or(usize::MAX))
            .and_then(|at| data.get(at..at.checked_add(4)?))
            .is_some_and(|found| found == b"loca")
    })?;
    let at = 12usize
        .checked_add(entry.checked_mul(16)?)?
        .checked_add(LENGTH)?;
    let mut repaired = data.to_vec();
    let slot = repaired.get_mut(at..at.checked_add(4)?)?;
    // not a repair: a count or offset this writer computes, narrowed to the field's width; it
    // declines on overflow.
    slot.copy_from_slice(&u32::try_from(needed).ok()?.to_be_bytes());
    Some(repaired)
}

/// Applies the sfnt repairs to a font program, returning the bytes to load.
///
/// They are `repaired_loca_extent` — a `loca` record shorter than the table it names —
/// `repaired_loca_format` — a byte-swapped `indexToLocFormat` — `repaired_loca_past_glyf` — a
/// last `loca` entry reaching into `glyf`'s padding — `repaired_loca_floor` — halved odd glyph
/// starts — `repaired_loca_order` — a `loca` whose offsets do not ascend — `repaired_cmap_order`
/// — a format 4 `cmap` subtable whose segments are out of order — and `repaired_cmap_searched` —
/// a format 4 `cmap` subtable whose segments overlap. The `loca` repairs compose in that order
/// because each reads what the one before it corrects: the format repair measures the record's
/// length, the last entry is read in the format corrected, and the floor and order repairs read
/// every glyph's range inside `glyf`. The format is asked once before
/// the extent as well, because the extent repair reads the stated width: a `head` naming the
/// wrong one of 0 and 1 over a whole `loca` is a format to correct, not a record to lengthen.
/// The two `cmap` repairs read no table the others write, and the search runs after the order
/// repair, whose segments it then finds in order; both are charged to one bound on the steps a
/// program's `cmap` is given, past which the repair that met it is not made (ADR 9559). Returns
/// the input unchanged where none applies, which is every well-formed font.
///
/// # Why this is public when `LoadedFont::load` is the only caller in the tree
///
/// **A font program is untrusted input and this is a parser over it**, which `CLAUDE.md`
/// principle 3 says gets fuzzed from its first commit. Every repair walks a table
/// directory and a table taken from bytes a document supplied, and every one
/// *rewrites* an sfnt — so the door they need is one a fuzz target can knock on, and
/// `fuzz/fuzz_targets/sfnt.rs` is what knocks. The alternative, fuzzing through
/// `LoadedFont::load`, would need a whole `Document` around every input and would spend nearly
/// all its budget in the parser it already has a target for.
#[must_use]
pub fn repaired_font_program(data: &[u8]) -> Cow<'_, [u8]> {
    repaired_font_program_noting(data).data
}

/// A program as [`repaired_font_program`] reads it, and what was done to read it so.
///
/// The classes and the bound are returned rather than recorded because the reading is a function
/// of the program's bytes alone; the loader that knows which stream they came from records them.
#[derive(Debug)]
pub(crate) struct RepairedProgram<'d> {
    /// The program, borrowed where no repair applied.
    pub(crate) data: Cow<'d, [u8]>,
    /// The class of each repair made, in the order made (ADR 3565).
    pub(crate) made: Vec<&'static RepairClass>,
    /// Whether the `cmap` repairs met their bound, so that the `cmap` is read as the repairs
    /// before the one that met it left it (ADR 9559).
    pub(crate) cmap_past_bound: bool,
    /// Whether the directory claims the program's bytes past [`MOST_TIMES_OVER`], so that no
    /// repair was looked for (ADR 9718).
    pub(crate) directory_past_bound: bool,
}

/// [`repaired_font_program`], with what it repaired and whether it stopped short.
pub(crate) fn repaired_font_program_noting(data: &[u8]) -> RepairedProgram<'_> {
    let Some(tables) = sfnt_tables(data) else {
        return RepairedProgram {
            data: Cow::Borrowed(data),
            made: Vec::new(),
            cmap_past_bound: false,
            directory_past_bound: directory_past_bound(data),
        };
    };
    let mut program = Repairing {
        data: Cow::Borrowed(data),
        tables,
        made: Vec::new(),
    };
    // A format the two tests contradict is corrected before the extent is measured, because the
    // extent repair reads the stated format: a short `loca` under a `head` that says long looks
    // like a record half its length, and raising it would hand the glyph reader the next table.
    if !program.make(&repair::SFNT_LOCA_FORMAT, repaired_loca_format)
        && program.make(&repair::SFNT_LOCA_EXTENT, repaired_loca_extent)
    {
        program.make(&repair::SFNT_LOCA_FORMAT, repaired_loca_format);
    }
    // Before the floor and the order repairs, which read every glyph's range inside `glyf`.
    program.make(&repair::SFNT_LOCA_PAST_GLYF, repaired_loca_past_glyf);
    program.make(&repair::SFNT_LOCA_FLOOR, repaired_loca_floor);
    program.make(&repair::SFNT_LOCA_ORDER, repaired_loca_order);
    let mut work = Work::new();
    let mut cmap_past_bound = false;
    let mut within = |repair: Result<Option<Vec<u8>>, WorkSpent>| {
        // not a repair: the font's own table stands past the bound, which the caller records.
        repair.unwrap_or_else(|WorkSpent| {
            cmap_past_bound = true;
            None
        })
    };
    program.make(&repair::SFNT_CMAP_ORDER, |data, tables| {
        within(repaired_cmap_order(data, tables, &mut work))
    });
    program.make(&repair::SFNT_CMAP_SEARCH, |data, tables| {
        within(repaired_cmap_searched(data, tables, &mut work))
    });
    RepairedProgram {
        data: program.data,
        made: program.made,
        cmap_past_bound,
        directory_past_bound: false,
    }
}

/// A program part way through [`repaired_font_program_noting`]'s repairs.
///
/// The directory is read once and again only where a repair wrote a new program: every repair asks
/// it and nearly every program needs none of them. Read by each, the directories of ISO 32000-2's
/// first page were 176 thousand instructions, and are 23 thousand (ADR 9719).
struct Repairing<'d> {
    data: Cow<'d, [u8]>,
    /// The directory of `data` as it stands.
    tables: Directory,
    made: Vec<&'static RepairClass>,
}

impl Repairing<'_> {
    /// Makes `repair` where it applies, noting it as `class`; whether it did.
    fn make(
        &mut self,
        class: &'static RepairClass,
        repair: impl FnOnce(&[u8], &Directory) -> Option<Vec<u8>>,
    ) -> bool {
        let Some(repaired) = repair(&self.data, &self.tables) else {
            return false;
        };
        self.made.push(class);
        // not a repair: a program this module wrote whose directory does not read has no table for
        // a later repair to find, as an empty one has none.
        self.tables = sfnt_tables(&repaired).unwrap_or_default();
        self.data = Cow::Owned(repaired);
        true
    }
}

/// Writes `loca`'s last entry as `glyf`'s length where it reaches past that length only into the
/// zeros padding the table, returning the corrected bytes (ADR 8109).
///
/// # What the program states twice
///
/// ISO 32000-2 §9.9 Table 124 sends a `/FontFile2` to the TrueType Reference Manual and an
/// OpenType program to ISO/IEC 14496-22, and the OpenType `loca` page gives "the length of each
/// glyph description" as "the difference between two consecutive entries: loca\[n+1] - loca\[n]",
/// with "an extra entry in the offsets array after the entry for the last valid glyph ID" to
/// end the last one. Its font file chapter has every table begin on a four-byte boundary with
/// "any remaining space between tables" "padded with zeros", and "\[t]he length of each table
/// should be recorded in the table record with the actual length of data, not the padded
/// length". So the extra entry and `glyf`'s record both state where the glyph data ends. In
/// `issue4398.pdf` and `issue1249.pdf` they disagree by two: the entry reaches two bytes past
/// the record into the two zero bytes that pad `glyf` to its boundary, the program's last.
///
/// `skrifa` reads no glyph whose range runs past its table, so the last glyph drew nothing —
/// the digit 8 of `issue4398.pdf`'s page number — and nothing was reported.
///
/// # Why the record is the one believed
///
/// **A glyph description is self-describing** ([`glyph_length`]): the last glyph's own fields
/// say where its data ends, and the entry is corrected only where they end inside `glyf`'s
/// stated length, so the record is the reading the glyph confirms and the entry the one it
/// contradicts. The bytes the entry reached for are zero, no other table's, inside the program
/// and no further than the four-byte boundary after `glyf` — the padding the font file chapter
/// lays there, which the record says is not the table's. Every other entry must ascend and lie
/// inside `glyf`; a short `loca` is written only where it can state the length. Anything else
/// is left as it is, and `skrifa`'s answer stands.
///
/// Returns `None` for a `loca` whose last entry is `glyf`'s length, which is every well-formed
/// font and costs one comparison past the directory read.
pub(crate) fn repaired_loca_past_glyf(data: &[u8], tables: &Directory) -> Option<Vec<u8>> {
    /// Offset of `numGlyphs` within `maxp`.
    const MAXP_GLYPHS: usize = 4;

    let (head, head_length) = *tables.get(b"head".as_slice())?;
    let (maxp, _) = *tables.get(b"maxp".as_slice())?;
    let (loca_at, loca_length) = *tables.get(b"loca".as_slice())?;
    let (glyf_at, glyf_length) = *tables.get(b"glyf".as_slice())?;
    if head_length < INDEX_TO_LOC_IN_HEAD.checked_add(2)? {
        return None;
    }
    let long = match be16(data, head.checked_add(INDEX_TO_LOC_IN_HEAD)?)? {
        0 => false,
        1 => true,
        _ => return None,
    };
    let glyphs = usize::from(be16(data, maxp.checked_add(MAXP_GLYPHS)?)?);
    let last = glyphs.checked_sub(1)?;
    let width = if long { 4 } else { 2 };
    let loca = data.get(loca_at..loca_at.checked_add(loca_length)?)?;
    let (start, stated) = located(loca, long, last)?;
    if stated <= glyf_length {
        return None;
    }
    // Every other entry ascends inside `glyf`: the last glyph's start is the greatest of them.
    let mut previous = 0usize;
    for index in 0..glyphs {
        let (at, _) = located(loca, long, index)?;
        if at < previous || at > glyf_length {
            return None;
        }
        previous = at;
    }
    let padding_at = glyf_at.checked_add(glyf_length)?;
    let reached = glyf_at.checked_add(stated)?;
    if stated > glyf_length.checked_next_multiple_of(4)?
        || !data.get(padding_at..reached)?.iter().all(|&byte| byte == 0)
        || (!long && glyf_length % 2 != 0)
    {
        return None;
    }
    let others_clear = tables.iter().all(|(tag, &(offset, length))| {
        tag.as_slice() == b"glyf"
            || offset >= reached
            || offset
                .checked_add(length)
                .is_some_and(|end| end <= padding_at)
    });
    // The last glyph's own fields end inside the table's stated length, or it has none.
    let glyf = data.get(glyf_at..padding_at)?;
    let whole = start == glyf_length
        || glyph_length(glyf, start)
            .and_then(|length| start.checked_add(length))
            .is_some_and(|end| end <= glyf_length);
    if !others_clear || !whole {
        return None;
    }
    let value = if long {
        u32::try_from(glyf_length)
            // not a repair: a length past the entry's width is not written, and the entry stands.
            .ok()?
            .to_be_bytes()
            .to_vec()
    } else {
        u16::try_from(glyf_length / 2)
            // not a repair: as above, for the short format's halved length.
            .ok()?
            .to_be_bytes()
            .to_vec()
    };
    let entry = loca_at.checked_add(glyphs.checked_mul(width)?)?;
    let mut repaired = data.to_vec();
    repaired
        .get_mut(entry..entry.checked_add(width)?)?
        .copy_from_slice(&value);
    Some(repaired)
}

/// Whether the table directory of `data` names a table that runs past the program's last byte.
///
/// [`truncation`] refuses the one table without which nothing draws; any other one cut short is
/// read as far as its bytes go, which is a repair of a program §9.9 requires to be whole.
pub(crate) fn table_past_the_end(data: &[u8]) -> bool {
    sfnt_records(data).is_some_and(|records| {
        records
            .iter()
            .any(|&(_, offset, length)| offset.saturating_add(length) > data.len() as u64)
    })
}

/// Every record of an `sfnt`'s table directory: its tag, offset and length.
pub(crate) fn sfnt_records(data: &[u8]) -> Option<Vec<([u8; 4], u64, u64)>> {
    let count = usize::from(be16(data, 4)?);
    (0..count)
        .map(|index| {
            let at = 12usize.checked_add(index.checked_mul(16)?)?;
            let tag = data.get(at..at.checked_add(4)?)?;
            Some((
                [*tag.first()?, *tag.get(1)?, *tag.get(2)?, *tag.get(3)?],
                u64::from(be32(data, at.checked_add(8)?)?),
                u64::from(be32(data, at.checked_add(12)?)?),
            ))
        })
        .collect()
}

/// Rebuilds a `glyf` and `loca` pair whose offsets do not ascend, returning the corrected bytes.
///
/// # Why a rebuild rather than [`repaired_loca_format`]'s two bytes
///
/// The glyph table's own standard defines a glyph's data as running from `loca[i]` to
/// `loca[i + 1]`, which
/// makes the offsets ascending by construction. `issue11131_reduced.pdf` embeds a 71-glyph
/// `CIDFontType2` subset whose table is the right *shape* — 72 long entries, and the last of them
/// is `glyf`'s length — and whose contents begin
///
/// ```text
/// 16776  16776  16776  16776  10674  2188  2590  1886
/// ```
///
/// **36 of the 71 glyphs therefore state a negative length**, `read-fonts` refuses each of them,
/// and the page drew half its sentence with nothing reported: a font that produces *some* glyphs
/// is a font that loaded. The three reference renderers built on `FreeType` draw the whole
/// sentence, because it takes the entry's extent from the entry rather than from the pair.
///
/// Nothing here is recoverable by changing one number: `loca[i + 1]` is also glyph `i + 1`'s
/// start and is right as such. The glyphs sit in `glyf` in an order the offsets do not follow, so
/// the repair is to put them in one.
///
/// # Why it is a derivation and not a guess
///
/// **A `glyf` entry is self-describing**, which is what makes each glyph's true length readable
/// from its own bytes: `numberOfContours` decides simple or composite, a simple glyph's extent
/// follows from its contour count, instruction length and flag stream, and a composite's from its
/// component loop. So the file states each glyph's extent twice — once in `loca`, once in the
/// entry — and only one of the two readings is self-consistent. The same shape as
/// [`repaired_loca_format`] and as ADR 0036's LZW finding, one table over.
///
/// Glyph ids do not move, so a composite's references to other glyphs stay valid, and every other
/// table is copied through unchanged.
///
/// Returns `None` when the offsets already ascend — which is every well-formed font, so this
/// costs one pass over `loca` and nothing else on the common path — and when any glyph's own
/// bytes cannot be read, in which case the font is damaged in a way this cannot name and
/// `skrifa`'s own answer stands; and when the rebuilt `glyf` would be longer than the whole
/// program, which repeats one entry past anything a font is written with (ADR 8744).
pub(crate) fn repaired_loca_order(data: &[u8], tables: &Directory) -> Option<Vec<u8>> {
    let (head, head_length) = *tables.get(b"head".as_slice())?;
    let (maxp, _) = *tables.get(b"maxp".as_slice())?;
    let (loca_at, loca_length) = *tables.get(b"loca".as_slice())?;
    let (glyf_at, glyf_length) = *tables.get(b"glyf".as_slice())?;

    let long = be16(data, head.checked_add(50)?)? == 1;
    let glyphs = usize::from(be16(data, maxp.checked_add(4)?)?);
    let entries = glyphs.checked_add(1)?;
    let width = if long { 4 } else { 2 };
    if entries.checked_mul(width)? > loca_length {
        return None;
    }

    // not a repair: a width conversion that declines where the value does not fit; nothing is
    // substituted.
    let offset = |index: usize| -> Option<usize> {
        let at = loca_at.checked_add(index.checked_mul(width)?)?;
        if long {
            usize::try_from(be32(data, at)?).ok()
        } else {
            Some(usize::from(be16(data, at)?).checked_mul(2)?)
        }
    };

    // The common path: one pass, no allocation, and every well-formed font leaves here.
    let starts: Vec<usize> = (0..entries).map(offset).collect::<Option<_>>()?;
    if starts.windows(2).all(|pair| pair[0] <= pair[1]) {
        return None;
    }

    let glyf = data.get(glyf_at..glyf_at.checked_add(glyf_length)?)?;
    let mut rebuilt: Vec<u8> = Vec::with_capacity(glyf_length);
    let mut offsets: Vec<u32> = Vec::with_capacity(entries);
    // **Each start is measured once and the rebuild is bounded by the program it rebuilds**
    // (ADR 8744). Glyphs that repeat a start are each given a copy of its entry, because an
    // ascending `loca` can give two glyphs no shared bytes, and `issue7074_reduced.pdf`'s font
    // repeats them: its rebuilt `glyf` is 25 300 bytes from a table of 22 676, in a program of
    // 47 208. A `loca` alternating between one large entry and the table's end repeats it once per
    // glyph, which without the bound copied a 64 KiB entry 32 767 times (review 2492's U11). A
    // rebuild that would outgrow the whole program declines, and the reader's own answer for each
    // range stands.
    let mut lengths: BTreeMap<usize, Option<usize>> = BTreeMap::new();
    for (index, start) in starts.get(..glyphs)?.iter().enumerate() {
        // not a repair: a count or offset this writer computes, narrowed to the field's width; it
        // declines on overflow.
        offsets.push(u32::try_from(rebuilt.len()).ok()?);
        // **An empty glyph stays empty.** The glyph table's own standard says a glyph with no
        // outline is written by giving it and its successor the same offset, and that statement
        // is self-consistent whatever the rest of the table does — unlike a *descending* pair,
        // which is what this repair exists to overrule. Reading such a glyph's length from its
        // own bytes hands it whichever entry happens to begin there, which is a real glyph.
        //
        // `issue7074_reduced.pdf` is the witness and it is `issue11131_reduced.pdf`'s font one
        // defect over: `loca` runs 0, 108, 0, 108, 108, 282, … so glyph 3 — the space, under
        // `Identity-H` — has start 108 and successor 108, and the entry at 108 is glyph 4. The
        // page drew `Our|2015|Graduates`, a narrow mark where each space belongs, while three
        // references drew the spaces.
        if starts.get(index.checked_add(1)?) == Some(start) {
            continue;
        }
        // An offset past the table is what a well-formed file uses for an empty glyph, and so is
        // a length of zero; both arrive here as nothing appended.
        let measured = *lengths
            .entry(*start)
            .or_insert_with(|| glyph_length(glyf, *start));
        let Some(length) = measured else {
            continue;
        };
        if rebuilt.len().checked_add(length)? > data.len() {
            return None;
        }
        #[cfg(test)]
        LOCA_ORDER_COPIED.with(|copied| copied.set(copied.get().saturating_add(length)));
        rebuilt.extend_from_slice(glyf.get(*start..start.checked_add(length)?)?);
        // A long `loca` needs no alignment, but padding each entry to a two-byte boundary keeps
        // the table readable under either format and costs at most one byte a glyph.
        if !rebuilt.len().is_multiple_of(2) {
            rebuilt.push(0);
        }
    }
    // not a repair: a count or offset this writer computes, narrowed to the field's width; it
    // declines on overflow.
    offsets.push(u32::try_from(rebuilt.len()).ok()?);

    let mut loca = Vec::with_capacity(offsets.len().checked_mul(4)?);
    for value in &offsets {
        loca.extend_from_slice(&value.to_be_bytes());
    }
    let mut repaired = rewritten_sfnt(data, &[(b"glyf", rebuilt), (b"loca", loca)])?;
    // `indexToLocFormat` must lie inside `head`, for `repaired_loca_format`'s reason: the
    // directory is untrusted and this writes at a computed offset.
    if head_length < 52 {
        return None;
    }
    // The rebuilt `loca` is long whatever the original was, and `head` has to say so.
    let slot = repaired.get_mut(head.checked_add(50)?..head.checked_add(52)?)?;
    slot.copy_from_slice(&1u16.to_be_bytes());
    Some(repaired)
}

/// Restores the odd glyph offsets a short `loca` stored halved and rounded down, returning the
/// program with a long `loca` that states them.
///
/// # What the file states, and what was lost
///
/// §9.9 Table 124 sends a `/FontFile2` to the TrueType Reference Manual, whose short `loca` stores
/// each offset divided by two — so it can state only even offsets, and a glyph must begin on one.
/// `pdfkit-814-0.pdf` and `prawn-972-1.pdf` embed subsets whose producer packed the glyphs end to
/// end with no padding, so some begin at odd offsets, and wrote each offset halved anyway: glyph 5
/// of the `pdfkit` subset begins at byte 1645 and `loca` says 822, which reads back as 1644. Read
/// from 1644, the glyph's `numberOfContours` is the previous glyph's last byte and this one's
/// first, and the page drew nothing for every glyph so displaced.
///
/// # Why it is a derivation and not a guess
///
/// A halved offset loses one bit: glyph `i` begins at `2 × loca[i]` or one byte after. **A `glyf`
/// entry is self-describing** (see [`repaired_loca_order`]), so the bit is recoverable where the
/// glyphs are packed: the first begins at `2 × loca[0]`, and each next one where the previous one's
/// own bytes end. That walk is accepted only when every start it reaches is `2 × loca[i]` or one
/// past it — every one of the `numGlyphs + 1` entries, the terminator included, a check against
/// the stated table at every glyph — every glyph on the way reads, and the end lies inside `glyf`.
/// A table padded to even starts, which is every well-formed font, leaves the walk at its first
/// pad byte; a walk that meets every entry without an odd start finds the offsets already right.
/// Both answer `None`, and `skrifa`'s reading stands (ADR 5134).
///
/// An empty glyph — an entry equal to its successor — adds nothing to the walk, as the glyph
/// table's own standard writes one.
pub(crate) fn repaired_loca_floor(data: &[u8], tables: &Directory) -> Option<Vec<u8>> {
    let (head, head_length) = *tables.get(b"head".as_slice())?;
    let (maxp, _) = *tables.get(b"maxp".as_slice())?;
    let (loca_at, loca_length) = *tables.get(b"loca".as_slice())?;
    let (glyf_at, glyf_length) = *tables.get(b"glyf".as_slice())?;
    // Only a short `loca` can have lost the bit.
    if head_length < 52 || be16(data, head.checked_add(50)?)? != 0 {
        return None;
    }
    let glyphs = usize::from(be16(data, maxp.checked_add(4)?)?);
    let entries = glyphs.checked_add(1)?;
    if entries.checked_mul(2)? > loca_length {
        return None;
    }
    let stated = |index: usize| -> Option<usize> {
        usize::from(be16(data, loca_at.checked_add(index.checked_mul(2)?)?)?).checked_mul(2)
    };
    let glyf = data.get(glyf_at..glyf_at.checked_add(glyf_length)?)?;

    let mut derived = Vec::with_capacity(entries);
    let mut at = stated(0)?;
    let mut odd = false;
    for index in 0..glyphs {
        let start = stated(index)?;
        // The walk's start must be the stated one or one past it, or the table is not halved
        // packed offsets and this has nothing to say.
        if at & !1 != start {
            return None;
        }
        odd |= at % 2 == 1;
        derived.push(at);
        if stated(index.checked_add(1)?)? != start {
            at = at.checked_add(glyph_length(glyf, at)?)?;
        }
    }
    if at & !1 != stated(glyphs)? || at > glyf_length {
        return None;
    }
    derived.push(at);
    if !odd {
        return None;
    }

    let mut loca = Vec::with_capacity(entries.checked_mul(4)?);
    for offset in derived {
        // not a repair: a count or offset this writer computes, narrowed to the field's width; it
        // declines on overflow.
        loca.extend_from_slice(&u32::try_from(offset).ok()?.to_be_bytes());
    }
    let mut repaired = rewritten_sfnt(data, &[(b"loca", loca)])?;
    // The rewritten `loca` is long, and `head` has to say so; `head_length` was checked above.
    let slot = repaired.get_mut(head.checked_add(50)?..head.checked_add(52)?)?;
    slot.copy_from_slice(&1u16.to_be_bytes());
    Some(repaired)
}

/// Puts the segments of every format 4 `cmap` subtable whose segments are out of order into
/// order, returning the corrected bytes.
///
/// # Why a reader that searches finds nothing
///
/// ISO 32000-2 §9.9 Table 124 sends a `/FontFile2` to the TrueType Reference Manual, and that
/// manual's format 4 subtable lists its segments sorted by increasing `endCode`, so that a code
/// is found by searching them. `read-fonts` searches them. `androidpdfviewer-12-0.pdf` embeds
/// eleven `TrueType` subsets written by one producer, every format 4 subtable in them is out of
/// that order, and its `TrebuchetMS,BoldItalic` lists
///
/// ```text
/// 0001-0040  0041-0049  004A-0060  0061-0069  006A-00FF  0000-0000  FFFF-FFFF
/// ```
///
/// with the `0000` segment after the `00FF` one. A search for `l` (0x6C) steps past `0069`, lands
/// on `0000`, steps past it and ends at `FFFF`: every code from `j` up reaches **no glyph**, and
/// the page drew `How to Rea Make a Living` where the file says `Really`, with nothing reported —
/// a font that maps some codes is a font that loaded.
///
/// # Why it is a derivation and not a guess
///
/// **A segment is self-describing**: its `startCode`, `endCode`, `idDelta` and `idRangeOffset`
/// say which codes it covers and which glyph each reaches, whatever its place in the list — the
/// order is the search's, and it states no mapping. So where the segments do not overlap, every
/// code the subtable covers is covered by exactly one of them in any order, and putting them in
/// order changes no statement the font makes; the same shape as [`repaired_loca_order`], one
/// table over. Moving a segment moves the `idRangeOffset` word its offset is measured from, so a
/// segment that moves by `n` places has its non-zero offset changed by `2n` and reaches the same
/// `glyphIdArray` entry it reached before.
///
/// Returns `None` where every format 4 subtable is already in order — which is every well-formed
/// font, at one pass over each `endCode` array — and where a segment states a `startCode` above
/// its `endCode`, where two segments overlap, or where an array runs out of its subtable: there
/// the order *is* a choice between two statements, and `skrifa`'s own answer stands.
///
/// # Errors
///
/// [`WorkSpent`] where the subtables' segments are more than `work` has left.
pub(crate) fn repaired_cmap_order(
    data: &[u8],
    tables: &Directory,
    work: &mut Work,
) -> Result<Option<Vec<u8>>, WorkSpent> {
    let Some((mut cmap, subtables)) = cmap_and_its_subtables(data, tables) else {
        return Ok(None);
    };
    let mut changed = false;
    for at in subtables {
        if be16(&cmap, at) != Some(4) {
            continue;
        }
        work.spend(segments_stated(&cmap, at))?;
        let ordered = match ordered_segments(&cmap, at) {
            SegmentOrder::Stated => continue,
            SegmentOrder::Ambiguous => return Ok(None),
            SegmentOrder::Reordered(ordered) => ordered,
        };
        let Some(stated) = at
            .checked_add(ordered.len())
            .and_then(|end| cmap.get_mut(at..end))
        else {
            return Ok(None);
        };
        stated.copy_from_slice(&ordered);
        changed = true;
    }
    if !changed {
        return Ok(None);
    }
    Ok(rewritten_sfnt(data, &[(b"cmap", cmap)]))
}

/// A copy of the `cmap` table and each distinct place its encoding records name as a subtable, in
/// the order first named: two records may name one subtable, and it is ordered once.
fn cmap_and_its_subtables(data: &[u8], tables: &Directory) -> Option<(Vec<u8>, Vec<usize>)> {
    let (cmap_at, cmap_length) = *tables.get(b"cmap".as_slice())?;
    let cmap = data
        .get(cmap_at..cmap_at.checked_add(cmap_length)?)?
        .to_vec();
    let records = usize::from(be16(&cmap, 2)?);
    let mut subtables: Vec<Offset> = Vec::new();
    let mut named = BTreeSet::new();
    for index in 0..records {
        let record = 4usize.checked_add(index.checked_mul(8)?)?;
        // not a repair: a width conversion that declines where the value does not fit; nothing
        // is substituted.
        let at = Offset(usize::try_from(be32(&cmap, record.checked_add(4)?)?).ok()?);
        if named.insert(at) {
            subtables.push(at);
        }
    }
    Some((cmap, subtables.into_iter().map(|Offset(at)| at).collect()))
}

/// Where an encoding record says its subtable is, compared with another record's only through
/// [`Ord::cmp`], which a test counts: however the records are searched, the search's cost is seen
/// (ADR 9718).
#[derive(Debug, Clone, Copy)]
struct Offset(usize);

impl Ord for Offset {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        #[cfg(test)]
        crate::cost::add("cmap offsets compared", 1);
        self.0.cmp(&other.0)
    }
}

impl PartialOrd for Offset {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Offset {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Offset {}

/// Restates every format 4 `cmap` subtable whose segments overlap, or share an `endCode`, by the
/// search the OpenType `cmap` page states, returning the corrected bytes (ADR 8158).
///
/// The text's search gives each code the first segment whose `endCode` reaches it;
/// `read-fonts` binary-searches for a segment whose range holds the code, and where segments
/// overlap it may find a later one. `issue3025.pdf`'s `APS-C-DV-Priyanka-Bold` states 0x8F–0x90
/// and 0x90–0x90 after 0x8D–0x8F: the text maps 0x90 to glyph 110, as the program's own format 0
/// subtable does, and `read-fonts` to 225. Each segment is cut to the codes the search reaches it
/// for, every code proved alike (`crate::cmap_search`), so every reader of the program after this
/// reads the text's answer. Runs after [`repaired_cmap_order`], whose segments it then finds in
/// order; a subtable whose `endCode`s still decrease is not restated. Returns `None` where no
/// subtable is restated, which is every well-formed font.
///
/// # Errors
///
/// [`WorkSpent`] where the subtables ask for more than `work` has left.
pub(crate) fn repaired_cmap_searched(
    data: &[u8],
    tables: &Directory,
    work: &mut Work,
) -> Result<Option<Vec<u8>>, WorkSpent> {
    let Some(cmap) = tables
        .get(b"cmap".as_slice())
        .and_then(|&(at, length)| data.get(at..at.checked_add(length)?))
    else {
        return Ok(None);
    };
    let Some(searched) = crate::cmap_search::repaired_cmap_search(cmap, work)? else {
        return Ok(None);
    };
    Ok(rewritten_sfnt(data, &[(b"cmap", searched)]))
}

/// The arrays of the format 4 subtable at `at` in `cmap`, rewritten with its segments in order.
///
/// What [`ordered_segments`] found a format 4 subtable's segment order to be.
enum SegmentOrder {
    /// In order, or unreadable: the subtable is read as it stands.
    Stated,
    /// Out of order where putting it in order would choose between two statements (see
    /// [`repaired_cmap_order`]).
    Ambiguous,
    /// Out of order and put in order: the subtable from its first byte to the end of its
    /// `idRangeOffset` array, the same length as the bytes it replaces.
    Reordered(Vec<u8>),
}

/// The arrays of the format 4 subtable at `at` in `cmap`, with its segments in order where they
/// were not.
fn ordered_segments(cmap: &[u8], at: usize) -> SegmentOrder {
    // not a repair: a subtable whose arrays cannot be read is left as the font states it, and
    // `skrifa`'s own reading of it stands; nothing is substituted.
    ordered_segments_read(cmap, at).unwrap_or(SegmentOrder::Stated)
}

/// [`ordered_segments`], `None` where the subtable's bytes cannot be read.
fn ordered_segments_read(cmap: &[u8], at: usize) -> Option<SegmentOrder> {
    /// One segment of a format 4 subtable, as its four arrays state it.
    struct Segment {
        end: u16,
        start: u16,
        delta: u16,
        range_offset: u16,
    }

    let length = usize::from(be16(cmap, at.checked_add(2)?)?);
    let doubled = usize::from(be16(cmap, at.checked_add(6)?)?);
    let count = doubled / 2;
    let ends = at.checked_add(14)?;
    // `reservedPad` sits between `endCode` and `startCode`.
    let starts = ends.checked_add(doubled)?.checked_add(2)?;
    let deltas = starts.checked_add(doubled)?;
    let range_offsets = deltas.checked_add(doubled)?;
    let arrays_end = range_offsets.checked_add(doubled)?;
    let read = |array: usize, index: usize| be16(cmap, array.checked_add(index.checked_mul(2)?)?);
    let stated: Vec<u16> = (0..count)
        .map(|index| read(ends, index))
        .collect::<Option<_>>()?;
    if stated.windows(2).all(|pair| pair[0] < pair[1]) {
        return Some(SegmentOrder::Stated);
    }
    if arrays_end > at.checked_add(length)? || arrays_end > cmap.len() {
        return Some(SegmentOrder::Ambiguous);
    }
    let mut segments: Vec<(usize, Segment)> = Vec::with_capacity(count);
    for (index, end) in stated.into_iter().enumerate() {
        segments.push((
            index,
            Segment {
                end,
                start: read(starts, index)?,
                delta: read(deltas, index)?,
                range_offset: read(range_offsets, index)?,
            },
        ));
    }
    segments.sort_by_key(|(_, segment)| segment.end);
    let disjoint = segments.iter().all(|(_, s)| s.start <= s.end)
        && segments
            .windows(2)
            .all(|pair| pair[0].1.end < pair[1].1.start);
    if !disjoint {
        return Some(SegmentOrder::Ambiguous);
    }

    let mut out = cmap.get(at..arrays_end)?.to_vec();
    let mut write = |array: usize, index: usize, value: u16| -> Option<()> {
        let place = array.checked_sub(at)?.checked_add(index.checked_mul(2)?)?;
        out.get_mut(place..place.checked_add(2)?)?
            .copy_from_slice(&value.to_be_bytes());
        Some(())
    };
    for (place, (was, segment)) in segments.iter().enumerate() {
        // An `idRangeOffset` is measured from its own word, so the segment that moves from `was`
        // to `place` keeps reaching the same `glyphIdArray` entry only if its offset grows by the
        // two bytes a place it moved forward. Zero means "no array" and is kept as it stands; an
        // offset that would become zero, negative or too wide is no statement this can carry, and
        // declines the subtable.
        let range_offset = if segment.range_offset == 0 {
            0
        } else {
            // not a repair: index arithmetic in a width that holds it, declining on overflow;
            // nothing is substituted.
            let moved = i64::try_from(*was)
                .ok()?
                .checked_sub(i64::try_from(place).ok()?)?;
            let shifted = i64::from(segment.range_offset).checked_add(moved.checked_mul(2)?)?;
            match u16::try_from(shifted) {
                Ok(0) | Err(_) => return Some(SegmentOrder::Ambiguous),
                Ok(value) => value,
            }
        };
        write(ends, place, segment.end)?;
        write(starts, place, segment.start)?;
        write(deltas, place, segment.delta)?;
        write(range_offsets, place, range_offset)?;
    }
    Some(SegmentOrder::Reordered(out))
}

/// The length of one `glyf` entry, read from the entry itself.
///
/// `None` where the entry runs off the table or states a contour count this cannot follow, which
/// is what makes [`repaired_loca_order`] give up on a font rather than truncate one.
pub(crate) fn glyph_length(glyf: &[u8], start: usize) -> Option<usize> {
    /// `numberOfContours`, `xMin`, `yMin`, `xMax`, `yMax`.
    const HEADER: usize = 10;

    let contours = i16::from_be_bytes([*glyf.get(start)?, *glyf.get(start.checked_add(1)?)?]);
    if contours >= 0 {
        // not a repair: a width conversion that declines where the value does not fit; nothing is
        // substituted.
        let contours = usize::try_from(contours).ok()?;
        let mut at = start
            .checked_add(HEADER)?
            .checked_add(contours.checked_mul(2)?)?;
        // A glyph with no contours has no point data at all — not even an instruction count.
        if contours == 0 {
            return at.checked_sub(start);
        }
        let points = usize::from(be16(glyf, at.checked_sub(2)?)?).checked_add(1)?;
        let instructions = usize::from(be16(glyf, at)?);
        at = at.checked_add(2)?.checked_add(instructions)?;
        // The flags are run-length encoded: bit 3 says the next byte is a repeat count.
        let mut flags: Vec<u8> = Vec::with_capacity(points);
        while flags.len() < points {
            let flag = *glyf.get(at)?;
            at = at.checked_add(1)?;
            flags.push(flag);
            if flag & 0x08 != 0 {
                let repeats = usize::from(*glyf.get(at)?);
                at = at.checked_add(1)?;
                for _ in 0..repeats {
                    if flags.len() >= points {
                        break;
                    }
                    flags.push(flag);
                }
            }
        }
        // x then y, each coordinate one byte, two bytes, or absent — bit 1 and bit 4 for x, bit
        // 2 and bit 5 for y, in the clause's own pairing of a short flag with a "same" flag.
        for (short, same) in [(0x02u8, 0x10u8), (0x04, 0x20)] {
            for flag in &flags {
                let width = if flag & short != 0 {
                    1
                } else if flag & same != 0 {
                    0
                } else {
                    2
                };
                at = at.checked_add(width)?;
            }
        }
        return at.checked_sub(start);
    }

    // A composite: a loop of components, each of which says whether another follows.
    let mut at = start.checked_add(HEADER)?;
    let mut instructions = false;
    loop {
        let flags = be16(glyf, at)?;
        at = at.checked_add(4)?; // the flags and the component's glyph index
        at = at.checked_add(if flags & 0x0001 != 0 { 4 } else { 2 })?;
        at = at.checked_add(if flags & 0x0008 != 0 {
            2
        } else if flags & 0x0040 != 0 {
            4
        } else if flags & 0x0080 != 0 {
            8
        } else {
            0
        })?;
        instructions |= flags & 0x0100 != 0;
        if flags & 0x0020 == 0 {
            break;
        }
    }
    if instructions {
        let length = usize::from(be16(glyf, at)?);
        at = at.checked_add(2)?.checked_add(length)?;
    }
    at.checked_sub(start)
}

// ---------------------------------------------------------------------------------------------
// Restating a program's advances, which is `doc/pdf-a-conversion-limits.md` section 4.9's
// second metric route.
// ---------------------------------------------------------------------------------------------

/// Offset of `numberOfHMetrics` within `hhea`, which is the table's last field.
const NUMBER_OF_H_METRICS: usize = 34;

/// Offset of `numGlyphs` within `maxp`.
const NUM_GLYPHS: usize = 4;

/// Offset of `checkSumAdjustment` within `head`.
const CHECKSUM_ADJUSTMENT: usize = 8;

/// The constant a font's whole-file checksum is subtracted from (ISO/IEC 14496-22, `head`).
const CHECKSUM_MAGIC: u32 = 0xb1b0_afba;

/// The advance and left side bearing `hmtx` states for one glyph.
///
/// ISO/IEC 14496-22 gives `hmtx` `numberOfHMetrics` pairs followed by side bearings alone, the
/// last stated advance applying to every glyph past the pairs — which is how a monospaced face
/// stores one advance for a thousand glyphs.
///
/// `None` where `hmtx` ends before the glyph's advance: a table shorter than its two counts make
/// it states no advance for that glyph, and every caller is a writer or a converter that declines
/// such a program rather than writing zero in its place (ADR 3621). The bearing alone is `None`
/// where the table ends after the advances and before that glyph's bearing; a caller holding the
/// glyph's outline takes it from the outline's box ([`bearing_from_box`], ADR 3642).
pub(crate) fn horizontal_metric(
    hmtx: &[u8],
    pairs: usize,
    glyph: usize,
) -> Option<(u16, Option<i16>)> {
    let paired = glyph.min(pairs.saturating_sub(1));
    let advance = be16(hmtx, paired.checked_mul(4)?)?;
    let at = if glyph < pairs {
        glyph.checked_mul(4).and_then(|at| at.checked_add(2))
    } else {
        pairs
            .checked_mul(4)
            .and_then(|base| base.checked_add(glyph.checked_sub(pairs)?.checked_mul(2)?))
    };
    // not a repair: a two-byte slice always converts to two bytes; a bearing past the table's
    // end is `None`, handed to the caller to decline or to take from the glyph's box (ADR 3642).
    let bearing = at
        .and_then(|at| hmtx.get(at..at.checked_add(2)?))
        .and_then(|bytes| <[u8; 2]>::try_from(bytes).ok())
        .map(i16::from_be_bytes);
    Some((advance, bearing))
}

/// The left side bearing of a TrueType glyph whose `hmtx` omits it, taken from the glyph's own
/// box: the `xMin` of its `glyf` header, and zero for a glyph with no outline.
///
/// ISO/IEC 14496-22's `hmtx` (OpenType's own description of the table, read here as the font
/// format's definition and not as a source of truth for PDF) says the bearings "may be the same as
/// the xMin values in the 'glyf' table, though this is not true for all fonts", and of a glyph
/// with no contours that "\[t\]he left side bearing indicated in the 'hmtx' table for such glyphs
/// should be zero". Where the table states no bearing, the box is the only statement the program
/// makes of one; a program restated with it is proved to draw every glyph as before (ADR 3642).
///
/// `None` where the glyph's data is too short to hold a header.
pub(crate) fn bearing_from_box(glyph_data: &[u8]) -> Option<i16> {
    if glyph_data.is_empty() {
        return Some(0);
    }
    // not a repair: a two-byte slice always converts to two bytes, and a header too short to
    // hold `xMin` is `None`, which the caller declines.
    glyph_data
        .get(2..4)
        .and_then(|bytes| <[u8; 2]>::try_from(bytes).ok())
        .map(i16::from_be_bytes)
}

/// Where `indexToLocFormat` stands in `head` (ISO/IEC 14496-22, `head`).
const INDEX_TO_LOC_IN_HEAD: usize = 50;

/// Whether `hmtx` ends before the side bearings its two counts make it state, so that a restated
/// program takes some from the glyphs' boxes and is proved to draw as before (ADR 3642).
pub(crate) fn omits_bearings(data: &[u8]) -> bool {
    let stated = || -> Option<bool> {
        let tables = sfnt_tables(data)?;
        let (maxp, _) = *tables.get(b"maxp".as_slice())?;
        let (hhea, _) = *tables.get(b"hhea".as_slice())?;
        let (_, hmtx_length) = *tables.get(b"hmtx".as_slice())?;
        let glyphs = usize::from(be16(data, maxp.checked_add(NUM_GLYPHS)?)?);
        let pairs = usize::from(be16(data, hhea.checked_add(NUMBER_OF_H_METRICS)?)?);
        let wanted = pairs
            .checked_mul(4)?
            .checked_add(glyphs.saturating_sub(pairs).checked_mul(2)?)?;
        Some(hmtx_length < wanted)
    };
    // not a repair: a program whose `maxp`, `hhea` or `hmtx` does not read is one the restating
    // itself declines, so no proof is asked of it.
    stated().unwrap_or(false)
}

/// Where glyph `index`'s data starts and ends in `glyf`, read from `loca` in its long or short
/// form (ISO/IEC 14496-22, `loca`).
pub(crate) fn located(loca: &[u8], long: bool, index: usize) -> Option<(usize, usize)> {
    let entry = |at: usize| -> Option<usize> {
        if long {
            // not a repair: a 32-bit offset widened to this machine's index; one that does not
            // fit is `None`, and the glyph's range with it.
            usize::try_from(be32(loca, at.checked_mul(4)?)?).ok()
        } else {
            usize::from(be16(loca, at.checked_mul(2)?)?).checked_mul(2)
        }
    };
    let (start, end) = (entry(index)?, entry(index.checked_add(1)?)?);
    (start <= end).then_some((start, end))
}

/// The program with the advance of each named glyph restated, in the program's own units.
///
/// The outlines are untouched: what is rewritten is `hmtx`, and `hhea`'s `numberOfHMetrics` with
/// it, because a font that stated one advance for its whole tail cannot state a different one for
/// one glyph of it. Every side bearing the program stated is carried across unchanged, so no
/// glyph moves inside its own advance.
///
/// `None` where the tables this needs are absent or too short, which is a font this cannot
/// restate rather than one it restates wrongly.
pub(crate) fn with_advances(data: &[u8], advances: &BTreeMap<u16, u16>) -> Option<Vec<u8>> {
    let tables = sfnt_tables(data)?;
    let (maxp, _) = *tables.get(b"maxp".as_slice())?;
    let (hhea_at, hhea_length) = *tables.get(b"hhea".as_slice())?;
    let (hmtx_at, hmtx_length) = *tables.get(b"hmtx".as_slice())?;
    let glyphs = usize::from(be16(data, maxp.checked_add(NUM_GLYPHS)?)?);
    let pairs = usize::from(be16(data, hhea_at.checked_add(NUMBER_OF_H_METRICS)?)?);
    if pairs == 0 || hhea_length < NUMBER_OF_H_METRICS.checked_add(2)? {
        return None;
    }
    let hmtx = data.get(hmtx_at..hmtx_at.checked_add(hmtx_length)?)?;
    // A bearing `hmtx` omits is the glyph's own box's (ADR 3642); a program with no `glyf` to
    // take it from is declined.
    let table = |tag: &[u8]| {
        let (at, length) = *tables.get(tag)?;
        data.get(at..at.checked_add(length)?)
    };
    let boxed = |glyph: usize| -> Option<i16> {
        let long = be16(table(b"head")?, INDEX_TO_LOC_IN_HEAD)? != 0;
        let (start, end) = located(table(b"loca")?, long, glyph)?;
        bearing_from_box(table(b"glyf")?.get(start..end)?)
    };

    let mut restated = Vec::with_capacity(glyphs.checked_mul(4)?);
    for glyph in 0..glyphs {
        // A bearing the table omits is the box's, and the program is proved after (ADR 3642).
        let (advance, bearing) = horizontal_metric(hmtx, pairs, glyph)?;
        let bearing = bearing.or_else(|| boxed(glyph))?;
        // not a repair: a glyph this program restated takes its new advance, any other keeps the
        // font's own.
        let advance = u16::try_from(glyph)
            .ok()
            .and_then(|glyph| advances.get(&glyph).copied())
            .unwrap_or(advance);
        restated.extend_from_slice(&advance.to_be_bytes());
        restated.extend_from_slice(&bearing.to_be_bytes());
    }
    let mut hhea = data
        .get(hhea_at..hhea_at.checked_add(hhea_length)?)?
        .to_vec();
    hhea.get_mut(NUMBER_OF_H_METRICS..NUMBER_OF_H_METRICS.checked_add(2)?)?
        // not a repair: a count or offset this writer computes, narrowed to the field's width; it
        // declines on overflow.
        .copy_from_slice(&u16::try_from(glyphs).ok()?.to_be_bytes());

    let out = rewritten_sfnt(data, &[(b"hhea", hhea), (b"hmtx", restated)])?;
    checksummed(out)
}

/// A copy of an sfnt with some of its tables left out and its directory written afresh.
///
/// **A removal cannot append the way [`rewritten_sfnt`] does**, because the directory's length is
/// what every table's offset is measured from: dropping an entry moves every table that follows,
/// so the file is laid out again. Each kept table's bytes are copied unchanged and in the tag
/// order a directory is required to be in; the search fields are computed from the new count, and
/// [`checksummed`] restates every checksum, because a file whose directory this rebuilt would
/// otherwise carry sums taken over a layout it no longer has.
///
/// `None` where the bytes are not an sfnt this can take apart; the program unchanged where it
/// names none of the tables to drop.
pub(crate) fn without_tables(data: &[u8], dropped: &[[u8; 4]]) -> Option<Vec<u8>> {
    let tables = sfnt_tables(data)?;
    let kept: Vec<(&[u8], &[u8])> = tables
        .iter()
        .filter(|(tag, _)| !dropped.iter().any(|drop| drop.as_slice() == tag.as_slice()))
        .map(|(tag, &(at, length))| Some((tag.as_slice(), data.get(at..at.checked_add(length)?)?)))
        .collect::<Option<_>>()?;
    if kept.len() == tables.len() {
        return Some(data.to_vec());
    }
    laid_out(data, &kept)
}

/// An sfnt laid out again without every table record whose bytes run past the program's last
/// byte, which is what this reader reads such a program as: `read-fonts` hands over no data for a
/// table whose range the bytes do not hold, so a record past the end names a table nothing drew
/// from (ADR 3569). Every other table's bytes are copied unchanged, a record of no bytes included.
///
/// `None` where the directory names a tag twice or does not read, which leaves which bytes were
/// read without one answer, or claims the program's bytes past [`MOST_TIMES_OVER`]; the program
/// unchanged where every record is within it.
pub(crate) fn without_records_past_the_end(data: &[u8]) -> Option<Vec<u8>> {
    if !tables_claimed_within_bound(data) {
        return None;
    }
    let records = sfnt_records(data)?;
    let mut kept: Vec<(&[u8], &[u8])> = Vec::with_capacity(records.len());
    let mut tags = BTreeSet::new();
    for (tag, offset, length) in &records {
        if !tags.insert(*tag) {
            return None;
        }
        let end = offset.checked_add(*length)?;
        if end > data.len() as u64 {
            continue;
        }
        // not a repair: a writer's bounds; a record past `usize` declines the restatement (`None`) rather than reading anything in its place.
        let at = usize::try_from(*offset).ok()?;
        let bytes = data.get(at..usize::try_from(end).ok()?)?;
        kept.push((tag.as_slice(), bytes));
    }
    if kept.len() == records.len() {
        return Some(data.to_vec());
    }
    kept.sort_by_key(|(tag, _)| *tag);
    laid_out(data, &kept)
}

/// A copy of an sfnt with the named tables' bytes replaced, its directory and layout written
/// afresh.
///
/// **Where [`rewritten_sfnt`] appends, this lays the file out again**, for a table whose old
/// bytes are too many to leave behind unreferenced: an OpenType program's `CFF ` table is its
/// every outline, so appending a restated one would carry the program twice. Each other table's
/// bytes are copied unchanged, and [`checksummed`] restates every checksum over the new layout.
///
/// `None` where the bytes are not an sfnt this can take apart or a replacement names a table the
/// program does not have, which a caller asked to restate is told rather than handed a program
/// that gained a table.
pub(crate) fn with_tables(data: &[u8], replacements: &[(&[u8; 4], Vec<u8>)]) -> Option<Vec<u8>> {
    let tables = sfnt_tables(data)?;
    if replacements
        .iter()
        .any(|(tag, _)| !tables.contains_key(tag.as_slice()))
    {
        return None;
    }
    let kept: Vec<(&[u8], &[u8])> = tables
        .iter()
        .map(|(tag, &(at, length))| {
            let replaced = replacements
                .iter()
                .find(|(named, _)| named.as_slice() == tag.as_slice())
                .map(|(_, bytes)| bytes.as_slice());
            let bytes = match replaced {
                Some(bytes) => bytes,
                None => data.get(at..at.checked_add(length)?)?,
            };
            Some((tag.as_slice(), bytes))
        })
        .collect::<Option<_>>()?;
    laid_out(data, &kept)
}

/// The tables given, in the order given, as one sfnt with the version `data` states.
///
/// The directory is the tables' own: [`sfnt_tables`] hands them over sorted by tag, which is the
/// order ISO/IEC 14496-22 requires of the records. Every table begins on a four-byte boundary.
pub(crate) fn laid_out(data: &[u8], kept: &[(&[u8], &[u8])]) -> Option<Vec<u8>> {
    // not a repair: a count or offset this writer computes, narrowed to the field's width; it
    // declines on overflow.
    let count = u16::try_from(kept.len()).ok()?;
    if count == 0 {
        return None;
    }
    // ISO/IEC 14496-22 defines the three search fields off the table count: the entry selector is
    // the largest power of two no greater than it, and the range shift is what the binary search
    // it describes does not cover.
    // not a repair: an overflow guard on the table count this program computed.
    let selector = u16::try_from(15u32.checked_sub(count.leading_zeros())?).ok()?;
    let search = 16u16.checked_mul(1u16.checked_shl(u32::from(selector))?)?;
    let mut out = data.get(..4)?.to_vec();
    out.extend_from_slice(&count.to_be_bytes());
    out.extend_from_slice(&search.to_be_bytes());
    out.extend_from_slice(&selector.to_be_bytes());
    out.extend_from_slice(&count.checked_mul(16)?.checked_sub(search)?.to_be_bytes());
    let mut at = 12usize.checked_add(usize::from(count).checked_mul(16)?)?;
    let mut body: Vec<u8> = Vec::new();
    for (tag, bytes) in kept {
        out.extend_from_slice(tag);
        // The checksum is written as zero and restated below, over the layout this is building.
        out.extend_from_slice(&[0; 4]);
        // not a repair: a count or offset this writer computes, narrowed to the field's width; it
        // declines on overflow.
        out.extend_from_slice(&u32::try_from(at).ok()?.to_be_bytes());
        out.extend_from_slice(&u32::try_from(bytes.len()).ok()?.to_be_bytes());
        #[cfg(test)]
        crate::cost::add("sfnt bytes laid out", bytes.len());
        body.extend_from_slice(bytes);
        while !body.len().is_multiple_of(4) {
            body.push(0);
        }
        at = 12usize
            .checked_add(usize::from(count).checked_mul(16)?)?
            .checked_add(body.len())?;
    }
    out.extend_from_slice(&body);
    checksummed(out)
}

/// Replaces a name table and repairs both table and whole-font checksums.
pub(crate) fn with_name_table(data: &[u8], names: Vec<u8>) -> Option<Vec<u8>> {
    // A program whose directory this reader does not take apart is not written over.
    sfnt_tables(data)?;
    checksummed(rewritten_sfnt(data, &[(b"name", names)])?)
}

/// The font with every table's checksum and its own `checkSumAdjustment` recomputed.
///
/// ISO/IEC 14496-22 states both: a directory record's `checkSum` is the sum of the table's
/// 32-bit words with the table padded to a four-byte boundary, and `head`'s
/// `checkSumAdjustment` is [`CHECKSUM_MAGIC`] less the same sum taken over the whole file with
/// that field zero. A program this tree hands to a reader states them rather than leaving a
/// producer's, because a restated `hmtx` makes both false and a font that lies about itself is
/// not one to archive. `None` where a record does not lie in the program, there is no `head`, or
/// the records claim the program's bytes past [`MOST_TIMES_OVER`], which would each be summed.
pub(crate) fn checksummed(mut data: Vec<u8>) -> Option<Vec<u8>> {
    if !tables_claimed_within_bound(&data) {
        return None;
    }
    let count = usize::from(be16(&data, 4)?);
    let mut head_at = None;
    for index in 0..count {
        let entry = 12usize.checked_add(index.checked_mul(16)?)?;
        let tag = data.get(entry..entry.checked_add(4)?)?.to_vec();
        // not a repair: a width conversion that declines where the value does not fit; nothing is
        // substituted.
        let offset = usize::try_from(be32(&data, entry.checked_add(8)?)?).ok()?;
        let length = usize::try_from(be32(&data, entry.checked_add(12)?)?).ok()?;
        if tag == b"head" {
            head_at = Some(offset);
            data.get_mut(
                offset.checked_add(CHECKSUM_ADJUSTMENT)?
                    ..offset.checked_add(CHECKSUM_ADJUSTMENT)?.checked_add(4)?,
            )?
            .copy_from_slice(&0u32.to_be_bytes());
        }
        let sum = words(&data, offset, length)?;
        data.get_mut(entry.checked_add(4)?..entry.checked_add(8)?)?
            .copy_from_slice(&sum.to_be_bytes());
    }
    let head_at = head_at?;
    let whole = words(&data, 0, data.len())?;
    data.get_mut(
        head_at.checked_add(CHECKSUM_ADJUSTMENT)?
            ..head_at.checked_add(CHECKSUM_ADJUSTMENT)?.checked_add(4)?,
    )?
    .copy_from_slice(&CHECKSUM_MAGIC.wrapping_sub(whole).to_be_bytes());
    Some(data)
}

/// The sum of a byte range's 32-bit big-endian words, the last one zero-padded.
///
/// The padding is the format's own: ISO/IEC 14496-22 pads every table to a four-byte boundary
/// with zeros and computes the checksum over the padded table, so a range whose length is not a
/// multiple of four is summed as though the zeros were there — which they are, in a well-formed
/// file, and which makes this answer the same either way.
fn words(data: &[u8], at: usize, length: usize) -> Option<u32> {
    let table = data.get(at..at.checked_add(length)?)?;
    let mut sum = 0u32;
    for chunk in table.chunks(4) {
        let mut word = [0u8; 4];
        word.get_mut(..chunk.len())?.copy_from_slice(chunk);
        sum = sum.wrapping_add(u32::from_be_bytes(word));
    }
    Some(sum)
}

/// Whether every checksum the program states is the one [`checksummed`] would write.
///
/// The read-back half of [`checksummed`], and asked as that function's fixed point rather than
/// as a second summation: a producer's file whose `head` is not on the four-byte boundary
/// ISO/IEC 14496-22 requires puts `checkSumAdjustment` across two of the whole file's words,
/// and only the arithmetic [`checksummed`] used reproduces the number it wrote there. A program
/// this tree restated and that fails here was restated wrongly, and is refused by its caller
/// rather than handed to a reader.
pub(crate) fn checksums_hold(data: &[u8]) -> bool {
    checksummed(data.to_vec()).is_some_and(|again| again == data)
}

/// The bytes of one table, found by its tag; `None` where the program states no such table.
pub(crate) fn table(data: &[u8], tag: [u8; 4]) -> Option<&[u8]> {
    let &(at, length) = sfnt_tables(data)?.get(tag.as_slice())?;
    data.get(at..at.checked_add(length)?)
}

/// The `head` table's `unitsPerEm`, which is the scale every metric an sfnt states is in.
pub(crate) fn units_per_em(data: &[u8]) -> Option<f32> {
    /// Offset of `unitsPerEm` within `head`.
    const UNITS_PER_EM: usize = 18;

    let (head, length) = *sfnt_tables(data)?.get(b"head".as_slice())?;
    if length < UNITS_PER_EM.checked_add(2)? {
        return None;
    }
    Some(f32::from(be16(data, head.checked_add(UNITS_PER_EM)?)?))
}

/// One glyph's advance as `hmtx` states it, in the program's own units.
///
/// The same read [`crate::metrics::program_advance`] makes through `skrifa`, done here without
/// a `FontRef` so that a caller holding nothing but a face's bytes — a converter choosing
/// between `doc/pdf-a-conversion-limits.md` section 4.9's two metric routes — can ask it.
pub(crate) fn advance(data: &[u8], glyph: u16) -> Option<f32> {
    let tables = sfnt_tables(data)?;
    let (maxp, _) = *tables.get(b"maxp".as_slice())?;
    let (hhea_at, _) = *tables.get(b"hhea".as_slice())?;
    let (hmtx_at, hmtx_length) = *tables.get(b"hmtx".as_slice())?;
    if usize::from(glyph) >= usize::from(be16(data, maxp.checked_add(NUM_GLYPHS)?)?) {
        return None;
    }
    let pairs = usize::from(be16(data, hhea_at.checked_add(NUMBER_OF_H_METRICS)?)?);
    if pairs == 0 {
        return None;
    }
    let hmtx = data.get(hmtx_at..hmtx_at.checked_add(hmtx_length)?)?;
    Some(f32::from(
        horizontal_metric(hmtx, pairs, usize::from(glyph))?.0,
    ))
}

/// ISO 32000-2 §9.6.5.4, one rule at a time, on fonts built to isolate it.
///
/// The corpus cannot do this. It can show that a real document draws, and it did — but
/// every real font carries several `cmap` subtables, so a page drawing correctly proves
/// only that *some* route worked, and a page drawing wrongly does not say which route was
/// missing. Each font here carries exactly one subtable, so exactly one rule of the
/// subclause can possibly apply to it, and a rule that stops working fails one test by
/// name. This is trap 8's argument in the handover, from the other direction.
#[cfg(test)]
mod horizontal_metric_tests {
    use super::horizontal_metric;

    /// ISO/IEC 14496-22's `hmtx`: two long metrics, then one side bearing alone. A glyph past
    /// the pairs takes the last advance and its own bearing; a glyph whose advance the table
    /// does not reach has no metric, which is `None` rather than a zero written in its place (ADR
    /// 3621), and one whose bearing alone is past the end has `None` for the bearing (ADR 3642).
    #[test]
    fn a_metric_past_the_end_of_hmtx_is_none() {
        let hmtx = [0x01, 0xF4, 0x00, 0x0A, 0x02, 0x58, 0xFF, 0xFE, 0x00, 0x07];
        assert_eq!(horizontal_metric(&hmtx, 2, 0), Some((500, Some(10))));
        assert_eq!(horizontal_metric(&hmtx, 2, 1), Some((600, Some(-2))));
        assert_eq!(horizontal_metric(&hmtx, 2, 2), Some((600, Some(7))));
        assert_eq!(
            horizontal_metric(&hmtx, 2, 3),
            Some((600, None)),
            "the advance is the last pair's, and the table ends before the bearing"
        );
        assert_eq!(
            horizontal_metric(&hmtx[..6], 2, 1),
            Some((600, None)),
            "the pair's advance is there, its bearing is not"
        );
        assert_eq!(horizontal_metric(&hmtx[..4], 2, 1), None, "no advance");
    }
}

#[cfg(test)]
mod truncation_tests {
    use super::truncation;

    /// Builds a table directory naming one table at `offset` for `length` bytes.
    fn directory(tag: [u8; 4], offset: u32, length: u32, total: usize) -> Vec<u8> {
        let mut out = vec![0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0];
        out.extend_from_slice(&tag);
        out.extend_from_slice(&0_u32.to_be_bytes());
        out.extend_from_slice(&offset.to_be_bytes());
        out.extend_from_slice(&length.to_be_bytes());
        out.resize(total, 0);
        out
    }

    /// The condition, on the table it is about and on a table it is not.
    #[test]
    fn only_a_head_table_beyond_the_bytes_is_a_truncation() {
        // `head` ending at 4000 in a 512-byte program: `issue11651.pdf`'s shape.
        assert_eq!(
            truncation(&directory(*b"head", 3900, 100, 512)),
            Some(("head".to_owned(), 4000))
        );
        // The same overrun on `glyf`, which is read per glyph: not a refusal.
        assert_eq!(truncation(&directory(*b"glyf", 3900, 100, 512)), None);
        // A whole program says nothing.
        assert_eq!(truncation(&directory(*b"head", 100, 54, 512)), None);
    }
}

#[cfg(test)]
thread_local! {
    /// The `glyf` bytes [`repaired_loca_order`] copied on this thread: the instrument U11's test
    /// counts with (ADR 7885).
    pub(crate) static LOCA_ORDER_COPIED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
