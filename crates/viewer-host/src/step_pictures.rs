//! A small picture beside each line of *What I Changed*: the place on the page, as it was right after
//! the thing was done (ADR 11535).
//!
//! Every window has the same three things to do. While the list is on the screen it says with
//! [`StepPictures::attend`] which lines a person sees, and again every [`LOOK`] while
//! [`StepPictures::wants_a_look`]; it draws what [`StepPictures::picture`] has for a line in
//! [`WIDE`] by [`HIGH`], and leaves the room empty until there is one. Once the list is not seen any
//! more it says so with [`StepPictures::leave`].
//!
//! **Nothing is drawn before its line is seen, and nothing waits for a picture.** One is drawn at a time,
//! on a thread of its own, and none is begun while the page itself is still being read or before the
//! person has been still for [`STILL`].

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};
use std::time::{Duration, Instant};

use pdf_model::progress::Speculation;
use pdf_render::{Interrupt, Point, Rasterizer as _, Rect, Size, TargetSpec, Transform};
use viewer_core::{DocumentId, Moment, ReadPlace, StepPlace, StepPlaceReader};
use viewer_seat::Seat;

use crate::native_window::NativeWindow;

/// How wide a picture is, in logical pixels.
pub const WIDE: u32 = 72;

/// How high it is.
pub const HIGH: u32 = 48;

/// How often a window looks while a picture is wanted.
pub const LOOK: Duration = Duration::from_millis(100);

/// How long nothing was done and nothing scrolled before a picture is begun.
pub const STILL: Duration = Duration::from_millis(150);

/// The most bytes the pictures of one document hold: 303 of them where a logical pixel is one of the
/// screen's, 75 where it is four, 33 at the largest they are drawn at.
pub const MOST_BYTES: usize = 4 << 20;

/// The most pixels of the screen a logical one is drawn with. A screen that has more is given these,
/// larger.
const MOST_SCALE: f32 = 3.0;

/// How large the page is drawn: at half its size a line of text is still one, and a picture holds two
/// inches of it.
const OF_THE_PAGE: f32 = 0.5;

/// How much of the page, in its own units, is seen beside the beginning of a thing larger than its picture.
const BESIDE: f32 = 8.0;

/// The line round a picture, by which a white page ends on a white panel and on a black one.
const EDGE: [u8; 4] = [0x80, 0x80, 0x80, 0xFF];

/// A picture's pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Small {
    /// How many across.
    pub width: u32,
    /// How many down.
    pub height: u32,
    /// Red, green, blue and alpha, from the top left; no pixel is transparent. Shared, so that a window
    /// that draws its own lists copies none of it for a frame.
    pub rgba: Arc<Vec<u8>>,
}

/// What was drawn for a line, or that nothing can be.
#[derive(Debug)]
struct Held {
    /// The act that made the line: another one at the same moment is another line.
    made: u64,
    /// Nothing where the place cannot be drawn, which is not tried again.
    picture: Option<Small>,
    /// The document has gone on with the line since: it is shown until another one is drawn.
    stale: bool,
    /// When it was last seen, by [`StepPictures::seen`]'s count.
    seen: u64,
}

/// The one being drawn. Dropped, it is told to stop.
#[derive(Debug)]
struct Drawing {
    at: Moment,
    made: u64,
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

/// The pictures of one document in one window. See the [module](self).
#[derive(Debug, Default)]
pub struct StepPictures {
    document: Option<DocumentId>,
    /// [`Seat::past_count`] as the lines were read.
    past: u64,
    /// The act that made each line that has a place.
    lines: BTreeMap<Moment, u64>,
    /// The line the document stands at: what the document does to itself later goes with it.
    here: Option<Moment>,
    held: BTreeMap<Moment, Held>,
    drawing: Option<Drawing>,
    /// The lines in sight, from the top.
    in_sight: Vec<Moment>,
    /// How many pixels of the screen a logical one has.
    scale: f32,
    /// Since when nothing was done and nothing scrolled.
    still: Option<Instant>,
    /// A line in sight has neither a picture nor a reason to have none.
    wanted: bool,
    /// How often the lines in sight were another's.
    seen: u64,
}

impl Small {
    /// The picture as a page's own miniature is one.
    #[must_use]
    pub fn image(&self) -> pdf_render::Image {
        pdf_render::Image {
            width: self.width,
            height: self.height,
            data: Arc::clone(&self.rgba),
            layout: pdf_render::SampleLayout::Rgba,
            interpolate: true,
            sample_alpha: pdf_render::SampleAlpha::Opacity,
        }
    }
}

impl StepPictures {
    /// Brings the pictures up to the list and to the lines of it `in_sight`, from the top, on a screen
    /// that has `scale` pixels to a logical one. `busy` is a window that still waits for its page, for
    /// which nothing is begun.
    ///
    /// Whether a window is to draw its lines again.
    pub fn attend(
        &mut self,
        viewer: &mut Seat,
        document: DocumentId,
        in_sight: Vec<Moment>,
        scale: f32,
        busy: bool,
    ) -> bool {
        // not a repair: a window that is not on a screen yet has no scale to say.
        let scale = if scale.is_finite() {
            scale.clamp(1.0, MOST_SCALE)
        } else {
            1.0
        };
        if self.document != Some(document) || self.scale.to_bits() != scale.to_bits() {
            *self = Self {
                document: Some(document),
                scale,
                ..Self::default()
            };
        }
        let mut changed = self.follow(viewer, document);
        if self.in_sight != in_sight {
            self.in_sight = in_sight;
            self.still = Some(Instant::now());
        }
        changed |= self.take_in();
        self.seen = self.seen.saturating_add(1);
        for at in &self.in_sight {
            if let Some(held) = self.held.get_mut(at) {
                held.seen = self.seen;
            }
        }
        let next = self.next();
        self.wanted = next.is_some();
        let still = self.still.is_none_or(|since| since.elapsed() >= STILL);
        if let Some(next) = next
            && self.drawing.is_none()
            && still
            && !busy
        {
            changed |= self.begin(viewer, document, next);
        }
        changed
    }

    /// Whether the window is to look again after [`LOOK`], though nothing else happens.
    #[must_use]
    pub const fn wants_a_look(&self) -> bool {
        self.wanted || self.drawing.is_some()
    }

    /// The list is not on the screen any more: what is being drawn stops, and what was drawn stays.
    pub fn leave(&mut self) {
        self.drawing = None;
        self.wanted = false;
        self.in_sight.clear();
    }

    /// The picture of the line named `at`, where there is one by now.
    #[must_use]
    pub fn picture(&self, at: Moment) -> Option<&Small> {
        self.held.get(&at)?.picture.as_ref()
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

    /// The lines as they are now, and of the pictures only those that are still of one.
    fn follow(&mut self, viewer: &Seat, document: DocumentId) -> bool {
        let past = viewer.past_count(document);
        if past == self.past {
            return false;
        }
        self.past = past;
        self.still = Some(Instant::now());
        let entries = viewer.past(document);
        let here = entries
            .iter()
            .find(|entry| !entry.taken_back)
            .map(|entry| entry.at);
        self.lines = entries
            .iter()
            .filter(|entry| !entry.page_gone && !entry.step.pages.is_empty())
            .map(|entry| (entry.at, entry.made))
            .collect();
        // A script may have gone on with what the newest line had done.
        for at in self.here.into_iter().chain(here) {
            if let Some(held) = self.held.get_mut(&at) {
                held.stale = true;
            }
            if self
                .drawing
                .as_ref()
                .is_some_and(|drawing| drawing.at == at)
            {
                self.drawing = None;
            }
        }
        self.here = here;
        let lines = &self.lines;
        self.held
            .retain(|at, held| lines.get(at) == Some(&held.made));
        true
    }

    /// The first line in sight that has nothing yet, among as many as there is room for.
    fn next(&self) -> Option<(Moment, u64)> {
        self.in_sight
            .iter()
            .take(MOST_BYTES.checked_div(bytes_of(self.scale)).unwrap_or(0))
            .filter_map(|at| Some((*at, *self.lines.get(at)?)))
            .find(|(at, _)| self.held.get(at).is_none_or(|held| held.stale))
    }

    /// What was drawn since the last look.
    fn take_in(&mut self) -> bool {
        let Some(drawing) = &self.drawing else {
            return false;
        };
        let picture = match drawing.arrives.try_recv() {
            Ok(picture) => picture,
            Err(TryRecvError::Empty) => return false,
            // Its thread ended without a word, which a page this program cannot draw may do to it.
            Err(TryRecvError::Disconnected) => None,
        };
        let (at, made) = (drawing.at, drawing.made);
        self.drawing = None;
        self.keep(at, made, picture);
        true
    }

    /// Keeps a picture, and lets those go that were not seen for longest.
    fn keep(&mut self, at: Moment, made: u64, picture: Option<Small>) {
        self.held.insert(
            at,
            Held {
                made,
                picture,
                stale: false,
                seen: self.seen,
            },
        );
        while self.bytes() > MOST_BYTES {
            let oldest = self
                .held
                .iter()
                .filter(|(of, held)| **of != at && held.picture.is_some())
                .min_by_key(|(_, held)| held.seen)
                .map(|(of, _)| *of);
            let Some(oldest) = oldest else {
                return;
            };
            self.held.remove(&oldest);
        }
    }

    /// Has the place of a line drawn. Whether it is known by that already that it has none.
    fn begin(
        &mut self,
        viewer: &mut Seat,
        document: DocumentId,
        (at, made): (Moment, u64),
    ) -> bool {
        let StepPlace::At(reader) = viewer.step_place(document, at) else {
            self.keep(at, made, None);
            return true;
        };
        let (sends, arrives) = sync_channel(1);
        let (stop, interrupt) = (reader.stop(), Interrupt::new());
        let (raised, scale) = (interrupt.clone(), self.scale);
        let begun = std::thread::Builder::new()
            .name("step picture".to_owned())
            .spawn(move || {
                let picture = drawn(&reader, raised, |place| target_of(place, scale));
                // A window that has gone meanwhile hears nothing, and there is nobody to tell.
                let _ = sends.send(picture);
            });
        match begun {
            Ok(_) => {
                self.drawing = Some(Drawing {
                    at,
                    made,
                    stop,
                    interrupt,
                    arrives,
                });
                false
            }
            Err(error) => {
                crate::say!("note: no picture beside what was changed: {error}");
                self.keep(at, made, None);
                true
            }
        }
    }
}

/// [`StepPictures::attend`] in a window that holds its viewer, of whose document in front the list shows
/// `in_sight`.
pub fn attend_in<W: NativeWindow + ?Sized>(
    window: &mut W,
    in_sight: Vec<Moment>,
    scale: f32,
) -> bool {
    let state = window.state_mut();
    if state.waits_for_its_document() || !state.presented {
        return false;
    }
    let document = state.documents.focused();
    let busy = state.still_waits() || state.viewer.awaits_a_read();
    let steps = &mut state.showing.steps;
    steps.attend(&mut state.viewer, document, in_sight, scale, busy)
}

/// The bytes of one picture.
fn bytes_of(scale: f32) -> usize {
    let (width, height) = extent(scale);
    usize::try_from(u64::from(width).saturating_mul(u64::from(height)))
        .unwrap_or(usize::MAX)
        .saturating_mul(4)
}

/// A picture's pixels across and down.
fn extent(scale: f32) -> (u32, u32) {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "at most three times 72 pixels, and never less than none"
    )]
    let pixels = |logical: u32| (logical as f32 * scale).round().max(1.0) as u32;
    (pixels(WIDE), pixels(HIGH))
}

/// The page `reader` reads, as much of it as `part` says, drawn with a line round it, or nothing where it was
/// stopped or cannot be drawn.
pub(crate) fn drawn(
    reader: &StepPlaceReader,
    interrupt: Interrupt,
    part: impl FnOnce(&ReadPlace) -> Option<TargetSpec>,
) -> Option<Small> {
    let place = reader.read()?;
    let target = part(&place)?;
    raster(&place.list, target, interrupt)
}

/// `list` drawn on `target` with a line round it, or nothing where it was stopped or cannot be drawn.
pub(crate) fn raster(
    list: &pdf_render::DisplayList,
    target: TargetSpec,
    interrupt: Interrupt,
) -> Option<Small> {
    // not a repair: what cannot be drawn this small is said by the page itself, and here there is no
    //   picture.
    let mut raster = render_cpu::CpuRasterizer::new()
        .interruptible(interrupt)
        .rasterize(list, target)
        .ok()?;
    edge(&mut raster.data, raster.width, raster.height);
    Some(Small {
        width: raster.width,
        height: raster.height,
        rgba: Arc::new(raster.data),
    })
}

/// The part of the page a picture shows: the thing in its middle, or its beginning at the top left where it
/// is larger, moved in from the page's edge; and the whole page where that is smaller or only the page is
/// known.
fn target_of(place: &ReadPlace, scale: f32) -> Option<TargetSpec> {
    let Size { width, height } = place.list.page_size;
    if !(width > 0.0 && height > 0.0 && width.is_finite() && height.is_finite()) {
        return None;
    }
    let (across, down) = extent(scale);
    #[expect(clippy::cast_precision_loss, reason = "at most 216 pixels")]
    let (wide, high) = (across as f32, down as f32);
    let whole = (wide / width).min(high / height);
    let (zoom, at) = match place.at {
        Some(at) => ((OF_THE_PAGE * scale).max(whole), at),
        None => (
            whole,
            Rect::from_corners(Point::new(0.0, 0.0), Point::new(width, height)),
        ),
    };
    // Where `seen` of the page's own length begins, for a thing from `from` to `to` one way. Where the
    // picture is larger than the page that way, the page stands at its middle.
    let begins = |from: f32, to: f32, seen: f32, page: f32| {
        if seen >= page {
            (page - seen) / 2.0
        } else if to - from > seen - 2.0 * BESIDE {
            (from - BESIDE).clamp(0.0, page - seen)
        } else {
            (from.midpoint(to) - seen / 2.0).clamp(0.0, page - seen)
        }
    };
    let left = begins(at.min.x, at.max.x, wide / zoom, width);
    // The page's lengths go up, and a thing begins at its top.
    let seen = high / zoom;
    let bottom = height - seen - begins(height - at.max.y, height - at.min.y, seen, height);
    // A display list has its origin at the bottom left and a raster at the top left.
    let transform = Transform::new(
        zoom,
        0.0,
        0.0,
        -zoom,
        -left * zoom,
        (bottom + high / zoom) * zoom,
    );
    Some(TargetSpec {
        width: across,
        height: down,
        transform,
    })
}

/// Draws the line round the picture.
fn edge(rgba: &mut [u8], width: u32, height: u32) {
    let pixels = rgba.as_chunks_mut::<4>().0;
    for ((x, y), pixel) in (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .zip(pixels)
    {
        let outermost =
            x == 0 || y == 0 || x.saturating_add(1) == width || y.saturating_add(1) == height;
        if outermost {
            *pixel = EDGE;
        }
    }
}

#[cfg(test)]
mod tests;
