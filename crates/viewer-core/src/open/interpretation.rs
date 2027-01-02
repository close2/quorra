//! The interpretations an open document keeps of its pages, and when they go stale.
//!
//! What the view state moving discards, what a magnification change keeps, the page a point of the
//! screen falls on, and the selection's ranges over each page's readback.

use std::sync::Arc;

use pdf_model::view::{Drawn, Listed, Reach};

use super::{Interpreted, OnScreen, Open, Readback};
use crate::viewer::px;

/// What the readings an open document keeps were made under: everything an interpretation is a
/// function of but the page and the magnification, which [`Open::reinterpret`] answers for.
#[derive(Debug)]
pub(crate) struct ReadUnder {
    /// The document read, which an import's second file replaces.
    document: Arc<pdf_syntax::Document>,
    /// The files a page may import from.
    references: Arc<pdf_model::reference::Supply>,
    /// Which way every page lay (ADR 11248).
    turned: crate::ViewTurn,
    /// What an interpretation reads of the view.
    drawn: Drawn,
}

impl ReadUnder {
    /// What a reading made of `open` now is made under.
    fn of(open: &Open) -> Self {
        Self {
            document: Arc::clone(&open.document),
            references: Arc::clone(&open.references),
            turned: open.turned,
            drawn: open.view.drawn(),
        }
    }

    /// What a reading made under `now` may say differently, or `None` where it is a reading of
    /// another document, with other files to import from, or of pages that lay another way.
    fn moved_to(&self, now: &Self) -> Option<Reach> {
        (Arc::ptr_eq(&self.document, &now.document)
            && Arc::ptr_eq(&self.references, &now.references)
            && self.turned == now.turned)
            .then(|| self.drawn.moved_to(&now.drawn))
    }
}

impl Open {
    /// Drops every reading that what has changed since they were made may have made another, and
    /// keeps the rest.
    ///
    /// The one place that says what "the ink is stale" means. A reading is a function of the
    /// document, of the files it may import from, of the way the view is turned and of
    /// [`Self::view`], so what each kind of change makes stale is asked of these
    /// ([`pdf_model::view::Drawn::moved_to`]) and is nowhere a caller's claim:
    ///
    /// - **The view turned, a layer, the output's purpose, the pages an import adds** and whatever else a page's
    ///   content stream is read under: every page, and every readback of one, since the state is
    ///   what every page was read against.
    /// - **Anything said of an annotation** — a field's value, whoever gave it, the same field's
    ///   widgets on other pages and every field a calculation or a script then set; §12.5.5's
    ///   appearance under the pointer; a mark added, moved or taken away; and an undo or a redo of
    ///   these: the pages that list that annotation. Their annotations are run again over the content half they
    ///   kept ([`OnScreen::replaceable`]), or, where none is kept yet, the page is read once more
    ///   and keeps it ([`OnScreen::worked_in`]).
    /// - **Nothing an interpretation reads**: no page.
    ///
    /// ADR 11264 has the argument and the counts.
    ///
    /// **It is where [`Self::ink`] moves**, for the same reason it is where the display lists go: a
    /// host holding pixels of a page cannot tell a re-interpretation of unchanged ink from an
    /// interpretation of changed ink, and this is the only place in this crate that knows. The ink
    /// is the document's and not a page's, so a page that keeps its reading is asked for again
    /// under the new ink, from the very list the host has.
    ///
    /// **A page that is already shown as an older state had it keeps its reading**
    /// ([`OnScreen::behind`], ADR 10181): it is known not to be the document as it stands, its read is
    /// out or next, and taking its picture away at every key would leave ground where a slow page is
    /// for as long as somebody types.
    pub(crate) fn stale(&mut self) {
        let Some(before) = self.read_under.take() else {
            self.every_page_is_stale();
            return;
        };
        let now = Box::new(ReadUnder::of(self));
        let reach = before.moved_to(&now);
        if reach.is_none_or(|reach| self.reached_pages_are_stale(&reach)) {
            self.every_page_is_stale();
        } else {
            self.read_under = Some(now);
        }
    }

    /// [`Self::stale`] where what changed may reach the content of every page.
    pub(super) fn every_page_is_stale(&mut self) {
        self.ink = self.ink.saturating_add(1);
        for on_screen in &mut self.on_screen {
            if on_screen.behind.is_none() {
                on_screen.interpreted = None;
                on_screen.replaceable = None;
            }
        }
        self.readbacks.clear();
        self.kept.clear();
        // Nothing is held, so whatever is read next says what it is read under.
        self.read_under = None;
    }

    /// [`Self::stale`] where `reach` names the annotations that changed. Answers whether it reaches
    /// further than that, and then has done nothing.
    fn reached_pages_are_stale(&mut self, reach: &Reach) -> bool {
        if reach.reaches_content() {
            return true;
        }
        if reach.is_nothing() {
            return false;
        }
        self.ink = self.ink.saturating_add(1);
        for on_screen in &mut self.on_screen {
            if on_screen.behind.is_some() {
                continue;
            }
            if reach.reaches(&Listed::on(&self.document, &on_screen.object)) {
                on_screen.interpreted = None;
                on_screen.worked_in = true;
            } else if on_screen.interpreted.is_some() {
                self.revision = self.revision.saturating_add(1);
                on_screen.revision = self.revision;
            }
        }
        self.readbacks.forget_where(|listed| reach.reaches(listed));
        self.kept.reached(self.ink, |page| {
            reach.reaches(&Listed::on(&self.document, page))
        });
        false
    }

    /// Notes what the reading about to be kept was made under, where it is the first one kept: what
    /// [`Self::stale`] compares with.
    pub(crate) fn keeps_a_reading(&mut self) {
        if self.read_under.is_none() {
            self.read_under = Some(Box::new(ReadUnder::of(self)));
        }
    }

    /// The display lists go and the ink stays: a re-interpretation the *view* asked for.
    ///
    /// **The one caller is §12.5.3's magnification path, and the distinction is what a host may
    /// show while the new interpretation renders.** A `NoZoom` annotation's placement is a
    /// function of the magnification, so a zoom re-interprets the page — but nothing about the
    /// document or [`Self::view`]'s ink moved: the same layers are on, the same values are in
    /// the fields, the same appearance is under the pointer. A picture of the old magnification
    /// is therefore still a picture of this page's ink, approximately placed — exactly what a
    /// stand-in is, and the opposite of the superseded-ink case [`Self::stale`] exists for,
    /// where a sharp picture of switched-off ink would assert something false. Bumping
    /// [`Self::ink`] here made every zoom of such a page freeze for the length of the real
    /// frame, because a host correctly refuses to show a picture of other ink.
    ///
    /// **Only the pages the clause is about.** `Interpretation::view_dependent` records whether
    /// a page carries an annotation whose placement §12.5.3 makes a function of the
    /// magnification, and a page that carries none has a display list the magnification cannot
    /// change — so re-interpreting it produces the list it already holds, at the price of the
    /// page. That price is per page and Table 29's continuous arrangements show more than one:
    /// a column scrolled across a boundary is two pages, of which one was being re-interpreted
    /// because the *other* one has an annotation on it. ADR 0775 has the measurement.
    ///
    /// The readbacks go with the lists — not because the text moved, but because the two are
    /// invalidated together everywhere else and a cache with two lifetimes needs an argument
    /// this one has not earned: re-interpretation repopulates it on the next pass. **Per page,
    /// for the same reason the lists are**: a page whose display list is kept cannot have a
    /// readback that moved, so a gesture no longer makes a document-wide search cold — which,
    /// on ISO 32000-2, was 1023 pages of readback dropped per wheel notch.
    ///
    /// **And what replaces the list is the annotation pass rather than the page**, which is the
    /// other half of ADR 0777: [`OnScreen::replaceable`] survives this, so the next `arrange`
    /// runs §12.5.3's pass again over the content half `pdf-model` kept instead of reading the
    /// content stream a second time. That is why this drops the list rather than rebuilding it
    /// here: the work belongs where every other interpretation of an arranged page happens, and
    /// a page about to leave the screen should not pay for a placement nothing will draw.
    ///
    /// **Not a page shown as it was read under another magnification** ([`OnScreen::behind`], ADR
    /// 10181), for [`Self::stale`]'s reason: it is drawn at the size it now has with the marks it was
    /// read with, so a long zoom over a page slow to read shows it at every step. That holds for
    /// §8.7.3.1's tiling, whose spacing the magnification only adjusts; a page with a mark `NoZoom`
    /// keeps at one size loses its reading, and the last picture of it stands until it is read.
    pub(crate) fn reinterpret(&mut self) {
        for on_screen in &mut self.on_screen {
            let shown_wrong = match on_screen.behind {
                Some(behind) => behind.fixed,
                None => on_screen
                    .interpreted
                    .as_ref()
                    .is_some_and(|interpreted| interpreted.view_dependent),
            };
            if shown_wrong {
                on_screen.interpreted = None;
                on_screen.behind = None;
                self.readbacks.forget(on_screen.page);
            }
        }
    }

    /// [`Self::stale`] where the view alone changed what a page looks like: the magnification switched
    /// a layer (§8.11.4.5), or the view was turned. A page shown as an older state had it goes too,
    /// because with that layer at this size, or lying the other way, it is no state the document had.
    pub(crate) fn stale_by_the_view(&mut self) {
        self.view_superseded = self.view_superseded.saturating_add(1);
        for on_screen in &mut self.on_screen {
            if on_screen.behind.take().is_some() {
                on_screen.interpreted = None;
            }
        }
        self.stale();
    }

    /// Turns the view to `turned`, and answers whether it was not so already (ADR 11248).
    ///
    /// Every page read before lies the other way, its text and its kept content half with it, so all
    /// of that goes. The page objects on the screen are turned where they stand, which spares the walk
    /// of the page tree that asking for them again would be (ADR 0124).
    pub(crate) fn turn_the_view(&mut self, turned: crate::ViewTurn) -> bool {
        if self.turned == turned {
            return false;
        }
        let before = self.turned.degrees();
        self.turned = turned;
        for on_screen in &mut self.on_screen {
            let as_filed = on_screen
                .object
                .rotate
                .saturating_add(360_u16.saturating_sub(before))
                % 360;
            on_screen.object.rotate = as_filed.saturating_add(turned.degrees()) % 360;
        }
        self.pointed = None;
        self.stale_by_the_view();
        true
    }

    /// The arrangement's entry for a page, where the arrangement shows it.
    pub(crate) fn on(&self, page: usize) -> Option<&OnScreen> {
        self.on_screen
            .iter()
            .find(|on_screen| on_screen.page == page)
    }

    /// The same, mutably.
    pub(crate) fn on_mut(&mut self, page: usize) -> Option<&mut OnScreen> {
        self.on_screen
            .iter_mut()
            .find(|on_screen| on_screen.page == page)
    }

    /// The current page's interpretation, where it has one.
    ///
    /// What was one field until Table 29's arrangements arrived. Every question this crate
    /// answers about "the page being shown" comes through here, so that *which* page that is
    /// stays one decision rather than one per caller.
    pub(crate) fn interpreted(&self) -> Option<&Interpreted> {
        self.on(self.page_index)?.interpreted.as_ref()
    }

    /// What `page` reads back, where it has been interpreted — [`OnScreen::readback`].
    pub(crate) fn readback(&self, page: usize) -> Option<&Readback> {
        self.on(page)?.readback(self)
    }

    /// Everything `page` reads back as a selection, where it has been interpreted.
    pub(crate) fn everything_on(&self, page: usize) -> Option<crate::open::Chosen> {
        self.readback(page)
            .map(|readback| crate::open::Chosen::in_page(page, (0, readback.text.len())))
    }

    /// The stored order of `text`, a readback of this document's whose codes `placed` places,
    /// with the document's §14.8.1 claim beside it ([`crate::select::Order`]).
    pub(crate) fn order_of(
        &self,
        text: &str,
        placed: &[pdf_model::content::Placed],
    ) -> crate::select::Order {
        let tagged = pdf_model::structure::MarkInfo::read(&self.document).marked;
        crate::select::Order::of(text, placed, tagged)
    }

    /// What is selected, as a range of each page's own readback, in page order.
    ///
    /// **This is where a selection stops being two points and becomes text**, and it is one
    /// function so that the text, the shapes, §14.8.2.5's logical order and §12.5.6.10's markup
    /// cannot disagree about what was chosen. The first page runs from the earlier end to *its*
    /// end, the last from *its* beginning to the later end, and a page between the two is
    /// selected whole — which is what dragging across a boundary means and is the only reading a
    /// column offers.
    ///
    /// Empty where nothing is selected. A page whose interpretation this crate does not hold
    /// contributes nothing rather than an empty range: it can only be a page the arrangement is
    /// not showing, and a selection whose pages have left the screen is dropped by `settle`
    /// before it can be asked about.
    pub(crate) fn spans(&self) -> Vec<(usize, (usize, usize))> {
        let Some(chosen) = self.selection else {
            return Vec::new();
        };
        let (from, to) = chosen.ordered();
        (from.page..=to.page)
            .filter_map(|page| {
                let readback = self.readback(page)?.text.len();
                let start = if page == from.page {
                    from.offset.min(readback)
                } else {
                    0
                };
                let end = if page == to.page {
                    to.offset.min(readback)
                } else {
                    readback
                };
                (start <= end).then_some((page, (start, end)))
            })
            .collect()
    }

    /// Which page of the arrangement a viewport point is inside, where it is inside one.
    ///
    /// `None` for a point in the gap between two pages, in the margin beside them, or over
    /// nothing at all — a caller that must answer anyway falls back to the current page and says
    /// so, because a drag that has left the page is still a drag inside its text.
    pub(crate) fn placed_at(&self, at: (f32, f32)) -> Option<&OnScreen> {
        self.on_screen.iter().find(|on_screen| {
            at.0 >= on_screen.origin.0
                && at.0 < on_screen.origin.0 + px(on_screen.raster.0)
                && at.1 >= on_screen.origin.1
                && at.1 < on_screen.origin.1 + px(on_screen.raster.1)
        })
    }
}
