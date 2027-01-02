//! Two versions of a page drawn and held against each other dot by dot.
//!
//! The marks say what a renderer is told; only the drawn page says what is to be seen, and only it
//! says whether a picture stored again shows another thing (ADR 11103, points 3 and 4). It is drawn
//! by the processor and in one strip, so that equal input gives equal dots on every machine.
//!
//! **What counts as another dot is argued in ADR 11397** from what storing a scan again with loss
//! does to it, and the constants below are that argument's.

use pdf_render::{
    BlendMode, Command, DisplayList, Medium, Raster, Rect, Size, TargetSpec, Transform,
};
use render_cpu::{CpuRasterizer, Shown};

use crate::budget::Budget;

/// Dots to a point, which is 144 to an inch: a full stop of small type is more than one of them.
const DOTS: f32 = 2.0;

/// How many dots along each side of the square a difference in lightness is averaged over: a point
/// and a half.
const SIDE: usize = 3;

/// The same for a difference in colour alone. A lossy codec keeps half as many samples of colour
/// each way as of lightness, so what it does to them reaches twice as far.
const SIDE_IN_COLOUR: usize = 2 * SIDE;

/// How far the mean of a square has to move, of the 255 steps from black to white, to be a
/// difference: an eighth of the way.
///
/// Ink on an eighth of the square is a dot half a point across, the full stop of six-point type, so
/// no figure or letter is less. The tail that makes a full stop a comma is less in type that small,
/// and is not found in a scan. From the other side, a lossy picture codec keeps the mean of an area
/// and loses its fine detail, which goes up and down within the square and cancels.
const STEPS: i32 = 32;

/// The same of a dot that is not to have changed at all (ADR 11741): of one drawn again from the same letters
/// and lines, a place written out with fewer digits moves the cover by no more than a step or two.
const STEPS_OF_NO_CHANGE: i32 = 4;

/// How far a dot may be from the paper around it and still be paper.
const PAPER: i32 = STEPS;

/// How many dots along each side of the square in which a picture with fewer dots still has to look the
/// same: six points, about a letter (ADR 11739).
///
/// The main stroke of a letter of eight points is an eighth of it, so one that is gone moves its mean by
/// [`STEPS`]. What fewer dots do to a picture is at its edges: they shift by half a new dot at the most,
/// which at 110 to an inch is a twentieth of this square.
const SIDE_OF_A_LETTER: usize = 12;

/// Dots drawn at a time. A page is drawn in bands of this, so that what a drawing holds does not
/// grow with the page.
const BAND: usize = 1 << 21;

/// Most dots held of one page: twice an A0 sheet's. Three bytes are kept for each.
const MOST_DOTS: usize = 1 << 26;

/// How many composited dots are one step of the budget. Laying one mark's colour on a dot is a
/// small part of what drawing a dot costs with all its marks.
const COMPOSITED: u64 = 8;

/// How far from a changed dot, in points, the ink it belongs to is followed. A letter is less than
/// an inch; what goes further is a drawing or a rule, and the change on it is where it is.
const INCH: f32 = 72.0;

/// How thick a ruled line is at the most, in dots: two points, twice what forms are ruled with.
const RULE: usize = 4;

/// How long it is at the least, in dots: an inch.
const RULE_LONG: usize = 144;

/// Most groups of dots kept apart; a page of more is one.
const MOST_GROUPS: usize = 4096;

/// How many dots along each side of the squares in which [`Compared::areas`] looks for what is near: six
/// points, about a letter. Two places with less than such a square of sameness between them are one.
const NEAR: usize = 12;

/// The grid both versions of a page are drawn on: one that holds either, its dots counted from the
/// upper left corner and the page's own lower left corner in the grid's.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Grid {
    width: u32,
    height: u32,
}

impl Grid {
    /// `None` for a page no grid can hold.
    pub(crate) fn over(was: Rect, is: Rect) -> Option<Self> {
        let both = was.union(is);
        Some(Self {
            width: whole(both.max.x * DOTS)?.max(1),
            height: whole(both.max.y * DOTS)?.max(1),
        })
    }

    /// The page this grid is of, in points.
    pub(crate) fn size(self) -> Size {
        Size {
            width: f32_of(self.width) / DOTS,
            height: f32_of(self.height) / DOTS,
        }
    }

    fn target(self) -> TargetSpec {
        TargetSpec {
            width: self.width,
            height: self.height,
            transform: Transform {
                a: DOTS,
                b: 0.0,
                c: 0.0,
                d: -DOTS,
                e: 0.0,
                f: f32_of(self.height),
            },
        }
    }

    /// The whole grid.
    pub(crate) fn all(self) -> Shown {
        Shown {
            left: 0,
            top: 0,
            width: self.width,
            height: self.height,
        }
    }

    /// The dots `area` touches and one square of colour more on each side. `None` where it is off the page.
    pub(crate) fn window(self, area: Rect) -> Option<Shown> {
        let spare = to_f32(SIDE_IN_COLOUR);
        let near = |low: f32| whole((low - spare).max(0.0).floor());
        let left = near(area.min.x * DOTS)?;
        let top = near(f32_of(self.height) - area.max.y * DOTS)?;
        let right = whole(area.max.x * DOTS + spare)?.min(self.width);
        let below = whole(f32_of(self.height) - area.min.y * DOTS + spare)?.min(self.height);
        let (width, height) = (right.checked_sub(left)?, below.checked_sub(top)?);
        (width > 0 && height > 0).then_some(Shown {
            left,
            top,
            width,
            height,
        })
    }
}

/// `length` rounded up to a whole number of dots, where that is one a raster can have.
fn whole(length: f32) -> Option<u32> {
    let up = length.ceil();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "checked to lie between nothing and an extent every `f32` counts exactly"
    )]
    (up >= 0.0 && up <= pdf_render::MAX_EXTENT as f32).then_some(up as u32)
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a number of dots along one side, which `whole` keeps under 2^24"
)]
fn to_f32(dots: usize) -> f32 {
    dots as f32
}

/// A rectangle of dots in a window: the first column and row in it, and the first past it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Dots {
    left: usize,
    top: usize,
    right: usize,
    below: usize,
}

impl Dots {
    fn at(column: usize, row: usize) -> Self {
        Self {
            left: column,
            top: row,
            right: column.saturating_add(1),
            below: row.saturating_add(1),
        }
    }

    fn with(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            below: self.below.max(other.below),
        }
    }

    fn holds(self, column: usize, row: usize) -> bool {
        (self.left..self.right).contains(&column) && (self.top..self.below).contains(&row)
    }
}

/// The squares whose means are held against each other, by the dots along a side.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Squares {
    light: usize,
    /// `None` where a difference in colour alone is none.
    colour: Option<usize>,
    /// How far a mean has to move.
    steps: i32,
}

impl Squares {
    /// Those of ADR 11397.
    const SMALL: Self = Self {
        light: SIDE,
        colour: Some(SIDE_IN_COLOUR),
        steps: STEPS,
    };

    /// None: each dot by itself, for what is not to have changed at all.
    pub(crate) const EVERY_DOT: Self = Self {
        light: 1,
        colour: Some(1),
        steps: STEPS_OF_NO_CHANGE,
    };

    /// Those in which a picture with fewer dots looks the same; `grey` where it lost its colour too.
    pub(crate) fn of_a_letter(grey: bool) -> Self {
        Self {
            light: SIDE_OF_A_LETTER,
            colour: (!grey).then_some(SIDE_OF_A_LETTER),
            steps: STEPS,
        }
    }

    fn largest(self) -> usize {
        self.light.max(self.colour.unwrap_or_default())
    }
}

/// What a page that was blacked out may have lost, in its own space.
#[derive(Debug, Default)]
pub(crate) struct Gone {
    /// Where nothing may be left.
    pub(crate) whole: Vec<Rect>,
    /// The drawings a box cuts. What is left of one is written as the area it covers, so a line that was
    /// drawn to whole dots (ISO 32000-2 §10.7.5) ends within one.
    pub(crate) redrawn: Vec<Rect>,
    /// What the letters paint that no box touches. They stand where they stood, on a drawing that was cut too.
    pub(crate) stay: Vec<Rect>,
}

/// Two drawings of one part of a page.
pub(crate) struct Compared {
    grid: Grid,
    shown: Shown,
    width: usize,
    height: usize,
    /// How light each dot was, on white.
    was: Vec<u8>,
    is: Vec<u8>,
    differs: Vec<bool>,
}

impl Compared {
    /// Draws what `shown` has of both lists. `None` where either cannot be drawn, or the budget
    /// ended first.
    pub(crate) fn of(
        was: &DisplayList,
        is: &DisplayList,
        part: (Grid, Shown),
        medium: Medium,
        budget: &Budget,
    ) -> Option<Self> {
        Self::by(Squares::SMALL, was, is, part, medium, budget)
    }

    /// As [`Self::of`], with the squares `squares`.
    pub(crate) fn by(
        squares: Squares,
        was: &DisplayList,
        is: &DisplayList,
        (grid, shown): (Grid, Shown),
        medium: Medium,
        budget: &Budget,
    ) -> Option<Self> {
        let width = usize::try_from(shown.width).ok()?;
        let height = usize::try_from(shown.height).ok()?;
        let dots = width
            .checked_mul(height)
            .filter(|&dots| dots <= MOST_DOTS)?;
        for list in [was, is] {
            // Read off the marks before anything is drawn, so that a page of ten thousand covers
            // is refused and not drawn. It is the whole page's, of which a window is a part.
            let least = CpuRasterizer::new().least_composited(list, grid.target());
            let part = u64::from(shown.height)
                .saturating_mul(least)
                .checked_div(u64::from(grid.height))?;
            let dots = u64::try_from(dots).ok()?;
            if !budget.spend(dots.saturating_add(part / COMPOSITED)) {
                return None;
            }
        }
        let mut all = Self {
            grid,
            shown,
            width,
            height,
            was: Vec::with_capacity(dots),
            is: Vec::with_capacity(dots),
            differs: Vec::with_capacity(dots),
        };
        let mut drawing_was = Drawing::of(was, grid, medium, budget);
        let mut drawing_is = Drawing::of(is, grid, medium, budget);
        let rows = BAND.checked_div(width)?.max(1);
        let mut top = 0_usize;
        while top < height {
            let below = top.saturating_add(rows).min(height);
            // A dot at the edge of a band is in squares that reach past it.
            let first = top.saturating_sub(squares.largest());
            let last = below.saturating_add(squares.largest()).min(height);
            let band = Shown {
                top: shown.top.checked_add(u32::try_from(first).ok()?)?,
                height: u32::try_from(last.checked_sub(first)?).ok()?,
                ..shown
            };
            let then = drawing_was.band(band)?;
            let now = drawing_is.band(band)?;
            let own = top.checked_sub(first)?.checked_mul(width)?
                ..below.checked_sub(first)?.checked_mul(width)?;
            all.differs.extend_from_slice(
                differing(&then.data, &now.data, width, squares).get(own.clone())?,
            );
            for (kept, drawn) in [(&mut all.was, &then), (&mut all.is, &now)] {
                kept.extend(
                    drawn
                        .data
                        .as_chunks::<4>()
                        .0
                        .get(own.clone())?
                        .iter()
                        .map(|&dot| lightness(dot)),
                );
            }
            top = below;
        }
        Some(all)
    }

    /// The places whose dots differ, but for those `known` holds. Each of `known` that holds one is
    /// told so.
    ///
    /// What the marks and words found is held as they found it: a drawn edge is a dot wider than
    /// the mark, and the place would grow by it into the next word.
    pub(crate) fn places_beside(
        &self,
        known: &[Rect],
        mut seen: impl FnMut(usize),
        budget: &Budget,
    ) -> Option<Vec<Rect>> {
        let mut left = self.differs.clone();
        for (at, area) in known.iter().enumerate() {
            let Some(inside) = self.dots_of(*area) else {
                continue;
            };
            let mut any = false;
            for row in inside.top..inside.below {
                let columns = self.at(inside.left, row)..self.at(inside.right, row);
                if !budget.spend(1) {
                    return None;
                }
                any |= self
                    .differs
                    .get(columns.clone())
                    .is_some_and(|dots| dots.contains(&true));
                left.get_mut(columns)?.fill(false);
            }
            if any {
                seen(at);
            }
        }
        let groups = self.groups(&left);
        Some(groups.into_iter().map(|dots| self.area(dots)).collect())
    }

    /// The places whose dots differ, near ones taken together: a word set in another font is one place and
    /// not one for each stroke. The page is ruled into squares of [`NEAR`] dots, and squares that hold a
    /// differing dot and touch, corners included, are one place, as large as the dots in it.
    pub(crate) fn areas(&self) -> Vec<Rect> {
        self.areas_of(&self.differs)
    }

    /// As [`Self::areas`], of the dots that differ in `also` too or, where there is one, in `or`. All are
    /// of one page.
    pub(crate) fn areas_also_in(&self, also: &Self, or: Option<&Self>) -> Vec<Rect> {
        let in_or = |at: usize| or.is_some_and(|or| or.differs.get(at) == Some(&true));
        let marked: Vec<bool> = (self.differs.iter().zip(&also.differs).enumerate())
            .map(|(at, (&own, &also))| own && (also || in_or(at)))
            .collect();
        self.areas_of(&marked)
    }

    /// The places whose dots differ though `gone` does not say they would. Each of its areas reaches one dot
    /// further than it says: an edge that falls within a dot colours all of it, and the next one where the
    /// sum is rounded.
    pub(crate) fn areas_outside(&self, gone: &Gone) -> Vec<Rect> {
        let mut marked = self.differs.clone();
        let mut letters = vec![false; marked.len()];
        for area in &gone.stay {
            self.fill(&mut letters, *area, true, 0.0);
        }
        let mut redrawn = vec![false; marked.len()];
        for area in &gone.redrawn {
            self.fill(&mut redrawn, *area, true, 1.0);
        }
        for (at, dot) in marked.iter_mut().enumerate().filter(|(_, dot)| **dot) {
            *dot = redrawn.get(at) != Some(&true)
                || letters.get(at) == Some(&true)
                || !self.is_an_edge_that_moved(at);
        }
        for area in &gone.whole {
            self.fill(&mut marked, *area, false, 1.0);
        }
        self.areas_of(&marked)
    }

    /// Gives the dots of `area`, and of `further` dots around it, the value `to`.
    fn fill(&self, dots: &mut [bool], area: Rect, to: bool, further: f32) {
        let within = |length: f32, most: usize| {
            whole(length.max(0.0))
                .and_then(|dots| usize::try_from(dots).ok())
                .map_or(most, |dots| dots.min(most))
        };
        let height = f32_of(self.grid.height);
        let inside = Dots {
            left: within((area.min.x * DOTS).floor() - further, self.width),
            top: within(height - (area.max.y * DOTS).ceil() - further, self.height),
            right: within((area.max.x * DOTS).ceil() + further, self.width),
            below: within(height - (area.min.y * DOTS).floor() + further, self.height),
        };
        for at in self.dots_in(inside) {
            if let Some(dot) = dots.get_mut(at) {
                *dot = to;
            }
        }
    }

    /// Whether the dot at `at` is in both drawings as light as it could be if an edge there had moved by less
    /// than a dot: no lighter and no darker than what stands around it in the other one. Of a line that is
    /// gone nothing stands around it, and it is none.
    fn is_an_edge_that_moved(&self, at: usize) -> bool {
        let Some((column, row)) = self.place_of(at) else {
            return false;
        };
        [(&self.was, &self.is), (&self.is, &self.was)]
            .iter()
            .all(|(own, other)| {
                let Some(own) = own.get(at).copied().map(i32::from) else {
                    return false;
                };
                let around = || {
                    (self.around(column, row))
                        .filter_map(|at| other.get(at).copied().map(i32::from))
                };
                let (least, most) = (around().min(), around().max());
                least.is_some_and(|least| own >= least.saturating_sub(STEPS))
                    && most.is_some_and(|most| own <= most.saturating_add(STEPS))
            })
    }

    fn areas_of(&self, marked: &[bool]) -> Vec<Rect> {
        let (across, down) = (self.width.div_ceil(NEAR), self.height.div_ceil(NEAR));
        let mut squares: Vec<Option<Dots>> = vec![None; across.saturating_mul(down)];
        for (at, _) in marked.iter().enumerate().filter(|(_, dot)| **dot) {
            let Some((column, row)) = self.place_of(at) else {
                continue;
            };
            let square = (row / NEAR)
                .saturating_mul(across)
                .saturating_add(column / NEAR);
            if let Some(held) = squares.get_mut(square) {
                let one = Dots::at(column, row);
                *held = Some(held.map_or(one, |all| all.with(one)));
            }
        }
        let mut places = Vec::new();
        let mut next = Vec::new();
        for start in 0..squares.len() {
            next.push(start);
            let mut place: Option<Dots> = None;
            while let Some(at) = next.pop() {
                let Some(held) = squares.get_mut(at).and_then(Option::take) else {
                    continue;
                };
                place = Some(place.map_or(held, |all| all.with(held)));
                let Some((column, row)) = at.checked_rem(across).zip(at.checked_div(across)) else {
                    continue;
                };
                for beside in row.saturating_sub(1)..row.saturating_add(2).min(down) {
                    let first = beside.saturating_mul(across);
                    let columns = column.saturating_sub(1)..column.saturating_add(2).min(across);
                    next.extend(columns.map(|column| first.saturating_add(column)));
                }
            }
            places.extend(place);
        }
        places.into_iter().map(|dots| self.area(dots)).collect()
    }

    /// As [`Self::places_beside`] with nothing known, each place grown to the whole letter or sign
    /// its dots are part of in either version.
    ///
    /// A picture has no words to grow to, and a 1 made a 9 differs in three strokes of it that do
    /// not touch.
    pub(crate) fn places_in_a_picture(&self, budget: &Budget) -> Option<Vec<Rect>> {
        let groups = self.groups(&self.differs);
        let mut places: Vec<Dots> = Vec::with_capacity(groups.len());
        for group in groups {
            if places.iter().any(|&place| place.with(group) == place) {
                continue;
            }
            let mut grown = group;
            for version in [&self.was, &self.is] {
                if let Some(ink) = self.ink_through(group, version, budget)? {
                    grown = grown.with(ink);
                }
            }
            places.push(grown);
        }
        Some(places.into_iter().map(|dots| self.area(dots)).collect())
    }

    /// Whether anything the earlier version showed in `area` is drawn otherwise in `over`, which
    /// shows both versions with what lies over them, though the page beneath is the same there.
    pub(crate) fn is_covered(&self, over: &Self, area: Rect) -> bool {
        let Some(within) = self.dots_of(area) else {
            return false;
        };
        let paper = self.paper(within, &self.was);
        self.dots_in(within).any(|at| {
            over.differs.get(at) == Some(&true)
                && self.differs.get(at) == Some(&false)
                && is_ink(self.was.get(at), paper)
                && !self.is_on_a_rule(at, paper)
        })
    }

    /// Whether the ink the earlier version showed at `at` is a ruled line's, the kind a form prints for
    /// somebody to write or to sign on: an inch long at the least and [`RULE`] dots thick at the most.
    ///
    /// Whoever signs on the line crosses it, and takes nothing from what was said. No letter and no
    /// figure has a stroke of that shape, and one that stands on the line is thicker there.
    fn is_on_a_rule(&self, at: usize, paper: i32) -> bool {
        let Some((column, row)) = self.place_of(at) else {
            return false;
        };
        let ink = |column: usize, row: usize| {
            column < self.width
                && row < self.height
                && is_ink(self.was.get(self.at(column, row)), paper)
        };
        let run = |step: &dyn Fn(usize) -> Option<(usize, usize)>| {
            (1..=RULE_LONG)
                .take_while(|&by| step(by).is_some_and(|(column, row)| ink(column, row)))
                .count()
        };
        let across = run(&|by| Some((column.checked_sub(by)?, row)))
            .saturating_add(run(&|by| Some((column.checked_add(by)?, row))))
            .saturating_add(1);
        let up = run(&|by| Some((column, row.checked_sub(by)?)))
            .saturating_add(run(&|by| Some((column, row.checked_add(by)?))))
            .saturating_add(1);
        (across >= RULE_LONG && up <= RULE) || (up >= RULE_LONG && across <= RULE)
    }

    /// Takes away the dots that differ in `page` too: they are the page's own and not of what lies
    /// over it.
    pub(crate) fn without(mut self, page: &Self) -> Self {
        for (over, own) in self.differs.iter_mut().zip(&page.differs) {
            *over &= !own;
        }
        self
    }

    fn at(&self, column: usize, row: usize) -> usize {
        row.saturating_mul(self.width).saturating_add(column)
    }

    fn dots_in(&self, area: Dots) -> impl Iterator<Item = usize> {
        (area.top..area.below)
            .flat_map(move |row| (area.left..area.right).map(move |column| (column, row)))
            .map(|(column, row)| self.at(column, row))
    }

    /// The dots of this window `area` touches, and a square's side around it.
    fn dots_of(&self, area: Rect) -> Option<Dots> {
        let window = self.grid.window(area)?;
        let within = |at: u32, first: u32, most: usize| {
            usize::try_from(at.saturating_sub(first)).map_or(most, |at| at.min(most))
        };
        let right = window.left.saturating_add(window.width);
        let below = window.top.saturating_add(window.height);
        Some(Dots {
            left: within(window.left, self.shown.left, self.width),
            top: within(window.top, self.shown.top, self.height),
            right: within(right, self.shown.left, self.width),
            below: within(below, self.shown.top, self.height),
        })
    }

    /// Where `dots` lie on the page.
    fn area(&self, dots: Dots) -> Rect {
        let across = |column: usize| (f32_of(self.shown.left) + to_f32(column)) / DOTS;
        let up =
            |row: usize| (f32_of(self.grid.height) - f32_of(self.shown.top) - to_f32(row)) / DOTS;
        Rect {
            min: pdf_render::Point::new(across(dots.left), up(dots.below)),
            max: pdf_render::Point::new(across(dots.right), up(dots.top)),
        }
    }

    /// The dots of `marked` that touch, corners included, group by group.
    fn groups(&self, marked: &[bool]) -> Vec<Dots> {
        let mut left = marked.to_vec();
        let mut groups: Vec<Dots> = Vec::new();
        let mut from = 0;
        let mut next = Vec::new();
        while let Some(found) = left
            .get(from..)
            .and_then(|rest| rest.iter().position(|&dot| dot))
        {
            let start = from.saturating_add(found);
            from = start;
            let mut group: Option<Dots> = None;
            next.push(start);
            while let Some(at) = next.pop() {
                if !left.get_mut(at).is_some_and(std::mem::take) {
                    continue;
                }
                let Some((column, row)) = self.place_of(at) else {
                    continue;
                };
                let one = Dots::at(column, row);
                group = Some(group.map_or(one, |all| all.with(one)));
                next.extend(
                    self.around(column, row)
                        .filter(|&at| left.get(at) == Some(&true)),
                );
            }
            groups.extend(group);
            if groups.len() > MOST_GROUPS {
                let rest = left.iter().enumerate().filter(|(_, dot)| **dot);
                let rest = rest.filter_map(|(at, _)| self.place_of(at));
                return groups
                    .iter()
                    .copied()
                    .chain(rest.map(|(column, row)| Dots::at(column, row)))
                    .reduce(Dots::with)
                    .into_iter()
                    .collect();
            }
        }
        groups
    }

    /// The column and row of the dot kept at `at`.
    fn place_of(&self, at: usize) -> Option<(usize, usize)> {
        Some((at.checked_rem(self.width)?, at.checked_div(self.width)?))
    }

    /// The eight dots around one, and itself, where the window has them.
    fn around(&self, column: usize, row: usize) -> impl Iterator<Item = usize> {
        self.dots_in(Dots {
            left: column.saturating_sub(1),
            top: row.saturating_sub(1),
            right: column.saturating_add(2).min(self.width),
            below: row.saturating_add(2).min(self.height),
        })
    }

    /// How far the ink of `version` reaches that the differing dots of `group` touch or are.
    /// `Some(None)` where it goes on past an inch, `None` where the budget ended.
    #[expect(
        clippy::option_option,
        reason = "no end to the ink and no end to the work are two answers"
    )]
    fn ink_through(&self, group: Dots, version: &[u8], budget: &Budget) -> Option<Option<Dots>> {
        let spare = whole(INCH * DOTS)
            .and_then(|dots| usize::try_from(dots).ok())
            .unwrap_or_default();
        let within = Dots {
            left: group.left.saturating_sub(spare),
            top: group.top.saturating_sub(spare),
            right: group.right.saturating_add(spare).min(self.width),
            below: group.below.saturating_add(spare).min(self.height),
        };
        let edge = |column: usize, row: usize| {
            column == within.left && within.left > 0
                || row == within.top && within.top > 0
                || column.saturating_add(1) == within.right && within.right < self.width
                || row.saturating_add(1) == within.below && within.below < self.height
        };
        let area = within
            .right
            .saturating_sub(within.left)
            .saturating_mul(within.below.saturating_sub(within.top));
        if !budget.spend(u64::try_from(area).unwrap_or(u64::MAX)) {
            return None;
        }
        let paper = self.paper(within, version);
        let mut met = vec![false; area];
        let mut next: Vec<usize> = self
            .dots_in(group)
            .filter(|&at| self.differs.get(at) == Some(&true) && is_ink(version.get(at), paper))
            .collect();
        let mut reach: Option<Dots> = None;
        while let Some(at) = next.pop() {
            let Some((column, row)) = self.place_of(at) else {
                continue;
            };
            let here = row
                .saturating_sub(within.top)
                .saturating_mul(within.right.saturating_sub(within.left))
                .saturating_add(column.saturating_sub(within.left));
            if !within.holds(column, row) || met.get(here) != Some(&false) {
                continue;
            }
            if let Some(met) = met.get_mut(here) {
                *met = true;
            }
            if edge(column, row) {
                return Some(None);
            }
            let one = Dots::at(column, row);
            reach = Some(reach.map_or(one, |all| all.with(one)));
            next.extend(
                self.around(column, row)
                    .filter(|&at| is_ink(version.get(at), paper)),
            );
        }
        Some(reach)
    }

    /// How light the paper of `area` is: the shade most of its dots are near to.
    fn paper(&self, area: Dots, version: &[u8]) -> i32 {
        const SHADES: usize = 16;
        let mut counted = [(0_u32, 0_u32); SHADES];
        for at in self.dots_in(area) {
            let light = version.get(at).copied().unwrap_or(u8::MAX);
            if let Some((dots, sum)) = counted.get_mut(usize::from(light) / SHADES) {
                *dots = dots.saturating_add(1);
                *sum = sum.saturating_add(u32::from(light));
            }
        }
        counted
            .into_iter()
            .max_by_key(|&(dots, _)| dots)
            .and_then(|(dots, sum)| sum.checked_div(dots))
            .and_then(|mean| i32::try_from(mean).ok())
            .unwrap_or(i32::from(u8::MAX))
    }
}

fn is_ink(light: Option<&u8>, paper: i32) -> bool {
    light.is_some_and(|&light| i32::from(light).saturating_sub(paper).abs() >= PAPER)
}

pub(crate) fn f32_of(dots: u32) -> f32 {
    usize::try_from(dots).map_or(f32::MAX, to_f32)
}

/// One version being drawn, band by band by one rasteriser, which keeps the pictures it has made
/// smaller.
struct Drawing<'a> {
    list: &'a DisplayList,
    grid: Grid,
    rasterizer: CpuRasterizer,
}

impl<'a> Drawing<'a> {
    fn of(list: &'a DisplayList, grid: Grid, medium: Medium, budget: &Budget) -> Self {
        let mut rasterizer = CpuRasterizer::new().with_strips(1).with_medium(medium);
        if let Some(interrupt) = budget.interrupt() {
            rasterizer = rasterizer.interruptible(interrupt.clone());
        }
        Self {
            list,
            grid,
            rasterizer,
        }
    }

    /// The rows `shown`. What the renderer refuses is not drawn, and why does not change the
    /// answer: that page cannot be judged.
    fn band(&mut self, shown: Shown) -> Option<Raster> {
        self.rasterizer
            .rasterize_window(self.list, self.grid.target(), shown)
            .ok()
    }
}

/// `picture`, a picture's mark, alone on a page of the size `page`, laid on fully and not cut.
///
/// What is asked is whether the picture is another one, which a mark lying over it does not change.
pub(crate) fn alone(page: Size, picture: &Command) -> Option<DisplayList> {
    let Command::Image {
        image, transform, ..
    } = picture
    else {
        return None;
    };
    let mut list = DisplayList::new(page);
    list.push(Command::Image {
        image: image.clone(),
        transform: *transform,
        alpha: 1.0,
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    });
    Some(list)
}

/// How light a dot is, how far it leans to blue and to red, and how much of it there is, each in the
/// 255 steps of a channel: the parts a lossy codec stores a picture in, by the weights of ITU-R
/// BT.601 in 256ths.
///
/// The dot's colour counts by how much of it there is, for that is how it lies on the page.
fn parts([red, green, blue, alpha]: [u8; 4]) -> [i32; 4] {
    let of = |shade: u8| {
        if alpha == u8::MAX {
            return i32::from(shade);
        }
        let product = u16::from(shade).saturating_mul(u16::from(alpha));
        i32::from(product.checked_div(u16::from(u8::MAX)).unwrap_or_default())
    };
    let (red, green, blue) = (of(red), of(green), of(blue));
    let weighed = |r: i32, g: i32, b: i32| {
        red.saturating_mul(r)
            .saturating_add(green.saturating_mul(g))
            .saturating_add(blue.saturating_mul(b))
            / 256
    };
    [
        weighed(77, 150, 29),
        weighed(-43, -85, 128),
        weighed(128, -107, -21),
        i32::from(alpha),
    ]
}

/// How light a dot looks on white.
fn lightness(dot: [u8; 4]) -> u8 {
    let [light, _, _, alpha] = parts(dot);
    let through = i32::from(u8::MAX).saturating_sub(alpha);
    u8::try_from(light.saturating_add(through)).unwrap_or(u8::MAX)
}

/// Which dots of two drawings `width` wide differ: those that moved by [`Squares::steps`] or more in a
/// square whose mean moved by as much, in the same part and the same way.
fn differing(was: &[u8], is: &[u8], width: usize, squares: Squares) -> Vec<bool> {
    let (was, is) = (was.as_chunks::<4>().0, is.as_chunks::<4>().0);
    let mut differs = vec![false; was.len()];
    let rows = was
        .chunks_exact(width.max(1))
        .zip(is.chunks_exact(width.max(1)));
    // The last rows of differences, the newest last, and an empty one where nothing differs.
    let most = squares.largest();
    let mut held = vec![Vec::new(); most];
    for (row, (then, now)) in rows.enumerate() {
        held.rotate_left(1);
        let Some(newest) = held.last_mut() else {
            break; // Squares of no extent hold no difference.
        };
        newest.clear();
        if then != now {
            newest.extend(then.iter().zip(now).map(|(&then, &now)| {
                let ([light, blue, red, alpha], now) = (parts(then), parts(now));
                [
                    now[0].saturating_sub(light),
                    now[1].saturating_sub(blue),
                    now[2].saturating_sub(red),
                    now[3].saturating_sub(alpha),
                ]
            }));
        }
        let Squares {
            light,
            colour,
            steps,
        } = squares;
        let sides = [Some(light), colour, colour, Some(light)];
        for (part, side) in (0_usize..).zip(sides) {
            let Some(side) = side else {
                continue;
            };
            let below = row.saturating_add(1);
            if let (Some(first), Some(rows)) = (
                below.checked_sub(side),
                held.get(most.saturating_sub(side)..),
            ) {
                mark_squares((part, side, steps), rows, first, width, &mut differs);
            }
        }
    }
    differs
}

/// Marks what moved in the squares of `side` rows from `first` on, whose differences are `held`.
fn mark_squares(
    (part, side, steps): (usize, usize, i32),
    held: &[Vec<[i32; 4]>],
    first: usize,
    width: usize,
    differs: &mut [bool],
) {
    if held.iter().all(Vec::is_empty) {
        return;
    }
    let moved = |row: &Vec<[i32; 4]>, at: usize| {
        row.get(at)
            .and_then(|dot| dot.get(part))
            .copied()
            .unwrap_or_default()
    };
    let column = |at: usize| held.iter().map(|row| moved(row, at)).sum::<i32>();
    let enough = i32::try_from(side.saturating_mul(side))
        .unwrap_or(i32::MAX)
        .saturating_mul(steps);
    let mut sum = 0_i32;
    for at in 0..width {
        sum = sum.saturating_add(column(at));
        let Some(from) = at.saturating_add(1).checked_sub(side) else {
            continue;
        };
        if sum.abs() >= enough {
            for (down, row) in held.iter().enumerate() {
                let start = first.saturating_add(down).saturating_mul(width);
                for across in from..=at {
                    let moved = moved(row, across);
                    if moved.abs() >= steps
                        && moved.signum() == sum.signum()
                        && let Some(dot) = differs.get_mut(start.saturating_add(across))
                    {
                        *dot = true;
                    }
                }
            }
        }
        sum = sum.saturating_sub(column(from));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use pdf_render::{
        BlendMode, Color, Command, DisplayList, FillRule, Interrupt, Medium, Paint, Path,
        PathCommand, Point, Rect, Size, Transform,
    };

    use super::{Compared, Grid, SIDE, SIDE_IN_COLOUR, Squares, differing};
    use crate::budget::Budget;

    const WIDTH: usize = 12;

    /// `WIDTH` by `WIDTH` dots, each of the colour `of` gives for its column and row.
    fn drawing(of: impl Fn(usize, usize) -> [u8; 3]) -> Vec<u8> {
        (0..WIDTH * WIDTH)
            .flat_map(|at| {
                let [red, green, blue] = of(at % WIDTH, at / WIDTH);
                [red, green, blue, u8::MAX]
            })
            .collect()
    }

    fn differ(of: impl Fn(usize, usize) -> [u8; 3]) -> usize {
        let paper = drawing(|_, _| [128; 3]);
        let differs = differing(&paper, &drawing(of), WIDTH, Squares::SMALL);
        differs.into_iter().filter(|&dot| dot).count()
    }

    /// ADR 11397: what goes up and down within the square is what a codec leaves out, however much
    /// it is, and what goes one way is a sign, although it is less at each dot.
    #[test]
    fn a_difference_counts_where_an_area_moves_and_not_where_dots_do() {
        let grid = |light: u8| {
            move |x: usize, y: usize| {
                if (x + y).is_multiple_of(2) {
                    [128 + light; 3]
                } else {
                    [128 - light; 3]
                }
            }
        };
        assert_eq!(differ(grid(100)), 0);
        let within = |x, y, side| (4..4 + side).contains(&x) && (4..4 + side).contains(&y);
        let square = |light: u8| {
            move |x, y| {
                if within(x, y, SIDE) {
                    [128 + light; 3]
                } else {
                    [128; 3]
                }
            }
        };
        assert_eq!(differ(square(33)), SIDE * SIDE);
        assert_eq!(differ(square(30)), 0);
        // One dot of nine: the mean moves by a ninth of it.
        assert_eq!(
            differ(|x, y| if (x, y) == (5, 5) { [255; 3] } else { [128; 3] }),
            0
        );
    }

    /// Two colours as light as one another differ where they cover the square a codec keeps of
    /// colour, and not in one of lightness.
    #[test]
    fn a_difference_in_colour_alone_is_asked_of_a_larger_square() {
        // As light as the grey: 77 * 128 less in red is 150 * 65.7 more in green.
        let green = [0, 194, 128];
        let within = |x, y, side| (3..3 + side).contains(&x) && (3..3 + side).contains(&y);
        let patch = |side| move |x, y| if within(x, y, side) { green } else { [128; 3] };
        assert_eq!(differ(patch(SIDE)), 0);
        assert_eq!(
            differ(patch(SIDE_IN_COLOUR)),
            SIDE_IN_COLOUR * SIDE_IN_COLOUR
        );
    }

    fn page(marks: &[Rect]) -> DisplayList {
        let mut list = DisplayList::new(Size {
            width: 1200.0,
            height: 2400.0,
        });
        for mark in marks {
            let mut path = Path::new();
            path.push(PathCommand::MoveTo(mark.min));
            path.push(PathCommand::LineTo(Point::new(mark.max.x, mark.min.y)));
            path.push(PathCommand::LineTo(mark.max));
            path.push(PathCommand::LineTo(Point::new(mark.min.x, mark.max.y)));
            path.push(PathCommand::Close);
            list.push(Command::Fill {
                path: Arc::new(path),
                transform: Transform::IDENTITY,
                fill_rule: FillRule::NonZero,
                paint: Paint::Solid(Color::rgb(0.0, 0.0, 0.0)),
                clip: None,
                mask: None,
                blend: BlendMode::Normal,
            });
        }
        list
    }

    fn compared(was: &DisplayList, is: &DisplayList, budget: &Budget) -> Option<Compared> {
        let grid = Grid::over(was.page_bounds(), is.page_bounds())?;
        Compared::of(was, is, (grid, grid.all()), Medium::PAGE_ONLY, budget)
    }

    /// A page of 2400 by 4800 dots is drawn in six bands, and a mark a border goes through is one
    /// place, where it stands.
    #[test]
    fn a_large_page_is_drawn_in_bands_that_do_not_show() {
        let mark = Rect::from_corners(Point::new(100.0, 10.0), Point::new(110.0, 2300.0));
        let budget = Budget::default();
        let places = compared(&page(&[]), &page(&[mark]), &budget)
            .and_then(|compared| compared.places_beside(&[], |_| {}, &budget));
        assert_eq!(places, Some(vec![mark]));
    }

    /// Two marks a letter apart are one place, and one further off is another. Each is as large as its dots.
    #[test]
    fn what_is_near_is_one_place() {
        let mark = |x: f32| Rect::from_corners(Point::new(x, 100.0), Point::new(x + 4.0, 108.0));
        let budget = Budget::default();
        let marks = [mark(100.0), mark(108.0), mark(200.0)];
        let places = compared(&page(&[]), &page(&marks), &budget).map(|compared| compared.areas());
        let first = Rect::from_corners(Point::new(100.0, 100.0), Point::new(112.0, 108.0));
        assert_eq!(places, Some(vec![first, mark(200.0)]));
        let same = compared(&page(&marks), &page(&marks), &budget).map(|compared| compared.areas());
        assert_eq!(same, Some(Vec::new()));
    }

    /// A spent budget and a raised interrupt give no answer rather than no difference.
    #[test]
    fn what_is_not_drawn_to_the_end_is_no_answer() {
        let list = page(&[]);
        assert!(compared(&list, &list, &Budget::new(1 << 20, None)).is_none());
        let interrupt = Interrupt::new();
        interrupt.raise();
        let stopped = Budget::default().interruptible(interrupt);
        assert!(compared(&list, &list, &stopped).is_none());
    }
}
