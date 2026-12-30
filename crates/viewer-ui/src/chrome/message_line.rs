//! The line above the page and the list of the rest behind it, as the window that draws its own controls
//! draws them (ADRs 10759, 11213).
//!
//! What they say is `viewer_host::message_line`'s. Here are their shape and where a press lands. **The
//! geometry is computed once and used twice**, for [`super::ChoiceList`]'s reason.

use pdf_render::{Color, DisplayList, Size};
use viewer_host::message_line::{ActDoes, Kind};
use viewer_host::picture::PictureSize;

use super::commands::{Rectangle, draw_picture, within};
use super::{
    CARD_INK, CARD_PAPER, Chrome, DIMMED, EDGE, RESTRICTION_CURSOR, Style, TEXT_SIZE, rectangle,
};

/// How tall the line is with one line of words, in logical pixels, and what it is taken to be before
/// there is one.
pub const LINE_HEIGHT: f32 = 40.0;

/// The narrowest page's area in which the line shows its buttons, in logical pixels; in a narrower one
/// they stand in the list its last button but one opens.
pub const ROOM_FOR_BUTTONS: f32 = 620.0;

/// How tall a button is.
const BUTTON: f32 = 26.0;

/// The room beside everything.
const GAP: f32 = 8.0;

/// How wide the list of the rest is, where the window has the room.
const LIST: f32 = 400.0;

/// What a button of the line does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineDoes {
    /// What the line with this number offers.
    Act(u64, ActDoes),
    /// The list of the rest opens, or closes.
    Rest,
    /// *Hide It*, on the line with this number.
    Hide(u64),
}

/// One button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineButton {
    /// What it says; *Hide It* is drawn as its picture.
    pub label: String,
    /// Whether it can do nothing yet: it is drawn pale, and a press on it says why.
    pub dimmed: bool,
    /// What it does.
    pub does: LineDoes,
}

/// One thing said, with its buttons, the last of them *Hide It*.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineRow {
    /// What kind of thing it says.
    pub kind: Kind,
    /// The sentence.
    pub sentence: String,
    /// Its buttons.
    pub buttons: Vec<LineButton>,
}

/// The line above the page, and the list behind it while that is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageLine {
    /// The line itself, and then the rows of the open list.
    pub rows: Vec<LineRow>,
    /// The button the keyboard is on, counted through all the rows.
    pub chosen: Option<usize>,
}

/// Where the line stands, in device pixels of the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinePlace {
    /// Its left edge.
    pub left: f32,
    /// Its top.
    pub top: f32,
    /// How wide it is.
    pub width: f32,
    /// The window's scale.
    pub scale: f32,
}

/// Where one row is.
struct RowAt {
    /// All of it.
    ground: Rectangle,
    /// The top of its picture's line.
    first: f32,
    /// Its words, line by line.
    lines: Vec<pdf_font::shaping::Label>,
    /// Its buttons.
    buttons: Vec<Rectangle>,
}

impl MessageLine {
    /// Every button, in the order the keyboard goes through them.
    pub fn buttons(&self) -> impl Iterator<Item = &LineButton> {
        self.rows.iter().flat_map(|row| &row.buttons)
    }

    /// How tall the line is without its list, in device pixels.
    #[must_use]
    pub fn height(&self, chrome: &Chrome, place: LinePlace) -> f32 {
        self.laid_out(chrome, place)
            .first()
            .map_or(0.0, |row| row.ground.3.ceil())
    }

    /// What a press at `at`, in the window's device pixels, does: a button, `Some(None)` where it lands on
    /// the line or its list and on no button, and `None` beside them.
    #[must_use]
    pub fn pressed(
        &self,
        at: (f32, f32),
        chrome: &Chrome,
        place: LinePlace,
    ) -> Option<Option<LineDoes>> {
        // The list lies over the page and the line over neither, so the last row is asked first.
        self.laid_out(chrome, place)
            .iter()
            .zip(&self.rows)
            .rev()
            .find(|(row, _)| within(row.ground, at))
            .map(|(row, said)| {
                row.buttons
                    .iter()
                    .zip(&said.buttons)
                    .find(|(button, _)| within(**button, at))
                    .map(|(_, button)| button.does)
            })
    }

    /// The line and its list, in a window of this extent.
    #[must_use]
    pub fn draw(
        &self,
        chrome: &Chrome,
        place: LinePlace,
        (width, height): (u32, u32),
    ) -> DisplayList {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's extent in pixels, which is thousands"
        )]
        let mut list = DisplayList::new(Size::new(width as f32, height as f32));
        let scale = place.scale;
        let edge = scale.max(1.0);
        let size = (TEXT_SIZE + 1.0) * scale;
        let rows = self.laid_out(chrome, place);
        if let (Some(first), Some(last)) = (rows.get(1), rows.last()) {
            let (x, y, wide, _) = first.ground;
            let tall = last.ground.1 + last.ground.3 - y;
            rectangle(
                &mut list,
                (x - edge, y - edge, wide + 2.0 * edge, tall + 2.0 * edge),
                EDGE,
            );
        }
        let mut counted = 0_usize;
        for (at, said) in rows.iter().zip(&self.rows) {
            let (x, y, wide, tall) = at.ground;
            rectangle(&mut list, at.ground, ground_of(said.kind));
            rectangle(&mut list, (x, y + tall - edge, wide, edge), EDGE);
            let square = PictureSize::Menu.extent() * scale;
            draw_picture(
                &mut list,
                said.kind.picture(),
                (x + GAP * scale, at.first + (BUTTON * scale - square) / 2.0),
                scale,
                false,
            );
            let left = x + (2.0 * GAP) * scale + square;
            let mut baseline = at.first + BUTTON * scale / 2.0 + size * 0.35;
            for line in &at.lines {
                chrome.label(
                    &mut list,
                    line,
                    (left, baseline),
                    size,
                    Style::default(),
                    CARD_INK,
                );
                baseline += size * 1.3;
            }
            for (button, place) in said.buttons.iter().zip(&at.buttons) {
                let chosen = self.chosen == Some(counted);
                counted = counted.saturating_add(1);
                let (x, y, wide, tall) = *place;
                if matches!(button.does, LineDoes::Hide(_)) {
                    if chosen {
                        rectangle(&mut list, *place, RESTRICTION_CURSOR);
                    }
                    let corner = (x + (wide - square) / 2.0, y + (tall - square) / 2.0);
                    draw_picture(&mut list, "Hide It", corner, scale, false);
                    continue;
                }
                rectangle(&mut list, *place, EDGE);
                let inside = (x + edge, y + edge, wide - 2.0 * edge, tall - 2.0 * edge);
                let paper = if chosen {
                    RESTRICTION_CURSOR
                } else {
                    CARD_PAPER
                };
                rectangle(&mut list, inside, CARD_PAPER);
                rectangle(&mut list, inside, paper);
                chrome.text(
                    &mut list,
                    &button.label,
                    (x + GAP * scale, y + tall / 2.0 + size * 0.35),
                    size,
                    Style::default(),
                    if button.dimmed { DIMMED } else { CARD_INK },
                );
            }
        }
        list
    }

    /// Where every row is: the line with its buttons at its end, and beneath it, at the line's right
    /// edge, the list, whose rows have their buttons under their words.
    fn laid_out(&self, chrome: &Chrome, place: LinePlace) -> Vec<RowAt> {
        let scale = place.scale;
        let size = (TEXT_SIZE + 1.0) * scale;
        let gap = GAP * scale;
        let tall = BUTTON * scale;
        let words_begin = 2.0 * gap + PictureSize::Menu.extent() * scale;
        let wide = |button: &LineButton| match button.does {
            LineDoes::Hide(_) => tall,
            _ => chrome.width(&button.label, size, Style::default()) + 2.0 * gap,
        };
        let words = |sentence: &str, room: f32| {
            let lines = super::wrap(chrome, sentence, size, room.max(size));
            #[expect(
                clippy::cast_precision_loss,
                reason = "how many lines a sentence has, which is a few"
            )]
            let more = lines.len().saturating_sub(1) as f32;
            (lines, tall + more * size * 1.3)
        };
        let mut placed = Vec::new();
        let mut top = place.top;
        for (nth, row) in self.rows.iter().enumerate() {
            let in_the_list = nth > 0;
            let (left, width) = if in_the_list {
                let width = (LIST * scale).min(place.width);
                (place.left + place.width - width, width)
            } else {
                (place.left, place.width)
            };
            let inner = (LINE_HEIGHT * scale - tall) / 2.0;
            // From the right: *Hide It* beside the words, and in the line the others too.
            let beside =
                |button: &&LineButton| !in_the_list || matches!(button.does, LineDoes::Hide(_));
            let taken: f32 = row
                .buttons
                .iter()
                .filter(beside)
                .map(|one| wide(one) + gap)
                .sum();
            let (lines, words_tall) = words(&row.sentence, width - words_begin - taken - gap);
            let first = top + inner;
            let under = in_the_list && row.buttons.len() > 1;
            let mut right = left + width - gap;
            let mut below = left + width - gap;
            let mut buttons: Vec<Rectangle> = row
                .buttons
                .iter()
                .rev()
                .map(|button| {
                    let long = wide(button);
                    let (edge, y) = if beside(&button) {
                        (&mut right, first)
                    } else {
                        (&mut below, first + words_tall + gap / 2.0)
                    };
                    let at = (*edge - long, y, long, tall);
                    *edge -= long + gap;
                    at
                })
                .collect();
            buttons.reverse();
            let high = words_tall + 2.0 * inner + if under { tall + gap / 2.0 } else { 0.0 };
            placed.push(RowAt {
                ground: (left, top, width, high),
                first,
                lines,
                buttons,
            });
            top += high;
        }
        placed
    }
}

/// The paper of a line of this kind: a little of the colour the two desktops give it.
const fn ground_of(kind: Kind) -> Color {
    let (r, g, b) = match kind {
        Kind::MayBeWrong => (1.0, 0.94, 0.78),
        Kind::Decide | Kind::CanBeDone => (0.88, 0.94, 1.0),
        Kind::Done => (0.88, 0.96, 0.88),
    };
    Color { r, g, b, a: 1.0 }
}

#[cfg(test)]
mod tests {
    use viewer_host::message_line::{ActDoes, Kind};

    use super::{LINE_HEIGHT, LineButton, LineDoes, LinePlace, LineRow, MessageLine};
    use crate::chrome::Chrome;

    fn row(number: u64, sentence: &str) -> LineRow {
        let button = |label: &str, does| LineButton {
            label: label.to_owned(),
            dimmed: false,
            does,
        };
        LineRow {
            kind: Kind::MayBeWrong,
            sentence: sentence.to_owned(),
            buttons: vec![
                button("Why?", LineDoes::Act(number, ActDoes::Notices)),
                button("Hide It", LineDoes::Hide(number)),
            ],
        }
    }

    fn place(width: f32) -> LinePlace {
        LinePlace {
            left: 100.0,
            top: 0.0,
            width,
            scale: 1.0,
        }
    }

    /// A press does the button it is drawn on, one on the words does nothing and goes no further, and one
    /// on the page is the page's.
    #[test]
    fn a_press_does_the_button_under_it() {
        let chrome = Chrome::new().expect("the face is compiled in");
        let line = MessageLine {
            rows: vec![row(1, "One thing."), row(2, "Another thing.")],
            chosen: None,
        };
        for (nth, at) in line.laid_out(&chrome, place(800.0)).iter().enumerate() {
            for (button, said) in at.buttons.iter().zip(&line.rows[nth].buttons) {
                let middle = (button.0 + button.2 / 2.0, button.1 + button.3 / 2.0);
                let does = line.pressed(middle, &chrome, place(800.0));
                assert_eq!(does, Some(Some(said.does)));
            }
        }
        assert_eq!(
            line.pressed((130.0, 20.0), &chrome, place(800.0)),
            Some(None)
        );
        assert_eq!(line.pressed((130.0, 300.0), &chrome, place(800.0)), None);
        assert_eq!(line.pressed((50.0, 20.0), &chrome, place(800.0)), None);
    }

    /// In a narrow window the words take another line and the row grows by it; nothing is cut.
    #[test]
    fn a_narrow_line_is_taller() {
        let chrome = Chrome::new().expect("the face is compiled in");
        let line = MessageLine {
            rows: vec![row(
                1,
                "This file is damaged. It was mended for reading, and something may be missing.",
            )],
            chosen: None,
        };
        assert!((line.height(&chrome, place(900.0)) - LINE_HEIGHT).abs() < 0.5);
        assert!(line.height(&chrome, place(320.0)) > LINE_HEIGHT);
    }
}
