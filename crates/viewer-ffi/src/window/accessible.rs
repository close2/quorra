//! What the window tells an assistive technology of its pages, for a caller that hands it to the platform
//! itself (ADRs 11633, 11634).
//!
//! The tree is [`viewer_accessibility`]'s, read as [`viewer_accessibility::told`] lists it, so what an
//! element is called, what it is and in which order it comes is what the other windows publish. Nothing is
//! read until the caller asks, and the caller asks only where somebody listens; what a window nobody
//! listens to pays is one comparison for each command ([`viewer_accessibility::republishes`]).

use viewer_accessibility::told::{Element, PageText, Ticked, Told};
use viewer_accessibility::{Reading, Showing};
use viewer_core::Command;
use viewer_host::native_window::{NativeWindow as _, Sitting};

use super::Window;
use crate::Status;

/// The texts of an element: `QUORRA_ACCESSIBLE_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum AccessibleTextKind {
    /// What it is called.
    Name = 0,
    /// What a field holds.
    Value = 1,
    /// What is said about it beside its name.
    Description = 2,
    /// The language of its words, a BCP 47 tag.
    Language = 3,
    /// The address a link leads to.
    Address = 4,
    /// The whole text of its page.
    Text = 5,
}

impl AccessibleTextKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Name,
            1 => Self::Value,
            2 => Self::Description,
            3 => Self::Language,
            4 => Self::Address,
            5 => Self::Text,
            _ => return None,
        })
    }
}

/// What a page's text is divided into: `QUORRA_ACCESSIBLE_BY_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum AccessibleUnitKind {
    /// Its words.
    Word = 0,
    /// Its lines.
    Line = 1,
    /// Its paragraphs.
    Paragraph = 2,
}

impl AccessibleUnitKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Word,
            1 => Self::Line,
            2 => Self::Paragraph,
            _ => return None,
        })
    }
}

/// What an assistive technology can ask of an element: `QUORRA_ACCESSIBLE_ACT_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum AccessibleActKind {
    /// What a press on it does.
    Press = 0,
    /// It comes into view.
    Show = 1,
}

impl AccessibleActKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Press,
            1 => Self::Show,
            _ => return None,
        })
    }
}

/// An element as numbers, the header's `quorra_accessible_element`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct AccessibleElement {
    /// The same number for the same element of the same page, from one reading to the next.
    pub id: u64,
    /// The element it stands in, before it in the list, or [`Accessible::NONE`].
    pub parent: usize,
    /// What it is, a `QUORRA_ACCESSIBLE_KIND_*`.
    pub kind: u32,
    /// The `QUORRA_ACCESSIBLE_IS_*` that hold.
    pub flags: u32,
    /// A heading's depth, from 1, or 0.
    pub level: u32,
    /// The annotation's object number, where it is one.
    pub number: u32,
    /// The annotation's generation.
    pub generation: u32,
    /// Where it is, in device pixels of the viewport: left, top, right, bottom.
    pub bounds: [f32; 4],
    /// The first of its characters in its page's text.
    pub text_from: usize,
    /// The one after its last.
    pub text_to: usize,
    /// The table it is a cell of, or [`Accessible::NONE`].
    pub table: usize,
    /// Its row in that table, from 0.
    pub row: usize,
    /// Its column, from 0.
    pub column: usize,
    /// How many rows it reaches over.
    pub row_span: usize,
    /// How many columns it reaches over.
    pub column_span: usize,
}

/// What the pages were when they were read: while it is the same, so is everything that was told.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Standing {
    /// The file in front.
    sitting: Sitting,
    /// Which page is where, and how far it is read.
    showing: Option<Showing>,
    /// How many commands that can change what is told the window had carried out.
    changes: u64,
}

/// One reading of everything the window tells of its pages.
#[derive(Debug)]
pub struct Accessible {
    told: Told,
    standing: Standing,
}

impl Accessible {
    /// No element: what stands in none, and what is in no table.
    pub const NONE: usize = usize::MAX;
    /// It has a place, which `bounds` holds.
    pub const PLACED: u32 = 1;
    /// A press on it does something.
    pub const PRESSES: u32 = 1 << 1;
    /// It is a box that is ticked or not.
    pub const TICKS: u32 = 1 << 2;
    /// It is ticked.
    pub const TICKED: u32 = 1 << 3;
    /// It is neither ticked nor not.
    pub const NEITHER: u32 = 1 << 4;
    /// A person cannot change it.
    pub const READ_ONLY: u32 = 1 << 5;
    /// The form asks for it.
    pub const REQUIRED: u32 = 1 << 6;
    /// More than one of its entries may be chosen.
    pub const MANY: u32 = 1 << 7;
    /// It can be chosen.
    pub const CHOICE: u32 = 1 << 8;
    /// It is chosen.
    pub const CHOSEN: u32 = 1 << 9;
    /// Its words are in the name of an element it stands in.
    pub const REPEATED: u32 = 1 << 10;
    /// It is the annotation that `number` and `generation` name.
    pub const ANNOTATION: u32 = 1 << 11;

    /// The element at `index` as numbers.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the last.
    pub fn numbers(&self, index: usize) -> Result<AccessibleElement, Status> {
        let element = self.element(index)?;
        let flags = [
            (element.bounds.is_some(), Self::PLACED),
            (element.presses, Self::PRESSES),
            (element.ticked.is_some(), Self::TICKS),
            (element.ticked == Some(Ticked::Yes), Self::TICKED),
            (element.ticked == Some(Ticked::Neither), Self::NEITHER),
            (element.read_only, Self::READ_ONLY),
            (element.required, Self::REQUIRED),
            (element.many, Self::MANY),
            (element.chosen.is_some(), Self::CHOICE),
            (element.chosen == Some(true), Self::CHOSEN),
            (element.repeated, Self::REPEATED),
            (element.annotation.is_some(), Self::ANNOTATION),
        ]
        .into_iter()
        .filter(|(holds, _)| *holds)
        .fold(0, |flags, (_, flag)| flags | flag);
        let cell = element.cell;
        Ok(AccessibleElement {
            id: element.id.0,
            parent: element.parent.unwrap_or(Self::NONE),
            kind: element.kind as u32,
            flags,
            level: element.level,
            number: element.annotation.map_or(0, |annotation| annotation.number),
            generation: element
                .annotation
                .map_or(0, |annotation| u32::from(annotation.generation)),
            bounds: element.bounds.unwrap_or_default(),
            text_from: element.text.0,
            text_to: element.text.1,
            table: cell.map_or(Self::NONE, |(table, _)| table),
            row: cell.map_or(0, |(_, place)| place.row),
            column: cell.map_or(0, |(_, place)| place.column),
            row_span: cell.map_or(0, |(_, place)| place.row_span),
            column_span: cell.map_or(0, |(_, place)| place.column_span),
        })
    }

    /// What was told.
    #[must_use]
    pub const fn told(&self) -> &Told {
        &self.told
    }

    /// The element at `index`.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the last.
    pub fn element(&self, index: usize) -> Result<&Element, Status> {
        self.told.elements().get(index).ok_or(Status::OutOfRange)
    }

    /// The text of the page the element at `index` is on.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the last element, and [`Status::NoAnswer`] for one that is on no page.
    pub fn page_text(&self, index: usize) -> Result<&PageText, Status> {
        self.element(index)?
            .page
            .and_then(|page| self.told.page(page))
            .ok_or(Status::NoAnswer)
    }

    /// One text of the element at `index`.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the last element, and [`Status::NoAnswer`] where it has no such text.
    pub fn text(&self, index: usize, part: AccessibleTextKind) -> Result<&str, Status> {
        let element = self.element(index)?;
        match part {
            AccessibleTextKind::Name => Some(element.name.as_str()),
            AccessibleTextKind::Value => element.value.as_deref(),
            AccessibleTextKind::Description => Some(element.description.as_str()),
            AccessibleTextKind::Language => element.language.as_deref(),
            AccessibleTextKind::Address => element.address.as_deref(),
            AccessibleTextKind::Text => Some(self.page_text(index)?.text.as_str()),
        }
        .ok_or(Status::NoAnswer)
    }

    /// The characters each `unit` of the element's page begins at.
    ///
    /// # Errors
    ///
    /// As [`Self::page_text`]'s.
    pub fn starts(&self, index: usize, unit: AccessibleUnitKind) -> Result<Vec<usize>, Status> {
        let page = self.page_text(index)?;
        Ok(match unit {
            AccessibleUnitKind::Word => page.words(),
            AccessibleUnitKind::Line => page.lines.clone(),
            AccessibleUnitKind::Paragraph => page.paragraphs.clone(),
        })
    }
}

impl Window {
    /// Everything there is to tell of the pages in the window now.
    #[must_use]
    pub fn accessible(&self) -> Accessible {
        let (width, height) = self.state.viewport;
        #[expect(
            clippy::cast_precision_loss,
            reason = "a viewport in device pixels; f32 is exact to 2^24 and no display is"
        )]
        let viewport = (width as f32, height as f32);
        let reading = Reading::of(&self.state.viewer, &self.title(), &self.named(), viewport);
        Accessible {
            told: Told::of(&reading),
            standing: self.standing(),
        }
    }

    /// [`Self::accessible`], where everything it is made out of has been answered.
    ///
    /// # Errors
    ///
    /// [`Status::NotYet`] where a worker has still to say some of it, and [`Status::NoWorker`] or
    /// [`Status::WorkerEnded`] where it never will: a page told without its words would be read out as one
    /// that has none.
    pub fn accessible_as_answered(&self) -> Result<Accessible, Status> {
        let told = self.accessible();
        crate::reads::asked(&self.state.viewer, viewer_core::Query::AccessibilityTree)?;
        if self.state.viewer.owes_an_answer() {
            return Err(Status::NotYet);
        }
        Ok(told)
    }

    /// Whether what was told is still so: what a caller asks after each call that can have changed it.
    #[must_use]
    pub fn still_tells(&self, read: &Accessible) -> bool {
        read.standing == self.standing()
    }

    fn standing(&self) -> Standing {
        let (width, height) = self.state.viewport;
        Standing {
            sitting: self.state.showing.sitting(),
            showing: Showing::of(&self.state.viewer, width, height),
            changes: self.told_changes,
        }
    }

    /// Does what an assistive technology asks of the element at `index` of `read`.
    ///
    /// The pages can have moved since they were read, and the person means the element they were told of: it
    /// is found again in the pages as they stand, and nothing is done where it is no longer there.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the last element, and [`Status::NoAnswer`] where it does not do that, or
    /// is there no more.
    pub fn accessible_act(
        &mut self,
        read: &Accessible,
        index: usize,
        act: AccessibleActKind,
    ) -> Result<(), Status> {
        let asked = read.element(index)?;
        if read.standing.sitting != self.state.showing.sitting() {
            return Err(Status::NoAnswer);
        }
        let again = (!self.still_tells(read)).then(|| self.accessible());
        let now = again.as_ref().map_or(Ok(asked), |again| {
            again
                .told
                .elements()
                .iter()
                .find(|element| is_the_same(element, asked))
                .ok_or(Status::NoAnswer)
        })?;
        match act {
            AccessibleActKind::Press => {
                let annotation = now
                    .annotation
                    .filter(|_| now.presses)
                    .ok_or(Status::NoAnswer)?;
                self.activate(annotation.number, annotation.generation);
            }
            AccessibleActKind::Show => {
                let at = now.bounds.ok_or(Status::NoAnswer)?;
                self.bring_into_view(at);
            }
        }
        Ok(())
    }

    /// Scrolls no further than brings `at` into the viewport, and not at all where it is there.
    fn bring_into_view(&mut self, at: [f32; 4]) {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a viewport in device pixels; f32 is exact to 2^24 and no display is"
        )]
        let (width, height) = (
            self.state.viewport.0.max(1) as f32,
            self.state.viewport.1.max(1) as f32,
        );
        let (dx, dy) = (past(at[0], at[2], width), past(at[1], at[3], height));
        if dx != 0.0 || dy != 0.0 {
            self.dispatch(Command::Scroll { dx, dy });
            self.settle();
        }
    }
}

/// Whether two readings of one file mean one element: the same annotation, or the same place in the same
/// page's structure with the same words.
fn is_the_same(now: &Element, then: &Element) -> bool {
    match then.annotation {
        Some(annotation) => now.annotation == Some(annotation),
        None => {
            now.annotation.is_none()
                && now.id == then.id
                && now.kind == then.kind
                && now.name == then.name
                && now.text == then.text
        }
    }
}

/// How far the content moves along one axis to bring `low..high` into `0..extent`, as each window counts
/// it: nothing where it is inside, and the near edge to the near edge where it does not fit.
fn past(low: f32, high: f32, extent: f32) -> f32 {
    if low < 0.0 || high - low > extent {
        low
    } else if high > extent {
        high - extent
    } else {
        0.0
    }
}
