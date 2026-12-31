//! What stands beside the words in this window's find bar, and the list of every find, drawn by the window
//! itself (ADR 11481).
//!
//! What they hold and say is [`viewer_host::find_list`]'s. A row of the list is one line, as tall as every
//! other, so that where a row is needs nothing measured: the find is always whole in it, and as much of
//! the words round it as there is room for.

use pdf_font::shaping::Label;
use pdf_render::{Color, DisplayList};
use viewer_accessibility::{Asked, Part};
use viewer_host::answering::Answering;
use viewer_host::find_list::{FindList, LIST, Row, SAME_CAPITALS, Shown, WHOLE_WORDS};

use super::commands::{Rectangle, within};
use super::comments::{LEADING, SPOKEN, tail};
use super::{
    BACKGROUND, Chrome, DIMMED, EDGE, FIND_BACKGROUND, FIND_FIELD, FIND_HEIGHT, FIND_INK,
    FIND_NOTE, FindBar, HOVER, PANEL_WIDTH, RESTRICTION_CURSOR, Style, TABS, TEXT_SIZE, elide,
    rectangle, wrap,
};

/// The space round things, in logical pixels.
const GAP: f32 = 6.0;
/// How tall a row is.
const ROW: f32 = 24.0;
/// How many lines what could not be searched is given.
const LAST_LINES: usize = 5;
/// A window narrower than this has the switches in a row of their own, under the words.
const ONE_ROW: f32 = 900.0;
/// The part of a row the words before a find keep where those after it would take the rest.
const BEFORE: f32 = 0.35;

const BOLD: Style = Style {
    bold: true,
    italic: false,
};

/// What of the find bar can have the keyboard or a press.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FindPart {
    /// The words looked for.
    #[default]
    Words,
    /// The switch *Whole words*.
    WholeWords,
    /// The switch *Same capitals*.
    SameCapitals,
    /// The way to the list.
    List,
}

impl FindPart {
    /// Those beside the words, in the order they stand.
    const BESIDE: [Self; 3] = [Self::WholeWords, Self::SameCapitals, Self::List];

    /// The next one Tab goes to, or the one before.
    #[must_use]
    pub const fn after(self, backward: bool) -> Self {
        match (self, backward) {
            (Self::Words, false) | (Self::SameCapitals, true) => Self::WholeWords,
            (Self::WholeWords, false) | (Self::List, true) => Self::SameCapitals,
            (Self::SameCapitals, false) | (Self::Words, true) => Self::List,
            (Self::List, false) | (Self::WholeWords, true) => Self::Words,
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Words => "Find",
            Self::WholeWords => WHOLE_WORDS,
            Self::SameCapitals => SAME_CAPITALS,
            Self::List => LIST,
        }
    }
}

impl FindBar {
    /// Whether this is a switch, and then whether it is on.
    const fn on(&self, part: FindPart) -> Option<bool> {
        match part {
            FindPart::WholeWords => Some(self.matching.whole_words),
            FindPart::SameCapitals => Some(self.matching.same_capitals),
            FindPart::Words | FindPart::List => None,
        }
    }

    /// How many rows it stands in, in a window `wide` logical pixels wide.
    fn rows(wide: f32) -> f32 {
        if wide < ONE_ROW { 2.0 } else { 1.0 }
    }

    /// How much of the window's top the bar covers, in device pixels: nothing while it is hidden.
    #[must_use]
    pub fn covers(&self, width: u32, scale: f32) -> f32 {
        if self.shown {
            FIND_HEIGHT * scale * Self::rows(logical(width, scale))
        } else {
            0.0
        }
    }

    /// Where the switches and the way to the list stand, in logical pixels of the bar.
    fn beside(chrome: &Chrome, wide: f32) -> Vec<(Rectangle, FindPart)> {
        let mut all = Vec::new();
        let mut left = 10.0;
        let top = FIND_HEIGHT * (Self::rows(wide) - 1.0) + 3.0;
        for part in FindPart::BESIDE {
            let box_wide = if part == FindPart::List {
                0.0
            } else {
                TEXT_SIZE + 4.0
            };
            let each =
                chrome.width(part.name(), TEXT_SIZE, Style::default()) + box_wide + 2.0 * GAP;
            all.push(((left, top, each, FIND_HEIGHT - 6.0), part));
            left += each + 4.0;
        }
        if Self::rows(wide) < 2.0 {
            // At the right end, where the words' row has room for them.
            let by = wide - left - 6.0;
            for ((from, ..), _) in &mut all {
                *from += by;
            }
        }
        all
    }

    /// What of the bar is at `at`, in device pixels of the bar in a window this wide.
    #[must_use]
    pub fn part_at(
        &self,
        chrome: &Chrome,
        at: (f32, f32),
        width: u32,
        scale: f32,
    ) -> Option<FindPart> {
        if !self.shown || !(0.0..self.covers(width, scale)).contains(&at.1) {
            return None;
        }
        let at = (at.0 / scale, at.1 / scale);
        Some(
            Self::beside(chrome, logical(width, scale))
                .into_iter()
                .find(|(place, _)| within(*place, at))
                .map_or(FindPart::Words, |(_, part)| part),
        )
    }

    /// The bar, in device pixels of the window.
    ///
    /// At the top, across the whole width including the sidebar's — a find bar is about the
    /// document rather than about the page area, which is where both native hosts put theirs
    /// (a `GtkSearchBar` above the pane, a `QToolBar` under the title).
    #[must_use]
    pub fn draw(&self, chrome: &Chrome, width: u32, scale: f32) -> Option<DisplayList> {
        let wide = logical(width, scale);
        let beside = Self::beside(chrome, wide);
        let rows = Self::rows(wide);
        let ends = match beside.first() {
            Some(((left, ..), _)) if rows < 2.0 => left - GAP,
            _ => wide - GAP,
        };
        let note = self.said();
        let mut list = self.draw_with(chrome, (width, scale), "Find:", (&note, ends, rows))?;
        for (place, part) in beside {
            self.draw_beside(&mut list, chrome, place, part, scale);
        }
        Some(list)
    }

    /// The number of the finds and the page of the one gone to; before there is a number, how the search
    /// is getting on.
    fn said(&self) -> String {
        if self.count.is_empty() {
            self.note.clone()
        } else if self.went && !self.note.is_empty() {
            format!("{}, {}", self.count, self.note)
        } else {
            self.count.clone()
        }
    }

    fn draw_beside(
        &self,
        list: &mut DisplayList,
        chrome: &Chrome,
        (left, top, wide, tall): Rectangle,
        part: FindPart,
        scale: f32,
    ) {
        let mut fill = |inset: f32, colour| {
            rectangle(
                list,
                (
                    (left + inset) * scale,
                    (top + inset) * scale,
                    (wide - 2.0 * inset) * scale,
                    (tall - 2.0 * inset) * scale,
                ),
                colour,
            );
        };
        // Which has the keyboard is a frame twice as thick, so that it does not hang on a shade.
        if self.part == part {
            fill(0.0, FIND_INK);
            fill(2.0, FIND_BACKGROUND);
        } else {
            fill(0.0, FIND_NOTE);
            fill(1.0, FIND_BACKGROUND);
        }
        let mut words = left + GAP;
        if let Some(on) = self.on(part) {
            let side = TEXT_SIZE - 1.0;
            let down = top + (tall - side) * 0.5;
            for (inset, colour) in [
                (0.0, Some(FIND_INK)),
                (1.0, Some(FIND_FIELD)),
                (3.0, on.then_some(FIND_INK)),
            ] {
                if let Some(colour) = colour {
                    rectangle(
                        list,
                        (
                            (words + inset) * scale,
                            (down + inset) * scale,
                            (side - 2.0 * inset) * scale,
                            (side - 2.0 * inset) * scale,
                        ),
                        colour,
                    );
                }
            }
            words += TEXT_SIZE + 4.0;
        }
        chrome.text(
            list,
            part.name(),
            (words * scale, (top + tall * 0.5 + TEXT_SIZE * 0.35) * scale),
            TEXT_SIZE * scale,
            Style::default(),
            FIND_INK,
        );
    }

    /// The bar in words, while it is up.
    #[must_use]
    pub fn aloud(&self) -> Option<Asked> {
        if !self.shown {
            return None;
        }
        let mut parts = vec![
            Part::Entry {
                name: "Find in the Document".to_owned(),
                shows: self.needle.clone(),
                password: false,
            },
            Part::Status(self.said()),
        ];
        parts.extend(FindPart::BESIDE.map(|part| Part::Row {
            words: match self.on(part) {
                Some(true) => format!("{}, on", part.name()),
                Some(false) => format!("{}, off", part.name()),
                None => part.name().to_owned(),
            },
            chosen: self.part == part,
        }));
        Some(Asked {
            title: "Find".to_owned(),
            parts,
        })
    }
}

/// A window's width in logical pixels.
fn logical(width: u32, scale: f32) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a window's width in pixels, which is thousands"
    )]
    let wide = width as f32;
    wide / scale.max(0.01)
}

/// What a drawing of the list needs besides its own state.
#[derive(Clone, Copy)]
#[expect(
    missing_debug_implementations,
    reason = "it borrows a viewer, which has none"
)]
pub struct SeenFinds<'a> {
    /// The list.
    pub list: &'a FindList,
    /// What names its pages.
    pub viewer: &'a dyn Answering,
    /// How tall the panel is, in device pixels.
    pub height: u32,
    /// Device pixels for each logical one.
    pub scale: f32,
}

/// Where the list is scrolled, and what is pointed at.
#[derive(Debug, Clone, Default)]
pub struct FindsPane {
    /// In logical pixels.
    scroll: f32,
    rows: usize,
    hovered: Option<usize>,
    /// What stands under the list, in lines, and so how much room it takes.
    last: Vec<Label>,
}

/// Where the rows begin, below the line of what there is, in logical pixels.
const HEAD: f32 = TABS + GAP + TEXT_SIZE * LEADING * 2.0 + GAP;

#[expect(
    clippy::cast_precision_loss,
    reason = "a list bounded at a hundred thousand finds"
)]
fn down_to(row: usize) -> f32 {
    row as f32 * ROW
}

impl FindsPane {
    /// Brought up to the list. The first row in sight stays where it is, whatever is found above it.
    pub fn follow(&mut self, chrome: &Chrome, list: &mut FindList, viewer: &dyn Answering) {
        for change in list.take_changes() {
            let above = down_to(change.at.saturating_add(change.removed)) <= self.scroll;
            if above && self.scroll > 0.0 {
                self.scroll += down_to(change.added) - down_to(change.removed);
            }
        }
        self.rows = list.rows().len();
        self.last = wrap(
            chrome,
            &list.last_line(viewer),
            TEXT_SIZE,
            PANEL_WIDTH - 2.0 * GAP,
        )
        .into_iter()
        .take(LAST_LINES)
        .collect();
    }

    /// How much of the panel's foot the last line takes, in logical pixels.
    fn foot(&self) -> f32 {
        if self.last.is_empty() {
            return 0.0;
        }
        #[expect(clippy::cast_precision_loss, reason = "a handful of lines")]
        let lines = self.last.len() as f32;
        lines * TEXT_SIZE * LEADING + 2.0 * GAP
    }

    fn room(&self, height: u32, scale: f32) -> f32 {
        #[expect(clippy::cast_precision_loss, reason = "a window's height")]
        let tall = height as f32 / scale;
        (tall - HEAD - self.foot()).max(0.0)
    }

    /// Scrolls by `by` logical pixels, to the ends of the list and no further.
    pub fn scroll(&mut self, by: f32, height: u32, scale: f32) {
        let furthest = (down_to(self.rows) - self.room(height, scale)).max(0.0);
        self.scroll = (self.scroll + by).clamp(0.0, furthest);
    }

    /// Scrolls no further than brings row `at` whole into sight.
    pub fn bring(&mut self, at: usize, height: u32, scale: f32) {
        let top = down_to(at);
        self.scroll = self
            .scroll
            .max(top + ROW - self.room(height, scale))
            .min(top);
        self.scroll(0.0, height, scale);
    }

    /// The row at `at`, in device pixels of the panel this tall.
    #[must_use]
    pub fn on(&self, at: (f32, f32), height: u32, scale: f32) -> Option<usize> {
        let down = at.1 / scale - HEAD;
        if !(0.0..self.room(height, scale)).contains(&down) {
            return None;
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "at or below the list's top, and the list is bounded"
        )]
        let row = ((down + self.scroll) / ROW) as usize;
        (row < self.rows).then_some(row)
    }

    /// Whether what is lit under the pointer changed.
    pub fn hover(&mut self, on: Option<usize>) -> bool {
        std::mem::replace(&mut self.hovered, on) != on
    }

    /// Draws it into the panel's own list, under the strip of tabs.
    pub fn draw(&self, into: &mut DisplayList, chrome: &Chrome, seen: SeenFinds<'_>) {
        let scale = seen.scale;
        let foot = HEAD + self.room(seen.height, scale);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "never negative, and the list is bounded"
        )]
        let from = (self.scroll / ROW) as usize;
        for at in from..self.rows {
            let top = HEAD + down_to(at) - self.scroll;
            if top > foot {
                break;
            }
            if let Some(row) = seen.list.row(seen.viewer, at) {
                self.draw_row(into, chrome, &row, (at, top), seen);
            }
        }
        self.draw_round(into, chrome, seen, foot);
    }

    fn draw_row(
        &self,
        into: &mut DisplayList,
        chrome: &Chrome,
        row: &Row,
        (at, top): (usize, f32),
        seen: SeenFinds<'_>,
    ) {
        let scale = seen.scale;
        let wide = PANEL_WIDTH - 1.0;
        let whole = (0.0, top * scale, wide * scale, ROW * scale);
        let size = TEXT_SIZE * scale;
        let baseline = (top + ROW * 0.5 + TEXT_SIZE * 0.35) * scale;
        let shown = match row {
            Row::Heading(page) => {
                rectangle(into, (0.0, whole.1, whole.2, scale), EDGE);
                let page = elide(chrome, page, size, BOLD, (wide - 2.0 * GAP) * scale);
                chrome.text(
                    into,
                    &page,
                    (GAP * scale, baseline),
                    size,
                    BOLD,
                    Color::BLACK,
                );
                return;
            }
            Row::Find(shown) => shown,
        };
        if seen.list.current() == Some(at) {
            rectangle(into, whole, RESTRICTION_CURSOR);
        } else if self.hovered == Some(at) {
            rectangle(into, whole, HOVER);
        }
        let left = 2.0 * GAP * scale;
        draw_find(
            into,
            chrome,
            shown,
            (left, baseline, wide * scale - left - GAP * scale),
            scale,
        );
    }

    /// What stays: the line over the list and the one under it. Drawn last, over rows that are scrolled
    /// half under them.
    fn draw_round(&self, into: &mut DisplayList, chrome: &Chrome, seen: SeenFinds<'_>, foot: f32) {
        let scale = seen.scale;
        let wide = PANEL_WIDTH * scale;
        let status: Vec<Label> = wrap(
            chrome,
            &seen.list.status(),
            TEXT_SIZE,
            PANEL_WIDTH - 2.0 * GAP,
        )
        .into_iter()
        .take(2)
        .collect();
        for (top, tall, words, colour) in [
            (TABS, HEAD - TABS, &status, DIMMED),
            (foot, self.foot(), &self.last, Color::BLACK),
        ] {
            if words.is_empty() {
                continue;
            }
            rectangle(into, (0.0, top * scale, wide, tall * scale), BACKGROUND);
            let edge = if top > TABS { top } else { top + tall };
            rectangle(into, (0.0, edge * scale - scale, wide, scale), EDGE);
            let mut baseline = top + GAP + TEXT_SIZE;
            for line in words {
                chrome.label(
                    into,
                    line,
                    (GAP * scale, baseline * scale),
                    TEXT_SIZE * scale,
                    Style::default(),
                    colour,
                );
                baseline += TEXT_SIZE * LEADING;
            }
        }
    }

    /// The list in words round the row the keyboard is on.
    #[must_use]
    pub fn aloud(&self, list: &FindList, viewer: &dyn Answering) -> Asked {
        let current = list.current().unwrap_or(0);
        let from = current.saturating_sub(SPOKEN);
        let to = current.saturating_add(SPOKEN).min(list.rows().len());
        let mut parts: Vec<Part> = (from..to)
            .filter_map(|at| {
                Some(Part::Row {
                    chosen: list.current() == Some(at),
                    words: match list.row(viewer, at)? {
                        Row::Heading(page) => page,
                        Row::Find(shown) => shown.spoken,
                    },
                })
            })
            .collect();
        let beneath = list.last_line(viewer);
        if !beneath.is_empty() {
            parts.push(Part::Status(beneath));
        }
        Asked {
            title: format!("Finds, {}", list.status()),
            parts,
        }
    }
}

/// `cut`, which is the end of `all`, less the word it begins in the middle of, and with a mark that there
/// is more.
fn from_a_whole_word(cut: String, all: &str) -> String {
    if cut.len() == all.len() {
        return cut;
    }
    match cut.split_once(' ') {
        Some((_, whole)) => format!("\u{2026}{whole}"),
        None => cut,
    }
}

/// A find in bold and underlined among as many of its words as `room` holds, in device pixels.
fn draw_find(
    into: &mut DisplayList,
    chrome: &Chrome,
    shown: &Shown,
    (left, baseline, room): (f32, f32, f32),
    scale: f32,
) {
    let size = TEXT_SIZE * scale;
    let plain = Style::default();
    let found = elide(chrome, &shown.found, size, BOLD, room);
    let rest = (room - chrome.width(&found, size, BOLD)).max(0.0);
    let after = chrome.width(&shown.after, size, plain);
    let cut = tail(
        chrome,
        &shown.before,
        size,
        (rest - after).max(rest * BEFORE),
    );
    let before = from_a_whole_word(cut, &shown.before);
    let rest = (rest - chrome.width(&before, size, plain)).max(0.0);
    let after = elide(chrome, &shown.after, size, plain, rest);
    // A line that reads from the right has the words before the find to the right of it.
    let (first, second) = if Label::new(&found).right_to_left() {
        (&after, &before)
    } else {
        (&before, &after)
    };
    let from = chrome.text(into, first, (left, baseline), size, plain, Color::BLACK);
    let to = chrome.text(into, &found, (from, baseline), size, BOLD, Color::BLACK);
    rectangle(
        into,
        (from, baseline + 2.0 * scale, to - from, scale.max(1.0)),
        Color::BLACK,
    );
    chrome.text(into, second, (to, baseline), size, plain, Color::BLACK);
}

#[cfg(test)]
mod tests {
    use super::{Chrome, FIND_HEIGHT, FindBar, FindPart, FindsPane, HEAD, ROW};

    /// Every part of the bar can be pressed in a wide window and in a narrow one, where the switches stand
    /// in a row of their own inside the window.
    #[test]
    fn every_part_has_a_place_at_every_width() {
        let chrome = Chrome::compiled_in_only().expect("the compiled-in faces");
        let bar = FindBar {
            shown: true,
            ..FindBar::default()
        };
        for (width, scale, rows) in [(1400, 1.0, 1.0), (360, 1.0, 2.0), (720, 2.0, 2.0)] {
            assert!((bar.covers(width, scale) - FIND_HEIGHT * scale * rows).abs() < 0.01);
            let wide = super::logical(width, scale);
            for ((left, top, across, down), part) in FindBar::beside(&chrome, wide) {
                assert!(left >= 0.0 && left + across <= wide, "{part:?} at {width}");
                let middle = ((left + across * 0.5) * scale, (top + down * 0.5) * scale);
                assert_eq!(bar.part_at(&chrome, middle, width, scale), Some(part));
            }
            let words = (100.0 * scale, 10.0 * scale);
            assert_eq!(
                bar.part_at(&chrome, words, width, scale),
                Some(FindPart::Words)
            );
            let below = (10.0, bar.covers(width, scale) + 1.0);
            assert_eq!(bar.part_at(&chrome, below, width, scale), None);
        }
    }

    #[test]
    fn tab_goes_round_the_bar_and_back() {
        for backward in [false, true] {
            let mut part = FindPart::default();
            let mut seen = vec![part];
            for _ in 0..3 {
                part = part.after(backward);
                assert!(!seen.contains(&part));
                seen.push(part);
            }
            assert_eq!(part.after(backward), FindPart::Words);
        }
    }

    /// The last of fifty thousand rows is brought whole into sight and is what a press there is on.
    #[test]
    fn a_far_row_is_brought_into_sight() {
        let mut pane = FindsPane {
            rows: 50_000,
            ..FindsPane::default()
        };
        let height = 600;
        pane.bring(49_999, height, 1.0);
        let foot = HEAD + pane.room(height, 1.0) - ROW * 0.5;
        assert_eq!(pane.on((10.0, foot), height, 1.0), Some(49_999));
        pane.bring(0, height, 1.0);
        assert_eq!(pane.on((10.0, HEAD + 1.0), height, 1.0), Some(0));
        assert_eq!(pane.on((10.0, HEAD - 1.0), height, 1.0), None);
    }
}
