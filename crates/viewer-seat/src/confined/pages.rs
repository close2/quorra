//! The pages on the screen as they crossed, and the drawing of those that crossed as marks.
//!
//! A page crosses as pixels or as marks, whichever is the smaller (ADR 0607). The pixels are held here
//! and lent. The marks become a [`RenderRequest`] under a token of the seat's own (ADR 10460), so that a
//! window draws them as it draws every page, and what it hands back is held here as the pixels are: a
//! viewer in the window's own process does no other.

use std::sync::Arc;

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

/// Which part of its page a picture is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PagePart {
    /// The picture's first column and row on the page, in the page's pixels.
    pub corner: (u32, u32),
    /// How wide and how high the page is where the picture is a part of it.
    pub page: (u32, u32),
}

/// A picture of a page that the window did not draw and has not been told of before.
#[derive(Debug, Clone, Copy)]
pub struct Arrived<'a> {
    /// Of which document.
    pub document: DocumentId,
    /// Of which page.
    pub page: usize,
    /// The pixels.
    pub raster: &'a PagePixels,
    /// Which part of the page they are, where they are not the whole.
    pub part: Option<PagePart>,
    /// What [`RenderRequest::ink`] would say of a page the window draws.
    pub ink: u64,
}

/// The pixels of a page.
#[derive(Debug)]
struct Pixels {
    raster: Arc<PagePixels>,
    /// Which part of the page they are: a page past what a raster may hold crosses as the part the
    /// viewport shows ([`Payload::Window`]).
    part: Option<PagePart>,
    /// Whether the window has still to be told that they came.
    is_news: bool,
}

/// One page on the screen.
#[derive(Debug)]
struct Shown {
    page: usize,
    /// Where the page's corner is in the viewport.
    origin: (f32, f32),
    /// The pixels. While marks are being drawn these are the ones of before.
    pixels: Option<Pixels>,
    /// The marks, where the page crossed as those.
    marks: Option<Marks>,
    /// The ink they were made under.
    ink: u64,
}

/// An ink as the worker counts them, and the number it has here ([`RenderRequest::ink`]).
#[derive(Debug)]
struct Ink {
    document: DocumentId,
    of_the_worker: u64,
    number: u64,
}

/// How many inks are remembered: a document is at the newest, or a person looks at an older state of it.
const INKS: usize = 16;

/// The pages on the screen.
#[derive(Debug, Default)]
pub(super) struct Pages {
    /// Of which document, where one is in front.
    document: Option<DocumentId>,
    shown: Vec<Shown>,
    /// What the requests and the inks are numbered by, so that no two documents of a window give one
    /// number to two things it draws.
    count: Count,
    /// The newest inks, the newest last.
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
                let request =
                    self.request((document, one.page, one.ink), &marks.list, marks.target);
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
                ink,
            } = framed;
            let ink = self.ink_of(document, ink);
            let old = before
                .iter()
                .position(|shown| shown.page == page)
                .map(|at| before.swap_remove(at));
            let came = |raster: Arc<PagePixels>, part| {
                let known = old.as_ref().and_then(|old| old.pixels.as_ref());
                let is_news = known.is_none_or(|known| {
                    known.is_news || !Arc::ptr_eq(&known.raster, &raster) || known.part != part
                });
                Some(Pixels {
                    raster,
                    part,
                    is_news,
                })
            };
            let (pixels, marks) = match payload {
                Payload::Raster(raster) => (came(raster, None), None),
                Payload::Window {
                    target,
                    corner,
                    raster,
                } => {
                    let page = (target.width, target.height);
                    (came(raster, Some(PagePart { corner, page })), None)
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
                            let request = self.request((document, page, ink), &list, target);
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
                ink,
            });
        }
        requests
    }

    /// The request for a page drawn from `list`, under the ink this side knows it by.
    fn request(
        &self,
        (document, page, ink): (DocumentId, usize, u64),
        list: &Arc<DisplayList>,
        target: TargetSpec,
    ) -> RenderRequest {
        RenderRequest {
            token: RenderToken::of_the_host(self.count.next()),
            document,
            page,
            list: Arc::clone(list),
            target,
            ink,
            // The worker reads a page once and whole.
            first_look: false,
        }
    }

    /// The number here of the ink the worker calls `of_the_worker`: the one it has, or one of its own.
    fn ink_of(&mut self, document: DocumentId, of_the_worker: u64) -> u64 {
        let known = self
            .inks
            .iter()
            .find(|ink| ink.document == document && ink.of_the_worker == of_the_worker);
        if let Some(ink) = known {
            return ink.number;
        }
        let number = self.count.next();
        if self.inks.len() >= INKS {
            self.inks.remove(0);
        }
        self.inks.push(Ink {
            document,
            of_the_worker,
            number,
        });
        number
    }

    /// Another worker has the document, and counts its inks anew.
    pub(super) fn counts_anew(&mut self) {
        self.inks.clear();
    }

    /// Every picture the window did not draw and has not been told of.
    pub(super) fn arrived(&mut self) -> Vec<Arrived<'_>> {
        let Some(document) = self.document else {
            return Vec::new();
        };
        self.shown
            .iter_mut()
            .filter_map(|shown| {
                let pixels = shown.pixels.as_mut()?;
                std::mem::take(&mut pixels.is_news).then_some(Arrived {
                    document,
                    page: shown.page,
                    raster: &pixels.raster,
                    part: pixels.part,
                    ink: shown.ink,
                })
            })
            .collect()
    }

    /// Which part of `page` its pixels are, where they are not the whole.
    pub(super) fn part_of(&self, page: usize) -> Option<PagePart> {
        let shown = self.shown.iter().find(|shown| shown.page == page)?;
        shown.pixels.as_ref()?.part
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
                shown.pixels = Some(Pixels {
                    raster: Arc::new(PagePixels::new(raster)),
                    part: None,
                    is_news: false,
                });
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
                    let pixels = shown.pixels.as_ref()?;
                    let (right, down) = pixels.part.map_or_default(|part| part.corner);
                    #[expect(
                        clippy::cast_precision_loss,
                        reason = "a corner within a raster's extent, which an f32 holds exactly"
                    )]
                    let origin = (shown.origin.0 + right as f32, shown.origin.1 + down as f32);
                    Some(FrameView {
                        page: shown.page,
                        raster: &pixels.raster,
                        origin,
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
