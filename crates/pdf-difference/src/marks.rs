//! The marks of a page — what the interpreter tells a renderer to draw — and which of them another
//! version does not have, or draws in another order.
//!
//! **A mark is the same where the same shape lands in the same place with the same paint**, not
//! where the file says it in the same words: a page another program set anew, word by word and with
//! other operators, has the same marks (ADR 11103's trial, document 23). So a shape is compared
//! after its transform, a clip that holds the whole mark is no clip, and marks are matched whatever
//! their order. Order is then looked at by itself, because it decides what covers what: two marks
//! that change places are a difference where they overlap and nowhere else.

use std::collections::HashMap;
use std::hash::{Hash as _, Hasher as _};

use pdf_render::{
    ClipId, Command, DisplayList, Paint, Path, PathCommand, Point, Rect, SoftMask, SoftMaskId,
    Stroke, Transform, marked_bounds,
};

use crate::budget::Budget;
use crate::place::{Finding, overlap};

/// How far, in points, a corner of a shape may lie from where it lay.
///
/// Numbers written anew are rounded anew: producers write two to four decimals. A hundredth of a
/// point is a seven-thousandth of an inch, less than a dot of any screen and of most printers.
const TOLERANCE: f32 = 0.01;

/// How far a component of a colour, an opacity or a matrix may differ: half of what one step of the
/// eight bits of a screen's channel is.
const SHADE: f32 = 0.5 / 255.0;

/// How wide and high, in points, the squares are that marks are filed by.
///
/// A mark is looked for among those whose lower left corner is in its own square or, where it stands
/// at the square's edge, in the next. A page of twenty thousand equal dots that all moved is then
/// asked about dot by dot, and not each dot about every other.
const SQUARE: f32 = 1.0;

/// Most groups inside one another that are looked into. Past it a group that differs is one place.
const DEEPEST_GROUP: usize = 16;

/// The marks two versions are compared by: each version's list, and the part of its commands that
/// is asked about.
pub(crate) struct Side<'a> {
    pub(crate) list: &'a DisplayList,
    pub(crate) commands: &'a [Command],
}

/// One mark that can be seen, and where.
struct Mark<'a> {
    command: &'a Command,
    /// What of it lies inside its clip and the page.
    area: Rect,
    /// Its clip, where that cuts something off.
    clip: Option<ClipId>,
    key: u64,
}

/// What the marks of two versions come to.
#[derive(Default)]
pub(crate) struct Differences<'a> {
    /// Where they differ.
    pub(crate) found: Vec<Finding>,
    /// The pictures that stand where a picture stood and are made of other samples. Whether they
    /// show another thing is for the drawn picture to say ([`crate::dots`]).
    pub(crate) stored_again: Vec<StoredAgain<'a>>,
}

impl Differences<'_> {
    fn is_empty(&self) -> bool {
        self.found.is_empty() && self.stored_again.is_empty()
    }
}

/// A picture in both versions, and what of it is inside its clip and the page.
pub(crate) struct StoredAgain<'a> {
    pub(crate) was: &'a Command,
    pub(crate) is: &'a Command,
    pub(crate) area: Rect,
}

/// The places where the marks of two versions differ. `None` where the budget ended first.
pub(crate) fn differences<'a>(
    was: &Side<'a>,
    is: &Side<'a>,
    budget: &'a Budget,
) -> Option<Differences<'a>> {
    Comparer {
        was: was.list,
        is: is.list,
        clips: HashMap::new(),
        masks: HashMap::new(),
        budget,
    }
    .differences(was.commands, is.commands, DEEPEST_GROUP)
}

struct Comparer<'a> {
    was: &'a DisplayList,
    is: &'a DisplayList,
    /// Which clip of one list is which of the other.
    clips: HashMap<(ClipId, ClipId), bool>,
    masks: HashMap<(SoftMaskId, SoftMaskId), bool>,
    budget: &'a Budget,
}

impl<'a> Comparer<'a> {
    fn differences(
        &mut self,
        was: &'a [Command],
        is: &'a [Command],
        depth: usize,
    ) -> Option<Differences<'a>> {
        let was = marks(self.was, was);
        let is = marks(self.is, is);
        let budget = self.budget;
        let mut stood = Stood::of(&was);
        let mut pairs = Vec::new();
        let mut added = Vec::new();
        for (now, mark) in is.iter().enumerate() {
            let same = |then: usize| {
                was.get(then)
                    .is_some_and(|before| self.is_the_same(before, mark))
            };
            match stood.take(mark, budget, same)? {
                Some(then) => pairs.push((then, now)),
                None => added.push((now, mark)),
            }
        }
        let mut stored_again = Vec::new();
        let mut only_now = Vec::new();
        for (now, mark) in added {
            let is_a_picture = matches!(mark.command, Command::Image { .. });
            let stands = |then: usize| {
                was.get(then)
                    .is_some_and(|before| self.stands_where(before, mark))
            };
            let then = if is_a_picture {
                stood.take(mark, budget, stands)?
            } else {
                None
            };
            match then.and_then(|then| Some((then, was.get(then)?))) {
                Some((then, before)) => {
                    pairs.push((then, now));
                    stored_again.push(StoredAgain {
                        was: before.command,
                        is: mark.command,
                        area: mark.area,
                    });
                }
                None => only_now.push(mark),
            }
        }
        let removed = stood.left();
        let removed: Vec<&Mark<'_>> = removed.iter().filter_map(|&at| was.get(at)).collect();

        let mut differences = self.unmatched(&removed, &only_now, depth)?;
        differences.stored_again.extend(stored_again);
        differences
            .found
            .extend(self.drawn_in_another_order(&was, &is, pairs)?);
        Some(differences)
    }

    /// The marks only one version has, looking into groups that differ in what they hold alone.
    fn unmatched(
        &mut self,
        removed: &[&Mark<'a>],
        added: &[&Mark<'a>],
        depth: usize,
    ) -> Option<Differences<'a>> {
        let group = |mark: &&&Mark<'a>| matches!(mark.command, Command::Group { .. });
        let before: Vec<_> = removed.iter().filter(group).collect();
        let after: Vec<_> = added.iter().filter(group).collect();
        let mut all = Differences::default();
        let mut looked_into = false;
        if before.len() == after.len() && !before.is_empty() && depth > 0 {
            looked_into = true;
            for (then, now) in before.iter().zip(&after) {
                if let (Command::Group { commands: was, .. }, Command::Group { commands: is, .. }) =
                    (then.command, now.command)
                    && self.are_alike_as_groups(then, now)
                {
                    let inside = self.differences(was, is, depth.saturating_sub(1))?;
                    if !inside.is_empty() {
                        all.found.extend(inside.found);
                        all.stored_again.extend(inside.stored_again);
                        continue;
                    }
                }
                all.found.extend([finding(then), finding(now)]);
            }
        }
        all.found.extend(
            removed
                .iter()
                .chain(added)
                .filter(|mark| !(looked_into && group(mark)))
                .map(|mark| finding(mark)),
        );
        Some(all)
    }

    /// Where two marks both versions have are drawn the other way round and overlap.
    ///
    /// The pairs that keep their order are the longest run that rises in both versions; only the
    /// others can have passed anything.
    fn drawn_in_another_order(
        &self,
        was: &[Mark<'_>],
        is: &[Mark<'_>],
        mut pairs: Vec<(usize, usize)>,
    ) -> Option<Vec<Finding>> {
        pairs.sort_unstable();
        let mut found = Vec::new();
        for (then, now) in out_of_order(&pairs) {
            let (Some(mark), Some(moved)) = (was.get(then), is.get(now)) else {
                continue;
            };
            for &(other_then, other_now) in &pairs {
                if !self.budget.step() {
                    return None;
                }
                if (then < other_then) == (now < other_now) || then == other_then {
                    continue;
                }
                if let Some(other) = was.get(other_then)
                    && overlap(moved.area, other.area)
                    && !are_one_colour(mark.command, other.command)
                    && let Some(area) = moved.area.intersection(other.area)
                {
                    found.push(Finding {
                        area,
                        by_words: false,
                        picture: false,
                    });
                }
            }
        }
        Some(found)
    }

    /// Whether two marks draw the same in the same place.
    fn is_the_same(&mut self, was: &Mark<'_>, is: &Mark<'_>) -> bool {
        near_rect(was.area, is.area)
            && self.same_clip(was.clip, is.clip)
            && self.same_command(was.command, is.command, DEEPEST_GROUP)
    }

    /// Whether two pictures' marks put them in the same place in the same way, whatever they show.
    fn stands_where(&mut self, was: &Mark<'_>, is: &Mark<'_>) -> bool {
        near_rect(was.area, is.area)
            && self.same_clip(was.clip, is.clip)
            && was.command.blend() == is.command.blend()
            && self.same_mask(was.command.mask(), is.command.mask())
            && same_placement(was.command, is.command)
    }

    /// Whether two commands draw the same, their clips left to the caller.
    fn same_command(&mut self, was: &Command, is: &Command, depth: usize) -> bool {
        if was.blend() != is.blend() || !self.same_mask(was.mask(), is.mask()) {
            return false;
        }
        match (was, is) {
            (
                Command::Fill {
                    path: a,
                    transform: to_a,
                    fill_rule: rule_a,
                    paint: paint_a,
                    ..
                },
                Command::Fill {
                    path: b,
                    transform: to_b,
                    fill_rule: rule_b,
                    paint: paint_b,
                    ..
                },
            ) => {
                rule_a == rule_b
                    && same_paint(paint_a, *to_a, paint_b, *to_b)
                    && same_shape(a, *to_a, b, *to_b)
            }
            (
                Command::Stroke {
                    path: a,
                    transform: to_a,
                    stroke: stroke_a,
                    paint: paint_a,
                    ..
                },
                Command::Stroke {
                    path: b,
                    transform: to_b,
                    stroke: stroke_b,
                    paint: paint_b,
                    ..
                },
            ) => {
                same_stroke(stroke_a, *to_a, stroke_b, *to_b)
                    && same_paint(paint_a, *to_a, paint_b, *to_b)
                    && same_shape(a, *to_a, b, *to_b)
            }
            (Command::Image { image: a, .. }, Command::Image { image: b, .. }) => {
                same_placement(was, is) && a == b
            }
            (Command::Group { commands: a, .. }, Command::Group { commands: b, .. }) => {
                same_group(was, is) && self.same_commands(a, b, depth)
            }
            (
                Command::Shaped {
                    object: object_a,
                    shape: shape_a,
                },
                Command::Shaped {
                    object: object_b,
                    shape: shape_b,
                },
            ) => {
                let depth = depth.saturating_sub(1);
                depth > 0
                    && self.same_clip(object_a.clip(), object_b.clip())
                    && self.same_clip(shape_a.clip(), shape_b.clip())
                    && self.same_command(object_a, object_b, depth)
                    && self.same_command(shape_a, shape_b, depth)
            }
            _ => false,
        }
    }

    /// Whether two runs of commands are the same one by one.
    fn same_commands(&mut self, was: &[Command], is: &[Command], depth: usize) -> bool {
        depth > 0
            && was.len() == is.len()
            && was.iter().zip(is).all(|(a, b)| {
                self.budget.step()
                    && self.same_clip(a.clip(), b.clip())
                    && self.same_command(a, b, depth.saturating_sub(1))
            })
    }

    fn are_alike_as_groups(&mut self, was: &Mark<'_>, is: &Mark<'_>) -> bool {
        was.command.blend() == is.command.blend()
            && self.same_mask(was.command.mask(), is.command.mask())
            && self.same_clip(was.clip, is.clip)
            && same_group(was.command, is.command)
    }

    /// Whether two clips, one of each list, cut the same away, link by link.
    fn same_clip(&mut self, was: Option<ClipId>, is: Option<ClipId>) -> bool {
        let (mut a, mut b) = (was, is);
        let mut asked = Vec::new();
        let same = loop {
            match (a, b) {
                (None, None) => break true,
                (Some(x), Some(y)) => {
                    if let Some(&known) = self.clips.get(&(x, y)) {
                        break known;
                    }
                    let (Some(clip_a), Some(clip_b)) = (self.was.clip(x), self.is.clip(y)) else {
                        break false;
                    };
                    if !self.budget.step()
                        || clip_a.fill_rule != clip_b.fill_rule
                        || !same_shape(
                            &clip_a.path,
                            clip_a.transform,
                            &clip_b.path,
                            clip_b.transform,
                        )
                    {
                        break false;
                    }
                    asked.push((x, y));
                    (a, b) = (clip_a.parent, clip_b.parent);
                }
                _ => break false,
            }
        };
        self.clips
            .extend(asked.into_iter().map(|pair| (pair, same)));
        same
    }

    fn same_mask(&mut self, was: Option<SoftMaskId>, is: Option<SoftMaskId>) -> bool {
        match (was, is) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                if let Some(&known) = self.masks.get(&(a, b)) {
                    return known;
                }
                let same = match (self.was.soft_mask(a), self.is.soft_mask(b)) {
                    (Some(mask_a), Some(mask_b)) => {
                        // Filed before its marks are compared, so that a mask that rests on itself
                        // ends here, as a difference.
                        self.masks.insert((a, b), false);
                        same_but_for_its_marks(mask_a, mask_b)
                            && self.same_commands(&mask_a.commands, &mask_b.commands, DEEPEST_GROUP)
                    }
                    _ => false,
                };
                self.masks.insert((a, b), same);
                same
            }
            _ => false,
        }
    }
}

fn same_but_for_its_marks(was: &SoftMask, is: &SoftMask) -> bool {
    was.kind == is.kind
        && was.transfer == is.transfer
        && was.luminance == is.luminance
        && was.black == is.black
}

/// The marks among `commands` that show anything.
fn marks<'a>(list: &DisplayList, commands: &'a [Command]) -> Vec<Mark<'a>> {
    let page = list.page_bounds();
    commands
        .iter()
        .filter_map(|command| {
            let clip = command.clip();
            let within = match clip.and_then(|clip| list.clip_bounds(clip)) {
                Some(bounds) => bounds.intersection(page)?,
                None => page,
            };
            let own = marked_bounds(command, Transform::IDENTITY);
            let area = match own {
                Some(own) => own.intersection(within)?,
                // It cannot be said where it marks, so it is wherever it may.
                None => within,
            };
            let cuts = clip.filter(|&clip| {
                !own.is_some_and(|own| {
                    list.clip_admits(clip)
                        .is_some_and(|admits| admits.contains(own))
                })
            });
            Some(Mark {
                command,
                area,
                clip: cuts,
                key: key(command),
            })
        })
        .collect()
}

/// Where a mark is filed: what it shares with one that may be the same, and the square its lower left
/// corner is in.
type Square = (u64, i64, i64);

/// The marks of the earlier version that none of the later one is yet found to be.
struct Stood(HashMap<Square, Vec<usize>>);

impl Stood {
    fn of(marks: &[Mark<'_>]) -> Self {
        let mut stood: HashMap<Square, Vec<usize>> = HashMap::new();
        // Backwards, so that the next mark in the order of drawing is at the end of its list, and
        // a page that changed little is matched in one step a mark.
        for (at, mark) in marks.iter().enumerate().rev() {
            let corner = mark.area.min;
            stood
                .entry((mark.key, square(corner.x), square(corner.y)))
                .or_default()
                .push(at);
        }
        Self(stood)
    }

    /// Takes out the first in the order of drawing that `is_it`, of those `mark` may be. The outer
    /// `None` where the budget ended first.
    #[expect(
        clippy::option_option,
        reason = "the budget's end is not the answer that there is none"
    )]
    fn take(
        &mut self,
        mark: &Mark<'_>,
        budget: &Budget,
        mut is_it: impl FnMut(usize) -> bool,
    ) -> Option<Option<usize>> {
        let mut found: Option<(Square, usize, usize)> = None;
        for square in squares(mark) {
            let Some(candidates) = self.0.get(&square) else {
                continue;
            };
            for (at, &then) in candidates.iter().enumerate().rev() {
                if !budget.step() {
                    return None;
                }
                if found.is_some_and(|(_, _, earlier)| earlier < then) {
                    break;
                }
                if is_it(then) {
                    found = Some((square, at, then));
                    break;
                }
            }
        }
        Some(found.map(|(square, at, then)| {
            if let Some(candidates) = self.0.get_mut(&square) {
                candidates.remove(at);
            }
            then
        }))
    }

    /// Those never taken, in the order of drawing.
    fn left(self) -> Vec<usize> {
        let mut left: Vec<usize> = self.0.into_values().flatten().collect();
        left.sort_unstable();
        left
    }
}

/// The squares a mark that [`near_rect`] calls the same can be filed in: one, or up to four where the
/// corner stands on an edge.
fn squares(mark: &Mark<'_>) -> impl Iterator<Item = Square> {
    let either = |at: f32| {
        let (low, high) = (square(at - AWAY), square(at + AWAY));
        std::iter::once(low).chain((high != low).then_some(high))
    };
    let key = mark.key;
    let corner = mark.area.min;
    either(corner.x).flat_map(move |x| either(corner.y).map(move |y| (key, x, y)))
}

/// Which square a coordinate is in.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a corner lies on the page, whose sides are far below what an `i64` holds, and the \
              conversion saturates where they are not"
)]
fn square(at: f32) -> i64 {
    (at / SQUARE).floor() as i64
}

/// What two marks that may be the same share: the sort of mark and the steps of its outline.
///
/// It only sorts the marks into heaps, and [`Comparer::is_the_same`] decides within one, so two
/// that share a key by chance cost a step and nothing else.
fn key(command: &Command) -> u64 {
    let mut hasher = std::hash::DefaultHasher::new();
    std::mem::discriminant(command).hash(&mut hasher);
    if let Some(path) = command.path() {
        for step in path.commands() {
            std::mem::discriminant(step).hash(&mut hasher);
        }
    }
    hasher.finish()
}

fn finding(mark: &Mark<'_>) -> Finding {
    Finding {
        area: mark.area,
        by_words: false,
        picture: matches!(mark.command, Command::Image { .. }),
    }
}

/// Whether two pictures' marks lay them on the same corners as strongly.
fn same_placement(was: &Command, is: &Command) -> bool {
    match (was, is) {
        (
            Command::Image {
                transform: to_a,
                alpha: alpha_a,
                ..
            },
            Command::Image {
                transform: to_b,
                alpha: alpha_b,
                ..
            },
        ) => {
            (alpha_a - alpha_b).abs() <= SHADE
                && [
                    Point::new(0.0, 0.0),
                    Point::new(1.0, 0.0),
                    Point::new(0.0, 1.0),
                ]
                .into_iter()
                .all(|corner| near(to_a.apply(corner), to_b.apply(corner)))
        }
        _ => false,
    }
}

fn same_group(was: &Command, is: &Command) -> bool {
    match (was, is) {
        (
            Command::Group {
                alpha: alpha_a,
                isolated: isolated_a,
                knockout: knockout_a,
                alpha_is_shape: shape_a,
                blending: blending_a,
                ..
            },
            Command::Group {
                alpha: alpha_b,
                isolated: isolated_b,
                knockout: knockout_b,
                alpha_is_shape: shape_b,
                blending: blending_b,
                ..
            },
        ) => {
            (alpha_a - alpha_b).abs() <= SHADE
                && isolated_a == isolated_b
                && knockout_a == knockout_b
                && shape_a == shape_b
                && blending_a == blending_b
        }
        _ => false,
    }
}

/// Whether two paints, each placed by its mark's transform, are one.
fn same_paint(was: &Paint, to_was: Transform, is: &Paint, to_is: Transform) -> bool {
    match (was, is) {
        (Paint::Solid(a), Paint::Solid(b)) => a == b,
        // A shading lies in the path's own space, so it is the same only where that is.
        (a, b) => same_transform(to_was, to_is) && a == b,
    }
}

fn same_stroke(was: &Stroke, to_was: Transform, is: &Stroke, to_is: Transform) -> bool {
    if same_transform(to_was, to_is) {
        return was == is;
    }
    was.dash_array.is_empty()
        && is.dash_array.is_empty()
        && to_was.preserves_axes()
        && to_is.preserves_axes()
        && (was.device_width(to_was) - is.device_width(to_is)).abs() <= TOLERANCE
        && Stroke {
            width: was.width,
            ..is.clone()
        } == *was
}

fn same_transform(was: Transform, is: Transform) -> bool {
    [
        Point::new(0.0, 0.0),
        Point::new(1.0, 0.0),
        Point::new(0.0, 1.0),
    ]
    .into_iter()
    .all(|point| {
        let (a, b) = (was.apply(point), is.apply(point));
        (a.x - b.x).abs() <= SHADE && (a.y - b.y).abs() <= SHADE
    })
}

/// Whether two outlines are the same step by step once each is where its mark puts it.
fn same_shape(was: &Path, to_was: Transform, is: &Path, to_is: Transform) -> bool {
    let near = |a: Point, b: Point| near(to_was.apply(a), to_is.apply(b));
    was.commands().len() == is.commands().len()
        && was
            .commands()
            .iter()
            .zip(is.commands())
            .all(|pair| match pair {
                (PathCommand::MoveTo(a), PathCommand::MoveTo(b))
                | (PathCommand::LineTo(a), PathCommand::LineTo(b)) => near(*a, *b),
                (
                    PathCommand::CurveTo(first, second, end),
                    PathCommand::CurveTo(first_is, second_is, end_is),
                ) => near(*first, *first_is) && near(*second, *second_is) && near(*end, *end_is),
                (PathCommand::Close, PathCommand::Close) => true,
                _ => false,
            })
}

fn near(a: Point, b: Point) -> bool {
    (a.x - b.x).abs() <= TOLERANCE && (a.y - b.y).abs() <= TOLERANCE
}

/// How far an edge of a mark's extent may lie from where it lay: a stroke's moves by its width's own
/// rounding besides.
const AWAY: f32 = 2.0 * TOLERANCE;

fn near_rect(a: Rect, b: Rect) -> bool {
    let near = |a: f32, b: f32| (a - b).abs() <= AWAY;
    near(a.min.x, b.min.x)
        && near(a.min.y, b.min.y)
        && near(a.max.x, b.max.x)
        && near(a.max.y, b.max.y)
}

/// Whether two marks are the same flat colour laid on the same way, so that which of them comes
/// first cannot be seen.
fn are_one_colour(a: &Command, b: &Command) -> bool {
    let colour = |command: &Command| match command {
        Command::Fill {
            paint: Paint::Solid(colour),
            ..
        }
        | Command::Stroke {
            paint: Paint::Solid(colour),
            ..
        } if command.mask().is_none() => Some((*colour, command.blend())),
        _ => None,
    };
    colour(a).is_some_and(|one| colour(b) == Some(one))
}

/// The pairs that are not in the longest run rising in both of its places. `pairs` rises in the
/// first already.
fn out_of_order(pairs: &[(usize, usize)]) -> Vec<(usize, usize)> {
    // The usual page: nothing passed anything.
    if pairs.windows(2).all(|two| match two {
        [a, b] => a.1 < b.1,
        _ => true,
    }) {
        return Vec::new();
    }
    // `ends[n]` is the pair that ends the run of n + 1 whose end is lowest.
    let mut ends: Vec<usize> = Vec::new();
    let mut before: Vec<Option<usize>> = Vec::with_capacity(pairs.len());
    for (at, &(_, now)) in pairs.iter().enumerate() {
        let length = ends.partition_point(|&end| pairs.get(end).is_some_and(|pair| pair.1 < now));
        before.push(
            length
                .checked_sub(1)
                .and_then(|shorter| ends.get(shorter).copied()),
        );
        match ends.get_mut(length) {
            Some(end) => *end = at,
            None => ends.push(at),
        }
    }
    let mut in_order = vec![false; pairs.len()];
    let mut at = ends.last().copied();
    while let Some(here) = at {
        if let Some(kept) = in_order.get_mut(here) {
            *kept = true;
        }
        at = before.get(here).copied().flatten();
    }
    pairs
        .iter()
        .zip(in_order)
        .filter(|&(_, kept)| !kept)
        .map(|(&pair, _)| pair)
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use pdf_render::{
        BlendMode, Clip, Color, Command, DisplayList, FillRule, Paint, Path, PathCommand, Point,
        Rect, Size, Transform,
    };

    use super::{Side, differences, out_of_order};
    use crate::budget::Budget;
    use crate::place::Finding;

    fn rectangle(x: f32, y: f32, width: f32, height: f32) -> Path {
        let mut path = Path::new();
        path.push(PathCommand::MoveTo(Point::new(x, y)));
        path.push(PathCommand::LineTo(Point::new(x + width, y)));
        path.push(PathCommand::LineTo(Point::new(x + width, y + height)));
        path.push(PathCommand::LineTo(Point::new(x, y + height)));
        path.push(PathCommand::Close);
        path
    }

    fn fill(path: Path, transform: Transform, colour: Color) -> Command {
        Command::Fill {
            path: Arc::new(path),
            transform,
            fill_rule: FillRule::NonZero,
            paint: Paint::Solid(colour),
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        }
    }

    fn page(commands: Vec<Command>) -> DisplayList {
        let mut list = DisplayList::new(Size {
            width: 200.0,
            height: 200.0,
        });
        for command in commands {
            list.push(command);
        }
        list
    }

    fn compared(was: &DisplayList, is: &DisplayList) -> Vec<Finding> {
        let side = |list| Side {
            list,
            commands: DisplayList::commands(list),
        };
        differences(&side(was), &side(is), &Budget::default())
            .unwrap_or_else(|| {
                unreachable!("the budget is for pages of a hundred thousand marks, not of three")
            })
            .found
    }

    const BLACK: Color = Color::rgb(0.0, 0.0, 0.0);
    const WHITE: Color = Color::rgb(1.0, 1.0, 1.0);

    /// The same rectangle, written once where it stands and once at the origin and moved there, is
    /// one mark; and a clip that holds all of it changes nothing.
    #[test]
    fn a_mark_said_in_other_words_is_the_same() {
        let was = page(vec![fill(
            rectangle(50.0, 60.0, 10.0, 10.0),
            Transform::IDENTITY,
            BLACK,
        )]);
        let mut is = page(Vec::new());
        let clip = is
            .add_clip(Clip {
                path: rectangle(0.0, 0.0, 200.0, 200.0),
                transform: Transform::IDENTITY,
                fill_rule: FillRule::NonZero,
                parent: None,
            })
            .ok();
        let mut moved = fill(
            rectangle(0.0, 0.0, 10.0, 10.0),
            Transform {
                e: 50.0,
                f: 60.0,
                ..Transform::IDENTITY
            },
            BLACK,
        );
        moved.set_clip(clip);
        is.push(moved);
        assert!(compared(&was, &is).is_empty());
    }

    /// Which of two marks comes first is a difference only where they overlap: a cover that goes
    /// under what it covered shows it, and two marks apart may come in any order.
    #[test]
    fn order_counts_where_marks_overlap() {
        let words = || {
            fill(
                rectangle(10.0, 10.0, 50.0, 10.0),
                Transform::IDENTITY,
                BLACK,
            )
        };
        let cover = || fill(rectangle(20.0, 0.0, 30.0, 40.0), Transform::IDENTITY, WHITE);
        let apart = || {
            fill(
                rectangle(100.0, 10.0, 50.0, 10.0),
                Transform::IDENTITY,
                WHITE,
            )
        };
        let found = compared(&page(vec![words(), cover()]), &page(vec![cover(), words()]));
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].area,
            Rect::from_corners(Point::new(20.0, 10.0), Point::new(50.0, 20.0))
        );
        assert!(compared(&page(vec![words(), apart()]), &page(vec![apart(), words()])).is_empty());
    }

    /// A mark in another colour is a place, and one outside the page is none.
    #[test]
    fn a_mark_in_another_colour_is_found_and_one_off_the_page_is_not() {
        let at = |x, colour| fill(rectangle(x, 10.0, 5.0, 5.0), Transform::IDENTITY, colour);
        assert_eq!(
            compared(&page(vec![at(10.0, BLACK)]), &page(vec![at(10.0, WHITE)])).len(),
            2,
            "what stood there and what stands there"
        );
        assert!(compared(&page(vec![]), &page(vec![at(300.0, BLACK)])).is_empty());
    }

    /// Twenty thousand equal dots that all moved are asked about one by one, and not each about every
    /// other, which was four hundred million steps.
    #[test]
    fn many_equal_marks_that_all_moved_cost_little() {
        let dots = |moved: f32| {
            page(
                (0..20_000_u16)
                    .map(|n| {
                        let (x, y) = (f32::from(n % 200), f32::from(n / 200));
                        fill(
                            rectangle(x + moved, y, 0.5, 0.5),
                            Transform::IDENTITY,
                            BLACK,
                        )
                    })
                    .collect(),
            )
        };
        let (was, is) = (dots(0.0), dots(0.2));
        let side = |list| Side {
            list,
            commands: DisplayList::commands(list),
        };
        let budget = Budget::new(100_000, None);
        let found = differences(&side(&was), &side(&is), &budget).expect("within the steps");
        assert_eq!(found.found.len(), 40_000);
    }

    /// Two marks a rounding apart are one also where an edge between two squares lies between them.
    #[test]
    fn a_mark_on_the_edge_of_a_square_is_found() {
        let at = |x| fill(rectangle(x, 10.0, 5.0, 5.0), Transform::IDENTITY, BLACK);
        assert!(compared(&page(vec![at(20.004)]), &page(vec![at(19.996)])).is_empty());
    }

    #[test]
    fn the_longest_run_keeps_its_order() {
        assert_eq!(out_of_order(&[(0, 0), (1, 1), (2, 2)]), []);
        assert_eq!(out_of_order(&[(0, 3), (1, 0), (2, 1), (3, 2)]), [(0, 3)]);
    }
}
