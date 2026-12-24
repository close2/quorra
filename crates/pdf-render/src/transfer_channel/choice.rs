//! Which run's function each pixel takes, by ISO 32000-2 §11.7.5.2's topmost object.
//!
//! A pixel takes the highest run that covers it, and what a run covers is known only by drawing its
//! shapes. A draw costs the whole target however little it marks — a surface on the processor, a
//! frame and a read-back on the device — and a page decides how many runs it has: one that
//! alternates two functions mark by mark has as many runs as marks. So a draw answers for as many
//! runs as it can (ADR 9688):
//!
//! - **Runs whose shapes lie in different cells of the target share a draw.** [`Cells`] cuts the
//!   target into squares; a run claims every square its shapes' bounds reach, and a covered pixel
//!   belongs to the run that claimed its square.
//! - **A run that can no longer win anywhere is not drawn.** The number a pixel holds only rises,
//!   so a run under the lowest number held in each of its squares is dropped.
//! - **Runs stacked in the same squares are asked about together.** At the fourth draw, and at each
//!   doubling after it, everything still waiting is drawn at once; a pixel none of it covers is
//!   closed, and a thousand marks under one leave nothing open.
//!
//! What is left to a page is one draw for each run in a stack that shows past the runs above it.

use crate::backend::TargetSpec;
use crate::display_list::{Command, DisplayList};
use crate::reach::MARGIN;

use super::TransferChannel;

/// The most squares a target is cut into. A run's claim is a walk over the squares its shapes
/// reach, so this bounds what a page of large marks costs before anything is drawn.
const MOST_CELLS: usize = 1 << 14;

/// The side of a square in pixels where the target is small enough for it: about the gap between
/// two letters' bounds, so that neighbouring letters share few squares.
const LEAST_SIDE: usize = 4;

/// The draw before which everything waiting is first drawn at once. A page of a few overlapping
/// runs is finished by then and pays for no such draw.
const FIRST_SWEEP: usize = 4;

/// A square no run has claimed, and the floor of one no waiting run can change.
const NONE: u32 = u32::MAX;

/// The target cut into squares.
struct Cells {
    /// The target's width in pixels.
    width: usize,
    /// The target's height in pixels.
    height: usize,
    /// A square's side in pixels.
    side: usize,
    /// How many squares cross the target.
    across: usize,
    /// How many squares stand in it.
    down: usize,
}

/// The squares one shape's bounds reach: columns then rows, each from its first to past its last.
#[derive(Clone, Copy)]
struct Span {
    columns: (usize, usize),
    rows: (usize, usize),
}

impl Cells {
    /// The finest cut of `target` within [`MOST_CELLS`].
    fn of(target: TargetSpec) -> Self {
        let (width, height) = (target.width as usize, target.height as usize);
        let mut side = LEAST_SIDE;
        while width.div_ceil(side).saturating_mul(height.div_ceil(side)) > MOST_CELLS {
            side = side.saturating_mul(2);
        }
        Self {
            width,
            height,
            side,
            across: width.div_ceil(side),
            down: height.div_ceil(side),
        }
    }

    /// How many squares there are.
    fn count(&self) -> usize {
        self.across.saturating_mul(self.down)
    }

    /// The square pixel `index` of the target lies in.
    fn of_pixel(&self, index: usize) -> usize {
        // Neither divisor is zero: a pixel exists, so the width is at least one, and the side is at
        // least `LEAST_SIDE`.
        let column = index.checked_rem(self.width).unwrap_or(0);
        let row = index.checked_div(self.width).unwrap_or(0);
        let square = |along: usize| along.checked_div(self.side).unwrap_or(0);
        square(row)
            .saturating_mul(self.across)
            .saturating_add(square(column))
    }

    /// The squares `shape` may mark, or `None` where it lies outside the target. A shape whose
    /// bounds cannot be stated may mark anywhere.
    fn reached_by(&self, shape: &Command, target: TargetSpec) -> Option<Span> {
        let whole = Span {
            columns: (0, self.across),
            rows: (0, self.down),
        };
        let Some(bounds) = shape.device_bounds(target.transform) else {
            return Some(whole);
        };
        let bounds = bounds.grown(MARGIN);
        let columns = self.squares((bounds.min.x, bounds.max.x), self.width)?;
        let rows = self.squares((bounds.min.y, bounds.max.y), self.height)?;
        Some(Span { columns, rows })
    }

    /// The squares along one axis of `extent` pixels that `low..high` reaches.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "both ends are clamped to the target's extent, which f32 holds exactly, before \
                  they are read as pixels"
    )]
    fn squares(&self, (low, high): (f32, f32), extent: usize) -> Option<(usize, usize)> {
        // A bound that is no number bounds nothing, so it reaches everything.
        if low.is_nan() || high.is_nan() {
            return Some((0, extent.div_ceil(self.side)));
        }
        let within = |at: f32| at.clamp(0.0, extent as f32);
        let first = within(low.floor()) as usize;
        let past = within(high.ceil()) as usize;
        (first < past).then(|| {
            (
                first.checked_div(self.side).unwrap_or(0),
                past.div_ceil(self.side),
            )
        })
    }

    /// Every square of `spans`.
    fn each<'a>(&'a self, spans: &'a [Span]) -> impl Iterator<Item = usize> + 'a {
        spans.iter().flat_map(move |span| {
            (span.rows.0..span.rows.1).flat_map(move |row| {
                let start = row.saturating_mul(self.across);
                (span.columns.0..span.columns.1).map(move |column| start.saturating_add(column))
            })
        })
    }
}

/// A run that has not been drawn: its number and the squares its shapes reach.
struct Waiting {
    number: u32,
    spans: Vec<Span>,
}

/// Which run's function each pixel of `target` takes, by §11.7.5.2's topmost object: an index into
/// `channel.runs()`, or `None` for the page's default. The module comment says how.
pub(super) fn choose<E>(
    channel: &TransferChannel,
    list: &DisplayList,
    target: TargetSpec,
    mut coverage: impl FnMut(&DisplayList) -> Result<Vec<u8>, E>,
) -> Result<Vec<Option<u32>>, E> {
    let pixels = (target.width as usize).saturating_mul(target.height as usize);
    let mut chosen: Vec<Option<u32>> = vec![None; pixels];
    // §14.11.2.1 stops the page's contents before the target's edge on a window, and a mark
    // outside that boundary marks nothing — so it chooses nothing either. It is cut on the
    // coverage rather than inside the shape list, because the backends apply it to the page's
    // own ink at exactly that point.
    let crop = crate::crop_area(list, target);
    let mut draw = |numbers: &mut dyn Iterator<Item = u32>| -> Result<Vec<u8>, E> {
        let shapes = numbers
            .filter_map(|number| channel.runs().get(number as usize))
            .flat_map(|run| run.shapes().iter().cloned())
            .collect();
        let mut drawn = coverage(&list.shape_list(shapes))?;
        if let Some(crop) = crop {
            crate::crop_to_page(&mut drawn, target.width, 0, crop);
        }
        Ok(drawn)
    };

    let cells = Cells::of(target);
    // Topmost first, so that a square goes to the highest run that wants it.
    let mut waiting: Vec<Waiting> = channel
        .runs()
        .iter()
        .enumerate()
        .rev()
        .filter_map(|(number, run)| {
            Some(Waiting {
                number: u32::try_from(number).ok()?,
                spans: run
                    .shapes()
                    .iter()
                    .filter_map(|shape| cells.reached_by(shape, target))
                    .collect(),
            })
        })
        .collect();
    // Whether a waiting run may still cover each pixel; empty while nothing has been asked.
    let mut open: Vec<bool> = Vec::new();
    // For each square, one more than the lowest run held by an open pixel of it, zero where one of
    // them holds none: the least number a run has to have to change anything there.
    let mut floors: Vec<u32> = vec![0; cells.count()];
    let mut asked = 0usize;
    loop {
        waiting.retain(|run| {
            cells
                .each(&run.spans)
                .any(|cell| floors.get(cell).is_some_and(|&floor| floor <= run.number))
        });
        if waiting.is_empty() {
            return Ok(chosen);
        }
        if asked >= FIRST_SWEEP && asked.is_power_of_two() {
            let drawn = draw(&mut waiting.iter().map(|run| run.number))?;
            open = alphas(&drawn).map(|alpha| alpha > 0).collect();
            floors = floors_of(&cells, &chosen, &open);
            asked = asked.saturating_add(1);
            continue;
        }
        let mut owners: Vec<u32> = vec![NONE; cells.count()];
        let mut taken: Vec<u32> = Vec::new();
        waiting.retain(|run| {
            let free = cells
                .each(&run.spans)
                .all(|cell| owners.get(cell).is_some_and(|&owner| owner == NONE));
            if free {
                for cell in cells.each(&run.spans) {
                    if let Some(owner) = owners.get_mut(cell) {
                        *owner = run.number;
                    }
                }
                taken.push(run.number);
            }
            !free
        });
        let drawn = draw(&mut taken.iter().copied())?;
        for (index, (slot, alpha)) in chosen.iter_mut().zip(alphas(&drawn)).enumerate() {
            if alpha == 0 {
                continue;
            }
            let owner = owners.get(cells.of_pixel(index)).copied().unwrap_or(NONE);
            if owner != NONE && slot.is_none_or(|held| held < owner) {
                *slot = Some(owner);
            }
        }
        floors = floors_of(&cells, &chosen, &open);
        asked = asked.saturating_add(1);
    }
}

/// The alpha of each pixel of an RGBA8 raster: §11.7.5.2's `f j` where it is a shape list's.
fn alphas(drawn: &[u8]) -> impl Iterator<Item = u8> {
    drawn.as_chunks::<4>().0.iter().map(|pixel| pixel[3])
}

/// [`choose`]'s floor of every square; [`NONE`] where no pixel of it is open.
fn floors_of(cells: &Cells, chosen: &[Option<u32>], open: &[bool]) -> Vec<u32> {
    let mut floors = vec![NONE; cells.count()];
    for (index, slot) in chosen.iter().enumerate() {
        if open.get(index).is_some_and(|open| !open) {
            continue;
        }
        if let Some(floor) = floors.get_mut(cells.of_pixel(index)) {
            *floor = (*floor).min(slot.map_or(0, |held| held.saturating_add(1)));
        }
    }
    floors
}

#[cfg(test)]
#[expect(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "whole numbers under the page's side of two hundred"
)]
mod tests {
    use std::convert::Infallible;
    use std::sync::Arc;

    use super::choose;
    use crate::{
        BlendMode, Color, Command, DisplayList, FillRule, Paint, Path, PathCommand, Point, Size,
        TargetSpec, TransferBuilder, TransferMap, Transform,
    };

    /// The page's side, in units and in pixels.
    const SIDE: u16 = 200;

    /// A square of `side` units with its lower left corner at `(x, y)`, all whole numbers.
    #[derive(Clone, Copy)]
    struct Square {
        x: u16,
        y: u16,
        side: u16,
    }

    fn fill(square: Square) -> Command {
        let (x, y, side) = (
            f32::from(square.x),
            f32::from(square.y),
            f32::from(square.side),
        );
        let mut path = Path::new();
        path.push(PathCommand::MoveTo(Point::new(x, y)));
        path.push(PathCommand::LineTo(Point::new(x + side, y)));
        path.push(PathCommand::LineTo(Point::new(x + side, y + side)));
        path.push(PathCommand::LineTo(Point::new(x, y + side)));
        path.push(PathCommand::Close);
        Command::Fill {
            path: Arc::new(path),
            transform: Transform::IDENTITY,
            fill_rule: FillRule::NonZero,
            paint: Paint::Solid(Color::BLACK),
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        }
    }

    /// `squares` filled in order, each under the other of two functions than the one before it:
    /// what each pixel chose, and how many times a shape list was drawn.
    fn chosen(squares: &[Square]) -> (Vec<Option<u32>>, usize) {
        let table = |add: u8| std::array::from_fn(|at| (at as u8).wrapping_add(add));
        let maps = [1, 2].map(|add| Arc::new(TransferMap::uniform(table(add))));
        let mut builder = TransferBuilder::default();
        for (square, map) in squares.iter().zip(maps.iter().cycle()) {
            builder.push(Some(Arc::clone(map)), &fill(*square));
        }
        let channel = builder.finish().expect("two functions are stated");
        assert_eq!(channel.runs().len(), squares.len(), "a run for each square");
        let list = DisplayList::new(Size::new(f32::from(SIDE), f32::from(SIDE)));
        let target = TargetSpec::for_page(&list, 1.0, 1 << 20).expect("the target fits");
        let mut asked = 0;
        let chosen = choose(&channel, &list, target, |shapes| {
            asked += 1;
            // A square on whole pixels covers exactly its own bounds.
            let mut drawn = vec![0; usize::from(SIDE) * usize::from(SIDE) * 4];
            for shape in shapes.commands() {
                let bounds = shape.device_bounds(target.transform).expect("a square");
                for row in bounds.min.y as usize..bounds.max.y as usize {
                    for column in bounds.min.x as usize..bounds.max.x as usize {
                        drawn[(row * usize::from(SIDE) + column) * 4 + 3] = 255;
                    }
                }
            }
            Ok::<_, Infallible>(drawn)
        });
        let Ok(chosen) = chosen;
        (chosen, asked)
    }

    /// §11.7.5.2 read off the squares themselves: the last one that contains the pixel.
    fn topmost(squares: &[Square]) -> Vec<Option<u32>> {
        let mut answer = vec![None; usize::from(SIDE) * usize::from(SIDE)];
        for (number, square) in (0u32..).zip(squares) {
            for y in square.y..square.y + square.side {
                for x in square.x..square.x + square.side {
                    let row = usize::from(SIDE - 1 - y);
                    answer[row * usize::from(SIDE) + usize::from(x)] = Some(number);
                }
            }
        }
        answer
    }

    /// A draw costs the whole target, so the number of them is what a page may not decide: two
    /// thousand marks apart from one another take as many as five hundred do.
    #[test]
    fn marks_apart_from_one_another_share_their_draws() {
        let apart = |rows: u16| -> Vec<Square> {
            (0..rows)
                .flat_map(|row| {
                    (0..50).map(move |column| Square {
                        x: column * 4 + 1,
                        y: row * 4 + 1,
                        side: 1,
                    })
                })
                .collect()
        };
        let (few, few_draws) = chosen(&apart(10));
        let (many, many_draws) = chosen(&apart(40));
        assert_eq!(few, topmost(&apart(10)));
        assert_eq!(many, topmost(&apart(40)));
        assert_eq!(few_draws, many_draws, "the draws do not grow with the runs");
        assert!(many_draws <= 4, "2000 runs took {many_draws} draws");
    }

    /// Two thousand marks on top of one another show one of them.
    #[test]
    #[cfg_attr(
        miri,
        ignore = "nineteen minutes under Miri of the code `marks_apart_from_one_another_share_their_draws` \
                  takes there, and arithmetic alone (ADR 6061)"
    )]
    fn marks_under_one_another_are_not_drawn_one_by_one() {
        let stacked = vec![
            Square {
                x: 51,
                y: 77,
                side: 30,
            };
            2000
        ];
        let (got, draws) = chosen(&stacked);
        assert_eq!(got, topmost(&stacked));
        assert!(draws <= 8, "{draws} draws");
    }

    /// Whatever shares a draw, a pixel takes the last mark that covers it.
    #[test]
    #[cfg_attr(
        miri,
        ignore = "eleven minutes under Miri of the code `marks_apart_from_one_another_share_their_draws` \
                  takes there, and arithmetic alone (ADR 6061)"
    )]
    fn every_pixel_takes_the_topmost_mark_over_it() {
        // A linear congruential walk: any spread of overlapping sizes and places will do.
        let mut state = 9688u32;
        let mut next = |below: u16| {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            ((state >> 16) % u32::from(below)) as u16
        };
        let squares: Vec<Square> = (0..300)
            .map(|_| {
                let side = 1 + next(40);
                Square {
                    x: next(SIDE - side),
                    y: next(SIDE - side),
                    side,
                }
            })
            .collect();
        assert_eq!(chosen(&squares).0, topmost(&squares));
    }
}
