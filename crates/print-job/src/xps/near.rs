//! Which of a page's commands can mark a small rectangle of it, found without asking each one.
//!
//! A region the oracle draws is a few pixels of a page that may hold thousands of commands, and a
//! page may hold thousands of such regions. The rasteriser leaves out a command whose bound misses
//! what it draws, but it measures and asks every command it is given; this gives it the ones that
//! are near (ADR 10212).

use pdf_render::{DisplayList, Point, Rect, TargetSpec};

use super::write::float;

/// The fewest and the most cells the page's raster is divided into along each side.
///
/// Between them it is the square root of the page's commands, so that a page of evenly spread
/// marks files about one a cell and a region's neighbours are as few on a dense page as on a
/// sparse one.
const SIDES: (u32, u32) = (8, 256);

/// The most cells a command is filed in; one that spans more is kept in [`Near::wide`] and answered
/// for every rectangle.
const MOST_CELLS: usize = 64;

/// How far a bound is grown for the size of its own coordinates: twice the share by which
/// `MarkBounds::reach` grows one it moves, since a region's bounds are moved to its own origin.
const SLACK: f32 = 1.0 / 32_768.0;

/// A page's commands, by the cells of its raster they can mark.
#[derive(Debug)]
pub(super) struct Near {
    /// The raster's extent in pixels, across and down.
    extent: [f32; 2],
    /// How many cells each side is divided into.
    side: u32,
    /// `side` rows of `side` cells, each the indices of the commands that can mark it, rising.
    cells: Vec<Vec<usize>>,
    /// The commands that can mark too many cells to file, or that cannot say where they mark.
    wide: Vec<usize>,
}

impl Near {
    /// The commands of `list` drawn at `target`, filed by where they can mark.
    ///
    /// `None` where the list carries a plane drawn beside it from its commands — §11.4.7's black,
    /// §11.7.5.2's transfers, §10.8.3's spot colorants — which fewer commands would put out of
    /// step, the condition `DisplayList::reaching` declines on: such a list is drawn whole.
    pub(super) fn of(list: &DisplayList, target: &TargetSpec) -> Option<Self> {
        if list.black().is_some() || list.transfers().is_some() || list.separation().is_some() {
            return None;
        }
        let bounds = list.mark_bounds(target.transform);
        let commands = u32::try_from(list.commands().len()).unwrap_or(u32::MAX);
        let side = commands.isqrt().clamp(SIDES.0, SIDES.1);
        let mut near = Self {
            side,
            extent: [float(target.width), float(target.height)],
            cells: vec![Vec::new(); usize::try_from(side.saturating_mul(side)).unwrap_or(0)],
            wide: Vec::new(),
        };
        for index in 0..list.commands().len() {
            let reach = bounds.reach(index, target.transform);
            let Some(span) = reach.and_then(|reach| near.span(reach)) else {
                near.wide.push(index);
                continue;
            };
            if near.within(span).count() > MOST_CELLS {
                near.wide.push(index);
                continue;
            }
            for cell in near.within(span) {
                if let Some(cell) = near.cells.get_mut(cell) {
                    cell.push(index);
                }
            }
        }
        Some(near)
    }

    /// The commands `0..=last` that can mark the raster's pixels `[left, top, right, bottom]`, in
    /// the list's order: every one that can, and some near them that cannot.
    pub(super) fn touching(&self, last: usize, pixels: [u32; 4]) -> Vec<usize> {
        let [left, top, right, bottom] = pixels.map(float);
        let corners = Rect {
            min: Point::new(left, top),
            max: Point::new(right, bottom),
        };
        let Some(span) = self.span(corners) else {
            return (0..=last).collect();
        };
        let up_to = |indices: &[usize]| indices.partition_point(|index| *index <= last);
        let mut found: Vec<usize> = Vec::new();
        for indices in self
            .within(span)
            .filter_map(|cell| self.cells.get(cell))
            .chain(std::iter::once(&self.wide))
        {
            found.extend(indices.iter().take(up_to(indices)));
        }
        found.sort_unstable();
        found.dedup();
        found
    }

    /// The columns and rows of cells `rect` touches, grown: `[left, top, right, bottom]`, each
    /// included. `None` where an edge is not a number.
    ///
    /// It is grown because the rasteriser is given a region at the region's own origin, and an
    /// edge moved there rounds: by a pixel, and by [`SLACK`] of the largest coordinate. What lies
    /// outside the raster is filed in the cells along its edge.
    fn span(&self, rect: Rect) -> Option<[u32; 4]> {
        let edges = [rect.min.x, rect.min.y, rect.max.x, rect.max.y];
        if edges.iter().any(|edge| edge.is_nan()) {
            return None;
        }
        let largest = edges
            .iter()
            .fold(0.0_f32, |most, edge| most.max(edge.abs()));
        let grown = 1.0 + largest * SLACK;
        let cell = |edge: f32, extent: f32| -> u32 {
            let share = edge / extent.max(1.0) * float(self.side);
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "clamped to 0..=side - 1, the cells' own numbers"
            )]
            let cell = share.clamp(0.0, float(self.side.saturating_sub(1))) as u32;
            cell
        };
        let [across, down] = self.extent;
        Some([
            cell(rect.min.x - grown, across),
            cell(rect.min.y - grown, down),
            cell(rect.max.x + grown, across),
            cell(rect.max.y + grown, down),
        ])
    }

    /// The places in [`Self::cells`] of the cells from column `left` to `right` and row `top` to
    /// `bottom`, each included.
    fn within(&self, [left, top, right, bottom]: [u32; 4]) -> impl Iterator<Item = usize> + use<> {
        let side = self.side;
        (top..=bottom).flat_map(move |row| {
            (left..=right).filter_map(move |column| {
                usize::try_from(row.saturating_mul(side).saturating_add(column)).ok()
            })
        })
    }
}

#[cfg(test)]
mod tests {
    #![expect(
        clippy::arithmetic_side_effects,
        reason = "test code: the arithmetic is on a page of 1200 by 800 pixels"
    )]

    use std::sync::Arc;

    use pdf_render::paint::{BlendMode, Color, Paint};
    use pdf_render::{
        Command, DisplayList, FillRule, LineCap, LineJoin, Path, PathCommand, Point,
        Rasterizer as _, Size, Stroke, TargetSpec, Transform,
    };

    use super::super::write::float;
    use super::Near;

    const WIDTH: u32 = 1200;
    const HEIGHT: u32 = 800;

    fn path(points: &[(f32, f32)]) -> Arc<Path> {
        let mut path = Path::new();
        for (index, &(x, y)) in points.iter().enumerate() {
            let point = Point::new(x, y);
            path.push(if index == 0 {
                PathCommand::MoveTo(point)
            } else {
                PathCommand::LineTo(point)
            });
        }
        Arc::new(path)
    }

    fn paint(step: u16) -> Paint {
        Paint::Solid(Color {
            r: f32::from(step % 5) / 5.0,
            g: f32::from(step % 7) / 7.0,
            b: f32::from(step % 11) / 11.0,
            a: 0.7,
        })
    }

    /// Small triangles across the page, a hairline between each two that crosses many cells, and
    /// every fortieth mark one that runs off the page's edges or far past them.
    fn marks() -> DisplayList {
        let mut list = DisplayList::new(Size::new(float(WIDTH), float(HEIGHT)));
        for step in 0..400_u16 {
            let (x, y) = (
                f32::from(step.wrapping_mul(37) % 1200) + 0.3,
                f32::from(step.wrapping_mul(53) % 800) + 0.6,
            );
            let far = if step % 40 == 0 { 3.0e6 } else { 6.5 };
            list.push(Command::Fill {
                path: path(&[(x, y), (x + far, y + 1.7), (x + 2.2, y + 7.1)]),
                transform: Transform::IDENTITY,
                fill_rule: FillRule::NonZero,
                paint: paint(step),
                clip: None,
                mask: None,
                blend: if step % 3 == 0 {
                    BlendMode::Multiply
                } else {
                    BlendMode::Normal
                },
            });
            list.push(Command::Stroke {
                path: path(&[(x, y), (x - 21.0, y + 13.0)]),
                transform: Transform::IDENTITY,
                stroke: Stroke {
                    width: 0.0,
                    adjust: false,
                    cap: LineCap::Butt,
                    join: LineJoin::Miter,
                    miter_limit: 10.0,
                    dash_array: Vec::new(),
                    dash_phase: 0.0,
                },
                paint: paint(step + 1),
                clip: None,
                mask: None,
                blend: BlendMode::Normal,
            });
        }
        list
    }

    /// The commands chosen for a rectangle draw it as every command up to the last does, byte for
    /// byte, over rectangles of one pixel and of many, at the page's edges and across its cells.
    #[test]
    fn what_is_near_a_rectangle_draws_it_as_the_whole_list_does() {
        let list = marks();
        let turned = Transform::new(0.96, 0.28, -0.28, 0.96, 30.0, -20.0);
        for page in [Transform::IDENTITY, turned] {
            let target = TargetSpec {
                width: WIDTH,
                height: HEIGHT,
                transform: page,
            };
            let near = Near::of(&list, &target).expect("the list carries no plane");
            let mut left_out = 0_usize;
            for step in 0..60_u32 {
                let (x0, y0) = (step * 241 % (WIDTH - 1), step * 129 % (HEIGHT - 1));
                let (x1, y1) = (
                    (x0 + 1 + step * 7 % 90).min(WIDTH),
                    (y0 + 1 + step * 5 % 70).min(HEIGHT),
                );
                let through = usize::try_from(799 - step * 7).expect("small");
                let chosen = near.touching(through, [x0, y0, x1, y1]);
                assert!(chosen.is_sorted() && chosen.iter().all(|index| *index <= through));
                left_out += through + 1 - chosen.len();

                let mut every = list.clone();
                every.split_off_commands(through + 1);
                let mut some = list.clone();
                some.split_off_commands(0);
                for index in chosen {
                    some.push(list.commands()[index].clone());
                }
                let region = TargetSpec {
                    width: x1 - x0,
                    height: y1 - y0,
                    transform: page.then(Transform::translate(-float(x0), -float(y0))),
                };
                let drawn = |list: &DisplayList| {
                    render_cpu::CpuRasterizer::new()
                        .rasterize(list, region)
                        .expect("the region draws")
                        .data
                };
                assert_eq!(drawn(&every), drawn(&some), "{x0} {y0} {x1} {y1}");
            }
            // 35 610 commands stand up to the 60 last ones; a rectangle is under a hundredth of the
            // page, so most of them are elsewhere.
            assert!(left_out > 30_000, "{left_out}");
        }
    }
}
