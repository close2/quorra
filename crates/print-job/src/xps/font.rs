//! A font rebuilt from the oracle's glyph outlines, so that a `<Glyphs>` run can carry the text the
//! page shows (ADR 4422 point 1): an unhinted OpenType font with CFF outlines, written here and read
//! back here, and nothing else.
//!
//! # What is written
//!
//! ECMA-388 section 9.1.7: "`OpenXPS` Documents MUST support the OpenType font format (ISO/IEC
//! 14496-22:2007), including TrueType and CFF fonts", and section 9.1.7.1: a subset "MUST be a valid
//! Open Font Format file". So the font is an `OTTO` file of the nine tables the OpenType
//! specification requires of a font with CFF outlines — `CFF `, `cmap`, `head`, `hhea`, `hmtx`,
//! `maxp`, `name`, `OS/2` and `post` — each laid out as the OpenType specification's chapter on it
//! states, and the `CFF ` table as Adobe Technical Note 5176 (*The Compact Font Format
//! Specification*) states, with Technical Note 5177's Type 2 charstrings:
//!
//! - glyph 0 is `.notdef`, empty, and glyph `n` is the `n`th outline the job drew in this font;
//! - each outline is its subpaths as `rmoveto`, `rlineto` and `rrcurveto` and an `endchar`, with
//!   no hints, no subroutines and no width (the `Private` DICT's `defaultWidthX` stands for it, and
//!   `hmtx` holds the advance);
//! - `cmap` maps a character to a glyph only where the text layer read exactly one character for
//!   it (ADR 4422 point 1); a run names its glyphs by index, so a glyph without one still prints.
//!
//! # Why every coordinate crosses exactly
//!
//! The list's outlines are in ems, as `f32`. The font's units per em is a power of two (ECMA-388
//! leaves the scaling to the OpenType `head` table's `unitsPerEm`), and each coordinate is written
//! as a Type 2 charstring's 16.16 fixed-point number, so a coordinate is the outline's own value
//! times a power of two: an `f32` with its bits intact, for every value not below 2⁻³⁰ of an em.
//! The reader divides by the same power. That is what lets the read-back of a glyph run be the
//! list's fill, point for point, and check 3's bound stay the colour's one level (ADR 4448).
//!
//! # What is not carried
//!
//! [`carried`] answers which outlines the format holds as they stand: closed subpaths only (Type 2
//! has no `closepath`, every subpath closes at the next `rmoveto` or `endchar`, so an open one would
//! come back closed), finite, and within ±1 023 ems so that a 16.16 difference between two points
//! fits. Anything else stays the path it was.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::Arc;

use pdf_render::{Path, PathCommand, Point};

/// The most glyphs one font holds: the OpenType `maxp` table's `numGlyphs` is a `uint16`.
pub(crate) const MOST_GLYPHS: usize = 65_535;

/// The largest |coordinate|, in ems, a carried outline may hold (see the module's comment).
const LARGEST_EMS: f64 = 1023.0;

/// The most `unitsPerEm` the OpenType `head` table admits: "Valid range is from 16 to 16384".
const MOST_UNITS: u32 = 16_384;

/// One glyph of a font being built.
#[derive(Debug, Clone)]
pub(crate) struct FontGlyph {
    /// Its outline, in ems.
    pub outline: Arc<Path>,
    /// Its advance, in ems.
    pub advance: f32,
    /// The one character the text layer read for it, where there is exactly one.
    pub character: Option<char>,
}

/// Whether `path` is an outline this font holds as it stands (see the module's comment).
pub(crate) fn carried(path: &Path) -> bool {
    let mut open = false;
    for command in path.commands() {
        match command {
            PathCommand::MoveTo(p) => {
                if open || !in_range(*p) {
                    return false;
                }
                open = true;
            }
            PathCommand::LineTo(p) => {
                if !open || !in_range(*p) {
                    return false;
                }
            }
            PathCommand::CurveTo(a, b, c) => {
                if !open || ![a, b, c].iter().all(|p| in_range(**p)) {
                    return false;
                }
            }
            PathCommand::Close => {
                if !open {
                    return false;
                }
                open = false;
            }
        }
    }
    // An empty outline is a glyph too — a space — and a charstring of `endchar` alone.
    !open
}

fn in_range(p: Point) -> bool {
    [p.x, p.y]
        .iter()
        .all(|v| v.is_finite() && f64::from(v.abs()) <= LARGEST_EMS)
}

/// The largest power of two, at most [`MOST_UNITS`], by which every coordinate of `glyphs` stays
/// within ±16 383 units: a difference of two then fits a 16.16 number.
fn units_per_em(glyphs: &[FontGlyph]) -> u32 {
    let largest = glyphs
        .iter()
        .flat_map(|glyph| glyph.outline.commands().iter())
        .flat_map(|command| match command {
            PathCommand::MoveTo(p) | PathCommand::LineTo(p) => vec![*p],
            PathCommand::CurveTo(a, b, c) => vec![*a, *b, *c],
            PathCommand::Close => Vec::new(),
        })
        .map(|p| f64::from(p.x.abs().max(p.y.abs())))
        .fold(0.0_f64, f64::max);
    let mut units = MOST_UNITS;
    while units > 16 && largest * f64::from(units) > 16_383.0 {
        units /= 2;
    }
    units
}

/// A coordinate in 16.16 fixed-point font units.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a carried coordinate is within ±1 023 ems and `units` at most 2¹⁴ so that the \
              product times 2¹⁶ is within ±2³⁰ (see `carried` and `units_per_em`)"
)]
fn fixed(value: f32, units: u32) -> i64 {
    (f64::from(value) * f64::from(units) * 65_536.0).round() as i64
}

/// A font unit, rounded, as a 16-bit signed value: for the metrics tables, which round.
#[expect(
    clippy::cast_possible_truncation,
    reason = "clamped to the i16 range first"
)]
fn unit_i16(value: f64) -> i16 {
    value
        .round()
        .clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to the u16 range first"
)]
fn unit_u16(value: f64) -> u16 {
    value.round().clamp(0.0, f64::from(u16::MAX)) as u16
}

/// Writes `glyphs` (glyph 1 onwards; glyph 0 is `.notdef`) as an OpenType font whose PostScript
/// name is `name`. The caller holds at most [`MOST_GLYPHS`] − 1 glyphs, each [`carried`].
#[expect(
    clippy::arithmetic_side_effects,
    reason = "sizes and offsets of a font this module lays out: at most 65 535 glyphs whose \
              charstrings are bounded by `carried`'s points, far inside usize, u16 and i64"
)]
pub(crate) fn build(name: &str, glyphs: &[FontGlyph]) -> Vec<u8> {
    let units = units_per_em(glyphs);
    let scale = f64::from(units);
    let mut bounds = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    let mut metrics: Vec<(u16, i16)> = vec![(0, 0)];
    for glyph in glyphs {
        let hull = glyph.outline.hull();
        let left = hull.map_or(0.0, |rect| f64::from(rect.min.x) * scale);
        if let Some(rect) = hull {
            bounds[0] = bounds[0].min(f64::from(rect.min.x) * scale);
            bounds[1] = bounds[1].min(f64::from(rect.min.y) * scale);
            bounds[2] = bounds[2].max(f64::from(rect.max.x) * scale);
            bounds[3] = bounds[3].max(f64::from(rect.max.y) * scale);
        }
        metrics.push((
            unit_u16(f64::from(glyph.advance) * scale),
            unit_i16(left.floor()),
        ));
    }
    if bounds[0] > bounds[2] {
        bounds = [0.0; 4];
    }
    let bbox = [
        unit_i16(bounds[0].floor()),
        unit_i16(bounds[1].floor()),
        unit_i16(bounds[2].ceil()),
        unit_i16(bounds[3].ceil()),
    ];
    let count = u16::try_from(glyphs.len().saturating_add(1)).unwrap_or(u16::MAX);
    let mut characters: BTreeMap<u16, u16> = BTreeMap::new();
    for (index, glyph) in glyphs.iter().enumerate() {
        let Some(character) = glyph.character else {
            continue;
        };
        // The table maps the Basic Multilingual Plane; a character past it is named by the run's
        // `UnicodeString` and reached by index.
        let (Ok(code), Ok(id)) = (
            u16::try_from(u32::from(character)),
            u16::try_from(index + 1),
        ) else {
            continue;
        };
        if code != 0xFFFF {
            // The first glyph to show a character is the one the table names.
            characters.entry(code).or_insert(id);
        }
    }
    let characters: Vec<(u16, u16)> = characters.into_iter().collect();
    let advance_max = metrics
        .iter()
        .map(|(advance, _)| *advance)
        .max()
        .unwrap_or(0);
    let tables: Vec<([u8; 4], Vec<u8>)> = vec![
        (*b"CFF ", cff(name, glyphs, units)),
        (*b"OS/2", os2(&characters, bbox)),
        (*b"cmap", cmap(&characters)),
        (*b"head", head(units, bbox)),
        (*b"hhea", hhea(bbox, advance_max, count)),
        (
            *b"hmtx",
            metrics
                .iter()
                .flat_map(|(a, l)| be16(*a).into_iter().chain(l.to_be_bytes()))
                .collect(),
        ),
        (
            *b"maxp",
            [0x0000_5000_u32.to_be_bytes().as_slice(), &be16(count)].concat(),
        ),
        (*b"name", name_table(name)),
        (*b"post", post()),
    ];
    sfnt(tables)
}

fn be16(value: u16) -> [u8; 2] {
    value.to_be_bytes()
}

fn length16(value: usize) -> [u8; 2] {
    be16(u16::try_from(value).unwrap_or(u16::MAX))
}

/// The OpenType table directory ("Organization of an OpenType Font"): `OTTO`, the table records
/// sorted by tag with their checksums, each table padded to four bytes, and `head`'s
/// `checksumAdjustment` set to 0xB1B0AFBA minus the whole font's checksum.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "sizes and offsets of a font this module lays out: at most 65 535 glyphs whose \
              charstrings are bounded by `carried`'s points, far inside usize, u16 and i64"
)]
fn sfnt(mut tables: Vec<([u8; 4], Vec<u8>)>) -> Vec<u8> {
    tables.sort_by_key(|(tag, _)| *tag);
    let count = tables.len();
    let mut power = 1_usize;
    let mut selector = 0_u16;
    while power * 2 <= count {
        power *= 2;
        selector += 1;
    }
    let mut out = Vec::new();
    out.extend_from_slice(b"OTTO");
    out.extend_from_slice(&length16(count));
    out.extend_from_slice(&length16(power * 16));
    out.extend_from_slice(&be16(selector));
    out.extend_from_slice(&length16(count * 16 - power * 16));
    let mut offset = 12 + 16 * count;
    let mut head_at = None;
    for (tag, data) in &tables {
        out.extend_from_slice(tag);
        out.extend_from_slice(&checksum(data).to_be_bytes());
        out.extend_from_slice(&u32::try_from(offset).unwrap_or(u32::MAX).to_be_bytes());
        out.extend_from_slice(&u32::try_from(data.len()).unwrap_or(u32::MAX).to_be_bytes());
        if tag == b"head" {
            head_at = Some(offset);
        }
        offset += data.len().next_multiple_of(4);
    }
    for (_, data) in &tables {
        out.extend_from_slice(data);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    if let Some(at) = head_at {
        let adjustment = 0xB1B0_AFBA_u32.wrapping_sub(checksum(&out));
        if let Some(slot) = out.get_mut(at + 8..at + 12) {
            slot.copy_from_slice(&adjustment.to_be_bytes());
        }
    }
    out
}

/// The OpenType checksum: the sum of the data as big-endian `uint32`s, zero-padded.
fn checksum(data: &[u8]) -> u32 {
    data.chunks(4).fold(0_u32, |sum, chunk| {
        let mut word = [0_u8; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        sum.wrapping_add(u32::from_be_bytes(word))
    })
}

/// `head`, version 1.0: flags bits 0 and 1 (baseline and left sidebearing point at zero), no
/// dates, `indexToLocFormat` 0 (no `loca` table exists for CFF outlines).
fn head(units: u32, bbox: [i16; 4]) -> Vec<u8> {
    let mut out = Vec::with_capacity(54);
    out.extend_from_slice(&0x0001_0000_u32.to_be_bytes()); // majorVersion, minorVersion
    out.extend_from_slice(&0x0001_0000_u32.to_be_bytes()); // fontRevision
    out.extend_from_slice(&0_u32.to_be_bytes()); // checksumAdjustment, set by `sfnt`
    out.extend_from_slice(&0x5F0F_3CF5_u32.to_be_bytes()); // magicNumber
    out.extend_from_slice(&be16(0b11)); // flags
    out.extend_from_slice(&be16(u16::try_from(units).unwrap_or(1024))); // unitsPerEm
    out.extend_from_slice(&[0; 16]); // created, modified
    for value in bbox {
        out.extend_from_slice(&value.to_be_bytes());
    }
    out.extend_from_slice(&be16(0)); // macStyle
    out.extend_from_slice(&be16(8)); // lowestRecPPEM
    out.extend_from_slice(&2_i16.to_be_bytes()); // fontDirectionHint
    out.extend_from_slice(&0_i16.to_be_bytes()); // indexToLocFormat
    out.extend_from_slice(&0_i16.to_be_bytes()); // glyphDataFormat
    out
}

/// `hhea`, version 1.0, with every glyph its own `hmtx` entry.
fn hhea(bbox: [i16; 4], advance_max: u16, count: u16) -> Vec<u8> {
    let mut out = Vec::with_capacity(36);
    out.extend_from_slice(&0x0001_0000_u32.to_be_bytes());
    out.extend_from_slice(&bbox[3].to_be_bytes()); // ascender
    out.extend_from_slice(&bbox[1].to_be_bytes()); // descender
    out.extend_from_slice(&0_i16.to_be_bytes()); // lineGap
    out.extend_from_slice(&be16(advance_max));
    out.extend_from_slice(&bbox[0].to_be_bytes()); // minLeftSideBearing
    out.extend_from_slice(&0_i16.to_be_bytes()); // minRightSideBearing
    out.extend_from_slice(&bbox[2].to_be_bytes()); // xMaxExtent
    out.extend_from_slice(&1_i16.to_be_bytes()); // caretSlopeRise
    out.extend_from_slice(&0_i16.to_be_bytes()); // caretSlopeRun
    out.extend_from_slice(&[0; 10]); // caretOffset, four reserved
    out.extend_from_slice(&0_i16.to_be_bytes()); // metricDataFormat
    out.extend_from_slice(&be16(count)); // numberOfHMetrics
    out
}

/// The `OS/2` `fsType` every rebuilt font states: bit 3, Editable embedding. ECMA-388 section
/// 9.1.7.2's Table 9–7 then requires obfuscation (\[M2.46]) and no relationship. Preview & Print
/// (bit 2), which a font made only to print this job would otherwise state, is the one Windows'
/// XPS-to-PDF conversion drops every glyph of when the outlines are CFF (ADR 4551).
pub(crate) const FS_TYPE: u16 = 0x0008;

/// `OS/2`, version 4, with [`FS_TYPE`] (ADR 4478, ADR 4551).
fn os2(characters: &[(u16, u16)], bbox: [i16; 4]) -> Vec<u8> {
    let mut out = Vec::with_capacity(96);
    out.extend_from_slice(&be16(4)); // version
    out.extend_from_slice(&0_i16.to_be_bytes()); // xAvgCharWidth
    out.extend_from_slice(&be16(400)); // usWeightClass
    out.extend_from_slice(&be16(5)); // usWidthClass
    out.extend_from_slice(&be16(FS_TYPE));
    out.extend_from_slice(&[0; 20]); // the subscript, superscript and strikeout metrics
    out.extend_from_slice(&0_i16.to_be_bytes()); // sFamilyClass
    out.extend_from_slice(&[0; 10]); // panose
    out.extend_from_slice(&[0; 16]); // ulUnicodeRange1 to 4
    out.extend_from_slice(b"NONE"); // achVendID
    out.extend_from_slice(&be16(0x0040)); // fsSelection: REGULAR
    let first = characters.first().map_or(0, |(code, _)| *code);
    let last = characters.last().map_or(0, |(code, _)| *code);
    out.extend_from_slice(&be16(first));
    out.extend_from_slice(&be16(last));
    out.extend_from_slice(&bbox[3].to_be_bytes()); // sTypoAscender
    out.extend_from_slice(&bbox[1].to_be_bytes()); // sTypoDescender
    out.extend_from_slice(&0_i16.to_be_bytes()); // sTypoLineGap
    out.extend_from_slice(&be16(bbox[3].unsigned_abs())); // usWinAscent
    out.extend_from_slice(&be16(bbox[1].unsigned_abs())); // usWinDescent
    out.extend_from_slice(&[0; 8]); // ulCodePageRange1 and 2
    out.extend_from_slice(&0_i16.to_be_bytes()); // sxHeight
    out.extend_from_slice(&0_i16.to_be_bytes()); // sCapHeight
    out.extend_from_slice(&be16(0)); // usDefaultChar
    out.extend_from_slice(&be16(32)); // usBreakChar
    out.extend_from_slice(&be16(0)); // usMaxContext
    out
}

/// The most characters a format 4 subtable of a segment each states: its `length` field is 16
/// bits wide, and the subtable is 16 bytes and eight for each segment, the closing one included.
const MOST_IN_FORMAT_4: usize = (0xFFFF - 16) / 8 - 1;

/// `cmap` with one subtable: format 4 under platform 3 encoding 1, or, for more characters than
/// that format's length can state, format 12 under platform 3 encoding 10, which ECMA-388 section
/// 9.1.7.5's Table 9–8 prefers (ADR 10412).
fn cmap(characters: &[(u16, u16)]) -> Vec<u8> {
    let (encoding, subtable) = if characters.len() <= MOST_IN_FORMAT_4 {
        (1, format_4(characters))
    } else {
        (10, format_12(characters))
    };
    let mut out = Vec::new();
    out.extend_from_slice(&be16(0)); // version
    out.extend_from_slice(&be16(1)); // numTables
    out.extend_from_slice(&be16(3));
    out.extend_from_slice(&be16(encoding));
    out.extend_from_slice(&12_u32.to_be_bytes());
    out.extend_from_slice(&subtable);
    out
}

/// A format 12 subtable: a group for each run of characters whose glyphs run beside them. Its
/// length and counts are 32 bits wide, past anything a font's 65 535 glyphs need.
fn format_12(characters: &[(u16, u16)]) -> Vec<u8> {
    let runs: Vec<&[(u16, u16)]> = characters
        .chunk_by(|(code, glyph), (next, beside)| {
            code.checked_add(1) == Some(*next) && glyph.checked_add(1) == Some(*beside)
        })
        .collect();
    let mut groups = Vec::new();
    for run in &runs {
        if let ([(first, glyph), ..], [.., (last, _)]) = (*run, *run) {
            for value in [first, last, glyph] {
                groups.extend_from_slice(&u32::from(*value).to_be_bytes());
            }
        }
    }
    let field = |value: usize| u32::try_from(value).unwrap_or(u32::MAX).to_be_bytes();
    let mut subtable = Vec::new();
    subtable.extend_from_slice(&be16(12));
    subtable.extend_from_slice(&be16(0)); // reserved
    subtable.extend_from_slice(&field(groups.len().saturating_add(16)));
    subtable.extend_from_slice(&0_u32.to_be_bytes()); // language
    subtable.extend_from_slice(&field(runs.len()));
    subtable.extend_from_slice(&groups);
    subtable
}

/// A format 4 subtable of at most [`MOST_IN_FORMAT_4`] characters: a segment per character, each an
/// `idDelta` to its glyph, and the closing 0xFFFF segment the format requires.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "sizes and offsets of a font this module lays out: at most 65 535 glyphs whose \
              charstrings are bounded by `carried`'s points, far inside usize, u16 and i64"
)]
fn format_4(characters: &[(u16, u16)]) -> Vec<u8> {
    let segments = characters.len() + 1;
    let mut power = 1_usize;
    let mut selector = 0_u16;
    while power * 2 <= segments {
        power *= 2;
        selector += 1;
    }
    let mut ends = Vec::new();
    let mut starts = Vec::new();
    let mut deltas = Vec::new();
    for (code, glyph) in characters {
        ends.extend_from_slice(&be16(*code));
        starts.extend_from_slice(&be16(*code));
        deltas.extend_from_slice(&be16(glyph.wrapping_sub(*code)));
    }
    ends.extend_from_slice(&be16(0xFFFF));
    starts.extend_from_slice(&be16(0xFFFF));
    deltas.extend_from_slice(&be16(1));
    let mut subtable = Vec::new();
    subtable.extend_from_slice(&be16(4));
    let length = 16 + segments * 8;
    subtable.extend_from_slice(&length16(length));
    subtable.extend_from_slice(&be16(0)); // language
    subtable.extend_from_slice(&length16(segments * 2));
    subtable.extend_from_slice(&length16(power * 2));
    subtable.extend_from_slice(&be16(selector));
    subtable.extend_from_slice(&length16(segments * 2 - power * 2));
    subtable.extend_from_slice(&ends);
    subtable.extend_from_slice(&be16(0)); // reservedPad
    subtable.extend_from_slice(&starts);
    subtable.extend_from_slice(&deltas);
    subtable.extend_from_slice(&vec![0; segments * 2]); // idRangeOffsets
    subtable
}

/// `name`, format 0: family, subfamily, unique, full and PostScript names, Windows platform,
/// Unicode BMP, US English, in UTF-16BE.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "sizes and offsets of a font this module lays out: at most 65 535 glyphs whose \
              charstrings are bounded by `carried`'s points, far inside usize, u16 and i64"
)]
fn name_table(name: &str) -> Vec<u8> {
    let strings: [(u16, String); 5] = [
        (1, name.to_owned()),
        (2, "Regular".to_owned()),
        (3, name.to_owned()),
        (4, name.to_owned()),
        (6, name.to_owned()),
    ];
    let encoded: Vec<(u16, Vec<u8>)> = strings
        .iter()
        .map(|(id, text)| {
            (
                *id,
                text.encode_utf16().flat_map(u16::to_be_bytes).collect(),
            )
        })
        .collect();
    let mut out = Vec::new();
    out.extend_from_slice(&be16(0));
    out.extend_from_slice(&length16(encoded.len()));
    out.extend_from_slice(&length16(6 + 12 * encoded.len()));
    let mut offset = 0_usize;
    for (id, data) in &encoded {
        out.extend_from_slice(&be16(3));
        out.extend_from_slice(&be16(1));
        out.extend_from_slice(&be16(0x0409));
        out.extend_from_slice(&be16(*id));
        out.extend_from_slice(&length16(data.len()));
        out.extend_from_slice(&length16(offset));
        offset += data.len();
    }
    for (_, data) in &encoded {
        out.extend_from_slice(data);
    }
    out
}

/// `post`, version 3.0: no glyph names, which the `CFF ` table's charset carries.
fn post() -> Vec<u8> {
    let mut out = Vec::with_capacity(32);
    out.extend_from_slice(&0x0003_0000_u32.to_be_bytes());
    out.extend_from_slice(&[0; 28]);
    out
}

/// A CFF INDEX (Technical Note 5176 section 5): a count, an offset size, the offsets from 1, and
/// the data. An empty INDEX is its count alone.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "sizes and offsets of a font this module lays out: at most 65 535 glyphs whose \
              charstrings are bounded by `carried`'s points, far inside usize, u16 and i64"
)]
fn index(items: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&length16(items.len()));
    if items.is_empty() {
        return out;
    }
    let total: usize = items.iter().map(Vec::len).sum::<usize>() + 1;
    let size: usize = match total {
        0..=0xFF => 1,
        0x100..=0xFFFF => 2,
        0x1_0000..=0xFF_FFFF => 3,
        _ => 4,
    };
    out.push(u8::try_from(size).unwrap_or(4));
    let mut offset = 1_usize;
    let push = |out: &mut Vec<u8>, value: usize| {
        let bytes = u32::try_from(value).unwrap_or(u32::MAX).to_be_bytes();
        out.extend_from_slice(&bytes[4 - size..]);
    };
    push(&mut out, offset);
    for item in items {
        offset += item.len();
        push(&mut out, offset);
    }
    for item in items {
        out.extend_from_slice(item);
    }
    out
}

/// A DICT integer in its five-byte form (operator 29), so that an offset's size does not depend
/// on its value and the layout is computed once.
fn dict_int(value: usize) -> [u8; 5] {
    let [a, b, c, d] = i32::try_from(value).unwrap_or(i32::MAX).to_be_bytes();
    [29, a, b, c, d]
}

/// The Top DICT's `FontMatrix` (operator 12 7) for `units` per em: `[1/units 0 0 1/units 0 0]`.
///
/// Technical Note 5176 section 9 gives `FontMatrix` the default `[0.001 0 0 0.001 0 0]`, a
/// glyph space of 1 000 units to the em; left out, the `CFF ` table would state 1 000 units while
/// the `head` table states `units`, and which of the two a consumer scales by is then its choice.
/// Stated, both tables say the same (ADR 4550). `units` is a power of two, so its reciprocal is
/// exact in binary and its shortest decimal reads back to the same value.
fn font_matrix(units: u32) -> Vec<u8> {
    let scale = dict_real(1.0 / f64::from(units));
    let zero = 139_u8; // the one-byte integer 0
    let mut out = Vec::new();
    out.extend_from_slice(&scale);
    out.extend_from_slice(&[zero, zero]);
    out.extend_from_slice(&scale);
    out.extend_from_slice(&[zero, zero, 12, 7]);
    out
}

/// A DICT real number (Technical Note 5176 section 4, Table 5): byte 30, then the value's
/// shortest decimal in nibbles — a digit, `a` for the point, `b` for an exponent, `c` for a
/// negative exponent, `e` for the minus sign — ended by `f`, and padded with `f` to a whole byte.
fn dict_real(value: f64) -> Vec<u8> {
    let text = format!("{value:e}");
    let mut nibbles: Vec<u8> = Vec::new();
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '0'..='9' => nibbles.extend(character.to_digit(10).and_then(|d| u8::try_from(d).ok())),
            '.' => nibbles.push(0xa),
            '-' => nibbles.push(0xe),
            'e' if characters.next_if_eq(&'-').is_some() => nibbles.push(0xc),
            'e' => nibbles.push(0xb),
            // `{:e}` of a finite value writes only the characters above.
            _ => {}
        }
    }
    nibbles.push(0xf);
    if nibbles.len() % 2 == 1 {
        nibbles.push(0xf);
    }
    let mut out = vec![30_u8];
    out.extend(
        nibbles
            .as_chunks::<2>()
            .0
            .iter()
            .map(|[high, low]| (high << 4) | low),
    );
    out
}

/// The `CFF ` table: header, Name INDEX, Top DICT INDEX, String INDEX (the glyph names `g1`
/// onwards, from SID 391), an empty Global Subr INDEX, a format 2 charset of one range, the
/// `CharStrings` INDEX and the Private DICT.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "sizes and offsets of a font this module lays out: at most 65 535 glyphs whose \
              charstrings are bounded by `carried`'s points, far inside usize, u16 and i64"
)]
fn cff(name: &str, glyphs: &[FontGlyph], units: u32) -> Vec<u8> {
    let mut charstrings = vec![vec![14_u8]]; // `.notdef`: `endchar`
    charstrings.extend(glyphs.iter().map(|glyph| charstring(&glyph.outline, units)));
    let strings: Vec<Vec<u8>> = (1..=glyphs.len())
        .map(|n| format!("g{n}").into_bytes())
        .collect();
    let names = index(&[name.as_bytes().to_vec()]);
    let strings = index(&strings);
    let global = index(&[]);
    let charset = {
        let mut out = vec![2_u8];
        out.extend_from_slice(&be16(391));
        out.extend_from_slice(&length16(glyphs.len().saturating_sub(1)));
        out
    };
    let charstrings = index(&charstrings);
    // `defaultWidthX` 0 and `nominalWidthX` 0: no charstring states a width.
    let private = vec![139_u8, 20, 139, 21];
    let matrix = font_matrix(units);
    // Top DICT: FontMatrix (12 7), charset (15), CharStrings (17), Private (18, size then
    // offset); its length is fixed by the five-byte integers, so the offsets after it are known
    // before it is written.
    let top_length = matrix.len() + 5 + 1 + 5 + 1 + 5 + 5 + 1;
    let top_index_length = index(&[vec![0; top_length]]).len();
    let header = [1_u8, 0, 4, 4];
    let charset_at = header.len() + names.len() + top_index_length + strings.len() + global.len();
    let charstrings_at = charset_at + charset.len();
    let private_at = charstrings_at + charstrings.len();
    let mut top = Vec::with_capacity(top_length);
    top.extend_from_slice(&matrix);
    top.extend_from_slice(&dict_int(charset_at));
    top.push(15);
    top.extend_from_slice(&dict_int(charstrings_at));
    top.push(17);
    top.extend_from_slice(&dict_int(private.len()));
    top.extend_from_slice(&dict_int(private_at));
    top.push(18);
    let mut out = Vec::new();
    out.extend_from_slice(&header);
    out.extend_from_slice(&names);
    out.extend_from_slice(&index(&[top]));
    out.extend_from_slice(&strings);
    out.extend_from_slice(&global);
    out.extend_from_slice(&charset);
    out.extend_from_slice(&charstrings);
    out.extend_from_slice(&private);
    out
}

/// A Type 2 number (Technical Note 5177 section 3.2): an integer in its shortest form where the
/// value is whole, else the 16.16 form after byte 255.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "sizes and offsets of a font this module lays out: at most 65 535 glyphs whose \
              charstrings are bounded by `carried`'s points, far inside usize, u16 and i64"
)]
fn number(out: &mut Vec<u8>, value: i64) {
    if value % 65_536 == 0 {
        let whole = value / 65_536;
        match whole {
            -107..=107 => out.push(u8::try_from(whole + 139).unwrap_or(139)),
            108..=1131 => {
                let rest = whole - 108;
                out.push(u8::try_from(rest / 256 + 247).unwrap_or(247));
                out.push(u8::try_from(rest % 256).unwrap_or(0));
            }
            -1131..=-108 => {
                let rest = -whole - 108;
                out.push(u8::try_from(rest / 256 + 251).unwrap_or(251));
                out.push(u8::try_from(rest % 256).unwrap_or(0));
            }
            _ => {
                out.push(28);
                out.extend_from_slice(&i16::try_from(whole).unwrap_or(0).to_be_bytes());
            }
        }
        return;
    }
    out.push(255);
    out.extend_from_slice(&i32::try_from(value).unwrap_or(0).to_be_bytes());
}

/// One [`carried`] outline as a Type 2 charstring.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "sizes and offsets of a font this module lays out: at most 65 535 glyphs whose \
              charstrings are bounded by `carried`'s points, far inside usize, u16 and i64"
)]
fn charstring(path: &Path, units: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut at = (0_i64, 0_i64);
    let point = |out: &mut Vec<u8>, p: Point, at: &mut (i64, i64)| {
        let next = (fixed(p.x, units), fixed(p.y, units));
        number(out, next.0 - at.0);
        number(out, next.1 - at.1);
        *at = next;
    };
    for command in path.commands() {
        match command {
            PathCommand::MoveTo(p) => {
                point(&mut out, *p, &mut at);
                out.push(21);
            }
            PathCommand::LineTo(p) => {
                point(&mut out, *p, &mut at);
                out.push(5);
            }
            PathCommand::CurveTo(a, b, c) => {
                for p in [a, b, c] {
                    point(&mut out, *p, &mut at);
                }
                out.push(8);
            }
            // Type 2 closes a subpath at the next `rmoveto` or at `endchar`.
            PathCommand::Close => {}
        }
    }
    out.push(14);
    out
}

/// ECMA-388 section 9.1.7.3's obfuscation, its own inverse: the first 32 bytes `XORed` with the
/// key's bytes "B37, B36, B35, B34, B33, B32, B31, B30, B20, B21, B10, B11, B00, B01, B02, and
/// B03, in that order and repeating the array once". `guid` holds the placeholders in the order the
/// part name spells them, B03 B02 B01 B00 B11 B10 B21 B20 B30 … B37, so the key is it reversed.
pub(crate) fn obfuscate(font: &mut [u8], guid: [u8; 16]) {
    let mut key = guid;
    key.reverse();
    for (byte, k) in font.iter_mut().take(32).zip(key.iter().cycle()) {
        *byte ^= k;
    }
}

/// The last segment of an obfuscated font's part name, section 9.1.7.3 step 2's
/// "B03B02B01B00-B11B10-B21B20-B30B31-B32B33B34B35B36B37.ext" with `.odttf`, the extension it
/// recommends.
pub(crate) fn part_segment(guid: [u8; 16]) -> String {
    let mut hex = String::with_capacity(32);
    for byte in guid {
        let _ = write!(hex, "{byte:02X}");
    }
    format!(
        "{}-{}-{}-{}-{}.odttf",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

/// The GUID a part name's last segment spells, in [`part_segment`]'s order (section 9.1.7.3's
/// consumer steps a and b).
#[expect(
    clippy::arithmetic_side_effects,
    reason = "sizes and offsets of a font this module lays out: at most 65 535 glyphs whose \
              charstrings are bounded by `carried`'s points, far inside usize, u16 and i64"
)]
pub(crate) fn guid_of(part: &str) -> Option<[u8; 16]> {
    let segment = part.rsplit('/').next()?;
    let stem = segment.split_once('.').map_or(segment, |(stem, _)| stem);
    let groups: Vec<&str> = stem.split('-').collect();
    if groups.iter().map(|group| group.len()).collect::<Vec<_>>() != [8, 4, 4, 4, 12] {
        return None;
    }
    let hex: String = groups.concat();
    let mut guid = [0_u8; 16];
    for (index, byte) in guid.iter_mut().enumerate() {
        *byte = u8::from_str_radix(hex.get(index * 2..index * 2 + 2)?, 16).ok()?;
    }
    Some(guid)
}

/// A font this module wrote, read back.
#[derive(Debug, Clone)]
pub(crate) struct ReadFont {
    /// Each glyph's outline in ems, glyph 0 first.
    pub outlines: Vec<Arc<Path>>,
}

/// Why a font part did not read as one this module writes.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("a font part is not one this writer makes: {0}")]
pub struct FontError(pub(crate) &'static str);

struct Bytes<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Bytes<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], FontError> {
        let end = self.at.checked_add(count).ok_or(FontError("a length"))?;
        let slice = self.data.get(self.at..end).ok_or(FontError("truncated"))?;
        self.at = end;
        Ok(slice)
    }

    fn u8(&mut self) -> Result<u8, FontError> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, FontError> {
        let bytes = self.take(2)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    fn u32(&mut self) -> Result<u32, FontError> {
        let bytes = self.take(4)?;
        Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// A CFF INDEX's items, at most `most` of them.
    fn index(&mut self, most: usize) -> Result<Vec<&'a [u8]>, FontError> {
        let count = usize::from(self.u16()?);
        if count == 0 {
            return Ok(Vec::new());
        }
        if count > most {
            return Err(FontError("an INDEX past the reader's limits"));
        }
        let size = usize::from(self.u8()?);
        if !(1..=4).contains(&size) {
            return Err(FontError("an INDEX offset size"));
        }
        let mut offsets = Vec::with_capacity(count + 1);
        for _ in 0..=count {
            let bytes = self.take(size)?;
            offsets.push(
                bytes
                    .iter()
                    .fold(0_usize, |v, b| (v << 8) | usize::from(*b)),
            );
        }
        let base = self.at.checked_sub(1).ok_or(FontError("an INDEX"))?;
        let at = |offset: usize| base.checked_add(offset).ok_or(FontError("an INDEX offset"));
        let mut items = Vec::with_capacity(count);
        for pair in offsets.windows(2) {
            let (start, end) = (at(pair[0])?, at(pair[1])?);
            items.push(
                self.data
                    .get(start..end)
                    .ok_or(FontError("an INDEX item"))?,
            );
        }
        self.at = at(offsets.last().copied().unwrap_or(1))?;
        Ok(items)
    }
}

/// Reads a de-obfuscated font this module wrote: the `head` table's units per em and the `CFF `
/// table's charstrings, in this module's subset of Type 2 (`rmoveto`, `rlineto`, `rrcurveto`,
/// `endchar` and numbers) and of CFF (the layout [`build`] writes), refusing anything else. At most
/// `most_points` points over all its glyphs.
pub(crate) fn read(data: &[u8], most_points: usize) -> Result<ReadFont, FontError> {
    let mut bytes = Bytes { data, at: 0 };
    if bytes.take(4)? != b"OTTO" {
        return Err(FontError("not an OpenType font with CFF outlines"));
    }
    let count = bytes.u16()?;
    bytes.take(6)?;
    let mut cff_table = None;
    let mut units = None;
    let mut fs_type = None;
    for _ in 0..count {
        let tag = bytes.take(4)?;
        bytes.u32()?;
        // A `u32` fails to be a `usize` only on a target narrower than 32 bits; the field is
        // the whole of what there is to say.
        let offset = usize::try_from(bytes.u32()?).map_err(|_| FontError("an offset"))?;
        let length = usize::try_from(bytes.u32()?).map_err(|_| FontError("a length"))?;
        let table = data
            .get(offset..offset.checked_add(length).ok_or(FontError("a length"))?)
            .ok_or(FontError("a table past the file"))?;
        match tag {
            b"CFF " => cff_table = Some(table),
            b"head" => {
                let mut head = Bytes {
                    data: table,
                    at: 18,
                };
                units = Some(head.u16()?);
            }
            b"OS/2" => {
                let mut os2 = Bytes { data: table, at: 8 };
                fs_type = Some(os2.u16()?);
            }
            _ => {}
        }
    }
    if fs_type != Some(FS_TYPE) {
        return Err(FontError(
            "an fsType other than Editable embedding, whose CFF glyphs Windows prints",
        ));
    }
    let units = units.ok_or(FontError("no head table"))?;
    if !units.is_power_of_two() || !(16..=16_384).contains(&units) {
        return Err(FontError("units per em that this writer does not choose"));
    }
    let cff = cff_table.ok_or(FontError("no CFF table"))?;
    let mut table = Bytes { data: cff, at: 0 };
    if table.take(4)? != [1, 0, 4, 4] {
        return Err(FontError("a CFF header"));
    }
    table.index(1)?;
    let top = table.index(1)?;
    let top = top.first().ok_or(FontError("no Top DICT"))?;
    let charstrings_at = top_dict_charstrings(top, units)?;
    let mut at = Bytes {
        data: cff,
        at: charstrings_at,
    };
    let charstrings = at.index(MOST_GLYPHS)?;
    let mut budget = most_points;
    let outlines = charstrings
        .iter()
        .map(|program| outline(program, units, &mut budget).map(Arc::new))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ReadFont { outlines })
}

/// The `CharStrings` offset (operator 17) of the Top DICT [`build`] writes, whose `FontMatrix`
/// must be [`font_matrix`]'s for the `head` table's `units`: a `CFF ` table that states another
/// glyph space than the `head` table is refused (ADR 4550).
fn top_dict_charstrings(dict: &[u8], units: u16) -> Result<usize, FontError> {
    let expected = font_matrix(u32::from(units));
    let mut operands: Vec<i32> = Vec::new();
    let mut at = Bytes { data: dict, at: 0 };
    if at.take(expected.len()).ok() != Some(expected.as_slice()) {
        return Err(FontError(
            "a FontMatrix other than the head table's units per em",
        ));
    }
    while at.at < dict.len() {
        match at.u8()? {
            29 => {
                let bytes = at.take(4)?;
                operands.push(i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]));
            }
            17 => {
                let offset = operands.pop().ok_or(FontError("a CharStrings offset"))?;
                // An `i32` fails to be a `usize` only where it is negative, which no offset is.
                return usize::try_from(offset).map_err(|_| FontError("a CharStrings offset"));
            }
            15 | 18 => operands.clear(),
            _ => return Err(FontError("a Top DICT entry this writer does not write")),
        }
    }
    Err(FontError("no CharStrings offset"))
}

/// One charstring back into an outline in ems: every subpath closed, as Type 2 closes it.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "each operand is decoded from one, two or four bytes, so is within ±2^31 times \
              2^16; the sums of operands are checked"
)]
fn outline(program: &[u8], units: u16, budget: &mut usize) -> Result<Path, FontError> {
    let scale = 65_536.0 * f64::from(units);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "a fixed-point value of at most 2³⁷ over a power of two: exact in f64, and the \
                  f32 the writer read it from"
    )]
    let to_point =
        |(x, y): (i64, i64)| Point::new((x as f64 / scale) as f32, (y as f64 / scale) as f32);
    let mut path = Path::new();
    let mut stack: Vec<i64> = Vec::new();
    let mut at = (0_i64, 0_i64);
    let mut open = false;
    let mut bytes = Bytes {
        data: program,
        at: 0,
    };
    loop {
        let byte = bytes.u8()?;
        match byte {
            32..=246 => stack.push((i64::from(byte) - 139) * 65_536),
            247..=250 => {
                let next = i64::from(bytes.u8()?);
                stack.push(((i64::from(byte) - 247) * 256 + next + 108) * 65_536);
            }
            251..=254 => {
                let next = i64::from(bytes.u8()?);
                stack.push((-(i64::from(byte) - 251) * 256 - next - 108) * 65_536);
            }
            28 => {
                let value = bytes.take(2)?;
                stack.push(i64::from(i16::from_be_bytes([value[0], value[1]])) * 65_536);
            }
            255 => {
                let value = bytes.take(4)?;
                stack.push(i64::from(i32::from_be_bytes([
                    value[0], value[1], value[2], value[3],
                ])));
            }
            21 | 5 | 8 | 14 => {
                let wanted = match byte {
                    21 | 5 => 2,
                    8 => 6,
                    _ => 0,
                };
                if stack.len() != wanted {
                    return Err(FontError("an operator with the wrong number of operands"));
                }
                if byte == 21 || byte == 14 {
                    if open {
                        path.push(PathCommand::Close);
                    }
                    open = byte == 21;
                } else if !open {
                    return Err(FontError("a segment before any rmoveto"));
                }
                let mut points = Vec::with_capacity(3);
                for pair in stack.chunks(2) {
                    at = (
                        at.0.checked_add(pair[0]).ok_or(FontError("a coordinate"))?,
                        at.1.checked_add(pair[1]).ok_or(FontError("a coordinate"))?,
                    );
                    points.push(to_point(at));
                }
                *budget = budget
                    .checked_sub(points.len())
                    .ok_or(FontError("a font past the reader's limits"))?;
                stack.clear();
                match (byte, points.as_slice()) {
                    (21, [p]) => path.push(PathCommand::MoveTo(*p)),
                    (5, [p]) => path.push(PathCommand::LineTo(*p)),
                    (8, [a, b, c]) => path.push(PathCommand::CurveTo(*a, *b, *c)),
                    _ => {}
                }
                if byte == 14 {
                    return if bytes.at == program.len() {
                        Ok(path)
                    } else {
                        Err(FontError("bytes after endchar"))
                    };
                }
            }
            _ => {
                return Err(FontError(
                    "a charstring operator this writer does not write",
                ));
            }
        }
        if stack.len() > 48 {
            return Err(FontError("a charstring stack past Type 2's 48"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x0: f32, y0: f32, side: f32) -> Path {
        let mut path = Path::new();
        path.push(PathCommand::MoveTo(Point::new(x0, y0)));
        path.push(PathCommand::LineTo(Point::new(x0 + side, y0)));
        path.push(PathCommand::CurveTo(
            Point::new(x0 + side, y0 + side / 3.0),
            Point::new(x0 + side * 0.7, y0 + side),
            Point::new(x0 + side * 0.123_456_7, y0 + side),
        ));
        path.push(PathCommand::Close);
        path
    }

    /// The point of the module: what is written reads back point for point, closes and all.
    #[test]
    fn an_outline_crosses_the_font_bit_for_bit() {
        let glyphs = vec![
            FontGlyph {
                outline: Arc::new(square(0.031_25, -0.2, 0.6)),
                advance: 0.611,
                character: Some('a'),
            },
            FontGlyph {
                outline: Arc::new({
                    let mut path = square(0.1, 0.1, 0.3);
                    path.extend(square(0.5, 0.0, 0.123_4).commands());
                    path
                }),
                advance: 0.5,
                character: None,
            },
        ];
        let font = build("PrintFont1", &glyphs);
        let read = read(&font, 1000).expect("the font reads back");
        assert_eq!(read.outlines.len(), 3);
        assert_eq!(read.outlines[0].commands(), &[]);
        for (glyph, back) in glyphs.iter().zip(&read.outlines[1..]) {
            assert_eq!(glyph.outline.commands(), back.commands());
        }
    }

    /// The OpenType checksum rule: the whole font sums to 0xB1B0AFBA once `head` is adjusted.
    #[test]
    fn the_font_checksums_to_the_magic_number() {
        let glyphs = vec![FontGlyph {
            outline: Arc::new(square(0.0, 0.0, 0.5)),
            advance: 0.5,
            character: Some('x'),
        }];
        let font = build("PrintFont1", &glyphs);
        assert_eq!(checksum(&font), 0xB1B0_AFBA);
    }

    /// The font states Editable embedding, and the reader refuses one stating Preview & Print,
    /// whose CFF glyphs Windows' XPS-to-PDF conversion drops (ADR 4551).
    #[test]
    fn a_font_states_editable_embedding_and_preview_and_print_is_refused() {
        let glyphs = vec![FontGlyph {
            outline: Arc::new(square(0.0, 0.0, 0.5)),
            advance: 0.5,
            character: Some('x'),
        }];
        let mut font = build("PrintFont1", &glyphs);
        let count = usize::from(u16::from_be_bytes([font[4], font[5]]));
        let os2 = (0..count)
            .map(|table| 12 + 16 * table)
            .find(|at| &font[*at..*at + 4] == b"OS/2")
            .map(|at| {
                u32::from_be_bytes([font[at + 8], font[at + 9], font[at + 10], font[at + 11]])
            })
            .and_then(|offset| usize::try_from(offset).ok())
            .expect("the font has an OS/2 table");
        assert_eq!(font[os2 + 8..os2 + 10], FS_TYPE.to_be_bytes());
        assert!(read(&font, 1000).is_ok());
        font[os2 + 8..os2 + 10].copy_from_slice(&0x0004_u16.to_be_bytes());
        assert_eq!(
            read(&font, 1000).err(),
            Some(FontError(
                "an fsType other than Editable embedding, whose CFF glyphs Windows prints"
            ))
        );
    }

    /// Technical Note 5176 section 4's real numbers: 2⁻¹⁴ is `6.103515625e-5`, nibble for
    /// nibble, and the `FontMatrix` states it twice beside four integer zeros.
    #[test]
    fn the_font_matrix_states_the_head_tables_units() {
        assert_eq!(
            dict_real(1.0 / 16_384.0),
            [30, 0x6a, 0x10, 0x35, 0x15, 0x62, 0x5c, 0x5f]
        );
        assert_eq!(dict_real(0.0625), [30, 0x6a, 0x25, 0xc2, 0xff]);
        assert_eq!(dict_real(-1.5), [30, 0xe1, 0xa5, 0xb0, 0xff]);
        let matrix = font_matrix(16);
        assert_eq!(matrix[..5], [30, 0x6a, 0x25, 0xc2, 0xff]);
        assert_eq!(matrix[5..7], [139, 139]);
        assert_eq!(matrix[12..], [139, 139, 12, 7]);
    }

    /// A `CFF ` table whose glyph space is not the `head` table's is refused: the Top DICT
    /// [`build`] wrote, with its `FontMatrix` removed, states Technical Note 5176's default of
    /// 1 000 units while `head` states another power of two.
    #[test]
    fn a_font_matrix_other_than_the_units_per_em_is_refused() {
        let units = 1024;
        let mut dict = font_matrix(units);
        dict.extend_from_slice(&dict_int(0));
        dict.push(17);
        assert_eq!(top_dict_charstrings(&dict, 1024), Ok(0));
        assert_eq!(
            top_dict_charstrings(&dict, 2048),
            Err(FontError(
                "a FontMatrix other than the head table's units per em"
            ))
        );
        let without = &dict[font_matrix(units).len()..];
        assert!(top_dict_charstrings(without, 1024).is_err());
    }

    /// Section 9.1.7.3: obfuscating twice is the identity, and the name spells the GUID back.
    #[test]
    fn obfuscation_is_its_own_inverse_and_the_name_holds_the_key() {
        let guid: [u8; 16] = core::array::from_fn(|i| u8::try_from(i * 17).unwrap_or(0));
        let name = part_segment(guid);
        assert_eq!(name, "00112233-4455-6677-8899-AABBCCDDEEFF.odttf");
        assert_eq!(guid_of(&format!("/Resources/{name}")), Some(guid));
        let original: Vec<u8> = (0..40).collect();
        let mut font = original.clone();
        obfuscate(&mut font, guid);
        assert_eq!(font[0], 0xFF, "the key starts at B37, the name's last byte");
        assert_eq!(font[16], 16 ^ 0xFF, "and repeats once");
        assert_eq!(font[32..], original[32..], "past 32 bytes nothing changes");
        obfuscate(&mut font, guid);
        assert_eq!(font, original);
    }

    /// An open subpath would come back closed, so it is not carried.
    #[test]
    fn an_open_subpath_is_not_carried() {
        let mut path = Path::new();
        path.push(PathCommand::MoveTo(Point::new(0.0, 0.0)));
        path.push(PathCommand::LineTo(Point::new(1.0, 0.0)));
        assert!(!carried(&path));
        assert!(carried(&square(0.0, 0.0, 1.0)));
        assert!(!carried(&square(0.0, 0.0, 2000.0)));
    }

    /// The one `cmap` subtable's encoding and bytes, from a table [`cmap`] wrote.
    fn subtable(table: &[u8]) -> (u16, &[u8]) {
        assert_eq!(table[..6], [0, 0, 0, 1, 0, 3], "one table, for Windows");
        assert_eq!(table[8..12], 12_u32.to_be_bytes());
        (u16::from_be_bytes([table[6], table[7]]), &table[12..])
    }

    /// Review 3174's H21: past what format 4's 16-bit length can state, the subtable is format 12
    /// and states its own length, and each character still reaches its glyph.
    #[test]
    fn a_character_map_states_its_true_length_however_many_characters_it_holds() {
        // Every other glyph beside its character, so that runs of one and of two are both written.
        let characters: Vec<(u16, u16)> =
            (0..9000_u16).map(|n| (0x4E00 + n + n / 2, n + 1)).collect();
        let most = &characters[..MOST_IN_FORMAT_4];
        let table = cmap(most);
        let (encoding, at_most) = subtable(&table);
        assert_eq!((encoding, &at_most[..2]), (1, &[0, 4][..]));
        assert_eq!(
            usize::from(u16::from_be_bytes([at_most[2], at_most[3]])),
            at_most.len()
        );
        for past in [MOST_IN_FORMAT_4 + 1, characters.len()] {
            let table = cmap(&characters[..past]);
            let (encoding, bytes) = subtable(&table);
            assert_eq!((encoding, &bytes[..4]), (10, &[0, 12, 0, 0][..]));
            let words: Vec<usize> = bytes[4..]
                .as_chunks::<4>()
                .0
                .iter()
                .map(|word| usize::try_from(u32::from_be_bytes(*word)).expect("a u32"))
                .collect();
            assert_eq!(words[0], bytes.len(), "the length the subtable states");
            let (groups, rest) = words[3..].as_chunks::<3>();
            assert_eq!((words[2], rest.len()), (groups.len(), 0));
            let mapped: Vec<(usize, usize)> = groups
                .iter()
                .flat_map(|[first, last, glyph]| (*first..=*last).zip(*glyph..))
                .collect();
            let expected: Vec<(usize, usize)> = characters[..past]
                .iter()
                .map(|(code, glyph)| (usize::from(*code), usize::from(*glyph)))
                .collect();
            assert_eq!(mapped, expected);
        }
    }
}
