//! The keyboard in the side panel's list: which row it is on, and what a key does there.
//!
//! The toolkit windows get this from their list widgets; this window draws its own rows, so it moves
//! among them itself, by the same rule (ADR 10758 point 5): a click leaves the keyboard in the list,
//! Enter goes where the row leads and gives it to the page.

use viewer_core::Moment;
use viewer_host::panel::RowAction;

use super::{
    Act, Content, EVERY_ROW, Hit, MARKER, Marker, ROW_HEIGHT, Row, SCATTER_SIDE, Sidebar, TABS,
    TEXT_SIZE, Tab,
};

/// What a key asks of the list the keyboard is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// The row above.
    Up,
    /// The row below.
    Down,
    /// As many rows up as the list shows.
    PageUp,
    /// As many rows down as the list shows.
    PageDown,
    /// The first row.
    First,
    /// The last row.
    Last,
    /// Shows what is under the row.
    Open,
    /// Hides what is under the row.
    Close,
    /// What a click on the row does, and a layer's switch.
    Act,
}

impl Hit {
    /// Whether it shows another place of the document, and Enter so gives the keyboard to the page.
    #[must_use]
    pub const fn goes_there(&self) -> bool {
        match self {
            Self::Activate(object) => RowAction::Activate(*object).goes_there(),
            Self::Change(action) => action.goes_there(),
            Self::GoTo(_) => true,
            Self::Extract(_) | Self::SetGroup { .. } | Self::Redraw | Self::Nothing => false,
        }
    }
}

impl Sidebar {
    /// Whether the keys go to the list.
    #[must_use]
    pub const fn has_the_keyboard(&self) -> bool {
        self.shown && self.keyboard
    }

    /// Gives the list the keyboard.
    pub const fn take_the_keyboard(&mut self) {
        self.keyboard = true;
    }

    /// Gives the keyboard back to the page. The row it was on is kept for when it returns.
    pub const fn leave_the_keyboard(&mut self) {
        self.keyboard = false;
    }

    /// Says whether the outline is still being read, when an empty one is not yet an answer about the
    /// document.
    pub const fn outline_being_read(&mut self, reading: bool) {
        self.reading_the_outline = reading;
    }

    /// Why the list of `tab` is empty, where it is: what its name is dimmed for.
    ///
    /// Judged from what the host has asked for already. The pages are never judged, since they are
    /// counted only while they are shown.
    #[must_use]
    pub fn why_empty(&self, tab: Tab, content: Content<'_>) -> Option<&'static str> {
        let empty = match tab {
            Tab::Contents => content.outline.items.is_empty() && !self.reading_the_outline,
            Tab::Layers => content.layers.is_empty(),
            Tab::Files => {
                content.collection.is_none()
                    && content.attachments.is_empty()
                    && content.external_files.is_empty()
            }
            Tab::Articles => content.articles.is_empty(),
            Tab::Comments => self.no_comments,
            Tab::Finds => self.no_finds,
            Tab::Pages | Tab::Document => false,
        };
        tab.nothing().filter(|_| empty)
    }

    /// Does what a key asks of the list, bringing the row it ends on into sight.
    pub fn step(&mut self, step: Step, content: Content<'_>, height: u32, scale: f32) -> Hit {
        let rows = self.places(content);
        let Some(last) = rows.len().checked_sub(1) else {
            return Hit::Nothing;
        };
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's height in pixels, which is thousands"
        )]
        let shown = height as f32 / scale.max(0.01) - TABS;
        let at = self.cursor.map(|at| at.min(last));
        let to = match (step, at) {
            (Step::First, _) | (Step::Down | Step::PageDown | Step::Up | Step::PageUp, None) => 0,
            (Step::Last, _) => last,
            (Step::Up, Some(at)) => at.saturating_sub(1),
            (Step::Down, Some(at)) => at.saturating_add(1).min(last),
            (Step::PageUp, Some(at)) => a_page_from(&rows, at, shown, false),
            (Step::PageDown, Some(at)) => a_page_from(&rows, at, shown, true),
            (Step::Open | Step::Close | Step::Act, None) => return Hit::Nothing,
            (Step::Open | Step::Close | Step::Act, Some(at)) => {
                self.cursor = Some(at);
                return rows
                    .into_iter()
                    .nth(at)
                    .map_or(Hit::Nothing, |place| self.act_on(step, place.row));
            }
        };
        self.cursor = Some(to);
        if let Some(place) = rows.get(to) {
            // `places` measures from the top of the list as it is scrolled now.
            let below = place.top + place.tall - shown;
            let by = if place.top < 0.0 {
                place.top
            } else {
                below.clamp(0.0, place.top)
            };
            self.scroll(by, content, height, scale);
        }
        Hit::Redraw
    }

    /// What opening, closing or acting on one row does.
    fn act_on(&mut self, step: Step, row: Row) -> Hit {
        match (step, row.marker) {
            (Step::Open | Step::Close, Marker::Disclosure { id, open })
                if open != (step == Step::Open) =>
            {
                self.disclose(id);
                Hit::Redraw
            }
            (Step::Open | Step::Close, Marker::Line { at, open })
                if open != (step == Step::Open) =>
            {
                self.disclose_line(at);
                Hit::Redraw
            }
            (Step::Open | Step::Close, Marker::Known { at, open })
                if open != (step == Step::Open) =>
            {
                self.disclose_known(at);
                Hit::Redraw
            }
            (
                Step::Act,
                Marker::Switch {
                    on, locked: false, ..
                },
            ) => row
                .group
                .map_or(Hit::Nothing, |group| Hit::SetGroup { group, on: !on }),
            (Step::Act, Marker::Known { at, .. }) if row.act == Act::None => {
                self.disclose_known(at);
                Hit::Redraw
            }
            (Step::Act, _) => row.act.into(),
            _ => Hit::Nothing,
        }
    }

    /// Whether *What I Changed* is on the screen: the tab it stands in is in front.
    #[must_use]
    pub const fn shows_the_changes(&self) -> bool {
        self.shown && matches!(self.tab, Tab::Document)
    }

    /// The lines of *What I Changed* with a picture that a window `height` device pixels high shows, from
    /// the top.
    #[must_use]
    pub fn steps_in_sight(&self, content: Content<'_>, height: u32, scale: f32) -> Vec<Moment> {
        if !self.shows_the_changes() {
            return Vec::new();
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window height in pixels, which is thousands and not billions"
        )]
        let shown = self.units_shown(height as f32, scale);
        self.rows(content, shown)
            .into_iter()
            .filter(|listed| listed.row.step != super::Room::None)
            .filter_map(|listed| listed.row.line)
            .collect()
    }

    /// Which line of *What I Changed* the keyboard is on, or beneath.
    #[must_use]
    pub fn line(&self, content: Content<'_>) -> Option<Moment> {
        let at = self.cursor.filter(|_| self.shows_the_changes())?;
        self.rows(content, EVERY_ROW)
            .into_iter()
            .nth(at)
            .and_then(|listed| listed.row.line)
    }

    /// The list is another one now: the keyboard stays on `line`, wherever that is in it.
    pub fn follow_the_line(
        &mut self,
        line: Option<Moment>,
        content: Content<'_>,
        height: u32,
        scale: f32,
    ) {
        self.hovered = None;
        if line.is_some() {
            self.cursor = self
                .rows(content, EVERY_ROW)
                .iter()
                .position(|listed| listed.row.line == line);
        }
        // A list that has become shorter is not left scrolled past its end.
        self.scroll(0.0, content, height, scale);
    }

    /// Shows *What I Changed* from its heading, with the keyboard on its newest line (ADR 11280).
    pub fn enter_the_changes(&mut self, content: Content<'_>, height: u32, scale: f32) {
        self.show(Tab::Document);
        self.keyboard = true;
        let rows = self.places(content);
        let Some(newest) = rows.iter().position(|place| place.row.line.is_some()) else {
            return;
        };
        self.cursor = Some(newest);
        let heading = rows
            .get(newest.saturating_sub(2))
            .map_or(0.0, |place| place.top);
        self.scroll(heading, content, height, scale);
    }

    /// The list that holds *What I Changed* in words, while the keyboard is in it.
    ///
    /// The other lists are a document's own, which its structure and its pages say as well; this one is
    /// said nowhere else.
    #[must_use]
    pub fn aloud(&self, content: Content<'_>) -> Option<viewer_accessibility::Asked> {
        if self.has_the_keyboard() && self.shows_pages() {
            return self.pages_aloud(content);
        }
        if !self.has_the_keyboard() || !self.shows_the_changes() {
            return None;
        }
        let parts = self
            .rows(content, EVERY_ROW)
            .into_iter()
            .map(|listed| {
                let mut words = listed.row.label;
                if let Some(detail) = listed.row.detail {
                    words.push_str(", ");
                    words.push_str(&detail);
                }
                viewer_accessibility::Part::Row {
                    chosen: self.cursor == Some(listed.index),
                    words,
                }
            })
            .collect();
        Some(viewer_accessibility::Asked {
            title: self.tab.label().to_owned(),
            parts,
        })
    }

    /// The rows the keyboard moves among, each with where it is: logical pixels from the foot of the
    /// tabs, as the list is scrolled now.
    fn places(&self, content: Content<'_>) -> Vec<Place> {
        if self.scattering(content) {
            let (placed, _) = self.scatter_places(content, 1.0);
            return placed
                .into_iter()
                .map(|(row, _, y)| Place {
                    row,
                    top: y - TABS,
                    tall: SCATTER_SIDE + MARKER,
                })
                .collect();
        }
        let unit = TEXT_SIZE * ROW_HEIGHT;
        self.rows(content, EVERY_ROW)
            .into_iter()
            .map(|listed| {
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "a place in a list and a row's height, both in row heights"
                )]
                let (top, tall) = (listed.top as f32 * unit, listed.row.units as f32 * unit);
                Place {
                    row: listed.row,
                    top: top - self.scrolled(),
                    tall,
                }
            })
            .collect()
    }
}

/// One row the keyboard can be on.
struct Place {
    /// The row.
    row: Row,
    /// Its top, in logical pixels from the foot of the tabs.
    top: f32,
    /// Its height in the same.
    tall: f32,
}

/// The row a page of the list away from `at`: the last one a list `shown` high would still show whole
/// with `at` at its other end, and always at least the next.
fn a_page_from(rows: &[Place], at: usize, shown: f32, down: bool) -> usize {
    let Some(from) = rows.get(at) else {
        return at;
    };
    let near = |place: &Place| {
        if down {
            place.top + place.tall - from.top <= shown
        } else {
            from.top + from.tall - place.top <= shown
        }
    };
    let last = rows.len().saturating_sub(1);
    if down {
        rows.iter()
            .rposition(near)
            .unwrap_or(at)
            .max(at.saturating_add(1))
            .min(last)
    } else {
        rows.iter()
            .position(near)
            .unwrap_or(at)
            .min(at.saturating_sub(1))
    }
}

impl From<Act> for Hit {
    fn from(act: Act) -> Self {
        match act {
            Act::Activate(object) => Self::Activate(object),
            Act::Extract(name) => Self::Extract(name),
            Act::GoTo(page) => Self::GoTo(page),
            Act::Change(action) => Self::Change(action),
            Act::None => Self::Nothing,
        }
    }
}
