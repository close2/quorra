//! The strip beside the page and what is drawn over the page for the signatures, for a C caller's window
//! (ADR 11471).
//!
//! What stands there is [`viewer_host::signature_strip`]'s. The window owes the caller one record,
//! `QUORRA_OWED_SIGNATURE_STRIP`, at which it reads the whole as it is now. What a plate is of does not cross:
//! a caller draws the lines it is given and names the plate that was pressed by its place in what it read.

use viewer_host::signature_strip::{self, NAME, Over, Plate, Shown};

use super::Window;
use super::owed::Owed;
use crate::Status;

/// The texts of the strip: `QUORRA_SIGNATURE_STRIP_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum SignaturesTextKind {
    /// What a screen reader calls the strip.
    Name = 0,
    /// A plate's upper line.
    Heading = 1,
    /// Its lower one.
    Under = 2,
    /// The whole of a plate as sentences.
    Sentence = 3,
    /// What came to the strip and is said once to a person who does not see it; empty for most reads.
    News = 4,
}

impl SignaturesTextKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Name,
            1 => Self::Heading,
            2 => Self::Under,
            3 => Self::Sentence,
            4 => Self::News,
            _ => return None,
        })
    }
}

/// Whose lines are read: `QUORRA_SIGNATURE_STRIP_LINES_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum SignaturesLineKind {
    /// The edge of a plate, in logical pixels from the strip's left side and the plate's top.
    Edge = 0,
    /// The shape on a plate that says how it stands, in a square of one by one.
    Symbol = 1,
    /// The frames on the page and what ties them to the strip, in device pixels of the viewport.
    Over = 2,
}

impl SignaturesLineKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Edge,
            1 => Self::Symbol,
            2 => Self::Over,
            _ => return None,
        })
    }
}

/// How a line is drawn: `quorra_signature_strip_line`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct SignaturesLine {
    /// How many points it has.
    pub points: usize,
    /// How thick it is.
    pub width: f32,
    /// How long a dash and a gap are; 0 for a line that is whole.
    pub dash: f32,
    /// Its colour, `0xRRGGBB`.
    pub colour: u32,
    /// 1 where its last point is joined to the first.
    pub closed: u32,
}

/// The strip and what lies over the page as they were when the caller read them: `quorra_signature_strip`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Signatures {
    strip: Option<Shown>,
    over: Over,
    dark: bool,
    news: String,
}

/// `[r, g, b]` as one number.
fn number([r, g, b]: [u8; 3]) -> u32 {
    u32::from_be_bytes([0, r, g, b])
}

impl Signatures {
    fn plates(&self) -> &[Plate] {
        self.strip.as_ref().map_or(&[], |strip| &strip.plates)
    }

    /// The plate at `index`, from the top.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the plates.
    pub fn plate(&self, index: usize) -> Result<&Plate, Status> {
        self.plates().get(index).ok_or(Status::OutOfRange)
    }

    /// How wide the strip is in logical pixels, 0 where there is none, and whether it has room for words.
    #[must_use]
    pub fn width(&self) -> (f32, bool) {
        self.strip
            .as_ref()
            .map_or((0.0, false), |strip| (strip.width, strip.wide))
    }

    /// How many plates it has, and how many lines lie over the page.
    #[must_use]
    pub fn counts(&self) -> (usize, usize) {
        (self.plates().len(), self.over.strokes.len())
    }

    /// While a card is up: how dark the page is, of 255, and the place left light.
    #[must_use]
    pub const fn shade(&self) -> Option<(u8, Option<[f32; 8]>)> {
        self.over.shade
    }

    /// A text of the strip, `index` read for a plate's.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the plates.
    pub fn text(&self, part: SignaturesTextKind, index: usize) -> Result<&str, Status> {
        Ok(match part {
            SignaturesTextKind::Name => NAME,
            SignaturesTextKind::News => &self.news,
            SignaturesTextKind::Heading => &self.plate(index)?.heading,
            SignaturesTextKind::Under => &self.plate(index)?.under,
            SignaturesTextKind::Sentence => &self.plate(index)?.sentence,
        })
    }

    /// How many lines the shape on a plate has.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the plates.
    pub fn symbol_lines(&self, index: usize) -> Result<usize, Status> {
        Ok(self.plate(index)?.shape.lines().len())
    }

    /// The line at `line` of `of`'s at `index`, and its points as `x, y` one after the other. An edge has
    /// one line, and so has each place over the page.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] for what is not there.
    pub fn line(
        &self,
        of: SignaturesLineKind,
        index: usize,
        line: usize,
    ) -> Result<(SignaturesLine, Vec<f32>), Status> {
        /// How thick a shape is drawn, of its square.
        const SYMBOL: f32 = 0.09;
        let (points, closed, width, dash, colour) = match of {
            SignaturesLineKind::Edge | SignaturesLineKind::Over if line > 0 => {
                return Err(Status::OutOfRange);
            }
            SignaturesLineKind::Edge => {
                let plate = self.plate(index)?;
                let edge = plate.edge(self.width().0);
                let dash = if plate.dashed { 4.0 } else { 0.0 };
                // An edge says nothing, so it is quiet whatever the plate is of.
                let quiet = signature_strip::Tone::Quiet.colour(self.dark);
                (edge.points, edge.closed, 1.0, dash, quiet)
            }
            SignaturesLineKind::Symbol => {
                let plate = self.plate(index)?;
                let drawn = plate.shape.lines().into_iter().nth(line);
                let drawn = drawn.ok_or(Status::OutOfRange)?;
                let colour = plate.tone.colour(self.dark);
                (drawn.points, drawn.closed, SYMBOL, 0.0, colour)
            }
            SignaturesLineKind::Over => {
                let stroke = self.over.strokes.get(index).ok_or(Status::OutOfRange)?;
                let dash = if stroke.dashed { stroke.dash } else { 0.0 };
                (
                    stroke.points.clone(),
                    stroke.closed,
                    stroke.width,
                    dash,
                    stroke.colour,
                )
            }
        };
        let line = SignaturesLine {
            points: points.len(),
            width,
            dash,
            colour: number(colour),
            closed: u32::from(closed),
        };
        let points = points.into_iter().flat_map(|(x, y)| [x, y]).collect();
        Ok((line, points))
    }
}

impl Window {
    /// The strip and what lies over the page as they are now, for a window that is light or `dark`.
    ///
    /// What is new is in the first read after it came and in no other, so that a caller that says what it
    /// reads says it once (ADR 11102, point 9).
    #[must_use]
    pub fn signatures(&self, dark: bool) -> Signatures {
        Signatures {
            news: self
                .shown
                .news_of_the_strip
                .borrow_mut()
                .take()
                .unwrap_or_default(),
            ..self.the_strip_now(dark)
        }
    }

    /// The same without what is new.
    fn the_strip_now(&self, dark: bool) -> Signatures {
        let state = &self.state;
        Signatures {
            strip: state.strip.shown().cloned(),
            over: state.strip.over(state.showing.noting.told()),
            dark,
            news: String::new(),
        }
    }

    /// The plate at `index` of what the caller read was pressed: its card comes, and its place into sight.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the plates of `read`.
    pub fn press_a_plate(&mut self, read: &Signatures, index: usize) -> Result<(), Status> {
        let of = read.plate(index)?.of;
        signature_strip::pressed(self, of);
        self.owe_what_moved();
        self.settle();
        Ok(())
    }

    /// A key was let go, or the window lost the keyboard: what was signed is seen no longer.
    pub fn let_go(&mut self) {
        if self.state.strip.is_held() {
            self.about_the_signatures(viewer_host::WindowAct::AsSigned(viewer_host::Hold::LetGo));
            self.settle();
        }
    }

    /// One of the commands about the signatures was chosen, or its key pressed.
    pub(super) fn about_the_signatures(&mut self, act: viewer_host::WindowAct) {
        signature_strip::named(self, act);
        self.owe_what_moved();
    }

    /// The strip owed where it or what lies over the page is another than the caller was told of.
    pub(super) fn owe_the_signatures(&mut self) {
        let news = self.state.strip.take_news();
        let is_new = news.is_some();
        if let Some(news) = news {
            let mut unread = self.shown.news_of_the_strip.borrow_mut();
            // What the caller has not read yet is still new.
            *unread = Some(
                unread
                    .take()
                    .map_or(news.clone(), |old| format!("{old} {news}")),
            );
        }
        let now = self.the_strip_now(false);
        if is_new || now != self.shown.signatures {
            self.owing.owe(Owed::Signatures);
            self.shown.signatures = now;
        }
    }
}
