//! The pages on the screen as they crossed, and the drawing of those that crossed as marks.
//!
//! A page crosses as pixels or as marks, whichever is the smaller (ADR 0607). The pixels are held here
//! and lent. The marks become a [`RenderRequest`] under a token of the seat's own (ADR 10460), so that a
//! window draws them as it draws every page, and what it hands back is held here as the pixels are: a
//! viewer in the window's own process does no other.

use std::sync::{Arc, Weak};

use pdf_render::{DisplayList, Point, Rect, TargetSpec};
use viewer_confined::{Framed, Payload};
use viewer_core::{
    Answer, DocumentId, Event, FrameView, PagePixels, RenderRequest, RenderToken, Rendered,
};

use super::numbered::Count;

/// The marks a page is drawn from.
#[derive(Debug)]
struct Marks {
    list: Arc<DisplayList>,
    target: TargetSpec,
    /// What the window's answer will be known by, until it comes.
    asked: Option<RenderToken>,
}

/// One page on the screen.
#[derive(Debug)]
struct Shown {
    page: usize,
    /// Where the page's corner is in the viewport.
    origin: (f32, f32),
    /// The pixels, and how far into the page their first one is: a page past what a raster may hold
    /// crosses as the part the viewport shows ([`Payload::Window`]). While marks are being drawn these
    /// are the ones of before.
    pixels: Option<(Arc<PagePixels>, (f32, f32))>,
    /// The marks, where the page crossed as those.
    marks: Option<Marks>,
}

/// The ink of the marks of a page seen before ([`RenderRequest::ink`]).
#[derive(Debug)]
struct Ink {
    document: DocumentId,
    page: usize,
    list: Weak<DisplayList>,
    number: u64,
}

/// The pages on the screen.
#[derive(Debug, Default)]
pub(super) struct Pages {
    /// Of which document, where one is in front.
    document: Option<DocumentId>,
    shown: Vec<Shown>,
    /// What the requests and the inks are numbered by, so that no two documents of a window give one
    /// number to two things it draws.
    count: Count,
    /// The marks somebody still holds, with the ink each was given.
    inks: Vec<Ink>,
    /// The window draws onto its own surface and hands no pixels back ([`Rendered::Presented`]).
    presents: bool,
}

impl Pages {
    /// No page yet, and the numbers of `count`.
    pub(super) fn counted_by(count: Count) -> Self {
        Self {
            count,
            ..Self::default()
        }
    }

    /// Whether `token` is of a request that is still to be answered.
    pub(super) fn asked_for(&self, token: RenderToken) -> bool {
        self.shown
            .iter()
            .filter_map(|shown| shown.marks.as_ref())
            .any(|marks| marks.asked == Some(token))
    }

    /// The document comes in front of another: what is still to be drawn is asked for again, since the
    /// window may have let the first request go, and everything is where the window keeps no pixels.
    pub(super) fn drawn_again(&mut self, viewport: (u32, u32)) -> Vec<Event> {
        let Some(document) = self.document else {
            return Vec::new();
        };
        let mut events = vec![damage(viewport)];
        let mut shown = std::mem::take(&mut self.shown);
        for one in &mut shown {
            if let Some(marks) = one.marks.as_mut()
                && (self.presents || marks.asked.is_some())
            {
                let request = self.request(document, one.page, &marks.list, marks.target);
                marks.asked = Some(request.token);
                events.push(Event::NeedsRender(request));
            }
        }
        self.shown = shown;
        events
    }

    /// The pages of `document` as they crossed, or none, and a request for each whose marks are not
    /// drawn or asked for already.
    pub(super) fn take(&mut self, document: Option<DocumentId>, frames: Vec<Framed>) -> Vec<Event> {
        if document != self.document {
            self.shown.clear();
            self.document = document;
        }
        let Some(document) = document else {
            return Vec::new();
        };
        let mut before = std::mem::take(&mut self.shown);
        let mut requests = Vec::new();
        for framed in frames {
            let Framed {
                page,
                payload,
                origin,
                // A measurement for a window that prices the crossing, and two facts whose sentences the
                // worker's viewer has reported already.
                bytes: _,
                again: _,
                declined: _,
            } = framed;
            let old = before
                .iter()
                .position(|shown| shown.page == page)
                .map(|at| before.swap_remove(at));
            let (pixels, marks) = match payload {
                Payload::Raster(pixels) => (Some((pixels, (0.0, 0.0))), None),
                Payload::Window {
                    target: _,
                    corner,
                    raster,
                } => {
                    #[expect(
                        clippy::cast_precision_loss,
                        reason = "a corner within a raster's extent, which an f32 holds exactly"
                    )]
                    let corner = (corner.0 as f32, corner.1 as f32);
                    (Some((raster, corner)), None)
                }
                Payload::List { list, target } => {
                    let (pixels, drawn) = old.map_or((None, None), |old| (old.pixels, old.marks));
                    let marks = match drawn {
                        Some(marks)
                            if Arc::ptr_eq(&marks.list, &list) && marks.target == target =>
                        {
                            marks
                        }
                        _ => {
                            let request = self.request(document, page, &list, target);
                            let asked = Some(request.token);
                            requests.push(Event::NeedsRender(request));
                            Marks {
                                list,
                                target,
                                asked,
                            }
                        }
                    };
                    (pixels, Some(marks))
                }
            };
            self.shown.push(Shown {
                page,
                origin,
                pixels,
                marks,
            });
        }
        requests
    }

    /// The request for `page` drawn from `list`.
    fn request(
        &mut self,
        document: DocumentId,
        page: usize,
        list: &Arc<DisplayList>,
        target: TargetSpec,
    ) -> RenderRequest {
        let token = RenderToken::of_the_host(self.count.next());
        RenderRequest {
            token,
            document,
            page,
            list: Arc::clone(list),
            target,
            ink: self.ink_of(document, page, list),
            // The worker reads a page once and whole.
            first_look: false,
        }
    }

    /// The ink of `list`: the one it had, where it is a list seen before, and one of its own where not.
    /// The worker says that a page is unchanged by naming it, and then the list is the same one.
    fn ink_of(&mut self, document: DocumentId, page: usize, list: &Arc<DisplayList>) -> u64 {
        self.inks.retain(|ink| ink.list.strong_count() > 0);
        if let Some(ink) = self.inks.iter().find(|ink| {
            ink.document == document
                && ink.page == page
                && std::ptr::eq(ink.list.as_ptr(), Arc::as_ptr(list))
        }) {
            return ink.number;
        }
        let number = self.count.next();
        self.inks.push(Ink {
            document,
            page,
            list: Arc::downgrade(list),
            number,
        });
        number
    }

    /// Takes in what the window made of the request `token`, as a viewer in its own process does; one
    /// that is no longer asked for is dropped.
    pub(super) fn drawn(
        &mut self,
        token: RenderToken,
        rendered: Rendered,
        viewport: (u32, u32),
    ) -> Vec<Event> {
        let Some(shown) = self.shown.iter_mut().find(|shown| {
            shown
                .marks
                .as_ref()
                .is_some_and(|marks| marks.asked == Some(token))
        }) else {
            return Vec::new();
        };
        if let Some(marks) = shown.marks.as_mut() {
            marks.asked = None;
        }
        shown.pixels = None;
        match rendered {
            Rendered::Raster(raster) => {
                shown.pixels = Some((Arc::new(PagePixels::new(raster)), (0.0, 0.0)));
                vec![damage(viewport)]
            }
            Rendered::Presented => {
                self.presents = true;
                Vec::new()
            }
            Rendered::Listed => vec![damage(viewport)],
            Rendered::Failed(reason) => {
                let page = shown.page;
                self.document
                    .map(|document| Event::Reported {
                        document,
                        page: Some(page),
                        notes: vec![reason],
                    })
                    .into_iter()
                    .collect()
            }
        }
    }

    /// The pixels of the pages on the screen, lent.
    pub(super) fn frame(&self) -> Answer<'_> {
        if self.presents || self.document.is_none() {
            return Answer::None;
        }
        Answer::Frame(
            self.shown
                .iter()
                .filter_map(|shown| {
                    let (raster, (right, down)) = shown.pixels.as_ref()?;
                    Some(FrameView {
                        page: shown.page,
                        raster,
                        origin: (shown.origin.0 + right, shown.origin.1 + down),
                    })
                })
                .collect(),
        )
    }

    /// The document they are of.
    pub(super) const fn document(&self) -> Option<DocumentId> {
        self.document
    }

    /// The pages that are on the screen.
    pub(super) fn in_sight(&self) -> Vec<usize> {
        self.shown.iter().map(|shown| shown.page).collect()
    }
}

/// The whole viewport, to be drawn again.
fn damage((width, height): (u32, u32)) -> Event {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a viewport's extent, which an f32 holds exactly for every display there is"
    )]
    let corner = Point::new(width as f32, height as f32);
    Event::Damage(Rect::from_corners(Point::new(0.0, 0.0), corner))
}

#[cfg(test)]
#[path = "pages_tests.rs"]
mod tests;
