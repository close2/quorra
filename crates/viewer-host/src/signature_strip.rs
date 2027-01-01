//! The strip beside the page: who really signed, what only looks signed, and what was changed after
//! somebody signed (ADRs 11102, 11105 to 11107, 11427 and 11463).
//!
//! A page is a picture its producer drew, and can draw a signature, a tick and a seal. The strip is a
//! part of the window between the page and its scroll bar, where no page can draw. Each signature has a
//! plate there with the name of its certificate, tied by a line over the page's edge to a frame round
//! its box; what only looks like a signature has a dashed one that says so, and what was changed since has
//! a flag. ISO 32000-2 §12.7.5.5 has
//! nothing of it stand in the field:
//!
//! > A PDF processor shall not incorporate the validation status of a signature (e.g. a checkmark for passed or an X for failed) into the appearance of the signature field.
//!
//! **A window holds no opinion about any of it.** Where the marks are is `viewer-core`'s
//! ([`viewer_seat::Seat::signature_marks`]); what stands in the strip, where, in which words and
//! colours is decided here; a window draws [`Shown`] and [`Over`] and tells which plate was pressed.
//! It is not printed, copied or exported: only a window draws it.

use crate::signed_changes::Compared;
use viewer_core::{LooksSigned, Marked, PlaceInTheFile, SignatureMark, SignedBy, Word};
use viewer_seat::Seat;

use crate::message_line::{signed, told};

pub mod card;
mod edge;
mod flags;
mod in_a_window;
mod layout;
mod leader;
pub mod shapes;
#[cfg(test)]
mod tests;

pub use in_a_window::{
    AS_IT_IS, Look, asked, card_follows, clicked, named, pressed, turned, what_is_seen,
};
pub(crate) use in_a_window::{follow, traced};
pub use layout::{NARROW, ROOM_FOR_WORDS, WIDE};
pub use shapes::Shape;

/// What a screen reader calls the strip.
pub const NAME: &str = "Signatures on this document, and what was changed after them";

/// Why the strip's commands do nothing in a window that is not told how signatures stand.
pub const NOT_IN_THIS_WINDOW: &str =
    "This window is not told how the signatures of a document stand.";

/// Said when the layer is turned off.
pub const TURNED_OFF: &str =
    "The signature layer is off. The line above the page still tells what matters.";

/// Said when the layer is turned on: a window shows the last thing that was said, which was that it is off.
pub const TURNED_ON: &str = "The signature layer is on.";

/// Said when the layer is turned on and the document has nothing for it.
pub const NOTHING_TO_SHOW: &str =
    "The signature layer is on. Nothing in this document is signed or looks signed.";

/// How far outside a signature's box its frame runs, in logical pixels: the box stays as it was drawn.
const OUTSIDE: f32 = 3.0;
/// How thick a frame and its leader are at every zoom, in logical pixels.
const THICK: f32 = 2.0;
/// How thick the frame round the page of an earlier version is, in logical pixels.
const VERSION_THICK: f32 = 4.0;
/// Its colour: no [`Tone`]'s, for it says which version one looks at and nothing of how it stands. It
/// stands out from paper by more than six to one.
const VERSION_COLOUR: [u8; 3] = [0x7a, 0x3f, 0xb0];
/// How dark the page is but for the signature whose card is open, of 255.
const SHADE: u8 = 120;

/// What a plate is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Of {
    /// The signature at this place, as [`viewer_core::Command::OpenSignedRevision`] counts them.
    Signature(usize),
    /// What only looks signed, by its place among those of the document.
    LooksSigned(usize),
    /// One change after a signature, by the number it has while the document is open.
    Change(usize),
    /// Several changes that stand too near each other, or on a page that is not on the screen, by the
    /// number of the first of them.
    Gathered(usize),
    /// The changes nobody is warned of.
    Quiet,
    /// That the changes cannot be shown at their places now.
    Hidden,
    /// Those there is no room for: a press shows them in place of the ones before.
    More,
}

impl Of {
    /// Whether it is a flag, which a window draws with another edge than a signature's plate.
    #[must_use]
    pub const fn is_a_flag(self) -> bool {
        matches!(
            self,
            Self::Change(_) | Self::Gathered(_) | Self::Quiet | Self::Hidden
        )
    }
}

/// A frame round a place of the page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// Its corners in device pixels of the viewport.
    pub quad: [f32; 8],
    /// Whether it is dashed: no signature is there, or nobody can see what is.
    pub dashed: bool,
}

/// Which colours a mark is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// A signature that holds.
    Good,
    /// Something to look at before relying on it.
    Look,
    /// A signature not to rely on.
    Bad,
    /// Something to know of, and no warning.
    Told,
    /// No word for or against.
    Quiet,
}

impl Tone {
    /// The red, green and blue of a mark over a page and in the strip of a light window, or in the strip
    /// of a `dark` one. Each stands out from its ground by three to one at least (WCAG 2.2, success
    /// criterion 1.4.11); no meaning is told by the colour alone, since every kind has a shape too.
    #[must_use]
    pub const fn colour(self, dark: bool) -> [u8; 3] {
        match (self, dark) {
            (Self::Good, false) => [0x1b, 0x6e, 0x3c],
            (Self::Good, true) => [0x6f, 0xcf, 0x8e],
            (Self::Look, false) => [0xa3, 0x5a, 0x00],
            (Self::Look, true) => [0xf0, 0xb0, 0x4c],
            (Self::Bad, false) => [0xb3, 0x26, 0x1e],
            (Self::Bad, true) => [0xff, 0x8a, 0x80],
            (Self::Told, false) => [0x1f, 0x5f, 0xa8],
            (Self::Told, true) => [0x8a, 0xbd, 0xf5],
            (Self::Quiet, false) => [0x5a, 0x62, 0x6c],
            (Self::Quiet, true) => [0xb4, 0xbc, 0xc6],
        }
    }
}

/// One plate, in the strip's own coordinates: logical pixels from the top of the page's area.
#[derive(Debug, Clone, PartialEq)]
pub struct Plate {
    /// What it is of.
    pub of: Of,
    /// Its top edge.
    pub top: f32,
    /// How tall it is.
    pub height: f32,
    /// The shape that says how it stands.
    pub shape: Shape,
    /// The colours of its shape, frame and leader.
    pub tone: Tone,
    /// Whether its edge is dashed: no signature is there, or nobody can see what is.
    pub dashed: bool,
    /// The upper line, shown where the strip is wide.
    pub heading: String,
    /// The lower line, shown where the strip is wide.
    pub under: String,
    /// The whole of it as sentences: its tip, and what a screen reader says.
    pub sentence: String,
    /// The frames on the page it is tied to; none for a plate at the foot.
    pub frames: Vec<Frame>,
    /// The page it is on, from zero, where that is not in sight.
    pub elsewhere: Option<usize>,
    /// The numbers of the changes it stands for, where it is a flag.
    pub members: Vec<usize>,
}

/// The strip as a window draws it now.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    /// How wide it is, in logical pixels.
    pub width: f32,
    /// Whether there is room for words.
    pub wide: bool,
    /// The plates, from the top: a screen reader's order too.
    pub plates: Vec<Plate>,
}

/// A line over the page, in device pixels of the viewport.
#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    /// Its points.
    pub points: Vec<(f32, f32)>,
    /// Whether the last is joined to the first.
    pub closed: bool,
    /// Whether it is dashed, each dash and gap [`Self::dash`] long.
    pub dashed: bool,
    /// How long a dash is.
    pub dash: f32,
    /// Its colour: a page is light paper whatever the window is.
    pub colour: [u8; 3],
    /// How thick it is.
    pub width: f32,
}

/// What is drawn over the page.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Over {
    /// The frames and leaders.
    pub strokes: Vec<Stroke>,
    /// While a card is open: how dark the page is, of 255, and the place left light.
    pub shade: Option<(u8, Option<[f32; 8]>)>,
}

/// The room a window has.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Room {
    /// The page's area without the strip, in device pixels.
    pub viewport: (u32, u32),
    /// Device pixels in a logical one.
    pub scale: f32,
    /// Whether the window presents full screen, where there is no strip.
    pub presents: bool,
}

/// One mark, with what is said of it.
#[derive(Debug, Clone, PartialEq)]
struct Said {
    of: Of,
    shape: Shape,
    tone: Tone,
    heading: String,
    under: String,
    sentence: String,
    page: Option<usize>,
    quad: Option<[f32; 8]>,
    /// What makes it look signed, where it is no signature.
    looks: Option<LooksSigned>,
    /// The frames round its places.
    frames: Vec<Frame>,
    /// Whether its plate's edge is dashed.
    dashed: bool,
    /// The numbers of the changes it stands for, where it is a flag.
    members: Vec<usize>,
    /// How loud those are.
    grade: Option<pdf_difference::Grade>,
    /// Whether a press on the page at its place opens its card.
    pressed: bool,
}

/// The strip of one window.
#[derive(Debug, Default)]
pub struct Strip {
    /// Whether a person turned the layer off (ADR 11102, point 4: it is on as delivered).
    off: bool,
    /// The document the marks are of.
    document: Option<viewer_core::InFront>,
    /// The marks as they stand now.
    said: Vec<Said>,
    /// What was changed after a signature.
    flags: flags::Flags,
    /// The flags of this frame.
    here: flags::Here,
    /// The frames of the changes nobody is warned of.
    quiet_frames: Vec<Frame>,
    /// The pages in sight of a document that is shown as it once was.
    earlier_pages: Vec<[f32; 8]>,
    /// Which changes each gathered flag stands for, by the first.
    gathered: std::collections::BTreeMap<usize, Vec<usize>>,
    /// How many places that only look signed a screen reader was told of.
    drawn_told: usize,
    /// What a screen reader is to be told.
    news: Option<String>,
    shown: Option<Shown>,
    /// How many of the foot's plates were passed over with *more*.
    passed: usize,
    /// The changed place last gone to by [`Self::next_change`].
    gone_to: Option<Of>,
    /// Whether the key that shows what was signed is held.
    held: bool,
    /// Whether the document is shown as it was signed, in its own place.
    looks: bool,
    scale: f32,
    viewport: (u32, u32),
}

impl Strip {
    /// Whether the layer is on.
    #[must_use]
    pub const fn is_on(&self) -> bool {
        !self.off
    }

    /// The layer turned off, or on again.
    pub fn turn(&mut self) {
        self.off = !self.off;
        self.shown = None;
    }

    /// The strip as it is drawn, or nothing where there is nothing to speak of.
    #[must_use]
    pub const fn shown(&self) -> Option<&Shown> {
        self.shown.as_ref()
    }

    /// How wide the strip is now, in device pixels.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.shown
            .as_ref()
            .map_or(0, |shown| layout::whole(shown.width * self.scale))
    }

    /// The marks of the document in front brought up to what its viewer answers, and laid out in `room`.
    /// Whether anything of it changed.
    ///
    /// Called at every frame of a window: a document with nothing to mark costs a look at two empty
    /// lists, and one whose report is not made yet, nothing.
    pub fn follow(
        &mut self,
        viewer: &mut Seat,
        room: Room,
        compared: Option<Compared<'_>>,
    ) -> bool {
        self.looks = viewer.looks_as_signed();
        self.scale = room.scale;
        self.viewport = room.viewport;
        if self.looks {
            // The strip stands as it is, so that the page stays where it is; its lines lead to nowhere now.
            let pages = pages_on_the_screen(viewer);
            let changed = pages != self.earlier_pages;
            self.earlier_pages = pages;
            return changed;
        }
        let document = viewer.in_front();
        if self.document != document {
            self.document = document;
            self.passed = 0;
            self.gone_to = None;
            self.flags.forget();
            self.gathered.clear();
            self.drawn_told = 0;
            self.news = None;
        }
        let marks = viewer.signature_marks();
        self.said = said(&marks, viewer.signed());
        let news = self.flags.follow(compared, viewer.signed());
        self.here = self.flags.here(viewer);
        self.quiet_frames = self.flags.quiet_frames(viewer);
        let any = !self.said.is_empty()
            || !self.here.foot.is_empty()
            || !self.here.on_the_screen.is_empty();
        let shown = (!self.off && !room.presents && any).then(|| {
            layout::laid_out(&self.said, &self.here, room, self.width(), &mut self.passed)
        });
        for plate in shown.iter().flat_map(|shown| &shown.plates) {
            if let Of::Gathered(first) = plate.of {
                self.gathered.insert(first, plate.members.clone());
            }
        }
        self.hear_of(news, shown.is_some());
        let is_earlier = self
            .document
            .as_ref()
            .is_some_and(|front| viewer.as_it_was(front.document()).is_some());
        let earlier_pages = if is_earlier && !room.presents {
            pages_on_the_screen(viewer)
        } else {
            Vec::new()
        };
        let changed = shown != self.shown || earlier_pages != self.earlier_pages;
        self.earlier_pages = earlier_pages;
        self.shown = shown;
        changed
    }

    /// Keeps what a screen reader is to be told: the changes just found, and each new place that only
    /// looks signed. The signatures themselves are told by the line above the page.
    fn hear_of(&mut self, changes: Option<String>, is_shown: bool) {
        if !is_shown {
            return;
        }
        let drawn: Vec<&str> = self.drawn().collect();
        let count = drawn.len();
        let new = drawn.get(self.drawn_told..).unwrap_or_default().join(" ");
        self.drawn_told = self.drawn_told.max(count);
        let words: Vec<String> = [Some(new).filter(|new| !new.is_empty()), changes]
            .into_iter()
            .flatten()
            .collect();
        if !words.is_empty() {
            self.news = Some(words.join(" "));
        }
    }

    /// What of the strip is new and is to be said to a person who does not see it: each once, and by a
    /// window that says it when nothing else is being said (ADR 11102, point 9).
    pub const fn take_news(&mut self) -> Option<String> {
        self.news.take()
    }

    /// The frames, leaders and the shade over the page, with the card of `open` up.
    #[must_use]
    pub fn over(&self, open: Option<Of>) -> Over {
        let mut over = Over::default();
        let scale = self.scale;
        // Just inside the page's edge, so that it is seen where the page fills the window, too.
        let inside = -VERSION_THICK / 2.0 * scale;
        over.strokes
            .extend(self.earlier_pages.iter().map(|page| Stroke {
                points: corners(layout::outside(*page, inside)),
                closed: true,
                dashed: false,
                dash: 5.0 * scale,
                colour: VERSION_COLOUR,
                width: VERSION_THICK * scale,
            }));
        if self.looks {
            return over;
        }
        #[expect(clippy::cast_precision_loss, reason = "a window's width in pixels")]
        let edge = self.viewport.0 as f32;
        let height = |plate: &Plate| (plate.top + plate.height / 2.0) * scale;
        let plates = || self.shown.iter().flat_map(|shown| &shown.plates);
        for plate in plates() {
            let at = height(plate);
            let stroke = |points: Vec<(f32, f32)>, closed, dashed| Stroke {
                points,
                closed,
                dashed,
                dash: 5.0 * scale,
                colour: plate.tone.colour(false),
                width: THICK * scale,
            };
            for frame in &plate.frames {
                over.strokes
                    .push(stroke(corners(frame.quad), true, frame.dashed));
            }
            // Of several frames the one that is nearest in height has the line.
            let off = |frame: &&Frame| {
                let [_, top, _, bottom] = layout::round(frame.quad);
                (at - at.clamp(top, bottom)).abs()
            };
            let Some(frame) = plate
                .frames
                .iter()
                .min_by(|one, other| off(one).total_cmp(&off(other)))
            else {
                continue;
            };
            let [left, top, right, bottom] = layout::round(frame.quad);
            if right < edge {
                let others: Vec<leader::Other> = plates()
                    .filter(|other| other.of != plate.of)
                    .flat_map(|other| {
                        let plate = height(other);
                        other.frames.iter().map(move |frame| leader::Other {
                            frame: layout::round(frame.quad),
                            plate,
                        })
                    })
                    .collect();
                over.strokes.push(stroke(
                    leader::led([left, top, right, bottom], at, edge, &others, scale),
                    false,
                    frame.dashed,
                ));
            }
        }
        if open == Some(Of::Quiet) {
            over.strokes
                .extend(self.quiet_frames.iter().map(|frame| Stroke {
                    points: corners(layout::outside(frame.quad, OUTSIDE * scale)),
                    closed: true,
                    dashed: frame.dashed,
                    dash: 5.0 * scale,
                    colour: Tone::Quiet.colour(false),
                    width: THICK * scale,
                }));
        }
        if let Some(of) = open {
            over.shade = Some((SHADE, self.frame_of(of)));
        }
        over
    }

    /// The frame round what `of` names, where it is on the screen.
    fn frame_of(&self, of: Of) -> Option<[f32; 8]> {
        let quad = self.place(of)?.1?;
        Some(layout::outside(quad, OUTSIDE * self.scale))
    }

    /// What stands at a point of the page, in device pixels of the viewport: the last drawn where two
    /// overlap, and a signature before a change.
    #[must_use]
    pub fn at(&self, at: (f32, f32)) -> Option<Of> {
        if self.off || self.looks {
            return None;
        }
        self.said
            .iter()
            .rev()
            .chain(self.here.on_the_screen.iter().rev())
            .filter(|mark| mark.pressed)
            .find(|mark| mark.quad.is_some_and(|quad| crate::covers(quad, at)))
            .map(|mark| mark.of)
    }

    /// Shows the plates of the foot there was no room for.
    pub fn pass_on(&mut self) {
        self.passed = self.passed.saturating_add(1);
    }

    /// The card of what `of` names, and nothing for what is not there.
    #[must_use]
    pub fn card(&self, of: Of, signed: &[SignedBy], address: Option<&str>) -> Option<card::Card> {
        let mark = self.said.iter().find(|mark| mark.of == of);
        Some(match of {
            Of::Change(number) => {
                let change = self.flags.changes(&[number]).next().cloned()?;
                let (_, quad) = self.place(of)?;
                card::of_a_change(of, &change, signed, quad)
            }
            Of::Gathered(first) => {
                let (_, quad) = self.place(of)?;
                let members = self.gathered.get(&first)?;
                card::of_changes(of, self.flags.changes(members), signed, quad)
            }
            Of::Quiet => {
                let members = self.flags.quiet();
                card::of_changes(of, self.flags.changes(&members), signed, None)
            }
            Of::Hidden => card::of_the_hidden(),
            Of::Signature(place) => {
                let mark = mark?;
                let by = signed.iter().find(|by| by.place == place)?;
                card::of_a_signature(by, mark.page, mark.quad)
            }
            Of::LooksSigned(_) => {
                let mark = mark?;
                card::of_a_drawn_one(
                    of,
                    mark.looks == Some(LooksSigned::PictureInAnEmptyField),
                    mark.quad,
                    address,
                )
            }
            Of::More => return None,
        })
    }

    /// Where `of` stands now: its page, and its corners where that page is on the screen. `None` for
    /// what is not there any more.
    #[must_use]
    pub fn place(&self, of: Of) -> Option<(Option<usize>, Option<[f32; 8]>)> {
        let on_the_screen = |number: &usize| {
            self.here
                .on_the_screen
                .iter()
                .find(|said| said.members.contains(number))
                .and_then(|said| said.quad)
        };
        match of {
            Of::Change(number) => self
                .flags
                .is_there(number)
                .then(|| (self.flags.page(number), on_the_screen(&number))),
            Of::Gathered(first) => self.flags.is_there(first).then(|| {
                let all: Vec<[f32; 8]> = self
                    .gathered
                    .get(&first)
                    .into_iter()
                    .flatten()
                    .filter_map(on_the_screen)
                    .collect();
                (self.flags.page(first), layout::round_all(&all))
            }),
            Of::Quiet | Of::Hidden => Some((None, None)),
            Of::Signature(_) | Of::LooksSigned(_) | Of::More => {
                let mark = self.said.iter().find(|mark| mark.of == of)?;
                Some((mark.page, mark.quad))
            }
        }
    }

    /// Whose version shows what was there: of the change whose card is `open`, or that was last gone to,
    /// or else of any ([`card::shows`]). `None` where nothing is known to be changed.
    fn version(&self, signed: &[SignedBy], open: Option<Of>) -> Option<usize> {
        open.into_iter()
            .chain(self.gone_to)
            .find_map(|of| self.card(of, signed, None)?.shows)
            .or_else(|| card::shows(self.flags.all(), signed))
    }

    /// The changed place to go to next, or before where it is `backward`: from the one whose card is
    /// `open`; else from the one last gone to, while its page is in sight; else from the pages in sight.
    /// After the last comes the first again. `None` where no change is known.
    pub fn next_change(&mut self, viewer: &Seat, open: Option<Of>, backward: bool) -> Option<Of> {
        let order = self.flags.in_order();
        let in_sight = viewer.pages_in_sight();
        let from = open.or(self.gone_to.filter(|gone| {
            self.place(*gone)
                .is_some_and(|(page, _)| page.is_none_or(|page| in_sight.contains(&page)))
        }));
        let from = match from {
            Some(Of::Gathered(first)) => Some(Of::Change(first)),
            from => from,
        };
        let at = from.and_then(|from| order.iter().position(|(of, _)| *of == from));
        let next = match (at, backward) {
            (Some(at), false) => at.checked_add(1).filter(|next| *next < order.len()),
            (Some(at), true) => at.checked_sub(1),
            (None, false) => {
                let first = in_sight.iter().min();
                order
                    .iter()
                    .position(|(_, page)| page.is_none() || page.as_ref() >= first)
            }
            (None, true) => {
                let last = in_sight.iter().max();
                order
                    .iter()
                    .rposition(|(_, page)| page.is_some() && page.as_ref() <= last)
            }
        };
        let round = if backward {
            order.last()
        } else {
            order.first()
        };
        let to = next.and_then(|next| order.get(next)).or(round)?.0;
        self.gone_to = Some(to);
        Some(to)
    }

    /// How far the view has to go down, in device pixels, for `of` to come to the middle of the window;
    /// `None` where it is in sight, or on no page that is on the screen.
    #[must_use]
    pub fn way_to(&self, of: Of) -> Option<f32> {
        let [_, top, _, bottom] = layout::round(self.place(of)?.1?);
        #[expect(clippy::cast_precision_loss, reason = "a window's height in pixels")]
        let height = self.viewport.1 as f32;
        (top < 0.0 || bottom > height).then(|| f32::midpoint(top, bottom) - height / 2.0)
    }

    /// What of the document's pages looks signed and is not, as sentences.
    fn drawn(&self) -> impl Iterator<Item = &str> {
        self.said
            .iter()
            .filter(|mark| matches!(mark.of, Of::LooksSigned(_)))
            .map(|mark| mark.sentence.as_str())
    }
}

/// The pages in sight, each by its corners.
fn pages_on_the_screen(viewer: &Seat) -> Vec<[f32; 8]> {
    let pages = viewer.pages_in_sight().into_iter();
    pages
        .filter_map(|page| viewer.shown_at(PlaceInTheFile::Page(page)))
        .collect()
}

/// A frame's corners as points.
fn corners(quad: [f32; 8]) -> Vec<(f32, f32)> {
    quad.as_chunks::<2>()
        .0
        .iter()
        .map(|[x, y]| (*x, *y))
        .collect()
}

/// What stands beside the page when nobody is there to say it better: the place of a page as a person
/// counts it.
pub(crate) fn on_page(page: usize) -> String {
    format!("page {}", page.saturating_add(1))
}

/// The marks, each with its words, shape and colour.
fn said(marks: &[SignatureMark], signed: &[SignedBy]) -> Vec<Said> {
    let real = marks
        .iter()
        .any(|mark| matches!(mark.what, Marked::Signature(_)));
    let mut drawn = 0_usize;
    marks
        .iter()
        .filter_map(|mark| {
            let on = mark.page.map(on_page);
            let (of, shape, tone, heading, under, sentence) = match &mark.what {
                Marked::Signature(place) => {
                    let by = signed.iter().find(|by| by.place == *place)?;
                    let heading = by.name.as_ref().map_or_else(
                        || "No name given".to_owned(),
                        crate::message_line::about::named,
                    );
                    let (shape, tone) = shapes::of(by);
                    let short = signed::in_short(by);
                    let (under, place_said) = match &on {
                        Some(on) => (short.to_owned(), format!("On {on}.")),
                        None => (
                            format!("{short}; no place on the page"),
                            "It has no place on the page.".to_owned(),
                        ),
                    };
                    (
                        Of::Signature(*place),
                        shape,
                        tone,
                        heading,
                        under,
                        format!("{} {short}. {place_said}", told::heading(by, Word::Signer)),
                    )
                }
                Marked::LooksSigned(looks) => {
                    let of = Of::LooksSigned(drawn);
                    drawn = drawn.saturating_add(1);
                    (
                        of,
                        Shape::Drawn,
                        if real { Tone::Look } else { Tone::Quiet },
                        "No signature here".to_owned(),
                        match looks {
                            LooksSigned::Words(Some(name)) => {
                                format!("“{name}” is part of the page")
                            }
                            LooksSigned::Words(None) => "Part of the page".to_owned(),
                            LooksSigned::PictureInAnEmptyField => {
                                "A picture, not signed".to_owned()
                            }
                        },
                        card::what_looks_signed(looks, mark.page),
                    )
                }
            };
            Some(Said {
                of,
                shape,
                tone,
                heading,
                under,
                sentence,
                page: mark.page,
                quad: mark.quad,
                frames: mark
                    .quad
                    .into_iter()
                    .map(|quad| Frame {
                        quad,
                        dashed: matches!(of, Of::LooksSigned(_)),
                    })
                    .collect(),
                dashed: matches!(of, Of::LooksSigned(_)),
                members: Vec::new(),
                grade: None,
                pressed: true,
                looks: match &mark.what {
                    Marked::LooksSigned(looks) => Some(looks.clone()),
                    Marked::Signature(_) => None,
                },
            })
        })
        .collect()
}
