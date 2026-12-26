//! §8.7.3.1: a lattice too fine for a copy a site, laid as blocks of sites joined into one path.

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use pdf_render::lattice_reach::Reach;
use pdf_render::{
    Block, Cell, Command, DisplayList, DisplayListError, JoinedCell, Point, Transform,
};

use crate::content::Interpreter;
use crate::content::report::Unsupported;

use super::lattice::displacement;
use super::tiling::Tiling;

/// Most path segments one block holds, over every site and every command of the cell.
///
/// A block is what a backend converts as one mark, and the two ends of its size both cost: a
/// block of few sites is as many commands as the copies were, and one of many sites is a path
/// every strip of the page walks whole. `render-raster`'s `examples/tiling_cost` measures it
/// (ADR 10202): half-filled cells on an A4 page every point, two and a half million segments, take
/// the processor 0.23 s in blocks of 8 by 8 sites, 0.28 in blocks of 32 by 32, 1.4 at 64 and 4.9
/// at 128, and every half point 0.69, 0.60, 3.0 and 10; the device draws any of them in tens of
/// milliseconds. So a block is about a thousand rectangles.
const BLOCK_SEGMENTS: usize = 5_120;

/// Most samples a whole block's raster holds, where the cell is an image that fills its step.
const BLOCK_SAMPLES: usize = 1 << 20;

/// Most sites along one axis of a block, however little a site holds.
const BLOCK_SIDE: u32 = 64;

/// Fewest sites along one side of a block worth making: sixteen sites to a block.
///
/// A cell too heavy for that is as many commands joined as it is copied, and joined it would have
/// the larger bound: a cell that holds a tiling of its own holds every copy of it, and a chain of
/// those multiplies at each level (ADR 0793).
const LEAST_SIDE: u32 = 4;

/// The sites of one tiling, by the rows and columns its fill's bounds span.
#[derive(Debug, Clone, Copy)]
pub(super) struct Sites<'a> {
    /// The first and last column.
    pub(super) columns: (i32, i32),
    /// The first and last row.
    pub(super) rows: (i32, i32),
    /// Which of them the fill's interior reaches, where that can be asked.
    pub(super) reach: Option<&'a Reach>,
}

/// One row of blocks: the lattice rows it spans and the intervals of columns each one wants.
struct Band {
    /// The lowest lattice row.
    first: i32,
    /// The columns wanted of each row from `first` up.
    wanted: Vec<Vec<(i32, i32)>>,
}

/// The bound the next lattice row does not fit in.
#[derive(Debug, Clone, Copy)]
enum Over {
    /// The tiling's own, in segments.
    Segments,
    /// The page's, in bytes.
    Bytes {
        /// How many sites that row wants.
        row: usize,
    },
}

/// How a class's sites are cut into blocks.
#[derive(Debug, Clone, Copy)]
struct Cut {
    /// The columns and rows between two sites of one class.
    stride: (NonZeroU32, NonZeroU32),
    /// The class sites along each side of a block.
    side: NonZeroU32,
}

/// Which block of a band, and of which class: the order blocks are laid in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Place {
    /// How many blocks from the lattice's first column.
    across: u32,
    /// The class, as its first column and row in the block.
    class: (u32, u32),
}

/// `cell` made ready to be laid in blocks, or `None` where blocks do not state it or save nothing.
pub(super) fn worth_joining(
    cell: &Cell,
    list: &DisplayList,
    to_pattern: Transform,
    step: (f32, f32),
) -> Option<JoinedCell> {
    // A command has a segment at least, so a cell of more has no block of sixteen sites.
    if cell.len() > BLOCK_SEGMENTS / 16 {
        return None;
    }
    JoinedCell::of(cell, list, to_pattern, step)
        .filter(|joined| Cut::of(joined).side.get() >= LEAST_SIDE)
}

impl Interpreter<'_> {
    /// Draws every site of a tiling as blocks of joined sites, or answers `false` having drawn
    /// nothing where even one row of them is over the budget.
    ///
    /// Every site is laid, the one the cell was interpreted at among them, so the caller takes
    /// that cell's own commands off the list first.
    ///
    /// # What a block holds
    ///
    /// The sites the fill reaches and no other, as the copies do: a block all of whose sites are
    /// wanted is one shared path placed again, and one the fill's edge crosses is built of its own
    /// sites. A site the fill does not reach paints nothing in geometry, but its box may lie in a
    /// pixel the fill's anti-aliased edge half covers, and there it would leave ink.
    ///
    /// # What bounds it
    ///
    /// [`Self::MAX_JOINED_SEGMENTS`] for the tiling and `MAX_LIST_BYTES` for the page, both in
    /// path segments: each block is charged as though its path were its own, because a segment
    /// costs its drawing wherever the path is kept. Both are asked row by row before a band is
    /// laid, so that what is over is refused by whole lattice rows and the prefix has a straight
    /// edge (ADR 0477), and so that a band that does not fit whole is laid as far as it does.
    pub(super) fn lay_joined(
        &mut self,
        joined: &JoinedCell,
        tiling: &Tiling,
        sites: Sites<'_>,
    ) -> bool {
        // A cell whose box leaves nothing of it paints nothing at any number of sites.
        if joined.is_empty() {
            return true;
        }
        let segments = joined.segments().max(1);
        let cut = Cut::of(joined);
        let blocks = cut.most_in_a_band(sites.columns);
        let mut shared: Option<Block> = None;
        // not a repair: an arithmetic guard on this reader's own segment budget, not a value the file
        // states.
        let mut left = Self::MAX_JOINED_SEGMENTS.checked_div(segments).unwrap_or(0);
        let mut any = false;
        let mut first = sites.rows.0;
        while first <= sites.rows.1 {
            let last = first
                .saturating_add_unsigned(cut.stride.1.saturating_mul(cut.side).get())
                .saturating_sub(1)
                .min(sites.rows.1);
            let mut band = Band {
                first,
                wanted: Vec::new(),
            };
            let mut refused = None;
            let mut count = 0_usize;
            for row in first..=last {
                let wanted = self.columns_wanted(sites, row);
                let more = wanted
                    .iter()
                    .map(|&(low, high)| super::lattice::extent(low, high))
                    .sum::<usize>();
                if more > left {
                    refused = Some(Over::Segments);
                    break;
                }
                if self.list_would_pass(Self::laid_bytes(
                    joined,
                    count.saturating_add(more),
                    blocks,
                )) {
                    refused = Some(Over::Bytes { row: more });
                    break;
                }
                left = left.saturating_sub(more);
                count = count.saturating_add(more);
                band.wanted.push(wanted);
            }
            if refused.is_some() && !any && count == 0 {
                return false;
            }
            self.charge_joined(count.saturating_mul(segments));
            if !self.lay_band(joined, tiling, sites, cut, &band, &mut shared) {
                return true;
            }
            any |= count > 0;
            match refused {
                None => {}
                Some(Over::Segments) => {
                    self.note(Unsupported::LimitReached {
                        limit: "MAX_JOINED_SEGMENTS",
                    });
                    return true;
                }
                Some(Over::Bytes { row }) => {
                    // The rows laid are charged by now, and no more than they were asked as, so
                    // the row that had no room beside them has none after them and is said.
                    self.list_past(Self::laid_bytes(joined, row, blocks));
                    return true;
                }
            }
            let Some(next) = last.checked_add(1) else {
                break;
            };
            first = next;
        }
        true
    }

    /// Lays one row of blocks, class by class, and answers whether the list took them all.
    fn lay_band(
        &mut self,
        joined: &JoinedCell,
        tiling: &Tiling,
        sites: Sites<'_>,
        cut: Cut,
        band: &Band,
        shared: &mut Option<Block>,
    ) -> bool {
        for (at, wanted) in cut.blocks(band, sites.columns.0) {
            let own;
            let block = if !cut.is_whole(&wanted) {
                own = joined.block(&placed(tiling, &wanted));
                &own
            } else if let Some(block) = &*shared {
                block
            } else {
                let side = cut.side.get();
                let block = joined.whole_block(&placed(tiling, &wanted), side, side);
                if !self.admit_block(&block) {
                    return false;
                }
                shared.insert(block)
            };
            let column = at
                .across
                .saturating_mul(cut.width().get())
                .saturating_add(at.class.0);
            let row = band
                .first
                .saturating_sub(sites.rows.0)
                .saturating_add_unsigned(at.class.1);
            let by = displacement(tiling, column.cast_signed(), row);
            if !self.lay_block(block, by) {
                return false;
            }
        }
        true
    }

    /// Charges the rasters a whole block was made with, and answers whether the page has room.
    fn admit_block(&mut self, block: &Block) -> bool {
        block.commands().iter().all(|command| match command {
            Command::Image { image, .. } => !self.charge_raster(image),
            _ => true,
        })
    }

    /// Lays one block, and answers whether the list took it.
    fn lay_block(&mut self, block: &Block, by: Transform) -> bool {
        match block.lay(&mut self.list, by) {
            Ok(laid) => {
                self.charge_copied(laid);
                !self.list_spent(0)
            }
            Err(error) => {
                self.note(Unsupported::LimitReached {
                    limit: match error {
                        DisplayListError::TooManySoftMasks => "max_soft_masks",
                        _ => "max_clips",
                    },
                });
                false
            }
        }
    }

    /// The columns of `row` the fill's interior reaches, or all of them where that is not asked.
    ///
    /// Asking is itself charged ([`Self::MAX_REACH_SCAN`]); past it every column is wanted.
    pub(super) fn columns_wanted(&mut self, sites: Sites<'_>, row: i32) -> Vec<(i32, i32)> {
        match sites.reach {
            Some(reach) if self.reach_scanned < Self::MAX_REACH_SCAN => {
                self.reach_scanned = self.reach_scanned.saturating_add(reach.cost());
                reach.row(row, sites.columns)
            }
            _ => vec![sites.columns],
        }
    }
}

impl Cut {
    /// Blocks of as many sites as [`BLOCK_SEGMENTS`] and [`BLOCK_SAMPLES`] allow, square in sites.
    fn of(joined: &JoinedCell) -> Self {
        // A cell with nothing of a kind is held by that kind's budget to no size at all.
        let within = |budget: usize, each: usize| {
            budget.checked_div(each).map_or(BLOCK_SIDE, |sites| {
                u32::try_from(sites.isqrt()).map_or(BLOCK_SIDE, |side| side.min(BLOCK_SIDE))
            })
        };
        let side =
            within(BLOCK_SEGMENTS, joined.segments()).min(within(BLOCK_SAMPLES, joined.samples()));
        // A cell heavier than a whole block has a side of one: a block of one site.
        let side = NonZeroU32::MIN.saturating_add(side.saturating_sub(1));
        Self {
            stride: joined.stride(),
            side,
        }
    }

    /// Whether `wanted` is every site a block holds.
    fn is_whole(self, wanted: &[(u32, u32)]) -> bool {
        u32::try_from(wanted.len()) == Ok(self.side.saturating_mul(self.side).get())
    }

    /// The most blocks one band of `columns` is cut into, over every class.
    fn most_in_a_band(self, columns: (i32, i32)) -> usize {
        let across = columns
            .0
            .abs_diff(columns.1)
            .checked_div(self.width().get())
            .map_or(u32::MAX, |whole| whole.saturating_add(1));
        let classes = self.stride.0.saturating_mul(self.stride.1).get();
        // not a repair: a `u32` a `usize` cannot hold is more blocks than any budget has.
        usize::try_from(across.saturating_mul(classes)).unwrap_or(usize::MAX)
    }

    /// How many lattice columns a block of a class reaches across.
    fn width(self) -> NonZeroU32 {
        self.stride.0.saturating_mul(self.side)
    }

    /// The sites `band` wants, block by block from the column `edge` and class by class in each:
    /// every site as its columns and rows from its block's own first, row-major.
    ///
    /// Built from the intervals wanted rather than by asking each place of each block, so that it
    /// costs the sites there are: a fill of two slivers at the ends of a million columns wants two
    /// sites a row.
    fn blocks(self, band: &Band, edge: i32) -> BTreeMap<Place, Vec<(u32, u32)>> {
        let mut blocks: BTreeMap<Place, Vec<(u32, u32)>> = BTreeMap::new();
        let (columns, rows) = self.stride;
        for (row, wanted) in (0_u32..).zip(&band.wanted) {
            let class_row = row % rows;
            for &(low, high) in wanted {
                let (mut from, high) = (low.abs_diff(edge), high.abs_diff(edge));
                while from <= high {
                    let across = from / self.width();
                    let start = across.saturating_mul(self.width().get());
                    let end = high.min(start.saturating_add(self.width().get()).saturating_sub(1));
                    for column in
                        from..=end.min(from.saturating_add(columns.get()).saturating_sub(1))
                    {
                        let class = (column.saturating_sub(start) % columns, class_row);
                        let held = blocks.entry(Place { across, class }).or_default();
                        held.extend((column..=end).step_by(self.step()).map(|site| {
                            (
                                site.saturating_sub(start).saturating_sub(class.0),
                                row.saturating_sub(class_row),
                            )
                        }));
                    }
                    from = end.saturating_add(1);
                }
            }
        }
        blocks
    }

    /// The column stride as an iterator steps by it.
    fn step(self) -> usize {
        // not a repair: a `u32` a `usize` cannot hold is a step past every column.
        usize::try_from(self.stride.0.get()).unwrap_or(usize::MAX)
    }
}

/// Where the sites `wanted` of a block stand in page space, from the block's own first.
fn placed(tiling: &Tiling, wanted: &[(u32, u32)]) -> Vec<Point> {
    wanted
        .iter()
        .map(|&(column, row)| {
            let by = displacement(tiling, column.cast_signed(), row.cast_signed());
            Point::new(by.e, by.f)
        })
        .collect()
}
