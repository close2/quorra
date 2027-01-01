//! The dialogue of *Make Smaller…* and of the archive's three steps as the C++ side draws it (ADRs 11587,
//! 11667): `viewer_host::smaller`'s rows,
//! and what a person did in them.

use viewer_host::native_window::NativeWindow;
use viewer_host::smaller::{CLOSE, Did, Id, InRows, Row, STOP};

use super::Host;
use crate::bridge::ffi::{QtSmaller, QtSmallerRow};

impl Host {
    /// The dialogue as it is now.
    pub(crate) fn smaller(&self) -> QtSmaller {
        let shown = self.state.smaller.as_ref().map(InRows::shown);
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

    /// The button that goes on was pressed: the next step, or the place for the file.
    pub(crate) fn smaller_goes_on(&mut self) {
        self.smaller_goes();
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
