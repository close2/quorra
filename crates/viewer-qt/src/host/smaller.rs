//! The dialogue of *Make Smaller…* as the C++ side draws it (ADR 11587): `viewer_host::smaller`'s rows,
//! and what a person did in them.

use viewer_host::clean::Copying;
use viewer_host::native_window::NativeWindow;
use viewer_host::smaller::{CLOSE, Did, GO, Id, Making, Row, STOP, Shown};

use super::Host;
use crate::bridge::ffi::{QtSmaller, QtSmallerRow};

impl Host {
    /// The dialogue as it is now.
    pub(crate) fn smaller(&self) -> QtSmaller {
        stated_smaller(self.state.smaller.as_ref().map(Making::shown))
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

    /// What it works out is not wanted.
    pub(crate) fn smaller_stopped(&mut self) {
        self.smaller_did(Did::Stopped);
    }

    /// It was closed.
    pub(crate) fn smaller_closed(&mut self) {
        self.close_smaller();
    }

    /// The file that is chosen is to be saved: the place is asked for next.
    pub(crate) fn smaller_goes(&mut self) {
        self.ask_for_a_copy(Some(Copying::Smaller));
    }
}

/// The dialogue `shown`, or none.
pub(crate) fn stated_smaller(shown: Option<Shown>) -> QtSmaller {
    let up = shown.is_some();
    let (title, about, rows, says, good, works) = shown.map_or_default(|shown| {
        (
            shown.title.to_owned(),
            shown.about,
            shown.rows.iter().map(row).collect(),
            shown.says,
            shown.good,
            shown.works,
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
        go: GO.to_owned(),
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
            viewer_host::smaller::Kind::Choice { of, .. } => of,
            _ => 0,
        },
        wide: slices.iter().map(|slice| slice.wide).collect(),
        shades: slices.iter().map(|slice| slice.colour()).collect(),
        typed: row.kind.typed().to_owned(),
        title: row.title.clone(),
        value: row.value.clone(),
        sentence: row.sentence.clone(),
    }
}
