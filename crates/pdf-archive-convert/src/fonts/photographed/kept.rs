//! The pictures drawn for one conversion: what is kept of them, for how long, and under which bound.
//!
//! # One rule (ADR 10059)
//!
//! A document is decided many times over before it is written: with the pages of one row as
//! pictures, with fewer of them, with a font redrawn. Drawing is the dear part, and what a page
//! looks like depends on the page, on the annotations drawn into it and on the fonts redrawn on it
//! ([`Key`]), and on nothing else a decision changes. So:
//!
//! - **what is kept** is each picture by its [`Key`] and its resolution, and beside it how many
//!   bytes it came to;
//! - **for how long**: as long as the conversion runs, over every decision and every trial of
//!   redrawn fonts. [`Pictures`] is therefore made once, in `super::super::super::convert`, and
//!   handed on;
//! - **under which bound**: the pictures held take at most [`MOST_BYTES`] together. Where one more
//!   would pass it, those asked for longest ago go first, the ones the present step asks for never
//!   do, and a drawing made for its number of bytes alone takes no place.
//!
//! The number of bytes is a few octets and is never given up, and that is what keeps the search for
//! a resolution cheap. The search always starts at [`DOTS_PER_INCH`](super::DOTS_PER_INCH) and goes
//! down until the pictures fit, so that its answer depends on the pages alone and not on what was
//! asked before; a step whose bytes are all known is read off without a drawing.
//!
//! A conversion of an output (`super::super::super::settle`) numbers its objects anew and holds the
//! first conversion's pictures already, so it has a store of its own, under what those leave of the
//! bound ([`Pictures::beside`]). So has a PDF embedded in the document, which becomes a file by
//! itself.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use pdf_render::{DisplayList, Size};
use pdf_syntax::object::ObjectId;
use rayon::prelude::*;

use super::super::super::decision::Because;
use super::pictures::{
    MOST_BYTES, MOST_OF_A_DOCUMENT, Picture, Resolution, drawn_whole, most_each, pixels_at,
};
use super::{PICTURES_TOO_LARGE, PhotographedPage};

/// How many times a document past its bytes is given a lower resolution. Each time takes at least a
/// tenth of the pixels away and as many as the bytes said were too many.
const MOST_REDRAWINGS: usize = 8;

/// The part of a bound that is always left for the pictures of a later conversion of an output,
/// which then has at least 16 MiB: a page of text at [`DOTS_PER_INCH`](super::DOTS_PER_INCH) takes
/// less than one.
const LEFT_IN_ANY_CASE: u64 = 32;

/// How large the pictures of one conversion are let be together.
#[derive(Debug, Clone, Copy)]
struct Bounds {
    /// [`MOST_OF_A_DOCUMENT`].
    pixels: u64,
    /// [`MOST_BYTES`].
    bytes: u64,
}

impl Bounds {
    /// What a document is given.
    const DOCUMENT: Self = Self {
        pixels: MOST_OF_A_DOCUMENT,
        bytes: MOST_BYTES,
    };

    /// Half of it, so that as much is left for what comes after.
    const fn halved(self) -> Self {
        Self {
            pixels: self.pixels / 2,
            bytes: self.bytes / 2,
        }
    }
}

impl Default for Bounds {
    fn default() -> Self {
        Self::DOCUMENT
    }
}

/// Everything that decides what a page's picture shows.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Key {
    /// The page (zero-based).
    pub(super) page: usize,
    /// The annotations drawn into it, by their place in its `/Annots`: a second file written with
    /// fonts redrawn numbers its objects anew where the source left one unnumbered.
    pub(super) annotations: BTreeSet<usize>,
    /// The fonts redrawn in the document that the page shows. A font is redrawn one way, so which
    /// ones says how the page looks.
    pub(super) redrawn: BTreeSet<ObjectId>,
}

/// The signature of what draws a page, so that a count of drawings can be asked of the search
/// without drawing.
type Draw = fn(&DisplayList, Resolution) -> Result<Picture, Because>;

/// The pictures drawn so far for one conversion (the module comment).
#[derive(Debug, Clone, Default)]
pub(in super::super::super) struct Pictures {
    /// What is kept, shared by every decision.
    held: Rc<RefCell<Held>>,
    /// How many pictures were drawn, by this store and by those made [`Self::beside`] it.
    drawings: Rc<Cell<usize>>,
    /// How large the pictures of the file being written are let be.
    bounds: Bounds,
    /// The fonts redrawn in the document being decided.
    redrawn: BTreeSet<ObjectId>,
}

/// A picture's page and resolution.
type At = (Key, u32);

/// What [`Pictures`] keeps.
#[derive(Debug, Default)]
struct Held {
    /// Each picture, with the step that asked for it last.
    pictures: BTreeMap<At, (u64, Picture)>,
    /// The bytes of the pictures held.
    together: u64,
    /// The bytes of every picture that was drawn, held or not.
    came_to: BTreeMap<At, u64>,
    /// The present step.
    step: u64,
    /// Whether a step's pictures were too many bytes.
    lowered: bool,
}

impl Held {
    /// Notes that the present step asks for `at`, so that it is not given up in this step.
    fn asked(&mut self, at: &At) {
        if let Some((asked, _)) = self.pictures.get_mut(at) {
            *asked = self.step;
        }
    }

    /// Keeps `picture`, giving up the ones asked for longest ago where all together would pass
    /// [`MOST_BYTES`], and not keeping it where the present step's own would.
    fn keep(&mut self, at: At, picture: Picture) {
        while self.together.saturating_add(picture.bytes) > MOST_BYTES {
            let oldest = self
                .pictures
                .iter()
                .filter(|(_, (asked, _))| *asked < self.step)
                .min_by_key(|(_, (asked, _))| *asked)
                .map(|(at, _)| at.clone());
            let Some((_, given_up)) = oldest.and_then(|at| self.pictures.remove(&at)) else {
                return;
            };
            self.together = self.together.saturating_sub(given_up.bytes);
        }
        self.together = self.together.saturating_add(picture.bytes);
        if let Some((_, before)) = self.pictures.insert(at, (self.step, picture)) {
            self.together = self.together.saturating_sub(before.bytes);
        }
    }
}

/// The most pixels of pages that wait to be drawn together: eight Letter pages.
const MOST_WAITING: u64 = 1 << 26;

/// Pages read and not yet drawn, because they are drawn beside one another.
#[derive(Debug, Default)]
pub(super) struct Waiting {
    /// Each page, its resolution and its marks.
    pages: Vec<(Key, Resolution, DisplayList)>,
    /// The pixels they take.
    pixels: u64,
    /// The bytes the pages of the present step came to so far. Past the bound the step's pictures
    /// make no file, so what is drawn after that is drawn for its number of bytes alone and gives
    /// up nothing that is held.
    bytes: u64,
}

impl Waiting {
    /// Adds a page, and says whether they are to be drawn before another is read.
    pub(super) fn with(&mut self, key: Key, resolution: Resolution, list: DisplayList) -> bool {
        let pixels = pixels_at(list.page_size, resolution);
        self.pixels = self.pixels.saturating_add(pixels);
        self.pages.push((key, resolution, list));
        self.pixels >= MOST_WAITING
    }
}

/// One page to be drawn: which, how large, and the marks.
pub(super) struct Asked<'a> {
    /// What decides how it looks.
    pub(super) key: Key,
    /// Its size in the display list's units.
    pub(super) size: Size,
    /// Interprets the page again, for its marks.
    pub(super) list: Box<dyn Fn() -> DisplayList + 'a>,
}

impl Pictures {
    /// The same store for one pass over the document: with the fonts at `redrawn` redrawn, where
    /// every page that shows none of them looks as it did, and leaving half of the bound where
    /// `others_follow`, for the pictures later passes over the output add to it.
    pub(in super::super::super) fn for_a_pass(
        &self,
        redrawn: Option<BTreeSet<ObjectId>>,
        others_follow: bool,
    ) -> Self {
        Self {
            redrawn: redrawn.unwrap_or_default(),
            bounds: if others_follow {
                self.bounds.halved()
            } else {
                self.bounds
            },
            ..self.clone()
        }
    }

    /// The store of a conversion of an output that already holds `taken`: half of what those leave
    /// of the bound, and in any case one part in [`LEFT_IN_ANY_CASE`] of it, because a coarse
    /// picture is a document and a refusal is none.
    pub(in super::super::super) fn beside(&self, taken: &[PhotographedPage]) -> Self {
        let whole = Bounds::DOCUMENT;
        let left = |whole: u64, each: &dyn Fn(&PhotographedPage) -> u64| {
            let taken = taken.iter().map(each).fold(0, u64::saturating_add);
            (whole.saturating_sub(taken) / 2).max(whole / LEFT_IN_ANY_CASE)
        };
        let pixels =
            |page: &PhotographedPage| u64::from(page.width).saturating_mul(u64::from(page.height));
        Self {
            held: Rc::default(),
            drawings: Rc::clone(&self.drawings),
            bounds: Bounds {
                pixels: left(whole.pixels, &pixels),
                bytes: left(whole.bytes, &|page| page.bytes),
            },
            redrawn: BTreeSet::new(),
        }
    }

    /// How many pictures were drawn.
    pub(in super::super::super) fn drawings(&self) -> usize {
        self.drawings.get()
    }

    /// The redrawn fonts among `shown`, or all of them where not everything a page shows is known.
    pub(super) fn redrawn_among(&self, shown: Option<&BTreeSet<ObjectId>>) -> BTreeSet<ObjectId> {
        shown.map_or_else(
            || self.redrawn.clone(),
            |shown| self.redrawn.intersection(shown).copied().collect(),
        )
    }

    /// Whether pages of these sizes together are drawn at [`DOTS_PER_INCH`](super::DOTS_PER_INCH),
    /// as far as their pixels decide it.
    pub(super) fn all_at_full(&self, pages: impl Iterator<Item = Size>) -> bool {
        super::pictures::all_at_full(pages, self.bounds.pixels)
    }

    /// Begins the step that draws the pages at [`DOTS_PER_INCH`](super::DOTS_PER_INCH) as they are
    /// read, with none waiting.
    ///
    /// Once the pictures of this document were too many bytes at that resolution they are again, or
    /// nearly always, so from then on they are drawn there for their number of bytes.
    pub(super) fn reading(&self) -> Waiting {
        self.step();
        Waiting {
            bytes: if self.held.borrow().lowered {
                u64::MAX
            } else {
                0
            },
            ..Waiting::default()
        }
    }

    /// Whether `key` was drawn at [`DOTS_PER_INCH`](super::DOTS_PER_INCH), counting its bytes with
    /// those of `waiting`.
    pub(super) fn known_at_full(&self, key: &Key, waiting: &mut Waiting) -> bool {
        let held = self.held.borrow();
        let came_to = held
            .came_to
            .get(&(key.clone(), Resolution::full().exactly()));
        waiting.bytes = waiting.bytes.saturating_add(came_to.copied().unwrap_or(0));
        came_to.is_some()
    }

    /// Draws the pages of `waiting`, and leaves none waiting.
    ///
    /// Beside one another, because a page of text is one part, which one thread draws and deflates:
    /// one after another, three hundred pages took a second and more each.
    pub(super) fn draw(&self, waiting: &mut Waiting) -> Result<(), Because> {
        self.draw_by(waiting, drawn_whole)
    }

    /// The picture of each page, at the resolutions at which they make one file.
    pub(super) fn of(&self, pages: &[Asked<'_>]) -> Result<Vec<Picture>, Because> {
        self.within(pages, drawn_whole)
    }

    /// Begins a step: what it keeps outlasts what the steps before it kept.
    fn step(&self) {
        let mut held = self.held.borrow_mut();
        held.step = held.step.saturating_add(1);
    }

    /// [`Self::draw`], by `draw`.
    fn draw_by(&self, waiting: &mut Waiting, draw: Draw) -> Result<(), Because> {
        let drawn: Vec<(Key, Resolution, Result<Picture, Because>)> =
            std::mem::take(&mut waiting.pages)
                .into_par_iter()
                .map(|(key, resolution, list)| (key, resolution, draw(&list, resolution)))
                .collect();
        waiting.pixels = 0;
        self.drawings
            .set(self.drawings.get().saturating_add(drawn.len()));
        let mut held = self.held.borrow_mut();
        for (key, resolution, picture) in drawn {
            let (at, picture) = ((key, resolution.exactly()), picture?);
            waiting.bytes = waiting.bytes.saturating_add(picture.bytes);
            held.came_to.insert(at.clone(), picture.bytes);
            if waiting.bytes <= self.bounds.bytes {
                held.keep(at, picture);
            }
        }
        Ok(())
    }

    /// [`Self::of`], drawn by `draw`.
    fn within(&self, pages: &[Asked<'_>], draw: Draw) -> Result<Vec<Picture>, Because> {
        let sizes: Vec<Size> = pages.iter().map(|page| page.size).collect();
        let mut pixels = self.bounds.pixels;
        for lowered in 0..=MOST_REDRAWINGS {
            let exact = most_each(&sizes, pixels);
            let most = if lowered == 0 { exact } else { rounded(exact) };
            let asked: Vec<(Resolution, At)> = pages
                .iter()
                .map(|page| {
                    let resolution = Resolution::within(page.size, most);
                    (resolution, (page.key.clone(), resolution.exactly()))
                })
                .collect();
            self.step();
            let known = self.bytes_of(&asked);
            if known <= self.bounds.bytes {
                let mut held = self.held.borrow_mut();
                for (_, at) in &asked {
                    held.asked(at);
                }
            }
            self.draw_where(pages, &asked, (draw, known), |held, at| {
                !held.came_to.contains_key(at)
            })?;
            let bytes = self.bytes_of(&asked);
            if bytes > self.bounds.bytes {
                self.held.borrow_mut().lowered = true;
                let painted = sizes
                    .iter()
                    .zip(&asked)
                    .map(|(&size, &(resolution, _))| pixels_at(size, resolution))
                    .fold(0, u64::saturating_add);
                pixels = fewer(pixels.min(painted), bytes, self.bounds.bytes);
                continue;
            }
            // What fits and is not held is drawn again: the bytes say how large it is and not what
            // it shows.
            self.draw_where(pages, &asked, (draw, 0), |held, at| {
                !held.pictures.contains_key(at)
            })?;
            let held = self.held.borrow();
            return asked
                .iter()
                .map(|(_, at)| {
                    held.pictures
                        .get(at)
                        .map(|(_, picture)| picture.clone())
                        .ok_or(Because::NotBuiltYet(PICTURES_TOO_LARGE))
                })
                .collect();
        }
        Err(Because::NotBuiltYet(PICTURES_TOO_LARGE))
    }

    /// The bytes the pictures at `asked` came to together, as far as they were drawn.
    fn bytes_of(&self, asked: &[(Resolution, At)]) -> u64 {
        let held = self.held.borrow();
        asked
            .iter()
            .filter_map(|(_, at)| held.came_to.get(at).copied())
            .fold(0, u64::saturating_add)
    }

    /// Draws each of `pages` at its place in `asked` where `missing` says so, beside others that
    /// came to `bytes`.
    fn draw_where(
        &self,
        pages: &[Asked<'_>],
        asked: &[(Resolution, At)],
        (draw, bytes): (Draw, u64),
        missing: impl Fn(&Held, &At) -> bool,
    ) -> Result<(), Because> {
        let mut waiting = Waiting {
            bytes,
            ..Waiting::default()
        };
        for (page, (resolution, at)) in pages.iter().zip(asked) {
            if missing(&self.held.borrow(), at)
                && waiting.with(at.0.clone(), *resolution, (page.list)())
            {
                self.draw_by(&mut waiting, draw)?;
            }
        }
        self.draw_by(&mut waiting, draw)
    }
}

/// `pixels` with its four highest binary digits kept and the rest zero.
///
/// Two sets of pages that differ by a few then ask for the same resolution of the pages they share,
/// which are drawn for the first and found by the second. It costs at most a ninth of the pixels, a
/// twentieth of the resolution, and only of a document already past its bytes.
fn rounded(pixels: u64) -> u64 {
    let kept = 60_u32.saturating_sub(pixels.leading_zeros());
    (pixels >> kept) << kept
}

/// The pixels to draw in place of `pixels`, which came to `bytes` where `most` are let: as many
/// fewer as the bytes were too many, and a tenth again, because a smaller drawing of the same marks
/// takes more bytes to the pixel.
fn fewer(pixels: u64, bytes: u64, most: u64) -> u64 {
    let share = u128::from(pixels)
        .saturating_mul(u128::from(most))
        .checked_div(u128::from(bytes))
        .unwrap_or(0);
    u64::try_from(share.saturating_mul(9) / 10).unwrap_or(pixels)
}

#[cfg(test)]
#[path = "kept_tests.rs"]
mod tests;
