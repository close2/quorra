//! Zoom, scroll and the one place a render is scheduled: [`Viewer::settle`].

use std::sync::Arc;

use pdf_render::{Point, Rect, TargetSpec};

use super::geometry::content_bounds;
use super::{DocumentId, MAX_PIXELS, RenderToken, Turn, Viewer};
#[cfg(doc)]
use crate::Rendered;
use crate::command::{PageTarget, Viewing, Zoom};
use crate::event::{Event, RenderRequest};
use crate::open::{Open, Pending, Travel};

impl Viewer {
    /// Moves the page under the viewport, clamped to the raster the host is holding.
    ///
    /// A method rather than an arm of [`Self::act`] because the clamp needs the viewport *and*
    /// the focused document at once, and the borrow that gets one has to end before the other.
    ///
    /// A distance that is not finite moves nothing: no host means one, and added to the scroll it
    /// would carry a NaN or an infinity through every later clamp. The C boundary refuses one by
    /// status before it gets here; this is what keeps every other host's view finite too
    /// (review 2501-I10, ADR 9053).
    pub(super) fn scroll(&mut self, dx: f32, dy: f32, events: &mut Vec<Event>) {
        if !dx.is_finite() || !dy.is_finite() {
            return;
        }
        let viewport = self.viewport;
        let Some(open) = self.focused_mut() else {
            return;
        };
        open.scroll = (open.scroll.0 + dx, open.scroll.1 + dy);
        if dy > 0.0 {
            open.travel = Some(Travel::Down);
        } else if dy < 0.0 {
            open.travel = Some(Travel::Up);
        }
        // Clamped — and, under a continuous arrangement, carried across the row boundary — in
        // `settle`, which is where the magnification the arrangement is measured in is known.
        events.push(damage(viewport));
    }

    /// Resolves a zoom command into the magnification it lands on.
    ///
    /// A step is resolved here rather than stored, because two steps have to compose and "one
    /// larger than fitted" is not a state a mode can hold. Resolving also holds one point of the
    /// viewport still — the pointer's, or its centre where the command names none — which is what
    /// makes zooming feel like magnification rather than like jumping to a corner. ADR 0166.
    ///
    /// A [`Zoom::Scale`] that is not a finite positive number is no magnification and changes
    /// nothing, and a held point that is not finite is the viewport's centre, for the reason
    /// [`Self::scroll`] gives (ADR 9053).
    pub(super) fn set_zoom(&mut self, zoom: Zoom, at: Option<(f32, f32)>, events: &mut Vec<Event>) {
        if let Zoom::Scale(scale) = zoom
            && !(scale.is_finite() && scale > 0.0)
        {
            return;
        }
        let at = at.filter(|(x, y)| x.is_finite() && y.is_finite());
        let (viewport, scale) = (self.viewport, self.scale);
        let Some(open) = self.focused_mut() else {
            return;
        };
        let before = open.magnification(viewport, scale);
        match zoom {
            Zoom::In | Zoom::Out => {
                let Some(before) = before else { return };
                open.zoom = Zoom::Scale(Open::stepped(before / scale, zoom));
            }
            Zoom::FitPage | Zoom::FitWidth | Zoom::FitHeight | Zoom::Scale(_) => open.zoom = zoom,
        }
        if let (Some(before), Some(after)) = (before, open.magnification(viewport, scale))
            && before > 0.0
        {
            open.hold(viewport, scale, before, after, at);
        }
        events.push(damage(viewport));
    }

    /// [`crate::Command::RotateView`]: the focused document's view turned, with what stood in the middle of
    /// the window left there (ADR 11248).
    ///
    /// The middle rather than the corner, because a corner of the window is another corner of the page
    /// after a quarter turn, while its middle is the middle of what the reader was looking at.
    pub(super) fn rotate_view(&mut self, asked: crate::RotateView, events: &mut Vec<Event>) {
        let (viewport, scale) = (self.viewport, self.scale);
        let middle = (px(viewport.0) / 2.0, px(viewport.1) / 2.0);
        let looked_at = self
            .focused()
            .and_then(|open| self.user_space(open, middle));
        let reading = self.focused.is_some_and(|id| {
            self.focused()
                .is_some_and(|open| self.out.as_ref().is_some_and(|out| out.is_of(id, open)))
        });
        let Some(open) = self.focused_mut() else {
            return;
        };
        let turned = open.turned.then(asked);
        if !open.turn_the_view(turned) {
            return;
        }
        if reading {
            // Handed out next rather than read here, as a page a zoom took the reading of is
            // (`Self::settle`, ADR 10155).
            for on_screen in &mut open.on_screen {
                on_screen.revision = 0;
            }
        }
        if let Some((page, point)) = looked_at
            && let Some(object) = open.placed_page(page)
        {
            let at = pdf_model::content::page_space_at(object, point.0, point.1);
            crate::layout::bring_to_middle(open, page, at, viewport, scale);
        }
        events.push(damage(viewport));
    }

    /// Puts the reader back at a view this crate answered with.
    ///
    /// **Three assignments in one command, and the order is the whole of the implementation.**
    /// The page goes first because a turn is what zeroes the scroll ([`Self::go_to`] says why),
    /// and going second would throw the restored offset away. The magnification goes next because
    /// the scroll is measured in device pixels and the magnification is what makes one — and
    /// through [`Self::set_zoom`] rather than by assignment, so that a `Viewing` built by hand
    /// with [`Zoom::In`] means the step it means everywhere else. The scroll goes last, and it is
    /// the only part written straight down: it is the one component this vocabulary could not
    /// otherwise state, and every other route to it passes through a clamp or an arithmetic.
    ///
    /// [`Self::settle`] clamps what lands here, exactly as it clamps a wheel's delta. A view this
    /// crate answered with was clamped when it was made, so the clamp is a no-op for it; a view a
    /// host composed for itself is held to the same bound as anything else, which is what keeps
    /// the public fields from being a way round the arrangement.
    pub(super) fn restore(&mut self, view: Viewing, events: &mut Vec<Event>) {
        // The one document there is waits for §12.11.6's answer, and is shown at this view once it
        // is given. With two, the view names neither.
        if self.focused.is_none()
            && self.arriving.len() == 1
            && let Some(arriving) = self.arriving.values_mut().next()
        {
            arriving.view = Some(view);
            return;
        }
        if let (Some(layout), Some(open)) = (view.layout, self.focused_mut()) {
            open.layout = layout;
        }
        if let (Some(turned), Some(open)) = (view.turned, self.focused_mut()) {
            open.turn_the_view(turned);
        }
        self.go_to(PageTarget::Index(view.page), Turn::Requested, events);
        self.set_zoom(view.zoom, None, events);
        let viewport = self.viewport;
        let Some(open) = self.focused_mut() else {
            return;
        };
        // A scroll that is not finite is no place on the page, for the reason [`Self::scroll`] gives
        // (ADR 10549); the page and the magnification are the view's still.
        if view.scroll.0.is_finite() && view.scroll.1.is_finite() {
            open.scroll = view.scroll;
        }
        events.push(damage(viewport));
    }

    /// The pixel budget a render request is held to, which is the host's tier and not a
    /// property of the page.
    ///
    /// [`MAX_PIXELS`] bounds a raster this crate hands back, so it binds a host that takes one
    /// and says nothing to a host that draws its own frames at its own size. What remains for
    /// both is `TargetSpec::for_page`'s own refusal of a dimension `f32` cannot resolve.
    ///
    /// A host that answers [`Rendered::Listed`] for some pages is the first kind: the budget is
    /// per request and it has not stopped taking rasters.
    ///
    /// **A host that draws an oversized page from its list is the second kind for that page**
    /// ([`crate::Oversize::Listed`]): it allocates what its window shows and not the page, so the
    /// request goes out at the page's whole target and [`Rendered::Listed`] is its answer. Every
    /// page under the bound is asked for exactly as before; which of the two a request is, the
    /// host reads off the target (ADR 1892).
    pub(super) const fn raster_budget(&self) -> u64 {
        if self.holds_rasters && matches!(self.oversize, crate::Oversize::Refused) {
            MAX_PIXELS
        } else {
            u64::MAX
        }
    }

    /// Whether the page in front is drawn at another size than the one its pages were last laid out
    /// at, which a scroll that crossed into a page of another size leaves behind it.
    pub(super) fn came_to_another_size(&self) -> bool {
        self.focused().is_some_and(|open| {
            open.magnification(self.viewport, self.scale)
                .map(|device| device / self.scale)
                != open.view.magnification()
        })
    }

    /// Works out whether what is on the screen is what should be, and asks for a render if not.
    ///
    /// The one place a render is scheduled. Interpretation happens here too, which is what makes
    /// [`Event::NeedsRender`] self-contained — see the crate documentation on who interprets and
    /// who rasterises.
    ///
    /// **Table 29's `/PageLayout` made this a loop over the pages on the screen rather than a
    /// statement about one page.** The order is what it always was and is the whole of what the
    /// function is: the view state, then the magnification, then where the scroll now stands, then
    /// which pages that shows, then their interpretations, then §12.3.2.1's pending view, then one
    /// render request per page whose pixels are not the pixels it should have.
    pub(super) fn settle(&mut self, events: &mut Vec<Event>) {
        let (viewport, scale) = (self.viewport, self.scale);
        // A viewport with no extent is a window that has not been laid out yet, and rendering
        // into it would be a request for a zero-pixel raster.
        if viewport.0 == 0 || viewport.1 == 0 {
            return;
        }
        let Some(id) = self.focused else { return };
        let delegated = self.delegated;
        let Some(open) = self.documents.get_mut(&id) else {
            return;
        };

        // §12.5.3's `NoZoom` makes one annotation's placement a function of the magnification,
        // so the state interpretation reads has to carry it — and **logical** pixels per user
        // unit rather than device ones, because "the same fixed size on the screen" is a size a
        // person sees and a doubled display should draw it sharper rather than smaller.
        //
        // Re-interpreting only where the last interpretation said the page would notice is what
        // keeps the display list's promise, and **the question is asked of each page rather than
        // of the arrangement**: `Open::reinterpret` decides it per page now, because Table 29's
        // continuous arrangements put two pages on the screen and one annotation was costing the
        // interpretation of both. `tools/state.sh` counts the population; ADR 0775 has the price.
        //
        // `reinterpret` and not `stale`, because the ink did not move: a zoom changes where
        // §12.5.3 puts the annotation, not what the document's state is, and a host holding a
        // picture of the old magnification may go on standing in with it while the new
        // interpretation renders. `stale` here superseded the ink, so a host refused that
        // picture as "of another ink" and every zoom step of such a page froze for the length
        // of the real frame — the owner's "zooming is laggy", traced to 234 such refusals in
        // one gesture.
        //
        // **And §8.11.4.5 reads the same number**: "[w]henever there is a change to a factor that
        // the usage application dictionaries with event type View depend on (such as zoom level),
        // the corresponding dictionaries shall be reapplied". A reapplication that moves an
        // optional content group changes what the page *draws*, so the picture a host is holding
        // is of something else and `stale` is owed rather than `reinterpret` — which is why
        // `set_magnification` answers with `Magnified` rather than a `bool`. Nothing in the corpus
        // reaches it (`examples/oc_usage_census`), so the ordinary zoom keeps the paragraph above.
        let magnification = open.magnification(viewport, scale);
        let magnified = tell_the_size(
            &mut open.view,
            (open.zoom, open.layout),
            magnification,
            scale,
        );
        if magnified.supersedes_ink() {
            open.stale_by_the_view();
        } else if magnified.needs_interpreting() {
            open.reinterpret();
        }
        // **A page this took the reading of while a read is out is one to hand out next** (ADR
        // 10155), as a page the view uncovers is (ADR 10139): reading it here would stop the view
        // for the length of a read. Not a page whose content half is held, which is placed again in
        // no time that anyone would see.
        if (magnified.supersedes_ink() || magnified.needs_interpreting())
            && self.out.as_ref().is_some_and(|out| out.is_of(id, open))
        {
            for on_screen in &mut open.on_screen {
                if on_screen.interpreted.is_none() && on_screen.replaceable.is_none() {
                    on_screen.revision = 0;
                }
            }
        }

        // §6.3.2.2's "unless otherwise instructed", carried to whichever document is on screen.
        // Unconditional where it changed — unlike the magnification above, which asks whether
        // the page has anything that would notice: a page with no widget on it costs one field
        // walk that answers nothing, and a page with one would be wrong to keep.
        if open.view.set_widget_appearances(delegated) {
            open.stale();
        }

        let Some(magnification) = open.magnification(viewport, scale) else {
            return;
        };
        // Table 29's continuous arrangements move the current page when the scroll crosses a row,
        // and a page becoming current is a page turn however it happened — §12.6.3's `/O` and
        // `/C` are owed for it exactly as they are owed for an arrow key.
        let left = crate::layout::settle_scroll(open, viewport, scale, magnification);
        open.settled_pointed();
        if let Some(left) = left {
            self.announce_page(events);
            self.page_events(id, Some(left), events);
        }

        self.arrange(id, magnification, events);

        // §12.3.2.1's location and magnification, applied here because this is the first place
        // both of the things they need exist: a viewport, and — for the three `/FitB` forms —
        // a display list to measure the page's contents from. ADR 0162.
        let Some(open) = self.documents.get_mut(&id) else {
            return;
        };
        if !open.pending_views.is_empty()
            && let Some(list) = open
                .interpreted()
                .map(|interpreted| Arc::clone(&interpreted.list))
        {
            let bounds = content_bounds(&list);
            let mut changed = false;
            // In order: §O.2 makes left-to-right normative for a fragment identifier, and a
            // document's own `/OpenAction` states at most one of these.
            for view in std::mem::take(&mut open.pending_views) {
                changed |= open.apply_view(view, viewport, scale, bounds);
            }
            if changed {
                for on_screen in &mut open.on_screen {
                    on_screen.shown = None;
                }
                let Some(magnification) = open.magnification(viewport, scale) else {
                    return;
                };
                self.arrange(id, magnification, events);
            }
        }

        self.select_what_was_found(id, events);
        self.select_all_once_read(id, events);
        self.visibility(id, events);
        self.schedule(id, events);
    }

    /// Selects what a search found once its page has been interpreted, and scrolls to it.
    ///
    /// The one range made *after* a page turn rather than before it (`Open::pending_selection`),
    /// and so the one whose place on the screen nobody has seen: the turn lands at the top of the
    /// page and the word may be anywhere on it. Made here rather than at the turn because this is
    /// the first place that holds both what is needed to know where the word is, the page's
    /// readback and the magnification, and after a pending view because that decides the
    /// magnification (ADR 9770).
    fn select_what_was_found(&mut self, id: DocumentId, events: &mut Vec<Event>) {
        let (viewport, scale) = (self.viewport, self.scale);
        let Some(open) = self.documents.get_mut(&id) else {
            return;
        };
        let Some(chosen) = open.pending_selection else {
            return;
        };
        // Its text is what the place is known from, which a page shown as an older state of the
        // document had it may not have yet.
        if open
            .on(chosen.from.page)
            .is_none_or(|page| page.interpreted.is_none() || page.behind.is_some())
        {
            return;
        }
        open.pending_selection = None;
        open.selection = Some(chosen);

        let Some(open) = self.documents.get(&id) else {
            return;
        };
        let (from, to) = chosen.ordered();
        let quads = self.device_quads(open, from.page, (from.offset, to.offset));
        let (across, down) = to_show(&quads, viewport);
        if across == 0.0 && down == 0.0 {
            return;
        }
        let Some(open) = self.documents.get_mut(&id) else {
            return;
        };
        let Some(magnification) = open.magnification(viewport, scale) else {
            return;
        };
        // The page found on is the current one, and its row stays so: the room left above a word on
        // its first line would otherwise carry a continuous view back into the row before.
        let down = down.max(-open.scroll.1.max(0.0));
        open.scroll = (open.scroll.0 + across, open.scroll.1 + down);
        // Settled as any scroll is: held inside the arrangement, with a page that becomes current
        // on the way announced.
        if let Some(left) = crate::layout::settle_scroll(open, viewport, scale, magnification) {
            self.announce_page(events);
            self.page_events(id, Some(left), events);
        }
        self.arrange(id, magnification, events);
        events.push(damage(viewport));
    }

    /// Selects everything on a page that was still being read when a person asked for it
    /// (`Open::selects_all_of`), once its text is there. The view stays where it is: what is selected is
    /// the page they are on.
    fn select_all_once_read(&mut self, id: DocumentId, events: &mut Vec<Event>) {
        let viewport = self.viewport;
        let Some(open) = self.documents.get_mut(&id) else {
            return;
        };
        let Some(page) = open.selects_all_of else {
            return;
        };
        if open
            .on(page)
            .is_none_or(|on_screen| on_screen.interpreted.is_none() || on_screen.behind.is_some())
        {
            return;
        }
        open.selects_all_of = None;
        open.selection = open.everything_on(page);
        events.push(damage(viewport));
    }

    /// Places Table 29's arrangement and interprets whatever of it is not interpreted yet.
    ///
    /// Split from [`Self::settle`] because §12.3.2.1's pending view may change the magnification
    /// after the first pass and the arrangement then has to be made again — the same work, and
    /// one description of it rather than two.
    fn arrange(&mut self, id: DocumentId, magnification: f32, events: &mut Vec<Event>) {
        let (viewport, scale, unread) = (self.viewport, self.scale, self.unread);
        let Some(open) = self.documents.get_mut(&id) else {
            return;
        };
        let out = self
            .out
            .as_ref()
            .filter(|out| out.is_of(id, open))
            .map(|out| out.pages.clone());
        let placements = crate::layout::place(open, viewport, scale, magnification);
        // What has scrolled off the screen leaves the arrangement, which is the eviction rule
        // `Open::on_screen` did not have to invent: the view says what is shown. The page left is
        // kept aside once the arrivals have been looked for among the kept pages, so that a turn
        // back finds it read (ADR 4228).
        // Taken apart only where a page does leave, because this runs after every command and a
        // pointer's moves leave the arrangement as it was.
        let placed = |on_screen: &crate::open::OnScreen| {
            placements
                .iter()
                .any(|placed| placed.page == on_screen.page)
        };
        let left = if open.on_screen.iter().all(placed) {
            Vec::new()
        } else {
            let (shown, left): (Vec<_>, Vec<_>) = std::mem::take(&mut open.on_screen)
                .into_iter()
                .partition(placed);
            open.on_screen = shown;
            left
        };
        for placed in &placements {
            if let Some(on_screen) = open.on_mut(placed.page) {
                on_screen.origin = placed.origin;
                on_screen.raster = placed.raster;
                continue;
            }
            // One page-tree walk per page *arriving* on the screen, and never per frame: this is
            // the cache ADR 0124 put in, with the arrangement deciding its contents.
            let Some(object) = open.page(placed.page) else {
                continue;
            };
            open.on_screen.push(crate::open::OnScreen {
                page: placed.page,
                object,
                origin: placed.origin,
                raster: placed.raster,
                interpreted: None,
                replaceable: None,
                worked_in: false,
                behind: None,
                revision: 0,
                shown: None,
                frame: None,
                pending: None,
                refused: None,
            });
        }
        open.on_screen.sort_by_key(|on_screen| on_screen.page);
        Self::bring_back_kept(open, id, events);
        Self::keep_what_left(open, left);
        // A selection is a range of each of its pages' readbacks, so it lives exactly as long as
        // **every** page it covers is on the screen — which under `SinglePage` is the page turn
        // that used to end it. Not "as long as one of them is": a selection whose middle this
        // crate no longer holds the readback for could answer with text that has a hole in it,
        // and a hole nothing announces is the plausible-looking picture principle 1 is about.
        if open.selection.is_some_and(|chosen| {
            let (first, last) = chosen.ordered();
            (first.page..=last.page).any(|page| open.on(page).is_none())
        }) {
            open.selection = None;
        }
        // Nor is there anything to select on a page left before it was read.
        if open
            .selects_all_of
            .is_some_and(|page| open.on(page).is_none())
        {
            open.selects_all_of = None;
        }

        if !unread {
            // What is read here is read on this thread, and a read ahead no longer wanted, or of a
            // page about to be read here, does not run beside it (ADR 10246).
            if let Some(ahead) = &self.ahead
                && super::read_ahead::runs_beside(ahead, id, open, (viewport, scale))
            {
                ahead.cancel();
                self.ahead = None;
            }
            Self::interpret_arranged(open, id, out.as_deref(), events);
        }
    }

    /// Interprets every page of the arrangement that is not interpreted yet.
    ///
    /// [`Self::arrange`]'s second half, and [`Self::anticipate`]'s whole: one description of what
    /// interpreting an arranged page does — its reports, its readback, its revision — so that a
    /// page interpreted ahead of the first viewport is the page the first arrangement would have
    /// interpreted (ADR 1531). `out` is the pages a host is reading on a thread of its own, where
    /// one is: they are left unread here because their read is already running (ADRs 2344, 2360),
    /// **and so is every page that has not been read since it came onto the screen**, which a view
    /// moved while that read runs uncovers: the host hands those out next (ADR 10139), where
    /// reading them here would stop the view for the length of the read. A page read before and
    /// dropped since for its ink — an edit, a layer switched — is read here at once whatever is out,
    /// because the ink a command changed is never left waiting behind a page nobody has seen; one
    /// dropped for the magnification is handed out ([`Self::settle`]). And a page shown as an older
    /// state of the document had it has its read out or next while one is out (ADR 10181), and is read
    /// here where none is, but for a page shown at its first look ([`crate::open::Behind::coarse`]),
    /// whose read a host always hands out.
    pub(super) fn interpret_arranged(
        open: &mut Open,
        id: DocumentId,
        out: Option<&[usize]>,
        events: &mut Vec<Event>,
    ) {
        let mut read_one = false;
        for index in 0..open.on_screen.len() {
            let on_screen = &open.on_screen[index];
            // An entry is made at revision zero and every read installed gives it another.
            let left_out = out.is_some_and(|out| {
                on_screen.revision == 0
                    || on_screen.behind.is_some()
                    || out.contains(&on_screen.page)
            });
            let read = on_screen.interpreted.is_some()
                && on_screen.behind.is_none_or(|behind| behind.coarse);
            if read || left_out {
                continue;
            }
            let page = open.on_screen[index].page;
            let Some(read) = crate::open::interpret_to_draw(open, page) else {
                continue;
            };
            Self::install(open, id, index, read, events);
            read_one = true;
        }
        if read_one {
            Self::yield_to_the_memo(open);
        }
    }

    /// Asks for a render of every page whose pixels are not the pixels it should have.
    fn schedule(&mut self, id: DocumentId, events: &mut Vec<Event>) {
        let (viewport, scale) = (self.viewport, self.scale);
        // Read before the document is borrowed: it is a fact about the host, not the page.
        let budget = self.raster_budget();
        let mut token = self.next_token;
        let Some(open) = self.documents.get_mut(&id) else {
            return;
        };
        let Some(magnification) = open.magnification(viewport, scale) else {
            return;
        };
        let mut requests = Vec::new();
        let mut refusals = Vec::new();
        // Read outside the loop, because it is a fact about the document: every request this pass
        // makes is of this ink, but for a page shown as an older state of the document had it.
        let current = open.ink;
        for on_screen in &mut open.on_screen {
            let Some(interpreted) = on_screen.interpreted.as_ref() else {
                continue;
            };
            let list = Arc::clone(&interpreted.list);
            let ink = on_screen.behind.map_or(current, |behind| behind.ink);
            let first_look = on_screen.behind.is_some_and(|behind| behind.coarse);
            let target = match TargetSpec::for_page(&list, magnification, budget) {
                Ok(target) => target,
                // Named rather than clamped, because a page silently drawn at a scale nobody chose
                // is a page a person has been told something false about. **Named once for the
                // view it is about**: every command settles, a pointer moving over the window
                // included, and a refusal said again at each of them is a sentence a person sees
                // a hundred times a second for nothing that changed. A new magnification or a new
                // interpretation is a new question, and is answered again (ADR 1892).
                Err(error) => {
                    let view = (magnification.to_bits(), on_screen.revision);
                    if on_screen.refused.replace(view) != Some(view) {
                        refusals.push((
                            on_screen.page,
                            format!("this page cannot be drawn at this size: {error}"),
                        ));
                    }
                    continue;
                }
            };
            on_screen.refused = None;
            let showing = on_screen.shown == Some((target, on_screen.revision));
            // **A page shown as an older state had it is asked for one picture at a time** (ADR 10192):
            // its next reading is no reason to give up the picture being drawn, or a page slower to
            // draw than to read would never be seen while somebody types. Once that picture is in,
            // this asks for the reading there is; the page as it stands takes the drawing over at once.
            let asked = on_screen.pending.as_ref().is_some_and(|pending| {
                pending.target == target
                    && (pending.revision == on_screen.revision || on_screen.behind.is_some())
            });
            if showing || asked {
                continue;
            }
            let issued = RenderToken(token);
            token = token.saturating_add(1);
            on_screen.pending = Some(Pending {
                token: issued,
                page: on_screen.page,
                target,
                revision: on_screen.revision,
            });
            requests.push(Event::NeedsRender(RenderRequest {
                token: issued,
                document: id,
                page: on_screen.page,
                list,
                target,
                ink,
                first_look,
            }));
        }
        self.next_token = token;
        for (page, note) in refusals {
            events.push(Event::Reported {
                document: id,
                page: Some(page),
                notes: vec![note],
            });
        }
        events.extend(requests);
    }
}

/// How far to scroll for these shapes to be inside the viewport, across and down, in device
/// pixels: nothing where they are already.
///
/// The least that does it and the shapes' own extent beyond it, so that a word found stands with a
/// line of its surroundings and not at the very edge. Shapes larger than the viewport are brought
/// in by their top left corner, where reading begins.
fn to_show(quads: &[[f32; 8]], viewport: (u32, u32)) -> (f32, f32) {
    let along = |axis: usize, extent: f32| {
        let (mut least, mut most) = (f32::INFINITY, f32::NEG_INFINITY);
        for at in quads
            .iter()
            .flat_map(|quad| quad.iter().skip(axis).step_by(2))
        {
            least = least.min(*at);
            most = most.max(*at);
        }
        if least > most || (least >= 0.0 && most <= extent) {
            return 0.0;
        }
        let beyond = (most - least).min((extent - (most - least)) / 2.0).max(0.0);
        if least < 0.0 || most - least > extent {
            least - beyond
        } else {
            most - extent + beyond
        }
    };
    (along(0, px(viewport.0)), along(1, px(viewport.1)))
}

/// The whole viewport, which is what changes when a frame arrives or a page scrolls.
///
/// A tighter rectangle is available for a scroll — everything but the exposed strip is a
/// translation of what is already on screen — and it is not computed, because a host that blits
/// from a held raster pays for the whole viewport either way and one that scrolls by copying is
/// optimising a case nobody has measured.
pub(super) fn damage(viewport: (u32, u32)) -> Event {
    Event::Damage(Rect::from_corners(
        Point::new(0.0, 0.0),
        Point::new(px(viewport.0), px(viewport.1)),
    ))
}

/// A pixel count as a coordinate.
///
/// Exact for every extent a raster may have: [`pdf_render::MAX_EXTENT`] is 2²⁴, which is the
/// largest integer an `f32` represents exactly. A *viewport* larger than that would round, and
/// no display is.
pub(crate) fn px(value: u32) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "exact below 2^24, which bounds every raster extent; see the doc comment"
    )]
    let value = value as f32;
    value
}

/// Tells `view` how large its pages are drawn: `magnification` in device pixels per user space unit
/// on a display of `scale`, which the clauses that read it take in logical ones, and what a script
/// reads of the zoom and the arrangement.
///
/// The one description of a view at a size, for the page in front ([`Viewer::settle`]) and for one
/// read before it is there ([`Viewer::read_ahead`], ADR 10404).
pub(super) fn tell_the_size(
    view: &mut pdf_model::view::ViewState,
    (zoom, layout): (Zoom, pdf_model::viewer_preferences::PageLayout),
    magnification: Option<f32>,
    scale: f32,
) -> pdf_model::view::Magnified {
    let logical = magnification.map(|device| device / scale);
    view.set_window_view(crate::scripting::window_view(zoom, layout, logical));
    view.set_magnification(logical)
}

/// Turns a [`PageTarget`] into an index, clamped to the document.
pub(super) fn resolve(open: &Open, target: PageTarget) -> Option<usize> {
    let (current, count) = (open.page_index, open.page_count);
    let last = count.checked_sub(1)?;
    Some(match target {
        PageTarget::Index(index) => index.min(last),
        PageTarget::First => 0,
        PageTarget::Last => last,
        PageTarget::Next => current.saturating_add(1).min(last),
        PageTarget::Previous => current.saturating_sub(1),
        PageTarget::Relative(delta) => current.saturating_add_signed(delta).min(last),
    })
}
