//! Path construction and painting: §8.5's subpaths, painting operators and clips.
//!
//! [`Interpreter::end_path`] is where a completed path becomes fill, stroke and clip
//! commands, and the free functions carry §8.5.2's subpath rules that every painting route
//! shares.

use std::sync::Arc;

use pdf_render::display_list::Clip;
use pdf_render::{ClipId, Command, FillRule, Paint, Path, PathCommand, Point, Transform};

use super::overprint::{FirstBullet, implicit_group_owed};
use super::pattern::{PatternPaint, Tiled};
use super::report::Unsupported;
use super::transparency::{Painted, implicit_knockout_group};
use super::{GraphicsState, Interpreter};

impl Interpreter<'_> {
    /// Names `MAX_DASHES` where a path is stroked and `stroke`'s dash pattern would cut it into
    /// more dashes than a backend cuts one stroke into, over the part of it the page's boundary
    /// can show: such a pattern is drawn as the coverage it implies (`pdf_render::dashing`, ADRs
    /// 3334 and 3495), which is not the pattern. The region is the page's own boundary under the
    /// stated width, and asks nothing of the device; a list that is not a page counts the whole
    /// path, as a backend drawing it into its own raster may.
    fn note_the_dash_bound(
        &mut self,
        path: &Path,
        stroke: Option<&pdf_render::Stroke>,
        transform: Transform,
    ) {
        let Some(stroke) = stroke else {
            return;
        };
        let region = self.list.content_clip().map(|area| pdf_render::DashRegion {
            area,
            from_path: transform,
        });
        if let pdf_render::Dashing::Coverage(_) =
            pdf_render::dashing(path, stroke, stroke.width, region)
        {
            self.note(Unsupported::LimitReached {
                limit: "MAX_DASHES",
            });
        }
    }

    /// Emits the drawing for a completed path and resets it.
    ///
    /// `fill` and `stroke` say what to paint; `close_before_stroke` is already applied by
    /// the caller. A pending `W` takes effect here, which is what the specification
    /// requires: the clip changes *after* the current path is painted.
    #[expect(
        clippy::too_many_lines,
        reason = "one path's painting: its fill, its stroke, §11.7.4.4's pair and the pending clip \
                  are one sequence of decisions over one state"
    )]
    pub(super) fn end_path(
        &mut self,
        path: &mut Path,
        pending_clip: &mut Option<FillRule>,
        state: &mut GraphicsState,
        fill: Option<FillRule>,
        stroke: Option<bool>,
    ) {
        // Whether the content stream stated a path at all, which is asked *before* the
        // trailing `m` goes: a path the clause disregards down to nothing is not the same
        // thing as a painting operator with no path in front of it, and the two get
        // different answers below.
        let stated = !path.is_empty();

        // §8.5.3.3.1's trailing `m`, removed before anything reads the path: filling,
        // stroking and clipping all disregard it, and this is the one place all three meet.
        drop_trailing_point(path);

        // Hidden optional content still builds its clip below — §8.11.3.1 puts clipping
        // among the graphics state operations that "shall still be applied" — but marks
        // nothing.
        if !path.is_empty() && (fill.is_some() || stroke.is_some()) && !self.is_hidden() {
            // `B` fills *and* strokes one path, and both commands then describe the same
            // geometry; sharing it means the copy happens once rather than twice.
            let shared = Arc::new(path.clone());
            self.note_the_dash_bound(&shared, stroke.and(Some(&state.stroke)), state.transform);
            // Where the two portions start, for §11.6.2 below.
            let mark = self.list.command_count();
            // Which of §11.6.4.3's readings the portions paint under, for §11.7.4.4's group:
            // the one in force at this operator, and whatever a tiling cell among them ran
            // under — not the enclosing content's history (ADR 1301).
            let outer_reading = if fill.is_some() && stroke.is_some() {
                self.open_knockout_reading_scope(state.alpha_is_shape)
            } else {
                self.open_reading_scope(state.alpha_is_shape)
            };

            // A tiling pattern is not a paint: its cell is a content stream, replayed
            // across the area the path covers. Doing that here rather than in the display
            // list keeps the list flat — no backend needs to know what a pattern is.
            let fill_clip = self.paint_clip(state, true);
            let stroke_clip = self.paint_clip(state, false);
            // ISO 32000-2 §11.7.4.3's special overprinting blend mode, asked once per part
            // because §8.6.7 gives stroking and non-stroking operations a parameter each.
            // `state.blend` on every page that does not overprint inside a four-component
            // blending colour space, which is all but a handful.
            let fill_blend = self.overprint_blend(state, false);
            let stroke_blend = self.overprint_blend(state, true);
            // §11.7.4.4's subject is "those path-painting operations that combine filling and
            // stroking a path in a single operation", and §11.6.2's is the same object: both
            // parts have to mark the page before the two clauses have anything to say, which
            // is why a `B` whose fill or stroke is invisible is one object painted once.
            let combined =
                fill.is_some() && stroke.is_some() && state.fill_marks() && state.stroke_marks();
            let (first_bullet, lifted) =
                Self::first_bullet_for_path(state, [fill_blend, stroke_blend], combined);
            // The state every *paint* below is built from: `state` itself, or `state` with
            // §11.6.4.4's constants lifted on to §11.7.4.4's first-bullet group. A tiling
            // pattern's cell takes it too — the cell's own marks are the part the bullet
            // paints at an alpha of 1.0, and the group applies the stated one once.
            // not a repair: a graphics state this reader derived, not a value the file states.
            let painting = lifted.as_ref().unwrap_or(&*state);
            // Whether a part painted through a tiling pattern composites by its cell's own
            // marks, which the state at this operator does not say (`Interpreter::tile`).
            let mut cells_composite = false;
            if let (Some(rule), Some(PatternPaint::Tiling(tiling))) =
                (fill, state.fill_pattern.clone())
            {
                // ADR 5031: a print job states the tiling as a brush filling the path, from what
                // this tiling records; a page drawn for the screen, and a path inside a cell whose
                // commands the enclosing tiling copies, record nothing.
                self.recorded_tiling = None;
                self.tiling_to_record = self.view.purpose()
                    == crate::optional_content::Purpose::Print
                    && self.tiling_cells_running == 0;
                cells_composite |= self.tile(
                    &shared,
                    state.transform,
                    Tiled::Fill(rule),
                    &tiling,
                    painting,
                );
                if let Some(recorded) = self.recorded_tiling.take() {
                    self.tiled_fills.push(pdf_render::TiledFill {
                        outline: Arc::clone(&shared),
                        transform: state.transform,
                        part: pdf_render::TiledPart::Fill(rule),
                        tiling: Arc::new(recorded),
                    });
                }
            } else if let Some(rule) = fill {
                self.note_colourants_without_a_plane(
                    &state.fill_space,
                    state.fill_pattern.as_ref(),
                );
                let transfer = self.mark_transfer(state, Painted::of(state, false));
                let paint = self.fill_paint(painting);
                self.draw_painted_mark(
                    Command::Fill {
                        path: Arc::clone(&shared),
                        transform: state.transform,
                        fill_rule: rule,
                        paint,
                        clip: fill_clip,
                        mask: state.soft_mask,
                        blend: fill_blend,
                    },
                    transfer,
                    state,
                );
            }
            // §8.7.2 makes a pattern a colour for `SCN` exactly as for `scn`, so a stroke
            // whose colour is a *tiling* pattern is the cell replayed across the stroked
            // outline (ADR 0735); [`Tiled`] says why ADR 0028's reason against expanding a
            // stroke here does not reach the construction used.
            if let (Some(_), Some(PatternPaint::Tiling(tiling))) =
                (stroke, state.stroke_pattern.clone())
            {
                // ADR 5045: as the fill above, the stroke's tiling is recorded for a print job to
                // state as the path stroked with a tiled brush.
                self.prepare_tiling_record();
                cells_composite |= self.tile(
                    &shared,
                    state.transform,
                    Tiled::Stroke(&state.stroke),
                    &tiling,
                    painting,
                );
                self.take_stroke_record(&shared, state.transform, &state.stroke);
            } else if stroke.is_some() {
                self.note_colourants_without_a_plane(
                    &state.stroke_space,
                    state.stroke_pattern.as_ref(),
                );
                let transfer = self.mark_transfer(state, Painted::of(state, true));
                let paint = self.stroke_paint(painting);
                self.draw_painted_mark(
                    Command::Stroke {
                        path: Arc::clone(&shared),
                        transform: state.transform,
                        stroke: state.stroke.clone(),
                        paint,
                        clip: stroke_clip,
                        mask: state.soft_mask,
                        blend: stroke_blend,
                    },
                    transfer,
                    state,
                );
            }
            self.settle_parts(
                state,
                mark,
                (first_bullet, [fill_blend, stroke_blend]),
                [fill.is_some(), stroke.is_some()],
                (combined, cells_composite),
            );
            // The portions are the enclosing content's elements now, one knockout group or
            // two marks, painted under the pair's own reading (ADR 1319).
            let (reading, _) = self.close_reading_scope(outer_reading);
            self.absorb_reading(reading, mark);
        }

        // A pending `W` takes effect now: the specification says the clip changes *after*
        // the current path is painted, so the fill and stroke above used the old clip and
        // everything following uses the new one. The new clip becomes a child of the
        // current one, since clipping intersects rather than replaces.
        //
        // A path §8.5.3.3.1 has just disregarded down to nothing still becomes a clip, and
        // that clip admits nothing: §8.5.4 defines the region as "the same area that would
        // be filled by the f operator", and an empty path fills none. `issue9017_reduced.pdf`
        // writes `568.938 673.022 m W n` around a shading, and all three reference renderers
        // leave that shading undrawn. A painting operator with *no* path in front of it is
        // the other case — §8.5.3.1 calls it an error — and leaves the clip alone rather
        // than blanking everything after it, which is the recovery a viewer owes a
        // malformed file. **And it is not reported**, on the argument ADR 0563 makes for `h`
        // on an empty path: the clip is what it was and no mark is lost, so a report would
        // only take the page out of the oracle's judgement (trap 11) — `issue14438.pdf` states
        // exactly this, reports nothing else, and all four references draw it as this tree
        // does. A `W` the *stream ends on* is a different case, and `run_reader` reports it.
        if let Some(rule) = pending_clip.take()
            && stated
        {
            let clip = Clip {
                path: path.clone(),
                transform: state.transform,
                fill_rule: rule,
                parent: state.clip,
            };
            match self.list.add_clip(clip) {
                Ok(id) => state.clip = Some(id),
                Err(_) => self.note(Unsupported::LimitReached { limit: "max_clips" }),
            }
        }

        *path = Path::new();
    }

    /// Which of §11.7.4.4's first bullet's three shapes this object takes, and the state its
    /// parts' colours are built from.
    ///
    /// Inside the bullet's group "the fill and stroke shall be performed with an alpha value of
    /// 1.0", so where it is built the two constants are lifted off the parts and on to the
    /// group — which is the second of the two returned, `None` where they stay where they are.
    /// §11.7.5.2's function is still chosen for the object as it *composites*, so
    /// [`Interpreter::end_path`] keeps asking `Painted::of` of the state the file stated:
    /// that clause's condition is about what covers a point on the page.
    fn first_bullet_for_path(
        state: &GraphicsState,
        parts: [pdf_render::BlendMode; 2],
        combined: bool,
    ) -> (FirstBullet, Option<GraphicsState>) {
        if !combined {
            return (FirstBullet::No, None);
        }
        let bullet = Interpreter::combined_overprint(state, parts);
        let lifted = (bullet == FirstBullet::Group).then(|| state.with_opaque_constants());
        (bullet, lifted)
    }

    /// §11.7.4.3's last paragraph around the object `end_path` has just painted, where one is
    /// owed.
    ///
    /// `parts` is what [`Interpreter::overprint_blend`] answered for each of §8.6.7's two
    /// parameters and `painted` which of the two this operator actually marked with: an `f`
    /// leaves the stroking answer describing a mark that was never made, and a group built
    /// around it would be a group around the wrong object.
    fn implicit_group_for_path(
        &mut self,
        state: &GraphicsState,
        mark: usize,
        parts: [pdf_render::BlendMode; 2],
        painted: [bool; 2],
    ) {
        let modes = [
            if painted[0] {
                parts[0]
            } else {
                pdf_render::BlendMode::Normal
            },
            if painted[1] {
                parts[1]
            } else {
                pdf_render::BlendMode::Normal
            },
        ];
        if implicit_group_owed(state, modes) {
            self.implicit_overprint_group(state, mark);
        }
    }

    /// What `end_path` makes of the two commands once they are painted: §11.7.4.4's first
    /// bullet's group, or its second's and §11.7.4.3's implicit group — `blends` the modes the
    /// parts were painted under, `painted` which of them the operator paints, and the last pair
    /// [`Interpreter::combine_parts`]'s two conditions.
    fn settle_parts(
        &mut self,
        state: &GraphicsState,
        mark: usize,
        (first_bullet, blends): (FirstBullet, [pdf_render::BlendMode; 2]),
        painted: [bool; 2],
        (combined, cells_composite): (bool, bool),
    ) {
        match first_bullet {
            FirstBullet::Group => self.first_bullet_group(state, mark),
            // The bullet's group is the two commands as they stand, which is what
            // `combined_overprint` answers where §11.4.4's NOTE 3 makes it so.
            FirstBullet::AsPainted => {}
            FirstBullet::No => {
                self.combine_parts(state, mark, blends, (combined, cells_composite));
                // The blend-mode test is here rather than inside, because a page that
                // states no overprint pays for this line once per path-painting operator
                // and this way it pays one enum comparison (`implicit_group_owed` carries
                // the measurement).
                if !combined && state.blend != pdf_render::BlendMode::Normal {
                    self.implicit_group_for_path(state, mark, blends, painted);
                }
            }
        }
    }

    /// §11.6.2's one object and §11.7.4.4's second bullet for a path that is filled *and*
    /// stroked.
    ///
    /// Split out of [`Interpreter::end_path`] because it is a decision about the two commands
    /// already pushed rather than a step in painting them: `mark` is where they begin, `parts`
    /// the blend modes they were painted under, `combined` whether both of them marked the
    /// page, and `cells_composite` whether a tiling cell a part was painted through composites
    /// by its own marks. The first bullet is chosen before the parts are painted, so a pair
    /// that reaches here is one §11.7.4.4 sends to its second.
    fn combine_parts(
        &mut self,
        state: &GraphicsState,
        mark: usize,
        parts: [pdf_render::BlendMode; 2],
        (combined, cells_composite): (bool, bool),
    ) {
        // §11.6.2: the fill and the stroke are two parts of one object, and "[p]ortions
        // of an object shall not be composited with one another". They are two commands
        // here, so the band the stroke shares with the fill — half its width, for any
        // path with an interior — composites twice.
        //
        // Two conditions narrow that to the pages where it can be seen, and the second
        // one is not obvious: the paint has to composite at all, since opaque Normal
        // painting puts the stroke over the fill either way, and *both* parts have to
        // mark the page — `combined`, which the caller asked. A `B` whose fill or stroke
        // alpha is zero is one object painted once, and three of the six corpus documents
        // that reach this line are exactly that — `issue11045.pdf` fills at alpha 0 and
        // strokes opaque, `issue3458.pdf` strokes at alpha 0 and fills. Reporting them
        // would name pages whose pixels are the same under either model, which costs them
        // their place in the oracle's comparison and buys nothing.
        //
        // A part that keeps a component of the backdrop composites with what is under it
        // however opaque it is, so the special mode is one more way for the portions of an
        // object to be composited with one another (§11.6.2).
        //
        // And a part painted through a tiling pattern composites by the cell's own marks as
        // well as by the state's: §11.6.7 makes what the cell evaluates to "the object's source
        // colour ( 𝐶𝑠 ), object shape ( f j ), and object opacity ( qi )" (ADR 1306).
        let composites = state.paint_composites()
            || cells_composite
            || parts
                .iter()
                .any(|blend| matches!(blend, pdf_render::BlendMode::Overprint(_)));
        // §11.7.4.3's last paragraph is not owed on top of this. §11.7.4.4 opens by saying
        // that clause's considerations "also affect those path-painting operations that
        // combine filling and stroking a path in a single operation", makes the pair "a single
        // graphics object" and then states the construction exhaustively — "This implicit
        // group is established and used as follows", two bullets and an "[i]n all other
        // cases". The second bullet is where the prevailing blend mode goes, which is on the
        // parts; there is no third group around them.
        if combined && composites {
            // The clause's own answer to "not composited with one another" is §11.4.6's:
            // at any point the topmost portion contributes and the ones under it do not,
            // which is what a knockout group of the two portions computes. `B` strokes
            // after it fills, so the stroke is the topmost portion — the order the two
            // commands are already in. The group is the object, so it takes the alpha
            // and the blend mode that would have been applied to each portion: they are
            // on the elements, and the group composites once at 1.0 under Normal.
            //
            // The `/AIS` reading asked for is the one the portions were painted under,
            // which a tiling cell among them may have stated its own shapes beside rather
            // than share: §11.3.7.2 gives a group object the opacity of "all of the objects
            // it contains", so the reading its *contents* ran under is what decides whether
            // its alpha is its shape (ADR 1306, ADR 1319).
            let reading = self.settled_readings();
            let parts = self.list.split_off_commands(mark);
            if let Some(group) = implicit_knockout_group(
                &parts,
                reading,
                self.enclosing_knockout,
                self.image_masks.shape_masks(),
                &mut self.one_colour,
            ) {
                self.draw(Command::Group {
                    commands: group.elements,
                    alpha: 1.0,
                    clip: None,
                    mask: None,
                    blend: group.blend,
                    isolated: group.isolated,
                    knockout: true,
                    // Stated rather than asked: this group carries no clip of its own,
                    // and §8.5.4's intersection at the blit is the only thing the flag
                    // decides. A round that gives it one owes the question — which
                    // §11.4.6's knockout no longer answers by itself (ADR 0554).
                    alpha_is_shape: false,
                    blending: None,
                });
            } else {
                for part in parts {
                    self.draw(part);
                }
                self.note(Unsupported::CompositedInParts {
                    detail: "a path filled and stroked by one operator",
                });
            }
        }
    }

    /// Appends one of Table 58's segments, ISO 32000-2 §8.5.2.1, and says whether it was taken.
    ///
    /// > The trailing endpoint of the segment most recently added to the current path is referred
    /// > to as the current point. If the current path is empty, the current point shall be
    /// > undefined. Most operators that add a segment to the current path start at the current
    /// > point; if the current point is undefined, an error shall be generated.
    ///
    /// `l`, `c`, `v` and `y` are the four operators that sentence covers; `m` and `re` are the two
    /// it excludes with the word "\[m]ost", because the paragraph above says "the first one invoked
    /// shall be m or re to begin a new subpath".
    ///
    /// # What the clause decides, and what it leaves to this program
    ///
    /// It decides that an error is raised, and it names no substitute for the missing first point.
    /// It states no recovery at all, so what is *drawn* is a documented choice (`CLAUDE.md`
    /// principle 5), and the three candidates are not equally available:
    ///
    /// - **Begin a subpath at the operator's own coordinates**, so that `l x y` acts as `m x y`.
    ///   The clause forbids it in as many words — only `m` and `re` begin a subpath — and it is not
    ///   even well defined for `c`, whose first two operands are control points rather than a
    ///   starting point.
    /// - **Treat the stream as damaged from here on.** The clause says an error is generated and
    ///   says nothing about ending the stream; §7.8.2's neighbouring error, an operator the reader
    ///   does not recognise, does not end one here either. It would also throw away every mark the
    ///   file states after the error, which is more than the clause costs.
    /// - **Add nothing**, which is what this does. The segment has no first endpoint and the clause
    ///   supplies none, so it describes no geometry; and because the current point is defined as
    ///   "\[t]he trailing endpoint of the segment most recently added", an operator that added none
    ///   leaves it undefined and the next segment is refused for the same reason. A run of segments
    ///   after the error therefore vanishes whole, until an `m` or an `re` states a point.
    ///
    /// # Why the decision is here rather than in a rasteriser (trap 2)
    ///
    /// Until ADR 0563 the segment was appended and the *library* chose where it started:
    /// `tiny_skia::PathBuilder::inject_move_to_if_needed` begins the subpath at the origin of user
    /// space, so the page got an edge from the corner that no operator asked for; `kurbo::BezPath`
    /// fires a `debug_assert!` naming an uninitialised subpath with no move in front of it, so the
    /// same document is a panic in a debug build of the graphics backend; and nothing made the
    /// three agree. A
    /// decision either backend can make alone is a decision neither has made, so it is made once,
    /// where the path is built, and every backend receives a path that begins with a move.
    ///
    /// The error itself is [`Unsupported::UndefinedCurrentPoint`], counted there rather than noted
    /// per occurrence.
    pub(super) fn extend_subpath(&mut self, path: &mut Path, segment: PathCommand) -> bool {
        if path.is_empty() {
            self.segments_without_a_current_point =
                self.segments_without_a_current_point.saturating_add(1);
            return false;
        }
        path.push(segment);
        true
    }

    /// Registers a clip shaped like a rectangle, nested inside `parent`.
    ///
    /// A corner farther out than [`CLIP_REACH`] is brought in to there, which takes nothing off a
    /// page and leaves a box whose size, and whose place on a target, are numbers.
    ///
    /// `None` only when the display list is full of clips, which the caller reports.
    pub(super) fn rect_clip(
        &mut self,
        corners: [f32; 4],
        transform: Transform,
        parent: Option<ClipId>,
    ) -> Option<ClipId> {
        // not a repair: past the reach there is no page to clip, so the clip stated is the clip made.
        let [x0, y0, x1, y1] = corners.map(|corner| corner.clamp(-CLIP_REACH, CLIP_REACH));
        let mut path = Path::new();
        path.push(PathCommand::MoveTo(Point::new(x0, y0)));
        path.push(PathCommand::LineTo(Point::new(x1, y0)));
        path.push(PathCommand::LineTo(Point::new(x1, y1)));
        path.push(PathCommand::LineTo(Point::new(x0, y1)));
        path.push(PathCommand::Close);
        self.list
            .add_clip(Clip {
                path,
                transform,
                fill_rule: FillRule::NonZero,
                parent,
            })
            // not a repair: a refused clip (the list's budget) is no clip, not a value the file
            // states.
            .ok()
    }
}

/// How far from the origin of its own space a rectangle's clip reaches.
///
/// 2 to the 48th. A page is at most 14 400 units on a side, so a clip that far out reaches past it
/// under any scale down to one in ten thousand million; and there is room for a scale up, and for
/// the products a rasteriser makes of two corners, before an `f32` runs out.
const CLIP_REACH: f32 = 281_474_976_710_656.0;

/// Begins a subpath at `at`, ISO 32000-2 §8.5.2.1 Table 58's `m`.
///
/// Table 58's `m` overrides an `m` immediately before it, leaving
///
/// > no vestige of the previous m operation remains in the path.
///
/// Six corpus documents write consecutive `m` operators and one of them, `bug1743245.pdf`,
/// writes 205 of them on its first page. Keeping them would leave 205 single-point subpaths
/// in the path, and §8.5.3.2 turns a single-point subpath under round caps into a *dot* — so
/// the sentence above is what stands between that clause and 205 marks the file never asked
/// for. It also makes the only single-point open subpath a path can hold a *trailing* one,
/// which is exactly the shape §8.5.3.3.1 names.
pub(super) fn begin_subpath(path: &mut Path, at: Point) {
    if matches!(path.commands().last(), Some(PathCommand::MoveTo(_))) {
        path.replace_last(PathCommand::MoveTo(at));
    } else {
        path.push(PathCommand::MoveTo(at));
    }
}

/// Closes the current subpath, ISO 32000-2 §8.5.2.1 Table 58's `h`.
///
/// > If the current subpath is already closed, h shall do nothing.
///
/// A subpath is already closed when the previous command closed it, and there is no current
/// subpath to close before the first `m`. A lone `m` followed by `h` is neither: it is
/// §8.5.3.2's single-point closed path, which is a mark rather than a no-op.
pub(super) fn close_subpath(path: &mut Path) {
    match path.commands().last() {
        None | Some(PathCommand::Close) => {}
        Some(_) => path.push(PathCommand::Close),
    }
}

/// Drops a path's trailing single-point open subpath, ISO 32000-2 §8.5.3.3.1.
///
/// > Any subpaths that are open shall be implicitly closed before being filled, except that
/// > if the last subpath in the path is a single-point open subpath (specified by a trailing
/// > m operator), it shall be disregarded and not considered to be part of the path.
///
/// §8.5.3.2 says the same of stroking — "a single-point open subpath (specified by a
/// trailing m operator) shall produce no output" — and §8.5.4 defines a clip as the area
/// `f` would fill, so all three painting routes want the same thing and it is done once,
/// here, before any of them looks at the path.
///
/// Eleven corpus documents' first pages end a path this way. It changes no pixel by itself,
/// since a point encloses nothing; what it changes is that the path handed to the backends
/// no longer states a subpath the standard has just said is not part of it — and a path
/// consisting only of `m` becomes an empty path rather than one `tiny-skia` refuses.
fn drop_trailing_point(path: &mut Path) {
    if matches!(path.commands().last(), Some(PathCommand::MoveTo(_))) {
        path.pop();
    }
}

/// Whether a paint puts anything on the page.
///
/// A shading always does — its own colours decide where, and a shading with no coverage is a
/// question for the rasteriser rather than for a report. A solid colour with zero alpha does
/// not, which is what `1 0 0 rg /GS gs` with a `ca` of 0 amounts to: a part of an object that
/// paints nothing cannot composite with the part that does.
pub(super) fn marks(paint: &Paint) -> bool {
    match paint {
        Paint::Solid(colour) => colour.a > 0.0,
        // `Paint` is `#[non_exhaustive]`, and a paint this function has not been taught about
        // is one that may well mark the page — which is the safe direction for a report.
        _ => true,
    }
}
