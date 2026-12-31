//! The strip beside the page: who really signed, and what only looks signed (ADRs 11102, 11106, 11107
//! and 11427).
//!
//! A page is a picture its producer drew, and can draw a signature, a tick and a seal. The strip is a
//! part of the window between the page and its scroll bar, where no page can draw. Each signature has a
//! plate there with the name of its certificate, tied by a line over the page's edge to a frame round
//! its box; what only looks like a signature has a dashed one that says so. ISO 32000-2 §12.7.5.5 has
//! nothing of it stand in the field:
//!
//! > A PDF processor shall not incorporate the validation status of a signature (e.g. a checkmark for passed or an X for failed) into the appearance of the signature field.
//!
//! **A window holds no opinion about any of it.** Where the marks are is `viewer-core`'s
//! ([`viewer_core::Viewer::signature_marks`]); what stands in the strip, where, in which words and
//! colours is decided here; a window draws [`Shown`] and [`Over`] and tells which plate was pressed.
//! It is not printed, copied or exported: only a window draws it.

use viewer_core::{LooksSigned, Marked, SignatureMark, SignedBy, Viewer, Word};

use crate::message_line::{signed, told};

pub mod card;
mod edge;
mod in_a_window;
mod layout;
pub mod shapes;
#[cfg(test)]
mod tests;

pub use in_a_window::{asked, card_follows, clicked, named, pressed, turned};
pub(crate) use in_a_window::{follow, traced};
pub use layout::{NARROW, ROOM_FOR_WORDS, WIDE};
pub use shapes::Shape;

/// What a screen reader calls the strip.
pub const NAME: &str = "Signatures on this document";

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
/// How dark the page is but for the signature whose card is open, of 255.
const SHADE: u8 = 120;

/// What a plate is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Of {
    /// The signature at this place, as [`viewer_core::Command::OpenSignedRevision`] counts them.
    Signature(usize),
    /// What only looks signed, by its place among those of the document.
    LooksSigned(usize),
    /// Those there is no room for: a press shows them in place of the ones before.
    More,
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
    /// Whether its edge, frame and leader are dashed: no signature is there.
    pub dashed: bool,
    /// The upper line, shown where the strip is wide.
    pub heading: String,
    /// The lower line, shown where the strip is wide.
    pub under: String,
    /// The whole of it as sentences: its tip, and what a screen reader says.
    pub sentence: String,
    /// The frame on the page it is tied to, its corners in device pixels of the viewport; `None` for a
    /// plate at the foot.
    pub frame: Option<[f32; 8]>,
    /// The page it is on, from zero, where that is not in sight.
    pub elsewhere: Option<usize>,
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
    shown: Option<Shown>,
    /// How many of the foot's plates were passed over with *more*.
    passed: usize,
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
    pub fn follow(&mut self, viewer: &mut Viewer, room: Room) -> bool {
        let document = viewer.in_front();
        if self.document != document {
            self.document = document;
            self.passed = 0;
        }
        let marks = viewer.signature_marks();
        self.said = said(&marks, viewer.signed());
        let shown = (!self.off && !room.presents && !self.said.is_empty())
            .then(|| layout::laid_out(&self.said, room, self.width(), &mut self.passed));
        self.scale = room.scale;
        self.viewport = room.viewport;
        let changed = shown != self.shown;
        self.shown = shown;
        changed
    }

    /// The frames, leaders and the shade over the page, with the card of `open` up.
    #[must_use]
    pub fn over(&self, open: Option<Of>) -> Over {
        let mut over = Over::default();
        let scale = self.scale;
        #[expect(clippy::cast_precision_loss, reason = "a window's width in pixels")]
        let edge = self.viewport.0 as f32;
        for plate in self.shown.iter().flat_map(|shown| &shown.plates) {
            let Some(frame) = plate.frame else {
                continue;
            };
            let stroke = |points: Vec<(f32, f32)>, closed| Stroke {
                points,
                closed,
                dashed: plate.dashed,
                dash: 5.0 * scale,
                colour: plate.tone.colour(false),
                width: THICK * scale,
            };
            over.strokes.push(stroke(corners(frame), true));
            let [_, top, right, bottom] = layout::round(frame);
            let at = (plate.top + plate.height / 2.0) * scale;
            // From the nearest point of the frame's right side, so that the line is as short as it can be.
            if right < edge {
                over.strokes.push(stroke(
                    vec![(right, at.clamp(top, bottom)), (edge, at)],
                    false,
                ));
            }
        }
        if let Some(of) = open {
            over.shade = Some((SHADE, self.frame_of(of)));
        }
        over
    }

    /// The frame round what `of` names, where it is on the screen.
    fn frame_of(&self, of: Of) -> Option<[f32; 8]> {
        let mark = self.said.iter().find(|mark| mark.of == of)?;
        Some(layout::outside(mark.quad?, OUTSIDE * self.scale))
    }

    /// What stands at a point of the page, in device pixels of the viewport: the last drawn where two
    /// overlap.
    #[must_use]
    pub fn at(&self, at: (f32, f32)) -> Option<Of> {
        if self.off {
            return None;
        }
        self.said
            .iter()
            .rev()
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
        let mark = self.said.iter().find(|mark| mark.of == of)?;
        Some(match of {
            Of::Signature(place) => {
                let by = signed.iter().find(|by| by.place == place)?;
                card::of_a_signature(by, mark.page, mark.quad)
            }
            Of::LooksSigned(_) => card::of_a_drawn_one(
                of,
                mark.looks == Some(LooksSigned::PictureInAnEmptyField),
                mark.quad,
                address,
            ),
            Of::More => return None,
        })
    }

    /// Where `of` stands now: its page, and its corners where that page is on the screen. `None` for
    /// what is not there any more.
    #[must_use]
    pub fn place(&self, of: Of) -> Option<(Option<usize>, Option<[f32; 8]>)> {
        let mark = self.said.iter().find(|mark| mark.of == of)?;
        Some((mark.page, mark.quad))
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
                looks: match &mark.what {
                    Marked::LooksSigned(looks) => Some(looks.clone()),
                    Marked::Signature(_) => None,
                },
            })
        })
        .collect()
}
