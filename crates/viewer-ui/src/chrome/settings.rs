//! The dialogue of settings, drawn (ADR 11346).
//!
//! What it holds is `viewer_host::settings_dialogue`'s: this card draws the rows of one page, keeps the
//! row the keys are on in sight, and says what a key or a press did in it. A change holds as it is made,
//! so there is nothing here to take them in with.

use std::ops::Range;

use pdf_font::shaping::Label;
use pdf_render::{Color, DisplayList};
use viewer_accessibility::{Asked, Part};
use viewer_host::kept_settings::Name;
use viewer_host::settings_dialogue::{Given, Holds, Page, Row, Which};
use winit::keyboard::{Key, NamedKey};

use super::{
    CARD_INK, CARD_PADDING, CARD_PAPER, Chrome, DIMMED, PASSWORD_FIELD, RESTRICTION_CURSOR, Style,
    TEXT_SIZE, dimmed, rectangle, wrap,
};

/// How wide the card is, in logical pixels, where the window is wider.
const WIDTH: f32 = 640.0;

/// How far one line is from the next, in letters' sizes.
const STEP: f32 = 1.4;

/// What bold letters take beyond the plain ones [`wrap`] measures by.
const BOLDER: f32 = 1.1;

const BOLD: Style = Style {
    bold: true,
    italic: false,
};

const PLAIN: Style = Style {
    bold: false,
    italic: false,
};

/// The button that takes the card down.
const CLOSE: &str = "Close";

/// The keys, as the card's last lines say them.
const KEYS: &str = "↑ ↓ row   ·   ← → change   ·   Enter writes   ·   Escape closes";

/// The same where there is more than one page.
const KEYS_AND_PAGES: &str = "↑ ↓ row   ·   ← → change   ·   Enter writes   ·   Page Up and Page Down page   ·   Escape closes";

/// The same while a text is written.
const KEYS_WRITING: &str = "Enter takes it   ·   Escape leaves it as it was";

/// What a person did in a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Done {
    /// Chose the word at this place.
    Word(usize),
    /// Turned it on or off.
    Switch(bool),
    /// Wrote this.
    Text(String),
}

impl Done {
    /// The same for `viewer_host::settings_dialogue`.
    #[must_use]
    pub fn given(&self) -> Given<'_> {
        match self {
            Self::Word(at) => Given::Word(*at),
            Self::Switch(on) => Given::Switch(*on),
            Self::Text(text) => Given::Text(text),
        }
    }
}

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsPress {
    /// Nothing there is to draw anew.
    Nothing,
    /// The card is to be drawn anew.
    Moved,
    /// The card is down.
    Closed,
    /// A row was changed.
    Did(Name, Done),
    /// The page at this place is to be as it was before anybody changed it.
    Back(usize),
    /// The settings are wanted, at this page.
    Leads(usize),
}

/// The card.
#[derive(Debug, Clone, Default)]
pub struct SettingsCard {
    /// Whether the card is over the page.
    pub shown: bool,
    which: Which,
    pages: Vec<Page>,
    /// The page that is shown.
    page: usize,
    /// What the keys are on: a row of the page, or behind them a button.
    at: usize,
    /// What is being written in the row the keys are on.
    writing: Option<String>,
    /// Why what was written there was not taken.
    refused: Option<String>,
}

impl SettingsCard {
    /// Puts `which`'s `pages` up at the page at `page`, with the keys on its first row.
    pub fn show(&mut self, which: Which, pages: Vec<Page>, page: usize) {
        *self = Self {
            shown: true,
            which,
            page: page.min(pages.len().saturating_sub(1)),
            pages,
            ..Self::default()
        };
    }

    /// Which of the two it is.
    #[must_use]
    pub const fn which(&self) -> Which {
        self.which
    }

    /// Takes the pages again as they are now, the keys and what is being written where they were.
    pub fn refill(&mut self, pages: Vec<Page>) {
        self.pages = pages;
    }

    /// Takes the card down.
    pub fn hide(&mut self) {
        *self = Self::default();
    }

    /// `written` was not taken, because of `why`: it stands to be mended.
    pub fn refuse(&mut self, written: String, why: String) {
        self.writing = Some(written);
        self.refused = Some(why);
    }

    fn rows(&self) -> &[Row] {
        self.pages
            .get(self.page)
            .map_or(&[], |page| page.rows.as_slice())
    }

    /// The buttons under the rows, each with what it does.
    fn buttons(&self) -> Vec<(&'static str, SettingsPress)> {
        let mut buttons = vec![(self.which.back().0, SettingsPress::Back(self.page))];
        if let Some((label, page)) = self.which.leads() {
            buttons.push((label, SettingsPress::Leads(page)));
        }
        buttons.push((CLOSE, SettingsPress::Closed));
        buttons
    }

    /// A key while the card is up. Every key is the card's, which is modal.
    pub fn key(&mut self, key: &Key<&str>, shift: bool) -> SettingsPress {
        if self.writing.is_some() {
            return self.written(key);
        }
        let last = self
            .rows()
            .len()
            .saturating_add(self.buttons().len())
            .saturating_sub(1);
        match key {
            Key::Named(NamedKey::Escape) => self.close(),
            // The letter that puts it up.
            Key::Character("r" | "R") if self.which == Which::ThisDocument => self.close(),
            Key::Named(NamedKey::ArrowUp) => self.on(self.at.saturating_sub(1)),
            Key::Named(NamedKey::ArrowDown) => self.on(self.at.saturating_add(1).min(last)),
            Key::Named(NamedKey::Tab) if shift => self.on(self.at.checked_sub(1).unwrap_or(last)),
            Key::Named(NamedKey::Tab) => self.on(if self.at >= last {
                0
            } else {
                self.at.saturating_add(1)
            }),
            Key::Named(NamedKey::Home) => self.on(0),
            Key::Named(NamedKey::End) => self.on(last),
            Key::Named(NamedKey::PageDown) => self.turn(self.page.saturating_add(1)),
            Key::Named(NamedKey::PageUp) => self
                .page
                .checked_sub(1)
                .map_or(SettingsPress::Nothing, |page| self.turn(page)),
            Key::Named(NamedKey::ArrowLeft) => self.change(false),
            Key::Named(NamedKey::ArrowRight) => self.change(true),
            Key::Named(NamedKey::Enter | NamedKey::Space) | Key::Character(" ") => self.enter(),
            _ => SettingsPress::Nothing,
        }
    }

    /// A key while a text is written.
    fn written(&mut self, key: &Key<&str>) -> SettingsPress {
        let Some(writing) = &mut self.writing else {
            return SettingsPress::Nothing;
        };
        match key {
            Key::Named(NamedKey::Escape) => {
                self.writing = None;
                self.refused = None;
            }
            // Leaving the row takes what is written in it, as leaving an entry does.
            Key::Named(
                NamedKey::Enter | NamedKey::Tab | NamedKey::ArrowUp | NamedKey::ArrowDown,
            ) => return self.take_the_text(),
            Key::Named(NamedKey::Backspace) => {
                let _ = writing.pop();
            }
            Key::Named(NamedKey::Space) => writing.push(' '),
            Key::Character(text) => writing.extend(text.chars().filter(|sign| !sign.is_control())),
            _ => return SettingsPress::Nothing,
        }
        SettingsPress::Moved
    }

    fn take_the_text(&mut self) -> SettingsPress {
        self.refused = None;
        let Some(written) = self.writing.take() else {
            return SettingsPress::Nothing;
        };
        match self.rows().get(self.at) {
            Some(Row {
                name,
                holds: Holds::Text { text, .. },
                ..
            }) if text != written.trim() => SettingsPress::Did(*name, Done::Text(written)),
            _ => SettingsPress::Moved,
        }
    }

    fn close(&mut self) -> SettingsPress {
        self.hide();
        SettingsPress::Closed
    }

    fn on(&mut self, at: usize) -> SettingsPress {
        if at == self.at {
            return SettingsPress::Nothing;
        }
        self.at = at;
        SettingsPress::Moved
    }

    fn turn(&mut self, page: usize) -> SettingsPress {
        if page == self.page || page >= self.pages.len() {
            return SettingsPress::Nothing;
        }
        self.page = page;
        self.at = 0;
        SettingsPress::Moved
    }

    /// The row the keys are on has the word after the one it has, or the one before it.
    fn change(&self, on: bool) -> SettingsPress {
        let Some(row) = self.rows().get(self.at).filter(|row| row.fixed.is_none()) else {
            return SettingsPress::Nothing;
        };
        match &row.holds {
            Holds::Choice { words, chosen } => {
                let many = words.len();
                let to = if on {
                    chosen.saturating_add(1)
                } else {
                    chosen.checked_sub(1).unwrap_or(many.saturating_sub(1))
                };
                let to = if to >= many { 0 } else { to };
                SettingsPress::Did(row.name, Done::Word(to))
            }
            Holds::Switch(was) => SettingsPress::Did(row.name, Done::Switch(!was)),
            Holds::Text { .. } => SettingsPress::Nothing,
        }
    }

    /// Enter or Space on what the keys are on.
    fn enter(&mut self) -> SettingsPress {
        let Some(row) = self.rows().get(self.at) else {
            let button = self.at.saturating_sub(self.rows().len());
            return self.press_button(button);
        };
        match &row.holds {
            Holds::Text { text, .. } if row.fixed.is_none() => {
                self.writing = Some(text.clone());
                SettingsPress::Moved
            }
            _ => self.change(true),
        }
    }

    fn press_button(&mut self, button: usize) -> SettingsPress {
        match self.buttons().into_iter().nth(button) {
            Some((_, SettingsPress::Closed)) => self.close(),
            Some((_, does)) => does,
            None => SettingsPress::Nothing,
        }
    }

    /// A press at `at`, in the window's device pixels.
    pub fn press(
        &mut self,
        chrome: &Chrome,
        (x, y): (f32, f32),
        window: (u32, u32, f32),
    ) -> SettingsPress {
        let layout = Layout::of(chrome, self, window);
        let inside = |place: Place| {
            (place.0..place.0 + place.2).contains(&x) && (place.1..place.1 + place.3).contains(&y)
        };
        let row = layout.shown.clone().find(|row| inside(layout.row(*row)));
        // What was being written is taken by a press elsewhere, and the press does nothing more.
        if self.writing.is_some() && row != Some(self.at) {
            return self.take_the_text();
        }
        if let Some(button) = layout.buttons.iter().position(|(place, _)| inside(*place)) {
            return self.press_button(button);
        }
        if let Some(page) = layout.names.iter().position(|(place, _)| inside(*place)) {
            return self.turn(page);
        }
        let Some(row) = row else {
            return SettingsPress::Nothing;
        };
        let moved = self.on(row);
        if self.writing.is_some() || !inside(layout.value(row)) {
            return moved;
        }
        let value = layout.value(row);
        match self.rows().get(row).map(|row| &row.holds) {
            Some(Holds::Text { .. }) => self.enter(),
            Some(_) => match self.change(x >= value.0 + value.2 / 2.0) {
                SettingsPress::Nothing => moved,
                did => did,
            },
            None => moved,
        }
    }

    /// The wheel over the card moves the keys, which keep their row in sight.
    pub fn wheel(&mut self, down: bool) -> SettingsPress {
        if self.writing.is_some() {
            return SettingsPress::Nothing;
        }
        let key = if down {
            NamedKey::ArrowDown
        } else {
            NamedKey::ArrowUp
        };
        self.key(&Key::Named(key), false)
    }

    fn keys(&self) -> &'static str {
        if self.writing.is_some() {
            KEYS_WRITING
        } else if self.pages.len() > 1 {
            KEYS_AND_PAGES
        } else {
            KEYS
        }
    }

    /// The card in words, where it is up: each row's name, what it holds, and why it cannot be changed
    /// where it cannot.
    #[must_use]
    pub fn aloud(&self) -> Option<Asked> {
        let page = self.shown.then(|| self.pages.get(self.page))??;
        let mut parts = Vec::new();
        if self.pages.len() > 1 {
            parts.push(Part::Words(format!(
                "{}, page {} of {}",
                page.title,
                self.page.saturating_add(1),
                self.pages.len()
            )));
        }
        for (index, row) in page.rows.iter().enumerate() {
            if let Some((heading, sentence)) = row.under {
                parts.push(Part::Words(format!("{heading}. {sentence}")));
            }
            let on = index == self.at;
            if on && let Some(why) = &self.refused {
                parts.push(Part::Status(why.clone()));
            }
            parts.push(match &self.writing {
                Some(writing) if on => Part::Entry {
                    name: row.title.to_owned(),
                    shows: writing.clone(),
                    password: false,
                },
                _ => Part::Row {
                    words: format!("{}: {}. {}", row.title, row.value(), row.description()),
                    chosen: on,
                },
            });
        }
        for (index, (label, _)) in self.buttons().into_iter().enumerate() {
            parts.push(Part::Row {
                words: label.to_owned(),
                chosen: self.at == page.rows.len().saturating_add(index),
            });
        }
        parts.push(Part::Status(self.keys().to_owned()));
        Some(Asked {
            title: self.which.title().to_owned(),
            parts,
        })
    }

    /// The card, in device pixels of the window.
    #[must_use]
    pub fn draw(&self, chrome: &Chrome, window: (u32, u32, f32)) -> Option<DisplayList> {
        if !self.shown {
            return None;
        }
        let layout = Layout::of(chrome, self, window);
        let Layout {
            size, line, pad, ..
        } = layout;
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's extent in pixels, which is thousands"
        )]
        let mut list = dimmed(window.0 as f32, window.1 as f32);
        rectangle(&mut list, layout.card, CARD_PAPER);
        let left = layout.card.0 + pad;
        let first = layout.card.1 + pad + size;
        chrome.label(
            &mut list,
            &layout.title,
            (left, first),
            size,
            BOLD,
            CARD_INK,
        );
        for (page, (place, says)) in layout.names.iter().enumerate() {
            let here = page == self.page;
            if here {
                rectangle(&mut list, *place, RESTRICTION_CURSOR);
            }
            let ink = if here { CARD_INK } else { DIMMED };
            let at = (place.0 + size * 0.5, place.1 + size * 1.1);
            chrome.text(&mut list, says, at, size, PLAIN, ink);
        }
        for row in layout.shown.clone() {
            self.draw_row(chrome, &mut list, &layout, row);
        }
        for (index, (place, says)) in layout.buttons.iter().enumerate() {
            if self.at == self.rows().len().saturating_add(index) {
                rectangle(&mut list, *place, RESTRICTION_CURSOR);
            }
            framed(&mut list, *place, size / 12.0);
            let at = (place.0 + size * 0.7, place.1 + size * 1.25);
            chrome.text(&mut list, says, at, size, PLAIN, CARD_INK);
        }
        if let Some((x, y)) = layout.which_rows {
            let says = rows_in_sight(&layout.shown, layout.rows.len());
            chrome.text(&mut list, &says, (x, y), size, PLAIN, DIMMED);
        }
        for (index, label) in layout.keys.iter().enumerate() {
            #[expect(clippy::cast_precision_loss, reason = "a few lines")]
            let down = index as f32 * line;
            let at = (left, layout.keys_from + down);
            chrome.label(&mut list, label, at, size, PLAIN, DIMMED);
        }
        Some(list)
    }

    fn draw_row(&self, chrome: &Chrome, list: &mut DisplayList, layout: &Layout, row: usize) {
        let Some(block) = layout.rows.get(row) else {
            return;
        };
        let (size, line) = (layout.size, layout.line);
        let place = layout.row(row);
        let left = layout.card.0 + layout.pad;
        let mut baseline = place.1 + size * 1.1;
        for (label, style, ink) in &block.over {
            chrome.label(list, label, (left, baseline), size, *style, *ink);
            baseline += line;
        }
        if row == self.at {
            let top = baseline - size * 1.1;
            let place = (place.0, top, place.2, place.1 + place.3 - top);
            rectangle(list, place, RESTRICTION_CURSOR);
        }
        for (label, style, ink) in &block.said {
            chrome.label(list, label, (left, baseline), size, *style, *ink);
            baseline += line;
        }
        let value = layout.value(row);
        let writing = row == self.at && self.writing.is_some();
        if block.boxed {
            rectangle(list, value, PASSWORD_FIELD);
            framed(list, value, size / 12.0);
        }
        let at = (value.0 + size * 0.5, value.1 + size * 1.05);
        let ink = if block.weak { DIMMED } else { CARD_INK };
        let end = chrome.text(list, &block.value, at, size, PLAIN, ink);
        if writing {
            let caret = (
                end + size * 0.05,
                value.1 + size * 0.2,
                (size / 10.0).max(1.0),
                size * 1.1,
            );
            rectangle(list, caret, CARD_INK);
        }
    }
}

/// A frame of `thick` about a place.
fn framed(list: &mut DisplayList, (x, y, wide, tall): Place, thick: f32) {
    let thick = thick.max(1.0);
    for side in [
        (x, y, wide, thick),
        (x, y + tall - thick, wide, thick),
        (x, y, thick, tall),
        (x + wide - thick, y, thick, tall),
    ] {
        rectangle(list, side, DIMMED);
    }
}

/// A left and a top edge, a width and a height.
type Place = (f32, f32, f32, f32);

/// A line of words as it is drawn.
type Line = (Label, Style, Color);

/// One row, broken into the lines there is room for.
struct Block {
    /// The heading over it.
    over: Vec<Line>,
    /// Its name, its sentence and why it cannot be changed or was not taken.
    said: Vec<Line>,
    /// What it holds, as it is shown.
    value: String,
    /// Whether that is in a box, which is where a person writes.
    boxed: bool,
    /// Whether it is said in the weaker ink: an empty text's meaning, and what cannot be changed.
    weak: bool,
    /// How wide what it holds is drawn.
    wide: f32,
    /// Whether that stands under the words, where there is no room beside them.
    under: bool,
}

/// Where everything stands, for drawing and for a press alike.
struct Layout {
    card: Place,
    size: f32,
    pad: f32,
    line: f32,
    title: Label,
    /// The names of the pages, each where it is pressed.
    names: Vec<(Place, String)>,
    rows: Vec<Block>,
    /// The rows there is room for.
    shown: Range<usize>,
    /// Where the first of them begins.
    top: f32,
    /// Where it is said which rows those are, where they are not all of them.
    which_rows: Option<(f32, f32)>,
    buttons: Vec<(Place, String)>,
    keys: Vec<Label>,
    keys_from: f32,
}

/// Which of `many` rows are in sight.
fn rows_in_sight(shown: &Range<usize>, many: usize) -> String {
    format!(
        "Rows {} to {} of {many}",
        shown.start.saturating_add(1),
        shown.end
    )
}

/// The things called `labels` beside one another from `(left, top)`, and on another line where one does
/// not fit `room`, with how far down the last line ends.
fn flowed(
    chrome: &Chrome,
    labels: impl IntoIterator<Item = String>,
    (left, top, room): (f32, f32, f32),
    size: f32,
    (inside, between): (f32, f32),
) -> (Vec<(Place, String)>, f32) {
    let tall = size * 1.8;
    let (mut x, mut y) = (left, top);
    let mut places = Vec::new();
    for label in labels {
        let wide = (chrome.width(&label, size, PLAIN) + inside * 2.0).min(room);
        if x > left && x + wide > left + room {
            x = left;
            y += tall + between;
        }
        places.push(((x, y, wide, tall), label));
        x += wide + between;
    }
    let end = if places.is_empty() { top } else { y + tall };
    (places, end)
}

impl Layout {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a window's extent in pixels and the lines of one card, which are thousands"
    )]
    fn of(chrome: &Chrome, card: &SettingsCard, window: (u32, u32, f32)) -> Self {
        let (window_wide, window_tall, scale) = (window.0 as f32, window.1 as f32, window.2);
        let size = TEXT_SIZE * scale;
        let line = size * STEP;
        let pad = (CARD_PADDING * scale).min(window_wide / 16.0);
        let wide = (WIDTH * scale).min(window_wide - pad);
        let inner = (wide - pad * 2.0).max(size);
        let left = (window_wide - wide).max(0.0) / 2.0 + pad;

        // From the card's own top, moved to where the card stands once its height is known.
        let title = Label::new(card.which.title());
        let names = (card.pages.len() > 1)
            .then(|| card.pages.iter().map(|page| page.title.to_owned()))
            .into_iter()
            .flatten();
        let under_title = pad + line * 1.2;
        let (names, names_end) = flowed(
            chrome,
            names,
            (left, under_title, inner),
            size,
            (size * 0.5, size * 0.2),
        );
        let rows: Vec<_> = (0..card.rows().len())
            .filter_map(|row| Block::of(chrome, card, row, size, inner))
            .collect();
        let keys = wrap(chrome, card.keys(), size, inner);
        let labels = card
            .buttons()
            .into_iter()
            .map(|(label, _)| label.to_owned());
        let (buttons, buttons_tall) = flowed(
            chrome,
            labels,
            (left, 0.0, inner),
            size,
            (size * 0.7, size * 0.6),
        );

        let gap = line * 0.5;
        let fixed = names_end + gap * 3.0 + buttons_tall + line * keys.len() as f32 + pad;
        let room = (window_tall - fixed).max(0.0);
        let tall_of = |row: &Block| row.tall(line, size);
        // The row the keys are on, then as many before it as there is room for, then after it.
        let at = card.at.min(rows.len().saturating_sub(1));
        let mut shown = at..at.saturating_add(1).min(rows.len());
        let mut taken = rows.get(at).map_or(0.0, tall_of);
        // One more is in sight on the way down, where there is one.
        while let Some(row) = shown.start.checked_sub(1).and_then(|row| rows.get(row))
            && taken + tall_of(row) <= room
        {
            taken += tall_of(row);
            shown.start = shown.start.saturating_sub(1);
        }
        while let Some(row) = rows.get(shown.end)
            && taken + tall_of(row) <= room
        {
            taken += tall_of(row);
            shown.end = shown.end.saturating_add(1);
        }
        let tall = fixed + taken;
        let from = (window_tall - tall).max(0.0) / 2.0;
        let down = |(x, y, wide, tall): Place, by: f32| (x, y + by, wide, tall);
        let top = from + names_end + gap;
        let foot = top + taken + gap;
        // At the right end of the buttons' last line, where there is room.
        let says = rows_in_sight(&shown, rows.len());
        let says_wide = chrome.width(&says, size, PLAIN);
        let last = buttons
            .last()
            .map_or((0.0, 0.0), |(place, _)| (place.0 + place.2, place.1));
        let which_rows = (shown.len() < rows.len() && last.0 + size + says_wide <= left + inner)
            .then_some((left + inner - says_wide, foot + last.1 + size * 1.25));
        Self {
            card: (left - pad, from, wide, tall),
            size,
            pad,
            line,
            title,
            names: names
                .into_iter()
                .map(|(place, label)| (down(place, from), label))
                .collect(),
            rows,
            shown,
            top,
            which_rows,
            buttons: buttons
                .into_iter()
                .map(|(place, label)| (down(place, foot), label))
                .collect(),
            keys,
            keys_from: foot + buttons_tall + gap + size,
        }
    }

    /// The place of a row that is shown.
    fn row(&self, row: usize) -> Place {
        let tall = |row: usize| {
            self.rows
                .get(row)
                .map_or(0.0, |row| row.tall(self.line, self.size))
        };
        let above: f32 = (self.shown.start..row).map(tall).sum();
        (self.card.0, self.top + above, self.card.2, tall(row))
    }

    /// The place of what a row that is shown holds.
    #[expect(clippy::cast_precision_loss, reason = "the lines of one row")]
    fn value(&self, row: usize) -> Place {
        let (x, y, wide, _) = self.row(row);
        let Some(block) = self.rows.get(row) else {
            return (x, y, 0.0, 0.0);
        };
        let over = self.line * block.over.len() as f32;
        let tall = self.size * 1.5;
        if block.under {
            let down = over + self.line * block.said.len() as f32;
            (x + self.pad, y + down, block.wide, tall)
        } else {
            (x + wide - self.pad - block.wide, y + over, block.wide, tall)
        }
    }
}

impl Block {
    fn of(chrome: &Chrome, card: &SettingsCard, at: usize, size: f32, inner: f32) -> Option<Self> {
        let row = card.rows().get(at)?;
        let on = at == card.at;
        let writing = card.writing.as_ref().filter(|_| on);
        let mut over = Vec::new();
        if let Some((heading, sentence)) = row.under {
            over.extend(lines(chrome, heading, size, inner, BOLD, CARD_INK));
            over.extend(lines(chrome, sentence, size, inner, PLAIN, DIMMED));
        }
        let text = matches!(row.holds, Holds::Text { .. });
        let fixed = row.fixed.is_some();
        let empty = matches!(&row.holds, Holds::Text { text, .. } if text.is_empty());
        let shown = match writing {
            Some(writing) => writing.clone(),
            None if text || fixed => row.value().to_owned(),
            None => format!("‹  {}  ›", row.value()),
        };
        // As much of a long text as there is room for, from its end, which is where it is written and,
        // of a folder, what tells it from another.
        let most = inner - size;
        let mut value = shown;
        while chrome.width(&value, size, PLAIN) > most && !value.is_empty() {
            let _ = value.remove(0);
        }
        let boxed = text && !fixed;
        let least = if boxed { size * 14.0 } else { 0.0 };
        let wide = (chrome.width(&value, size, PLAIN) + size)
            .max(least)
            .min(inner);
        let under = wide > inner * 0.45;
        let room = if under { inner } else { inner - wide - size };
        let mut said = lines(chrome, row.title, size, room, BOLD, CARD_INK);
        if let Some(why) = &row.fixed {
            said.extend(lines(chrome, why, size, room, PLAIN, CARD_INK));
        }
        said.extend(lines(chrome, row.sentence, size, room, PLAIN, DIMMED));
        if on && let Some(why) = &card.refused {
            said.extend(lines(chrome, why, size, room, BOLD, CARD_INK));
        }
        Some(Self {
            over,
            said,
            value,
            boxed,
            weak: fixed || (empty && writing.is_none()),
            wide,
            under,
        })
    }

    #[expect(clippy::cast_precision_loss, reason = "the lines of one row")]
    fn tall(&self, line: f32, size: f32) -> f32 {
        let words = self.over.len().saturating_add(self.said.len()) as f32 * line;
        let under = if self.under { size * 1.6 } else { 0.0 };
        words + under + line * 0.5
    }
}

/// `text` broken into the lines there is room for.
fn lines(chrome: &Chrome, text: &str, size: f32, room: f32, style: Style, ink: Color) -> Vec<Line> {
    let room = if style.bold { room / BOLDER } else { room };
    wrap(chrome, text, size, room)
        .into_iter()
        .map(|label| (label, style, ink))
        .collect()
}

#[cfg(test)]
mod tests {
    use viewer_host::kept_settings::{AtLaunch, Delivered};
    use viewer_host::settings_dialogue::pages;

    use super::*;

    fn all() -> Vec<Page> {
        let start = AtLaunch::of(
            "/nowhere/settings.txt".into(),
            Delivered {
                window_size: (800, 600),
                tools: None,
            },
        );
        pages(&start.keeper(), |name| {
            (name == Name::Memory).then_some("Not in this window.")
        })
    }

    fn up(page: usize) -> SettingsCard {
        let mut card = SettingsCard::default();
        card.show(Which::Settings, all(), page);
        card
    }

    const fn named(key: NamedKey) -> Key<&'static str> {
        Key::Named(key)
    }

    /// Whatever the window, the row the keys are on, the pages' names and the buttons are in it, and none
    /// of what a row says runs out of the card.
    #[test]
    fn the_row_of_the_keys_is_always_in_sight() {
        let chrome = Chrome::new().expect("the faces are compiled in");
        for window in [(330_u32, 480_u32, 1.0), (1200, 800, 1.0), (1000, 1100, 2.0)] {
            let bottom = f32::from(u16::try_from(window.1).expect("small"));
            for page in 0..all().len() {
                let mut card = up(page);
                loop {
                    let layout = Layout::of(&chrome, &card, window);
                    let right = layout.card.0 + layout.card.2;
                    let within = |place: Place| {
                        assert!(
                            place.1 >= 0.0 && place.1 + place.3 <= bottom,
                            "{window:?} {place:?}"
                        );
                        assert!(place.0 >= layout.card.0 && place.0 + place.2 <= right + 0.5);
                    };
                    if card.at < card.rows().len() {
                        assert!(layout.shown.contains(&card.at));
                        within(layout.row(card.at));
                        within(layout.value(card.at));
                    }
                    layout.names.iter().for_each(|(place, _)| within(*place));
                    layout.buttons.iter().for_each(|(place, _)| within(*place));
                    for (label, style, _) in layout.rows.iter().flat_map(|row| &row.said) {
                        let line: String =
                            label.glyphs().iter().map(|glyph| glyph.character).collect();
                        let wide = chrome.width(&line, layout.size, *style);
                        assert!(wide <= layout.card.2 - layout.pad, "{line}");
                    }
                    if card.key(&named(NamedKey::ArrowDown), false) == SettingsPress::Nothing {
                        break;
                    }
                }
            }
        }
    }

    /// The whole of it by key: a word is changed either way round, a switch turned, a text written, taken
    /// and left, and a page turned; and a press on what a row holds does what the key does.
    #[test]
    fn every_row_is_changed_by_key_and_by_press() {
        let chrome = Chrome::new().expect("the faces are compiled in");
        let mut card = up(0);
        let SettingsPress::Did(Name::PageLayout, Done::Word(on)) =
            card.key(&named(NamedKey::ArrowRight), false)
        else {
            panic!("the next arrangement");
        };
        let Holds::Choice { words, chosen } = &card.rows()[0].holds else {
            panic!("one of some words");
        };
        assert_eq!(on, chosen + 1);
        let last = words.len() - 1;
        assert_eq!(
            card.key(&named(NamedKey::ArrowLeft), false),
            SettingsPress::Did(Name::PageLayout, Done::Word(last)),
            "round from the first"
        );
        let window = (900, 700, 1.0);
        let place = Layout::of(&chrome, &card, window).value(1);
        assert_eq!(
            card.press(&chrome, (place.0 + 2.0, place.1 + 2.0), window),
            SettingsPress::Did(Name::FontSubstitute, Done::Switch(true))
        );

        assert_eq!(
            card.key(&named(NamedKey::PageDown), false),
            SettingsPress::Moved
        );
        assert_eq!(
            card.key(&named(NamedKey::Enter), false),
            SettingsPress::Moved
        );
        for sign in ["A", "d", "x"] {
            let _ = card.key(&Key::Character(sign), false);
        }
        let _ = card.key(&named(NamedKey::Backspace), false);
        assert!(matches!(
            card.aloud().expect("up").parts.iter().find(|part| matches!(part, Part::Entry { .. })),
            Some(Part::Entry { shows, .. }) if shows == "Ad"
        ));
        assert_eq!(
            card.key(&named(NamedKey::Enter), false),
            SettingsPress::Did(Name::Author, Done::Text("Ad".to_owned()))
        );
        card.refuse("Ad".to_owned(), "No.".to_owned());
        assert_eq!(
            card.key(&named(NamedKey::Escape), false),
            SettingsPress::Moved
        );
        assert!(card.shown, "what was written is left first");
        assert_eq!(
            card.key(&named(NamedKey::Escape), false),
            SettingsPress::Closed
        );
        assert!(!card.shown);
    }

    /// What cannot be changed is reached by the keys, says why, and does nothing.
    #[test]
    fn a_fixed_row_is_read_and_not_changed() {
        let mut card = up(4);
        let at = card.rows().iter().position(|row| row.name == Name::Memory);
        card.at = at.expect("the row");
        for key in [NamedKey::Enter, NamedKey::ArrowLeft, NamedKey::ArrowRight] {
            assert_eq!(card.key(&named(key), false), SettingsPress::Nothing);
        }
        let asked = card.aloud().expect("up");
        let said = asked.parts.iter().find_map(|part| match part {
            Part::Row {
                words,
                chosen: true,
            } => Some(words.as_str()),
            _ => None,
        });
        let said = said.expect("the row of the keys");
        assert!(
            said.starts_with("Memory for pictures: 64. Not in this window."),
            "{said}"
        );
    }

    /// The buttons follow the rows: the way back of this page, and the way out.
    #[test]
    fn the_buttons_are_reached_by_key() {
        let mut card = up(1);
        let _ = card.key(&named(NamedKey::Tab), true);
        let _ = card.key(&named(NamedKey::ArrowUp), false);
        assert_eq!(
            card.key(&named(NamedKey::Enter), false),
            SettingsPress::Back(1)
        );
        let _ = card.key(&named(NamedKey::End), false);
        assert_eq!(
            card.key(&named(NamedKey::Enter), false),
            SettingsPress::Closed
        );
        card.show(
            Which::ThisDocument,
            viewer_host::settings_dialogue::of_the_document(viewer_host::Restrictions::new(
                viewer_core::RestrictionPolicy::uniform(viewer_core::RestrictionLevel::Off),
            )),
            0,
        );
        let _ = card.key(&named(NamedKey::End), false);
        let _ = card.key(&named(NamedKey::ArrowUp), false);
        assert!(matches!(
            card.key(&named(NamedKey::Enter), false),
            SettingsPress::Leads(_)
        ));
    }
}
