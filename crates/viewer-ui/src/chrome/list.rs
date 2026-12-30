//! A card with a list on it, for the two dialogues that are one in this window: the ticks of *Save a
//! Clean Copy…* (ADR 11330) and the states of *Earlier States…* (ADR 11332).
//!
//! The words are the caller's, and so is what an answer means. The card wraps them to the window, keeps
//! the row the keys are on in sight, and has its two buttons in the window whatever else there is no
//! room for.

use std::ops::Range;

use pdf_font::shaping::Label;
use pdf_render::DisplayList;
use viewer_accessibility::{Asked, Part};
use viewer_host::list_dialogue::{ListAnswer, ListAsked};
use winit::keyboard::{Key, NamedKey};

use super::{
    CARD_INK, CARD_PADDING, CARD_PAPER, Chrome, DIMMED, RESTRICTION_CURSOR, Style, TEXT_SIZE,
    dimmed, rectangle, wrap,
};

/// How wide the card is, in logical pixels, where the window is wider.
const WIDTH: f32 = 560.0;

/// How far one line is from the next, in letters' sizes.
const STEP: f32 = 1.4;

const BOLD: Style = Style {
    bold: true,
    italic: false,
};

/// The button that takes the card down.
const CANCEL: &str = "Cancel";

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListPress {
    /// Nothing there is to draw anew.
    Nothing,
    /// The card is to be drawn anew.
    Moved,
    /// The card is down, and nothing was chosen on it.
    Closed,
    /// The card is down, answered.
    Chosen(ListAnswer),
}

/// The card.
#[derive(Debug, Clone, Default)]
pub struct ListCard {
    up: Option<ListAsked>,
    /// The row the keys are on.
    at: usize,
}

impl ListCard {
    /// Whether the card is over the page.
    #[must_use]
    pub const fn shown(&self) -> bool {
        self.up.is_some()
    }

    /// Puts the card up, with the keys on its first row.
    pub fn show(&mut self, asked: ListAsked) {
        self.up = Some(asked);
        self.at = 0;
    }

    /// Takes the card down, unanswered.
    pub fn close(&mut self) {
        self.up = None;
    }

    /// A key while the card is up. Every key is the card's, which is modal.
    pub fn key(&mut self, key: &Key<&str>) -> ListPress {
        let Some(asked) = &mut self.up else {
            return ListPress::Nothing;
        };
        let last = asked.rows.len().saturating_sub(1);
        let to = match key {
            Key::Named(NamedKey::Escape) => {
                self.close();
                return ListPress::Closed;
            }
            Key::Named(NamedKey::Enter) => return self.go(),
            Key::Named(NamedKey::Space) | Key::Character(" ") => return self.tick(self.at),
            Key::Named(NamedKey::ArrowUp) => self.at.saturating_sub(1),
            Key::Named(NamedKey::ArrowDown) => self.at.saturating_add(1).min(last),
            Key::Named(NamedKey::Home) => 0,
            Key::Named(NamedKey::End) => last,
            _ => return ListPress::Nothing,
        };
        self.on(to)
    }

    /// A press at `at`, in the window's device pixels: a row is ticked or takes the keys, and a button
    /// is its own answer.
    pub fn press(
        &mut self,
        chrome: &Chrome,
        (x, y): (f32, f32),
        window: (u32, u32, f32),
    ) -> ListPress {
        let Some(asked) = &self.up else {
            return ListPress::Nothing;
        };
        let layout = Layout::of(chrome, asked, self.at, window);
        let inside = |(left, top, wide, tall): (f32, f32, f32, f32)| {
            (left..left + wide).contains(&x) && (top..top + tall).contains(&y)
        };
        if inside(layout.go) {
            return self.go();
        }
        if inside(layout.cancel) {
            self.close();
            return ListPress::Closed;
        }
        let row = layout.shown.clone().find(|row| inside(layout.row(*row)));
        match row {
            Some(row) if asked.rows.get(row).is_some_and(|row| row.ticked.is_some()) => {
                self.at = row;
                self.tick(row)
            }
            Some(row) => self.on(row),
            None => ListPress::Nothing,
        }
    }

    fn on(&mut self, row: usize) -> ListPress {
        if row == self.at {
            return ListPress::Nothing;
        }
        self.at = row;
        ListPress::Moved
    }

    fn tick(&mut self, row: usize) -> ListPress {
        let ticked = self
            .up
            .as_mut()
            .and_then(|asked| asked.rows.get_mut(row))
            .and_then(|row| row.ticked.as_mut());
        match ticked {
            Some(ticked) => {
                *ticked = !*ticked;
                ListPress::Moved
            }
            None => ListPress::Nothing,
        }
    }

    fn go(&mut self) -> ListPress {
        self.up.take().map_or(ListPress::Nothing, |asked| {
            ListPress::Chosen(ListAnswer {
                ticked: asked
                    .rows
                    .iter()
                    .map(|row| row.ticked == Some(true))
                    .collect(),
                row: self.at,
            })
        })
    }

    /// The keys as they are said on the card's last line.
    fn keys(asked: &ListAsked) -> &'static str {
        if asked.is_ticks() {
            "↑ ↓ row   ·   Space ticks   ·   Enter goes on   ·   Escape closes"
        } else {
            "↑ ↓ row   ·   Enter opens   ·   Escape closes"
        }
    }

    /// The card in words, where it is up.
    #[must_use]
    pub fn aloud(&self) -> Option<Asked> {
        let asked = self.up.as_ref()?;
        let mut parts: Vec<Part> = asked.about.iter().cloned().map(Part::Words).collect();
        parts.extend(asked.rows.iter().enumerate().map(|(index, row)| {
            let ticked = match row.ticked {
                Some(true) => ", ticked",
                Some(false) => ", not ticked",
                None => "",
            };
            Part::Row {
                words: format!("{}{ticked}. {}", row.title, row.sentence),
                chosen: index == self.at,
            }
        }));
        parts.push(Part::Words(Self::keys(asked).to_owned()));
        Some(Asked {
            title: asked.title.clone(),
            parts,
        })
    }

    /// The card, in device pixels of the window.
    #[must_use]
    pub fn draw(&self, chrome: &Chrome, window: (u32, u32, f32)) -> Option<DisplayList> {
        let asked = self.up.as_ref()?;
        let layout = Layout::of(chrome, asked, self.at, window);
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's extent in pixels, which is thousands"
        )]
        let mut list = dimmed(window.0 as f32, window.1 as f32);
        rectangle(&mut list, layout.card, CARD_PAPER);
        let left = layout.card.0 + layout.pad;
        let plain = Style::default();
        let mut baseline = layout.card.1 + layout.pad + layout.size;
        for (label, style, ink) in &layout.above {
            chrome.label(
                &mut list,
                label,
                (left, baseline),
                layout.size,
                *style,
                *ink,
            );
            baseline += layout.line;
        }
        for row in layout.shown.clone() {
            let place = layout.row(row);
            if row == self.at {
                rectangle(&mut list, place, RESTRICTION_CURSOR);
            }
            let Some((lines, ticked)) = layout.rows.get(row) else {
                continue;
            };
            let mut baseline = place.1 + layout.size * 1.2;
            if let Some(ticked) = ticked {
                draw_tick(&mut list, (left, baseline), layout.size, *ticked);
            }
            for (index, label) in lines.iter().enumerate() {
                let (style, ink) = if index < layout.titles(row) {
                    (BOLD, CARD_INK)
                } else {
                    (plain, DIMMED)
                };
                let at = (left + layout.indent, baseline);
                chrome.label(&mut list, label, at, layout.size, style, ink);
                baseline += layout.line;
            }
        }
        for (place, says, style) in [
            (layout.go, asked.go.as_str(), BOLD),
            (layout.cancel, CANCEL, plain),
        ] {
            framed(&mut list, place, layout.size / 12.0);
            chrome.text(
                &mut list,
                says,
                (place.0 + layout.size, place.1 + layout.size * 1.35),
                layout.size,
                style,
                CARD_INK,
            );
        }
        for (index, label) in layout.keys.iter().enumerate() {
            #[expect(clippy::cast_precision_loss, reason = "a few lines")]
            let down = index as f32 * layout.line;
            let at = (left, layout.go.1 + layout.go.3 + layout.line + down);
            chrome.label(&mut list, label, at, layout.size, plain, DIMMED);
        }
        Some(list)
    }
}

/// A box with a tick in it, or without: its middle on the letters' middle.
fn draw_tick(list: &mut DisplayList, (left, baseline): (f32, f32), size: f32, ticked: bool) {
    let place = (left, baseline - size * 0.8, size * 0.9, size * 0.9);
    framed(list, place, size / 12.0);
    if ticked {
        let inset = size * 0.2;
        let (x, y, wide, tall) = place;
        rectangle(
            list,
            (x + inset, y + inset, wide - inset * 2.0, tall - inset * 2.0),
            CARD_INK,
        );
    }
}

/// A frame of `thick` about a place.
fn framed(list: &mut DisplayList, (x, y, wide, tall): (f32, f32, f32, f32), thick: f32) {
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

/// Where everything stands, for drawing and for a press alike.
struct Layout {
    card: (f32, f32, f32, f32),
    size: f32,
    pad: f32,
    line: f32,
    /// How far the rows' words stand in, past the box of a tick.
    indent: f32,
    above: Vec<(Label, Style, pdf_render::Color)>,
    /// Each row's lines, and its tick.
    rows: Vec<(Vec<Label>, Option<bool>)>,
    /// How many of a row's lines are its title.
    titles: Vec<usize>,
    /// The rows there is room for.
    shown: Range<usize>,
    /// Where the first of them begins.
    top: f32,
    keys: Vec<Label>,
    go: (f32, f32, f32, f32),
    cancel: (f32, f32, f32, f32),
}

impl Layout {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a window's extent in pixels and the lines of one card, which are thousands"
    )]
    fn of(chrome: &Chrome, asked: &ListAsked, at: usize, window: (u32, u32, f32)) -> Self {
        let (window_wide, window_tall, scale) = (window.0 as f32, window.1 as f32, window.2);
        let size = TEXT_SIZE * scale;
        let line = size * STEP;
        let pad = (CARD_PADDING * scale).min(window_wide / 12.0);
        let wide = (WIDTH * scale).min(window_wide - pad);
        let inner = (wide - pad * 2.0).max(size);
        let indent = if asked.is_ticks() { size * 1.6 } else { 0.0 };
        let mut above: Vec<_> = wrap(chrome, &asked.title, size, inner)
            .into_iter()
            .map(|label| (label, BOLD, CARD_INK))
            .collect();
        for sentence in &asked.about {
            let lines = wrap(chrome, sentence, size, inner);
            above.extend(
                lines
                    .into_iter()
                    .map(|label| (label, Style::default(), CARD_INK)),
            );
        }
        let mut titles = Vec::new();
        let rows: Vec<_> = asked
            .rows
            .iter()
            .map(|row| {
                // Bold is wider than what `wrap` measures by, so a title has less room.
                let mut lines = wrap(chrome, &row.title, size, (inner - indent) * 0.9);
                titles.push(lines.len());
                lines.extend(wrap(chrome, &row.sentence, size, inner - indent));
                (lines, row.ticked)
            })
            .collect();
        let keys = wrap(chrome, ListCard::keys(asked), size, inner);
        let gap = line * 0.5;
        let button = size * 2.0;
        // What stands whatever the list does: the words over it, the buttons and the keys.
        let fixed = pad * 2.0
            + line * (above.len().saturating_add(keys.len())) as f32
            + gap * 2.0
            + button
            + line * 0.4;
        let tall_of = |row: &(Vec<Label>, Option<bool>)| line * row.0.len() as f32 + gap;
        let room = (window_tall - fixed).max(0.0);
        // The row the keys are on, then as many before it as there is room for, then after it.
        let mut shown = at..at.saturating_add(1).min(rows.len());
        let mut taken = rows.get(at).map_or(0.0, tall_of);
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
        let card = (
            (window_wide - wide).max(0.0) / 2.0,
            (window_tall - tall).max(0.0) / 2.0,
            wide,
            tall,
        );
        let top = card.1 + pad + line * above.len() as f32 + gap;
        let left = card.0 + pad;
        let buttons = top + taken + gap;
        let go = (
            left,
            buttons,
            chrome.width(&asked.go, size, BOLD) + size * 2.0,
            button,
        );
        let cancel = (
            left + go.2 + size,
            buttons,
            chrome.width(CANCEL, size, Style::default()) + size * 2.0,
            button,
        );
        Self {
            card,
            size,
            pad,
            line,
            indent,
            above,
            rows,
            titles,
            shown,
            top,
            keys,
            go,
            cancel,
        }
    }

    fn titles(&self, row: usize) -> usize {
        self.titles.get(row).copied().unwrap_or(0)
    }

    /// The place of a row that is shown.
    #[expect(clippy::cast_precision_loss, reason = "the lines of one card")]
    fn row(&self, row: usize) -> (f32, f32, f32, f32) {
        let gap = self.line * 0.5;
        let tall = |row: usize| {
            self.rows
                .get(row)
                .map_or(0.0, |(lines, _)| self.line * lines.len() as f32 + gap)
        };
        let above: f32 = (self.shown.start..row).map(tall).sum();
        (self.card.0, self.top + above, self.card.2, tall(row))
    }
}

#[cfg(test)]
mod tests {
    use viewer_host::list_dialogue::ListRow;

    use super::*;

    fn asked(many: usize, ticked: Option<bool>) -> ListAsked {
        ListAsked {
            title: "A list".to_owned(),
            about: vec!["What it is for, in a sentence that a narrow window breaks.".to_owned()],
            rows: (0..many)
                .map(|row| ListRow {
                    title: format!("Row {row}"),
                    sentence: "What it does.".to_owned(),
                    ticked,
                })
                .collect(),
            go: "Go On".to_owned(),
        }
    }

    fn middle((x, y, wide, tall): (f32, f32, f32, f32)) -> (f32, f32) {
        (x + wide / 2.0, y + tall / 2.0)
    }

    /// A press on a row ticks it, Space ticks it back, and the button answers with the rows as they
    /// stand.
    #[test]
    fn a_tick_is_where_it_is_drawn() {
        let chrome = Chrome::new().expect("the faces are compiled in");
        let window = (900, 700, 1.0);
        let mut card = ListCard::default();
        card.show(asked(3, Some(false)));
        let layout = Layout::of(&chrome, card.up.as_ref().expect("up"), 0, window);
        let (second, go) = (middle(layout.row(1)), middle(layout.go));
        assert_eq!(card.press(&chrome, second, window), ListPress::Moved);
        assert_eq!(card.key(&Key::Named(NamedKey::ArrowDown)), ListPress::Moved);
        assert_eq!(card.key(&Key::Named(NamedKey::Space)), ListPress::Moved);
        assert_eq!(card.key(&Key::Named(NamedKey::Space)), ListPress::Moved);
        assert_eq!(
            card.press(&chrome, go, window),
            ListPress::Chosen(ListAnswer {
                ticked: vec![false, true, false],
                row: 2
            })
        );
        assert!(!card.shown());
    }

    /// However long the list and small the window, the row the keys are on and both buttons are in
    /// the window, and Enter takes that row.
    #[test]
    fn the_row_of_the_keys_is_always_in_sight() {
        let chrome = Chrome::new().expect("the faces are compiled in");
        for window in [(320_u32, 300_u32, 1.0), (1200, 800, 2.0)] {
            let mut card = ListCard::default();
            card.show(asked(60, None));
            for at in 0..60 {
                let layout = Layout::of(&chrome, card.up.as_ref().expect("up"), at, window);
                let bottom = f32::from(u16::try_from(window.1).expect("small"));
                let row = layout.row(at);
                assert!(layout.shown.contains(&at));
                assert!(row.1 >= 0.0 && row.1 + row.3 <= bottom, "{row:?}");
                assert!(layout.go.1 + layout.go.3 <= bottom, "{:?}", layout.go);
                assert!(layout.cancel.0 + layout.cancel.2 <= layout.card.0 + layout.card.2);
                let _ = card.key(&Key::Named(NamedKey::ArrowDown));
            }
            assert!(matches!(
                card.key(&Key::Named(NamedKey::Enter)),
                ListPress::Chosen(ListAnswer { row: 59, .. })
            ));
        }
    }

    /// Escape and *Cancel* choose nothing.
    #[test]
    fn a_card_can_be_put_away() {
        let chrome = Chrome::new().expect("the faces are compiled in");
        let window = (900, 700, 1.0);
        let mut card = ListCard::default();
        card.show(asked(1, None));
        let layout = Layout::of(&chrome, card.up.as_ref().expect("up"), 0, window);
        assert_eq!(
            card.press(&chrome, middle(layout.cancel), window),
            ListPress::Closed
        );
        card.show(asked(1, None));
        assert_eq!(card.key(&Key::Named(NamedKey::Escape)), ListPress::Closed);
        assert!(!card.shown());
    }
}
