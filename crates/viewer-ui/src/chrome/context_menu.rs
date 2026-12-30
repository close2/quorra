//! The menu of a right click, as the window that draws its own controls draws it (ADRs 10755, 11212).
//!
//! What it offers is `viewer_host::context_menu`'s. Here are its shape, its keys and its pointer. **The
//! geometry is computed once and used twice**, to draw the lines and to say which one a press landed
//! on, for [`super::ChoiceList`]'s reason.

use std::borrow::Cow;

use pdf_render::{DisplayList, Size};
use viewer_accessibility::{Asked, Part};
use viewer_host::menu::{Submenu, Task};
use viewer_host::picture::PictureSize;
use winit::keyboard::{Key, NamedKey};

use super::commands::{Rectangle, draw_picture, within};
use super::{
    CARD_INK, CARD_PAPER, Chrome, DIMMED, EDGE, RESTRICTION_CURSOR, Style, TEXT_SIZE, rectangle,
};

/// How tall a line is, in logical pixels.
const ROW: f32 = 28.0;

/// How tall the line drawn between two groups stands.
const BETWEEN: f32 = 9.0;

/// The card's inner edge above the first line, below the last one and beside each.
const PADDING: f32 = 6.0;

/// The narrowest it is.
const NARROWEST: f32 = 180.0;

/// The room between a line's name and its key.
const GAP: f32 = 28.0;

/// What a line of the menu does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextLineDoes {
    /// The command at this place in `viewer_host::menu::ENTRIES`.
    Command(usize),
    /// What this letter does with Control in the field being typed into. The two toolkits' fields have
    /// a menu of their own with these lines, and this window's field is drawn by it.
    InTheField(&'static str),
    /// This task is chosen in the row of tools.
    Task(Task),
    /// The size at this place in `viewer_host::tools::SIZES`.
    Size(usize),
    /// Another list takes this one's place: the menu a bar has behind its *more*.
    Open(&'static Submenu),
}

/// One line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextLine {
    /// What it says.
    pub name: Cow<'static, str>,
    /// Its key.
    pub key: Option<String>,
    /// Why it can do nothing now, which stands where its key would.
    pub dimmed: Option<&'static str>,
    /// What it does.
    pub does: ContextLineDoes,
}

impl ContextLine {
    /// What stands at the line's end: why it can do nothing, or its key.
    fn beside(&self) -> Option<&str> {
        self.dimmed.or(self.key.as_deref())
    }
}

/// What a key or a press did to the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextPress {
    /// Nothing that is seen.
    Nothing,
    /// It is to be drawn again.
    Changed,
    /// It is to be taken away.
    Closed,
    /// The person chose this line, and it is to be taken away.
    Chose(ContextLineDoes),
}

/// A menu that is open.
#[derive(Debug, Clone)]
pub struct ContextCard {
    /// What a screen reader calls it.
    name: &'static str,
    /// The lines, group by group.
    groups: Vec<Vec<ContextLine>>,
    /// Where it opens, in device pixels of the window: a corner of it is here.
    at: (f32, f32),
    /// The line the keyboard or the pointer is on.
    chosen: Option<usize>,
}

impl ContextCard {
    /// The menu called `name` with `groups` of lines at `at`, in device pixels of the window. The
    /// keyboard is on its first line where it was opened `by_key`.
    #[must_use]
    pub fn new(
        name: &'static str,
        groups: Vec<Vec<ContextLine>>,
        at: (f32, f32),
        by_key: bool,
    ) -> Self {
        Self {
            name,
            groups,
            at,
            chosen: by_key.then_some(0),
        }
    }

    /// The same menu with the keyboard on the line at `chosen`, as a list opens on what is chosen now.
    #[must_use]
    pub fn on(mut self, chosen: Option<usize>) -> Self {
        self.chosen = chosen;
        self
    }

    /// Where it was opened.
    #[must_use]
    pub const fn at(&self) -> (f32, f32) {
        self.at
    }

    /// The lines in their order.
    pub fn lines(&self) -> impl Iterator<Item = &ContextLine> {
        self.groups.iter().flatten()
    }

    /// A key while the menu is open. Every key is the menu's.
    pub fn key(&mut self, key: &Key<&str>) -> ContextPress {
        let last = self.lines().count().saturating_sub(1);
        self.chosen = match key {
            Key::Named(NamedKey::Escape | NamedKey::ContextMenu | NamedKey::F10) => {
                return ContextPress::Closed;
            }
            Key::Named(NamedKey::Enter | NamedKey::Space) => {
                return self.choose(self.chosen);
            }
            Key::Named(NamedKey::ArrowDown) => Some(
                self.chosen
                    .map_or(0, |at| if at == last { 0 } else { at.saturating_add(1) }),
            ),
            Key::Named(NamedKey::ArrowUp) => Some(
                self.chosen
                    .map_or(last, |at| at.checked_sub(1).unwrap_or(last)),
            ),
            Key::Named(NamedKey::Home) => Some(0),
            Key::Named(NamedKey::End) => Some(last),
            _ => return ContextPress::Nothing,
        };
        ContextPress::Changed
    }

    /// The pointer is at `at`, in the window's device pixels. Whether the menu is to be drawn again.
    pub fn point_at(&mut self, at: (f32, f32), chrome: &Chrome, window: (u32, u32, f32)) -> bool {
        let over = Layout::of(self, chrome, window).line_at(at);
        // Off every line the choice stays, so that the keyboard goes on from it.
        let moved = over.is_some() && over != self.chosen;
        if moved {
            self.chosen = over;
        }
        moved
    }

    /// A press at `at`, in the window's device pixels: on a line it is chosen, and beside the card the
    /// menu closes.
    pub fn press(
        &mut self,
        at: (f32, f32),
        chrome: &Chrome,
        window: (u32, u32, f32),
    ) -> ContextPress {
        let layout = Layout::of(self, chrome, window);
        if within(layout.card, at) {
            self.choose(layout.line_at(at))
        } else {
            ContextPress::Closed
        }
    }

    /// The line at `at` is done.
    fn choose(&self, at: Option<usize>) -> ContextPress {
        at.and_then(|at| self.lines().nth(at))
            .filter(|line| line.dimmed.is_none())
            .map_or(ContextPress::Nothing, |line| ContextPress::Chose(line.does))
    }

    /// The menu in device pixels of the window.
    #[must_use]
    pub fn draw(&self, chrome: &Chrome, window: (u32, u32, f32)) -> DisplayList {
        let (width, height, scale) = window;
        let layout = Layout::of(self, chrome, window);
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's extent in pixels, which is thousands"
        )]
        let mut list = DisplayList::new(Size::new(width as f32, height as f32));
        let (x, y, wide, tall) = layout.card;
        let edge = scale.max(1.0);
        rectangle(
            &mut list,
            (x - edge, y - edge, wide + 2.0 * edge, tall + 2.0 * edge),
            DIMMED,
        );
        rectangle(&mut list, layout.card, CARD_PAPER);
        for &(top, _) in layout.rows.iter().filter(|(_, first)| *first).skip(1) {
            let middle = top - BETWEEN * scale / 2.0;
            rectangle(&mut list, (x, middle, wide, edge), EDGE);
        }
        let (size, small) = (sizes(scale).0, sizes(scale).1);
        for ((nth, line), &(top, _)) in self.lines().enumerate().zip(&layout.rows) {
            let row = (x, top, wide, ROW * scale);
            if self.chosen == Some(nth) {
                rectangle(&mut list, row, RESTRICTION_CURSOR);
            }
            let square = PictureSize::Menu.extent() * scale;
            let left = x + 2.0 * PADDING * scale;
            draw_picture(
                &mut list,
                &line.name,
                (left, top + (ROW * scale - square) / 2.0),
                scale,
                line.dimmed.is_some(),
            );
            let baseline = top + ROW * scale / 2.0 + size * 0.35;
            chrome.text(
                &mut list,
                &line.name,
                (left + square + 2.0 * PADDING * scale, baseline),
                size,
                Style::default(),
                if line.dimmed.is_some() {
                    DIMMED
                } else {
                    CARD_INK
                },
            );
            if let Some(key) = line.beside() {
                let wide_key = chrome.width(key, small, Style::default());
                chrome.text(
                    &mut list,
                    key,
                    (x + wide - 2.0 * PADDING * scale - wide_key, baseline),
                    small,
                    Style::default(),
                    DIMMED,
                );
            }
        }
        list
    }

    /// The menu in words, the line the keyboard is on named as the chosen one.
    #[must_use]
    pub fn aloud(&self) -> Asked {
        Asked {
            title: self.name.to_owned(),
            parts: self
                .lines()
                .enumerate()
                .map(|(nth, line)| Part::Row {
                    words: match line.beside() {
                        Some(key) => format!("{}, {key}", line.name),
                        None => line.name.to_string(),
                    },
                    chosen: self.chosen == Some(nth),
                })
                .collect(),
        }
    }
}

/// The size of a line's name, and of its key.
fn sizes(scale: f32) -> (f32, f32) {
    ((TEXT_SIZE + 1.0) * scale, (TEXT_SIZE - 1.0) * scale)
}

/// Where everything of the menu is.
struct Layout {
    /// The card.
    card: Rectangle,
    /// The top of each line, and whether it is the first of its group.
    rows: Vec<(f32, bool)>,
    /// How tall a line is.
    row: f32,
}

impl Layout {
    /// The menu `of` this window's width, height and scale: down and to the right of its point, and on
    /// the other side of it where there is no room.
    fn of(menu: &ContextCard, chrome: &Chrome, (width, height, scale): (u32, u32, f32)) -> Self {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's extent in pixels, which is thousands"
        )]
        let (window_wide, window_tall) = (width as f32, height as f32);
        let (size, small) = sizes(scale);
        let widest = menu
            .lines()
            .map(|line| {
                let key = line.beside().map_or(0.0, |key| {
                    GAP * scale + chrome.width(key, small, Style::default())
                });
                chrome.width(&line.name, size, Style::default()) + key
            })
            .fold(0.0, f32::max);
        let wide = (widest + (6.0 * PADDING + PictureSize::Menu.extent()) * scale)
            .max(NARROWEST * scale)
            .min(window_wide);
        let mut rows = Vec::new();
        let mut down = PADDING * scale;
        for (nth, group) in menu.groups.iter().enumerate() {
            if nth > 0 {
                down += BETWEEN * scale;
            }
            for (at, _) in group.iter().enumerate() {
                rows.push((down, at == 0));
                down += ROW * scale;
            }
        }
        let tall = down + PADDING * scale;
        let beside = |at: f32, long: f32, room: f32| {
            let other = if at + long > room { at - long } else { at };
            other.min(room - long).max(0.0)
        };
        let left = beside(menu.at.0, wide, window_wide);
        let top = beside(menu.at.1, tall, window_tall);
        for (row, _) in &mut rows {
            *row += top;
        }
        Self {
            card: (left, top, wide, tall),
            rows,
            row: ROW * scale,
        }
    }

    /// Which line is at `at`.
    fn line_at(&self, at: (f32, f32)) -> Option<usize> {
        self.rows
            .iter()
            .position(|(top, _)| within((self.card.0, *top, self.card.2, self.row), at))
    }
}

#[cfg(test)]
mod tests {
    use viewer_accessibility::Part;
    use winit::keyboard::{Key, NamedKey};

    use super::{ContextCard, ContextLine, ContextLineDoes, ContextPress, Layout};
    use crate::chrome::Chrome;

    const WINDOW: (u32, u32, f32) = (900, 700, 1.0);

    /// A menu of three lines in two groups.
    fn menu(at: (f32, f32), by_key: bool) -> ContextCard {
        let line = |name: &'static str, does| ContextLine {
            name: name.into(),
            key: Some("Ctrl+X".to_owned()),
            dimmed: None,
            does: ContextLineDoes::Command(does),
        };
        ContextCard::new(
            "For the page",
            vec![
                vec![line("Copy", 1), line("Select All", 2)],
                vec![line("Fit Page", 3)],
            ],
            at,
            by_key,
        )
    }

    /// At every corner of the window the whole menu is inside it, and it never lies over the point it
    /// was opened at.
    #[test]
    fn it_stays_inside_the_window() {
        let chrome = Chrome::new().expect("the face is compiled in");
        for scale in [1.0, 2.0] {
            for at in [
                (1.0, 1.0),
                (899.0, 1.0),
                (1.0, 699.0),
                (899.0, 699.0),
                (450.0, 350.0),
            ] {
                let layout = Layout::of(&menu(at, false), &chrome, (900, 700, scale));
                let (x, y, wide, tall) = layout.card;
                assert!(x >= 0.0 && y >= 0.0 && x + wide <= 900.0 && y + tall <= 700.0);
                let inside = at.0 > x && at.0 < x + wide && at.1 > y && at.1 < y + tall;
                assert!(!inside, "{at:?} is under {:?}", layout.card);
            }
        }
    }

    /// A press does the line it is drawn on, one between two groups does nothing, and one beside the
    /// menu closes it.
    #[test]
    fn a_press_does_the_line_under_it() {
        let chrome = Chrome::new().expect("the face is compiled in");
        let mut card = menu((100.0, 100.0), false);
        let layout = Layout::of(&card, &chrome, WINDOW);
        for (nth, (top, _)) in layout.rows.iter().enumerate() {
            let at = (layout.card.0 + 20.0, top + 5.0);
            assert_eq!(
                card.press(at, &chrome, WINDOW),
                ContextPress::Chose(ContextLineDoes::Command(nth.saturating_add(1)))
            );
        }
        let between = (120.0, layout.rows[2].0 - 2.0);
        assert_eq!(card.press(between, &chrome, WINDOW), ContextPress::Nothing);
        assert_eq!(
            card.press((20.0, 20.0), &chrome, WINDOW),
            ContextPress::Closed
        );
    }

    /// The arrows go round, Enter does the line they are on, and Escape closes the menu.
    #[test]
    fn the_keyboard_goes_through_it() {
        let named = |key| Key::Named(key);
        let mut card = menu((0.0, 0.0), true);
        card.key(&named(NamedKey::ArrowUp));
        assert_eq!(
            card.key(&named(NamedKey::Enter)),
            ContextPress::Chose(ContextLineDoes::Command(3))
        );
        card.key(&named(NamedKey::ArrowDown));
        assert_eq!(
            card.key(&named(NamedKey::Enter)),
            ContextPress::Chose(ContextLineDoes::Command(1))
        );
        assert_eq!(card.key(&named(NamedKey::Escape)), ContextPress::Closed);
        // Opened with the pointer, no line is chosen until one is pointed at.
        let mut card = menu((0.0, 0.0), false);
        assert_eq!(card.key(&named(NamedKey::Enter)), ContextPress::Nothing);
    }

    /// A screen reader is told the name, the lines with their keys, and the chosen one.
    #[test]
    fn it_is_read_out() {
        let asked = menu((0.0, 0.0), true).aloud();
        assert_eq!(asked.title, "For the page");
        assert_eq!(asked.parts.len(), 3);
        assert!(matches!(
            &asked.parts[0],
            Part::Row { chosen: true, words } if words == "Copy, Ctrl+X"
        ));
    }
}
