//! An embedded TrueType or OpenType program judged against the sfnt format's own texts.
//!
//! ISO 32000-2 §9.9's Table 124 holds a `/FontFile2` program to the TrueType Reference Manual and a
//! `/FontFile3` `OpenType` program to ISO/IEC 14496-22; ISO 19005-2 section 6.2.11.2 and ISO 19005-4
//! section 6.2.10.2 hold a conforming file to both. ISO/IEC 14496-22 is not on this disk, and the
//! OpenType specification 1.9.1 stands for it until it is, by the owner's leave (`doc/questions/A2310`);
//! the Manual's chapter 6 and the OpenType pages were read on their publishers' sites
//! (`doc/third-party-data.md`). Neither grants copying, so each rule below is paraphrased under the
//! page that states it (ADR 7429). The drawing readers take what a glyph needs and repair what they
//! can; this module reads the whole program and names each place it departs from the texts.
//!
//! # Where the two texts differ, a program either admits is admitted
//!
//! §9.6.3 has a TrueType font dictionary support both formats and its NOTE 1 calls OpenType an
//! extension of TrueType, so a rule is judged here only where both texts state it, and a value
//! either text admits is admitted: the scaler types `0x00010000`, `true`, `typ1` and `OTTO`;
//! `unitsPerEm` from 16 (OpenType's floor, the Manual's is 64) to 16 384; bit 6 of a simple
//! glyph's flags (the Manual's reserved bit, OpenType's overlap flag).
//!
//! # What is judged, by the page that states it
//!
//! - **The font directory** (Manual, *Font files*; OpenType, *OpenType font file*): the offset
//!   subtable and the table directory inside the program; a scaler type the texts name;
//!   `searchRange`, `entrySelector` and `rangeShift` as both derive them from the table count;
//!   records in ascending order of tag, each table its own record; every table inside the program
//!   and starting on a four-byte boundary; the padding up to the next boundary zero; each table's
//!   checksum the sum of its 32-bit words, `head`'s with `checkSumAdjustment` taken as zero; and
//!   `checkSumAdjustment` itself as 0xB1B0AFBA less the whole program's sum with that field zero.
//! - **`head`**: its 54 bytes, version 1.0, the magic number, `unitsPerEm` in range,
//!   `indexToLocFormat` 0 or 1, `glyphDataFormat` 0.
//! - **`maxp`**: version 1.0 in its 32 bytes for a program with `glyf`, version 0.5 in its six for one
//!   with `CFF `.
//! - **`hhea`** and **`hmtx`**: `hhea`'s 36 bytes, version 1.0 and `metricDataFormat` 0;
//!   `numberOfHMetrics` at least one and at most the glyph count, since the left side bearings that
//!   follow number the difference; `hmtx` long enough for both arrays; neither without the other.
//! - **`loca`** and **`glyf`**: one offset more than there are glyphs, in the format `head` names,
//!   ascending and inside `glyf`; each glyph description read whole inside its range — a simple
//!   glyph's contour ends increasing, its instructions, flags with bit 7 clear and no repeat past the
//!   last point, and its coordinates, where a glyph without contours may end at its header, as
//!   OpenType's page asks nothing past it and the Manual's nothing at all (ADR 8077); a composite's components with flag bit 4 clear, each naming a
//!   glyph the program holds, their arguments, scales and instructions — and no composite reaching
//!   itself through its components.
//! - **`cmap`**: version 0; encoding records inside the table, in ascending order of platform and
//!   then encoding; each subtable inside the table, of a format the texts define (0, 2, 4, 6, 8,
//!   10, 12, 13 or 14) and long enough for its own structure; format 4's segment count, its three
//!   search fields as derived, its segments ending in ascending order with the last at 0xFFFF, each
//!   starting no later than it ends, `reservedPad` zero and every `idRangeOffset` landing inside the
//!   subtable; format 2's sub-headers inside it; formats 8, 12 and 13's groups in ascending order,
//!   each starting no later than it ends and before the next; format 14 only under platform 0
//!   encoding 5, its records in ascending order of selector and their ranges and mappings in
//!   ascending order, inside the subtable.
//!
//! # What is not, and why
//!
//! - **The TrueType instructions** (`fpgm`, `prep` and each glyph's): only an interpreter of the
//!   instruction set judges them, and this tree has none. `cvt ` is read by nothing but them.
//! - **Every other table** (`name`, `post`, `OS/2`, the layout tables, the bitmap and colour
//!   tables): §9.9 asks a PDF program only for the tables its Table 124 rows name, and a reader of
//!   each is a page of the specification apiece. An `OpenType` program's `CFF ` table is Technical
//!   Note #5176's and #5177's, which `crate::cff::conformance` judges; [`Judged::cff`] says where it
//!   is.
//! - **The rules one text states and the other does not**: the Manual's two glyphs at least with an
//!   outline at glyph 0 (OpenType's `loca` page has glyph 0 without an outline), OpenType's tag bytes
//!   in the printable range, its third sort key (the language), its composite flag bits 13 to 15
//!   and its reserved `hhea` fields (the Manual says they *should* be zero).
//! - **Values derived from the outlines** (`head`'s and each glyph's bounding box, `hhea`'s extremes,
//!   `maxp`'s maxima): the texts derive them, and a reader that compared them would be a rasterizer's
//!   check, not the format's; and the `should`s.
//!
//! # A budget
//!
//! Every 32-bit word summed, point read, component, encoding record, segment, group and range costs
//! one, and [`BUDGET`] bounds a program; a program that reaches it is [`Reach::PastBudget`], named
//! as not judged and never refused, as ADR 6439 asks (ADR 7429 measures the number). Records may
//! claim the same bytes over and over, and each claim is spent, so the budget bounds those as it
//! bounds a program's size; whether another table covers a table's padding is one search of the
//! records sorted by where they start.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::Range;

use crate::sfnt::{Coverage, be16, be32};

/// The work one program may cost before it is named as not judged.
///
/// The census over this disk's corpora (ADR 7429) found its most demanding program far below it;
/// the number is ADR 7317's, so the three format judges stop at the same scale of work.
pub const BUDGET: u64 = 50_000_000;

/// The most departures one program records; past it they are counted.
pub const MOST_DEPARTURES: usize = 64;

/// A glyph description's header: `numberOfContours` and the bounding box (both `glyf` pages).
const GLYPH_HEADER: usize = 10;

/// `checkSumAdjustment`'s offset inside `head`.
const CHECKSUM_ADJUSTMENT: usize = 8;
/// The number `checkSumAdjustment` is computed from.
const CHECKSUM_MAGIC: u32 = 0xB1B0_AFBA;
/// `head`'s `magicNumber`.
const MAGIC_NUMBER: u32 = 0x5F0F_3CF5;
/// Version 1.0 of `head`, `hhea` and `maxp`.
const VERSION_1: u32 = 0x0001_0000;
/// Version 0.5 of `maxp`.
const VERSION_HALF: u32 = 0x0000_5000;
/// The scaler types the two texts name between them.
const SCALER_TYPES: [u32; 4] = [0x0001_0000, 0x7472_7565, 0x7479_7031, 0x4F54_544F];

/// What judging one program found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judged {
    /// The departures, in the order the reading reaches them, at most [`MOST_DEPARTURES`].
    pub departures: Vec<Departure>,
    /// How many more departures were found past [`MOST_DEPARTURES`].
    pub beyond: usize,
    /// How far the judgement reached.
    pub reach: Reach,
    /// The work spent, which [`BUDGET`] bounds.
    pub work: u64,
    /// The bytes of the program's `CFF ` table, where its directory names one inside the program.
    pub cff: Option<Range<usize>>,
}

impl Judged {
    /// Whether the program was read whole and departs nowhere this module looks.
    #[must_use]
    pub fn conforms(&self) -> bool {
        self.departures.is_empty() && matches!(self.reach, Reach::Whole { .. })
    }

    /// Every departure found, the counted ones included.
    #[must_use]
    pub fn count(&self) -> usize {
        self.departures.len().saturating_add(self.beyond)
    }

    fn record(&mut self, table: Option<[u8; 4]>, at: usize, fault: Fault) {
        if self.departures.len() < MOST_DEPARTURES {
            self.departures.push(Departure { table, at, fault });
        } else {
            self.beyond = self.beyond.saturating_add(1);
        }
    }
}

/// How far a program was judged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Every table this module reads was read whole.
    Whole {
        /// How many glyph descriptions `glyf` held, and were read.
        glyphs: usize,
    },
    /// The work reached [`BUDGET`] first: what follows is not judged, and what was found stands.
    PastBudget,
}

/// One place the program departs from the texts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Departure {
    /// The table it is in; `None` for the font directory.
    pub table: Option<[u8; 4]>,
    /// The byte of the program where the departing field or record is.
    pub at: usize,
    /// What departs.
    pub fault: Fault,
}

impl fmt::Display for Departure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.table {
            Some(tag) => write!(f, "the '{}' table ", tag_text(tag))?,
            None => write!(f, "the font directory ")?,
        }
        write!(
            f,
            "{} at byte {} ({})",
            self.fault,
            self.at,
            self.citation()
        )
    }
}

impl Departure {
    /// Where the rule a departure breaks is stated.
    #[must_use]
    pub fn citation(&self) -> String {
        let page = match self.table {
            None => "the font directory (the TrueType Reference Manual's chapter 6, Font files; \
                     the OpenType specification's OpenType font file)"
                .to_owned(),
            Some(tag) => format!(
                "the '{}' table's page of the TrueType Reference Manual's chapter 6 and of the \
                 OpenType specification",
                tag_text(tag)
            ),
        };
        if matches!(
            self.fault,
            Fault::Checksum { .. } | Fault::ChecksumAdjustment { .. }
        ) {
            "the font directory's checksums (the TrueType Reference Manual's chapter 6, Font \
             files; the OpenType specification's OpenType font file, Calculating checksums)"
                .to_owned()
        } else {
            page
        }
    }
}

/// What departs from the texts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// The program ends inside the offset subtable or the table directory.
    DirectoryCut,
    /// A scaler type neither text names.
    ScalerType(u32),
    /// `searchRange`, `entrySelector` and `rangeShift` not as the table count derives them.
    SearchFields {
        /// The three fields as stated.
        stated: [u16; 3],
        /// The three as the count derives them.
        derived: [u32; 3],
    },
    /// A record whose tag does not come after the one before it.
    TagOrder,
    /// A table that ends past the end of the program.
    TableOutside,
    /// A table that does not start on a four-byte boundary.
    TableUnaligned,
    /// Padding after a table, before the next four-byte boundary, that is not zero.
    PaddingNotZero,
    /// A table's checksum that is not the sum of its words.
    Checksum {
        /// The checksum the directory states.
        stated: u32,
        /// The sum of the table's words.
        computed: u32,
    },
    /// `head`'s `checkSumAdjustment` that is not 0xB1B0AFBA less the program's sum.
    ChecksumAdjustment {
        /// The value stated.
        stated: u32,
        /// The value the program's sum gives.
        computed: u32,
    },
    /// A table shorter than its fields.
    TableShort {
        /// Its length.
        length: usize,
        /// The length its fields take.
        needs: usize,
    },
    /// A version the table's page does not define.
    Version(u32),
    /// `head`'s `magicNumber` not 0x5F0F3CF5.
    MagicNumber(u32),
    /// `unitsPerEm` outside 16 to 16 384.
    UnitsPerEm(u16),
    /// `indexToLocFormat` neither 0 nor 1.
    IndexToLocFormat(u16),
    /// `glyphDataFormat` not 0.
    GlyphDataFormat(u16),
    /// A `maxp` version other than the one the program's outlines take.
    MaxpForOutlines(u32),
    /// `metricDataFormat` not 0.
    MetricDataFormat(u16),
    /// `numberOfHMetrics` 0, or more than the glyph count.
    HorizontalMetricsCount {
        /// The count stated.
        stated: u16,
        /// The glyph count.
        glyphs: u16,
    },
    /// A table that is read through another that the program does not carry.
    Without([u8; 4]),
    /// A `loca` offset below the one before it.
    LocaDescending(usize),
    /// A `loca` offset past the end of `glyf`.
    LocaPastGlyf(usize),
    /// A glyph description that departs.
    Glyph {
        /// The glyph's index.
        glyph: usize,
        /// How.
        what: GlyphFault,
    },
    /// A `cmap` subtable or record that departs.
    Cmap {
        /// The record's platform.
        platform: u16,
        /// The record's encoding.
        encoding: u16,
        /// How.
        what: CmapFault,
    },
    /// `cmap`'s encoding records not in ascending order of platform and encoding.
    CmapOrder,
}

/// How a glyph description departs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlyphFault {
    /// Its fields run past the range `loca` gives it.
    Cut,
    /// Its contour ends not in increasing order.
    ContourEnds,
    /// A flag with bit 7 set.
    FlagReserved,
    /// A repeat that runs past the last point.
    RepeatPastPoints,
    /// A component's flags with bit 4 set.
    ComponentFlagReserved,
    /// A component naming a glyph the program does not hold.
    ComponentGlyph(u16),
    /// A composite that reaches itself through its components.
    Cycle,
}

/// How a `cmap` subtable departs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CmapFault {
    /// The subtable starts outside `cmap`.
    Outside,
    /// A format the texts do not define.
    Format(u16),
    /// The subtable is shorter than its structure, or runs past `cmap`.
    Cut(u16),
    /// Format 4's `segCountX2` odd or zero.
    SegmentCount(u16),
    /// Format 4's three search fields not as the segment count derives them.
    SearchFields,
    /// Segments, groups, records or ranges not in ascending order, or overlapping.
    Order(u16),
    /// Format 4's last segment not ending at 0xFFFF.
    LastSegment,
    /// A segment or group that starts after it ends.
    StartAfterEnd(u16),
    /// Format 4's `reservedPad` not zero.
    ReservedPad,
    /// An offset into glyph data that lands outside the subtable.
    RangeOffset(u16),
    /// Format 14 under a platform and encoding other than 0 and 5.
    VariationPlatform,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DirectoryCut => write!(
                f,
                "ends inside the program's offset subtable or table directory"
            ),
            Self::ScalerType(stated) => write!(
                f,
                "states the scaler type {stated:#010x}, which neither text names"
            ),
            Self::SearchFields { stated, derived } => write!(
                f,
                "states searchRange, entrySelector and rangeShift as {stated:?} where the table count derives {derived:?}"
            ),
            Self::TagOrder => write!(
                f,
                "holds a record whose tag does not come after the one before it"
            ),
            Self::TableOutside => write!(f, "ends past the end of the program"),
            Self::TableUnaligned => write!(f, "does not start on a four-byte boundary"),
            Self::PaddingNotZero => write!(f, "is followed by padding that is not zero"),
            Self::Checksum { stated, computed } => write!(
                f,
                "is stated with the checksum {stated:#010x} where its words sum to {computed:#010x}"
            ),
            Self::ChecksumAdjustment { stated, computed } => write!(
                f,
                "states checkSumAdjustment {stated:#010x} where the program's sum gives {computed:#010x}"
            ),
            Self::TableShort { length, needs } => {
                write!(f, "is {length} bytes long where its fields take {needs}")
            }
            Self::Version(stated) => write!(
                f,
                "states the version {stated:#010x}, which its page does not define"
            ),
            Self::MagicNumber(stated) => write!(f, "states the magic number {stated:#010x}"),
            Self::UnitsPerEm(stated) => {
                write!(f, "states unitsPerEm {stated}, outside 16 to 16384")
            }
            Self::IndexToLocFormat(stated) => {
                write!(f, "states indexToLocFormat {stated}, neither 0 nor 1")
            }
            Self::GlyphDataFormat(stated) => write!(f, "states glyphDataFormat {stated}, not 0"),
            Self::MaxpForOutlines(stated) => write!(
                f,
                "states the version {stated:#010x}, not the one the program's outlines take (1.0 for glyf, 0.5 for CFF)"
            ),
            Self::MetricDataFormat(stated) => write!(f, "states metricDataFormat {stated}, not 0"),
            Self::HorizontalMetricsCount { stated, glyphs } => write!(
                f,
                "states numberOfHMetrics {stated} for {glyphs} glyphs, where it is at least one and at most the glyph count"
            ),
            Self::Without(other) => write!(
                f,
                "is read through the '{}' table, which the program does not carry",
                tag_text(*other)
            ),
            Self::LocaDescending(glyph) => {
                write!(f, "gives glyph {glyph} an offset below the one before it")
            }
            Self::LocaPastGlyf(glyph) => {
                write!(f, "gives glyph {glyph} an offset past the end of 'glyf'")
            }
            Self::Glyph { glyph, what } => write!(f, "holds glyph {glyph}, which {what}"),
            Self::Cmap {
                platform,
                encoding,
                what,
            } => write!(
                f,
                "holds the ({platform}, {encoding}) subtable, which {what}"
            ),
            Self::CmapOrder => write!(
                f,
                "holds encoding records not in ascending order of platform and encoding"
            ),
        }
    }
}

impl fmt::Display for GlyphFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cut => write!(f, "runs past the range 'loca' gives it"),
            Self::ContourEnds => write!(f, "ends its contours at points not in increasing order"),
            Self::FlagReserved => write!(f, "sets a point's reserved flag bit 7"),
            Self::RepeatPastPoints => write!(f, "repeats a flag past its last point"),
            Self::ComponentFlagReserved => write!(f, "sets a component's reserved flag bit 4"),
            Self::ComponentGlyph(component) => write!(
                f,
                "names glyph {component} as a component, which the program does not hold"
            ),
            Self::Cycle => write!(f, "reaches itself through its components"),
        }
    }
}

impl fmt::Display for CmapFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Outside => write!(f, "starts outside the table"),
            Self::Format(format) => {
                write!(f, "is of format {format}, which the texts do not define")
            }
            Self::Cut(format) => write!(
                f,
                "is a format {format} subtable shorter than its structure or running past the table"
            ),
            Self::SegmentCount(stated) => write!(f, "states segCountX2 {stated}, odd or zero"),
            Self::SearchFields => write!(
                f,
                "states searchRange, entrySelector and rangeShift other than as its segment count derives them"
            ),
            Self::Order(format) => write!(
                f,
                "holds format {format} entries out of ascending order or overlapping"
            ),
            Self::LastSegment => write!(f, "does not end its last segment at 0xFFFF"),
            Self::StartAfterEnd(format) => {
                write!(f, "holds a format {format} entry that starts after it ends")
            }
            Self::ReservedPad => write!(f, "states reservedPad other than zero"),
            Self::RangeOffset(format) => write!(
                f,
                "holds a format {format} offset into glyph data that lands outside the subtable"
            ),
            Self::VariationPlatform => write!(
                f,
                "is of format 14 under a platform and encoding other than 0 and 5"
            ),
        }
    }
}

/// A tag as text, its bytes taken as Latin-1.
fn tag_text(tag: [u8; 4]) -> String {
    tag.iter().map(|&byte| char::from(byte)).collect()
}

/// Judges an sfnt program against the TrueType Reference Manual and the OpenType specification,
/// within [`BUDGET`]. See the module comment for what is and is not judged.
#[must_use]
pub fn judge(data: &[u8]) -> Judged {
    judge_within(data, BUDGET)
}

/// [`judge`] under another budget, so a test can reach it.
#[must_use]
pub fn judge_within(data: &[u8], budget: u64) -> Judged {
    read_within(data, budget).judged
}

/// [`judge`], and where in `glyf` each reserved bit the judge found set stands: the places
/// [`with_format_followed`] clears it (ADRs 7621 and 8157).
fn judged_with_reserved(data: &[u8], budget: u64) -> (Judged, Reserved) {
    let reading = read_within(data, budget);
    (reading.judged, reading.reserved)
}

/// Where in `glyf` the judge found each reserved bit set that a restatement clears.
#[derive(Debug, Default)]
struct Reserved {
    /// Where each component flag word with bit 4 set starts (ADR 7621).
    components: Vec<usize>,
    /// Where each simple glyph's point flag with bit 7 set stands, in a glyph that departs in
    /// nothing else (ADR 8157).
    points: Vec<usize>,
}

/// One program read whole within `budget`.
fn read_within(data: &[u8], budget: u64) -> Reading<'_> {
    let mut reading = Reading {
        data,
        budget,
        judged: Judged {
            departures: Vec::new(),
            beyond: 0,
            reach: Reach::Whole { glyphs: 0 },
            work: 0,
            cff: None,
        },
        tables: BTreeMap::new(),
        records: Vec::new(),
        glyph_at: 0,
        reserved: Reserved::default(),
    };
    reading.read();
    if reading.judged.work > budget {
        reading.judged.reach = Reach::PastBudget;
    }
    reading
}

/// One program's reading: the bytes, the tables its directory places inside them, and the verdict.
struct Reading<'d> {
    data: &'d [u8],
    budget: u64,
    judged: Judged,
    /// Each table's tag and range, for the tables that lie inside the program.
    tables: BTreeMap<[u8; 4], Range<usize>>,
    /// The directory's records, read before their checksums are summed.
    records: Vec<Record>,
    /// Where in `glyf` the glyph description being read starts.
    glyph_at: usize,
    /// Where in `glyf` each reserved bit the judge found set stands.
    reserved: Reserved,
}

/// The glyph count `maxp` states.
#[derive(Clone, Copy)]
struct Glyphs {
    count: u16,
}

impl<'d> Reading<'d> {
    /// Spends `cost`, answering whether the budget still holds.
    fn spend(&mut self, cost: usize) -> bool {
        // not a repair: a cost past `u64` is past every budget, and is spent as such.
        let cost = u64::try_from(cost).unwrap_or(u64::MAX);
        self.judged.work = self.judged.work.saturating_add(cost);
        self.judged.work <= self.budget
    }

    /// Whether the budget still holds.
    const fn within_budget(&self) -> bool {
        self.judged.work <= self.budget
    }

    fn table(&self, tag: [u8; 4]) -> Option<(usize, &'d [u8])> {
        let range = self.tables.get(&tag)?;
        Some((range.start, self.data.get(range.clone())?))
    }

    fn read(&mut self) {
        if !self.directory() || !self.checksums() {
            return;
        }
        let glyphs = self.head_and_maxp();
        self.metrics(glyphs);
        if !self.within_budget() {
            return;
        }
        self.cmap();
        if !self.within_budget() {
            return;
        }
        self.outlines(glyphs);
    }

    /// The offset subtable and the table records; `false` where the directory cannot be read.
    fn directory(&mut self) -> bool {
        let data = self.data;
        let (Some(scaler), Some(count)) = (be32(data, 0), be16(data, 4)) else {
            self.judged.record(None, 0, Fault::DirectoryCut);
            return false;
        };
        if !SCALER_TYPES.contains(&scaler) {
            self.judged.record(None, 0, Fault::ScalerType(scaler));
        }
        let stated = [6, 8, 10].map(|at| u16_at(data, at));
        if count > 0 {
            let derived = derived_search(u32::from(count), 16);
            if stated.map(u32::from) != derived {
                self.judged
                    .record(None, 6, Fault::SearchFields { stated, derived });
            }
        }
        let records_end = sum(product(usize::from(count), 16), 12);
        if data.len() < records_end {
            self.judged.record(None, data.len(), Fault::DirectoryCut);
            return false;
        }
        let mut previous: Option<[u8; 4]> = None;
        for index in 0..usize::from(count) {
            let at = sum(product(index, 16), 12);
            let field = |within: usize| be32(data, at.saturating_add(within));
            let (Some(tag), Some(checksum), Some(offset), Some(length)) =
                (field(0), field(4), field(8), field(12))
            else {
                continue;
            };
            let tag = tag.to_be_bytes();
            if previous.is_some_and(|before| before >= tag) {
                self.judged.record(None, at, Fault::TagOrder);
            }
            previous = Some(tag);
            // not a repair: an offset or a length past `usize` is past the program, and recorded so.
            let start = usize::try_from(offset).unwrap_or(usize::MAX);
            let end = start.saturating_add(usize::try_from(length).unwrap_or(usize::MAX));
            if end > data.len() {
                self.judged.record(Some(tag), at, Fault::TableOutside);
                continue;
            }
            if !start.is_multiple_of(4) {
                self.judged.record(Some(tag), at, Fault::TableUnaligned);
            }
            self.records.push(Record {
                tag,
                at,
                checksum,
                range: start..end,
            });
        }
        for record in &self.records {
            self.tables
                .entry(record.tag)
                .or_insert_with(|| record.range.clone());
            if record.tag == *b"CFF " {
                self.judged.cff = Some(record.range.clone());
            }
        }
        true
    }

    /// The padding after each table, each table's checksum and `checkSumAdjustment`; `false` past
    /// the budget.
    fn checksums(&mut self) -> bool {
        let data = self.data;
        let records = std::mem::take(&mut self.records);
        let coverage = Coverage::of(
            records
                .iter()
                .map(|record| (record.range.start, record.range.end)),
        );
        for record in &records {
            let range = &record.range;
            let padding_end = range.end.next_multiple_of(4).min(data.len());
            let covered = coverage
                .reached_from_before(padding_end)
                .is_some_and(|reached| reached > range.end);
            // not a repair: where the table ends the program there is no padding to read.
            let padding = data.get(range.end..padding_end).unwrap_or_default();
            if !covered && padding.iter().any(|&byte| byte != 0) {
                self.judged
                    .record(Some(record.tag), range.end, Fault::PaddingNotZero);
            }
            if !self.spend((range.len() / 4).saturating_add(1)) {
                return false;
            }
            let adjustment =
                (record.tag == *b"head").then_some(range.start.saturating_add(CHECKSUM_ADJUSTMENT));
            let computed = words(data, range.clone(), adjustment);
            if computed != record.checksum {
                let stated = record.checksum;
                self.judged.record(
                    Some(record.tag),
                    record.at,
                    Fault::Checksum { stated, computed },
                );
            }
        }
        let Some(head) = self.tables.get(b"head").cloned() else {
            return true;
        };
        let field = head.start.saturating_add(CHECKSUM_ADJUSTMENT);
        let Some(stated) = be32(data, field).filter(|_| head.len() >= CHECKSUM_ADJUSTMENT + 4)
        else {
            return true;
        };
        if !self.spend((data.len() / 4).saturating_add(1)) {
            return false;
        }
        let computed = CHECKSUM_MAGIC.wrapping_sub(words(data, 0..data.len(), Some(field)));
        if computed != stated {
            self.judged.record(
                Some(*b"head"),
                field,
                Fault::ChecksumAdjustment { stated, computed },
            );
        }
        true
    }

    /// `head` and `maxp`; the glyph count, where `maxp` states one.
    fn head_and_maxp(&mut self) -> Option<Glyphs> {
        if let Some((at, head)) = self.table(*b"head")
            && self.long_enough(*b"head", at, head, 54)
        {
            let field = |within: usize| at.saturating_add(within);
            let version = u32_at(head, 0);
            if version != VERSION_1 {
                self.judged
                    .record(Some(*b"head"), at, Fault::Version(version));
            }
            let magic = u32_at(head, 12);
            if magic != MAGIC_NUMBER {
                self.judged
                    .record(Some(*b"head"), field(12), Fault::MagicNumber(magic));
            }
            let units = u16_at(head, 18);
            if !(16..=16_384).contains(&units) {
                self.judged
                    .record(Some(*b"head"), field(18), Fault::UnitsPerEm(units));
            }
            let loca_format = u16_at(head, 50);
            if loca_format > 1 {
                self.judged.record(
                    Some(*b"head"),
                    field(50),
                    Fault::IndexToLocFormat(loca_format),
                );
            }
            let data_format = u16_at(head, 52);
            if data_format != 0 {
                self.judged.record(
                    Some(*b"head"),
                    field(52),
                    Fault::GlyphDataFormat(data_format),
                );
            }
        }
        let (at, maxp) = self.table(*b"maxp")?;
        let version = u32_at(maxp, 0);
        let needs = match version {
            VERSION_1 => 32,
            VERSION_HALF => 6,
            other => {
                self.judged
                    .record(Some(*b"maxp"), at, Fault::Version(other));
                6
            }
        };
        if !self.long_enough(*b"maxp", at, maxp, needs) {
            return None;
        }
        let outlines = if self.tables.contains_key(b"glyf") {
            Some(VERSION_1)
        } else if self.tables.contains_key(b"CFF ") {
            Some(VERSION_HALF)
        } else {
            None
        };
        if outlines.is_some_and(|wanted| wanted != version)
            && matches!(version, VERSION_1 | VERSION_HALF)
        {
            self.judged
                .record(Some(*b"maxp"), at, Fault::MaxpForOutlines(version));
        }
        Some(Glyphs {
            count: be16(maxp, 4)?,
        })
    }

    /// Whether `table` is at least `needs` bytes long, recording it where it is not.
    fn long_enough(&mut self, tag: [u8; 4], at: usize, table: &[u8], needs: usize) -> bool {
        if table.len() < needs {
            self.judged.record(
                Some(tag),
                at,
                Fault::TableShort {
                    length: table.len(),
                    needs,
                },
            );
            return false;
        }
        true
    }

    /// `hhea` and `hmtx`.
    fn metrics(&mut self, glyphs: Option<Glyphs>) {
        let hhea = self.table(*b"hhea");
        let hmtx = self.table(*b"hmtx");
        match (hhea, hmtx) {
            (None, Some((at, _))) => {
                self.judged
                    .record(Some(*b"hmtx"), at, Fault::Without(*b"hhea"));
            }
            (Some((at, _)), None) => {
                self.judged
                    .record(Some(*b"hhea"), at, Fault::Without(*b"hmtx"));
            }
            _ => {}
        }
        let Some((at, hhea)) = hhea else {
            return;
        };
        if !self.long_enough(*b"hhea", at, hhea, 36) {
            return;
        }
        let version = u32_at(hhea, 0);
        if version != VERSION_1 {
            self.judged
                .record(Some(*b"hhea"), at, Fault::Version(version));
        }
        let format = u16_at(hhea, 32);
        if format != 0 {
            let field = at.saturating_add(32);
            self.judged
                .record(Some(*b"hhea"), field, Fault::MetricDataFormat(format));
        }
        let stated = u16_at(hhea, 34);
        let Some(Glyphs { count }) = glyphs else {
            if hmtx.is_some() {
                self.judged
                    .record(Some(*b"hmtx"), at, Fault::Without(*b"maxp"));
            }
            return;
        };
        let Some(bearings) = count.checked_sub(stated).filter(|_| stated > 0) else {
            let what = Fault::HorizontalMetricsCount {
                stated,
                glyphs: count,
            };
            self.judged
                .record(Some(*b"hhea"), at.saturating_add(34), what);
            return;
        };
        if let Some((at, hmtx)) = hmtx {
            let needs = sum(
                product(usize::from(stated), 4),
                product(usize::from(bearings), 2),
            );
            self.long_enough(*b"hmtx", at, hmtx, needs);
        }
    }

    /// `cmap`'s header, its records and each subtable they name.
    fn cmap(&mut self) {
        let Some((at, cmap)) = self.table(*b"cmap") else {
            return;
        };
        if !self.long_enough(*b"cmap", at, cmap, 4) {
            return;
        }
        let version = u16_at(cmap, 0);
        if version != 0 {
            self.judged
                .record(Some(*b"cmap"), at, Fault::Version(u32::from(version)));
        }
        let count = usize::from(u16_at(cmap, 2));
        if !self.long_enough(*b"cmap", at, cmap, sum(product(count, 8), 4)) {
            return;
        }
        let mut previous = None;
        let mut read = BTreeSet::new();
        for index in 0..count {
            if !self.spend(1) {
                return;
            }
            let record = sum(product(index, 8), 4);
            let platform = u16_at(cmap, record);
            let encoding = u16_at(cmap, record.saturating_add(2));
            let offset = be32(cmap, record.saturating_add(4))
                // not a repair: an offset past `usize` is outside the table, and recorded so.
                .and_then(|offset| usize::try_from(offset).ok())
                .unwrap_or(usize::MAX);
            if previous.is_some_and(|before| before > (platform, encoding)) {
                self.judged
                    .record(Some(*b"cmap"), at.saturating_add(record), Fault::CmapOrder);
            }
            previous = Some((platform, encoding));
            let subtable = Subtable {
                cmap,
                at,
                offset,
                platform,
                encoding,
            };
            let format = be16(cmap, offset);
            if format == Some(14) && (platform, encoding) != (0, 5) {
                self.cmap_fault(&subtable, 0, CmapFault::VariationPlatform);
            }
            if !read.insert(offset) {
                continue;
            }
            if let Some(format) = format {
                self.subtable(&subtable, format);
            } else {
                // The subtable is nowhere in the table, so its record's offset field is the place.
                let what = CmapFault::Outside;
                let fault = Fault::Cmap {
                    platform,
                    encoding,
                    what,
                };
                let field = at.saturating_add(record).saturating_add(4);
                self.judged.record(Some(*b"cmap"), field, fault);
            }
        }
    }

    /// Records `what` at `within` bytes into the subtable.
    fn cmap_fault(&mut self, subtable: &Subtable<'_>, within: usize, what: CmapFault) {
        let at = subtable
            .at
            .saturating_add(subtable.offset)
            .saturating_add(within);
        let (platform, encoding) = (subtable.platform, subtable.encoding);
        self.judged.record(
            Some(*b"cmap"),
            at,
            Fault::Cmap {
                platform,
                encoding,
                what,
            },
        );
    }

    /// One subtable, by its format.
    fn subtable(&mut self, s: &Subtable<'_>, format: u16) {
        let cmap = s.cmap;
        let field = |within: usize| s.offset.saturating_add(within);
        let length = match format {
            0 | 2 | 4 | 6 => be16(cmap, field(2)).map(usize::from),
            // not a repair: a length past `usize` is past the table, and recorded so.
            8 | 10 | 12 | 13 => be32(cmap, field(4)).and_then(|l| usize::try_from(l).ok()),
            14 => be32(cmap, field(2)).and_then(|l| usize::try_from(l).ok()),
            other => {
                self.cmap_fault(s, 0, CmapFault::Format(other));
                return;
            }
        };
        let Some(body) =
            length.and_then(|length| cmap.get(s.offset..s.offset.checked_add(length)?))
        else {
            self.cmap_fault(s, 0, CmapFault::Cut(format));
            return;
        };
        // How many bytes a structure of `count` entries of `size` after a `fixed` part takes.
        let needs = |count: Option<usize>, size: usize, fixed: usize| {
            count.and_then(|count| count.checked_mul(size)?.checked_add(fixed))
        };
        let fits = |needs: Option<usize>| needs.is_some_and(|needs| needs <= body.len());
        // not a repair: a count past `usize` fails the length check, and is recorded so.
        let count_at = |at: usize| be32(body, at).and_then(|count| usize::try_from(count).ok());
        match format {
            0 => {
                if !fits(Some(262)) {
                    self.cmap_fault(s, 0, CmapFault::Cut(0));
                }
            }
            2 => self.format_2(s, body),
            4 => self.format_4(s, body),
            6 => {
                if !fits(needs(be16(body, 8).map(usize::from), 2, 10)) {
                    self.cmap_fault(s, 0, CmapFault::Cut(6));
                }
            }
            10 => {
                if !fits(needs(count_at(16), 2, 20)) {
                    self.cmap_fault(s, 0, CmapFault::Cut(10));
                }
            }
            14 => self.format_14(s, body),
            _ => {
                // Formats 8, 12 and 13: a count of 12-byte groups after a fixed part.
                let first: usize = if format == 8 { 8208 } else { 16 };
                let count = count_at(first.saturating_sub(4));
                if fits(needs(count, 12, first)) {
                    // not a repair: `fits` held, so the count was read.
                    self.groups(s, body, first, count.unwrap_or(0), format);
                } else {
                    self.cmap_fault(s, 0, CmapFault::Cut(format));
                }
            }
        }
    }

    /// Format 2's sub-header keys and the sub-headers they name.
    fn format_2(&mut self, s: &Subtable<'_>, body: &[u8]) {
        const HEADERS_AT: usize = 6 + 512;
        if body.len() < HEADERS_AT {
            self.cmap_fault(s, 0, CmapFault::Cut(2));
            return;
        }
        let headers = (0..256usize)
            .filter_map(|key| be16(body, sum(product(key, 2), 6)))
            .map(|key| usize::from(key / 8))
            .max()
            .map_or(1, |most| sum(most, 1));
        if body.len() < sum(product(headers, 8), HEADERS_AT) {
            self.cmap_fault(s, 0, CmapFault::Cut(2));
            return;
        }
        for header in 0..headers {
            if !self.spend(1) {
                return;
            }
            let at = sum(product(header, 8), HEADERS_AT);
            let field = |within: usize| usize::from(u16_at(body, sum(at, within)));
            let (first, count, range_offset) = (field(0), field(2), field(6));
            // The range offset counts from the field itself, six bytes into the sub-header, and
            // the glyph data it reaches is `count` entries of two bytes.
            let reaches = sum(sum(at, 6), sum(range_offset, product(count, 2)));
            if sum(first, count) > 256 || (count > 0 && reaches > body.len()) {
                self.cmap_fault(s, at, CmapFault::RangeOffset(2));
            }
        }
    }

    /// Format 4's segments.
    fn format_4(&mut self, s: &Subtable<'_>, body: &[u8]) {
        const ENDS: usize = 14;
        let doubled = u16_at(body, 6);
        if doubled == 0 || !doubled.is_multiple_of(2) {
            self.cmap_fault(s, 6, CmapFault::SegmentCount(doubled));
            return;
        }
        let segments = usize::from(doubled / 2);
        if body.len() < sum(product(segments, 8), 16) {
            self.cmap_fault(s, 0, CmapFault::Cut(4));
            return;
        }
        let stated = [8, 10, 12].map(|at| u32::from(u16_at(body, at)));
        if stated != derived_search(u32::from(doubled / 2), 2) {
            self.cmap_fault(s, 8, CmapFault::SearchFields);
        }
        // The four arrays, each `segments` entries of two bytes, with `reservedPad` after the
        // first; `body` holds all four, as the length check above made sure.
        let pad = sum(ENDS, product(segments, 2));
        let starts = sum(pad, 2);
        let range_offsets = sum(starts, product(segments, 4));
        if be16(body, pad) != Some(0) {
            self.cmap_fault(s, pad, CmapFault::ReservedPad);
        }
        let mut previous_end: Option<u16> = None;
        for segment in 0..segments {
            if !self.spend(1) {
                return;
            }
            let end_at = sum(ENDS, product(segment, 2));
            let start_at = sum(starts, product(segment, 2));
            let end = u16_at(body, end_at);
            let start = u16_at(body, start_at);
            if previous_end.is_some_and(|before| before >= end) {
                self.cmap_fault(s, end_at, CmapFault::Order(4));
            }
            previous_end = Some(end);
            let Some(span) = end.checked_sub(start) else {
                self.cmap_fault(s, start_at, CmapFault::StartAfterEnd(4));
                continue;
            };
            let field = sum(range_offsets, product(segment, 2));
            let range_offset = usize::from(u16_at(body, field));
            if range_offset != 0 {
                let last = sum(sum(field, range_offset), product(usize::from(span), 2));
                if sum(last, 2) > body.len() {
                    self.cmap_fault(s, field, CmapFault::RangeOffset(4));
                }
            }
        }
        if previous_end != Some(0xFFFF) {
            self.cmap_fault(s, pad.saturating_sub(2), CmapFault::LastSegment);
        }
    }

    /// Formats 8, 12 and 13's groups, `count` of 12 bytes from `first`, each starting with its
    /// first and last code; `body` holds them all.
    fn groups(&mut self, s: &Subtable<'_>, body: &[u8], first: usize, count: usize, format: u16) {
        let mut previous_end: Option<u32> = None;
        for group in 0..count {
            if !self.spend(1) {
                return;
            }
            let at = first.saturating_add(group.saturating_mul(12));
            let start = u32_at(body, at);
            let end = u32_at(body, at.saturating_add(4));
            if previous_end.is_some_and(|before| before >= start) {
                self.cmap_fault(s, at, CmapFault::Order(format));
            }
            if start > end {
                self.cmap_fault(s, at, CmapFault::StartAfterEnd(format));
            }
            previous_end = Some(end);
        }
    }

    /// Format 14's selector records, and the default and non-default tables they name.
    fn format_14(&mut self, s: &Subtable<'_>, body: &[u8]) {
        let count = be32(body, 6)
            // not a repair: a count past `usize` fails the length check below, and is recorded so.
            .and_then(|c| usize::try_from(c).ok())
            .unwrap_or(usize::MAX);
        if count
            .checked_mul(11)
            .and_then(|n| n.checked_add(10))
            .is_none_or(|n| n > body.len())
        {
            self.cmap_fault(s, 0, CmapFault::Cut(14));
            return;
        }
        let mut previous: Option<u32> = None;
        for record in 0..count {
            if !self.spend(1) {
                return;
            }
            // `body` holds every record, as the check above made sure.
            let at = sum(product(record, 11), 10);
            let selector = be32(body, at).map_or(0, |word| word >> 8);
            if previous.is_some_and(|before| before >= selector) {
                self.cmap_fault(s, at, CmapFault::Order(14));
            }
            previous = Some(selector);
            for (field, size, width) in [(sum(at, 3), 4, 4), (sum(at, 7), 5, 3)] {
                let offset = be32(body, field)
                    // not a repair: an offset past `usize` is past the subtable, and recorded so.
                    .and_then(|o| usize::try_from(o).ok())
                    .unwrap_or(usize::MAX);
                if offset != 0 && !self.ranges_14(s, body, (field, offset), size, width) {
                    return;
                }
            }
        }
    }

    /// A format 14 default table (four-byte ranges) or non-default table (five-byte mappings), at
    /// `offset` as the record's `field` states it, whose entries start with a `width`-byte value
    /// that must ascend; `false` past the budget.
    fn ranges_14(
        &mut self,
        s: &Subtable<'_>,
        body: &[u8],
        (field, offset): (usize, usize),
        size: usize,
        width: usize,
    ) -> bool {
        // not a repair: a count past `usize` fails `fits`, and is recorded so.
        let count = be32(body, offset).and_then(|c| usize::try_from(c).ok());
        let fits = count
            .and_then(|count| count.checked_mul(size)?.checked_add(offset.checked_add(4)?))
            .is_some_and(|needs| needs <= body.len());
        let (true, Some(count)) = (fits, count) else {
            self.cmap_fault(s, field, CmapFault::Cut(14));
            return true;
        };
        let mut previous_last: Option<u32> = None;
        for entry in 0..count {
            if !self.spend(1) {
                return false;
            }
            // `body` holds every entry, as `fits` made sure.
            let at = sum(sum(product(entry, size), offset), 4);
            let first = body.get(at..sum(at, width)).map_or(0, |bytes| {
                bytes
                    .iter()
                    .fold(0u32, |value, &byte| value.wrapping_shl(8) | u32::from(byte))
            });
            // A default table's range is its start and, in the byte after it, a count of the
            // values that follow; a mapping is one value.
            let last = if size == 4 {
                // not a repair: the byte is inside the subtable, as `fits` made sure.
                let additional = body.get(sum(at, 3)).copied().unwrap_or(0);
                first.saturating_add(u32::from(additional))
            } else {
                first
            };
            if previous_last.is_some_and(|before| before >= first) {
                self.cmap_fault(s, at, CmapFault::Order(14));
            }
            previous_last = Some(last);
        }
        true
    }

    /// `loca` and every glyph description in `glyf`.
    fn outlines(&mut self, glyphs: Option<Glyphs>) {
        let loca = self.table(*b"loca");
        let glyf = self.table(*b"glyf");
        let (Some((loca_at, loca)), Some((glyf_at, glyf))) = (loca, glyf) else {
            match (loca, glyf) {
                (Some((at, _)), None) => {
                    self.judged
                        .record(Some(*b"loca"), at, Fault::Without(*b"glyf"));
                }
                (None, Some((at, _))) => {
                    self.judged
                        .record(Some(*b"glyf"), at, Fault::Without(*b"loca"));
                }
                _ => {}
            }
            return;
        };
        let Some(Glyphs { count }) = glyphs else {
            self.judged
                .record(Some(*b"loca"), loca_at, Fault::Without(*b"maxp"));
            return;
        };
        let Some((_, head)) = self.table(*b"head").filter(|(_, head)| head.len() >= 54) else {
            self.judged
                .record(Some(*b"loca"), loca_at, Fault::Without(*b"head"));
            return;
        };
        let long = match be16(head, 50) {
            Some(0) => false,
            Some(1) => true,
            _ => return,
        };
        let entries = sum(usize::from(count), 1);
        let size = if long { 4 } else { 2 };
        if !self.long_enough(*b"loca", loca_at, loca, product(entries, size)) {
            return;
        }
        // `loca` holds every entry, as the check above made sure.
        let offset = |index: usize| -> usize {
            if long {
                be32(loca, product(index, 4))
                    // not a repair: an offset past `usize` is past `glyf`, and recorded so.
                    .and_then(|o| usize::try_from(o).ok())
                    .unwrap_or(usize::MAX)
            } else {
                product(usize::from(u16_at(loca, product(index, 2))), 2)
            }
        };
        let mut composites: BTreeMap<usize, Vec<u16>> = BTreeMap::new();
        let mut previous = offset(0);
        if previous > glyf.len() {
            self.judged
                .record(Some(*b"loca"), loca_at, Fault::LocaPastGlyf(0));
            return;
        }
        for glyph in 0..usize::from(count) {
            let following = sum(glyph, 1);
            let next = offset(following);
            let field = sum(loca_at, product(following, size));
            if next < previous {
                self.judged
                    .record(Some(*b"loca"), field, Fault::LocaDescending(following));
                return;
            }
            if next > glyf.len() {
                self.judged
                    .record(Some(*b"loca"), field, Fault::LocaPastGlyf(following));
                return;
            }
            // not a repair: the range is inside `glyf`, as the two checks above made sure.
            let description = glyf.get(previous..next).unwrap_or_default();
            self.glyph_at = previous;
            match self.glyph(description, count) {
                Ok(components) if components.is_empty() => {}
                Ok(components) => {
                    composites.insert(glyph, components);
                }
                Err(what) => {
                    let at = glyf_at.saturating_add(previous);
                    self.judged
                        .record(Some(*b"glyf"), at, Fault::Glyph { glyph, what });
                }
            }
            if !self.within_budget() {
                return;
            }
            previous = next;
        }
        for glyph in cyclic(&composites) {
            let at = glyf_at.saturating_add(offset(glyph));
            let what = GlyphFault::Cycle;
            self.judged
                .record(Some(*b"glyf"), at, Fault::Glyph { glyph, what });
        }
        self.judged.reach = Reach::Whole {
            glyphs: usize::from(count),
        };
    }

    /// One glyph description, read whole: its components where it is a composite.
    ///
    /// The description is a `loca` range, so it is shorter than 2^32 bytes and every offset into
    /// it below is a sum of a few such numbers, which a `usize` holds.
    fn glyph(&mut self, description: &[u8], glyphs: u16) -> Result<Vec<u16>, GlyphFault> {
        if description.is_empty() {
            return Ok(Vec::new());
        }
        let contours = be16(description, 0).ok_or(GlyphFault::Cut)?;
        if contours & 0x8000 != 0 {
            return self.composite(description, glyphs);
        }
        // Both `glyf` pages end a glyph without contours at its header: OpenType's asks no data
        // past it, the Manual's none at all (ADR 8077), so a description of the header alone is
        // whole, and its `instructionLength` is not cut.
        if contours == 0 && description.len() == GLYPH_HEADER {
            return Ok(Vec::new());
        }
        let contours = usize::from(contours);
        let mut points = 0usize;
        for contour in 0..contours {
            let end = be16(description, sum(product(contour, 2), 10)).ok_or(GlyphFault::Cut)?;
            let end = usize::from(end);
            if contour > 0 && end < points {
                return Err(GlyphFault::ContourEnds);
            }
            points = sum(end, 1);
        }
        self.spend(points.saturating_add(1));
        let instructions_at = sum(product(contours, 2), 10);
        let instructions = be16(description, instructions_at).ok_or(GlyphFault::Cut)?;
        let mut at = sum(sum(instructions_at, 2), usize::from(instructions));
        let (mut x_bytes, mut y_bytes, mut point) = (0usize, 0usize, 0usize);
        let mut reserved = Vec::new();
        while point < points {
            let flag = *description.get(at).ok_or(GlyphFault::Cut)?;
            if flag & 0x80 != 0 {
                reserved.push(at);
            }
            at = sum(at, 1);
            let mut times = 1;
            if flag & 0x08 != 0 {
                times = sum(
                    times,
                    usize::from(*description.get(at).ok_or(GlyphFault::Cut)?),
                );
                at = sum(at, 1);
            }
            point = sum(point, times);
            if point > points {
                return Err(GlyphFault::RepeatPastPoints);
            }
            x_bytes = sum(x_bytes, product(times, coordinate_bytes(flag, 0x02, 0x10)));
            y_bytes = sum(y_bytes, product(times, coordinate_bytes(flag, 0x04, 0x20)));
        }
        if sum(sum(at, x_bytes), y_bytes) > description.len() {
            return Err(GlyphFault::Cut);
        }
        if !reserved.is_empty() {
            let glyph_at = self.glyph_at;
            self.reserved
                .points
                .extend(reserved.into_iter().map(|at| sum(glyph_at, at)));
            return Err(GlyphFault::FlagReserved);
        }
        Ok(Vec::new())
    }

    /// A composite description's components; offsets as in [`Self::glyph`].
    fn composite(&mut self, description: &[u8], glyphs: u16) -> Result<Vec<u16>, GlyphFault> {
        const ARGS_ARE_WORDS: u16 = 0x0001;
        const HAVE_A_SCALE: u16 = 0x0008;
        const RESERVED: u16 = 0x0010;
        const MORE_COMPONENTS: u16 = 0x0020;
        const HAVE_X_AND_Y_SCALE: u16 = 0x0040;
        const HAVE_TWO_BY_TWO: u16 = 0x0080;
        const HAVE_INSTRUCTIONS: u16 = 0x0100;
        let mut at = 10;
        let mut components = Vec::new();
        let mut instructions = false;
        let mut fault = None;
        loop {
            self.spend(1);
            let flags = be16(description, at).ok_or(GlyphFault::Cut)?;
            let component = be16(description, sum(at, 2)).ok_or(GlyphFault::Cut)?;
            if flags & RESERVED != 0 {
                fault.get_or_insert(GlyphFault::ComponentFlagReserved);
                self.reserved.components.push(sum(self.glyph_at, at));
            }
            if component >= glyphs {
                fault.get_or_insert(GlyphFault::ComponentGlyph(component));
            } else {
                components.push(component);
            }
            let arguments = if flags & ARGS_ARE_WORDS != 0 { 4 } else { 2 };
            let scale = if flags & HAVE_A_SCALE != 0 {
                2
            } else if flags & HAVE_X_AND_Y_SCALE != 0 {
                4
            } else if flags & HAVE_TWO_BY_TWO != 0 {
                8
            } else {
                0
            };
            at = sum(sum(at, 4), sum(arguments, scale));
            instructions |= flags & HAVE_INSTRUCTIONS != 0;
            if flags & MORE_COMPONENTS == 0 {
                break;
            }
        }
        if instructions {
            let count = be16(description, at).ok_or(GlyphFault::Cut)?;
            at = sum(at, sum(2, usize::from(count)));
        }
        if at > description.len() {
            return Err(GlyphFault::Cut);
        }
        fault.map_or(Ok(components), Err)
    }
}

/// One table record of the directory, for a table inside the program.
struct Record {
    tag: [u8; 4],
    /// Where the record is.
    at: usize,
    checksum: u32,
    range: Range<usize>,
}

/// One `cmap` subtable's place: the table, where it starts in the program, and its record.
struct Subtable<'d> {
    cmap: &'d [u8],
    /// Where `cmap` starts in the program.
    at: usize,
    /// Where the subtable starts in `cmap`.
    offset: usize,
    platform: u16,
    encoding: u16,
}

/// The bytes one coordinate takes under `flag`: one where its short bit is set, none where its
/// same bit is set instead, two otherwise.
const fn coordinate_bytes(flag: u8, short: u8, same: u8) -> usize {
    if flag & short != 0 {
        1
    } else if flag & same != 0 {
        0
    } else {
        2
    }
}

/// `searchRange`, `entrySelector` and `rangeShift` as both texts derive them from `count` entries
/// of `size` bytes: the largest power of two no greater than the count, times the size; that
/// power's logarithm; and the count times the size less the first. `count` is a `u16` and `size`
/// 16 at most, so no product passes a `u32`.
pub(crate) fn derived_search(count: u32, size: u32) -> [u32; 3] {
    // not a repair: a count of none has no logarithm, and its fields are not judged.
    let selector = count.checked_ilog2().unwrap_or(0);
    let range = 1u32.wrapping_shl(selector).saturating_mul(size);
    [
        range,
        selector,
        count.saturating_mul(size).saturating_sub(range),
    ]
}

/// The sum of a range's 32-bit big-endian words, the last zero-padded, with the four bytes from
/// `zeroed` taken as zero wherever they fall (a `head` off a four-byte boundary puts
/// `checkSumAdjustment` across two words).
fn words(data: &[u8], range: Range<usize>, zeroed: Option<usize>) -> u32 {
    let start = range.start;
    // not a repair: a range outside the program sums nothing; every caller passes one inside it.
    let table = data.get(range).unwrap_or_default();
    let zeroed = zeroed.map(|field| field..field.saturating_add(4));
    let mut sum = 0u32;
    for (index, chunk) in table.chunks(4).enumerate() {
        let at = start.saturating_add(index.saturating_mul(4));
        let mut word = [0u8; 4];
        for ((slot, byte), place) in word.iter_mut().zip(chunk).zip(at..) {
            if !zeroed.as_ref().is_some_and(|field| field.contains(&place)) {
                *slot = *byte;
            }
        }
        sum = sum.wrapping_add(u32::from_be_bytes(word));
    }
    sum
}

/// The big-endian `u16` at `at`, or 0 past the end.
fn u16_at(data: &[u8], at: usize) -> u16 {
    // not a repair: the judge's own reading of a field, which no drawing takes; each caller has
    // checked its table's length first, or records a departure whatever the field holds.
    be16(data, at).unwrap_or(0)
}

/// The big-endian `u32` at `at`, or 0 past the end, as [`u16_at`].
fn u32_at(data: &[u8], at: usize) -> u32 {
    // not a repair: as `u16_at`'s.
    be32(data, at).unwrap_or(0)
}

/// `a + b`, saturating: an offset past every program is past this one, and every read there
/// answers `None`.
const fn sum(a: usize, b: usize) -> usize {
    a.saturating_add(b)
}

/// `a × b`, saturating, for the same reason as [`sum`].
const fn product(a: usize, b: usize) -> usize {
    a.saturating_mul(b)
}

/// The composites that reach themselves through their components, each cycle named once, at the
/// composite where the walk found it closed.
fn cyclic(composites: &BTreeMap<usize, Vec<u16>>) -> Vec<usize> {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum State {
        Open,
        Done,
    }
    let mut state: BTreeMap<usize, State> = BTreeMap::new();
    let mut found = Vec::new();
    for (&root, children) in composites {
        if state.contains_key(&root) {
            continue;
        }
        // An explicit stack of each open glyph's components still to visit, so a deep chain does
        // not recurse.
        let mut stack = vec![(root, children.iter())];
        state.insert(root, State::Open);
        while let Some((glyph, rest)) = stack.last_mut() {
            let glyph = *glyph;
            let Some(&child) = rest.next() else {
                state.insert(glyph, State::Done);
                stack.pop();
                continue;
            };
            let child = usize::from(child);
            match (state.get(&child), composites.get(&child)) {
                (Some(State::Open), _) => found.push(glyph),
                (Some(State::Done), _) => {}
                (None, Some(grandchildren)) => {
                    state.insert(child, State::Open);
                    stack.push((child, grandchildren.iter()));
                }
                (None, None) => {
                    state.insert(child, State::Done);
                }
            }
        }
    }
    found
}

#[path = "sfnt_followed.rs"]
mod followed;
pub use followed::{NotFollowed, with_format_followed};

#[path = "sfnt_format_six.rs"]
mod format_six;
pub use format_six::with_format_six_held;

#[cfg(test)]
#[path = "sfnt_conformance_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "sfnt_followed_tests.rs"]
mod followed_tests;

#[cfg(test)]
#[path = "sfnt_format_six_tests.rs"]
mod format_six_tests;
