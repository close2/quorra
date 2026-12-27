//! A §8.7.3 tiling pattern's cell under a redaction region, ISO 32000-2 §8.7.3.1 and §12.5.6.23.
//!
//! A path filled or stroked with a tiling pattern is cut like any other, and the cut removes the
//! painted *area* in the region; a glyph drawn in one is removed with its code, and its area goes
//! with it (ADR 3963). The marks the area showed there are not the path's, though: they
//! are the pattern cell's, a content stream of its own, and a cut that leaves them in that stream
//! has hidden them by a clip — which §12.5.6.23 forbids for an image outright: "clipping or image
//! masks shall not be used to hide that data". So the cell is entered (2324-D01, ADR 3946).
//!
//! **Where the cell is drawn.** §8.7.3.1 gives the pattern matrix as the map from pattern space to
//! "the default coordinate space of the pattern's parent content stream", and Table 75 places a
//! copy of the cell at every multiple of `/XStep` and `/YStep` in pattern space. The tiles this
//! removal reads are the ones whose `/BBox` meets both the painted area (the path's box, narrowed
//! by the clip) and the region.
//!
//! **What is removed and what refuses.** A cell is one stream, drawn at every tile, so it can be
//! edited for the region only where one tile is all the painted area shows of it:
//!
//! - a cell drawn **once** in the painted area has its images' samples under the region destroyed
//!   in place, as a page's are ([`super::Walk::plan_image_clear`]); its own paths meeting the
//!   region, or an image another page also draws, would need the cell rewritten for this page, which
//!   this removal does not do, and refuse the page by name;
//! - a cell drawn **more than once** whose images the region meets refuses the page: one image
//!   object cannot be destroyed under the region and kept in the tiles outside it. A cell holding
//!   only paths is the pattern itself, repeated at every tile the area shows, and is kept as it
//!   is where some tile shows, clear of every region, the part of the cell the regions cover: what
//!   lies under them is the same marks that tile shows. The tile counts only where that part of it
//!   is certain to be painted ([`super::certain`], ADR 9964), since a box that merely touches a
//!   tile says nothing about what it shows. Where no tile does, a cell whose own marks meet the
//!   region refuses the page as a cell drawn once does;
//! - a cell that shows **text**, an **inline image**, a **shading** or a **form** under the region
//!   refuses the page: the walk is held to the interpreter's placed codes, which a cell's text is
//!   not among, and the rest would need the cell rewritten.

use pdf_render::Transform;
use pdf_render::geom::Point;
use pdf_syntax::lexer::{Lexer, Token};
use pdf_syntax::object::{Name, Object, ObjectId, Stream};

use super::certain::{shared, shows};
use super::selected::Selected;
use super::{MAX_DEPTH, Walk, bbox_of_points, overlaps, stated_matrix};

/// The most tiles of one cell the walk enters for one painted path. A region covering more is
/// answered without entering them, or refuses the page ([`Walk::enter_tiling_cell`]).
const MAX_TILES: usize = 64;

/// The most tile positions one question examines: each is a few multiplications, so the bound is
/// far above what a page shows and only stops a step too small to be a pattern's.
const MAX_EXAMINED: usize = 1 << 16;

/// The most tiles clear of every region that are followed for whether the reader is certain to see
/// what a kept cell shows under one ([`super::kept`]): the first few say as much as all.
const MAX_SHOWN: usize = 8;

/// The furthest tile from a pattern's origin whose place is read: up to it an index is exact in
/// `f32` with a margin for the tiles beside it, and past it the page is refused.
const MAX_INDEX: f32 = 1.0e6;

impl Walk<'_> {
    /// A path or a removed glyph painted in the tiling pattern `/name` meets the region over
    /// `painted`, its box in the display list's space, of which the `certain` rectangles are painted
    /// whole: the cell is entered at each tile the region meets (see the module comment), or the
    /// page is refused by name.
    pub(super) fn enter_tiling_cell(
        &mut self,
        selected: &Selected,
        entry: &Object,
        (painted, certain): ([f32; 4], &[[f32; 4]]),
    ) -> Result<(), String> {
        let shown = String::from_utf8_lossy(&selected.name);
        let refuse = |why: &str| {
            format!(
                "§8.7.3: marks painted in the tiling pattern /{shown} meets the region, and {why}; \
                 the page is refused rather than leave the cell's marks under the cut"
            )
        };
        let object = self.document.resolve(entry);
        let Some(stream) = object.as_stream() else {
            return Err(refuse("the pattern is not a stream"));
        };
        let tiling = self.tiling_of(stream, selected.base).map_err(refuse)?;
        let cell = tiling.cell;
        let area = self.within_the_clip(painted);
        if let Some(id) = entry.as_reference() {
            self.shows_tiles(id, tiling, area);
        }
        let mut under: Vec<Transform> = Vec::new();
        // The part of the cell the regions cover at some tile, in pattern space.
        let mut covered: Option<[f32; 4]> = None;
        let mut every = true;
        for region in self.regions.iter() {
            // What the area paints in this region, which is all of the tiles there is to read.
            let inside = shared(area, *region);
            let Some(found) = tiling.meeting(inside) else {
                return Err(refuse("its pattern matrix cannot be inverted"));
            };
            for tile in found {
                let Some(tile) = tile else {
                    every = false;
                    break;
                };
                if !under.contains(&tile) {
                    under.push(tile);
                }
                if let Some(inverse) = tile.invert() {
                    let part = box_under(inverse, shared(inside, box_under(tile, cell)));
                    covered = Some(covered.map_or(part, |covered| enclosing(covered, part)));
                }
                if under.len() > MAX_TILES {
                    every = false;
                    break;
                }
            }
        }
        if under.is_empty() && every {
            return Ok(());
        }
        let Some(data) = self.document.decoded_stream_data(stream) else {
            return Err(refuse("its cell did not decode"));
        };
        // Read once for what it draws, whether or not it is walked at a tile afterwards.
        self.charge(&data)?;
        let holds_an_image = self.cell_draws(stream, &data).map_err(refuse)?;
        // A cell's paths are the pattern itself only where some tile shows, clear of every region,
        // all of them that the regions cover; a cell no tile of which does shows them nowhere else
        // (2387-Y16, 3270-C05). Where the tiles are more than were read, that is the whole cell.
        let covered = covered.filter(|_| every).unwrap_or(cell);
        let shown = || tiling.meeting(area).into_iter().flatten().flatten();
        let elsewhere: Vec<[f32; 4]> = if certain.is_empty() {
            Vec::new()
        } else {
            shown()
                .map(|tile| box_under(tile, covered))
                .filter(|there| {
                    !self.regions.iter().any(|region| overlaps(*region, *there))
                        && certain.iter().any(|painted| shows(*painted, *there))
                })
                .take(MAX_SHOWN)
                .collect()
        };
        if !every {
            // Every tile holds the same marks, so a cell of paths that some tile outside every
            // region shows is kept however many tiles the region covers; anything else would have
            // to be read at each of them.
            if !elsewhere.is_empty() && !holds_an_image {
                self.cell_kept(entry, &elsewhere);
                return Ok(());
            }
            return Err(refuse(
                "the region covers more of its tiles than this removal reads the cell at",
            ));
        }
        let repeated = (shown().nth(1).is_some(), elsewhere.as_slice());
        match self.walk_cell(entry, stream, &data, (&under, repeated))? {
            Some(why) => Err(refuse(why)),
            None => Ok(()),
        }
    }

    /// Where §8.7.3.1 places the cell `stream` in the display list's space, or why it cannot be
    /// said.
    fn tiling_of(&self, stream: &Stream, base: Transform) -> Result<Tiling, &'static str> {
        let number = |key: &str| self.document.get_key(&stream.dict, key).as_number();
        let bbox = super::stated::leading(self.document, &stream.dict, "BBox");
        let (Some(x_step), Some(y_step), [x0, y0, x1, y1]) =
            (number("XStep"), number("YStep"), bbox.as_slice())
        else {
            return Err("its /BBox, /XStep or /YStep is not stated");
        };
        if x_step == 0.0 || y_step == 0.0 {
            return Err("Table 75 forbids a zero /XStep or /YStep");
        }
        Ok(Tiling {
            to_display: stated_matrix(self.document, &stream.dict).then(base),
            // §7.9.5: any two diagonally opposite corners state a rectangle.
            cell: [x0.min(*x1), y0.min(*y1), x0.max(*x1), y0.max(*y1)].map(narrow),
            steps: [x_step, y_step].map(narrow),
        })
    }

    /// The part of the box `painted` the clip leaves.
    fn within_the_clip(&self, painted: [f32; 4]) -> [f32; 4] {
        self.graphics
            .clip
            .map_or(painted, |clip| shared(painted, clip))
    }

    /// Marks painted in the pattern `selected` clear of every region show the cell too, at the tiles
    /// their box `painted` meets.
    pub(super) fn tiles_shown_clear(&mut self, selected: &Selected, painted: [f32; 4]) {
        let Some(entry) = &selected.entry else {
            return;
        };
        let Some(id) = entry.as_reference() else {
            return;
        };
        let object = self.document.resolve(entry);
        let Some(stream) = object.as_stream() else {
            return;
        };
        // A pattern whose tiles cannot be placed is refused where a region meets it, and is entered
        // nowhere.
        if let Ok(tiling) = self.tiling_of(stream, selected.base) {
            self.shows_tiles(id, tiling, self.within_the_clip(painted));
        }
    }

    /// Notes at which tiles an area painted in the pattern `id` shows its cell.
    fn shows_tiles(&mut self, id: ObjectId, tiling: Tiling, area: [f32; 4]) {
        // Two tiles say all there is to say, so no more are read.
        for tile in tiling.meeting(area).into_iter().flatten().take(2) {
            let now = match (self.cells_shown.get(&id), tile) {
                (None, Some(tile)) => CellShown::At(tile),
                (Some(CellShown::At(before)), Some(tile)) if *before == tile => continue,
                _ => CellShown::AtSeveral,
            };
            self.cells_shown.insert(id, now);
        }
    }

    /// Refuses the page where a cell whose image was cleared in place is shown at another tile by
    /// other marks of the page: §12.5.6.23 removes the content of the region, and those marks are
    /// not in it (ADR 9964). Asked when the page is read, since the other marks may come first or
    /// last.
    pub(super) fn cleared_cells_show_once(&self) -> Result<(), String> {
        let several = self
            .cells_cleared
            .iter()
            .find(|id| matches!(self.cells_shown.get(id), Some(CellShown::AtSeveral)));
        several.map_or(Ok(()), |id| {
            Err(format!(
                "§8.7.3: the cell of the tiling pattern object {} draws an image under the region, \
                 and other marks of the page show the cell at another tile; one image cannot be \
                 destroyed under the region and kept there; the page is refused",
                id.number
            ))
        })
    }

    /// Walks the cell at each tile under the region. Returns `Ok(None)` where what the walk asked
    /// for may stand — image clears of a cell drawn once, or nothing at all — and the reason
    /// otherwise.
    fn walk_cell(
        &mut self,
        entry: &Object,
        stream: &Stream,
        data: &[u8],
        (under, (repeated, elsewhere)): (&[Transform], (bool, &[[f32; 4]])),
    ) -> Result<Option<&'static str>, String> {
        let pattern_id = entry.as_reference();
        if pattern_id.is_some_and(|id| self.forms_open.contains(&id)) {
            return Ok(Some("its cell paints itself"));
        }
        if self.forms_open.len() >= MAX_DEPTH {
            return Ok(Some(
                "patterns and forms are nested deeper than this removal walks",
            ));
        }
        let resources = self.resources_of(&stream.dict);
        let shared = !pattern_id.is_some_and(|id| self.owns(id, "Pattern"));
        let clears_before = self.clears.len();
        let cut_before = self.images_cut;
        // A list of the cell's own: what a cell asks of a shading the page asked about too would
        // otherwise join the page's request, and the page's replacement lose what lies under a
        // tile.
        let located_before = std::mem::take(&mut self.located);
        let asked_before = std::mem::take(&mut self.seen.asked);
        let groups_before = self.groups.len();
        let paths_before = self.paths_cut;
        let deferred_before = self.deferred.len();
        let mut rewritten = false;
        for tile in under {
            let saved = self.enter_frame(resources.clone(), *tile, None, false);
            let bounds = super::stated::leading_box(self.document, &stream.dict, "BBox");
            self.enter_bounds(bounds, *tile);
            if let Some(id) = pattern_id {
                self.forms_open.push(id);
            }
            if shared {
                self.inside_shared = self.inside_shared.saturating_add(1);
            }
            let outer = std::mem::replace(&mut self.in_cell, true);
            let walked = self.run_stream(data);
            self.in_cell = outer;
            rewritten |= self.forget_asked(deferred_before);
            if shared {
                self.inside_shared = self.inside_shared.saturating_sub(1);
            }
            let (edits, states, named, _) = self.leave_frame(saved);
            if pattern_id.is_some() {
                self.forms_open.pop();
            }
            walked?;
            rewritten |= !edits.is_empty() || !states.is_empty() || !named.is_empty();
        }
        // The cell's paths are not cut by this walk, and a shading a cell paints is not
        // destroyed in it: what the walk asked of them only says whether they meet the region.
        self.paths_cut = paths_before;
        rewritten |= !self.located.is_empty();
        self.located = located_before;
        self.seen.asked = asked_before;
        self.groups.truncate(groups_before);
        let cleared = self.images_cut > cut_before;
        let why = if repeated && cleared {
            Some(
                "its cell draws an image under the region and is drawn in more than one tile, and \
                 one image cannot be destroyed under the region and kept in the tiles outside it",
            )
        } else if repeated {
            (rewritten && elsewhere.is_empty()).then_some(
                "its cell's own marks meet the region in every tile the painted area shows, so no \
                 tile outside the region shows them, and this removal does not rewrite a cell",
            )
        } else {
            rewritten.then_some(
                "its cell's own marks meet the region, or its image is one something else also \
                 draws, and this removal does not rewrite a cell for one page",
            )
        };
        if why.is_some() {
            self.clears.truncate(clears_before);
        } else if cleared && let Some(id) = pattern_id {
            self.cells_cleared.insert(id);
        } else if rewritten {
            self.cell_kept(entry, elsewhere);
        }
        Ok(why)
    }

    /// What the cell's own stream draws that this removal does not edit in a cell: text (`Tj`,
    /// `TJ`, `'`, `"`, §9.4.3), an inline image (`BI`, §8.9.7), a shading (`sh`, §8.7.4.2) or a
    /// form (`Do` on a form `XObject`, §8.10), the first found, as the error; otherwise whether it
    /// draws an image.
    fn cell_draws(&self, stream: &Stream, data: &[u8]) -> Result<bool, &'static str> {
        let resources = self.resources_of(&stream.dict).names;
        let xobjects = self.document.get_key(&resources, "XObject");
        let mut draws_an_image = false;
        let mut lexer = Lexer::new(data);
        let mut last_name: Option<Vec<u8>> = None;
        while let Some(token) = lexer.next_token() {
            match token {
                Token::Name(name) => last_name = Some(name),
                Token::Keyword(b"Tj" | b"TJ" | b"'" | b"\"") => {
                    return Err("its cell shows text, which this removal does not edit in a cell");
                }
                Token::Keyword(b"BI") => {
                    return Err(
                        "its cell holds an inline image, which this removal does not edit in a \
                         cell",
                    );
                }
                Token::Keyword(b"sh") => {
                    return Err(
                        "its cell paints a shading, which this removal does not edit in a cell",
                    );
                }
                Token::Keyword(b"Do") => {
                    let target = last_name.as_ref().and_then(|name| {
                        xobjects
                            .as_dict()
                            .and_then(|dict| dict.get_by_name(&Name::new(name.as_slice())))
                            .map(|entry| self.document.resolve(entry))
                    });
                    let image = target
                        .as_ref()
                        .and_then(Object::as_dict)
                        .is_some_and(|dict| {
                            self.document
                                .get_key(dict, "Subtype")
                                .as_name()
                                .is_some_and(|subtype| subtype.as_bytes() == b"Image")
                        });
                    if !image {
                        return Err(
                            "its cell draws a form, which this removal does not edit in a cell",
                        );
                    }
                    draws_an_image = true;
                }
                _ => {}
            }
        }
        Ok(draws_an_image)
    }
}

/// The box around both of two.
fn enclosing(one: [f32; 4], other: [f32; 4]) -> [f32; 4] {
    [
        one[0].min(other[0]),
        one[1].min(other[1]),
        one[2].max(other[2]),
        one[3].max(other[3]),
    ]
}

/// The box around what `transform` makes of the box `area`: a tile's placement of the cell's
/// `/BBox` in display space, or the way back.
fn box_under(transform: Transform, area: [f32; 4]) -> [f32; 4] {
    let corners = [
        (area[0], area[1]),
        (area[2], area[1]),
        (area[2], area[3]),
        (area[0], area[3]),
    ]
    .map(|(x, y)| transform.apply(Point::new(x, y)));
    bbox_of_points(
        &corners
            .iter()
            .flat_map(|p| [p.x, p.y])
            .collect::<Vec<f32>>(),
    )
}

/// The tiles at which a page's marks show one pattern's cell.
#[derive(Clone, Copy)]
pub(super) enum CellShown {
    /// At this placement alone.
    At(Transform),
    /// At more than one, or at some that were not read.
    AtSeveral,
}

/// Where Table 75 places a pattern's cell: `cell` is its `/BBox`, translated by whole multiples of
/// `steps` in pattern space and mapped by `to_display`.
#[derive(Clone, Copy)]
struct Tiling {
    to_display: Transform,
    cell: [f32; 4],
    steps: [f32; 2],
}

impl Tiling {
    /// Every tile placement whose `/BBox` meets `area`, a last item of `None` standing for the ones
    /// past [`MAX_EXAMINED`] or [`MAX_INDEX`]. `None` in place of the walk where the matrix cannot be inverted.
    fn meeting(self, area: [f32; 4]) -> Option<impl Iterator<Item = Option<Transform>>> {
        let inverse = self.to_display.invert()?;
        let corners = [
            (area[0], area[1]),
            (area[2], area[1]),
            (area[2], area[3]),
            (area[0], area[3]),
        ]
        .map(|(x, y)| inverse.apply(Point::new(x, y)));
        let reach = bbox_of_points(
            &corners
                .iter()
                .flat_map(|p| [p.x, p.y])
                .collect::<Vec<f32>>(),
        );
        // Tile k covers [cell_lo + k·step, cell_hi + k·step] along an axis; those meeting
        // [reach_lo, reach_hi] are the k between the two quotients, in either order for a negative
        // step.
        let span = |lo: f32, hi: f32, cell_lo: f32, cell_hi: f32, step: f32| {
            let a = (lo - cell_hi) / step;
            let b = (hi - cell_lo) / step;
            Some(whole(a.min(b).floor())?..=whole(a.max(b).ceil())?)
        };
        let (cell, steps) = (self.cell, self.steps);
        // An area with no extent is met by no tile.
        let empty = area[0] >= area[2] || area[1] >= area[3];
        let across = span(reach[0], reach[2], cell[0], cell[2], steps[0]);
        let up = span(reach[1], reach[3], cell[1], cell[3], steps[1]);
        let unplaced = !empty && (across.is_none() || up.is_none());
        let indices = across
            .zip(up)
            .filter(move |_| !empty)
            .into_iter()
            .flat_map(|(across, up)| across.flat_map(move |i| up.clone().map(move |j| (i, j))));
        Some(
            indices
                .enumerate()
                .map_while({
                    let mut ended = false;
                    move |(examined, (i, j))| {
                        if ended {
                            return None;
                        }
                        if examined >= MAX_EXAMINED {
                            ended = true;
                            return Some(Err(()));
                        }
                        let step =
                            Transform::translate(as_step(i) * steps[0], as_step(j) * steps[1]);
                        Some(Ok(step.then(self.to_display)))
                    }
                })
                .filter_map(move |tile| match tile {
                    Ok(tile) => overlaps(box_under(tile, cell), area).then_some(Some(tile)),
                    Err(()) => Some(None),
                })
                .chain(unplaced.then_some(None)),
        )
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a pattern's /BBox and /Matrix are page numbers, inside f32"
)]
fn narrow(value: f64) -> f32 {
    value as f32
}

/// A tile's index, or `None` where it is past [`MAX_INDEX`] and says no tile's place.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a tile index is held to a range far inside i64 before the cast"
)]
fn whole(value: f32) -> Option<i64> {
    (value.abs() <= MAX_INDEX).then_some(value as i64)
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a tile index is at most a million in magnitude, exact in f32's range of integers \
              to sixteen million"
)]
fn as_step(index: i64) -> f32 {
    index as f32
}
