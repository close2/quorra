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
//!   is where some tile lies clear of every region: what lies under the region is the same marks
//!   that tile shows. Where every tile meets the region, no tile shows them elsewhere, and a cell
//!   whose own marks meet the region refuses the page as a cell drawn once does;
//! - a cell that shows **text**, an **inline image**, a **shading** or a **form** under the region
//!   refuses the page: the walk is held to the interpreter's placed codes, which a cell's text is
//!   not among, and the rest would need the cell rewritten.

use pdf_render::Transform;
use pdf_render::geom::Point;
use pdf_syntax::lexer::{Lexer, Token};
use pdf_syntax::object::{Name, Object, Stream};

use super::{MAX_DEPTH, Walk, bbox_of_points, overlaps, stated_matrix};

/// The most tiles of one cell the walk enters for one painted path. A region covering more is
/// answered without entering them, or refuses the page ([`Walk::enter_tiling_cell`]).
const MAX_TILES: usize = 64;

/// The most tile positions one question examines: each is a few multiplications, so the bound is
/// far above what a page shows and only stops a step too small to be a pattern's.
const MAX_EXAMINED: usize = 1 << 16;

impl Walk<'_> {
    /// A path or a removed glyph painted in the tiling pattern `/name` meets the region over
    /// `painted`, its box in the display list's space: the cell is entered at each tile the region
    /// meets (see the module comment), or the page is refused by name.
    pub(super) fn enter_tiling_cell(
        &mut self,
        name: &[u8],
        entry: &Object,
        painted: [f32; 4],
    ) -> Result<(), String> {
        let shown = String::from_utf8_lossy(name);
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
        let number = |key: &str| self.document.get_key(&stream.dict, key).as_number();
        let bbox: Vec<f64> = self
            .document
            .get_key(&stream.dict, "BBox")
            .as_array()
            .map_or_default(|items| {
                items
                    .iter()
                    .filter_map(|item| self.document.resolve(item).as_number())
                    .collect()
            });
        let (Some(x_step), Some(y_step), [x0, y0, x1, y1]) =
            (number("XStep"), number("YStep"), bbox.as_slice())
        else {
            return Err(refuse("its /BBox, /XStep or /YStep is not stated"));
        };
        if x_step == 0.0 || y_step == 0.0 {
            return Err(refuse("Table 75 forbids a zero /XStep or /YStep"));
        }
        let to_display = stated_matrix(self.document, &stream.dict).then(self.stream_base);
        let area = match self.graphics.clip {
            Some(clip) => [
                painted[0].max(clip[0]),
                painted[1].max(clip[1]),
                painted[2].min(clip[2]),
                painted[3].min(clip[3]),
            ],
            None => painted,
        };
        let cell = [*x0, *y0, *x1, *y1].map(narrow);
        let tiling = Tiling {
            to_display,
            cell,
            steps: [x_step, y_step].map(narrow),
        };
        let mut under: Vec<Transform> = Vec::new();
        let mut every = true;
        for region in &self.regions {
            // What the area paints in this region, which is all of the tiles there is to read.
            let shared = [
                area[0].max(region[0]),
                area[1].max(region[1]),
                area[2].min(region[2]),
                area[3].min(region[3]),
            ];
            let Some(found) = tiling.meeting(shared) else {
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
        // A cell's paths are the pattern itself only where some tile clear of every region shows
        // all of them; a cell whose every tile meets the region shows its marks nowhere else
        // (2387-Y16).
        let shown = || tiling.meeting(area).into_iter().flatten().flatten();
        let elsewhere = shown().any(|tile| {
            let placed = cell_box(tile, cell);
            !self.regions.iter().any(|region| overlaps(*region, placed))
        });
        if !every {
            // Every tile holds the same marks, so a cell of paths that some tile outside every
            // region shows is kept however many tiles the region covers; anything else would have
            // to be read at each of them.
            if elsewhere && !holds_an_image {
                return Ok(());
            }
            return Err(refuse(
                "the region covers more of its tiles than this removal reads the cell at",
            ));
        }
        let repeated = (shown().nth(1).is_some(), elsewhere);
        match self.walk_cell(entry, stream, &data, (&under, repeated))? {
            Some(why) => Err(refuse(why)),
            None => Ok(()),
        }
    }

    /// Walks the cell at each tile under the region. Returns `Ok(None)` where what the walk asked
    /// for may stand — image clears of a cell drawn once, or nothing at all — and the reason
    /// otherwise.
    fn walk_cell(
        &mut self,
        entry: &Object,
        stream: &Stream,
        data: &[u8],
        (under, (repeated, shown_elsewhere)): (&[Transform], (bool, bool)),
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
        let located_before = self.located.len();
        let groups_before = self.groups.len();
        let paths_before = self.paths_cut;
        let mut rewritten = false;
        for tile in under {
            let saved = self.enter_frame(resources.clone(), *tile, None, false);
            if let Some(id) = pattern_id {
                self.forms_open.push(id);
            }
            if shared {
                self.inside_shared = self.inside_shared.saturating_add(1);
            }
            let outer = std::mem::replace(&mut self.in_cell, true);
            let walked = self.run_stream(data);
            self.in_cell = outer;
            if shared {
                self.inside_shared = self.inside_shared.saturating_sub(1);
            }
            let (edits, states, (named, overrides, masks), _) = self.leave_frame(saved);
            if pattern_id.is_some() {
                self.forms_open.pop();
            }
            walked?;
            rewritten |= !edits.is_empty()
                || !states.is_empty()
                || !named.is_empty()
                || !overrides.is_empty()
                || !masks.is_empty();
        }
        // The cell's paths are not cut by this walk, and a shading a cell paints is not
        // destroyed in it: what the walk asked of them only says whether they meet the region.
        self.paths_cut = paths_before;
        rewritten |= self.located.len() > located_before;
        self.located.truncate(located_before);
        self.groups.truncate(groups_before);
        let cleared = self.clears.len() > clears_before;
        let why = if repeated && cleared {
            Some(
                "its cell draws an image under the region and is drawn in more than one tile, and \
                 one image cannot be destroyed under the region and kept in the tiles outside it",
            )
        } else if repeated {
            (rewritten && !shown_elsewhere).then_some(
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

/// The display-space box of the cell's `/BBox` under one tile's placement.
fn cell_box(tile: Transform, cell: [f32; 4]) -> [f32; 4] {
    let corners = [
        (cell[0], cell[1]),
        (cell[2], cell[1]),
        (cell[2], cell[3]),
        (cell[0], cell[3]),
    ]
    .map(|(x, y)| tile.apply(Point::new(x, y)));
    bbox_of_points(
        &corners
            .iter()
            .flat_map(|p| [p.x, p.y])
            .collect::<Vec<f32>>(),
    )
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
    /// past [`MAX_EXAMINED`]. `None` in place of the walk where the matrix cannot be inverted.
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
            whole(a.min(b).floor())..=whole(a.max(b).ceil())
        };
        let (cell, steps) = (self.cell, self.steps);
        // An area with no extent is met by no tile.
        let empty = area[0] >= area[2] || area[1] >= area[3];
        let across = span(reach[0], reach[2], cell[0], cell[2], steps[0]);
        let up = span(reach[1], reach[3], cell[1], cell[3], steps[1]);
        let indices = across
            .filter(move |_| !empty)
            .flat_map(move |i| up.clone().map(move |j| (i, j)));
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
                    Ok(tile) => overlaps(cell_box(tile, cell), area).then_some(Some(tile)),
                    Err(()) => Some(None),
                }),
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

#[expect(
    clippy::cast_possible_truncation,
    reason = "a tile index is clamped to a range far inside i64 before the cast"
)]
fn whole(value: f32) -> i64 {
    value.clamp(-1.0e6, 1.0e6) as i64
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a tile index is at most a million in magnitude, exact in f32's range of integers \
              to sixteen million"
)]
fn as_step(index: i64) -> f32 {
    index as f32
}
