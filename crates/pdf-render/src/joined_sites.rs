//! Many sites of a tiling's cell stated as one path, so that a fine lattice is a few marks.
//!
//! ISO 32000-2 §8.7.3.1 has the processor "paint the cell on the current page as many times as
//! necessary to fill an area", and [`Cell::repeat`] does that with one copy of every command a
//! site. A two-point hatch on an A4 page is a hundred and twenty-five thousand sites, and a copy
//! costs what a command costs in every backend. This module states the same marks in fewer
//! commands: one path holds the cell's subpaths at every site of a **block** of the lattice, and
//! the block is placed by translation like any other mark that repeats.
//!
//! # Why the joined marks are the separate ones
//!
//! Joining is sound only where no two sites of one block meet, because a path has one winding
//! number and one coverage at a point and separate commands have one each. So the lattice is cut
//! into **residue classes**: every `p`-th column and every `q`-th row, with `p` and `q` the least
//! that keep a class's sites apart ([`JoinedCell::stride`]). Inside a class
//!
//! - a point lies in at most one site's marks, so its winding number — and with it either of
//!   §8.5.3.3's rules — is the one that site gives it alone, and a translucent paint covers it
//!   once in both statements;
//! - a point lies in at most one site's clips, so the union of the sites' clips, stated as one
//!   clip per link of the chain, admits to each site's marks exactly what its own chain does;
//! - the cell's commands may each be laid for the whole class in turn, because the order of two
//!   commands is felt only where they meet, and there they are the same site's.
//!
//! Between classes the marks are separate commands still, and what changes is the order in which
//! sites are painted. §8.7.3.1 leaves that open:
//!
//! > The order in which individual tiles (instances of the cell) are painted is unspecified and
//! > unpredictable; figures on adjacent tiles should not overlap.
//!
//! # What differs on the raster, and the clause that decides it
//!
//! Two marks that do not meet may still share a device pixel. Separate commands composite their
//! two fractions as `1 − (1−a)(1−b)`; one path adds them. §11.6.7 makes the whole tiling one
//! object's paint, and of one object §11.6.2 says
//!
//! > Portions of an object shall not be composited with one another, even if they are described in
//! > a way that would seem to cause overlaps
//!
//! so the sum is the one the standard asks for. Where no pixel is shared the two are the same
//! picture to the byte. Two classes still composite, as the copies did, and so do two blocks in a
//! pixel their common edge crosses: a figure that reaches over the next cell's, at a step finer
//! than a pixel, is as dark in blocks as it was in copies, and a grid finer than a pixel is
//! lighter along the edges of its blocks than inside them.
//! Overlapping sites are kept in classes even where one opaque path could state their union,
//! because a rasteriser sums the areas a path covers twice inside one pixel.
//!
//! # A box that cuts a fill is cut into the fill
//!
//! Table 74's box clips each cell, and a joined clip is the union of the boxes. That is the right
//! set of points, and on the raster a clip is met with a mark by their two coverages, which cannot
//! say how the shapes lie inside one pixel: boxes finer than a pixel would let in ink that falls
//! between them. So where a fill is made of straight lines and its clip is a rectangle, the
//! polygon is cut to the rectangle here, once, and needs no clip — and its sites are then no
//! further apart than their boxes. A curve keeps the clip.
//!
//! A stroke of one straight line is such a polygon too, wherever §8.4.3 states its outline in the
//! line's own space: a rectangle as long as the line and as wide as the stroke (`outlined`).
//! That is every plain hatch, whose lines run from edge to edge of the box; a clip for each site
//! is most of what those cost a device (ADR 10256). Every other stroke keeps the clip, because
//! its outline is a curve, or depends on the device, or covers a pixel twice.
//!
//! # An image that fills its site
//!
//! A bitmap the size of one step, laid edge to edge, is one larger image of the same samples, so a
//! whole block of it is stated so. A block the fill's edge crosses keeps one image a site.
//!
//! # What is not joined
//!
//! A cell holding any other image, a group, a shading paint or a soft mask: neither a path nor a
//! larger raster states a second copy of those, so [`JoinedCell::of`] answers `None` and the sites
//! stay copies.

use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::sync::Arc;

use crate::display_list::{Clip, ClipId, Command, DisplayList, DisplayListError};
use crate::geom::{Path, PathCommand, Point, Rect, Transform};
use crate::outline::marked_bounds;
use crate::paint::{FillRule, Image, ImageSource, LineCap, Paint};
use crate::repeat::Cell;

/// Most steps apart, along one axis, that two sites of one class may have to be.
///
/// The classes number the product of the two strides and each lays its own commands, so a cell
/// many steps across gains nothing from being joined: at sixteen a block's saving is spent.
const MAX_STRIDE: u16 = 16;

/// What an image's site is charged as, in path segments: a command and its clip, which is what one
/// costs in a block the fill's edge crosses.
const SEGMENTS_AN_IMAGE: usize = 16;

/// How far two sites of a class may overlap and still be called apart, as a share of the step.
///
/// The extents are `f32`s carried to page space and back, so a cell exactly one step across
/// measures a few parts in ten thousand more or less at a fine step far from the origin. Read
/// without a tolerance that would double the classes of every cell that fills its box.
const TOUCHING: f32 = 1.0 / 1024.0;

/// A cell whose sites can be stated many to a path, and how far apart those sites have to be.
#[derive(Debug, Clone)]
pub struct JoinedCell {
    /// Every how many columns and rows a site belongs to the same class.
    stride: (NonZeroU32, NonZeroU32),
    /// The cell's commands, in painting order.
    marks: Vec<Statement>,
    /// The clips the cell itself built, each before any that names it as its parent.
    clips: Vec<(ClipId, Joinable<Clip>)>,
}

/// One command of the cell, and how a second site of it is stated.
#[derive(Debug, Clone)]
enum Statement {
    /// A path under one solid paint: once more in the same path.
    Path(Joinable<Command>),
    /// An image that fills its step: once more in the same raster.
    Image(Abutting),
}

/// An image exactly one step across and one step up, square to the lattice.
#[derive(Debug, Clone)]
struct Abutting {
    /// Its samples, on the grid the file states.
    image: Image,
    /// The command, as the cell stated it.
    stated: Command,
    /// The map from the unit square the samples fill to page space.
    placement: Transform,
    /// Whether the next column and the next row lie towards the unit square's own axes.
    forwards: (bool, bool),
}

/// Something with a path, and the map that carries a page displacement into the path's space.
#[derive(Debug, Clone)]
struct Joinable<T> {
    /// The command or the clip, as the cell stated it.
    stated: T,
    /// The inverse of its transform's linear part.
    inwards: Transform,
}

/// What a block puts in a list beside its commands' paths, for a caller that has a budget to ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Holds {
    /// Its commands.
    pub commands: usize,
    /// How many of them are images, which a block that is not whole states once a site.
    pub images: usize,
    /// Its clips.
    pub clips: usize,
    /// What one site adds to those clips' paths, in segments.
    pub clip_segments: usize,
}

/// One block of a class's sites: the cell's commands and clips with every site in each path.
#[derive(Debug, Clone)]
pub struct Block {
    /// The commands, sharing their paths with every placing of the block.
    commands: Vec<Command>,
    /// The clips they name, by the identifier the cell knew each under.
    clips: Vec<(ClipId, Clip)>,
}

/// The extent of one region along one axis of the pattern's space.
#[derive(Debug, Clone, Copy)]
struct Span {
    /// Its lower end.
    low: f32,
    /// Its upper end.
    high: f32,
}

impl JoinedCell {
    /// `cell` made ready to be stated many sites to a path, or `None` where it cannot be.
    ///
    /// `list` is the one the cell was drawn into, `to_pattern` maps page space to the pattern's
    /// and `step` is the lattice's spacing there, both parts positive.
    #[must_use]
    pub fn of(
        cell: &Cell,
        list: &DisplayList,
        to_pattern: Transform,
        step: (f32, f32),
    ) -> Option<Self> {
        let mut marks = Vec::with_capacity(cell.commands().len());
        let mut clips: Vec<(ClipId, Joinable<Clip>)> = Vec::new();
        let mut needed = Apart::default();
        for command in cell.commands() {
            let command = &cut_to_its_clips(command, cell, list);
            // The box left nothing of this one, at this site and so at every other.
            if matches!(command, Command::Fill { path, .. } if path.commands().is_empty()) {
                continue;
            }
            let mark = Statement::of(command, to_pattern, step)?;
            // The mark's own extent and that of every clip the cell put on it: what the command
            // paints lies in all of them, and each is repeated with the site.
            let mut regions = vec![marked_bounds(command, to_pattern)?];
            let mut chain = Vec::new();
            let mut at = command.clip();
            while let Some(id) = at.filter(|id| cell.built_clip(list, *id)) {
                let clip = list.clip(id)?;
                regions.push(clip.path.bounds(clip.transform.then(to_pattern))?);
                if clips.iter().all(|(known, _)| *known != id) {
                    chain.push((id, Joinable::clip(clip)?));
                }
                at = clip.parent;
            }
            clips.extend(chain.into_iter().rev());
            needed.keep_apart(&regions)?;
            marks.push(mark);
        }
        // Images abut only where every site is of one class.
        let alone = (NonZeroU32::MIN, NonZeroU32::MIN);
        if marks.is_empty() {
            return (!cell.is_empty()).then_some(Self {
                stride: alone,
                marks,
                clips,
            });
        }
        let stride = needed.stride(step)?;
        if stride != alone && marks.iter().any(|mark| matches!(mark, Statement::Image(_))) {
            return None;
        }
        Some(Self {
            stride,
            marks,
            clips,
        })
    }

    /// Every how many columns and every how many rows the sites of one class stand.
    #[must_use]
    pub fn stride(&self) -> (NonZeroU32, NonZeroU32) {
        self.stride
    }

    /// Whether the cell's box leaves nothing of it, so that no site of it paints anything.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.marks.is_empty()
    }

    /// What a block of this cell puts in a list, beside its commands' paths.
    #[must_use]
    pub fn holds(&self) -> Holds {
        let clip_segments = self
            .clips
            .iter()
            .map(|(_, clip)| clip.stated.path.commands().len())
            .sum();
        Holds {
            commands: self.marks.len(),
            images: self
                .marks
                .iter()
                .filter(|mark| matches!(mark, Statement::Image(_)))
                .count(),
            clips: self.clips.len(),
            clip_segments,
        }
    }

    /// What one site adds to a block, in path segments, over all its commands and clips.
    #[must_use]
    pub fn segments(&self) -> usize {
        let marks = self.marks.iter().map(|mark| match mark {
            Statement::Path(mark) => mark.stated.path().map_or(0, |path| path.commands().len()),
            Statement::Image(_) => SEGMENTS_AN_IMAGE,
        });
        marks
            .sum::<usize>()
            .saturating_add(self.holds().clip_segments)
    }

    /// How many samples one site adds to a whole block's largest raster, and zero without images.
    #[must_use]
    pub fn samples(&self) -> usize {
        self.marks
            .iter()
            .map(|mark| match mark {
                Statement::Path(_) => 0,
                Statement::Image(mark) => mark
                    .image
                    .data
                    .len()
                    .checked_div(mark.image.layout.bytes_per_sample())
                    .unwrap_or(0),
            })
            .max()
            .unwrap_or(0)
    }

    /// The cell at each of `sites`, one path to a command.
    ///
    /// A site is its displacement in page space from the cell as it was drawn. The sites have to
    /// be of one class; [`Self::stride`] says which are.
    #[must_use]
    pub fn block(&self, sites: &[Point]) -> Block {
        self.stated_at(sites, None)
    }

    /// As [`Self::block`], for every site of `columns` by `rows` of one class from the cell's own.
    #[must_use]
    pub fn whole_block(&self, sites: &[Point], columns: u32, rows: u32) -> Block {
        self.stated_at(sites, Some((columns, rows)))
    }

    /// The cell at each of `sites`, which are all of `whole` where that is stated.
    fn stated_at(&self, sites: &[Point], whole: Option<(u32, u32)>) -> Block {
        let commands = self
            .marks
            .iter()
            .flat_map(|mark| match (mark, whole) {
                (Statement::Path(mark), _) => vec![mark.at(sites)],
                (Statement::Image(mark), Some((columns, rows))) => mark
                    .tiled(columns, rows)
                    .map_or_else(|| mark.at(sites), |tiled| vec![tiled]),
                (Statement::Image(mark), None) => mark.at(sites),
            })
            .collect();
        let clips = self
            .clips
            .iter()
            .map(|(id, clip)| {
                let joined = Clip {
                    path: at_sites(&clip.stated.path, clip.inwards, sites),
                    ..clip.stated.clone()
                };
                (*id, joined)
            })
            .collect();
        Block { commands, clips }
    }
}

impl Block {
    /// What the block draws, where the cell it was made of stands.
    #[must_use]
    pub fn commands(&self) -> &[Command] {
        &self.commands
    }

    /// Appends the block's commands to `list`, displaced by `by` in page space, and says how many.
    ///
    /// # Errors
    ///
    /// [`DisplayListError`] where the list can hold no further clip. Nothing is appended then: a
    /// block's commands are laid only once all its clips are.
    pub fn lay(&self, list: &mut DisplayList, by: Transform) -> Result<usize, DisplayListError> {
        let mut placed: BTreeMap<usize, ClipId> = BTreeMap::new();
        for (id, clip) in &self.clips {
            let mut clip = clip.clone();
            clip.transform = clip.transform.then(by);
            clip.parent = clip.parent.map(|parent| at_this_site(&placed, parent));
            placed.insert(id.index(), list.add_clip(clip)?);
        }
        for command in &self.commands {
            let mut command = command.clone();
            if let Command::Fill { transform, .. }
            | Command::Stroke { transform, .. }
            | Command::Image { transform, .. } = &mut command
            {
                *transform = transform.then(by);
            }
            command.set_clip(command.clip().map(|clip| at_this_site(&placed, clip)));
            list.push(command);
        }
        Ok(self.commands.len())
    }
}

/// The block's own copy of a clip, or the clip itself where it was in force before the cell.
fn at_this_site(placed: &BTreeMap<usize, ClipId>, clip: ClipId) -> ClipId {
    placed.get(&clip.index()).copied().unwrap_or(clip)
}

impl Statement {
    /// How a second site of `command` is stated, or `None` where only a second command does it.
    fn of(command: &Command, to_pattern: Transform, step: (f32, f32)) -> Option<Self> {
        if matches!(command, Command::Image { .. }) {
            Abutting::of(command, to_pattern, step).map(Self::Image)
        } else {
            Joinable::mark(command).map(Self::Path)
        }
    }
}

impl Abutting {
    /// `command` as an image that fills its step, or `None` where it is not one.
    ///
    /// The samples have to be those of the file's grid, since a deferred raster is made for one
    /// placement, and not to be smoothed, since smoothing reads across the edge a larger raster
    /// would not have (§8.9.5.3).
    fn of(command: &Command, to_pattern: Transform, step: (f32, f32)) -> Option<Self> {
        let Command::Image {
            image: ImageSource::Decoded(image),
            transform,
            mask: None,
            ..
        } = command
        else {
            return None;
        };
        if image.interpolate || !image.is_consistent() {
            return None;
        }
        let inwards = linear(*transform).invert()?;
        let to_page = linear(to_pattern).invert()?;
        let across = inwards.apply(to_page.apply(Point::new(step.0, 0.0)));
        let up = inwards.apply(to_page.apply(Point::new(0.0, step.1)));
        let is_one = |along: f32, aside: f32| {
            (along.abs() - 1.0).abs() <= TOUCHING && aside.abs() <= TOUCHING
        };
        (is_one(across.x, across.y) && is_one(up.y, up.x)).then(|| Self {
            image: image.clone(),
            stated: command.clone(),
            placement: *transform,
            forwards: (across.x > 0.0, up.y > 0.0),
        })
    }

    /// The image once at every site.
    fn at(&self, sites: &[Point]) -> Vec<Command> {
        sites
            .iter()
            .map(|site| {
                self.placed(
                    self.placement.then(Transform::translate(site.x, site.y)),
                    None,
                )
            })
            .collect()
    }

    /// One image of `columns` by `rows` sites, or `None` where no raster is that large.
    ///
    /// Every site's samples are the same, so which of them is first does not matter to the raster
    /// and only the corner the lattice grows from matters to its placement.
    fn tiled(&self, columns: u32, rows: u32) -> Option<Command> {
        let image = &self.image;
        let (width, height) = (
            image.width.checked_mul(columns)?,
            image.height.checked_mul(rows)?,
        );
        let stride = image
            .layout
            .bytes_per_sample()
            .checked_mul(usize::try_from(image.width).ok()?)?;
        let mut samples = Vec::with_capacity(
            image
                .data
                .len()
                .checked_mul(usize::try_from(columns).ok()?)?
                .checked_mul(usize::try_from(rows).ok()?)?,
        );
        for _ in 0..rows {
            for row in image.data.chunks_exact(stride) {
                for _ in 0..columns {
                    samples.extend_from_slice(row);
                }
            }
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "a block's side in sites, far inside what an f32 holds exactly"
        )]
        let (across, up) = (columns as f32, rows as f32);
        let from = |forwards: bool, sites: f32| if forwards { 0.0 } else { 1.0 - sites };
        let block = Transform {
            a: across,
            b: 0.0,
            c: 0.0,
            d: up,
            e: from(self.forwards.0, across),
            f: from(self.forwards.1, up),
        };
        let raster = Image {
            width,
            height,
            data: Arc::new(samples),
            ..image.clone()
        };
        Some(self.placed(block.then(self.placement), Some(raster)))
    }

    /// The command with its placement, and its samples where they are others.
    fn placed(&self, at: Transform, samples: Option<Image>) -> Command {
        let mut command = self.stated.clone();
        if let Command::Image {
            image, transform, ..
        } = &mut command
        {
            *transform = at;
            if let Some(samples) = samples {
                *image = ImageSource::Decoded(samples);
            }
        }
        command
    }
}

impl Joinable<Command> {
    /// The command with its path once at every site.
    fn at(&self, sites: &[Point]) -> Command {
        let mut command = self.stated.clone();
        if let Some(path) = command.path_mut() {
            *path = Arc::new(at_sites(path, self.inwards, sites));
        }
        command
    }

    /// A command one path can state at many sites: a path under one colour and no soft mask.
    fn mark(command: &Command) -> Option<Self> {
        let (Command::Fill {
            path,
            transform,
            paint: Paint::Solid(_),
            mask: None,
            ..
        }
        | Command::Stroke {
            path,
            transform,
            paint: Paint::Solid(_),
            mask: None,
            ..
        }) = command
        else {
            return None;
        };
        Some(Self {
            stated: command.clone(),
            inwards: inwards(path, *transform)?,
        })
    }
}

impl Joinable<Clip> {
    /// A clip whose path can hold many sites.
    fn clip(clip: &Clip) -> Option<Self> {
        Some(Self {
            stated: clip.clone(),
            inwards: inwards(&clip.path, clip.transform)?,
        })
    }
}

/// `command` with every rectangular clip the cell put on it, from the innermost out, taken off it:
/// cut into its path where it is a fill, and dropped where an image fills no more than it.
fn cut_to_its_clips(command: &Command, cell: &Cell, list: &DisplayList) -> Command {
    let mut cut = command.clone();
    while let Some(clip) = cut
        .clip()
        .filter(|id| cell.built_clip(list, *id))
        .and_then(|id| list.clip(id))
    {
        // Kept only where the cut below is made: a stroke that keeps its clip stays a stroke.
        let mut inside = outlined(&cut).unwrap_or_else(|| cut.clone());
        let (Command::Fill { transform, .. } | Command::Image { transform, .. }) = &inside else {
            break;
        };
        let Some(corners) = transform
            .invert()
            .and_then(|inwards| rectangle(&clip.path, clip.transform.then(inwards)))
        else {
            break;
        };
        if let Command::Fill { path, .. } = &mut inside {
            let Some(part) = cut_to(path, corners) else {
                break;
            };
            *path = Arc::new(part);
        } else if !holds_the_unit_square(corners) {
            break;
        }
        inside.set_clip(clip.parent);
        cut = inside;
    }
    cut
}

/// The fill that paints what a stroke of one straight line paints, or `None` for another command.
///
/// §8.4.3.3's Table 53 ends a butt cap "at the endpoint of the path" and carries a projecting
/// square one half the line width past it, so either outline is a rectangle in the space the
/// width is stated in. `None` where the outline is not one polygon that any device agrees on:
///
/// - a round cap or a curve, whose outline is curved;
/// - a dash or a second line, whose pieces may cover one pixel twice where they meet;
/// - a width of zero and §10.7.5's adjustment, which are a device pixel's to say;
/// - a line of no length, which has no direction to be wide across.
fn outlined(command: &Command) -> Option<Command> {
    let Command::Stroke {
        path,
        transform,
        stroke,
        paint,
        clip,
        mask,
        blend,
    } = command
    else {
        return None;
    };
    let [PathCommand::MoveTo(from), PathCommand::LineTo(to)] = *path.commands() else {
        return None;
    };
    if stroke.adjust || stroke.width <= 0.0 || !stroke.dash_array.is_empty() {
        return None;
    }
    let half = stroke.width / 2.0;
    let past_the_end = match stroke.cap {
        LineCap::Butt => 0.0,
        LineCap::Square => half,
        LineCap::Round => return None,
    };
    let (across, up) = (to.x - from.x, to.y - from.y);
    let length = across.hypot(up);
    if !(length.is_finite() && length > 0.0) {
        return None;
    }
    let (across, up) = (across / length, up / length);
    // A corner `along` the line from `end` and `aside` to its left.
    let corner = |end: Point, along: f32, aside: f32| {
        Point::new(
            across.mul_add(along, end.x) - up * aside,
            up.mul_add(along, end.y) + across * aside,
        )
    };
    let mut outline = Path::new();
    outline.extend(&[
        PathCommand::MoveTo(corner(from, -past_the_end, -half)),
        PathCommand::LineTo(corner(to, past_the_end, -half)),
        PathCommand::LineTo(corner(to, past_the_end, half)),
        PathCommand::LineTo(corner(from, -past_the_end, half)),
        PathCommand::Close,
    ]);
    Some(Command::Fill {
        path: Arc::new(outline),
        transform: *transform,
        fill_rule: FillRule::NonZero,
        paint: paint.clone(),
        clip: *clip,
        mask: *mask,
        blend: *blend,
    })
}

/// Whether the unit square an image fills lies within `corners`, to within [`TOUCHING`].
fn holds_the_unit_square(corners: [Point; 4]) -> bool {
    let [a, b, c, d] = corners;
    [(a, b), (b, c), (c, d), (d, a)]
        .into_iter()
        .all(|(from, to)| {
            let length = (to.x - from.x).hypot(to.y - from.y);
            [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
                .into_iter()
                .all(|(x, y)| left_of(from, to, Point::new(x, y)) >= -TOUCHING * length)
        })
}

/// The four corners of a path that is one rectangle and encloses an area, mapped by `at`.
///
/// Counter-clockwise, so that the inside is on the left of every side. A rectangle of no width or
/// height is not one here: Table 74's NOTE 1 has it paint one pixel, which is the clip's to do.
fn rectangle(path: &Path, at: Transform) -> Option<[Point; 4]> {
    let (corners, back) = match *path.commands() {
        [
            PathCommand::MoveTo(a),
            PathCommand::LineTo(b),
            PathCommand::LineTo(c),
            PathCommand::LineTo(d),
            PathCommand::Close,
        ] => ([a, b, c, d], a),
        [
            PathCommand::MoveTo(a),
            PathCommand::LineTo(b),
            PathCommand::LineTo(c),
            PathCommand::LineTo(d),
            PathCommand::LineTo(back),
            PathCommand::Close,
        ] => ([a, b, c, d], back),
        _ => return None,
    };
    let [a, b, c, d] = corners;
    #[expect(
        clippy::float_cmp,
        reason = "a rectangle's corners are stated with the same numbers, not computed ones"
    )]
    let upright = a.x == d.x && b.x == c.x && a.y == b.y && c.y == d.y;
    #[expect(
        clippy::float_cmp,
        reason = "a rectangle's corners are stated with the same numbers, not computed ones"
    )]
    let on_its_side = a.x == b.x && c.x == d.x && a.y == d.y && b.y == c.y;
    if back != a || !(upright || on_its_side) {
        return None;
    }
    let [a, b, c, d] = corners.map(|corner| at.apply(corner));
    let turn = left_of(a, b, c);
    if turn > 0.0 {
        Some([a, b, c, d])
    } else if turn < 0.0 {
        Some([d, c, b, a])
    } else {
        None
    }
}

/// How far `point` lies to the left of the line from `from` to `to`, in units of its length.
fn left_of(from: Point, to: Point, point: Point) -> f32 {
    (to.x - from.x).mul_add(point.y - from.y, -((to.y - from.y) * (point.x - from.x)))
}

/// `path` cut to the convex polygon `corners`, or `None` where it holds a curve or a subpath that
/// encloses nothing, which §10.7.4 still paints as a line or a pixel and a cut would lose.
///
/// Each subpath is cut by each side in turn, a point outside replaced by where its lines cross the
/// side. That moves the subpath only outside the polygon, so the winding number of every point
/// inside is what it was and the path keeps its fill rule, whatever the subpaths do to one another.
fn cut_to(path: &Path, corners: [Point; 4]) -> Option<Path> {
    if path.collapses() {
        return None;
    }
    let subpaths = polygons(path)?;
    let mut cut = Path::new();
    let [a, b, c, d] = corners;
    for mut points in subpaths {
        for (from, to) in [(a, b), (b, c), (c, d), (d, a)] {
            points = left_part(&points, from, to);
        }
        if points.is_empty() {
            continue;
        }
        let mut part = Path::new();
        for (at, point) in points.into_iter().enumerate() {
            part.push(if at == 0 {
                PathCommand::MoveTo(point)
            } else {
                PathCommand::LineTo(point)
            });
        }
        part.push(PathCommand::Close);
        // A subpath outside a side it touches is cut to a piece of that side, which encloses
        // nothing and states no line of its own.
        if !part.collapses() {
            cut.extend(part.commands());
        }
    }
    Some(cut)
}

/// The corners of each subpath of `path`, or `None` where it holds a curve.
fn polygons(path: &Path) -> Option<Vec<Vec<Point>>> {
    let mut subpaths: Vec<Vec<Point>> = Vec::new();
    // Where the next segment starts when no `m` says: after a close, the subpath's own start.
    let mut resumed: Option<Point> = None;
    for command in path.commands() {
        match *command {
            PathCommand::MoveTo(point) => {
                subpaths.push(vec![point]);
                resumed = None;
            }
            PathCommand::LineTo(point) => {
                if let Some(start) = resumed.take() {
                    subpaths.push(vec![start]);
                }
                subpaths.last_mut()?.push(point);
            }
            PathCommand::CurveTo(..) => return None,
            PathCommand::Close => resumed = subpaths.last().and_then(|last| last.first().copied()),
        }
    }
    Some(subpaths)
}

/// The part of the closed polygon `points` on the left of the line through `from` and `to`.
fn left_part(points: &[Point], from: Point, to: Point) -> Vec<Point> {
    let mut kept = Vec::with_capacity(points.len().saturating_add(1));
    let Some(mut before) = points.last().copied() else {
        return kept;
    };
    let mut side_before = left_of(from, to, before);
    for &point in points {
        let side = left_of(from, to, point);
        if (side_before < 0.0) != (side < 0.0) {
            let share = side_before / (side_before - side);
            kept.push(Point::new(
                (point.x - before.x).mul_add(share, before.x),
                (point.y - before.y).mul_add(share, before.y),
            ));
        }
        if side >= 0.0 {
            kept.push(point);
        }
        (before, side_before) = (point, side);
    }
    kept
}

/// The map from a page displacement to one in the space of a path placed by `transform`.
///
/// `None` where there is none, and where the path does not open with its own `m`: Table 58 starts
/// such a segment from the current point, which in a joined path is the site before's.
fn inwards(path: &Path, transform: Transform) -> Option<Transform> {
    if !matches!(path.commands().first(), Some(PathCommand::MoveTo(_))) {
        return None;
    }
    linear(transform).invert()
}

/// `transform` without its translation: what it does to a displacement.
fn linear(transform: Transform) -> Transform {
    Transform {
        e: 0.0,
        f: 0.0,
        ..transform
    }
}

/// `path` once at every site, in the path's own space.
fn at_sites(path: &Path, inwards: Transform, sites: &[Point]) -> Path {
    let mut joined = Path::new();
    for site in sites {
        let by = inwards.apply(*site);
        joined.extend_transformed(path, Transform::translate(by.x, by.y));
    }
    joined
}

/// How far apart, along each axis, two sites have to stand for a class to hold them both.
#[derive(Debug, Default)]
struct Apart {
    /// The distance each command's own regions ask for.
    least: (f32, f32),
    /// The hull of what the cell paints, over all its commands.
    painted: Option<(Span, Span)>,
}

impl Apart {
    /// Takes in one command, whose mark and clips have the extents `regions`.
    ///
    /// What the command paints lies in every region, so it is enough that along each axis there is
    /// **one** of them no other site's copy of any region reaches: a point painted then lies in
    /// that one of a single site, and so in every other region of that site alone. That is what
    /// lets a mark run far past the cell's box and still be apart, when the box is what holds it.
    fn keep_apart(&mut self, regions: &[Rect]) -> Option<()> {
        let across: Vec<Span> = regions
            .iter()
            .map(|region| Span {
                low: region.min.x,
                high: region.max.x,
            })
            .collect();
        let up: Vec<Span> = regions
            .iter()
            .map(|region| Span {
                low: region.min.y,
                high: region.max.y,
            })
            .collect();
        self.least = (
            self.least.0.max(least_apart(&across)?),
            self.least.1.max(least_apart(&up)?),
        );
        let painted = (common(&across), common(&up));
        self.painted = Some(
            self.painted
                .map_or(painted, |(x, y)| (x.hull(painted.0), y.hull(painted.1))),
        );
        Some(())
    }

    /// The least whole numbers of `step` that are at least this far apart.
    fn stride(&self, step: (f32, f32)) -> Option<(NonZeroU32, NonZeroU32)> {
        let (x, y) = self.painted?;
        Some((
            steps(self.least.0.max(x.length()), step.0)?,
            steps(self.least.1.max(y.length()), step.1)?,
        ))
    }
}

/// The least displacement at which some one of `spans` is clear of every one of them moved.
fn least_apart(spans: &[Span]) -> Option<f32> {
    spans
        .iter()
        .map(|kept| {
            spans.iter().fold(0.0_f32, |least, other| {
                least.max(other.high - kept.low).max(kept.high - other.low)
            })
        })
        .filter(|least| least.is_finite())
        .min_by(f32::total_cmp)
}

/// Where all of `spans` meet, which is empty — a length below zero — where they do not.
fn common(spans: &[Span]) -> Span {
    spans.iter().fold(
        Span {
            low: f32::NEG_INFINITY,
            high: f32::INFINITY,
        },
        |common, span| Span {
            low: common.low.max(span.low),
            high: common.high.min(span.high),
        },
    )
}

impl Span {
    /// The least span holding both.
    fn hull(self, other: Self) -> Self {
        Self {
            low: self.low.min(other.low),
            high: self.high.max(other.high),
        }
    }

    /// How long it is.
    fn length(self) -> f32 {
        self.high - self.low
    }
}

/// The least whole number of steps covering `distance`, or `None` past [`MAX_STRIDE`].
fn steps(distance: f32, step: f32) -> Option<NonZeroU32> {
    let wanted = distance / step - TOUCHING;
    (1..=MAX_STRIDE)
        .find(|count| wanted <= f32::from(*count))
        .and_then(|count| NonZeroU32::new(u32::from(count)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::{BlendMode, Color, FillRule};

    /// A closed polygon.
    fn polygon(points: &[(f32, f32)]) -> Path {
        let mut path = Path::new();
        for (at, &(x, y)) in points.iter().enumerate() {
            let point = Point::new(x, y);
            path.push(if at == 0 {
                PathCommand::MoveTo(point)
            } else {
                PathCommand::LineTo(point)
            });
        }
        path.push(PathCommand::Close);
        path
    }

    /// The unit box, counter-clockwise.
    const UNIT: [Point; 4] = [
        Point { x: 0.0, y: 0.0 },
        Point { x: 1.0, y: 0.0 },
        Point { x: 1.0, y: 1.0 },
        Point { x: 0.0, y: 1.0 },
    ];

    /// A cell of one opaque fill of `path`, one unit to a step, joined.
    fn joined(path: Path) -> JoinedCell {
        let mut list = DisplayList::new(crate::geom::Size {
            width: 10.0,
            height: 10.0,
        });
        let at = crate::repeat::Mark::of(&list);
        list.push(Command::Fill {
            path: Arc::new(path),
            transform: Transform::IDENTITY,
            fill_rule: FillRule::NonZero,
            paint: Paint::Solid(Color::BLACK),
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        });
        let cell = Cell::drawn(&list, at, None);
        JoinedCell::of(&cell, &list, Transform::IDENTITY, (1.0, 1.0)).expect("a cell of one path")
    }

    /// The part of a figure inside the box is kept, with the winding it had there.
    #[test]
    fn a_fill_is_cut_to_the_part_of_it_inside_the_box() {
        // A square of side 2 about the box, cut to the box itself: its own area is the box's.
        let around = polygon(&[(-0.5, -0.5), (1.5, -0.5), (1.5, 1.5), (-0.5, 1.5)]);
        let cut = cut_to(&around, UNIT).expect("straight lines");
        assert!((cut.signed_area().abs() - 1.0).abs() < 1e-6, "{cut:?}");
        // Half in and half out keeps half.
        let across = polygon(&[(0.5, 0.0), (1.5, 0.0), (1.5, 1.0), (0.5, 1.0)]);
        let cut = cut_to(&across, UNIT).expect("straight lines");
        assert!((cut.signed_area().abs() - 0.5).abs() < 1e-6, "{cut:?}");
    }

    /// A subpath that only touches the box from outside leaves no line on its edge.
    #[test]
    fn a_fill_that_touches_the_box_from_outside_leaves_nothing() {
        let beside = polygon(&[(1.0, 0.0), (2.0, 0.0), (2.0, 1.0), (1.0, 1.0)]);
        assert!(cut_to(&beside, UNIT).expect("straight lines").is_empty());
    }

    /// A curve and a subpath without an area are not cut: the clip stays on them.
    #[test]
    fn what_cannot_be_cut_exactly_keeps_its_clip() {
        let mut curve = Path::new();
        curve.push(PathCommand::MoveTo(Point::new(0.0, 0.0)));
        curve.push(PathCommand::CurveTo(
            Point::new(0.0, 1.0),
            Point::new(1.0, 1.0),
            Point::new(1.0, 0.0),
        ));
        assert!(cut_to(&curve, UNIT).is_none());
        assert!(cut_to(&polygon(&[(0.0, 0.5), (1.0, 0.5)]), UNIT).is_none());
    }

    /// Every subpath of a block stands where its site does, whatever the command's own transform.
    #[test]
    fn a_block_holds_the_mark_once_at_every_site() {
        let cell = joined(polygon(&[(0.0, 0.0), (0.5, 0.0), (0.5, 0.5)]));
        let block = cell.block(&[Point::new(0.0, 0.0), Point::new(3.0, 2.0)]);
        let path = block.commands()[0].path().expect("a path").clone();
        assert_eq!(path.commands().len(), 8, "two sites of four segments");
        assert_eq!(cell.segments(), 4);
        let bounds = path.bounds(Transform::IDENTITY).expect("bounds");
        assert_eq!((bounds.max.x, bounds.max.y), (3.5, 2.5));
    }
}
