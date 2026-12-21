//! §12.3.2.1's destination views: where the window sits and how large once a destination is reached.
//!
//! Table 149's eight forms, each resolved to a magnification and a point of the page put at the
//! window's top-left corner, applied on the first settled frame.

use pdf_render::Rect;

use super::Open;
use super::magnification::{content_box, fitted};
use crate::command::Zoom;

impl Open {
    /// Applies §12.3.2.1's other two items — where the window sits, and how large.
    ///
    /// Table 149's eight forms, and every one of them is two decisions: a **magnification**,
    /// which becomes a [`Zoom`], and a **point of the page put at the window's top-left corner**,
    /// which becomes a scroll. The clause states them in default user space and this works in
    /// device pixels of a raster, so each coordinate goes through the page's own transform
    /// (§7.7.3.3's rotation, the crop box's origin, `/UserUnit`) and then through the
    /// magnification, with the y axis flipped once on the way — a raster's rows count down from
    /// the top and PDF's coordinates count up from the bottom.
    ///
    /// §12.3.2.2, of Table 149's own null:
    ///
    /// > A null value for any of the parameters left , top , or zoom specifies that the current
    /// > value of that parameter shall be retained unchanged.
    ///
    /// So an absent zoom leaves the magnification, and an absent coordinate keeps the *coordinate*
    /// — the point of default user space at the window's corner before the destination, not the
    /// pixel scroll that showed it. A new magnification moves every pixel of the page, so a kept
    /// scroll would be a different `left` and `top`; and a page turn starts the new page at its
    /// top, so the point is read before the turn ([`Self::retain_corner`]) and taken here. ADR 2814.
    ///
    /// **`/FitBH`'s `top` and `/FitBV`'s `left` are coordinates like any other form's.** Table 149
    /// calls them "the vertical coordinate top" and "the horizontal coordinate left", in the same
    /// words as `/FitH` and `/FitV`; only the magnification is the bounding box's. So they go
    /// through the page's transform, and only `/Fit`'s and `/FitB`'s corners — which this function
    /// works out itself, in the display list's space — do not.
    ///
    /// `bounds` is what the page's contents cover, in the display list's own space, and is only
    /// consulted by the three `/FitB` forms — "the smallest rectangle enclosing all of its
    /// contents", which no page dictionary states and only a display list can answer. **It is
    /// bounded by the page**, which is the same clause's parenthesis:
    ///
    /// > (If any side of the bounding box lies outside the page's crop box, the corresponding
    /// > side of the crop box shall be used instead; see 14.11.2, "Page boundaries" for further
    /// > discussion of the crop box.)
    ///
    /// Returns whether anything changed, which is what decides a redraw.
    pub(crate) fn apply_view(
        &mut self,
        view: pdf_model::destination::View,
        viewport: (u32, u32),
        scale: f32,
        bounds: Option<Rect>,
    ) -> bool {
        use pdf_model::destination::View;

        let Some(size) = self.page_size(self.page_index) else {
            return false;
        };
        let before = (self.zoom, self.scroll);
        // Read before the zoom changes: the point at the corner is a function of the
        // magnification it was scrolled under.
        let current = self.retained_corner.take().or_else(|| {
            self.magnification(viewport, scale)
                .and_then(|magnification| self.window_corner(magnification, scale))
        });
        let current_magnification = self
            .retained_magnification
            .take()
            .or_else(|| self.magnification(viewport, scale));
        // The box each form fits: the page for five of them, its contents for the `/FitB`
        // family. A `/FitB` on a page whose contents cover nothing falls back to the page,
        // because the alternative is a magnification of infinity.
        let content = content_box(bounds, size);
        let (fit_width, fit_height) = match view {
            View::FitB | View::FitBH { .. } | View::FitBV { .. } => content
                .map_or((size.width, size.height), |box_| {
                    (box_.max.x - box_.min.x, box_.max.y - box_.min.y)
                }),
            _ => (size.width, size.height),
        };

        match view {
            View::Xyz { zoom, .. } => {
                if let Some(zoom) = zoom.filter(|zoom| zoom.is_finite() && *zoom > 0.0) {
                    self.zoom = Zoom::Scale(zoom);
                } else if !matches!(self.zoom, Zoom::Scale(_))
                    && let Some(magnification) = current_magnification
                {
                    // Table 149: "A null value for any of the parameters left, top, or zoom
                    // specifies that the current value of that parameter shall be retained
                    // unchanged. A zoom value of 0 has the same meaning as a null value." The
                    // current value is the factor the page was drawn at, not the mode that
                    // chose it: a fitting mode kept across a turn to a page of another size
                    // would change the factor the destination keeps. A factor already stated
                    // is kept as stated, without a round trip through the display's scale.
                    self.zoom = Zoom::Scale(magnification / scale);
                }
            }
            View::Fit | View::FitB => {
                self.zoom = Zoom::Scale(
                    fitted(viewport.0, fit_width).min(fitted(viewport.1, fit_height)) / scale,
                );
            }
            View::FitH { .. } | View::FitBH { .. } => {
                self.zoom = Zoom::Scale(fitted(viewport.0, fit_width) / scale);
            }
            View::FitV { .. } | View::FitBV { .. } => {
                self.zoom = Zoom::Scale(fitted(viewport.1, fit_height) / scale);
            }
            View::FitR { rect } => {
                let box_ = self.fit_r_box(rect);
                let (width, height) = (box_.max.x - box_.min.x, box_.max.y - box_.min.y);
                // Table 149 says "magnified just enough to fit *the rectangle*", so a rectangle
                // with no extent in one direction states no magnification in it and the other
                // one decides alone. Neither: the file has stated a point, and the zoom stands.
                self.zoom = match (width > 0.0, height > 0.0) {
                    (true, true) => Zoom::Scale(
                        fitted(viewport.0, width).min(fitted(viewport.1, height)) / scale,
                    ),
                    (true, false) => Zoom::Scale(fitted(viewport.0, width) / scale),
                    (false, true) => Zoom::Scale(fitted(viewport.1, height) / scale),
                    (false, false) => self.zoom,
                };
            }
        }

        // The magnification the new zoom lands on, which is what turns a user-space coordinate
        // into a device one. Read back rather than remembered: `Zoom::Scale` is clamped.
        let Some(magnification) = self.magnification(viewport, scale) else {
            self.zoom = before.0;
            return false;
        };
        // The point put at the window's top-left corner, and which of its two components the
        // destination decides. `/Fit` and `/FitB` are worked out here in the display list's
        // space; every other form states default user space, where a null takes the current
        // value (`current`) and only a coordinate with neither stays where the scroll has it.
        let corner = match view {
            // "Display the page ... with its contents magnified just enough to fit the entire
            // page within the window" — the whole page is in view, so there is nothing to
            // scroll to and the top-left corner is the answer in both directions.
            View::Fit => Some(((0.0, size.height), (true, true))),
            // Table 149's `/FitB`: "use the smaller of the two, centring the bounding box within
            // the window in the other dimension" (ADR 2964).
            View::FitB => Some(content.map_or(((0.0, size.height), (true, true)), |box_| {
                (centred_corner(box_, viewport, magnification), (true, true))
            })),
            View::Xyz { left, top, .. } => self.user_corner((left, top), current),
            // Table 149 lets a null `top` (or `left`) keep its current value and says nothing of
            // the other direction, because the row's own words decide it: the magnification fits
            // "the entire width of the page" (or of its bounding box) "within the window", and
            // that is true at exactly one horizontal position, the one with the box's left edge
            // at the window's. So the free direction is the fitted box's edge, never a value
            // retained from the view before (ADR 7694).
            View::FitH { top } => Some(edge_corner(
                self.user_corner((None, top), current),
                Edge::Left(0.0),
            )),
            View::FitBH { top } => Some(edge_corner(
                self.user_corner((None, top), current),
                Edge::Left(content.map_or(0.0, |box_| box_.min.x)),
            )),
            View::FitV { left } => Some(edge_corner(
                self.user_corner((left, None), current),
                Edge::Top(size.height),
            )),
            View::FitBV { left } => Some(edge_corner(
                self.user_corner((left, None), current),
                Edge::Top(content.map_or(size.height, |box_| box_.max.y)),
            )),
            // Table 149's `/FitR`: if the required horizontal and vertical magnification factors
            // are different, Issue #536 (published on pdf-issues.pdfa.org) has interactive
            // processors *use the smaller of the two, centring the rectangle within the window in
            // the other dimension* — a recommendation, which this follows. The rectangle is carried
            // into the display list's space first, because the window's horizontal is the *shown*
            // page's (ADR 2964).
            View::FitR { rect } => Some((
                centred_corner(self.fit_r_box(rect), viewport, magnification),
                (true, true),
            )),
        };
        if let Some((point, decided)) = corner {
            let left = crate::layout::left_in_row(self, self.page_index, magnification, scale);
            self.scroll_to(point, decided, (magnification, left), size.height);
        }
        crate::layout::settle_scroll(self, viewport, scale, magnification);
        (self.zoom, self.scroll) != before
    }

    /// Records the point at the window's corner before a page turn discards the scroll, so that a
    /// waiting destination's null `left` or `top` can keep it (Table 149).
    ///
    /// Does nothing where no view is waiting: a turn with no destination starts the page at its
    /// top, and that is the turn's own rule rather than a value a destination retains.
    pub(crate) fn retain_corner(&mut self, viewport: (u32, u32), scale: f32) {
        if self.pending_views.is_empty() {
            return;
        }
        self.retained_magnification = self.magnification(viewport, scale);
        self.retained_corner = self
            .retained_magnification
            .and_then(|magnification| self.window_corner(magnification, scale));
    }

    /// The point of default user space at the window's top-left corner of the current page.
    fn window_corner(&self, magnification: f32, scale: f32) -> Option<(f32, f32)> {
        let size = self.page_size(self.page_index)?;
        let page = self.shown_page()?;
        let left = crate::layout::left_in_row(self, self.page_index, magnification, scale);
        // The inverse of `scroll_to`: the horizontal scroll is the row's, so the page's own place
        // in the row comes off it first; a scroll counts down from the top, the display list's y
        // counts up from the bottom.
        pdf_model::content::user_space_at(
            page,
            (self.scroll.0 - left) / magnification,
            size.height - self.scroll.1 / magnification,
        )
    }

    /// A corner stated in default user space, with each null filled from `current`, carried into
    /// the display list's space through the page's transform (§7.7.3.3's rotation, the crop
    /// box's origin, `/UserUnit`).
    ///
    /// Answers which components of the display list's space were decided — stated or retained —
    /// beside the point; `None` where neither was, which leaves the scroll as it is.
    ///
    /// **Decided axes are the display's, not the user space's.** §7.7.3.3's `/Rotate 90` or `270`
    /// turns user space's x axis to run up or down the shown page, so a lone `left` decides the
    /// vertical scroll there. Where one component is decided the other is undetermined, and
    /// whatever value stands in for it only says which display axis it would have moved: the
    /// axis a unit step of it moves is the one left alone (ADR 9499).
    fn user_corner(
        &self,
        stated: (Option<f32>, Option<f32>),
        current: Option<(f32, f32)>,
    ) -> Option<((f32, f32), (bool, bool))> {
        let left = stated.0.or(current.map(|corner| corner.0));
        let top = stated.1.or(current.map(|corner| corner.1));
        let at = |x: f32, y: f32| match self.shown_page() {
            Some(page) => pdf_model::content::page_space_at(page, x, y),
            None => (x, y),
        };
        let point = at(left.unwrap_or(0.0), top.unwrap_or(0.0));
        let decided = match (left, top) {
            (None, None) => return None,
            (Some(_), Some(_)) => (true, true),
            (Some(x), None) => free_axis(point, at(x, 1.0)),
            (None, Some(y)) => free_axis(point, at(1.0, y)),
        };
        Some((point, decided))
    }

    /// Table 149's `/FitR` rectangle, stated in default user space, as the box it covers in the
    /// display list's space (§7.7.3.3's rotation, the crop box's origin, `/UserUnit`).
    fn fit_r_box(&self, rect: [f32; 4]) -> Rect {
        let corners = [(rect[0], rect[1]), (rect[2], rect[3])].map(|(x, y)| {
            self.shown_page()
                .map_or((x, y), |page| pdf_model::content::page_space_at(page, x, y))
        });
        let (a, b) = (corners[0], corners[1]);
        Rect {
            min: pdf_render::Point::new(a.0.min(b.0), a.1.min(b.1)),
            max: pdf_render::Point::new(a.0.max(b.0), a.1.max(b.1)),
        }
    }

    /// Puts a point of the display list's space at the window's top-left corner, in each
    /// direction `decided` names.
    ///
    /// `left` is the page's distance from its row's left edge in device pixels, which is where
    /// the horizontal scroll is measured from: in a two-page layout a destination on the right-hand
    /// page is that far along the row (ISO 32000-2 §12.3.2.2, Table 29's two-column layouts).
    fn scroll_to(
        &mut self,
        (x, y): (f32, f32),
        decided: (bool, bool),
        (magnification, left): (f32, f32),
        page_height: f32,
    ) {
        if decided.0 {
            self.scroll.0 = (left + x * magnification).max(0.0);
        }
        if decided.1 {
            // The display list's y counts up from the bottom of the page and a raster's rows
            // count down from the top, so the distance scrolled is measured from the *top*.
            self.scroll.1 = ((page_height - y) * magnification).max(0.0);
        }
    }
}

/// Which display axes a corner with one undetermined component decides: `point` and `moved`
/// differ only by a unit step of that component, and the axis it moves along is the free one.
fn free_axis(point: (f32, f32), moved: (f32, f32)) -> (bool, bool) {
    let free_across = (moved.0 - point.0).abs() > (moved.1 - point.1).abs();
    (!free_across, free_across)
}

/// The edge of the box a `/FitH`, `/FitV`, `/FitBH` or `/FitBV` fits, in the direction its
/// magnification was fitted in, in the display list's space.
#[derive(Debug, Clone, Copy)]
enum Edge {
    /// The box's left edge: the window's left shows it.
    Left(f32),
    /// The box's top edge: the window's top shows it.
    Top(f32),
}

/// A destination's corner with the fitted direction set to the fitted box's edge, and that
/// direction counted as decided.
///
/// Where nothing else is decided — a null coordinate with no current value to keep — the other
/// direction is left where the scroll has it, which is what `decided` says to [`Open::scroll_to`].
fn edge_corner(
    corner: Option<((f32, f32), (bool, bool))>,
    edge: Edge,
) -> ((f32, f32), (bool, bool)) {
    let ((x, y), (across, down)) = corner.unwrap_or(((0.0, 0.0), (false, false)));
    match edge {
        Edge::Left(left) => ((left, y), (true, down)),
        Edge::Top(top) => ((x, top), (across, true)),
    }
}

/// The point of the display list's space at the window's top-left corner that puts `box_` in the
/// middle of the window in each direction it leaves room in.
///
/// Table 149's `/FitR` and `/FitB` fit the box by the smaller of two magnifications and centre
/// it "within the window in the other dimension"; in the dimension the magnification came from,
/// the spare room is nothing and the box's own edge is the corner.
fn centred_corner(box_: Rect, viewport: (u32, u32), magnification: f32) -> (f32, f32) {
    let spare = |extent: u32, covered: f32| {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a viewport dimension is a few thousand pixels, exact in an f32"
        )]
        let window = extent as f32 / magnification;
        (window - covered).max(0.0) / 2.0
    };
    (
        box_.min.x - spare(viewport.0, box_.max.x - box_.min.x),
        box_.max.y + spare(viewport.1, box_.max.y - box_.min.y),
    )
}
