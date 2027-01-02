//! The dialogue of *Make Smaller…* and of the archive's three steps as the C++ side draws it (ADRs 11587,
//! 11667): `viewer_host::smaller`'s rows,
//! and what a person did in them.

use viewer_host::native_window::NativeWindow;
use viewer_host::smaller::{CLOSE, Did, Id, InRows, Kind, Row, STOP, Shown};

use super::Host;
use crate::bridge::ffi::{QtDrawing, QtSmaller, QtSmallerRow};

impl Host {
    /// The dialogue as it is now.
    pub(crate) fn smaller(&self) -> QtSmaller {
        stated_smaller(self.state.smaller.as_ref().map(InRows::shown))
    }

    /// A person pressed the row `id`, or set it.
    pub(crate) fn smaller_pressed(&mut self, id: u32) {
        if let Some(id) = Id::numbered(id) {
            self.smaller_did(Did::Pressed(id));
        }
    }

    /// `typed` stands in the row `id`.
    pub(crate) fn smaller_typed(&mut self, id: u32, typed: &str) {
        if let Some(id) = Id::numbered(id) {
            self.smaller_did(Did::Typed(id, typed.to_owned()));
        }
    }

    /// The key or the pointer is held down on the row `id`, or let go of.
    pub(crate) fn smaller_held(&mut self, id: u32, down: bool) {
        if let Some(id) = Id::numbered(id) {
            self.smaller_did(Did::Held(id, down));
        }
    }

    /// The page that is looked at, as it is now or as it will be.
    pub(crate) fn smaller_drawing(&self, original: bool) -> QtDrawing {
        stated_drawing(
            self.state.smaller.as_ref().map(InRows::shown).as_ref(),
            original,
        )
    }

    /// The person wants out of what it shows; whether there was a way back in it.
    pub(crate) fn smaller_goes_back(&mut self) -> bool {
        NativeWindow::smaller_goes_back(self)
    }

    /// What it works out is not wanted.
    pub(crate) fn smaller_stopped(&mut self) {
        self.smaller_did(Did::Stopped);
    }

    /// It was closed.
    pub(crate) fn smaller_closed(&mut self) {
        self.close_smaller();
    }

    /// The button that goes on was pressed: the next step, or the place for the file.
    pub(crate) fn smaller_goes_on(&mut self) {
        self.smaller_goes();
    }
}

/// The page that is looked at in the dialogue `shown`, as it is now where `original`, and as it will be;
/// without dots where there is none.
pub(crate) fn stated_drawing(shown: Option<&Shown>, original: bool) -> QtDrawing {
    let drawn = (shown.iter().flat_map(|shown| &shown.rows)).find_map(|row| match &row.kind {
        Kind::Picture(picture) => picture.drawn.as_ref(),
        _ => None,
    });
    drawn.map_or(
        QtDrawing {
            width: 0,
            height: 0,
            dots: Vec::new(),
        },
        |drawn| QtDrawing {
            width: drawn.width,
            height: drawn.height,
            dots: if original { &drawn.was } else { &drawn.is }.clone(),
        },
    )
}

/// The dialogue `shown`, or none.
pub(crate) fn stated_smaller(shown: Option<Shown>) -> QtSmaller {
    let up = shown.is_some();
    let (title, about, rows, says, good, works, go, first) = shown.map_or_default(|shown| {
        (
            shown.title.to_owned(),
            shown.about,
            shown.rows.iter().map(row).collect(),
            shown.says,
            shown.good,
            shown.works,
            shown.go,
            shown.first.number(),
        )
    });
    QtSmaller {
        up,
        title,
        about,
        rows,
        says,
        good,
        works,
        go: go.to_owned(),
        first,
        stop: STOP.to_owned(),
        close: CLOSE.to_owned(),
    }
}

fn row(row: &Row) -> QtSmallerRow {
    let slices = row.kind.slices();
    QtSmallerRow {
        id: row.id.number(),
        kind: row.kind.number(),
        on: row.kind.is_on(),
        of: match row.kind {
            Kind::Choice { of, .. } => of,
            _ => 0,
        },
        wide: slices.iter().map(|slice| slice.wide).collect(),
        shades: slices.iter().map(|slice| slice.colour()).collect(),
        typed: row.kind.typed().to_owned(),
        title: row.title.clone(),
        value: row.value.clone(),
        sentence: row.sentence.clone(),
        drawing: match &row.kind {
            Kind::Picture(picture) => picture.number,
            _ => 0,
        },
    }
}
