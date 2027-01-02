//! *Make Smaller…* and the three steps of an archive copy for a caller that draws them (ADRs 11588, 11667): `viewer_host::smaller`'s dialogue as it stands
//! at one moment, and what a person did in it. The caller is owed `QUORRA_OWED_SMALLER` whenever it is
//! another.

use viewer_host::native_window::NativeWindow;
use viewer_host::smaller::{CLOSE, Did, Id, Kind, Row, STOP, Shown};

use super::Window;
use crate::status::Status;

/// What is read of the dialogue: `QUORRA_SMALLER_*`. [`SmallerTextKind::Row`] and those after it are a
/// row's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum SmallerTextKind {
    /// The dialogue's title.
    Title = 0,
    /// The sentences over the rows, one on a line.
    About = 1,
    /// What is said under them.
    Says = 2,
    /// The button that goes on: to the next step, or to the place.
    Go = 3,
    /// The button that ends the work.
    Stop = 4,
    /// The button that puts the dialogue away.
    Close = 5,
    /// A row's name.
    Row = 6,
    /// What it comes to.
    Value = 7,
    /// The sentence under it.
    Sentence = 8,
    /// What stands in its line.
    Typed = 9,
    /// The whole row in one line, for a caller whose controls say nothing by themselves.
    Aloud = 10,
}

impl SmallerTextKind {
    /// The kind with this number.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Title,
            1 => Self::About,
            2 => Self::Says,
            3 => Self::Go,
            4 => Self::Stop,
            5 => Self::Close,
            6 => Self::Row,
            7 => Self::Value,
            8 => Self::Sentence,
            9 => Self::Typed,
            10 => Self::Aloud,
            _ => return None,
        })
    }
}

/// The dialogue as it stood when it was read.
#[derive(Debug, Clone)]
pub struct Smaller(Shown);

/// What a row is, in numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmallerRow {
    /// Which it is, the same as long as it is there: `viewer_host::smaller::Id::number`.
    pub id: u32,
    /// `QUORRA_SMALLER_KIND_*`.
    pub kind: u32,
    /// Whether it is open, chosen or ticked.
    pub on: bool,
    /// Which several one of several is of.
    pub of: u32,
    /// How many parts of the bar it has.
    pub slices: usize,
}

impl Smaller {
    /// How many rows there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.rows.len()
    }

    /// Whether there are none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.rows.is_empty()
    }

    /// Whether there is a file to save, and whether something is being worked out.
    #[must_use]
    pub const fn stands(&self) -> (bool, bool) {
        (self.0.good, self.0.works)
    }

    /// Whether the button that goes on asks for the place, and not for the next step.
    #[must_use]
    pub fn asks_where(&self) -> bool {
        self.0.asks_where()
    }

    /// The number of the row that has the keyboard first: as the dialogue comes up, and where the row that had
    /// it has gone.
    #[must_use]
    pub fn first(&self) -> u32 {
        self.0.first.number()
    }

    fn at(&self, row: usize) -> Result<&Row, Status> {
        self.0.rows.get(row).ok_or(Status::OutOfRange)
    }

    /// What the row at `row` is.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the rows.
    pub fn row(&self, row: usize) -> Result<SmallerRow, Status> {
        let row = self.at(row)?;
        Ok(SmallerRow {
            id: row.id.number(),
            kind: u32::from(row.kind.number()),
            on: row.kind.is_on(),
            of: match row.kind {
                Kind::Choice { of, .. } => u32::from(of),
                _ => 0,
            },
            slices: row.kind.slices().len(),
        })
    }

    /// How wide the part at `at` of the row at `row` is, of a thousand, and its colour, `0xRRGGBB`.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the rows or the parts.
    pub fn slice(&self, row: usize, at: usize) -> Result<(u32, u32), Status> {
        let slices = self.at(row)?.kind.slices();
        let slice = slices.get(at).ok_or(Status::OutOfRange)?;
        Ok((u32::from(slice.wide), slice.colour()))
    }

    /// The page that the row at `row` shows: which drawing it is, how wide and how high it is in dots, and the
    /// dots that are in sight, four bytes each. Nothing of it while there is none.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the rows, and [`Status::WrongKind`] for a row that shows no page.
    pub fn picture(&self, row: usize) -> Result<(u64, u32, u32, &[u8]), Status> {
        let Kind::Picture(picture) = &self.at(row)?.kind else {
            return Err(Status::WrongKind);
        };
        let (width, height, dots) = picture.in_sight().unwrap_or((0, 0, &[]));
        Ok((picture.number, width, height, dots))
    }

    /// The words of `part`, of the row at `row` where it is one of a row's.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the rows.
    pub fn text(&self, part: SmallerTextKind, row: usize) -> Result<String, Status> {
        Ok(match part {
            SmallerTextKind::Title => self.0.title.to_owned(),
            SmallerTextKind::About => self.0.about.join("\n"),
            SmallerTextKind::Says => self.0.says.clone(),
            SmallerTextKind::Go => self.0.go.to_owned(),
            SmallerTextKind::Stop => STOP.to_owned(),
            SmallerTextKind::Close => CLOSE.to_owned(),
            SmallerTextKind::Row => self.at(row)?.title.clone(),
            SmallerTextKind::Value => self.at(row)?.value.clone(),
            SmallerTextKind::Sentence => self.at(row)?.sentence.clone(),
            SmallerTextKind::Typed => self.at(row)?.kind.typed().to_owned(),
            SmallerTextKind::Aloud => self.at(row)?.aloud(),
        })
    }
}

impl Window {
    /// *Make Smaller…*: the dialogue is up, or a sentence is owed that says why it is not.
    pub fn smaller_open(&mut self) {
        self.make_smaller();
        self.settle();
    }

    /// The three steps of an archive copy of the document that is shown, once the level its reader set
    /// grants it: the dialogue is then up, or a sentence or a question is owed. They come in the place of the
    /// chooser that [`OwedKind::Archive`](crate::OwedKind::Archive) speaks of.
    pub fn archive_steps_open(&mut self) {
        self.choosing = None;
        self.state.archive_over = None;
        self.choose_the_archive_again();
        self.settle();
    }

    /// The dialogue as it is now.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where none is up.
    pub fn smaller(&self) -> Result<Smaller, Status> {
        let making = self.state.smaller.as_ref().ok_or(Status::NoAnswer)?;
        Ok(Smaller(making.shown()))
    }

    /// A person pressed the row `id`, or set it.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no dialogue is up, and [`Status::OutOfRange`] for a number no row has.
    pub fn smaller_pressed(&mut self, id: u32) -> Result<(), Status> {
        self.in_the_smaller(Did::Pressed(Id::numbered(id).ok_or(Status::OutOfRange)?))
    }

    /// `typed` stands in the line of the row `id`.
    ///
    /// # Errors
    ///
    /// [`Self::smaller_pressed`]'s.
    pub fn smaller_typed(&mut self, id: u32, typed: String) -> Result<(), Status> {
        let id = Id::numbered(id).ok_or(Status::OutOfRange)?;
        self.in_the_smaller(Did::Typed(id, typed))
    }

    /// The space bar or the pointer went down on the page that the row `id` shows, or was let go: it is in
    /// sight as it is now as long as it is held.
    ///
    /// # Errors
    ///
    /// [`Self::smaller_pressed`]'s.
    pub fn smaller_held(&mut self, id: u32, held: bool) -> Result<(), Status> {
        let id = Id::numbered(id).ok_or(Status::OutOfRange)?;
        self.in_the_smaller(Did::Held(id, held))
    }

    /// Escape: back from a page that is looked at to the rows, and whether that was all. Where it was not,
    /// the caller closes the dialogue.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no dialogue is up.
    pub fn smaller_back(&mut self) -> Result<bool, Status> {
        if self.state.smaller.is_none() {
            return Err(Status::NoAnswer);
        }
        let went = self.smaller_goes_back();
        self.settle();
        Ok(went)
    }

    /// What is being worked out is not wanted.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no dialogue is up.
    pub fn smaller_stopped(&mut self) -> Result<(), Status> {
        self.in_the_smaller(Did::Stopped)
    }

    fn in_the_smaller(&mut self, did: Did) -> Result<(), Status> {
        if self.state.smaller.is_none() {
            return Err(Status::NoAnswer);
        }
        self.smaller_did(did);
        self.settle();
        Ok(())
    }

    /// The person closed the dialogue: nothing of it is worked out any more, and its files are gone.
    pub fn smaller_closed(&mut self) {
        self.close_smaller();
        self.settle();
    }

    /// The button that goes on was pressed. Where [`Smaller::asks_where`] says so the file that is chosen is
    /// to be saved: [`Self::copy_name`] is then that copy's, and [`Self::save_copy`] writes it. The dialogue
    /// stays until it is written. Otherwise it is at its next step.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no dialogue is up, or its button is not to be pressed.
    pub fn smaller_goes(&mut self) -> Result<(), Status> {
        let up = self.state.smaller.as_ref();
        if !up.is_some_and(|up| up.shown().good) {
            return Err(Status::NoAnswer);
        }
        NativeWindow::smaller_goes(self);
        self.settle();
        Ok(())
    }
}
