//! A small picture of every page a person sees in the list of pages or in its grid (ADR 11747).
//!
//! Every window has the same things to do, as with [`crate::step_pictures`]. While the list or the grid is on
//! the screen it says with [`attend_in`] which pages a person sees and how large they are shown, and again every
//! [`LOOK`] while [`PagePictures::wants_a_look`]; it draws what [`PagePictures::picture`] has, and until then the thumbnail
//! the file holds for the page (ISO 32000-2 §12.3.4) or an empty sheet. Once neither is seen it says so with
//! [`PagePictures::leave`].
//!
//! **No page is read before it is seen**, and none while the page a person reads is still on its way: what a
//! list of pages costs is what stands in it on the screen, in a document of five pages and of five thousand.
//! The picture is this program's own drawing of the page as it is now, so that it shows what a person did to it,
//! which the thumbnail in the file does not.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};
use std::time::{Duration, Instant};

use pdf_model::progress::Speculation;
use pdf_render::{Interrupt, Size, TargetSpec, Transform};
use viewer_core::{DocumentId, PagesReader};
use viewer_seat::Seat;

use crate::native_window::NativeWindow;
use crate::step_pictures::{Small, raster};

/// How often a window looks while a picture is wanted.
pub const LOOK: Duration = Duration::from_millis(60);

/// How long nothing was done and nothing scrolled before a picture is begun.
const STILL: Duration = Duration::from_millis(120);

/// The most bytes the pictures of one document hold: six hundred pages at the size they have in the list, and
/// never fewer than are in sight.
pub const MOST_BYTES: usize = 32 << 20;

/// The most pixels of the screen a logical one is drawn with.
const MOST_SCALE: f32 = 3.0;

/// How many pages are drawn at once.
///
/// A page read takes the memory of a page read, and a person waits for the one in front more than for these.
const AT_ONCE: usize = 2;

/// A picture that was drawn, or that there can be none.
#[derive(Debug)]
struct Held {
    /// Nothing where the page cannot be drawn, which is not tried again until the document is another.
    picture: Option<Small>,
    /// The longer side it was drawn for, in pixels.
    side: u32,
    /// The document has gone on since: it is shown until another one is drawn.
    stale: bool,
    /// When it was last seen, by [`PagePictures::seen`]'s count.
    seen: u64,
}

/// One being drawn. Dropped, it is told to stop.
#[derive(Debug)]
struct Drawing {
    page: usize,
    side: u32,
    stop: Speculation,
    interrupt: Interrupt,
    arrives: Receiver<Option<Small>>,
}

impl Drop for Drawing {
    fn drop(&mut self) {
        self.stop.cancel();
        self.interrupt.raise();
    }
}

/// The pictures of one document's pages in one window. See the [module](self).
#[derive(Debug, Default)]
pub struct PagePictures {
    document: Option<DocumentId>,
    /// Reads the document as it was when this was asked for.
    reader: Option<PagesReader>,
    /// [`Seat::past_count`] then.
    past: u64,
    held: BTreeMap<usize, Held>,
    drawing: Vec<Drawing>,
    in_sight: Range<usize>,
    /// The longer side of a picture, in pixels.
    side: u32,
    still: Option<Instant>,
    wanted: bool,
    seen: u64,
}

impl PagePictures {
    /// Brings the pictures up to the pages `in_sight`, shown `side` logical pixels large on a screen that has
    /// `scale` pixels to one. `busy` is a window that still waits for its page, for which nothing is begun.
    ///
    /// The pages that have another picture than at the last look, or none where there was one.
    pub fn attend(
        &mut self,
        viewer: &mut Seat,
        document: DocumentId,
        in_sight: Range<usize>,
        side: f32,
        scale: f32,
        busy: bool,
    ) -> Vec<usize> {
        // not a repair: a window that is not on a screen yet has no scale to say.
        let scale = if scale.is_finite() {
            scale.clamp(1.0, MOST_SCALE)
        } else {
            1.0
        };
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a few hundred logical pixels at three times their size at most"
        )]
        let side = (side.clamp(1.0, 4096.0) * scale).round() as u32;
        self.follow(viewer, document);
        if self.side != side || self.in_sight != in_sight {
            self.side = side;
            self.in_sight = in_sight;
            self.still = Some(Instant::now());
            // What nobody sees any more is not waited for.
            let seen = &self.in_sight;
            self.drawing
                .retain(|drawing| drawing.side == side && seen.contains(&drawing.page));
        }
        let changed = self.take_in();
        self.seen = self.seen.saturating_add(1);
        for (_, held) in self.held.range_mut(self.in_sight.clone()) {
            held.seen = self.seen;
        }
        if busy {
            // The page a person waits for has the machine to itself.
            self.drawing.clear();
        }
        let still = self.still.is_none_or(|since| since.elapsed() >= STILL);
        self.wanted = self.next().is_some();
        while still && !busy && self.drawing.len() < AT_ONCE {
            let Some(page) = self.next() else { break };
            if !self.begin(viewer, document, page) {
                break;
            }
        }
        changed
    }

    /// Whether the window is to look again after [`LOOK`], though nothing else happens.
    #[must_use]
    pub const fn wants_a_look(&self) -> bool {
        self.wanted || !self.drawing.is_empty()
    }

    /// Neither the list nor the grid is on the screen any more: what is being drawn stops, and what was drawn
    /// stays.
    pub fn leave(&mut self) {
        self.drawing.clear();
        self.wanted = false;
        self.in_sight = 0..0;
    }

    /// The picture of page `page`, where there is one by now.
    #[must_use]
    pub fn picture(&self, page: usize) -> Option<&Small> {
        self.held.get(&page)?.picture.as_ref()
    }

    /// The bytes held.
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.held
            .values()
            .filter_map(|held| held.picture.as_ref())
            .map(|picture| picture.rgba.len())
            .sum()
    }

    /// Every page went where `went` says, or went away: its picture goes with it, and is shown there until
    /// another one is drawn.
    pub fn rearranged(&mut self, document: DocumentId, went: &[Option<usize>]) {
        if self.document != Some(document) {
            return;
        }
        self.drawing.clear();
        self.held = std::mem::take(&mut self.held)
            .into_iter()
            .filter_map(|(page, held)| Some(((*went.get(page)?)?, held)))
            .collect();
    }

    /// Something was done to the document since the last look: what was drawn is shown until it is drawn
    /// again.
    fn follow(&mut self, viewer: &Seat, document: DocumentId) {
        if self.document != Some(document) {
            // One document's at a time, so that what a window holds does not grow with its tabs.
            *self = Self {
                document: Some(document),
                past: viewer.past_count(document),
                side: self.side,
                in_sight: self.in_sight.clone(),
                ..Self::default()
            };
            self.still = Some(Instant::now());
            return;
        }
        let past = viewer.past_count(document);
        if past != self.past {
            self.past = past;
            self.another();
        }
    }

    /// What is drawn on the pages is another than it was: a picture is shown until it is drawn again.
    pub fn another(&mut self) {
        self.reader = None;
        self.drawing.clear();
        self.still = Some(Instant::now());
        for held in self.held.values_mut() {
            held.stale = true;
        }
    }

    /// The first page in sight that has no picture of its size yet and is not being drawn.
    fn next(&self) -> Option<usize> {
        self.in_sight.clone().find(|page| {
            // Up to twice as large as it is shown a picture does, so that going back from the grid to the list
            // draws nothing.
            let fits = self.side..=self.side.saturating_mul(2);
            let has = self.held.get(page).is_some_and(|held| {
                !held.stale && (held.picture.is_none() || fits.contains(&held.side))
            });
            !has && !self.drawing.iter().any(|drawing| drawing.page == *page)
        })
    }

    /// What was drawn since the last look.
    fn take_in(&mut self) -> Vec<usize> {
        let mut arrived = Vec::new();
        self.drawing.retain(|drawing| {
            let picture = match drawing.arrives.try_recv() {
                Ok(picture) => picture,
                Err(TryRecvError::Empty) => return true,
                // Its thread ended without a word, which a page this program cannot draw may do to it.
                Err(TryRecvError::Disconnected) => None,
            };
            arrived.push((drawing.page, drawing.side, picture));
            false
        });
        let pages = arrived.iter().map(|(page, _, _)| *page).collect();
        for (page, side, picture) in arrived {
            self.keep(page, side, picture);
        }
        pages
    }

    /// Keeps a picture, and lets those go that were not seen for longest.
    fn keep(&mut self, page: usize, side: u32, picture: Option<Small>) {
        self.held.insert(
            page,
            Held {
                picture,
                side,
                stale: false,
                seen: self.seen,
            },
        );
        while self.bytes() > MOST_BYTES {
            let oldest = self
                .held
                .iter()
                .filter(|(of, held)| {
                    held.picture.is_some() && !self.in_sight.contains(of) && **of != page
                })
                .min_by_key(|(_, held)| held.seen)
                .map(|(of, _)| *of);
            let Some(oldest) = oldest else { return };
            self.held.remove(&oldest);
        }
    }

    /// Has a page drawn. Whether a thread does it.
    fn begin(&mut self, viewer: &mut Seat, document: DocumentId, page: usize) -> bool {
        if self.reader.is_none() {
            self.reader = viewer.pages_reader(document);
        }
        let Some(reader) = self.reader.as_ref().map(PagesReader::again) else {
            return false;
        };
        let (sends, arrives) = sync_channel(1);
        let (stop, interrupt) = (reader.stop(), Interrupt::new());
        let (raised, side) = (interrupt.clone(), self.side);
        let begun = std::thread::Builder::new()
            .name("page picture".to_owned())
            .spawn(move || {
                let picture = reader.read(page).and_then(|read| {
                    let target = whole(read.list.page_size, side)?;
                    raster(&read.list, target, raised)
                });
                // A window that has gone meanwhile hears nothing, and there is nobody to tell.
                let _ = sends.send(picture);
            });
        match begun {
            Ok(_) => {
                self.drawing.push(Drawing {
                    page,
                    side,
                    stop,
                    interrupt,
                    arrives,
                });
                true
            }
            Err(error) => {
                crate::say!("note: no small picture of a page: {error}");
                self.keep(page, side, None);
                false
            }
        }
    }
}

/// [`PagePictures::attend`] in a window that holds its viewer, whose list or grid of pages shows `in_sight`,
/// each `side` logical pixels large. Nothing is begun before the first page is on the screen.
pub fn attend_in<W: NativeWindow + ?Sized>(
    window: &mut W,
    in_sight: Range<usize>,
    side: f32,
    scale: f32,
) -> Vec<usize> {
    let state = window.state_mut();
    if state.waits_for_its_document() || !state.presented {
        return Vec::new();
    }
    let document = state.documents.focused();
    let busy = state.still_waits() || state.viewer.awaits_a_read();
    let pictures = &mut state.page_pictures;
    pictures.attend(&mut state.viewer, document, in_sight, side, scale, busy)
}

/// The whole of a page of this size in a picture whose longer side is `side` pixels.
fn whole(page: Size, side: u32) -> Option<TargetSpec> {
    let Size { width, height } = page;
    if !(width > 0.0 && height > 0.0 && width.is_finite() && height.is_finite()) {
        return None;
    }
    #[expect(clippy::cast_precision_loss, reason = "a few hundred pixels")]
    let zoom = side as f32 / width.max(height);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "at most `side`, and never less than one"
    )]
    let pixels = |length: f32| (length * zoom).round().max(1.0) as u32;
    Some(TargetSpec {
        width: pixels(width),
        height: pixels(height),
        // A display list has its origin at the bottom left and a raster at the top left.
        transform: Transform::new(zoom, 0.0, 0.0, -zoom, 0.0, height * zoom),
    })
}

#[cfg(test)]
mod tests;
