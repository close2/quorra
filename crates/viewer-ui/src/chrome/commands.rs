//! *Find a Command…*, as the two windows that draw their own controls draw it (ADR 11166).
//!
//! What is found and what each line says are [`viewer_host::command_search`]'s, for every window. Here
//! are the card's shape, its keys and its pointer. **The geometry is computed once and used twice**, to
//! draw the lines and to say which one a press landed on, for [`super::ChoiceList`]'s reason.

use std::sync::Arc;

use pdf_render::{Command, DisplayList, FillRule, Paint, Transform};
use viewer_accessibility::{Asked, Part};
use viewer_host::command_search::{KEYS, Line, PROMPT, Search, nothing_found};
use viewer_host::menu::Entry;
use viewer_host::picture::{PictureSize, picture};
use winit::keyboard::{Key, NamedKey};

use super::{
    CARD_INK, CARD_PADDING, CARD_PAPER, Chrome, DIMMED, EDGE, PASSWORD_FIELD, RESTRICTION_CURSOR,
    Style, TEXT_SIZE, dimmed, elide, rectangle, wrap,
};

/// The list's name, which is the command's without its dots.
const TITLE: &str = "Find a Command";

/// How wide the card is, in logical pixels: room for the longest reason on one line.
const WIDTH: f32 = 560.0;

/// How tall the field one types in is.
const FIELD: f32 = 32.0;

/// How tall one command is: its name over the way to it.
const ROW: f32 = 38.0;

/// How tall the line about the keys is.
const FOOT: f32 = 32.0;

/// The most commands shown at once.
const MOST: usize = 12;

/// The card's distance from the window's edges.
const MARGIN: f32 = 24.0;

/// The colour a destructive picture's second shape has.
const RED: pdf_render::Color = pdf_render::Color {
    r: 0.77,
    g: 0.17,
    b: 0.12,
    a: 1.0,
};

/// What a key, a press or the wheel did to the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandPress {
    /// Nothing that is seen.
    Nothing,
    /// The list is to be drawn again, or taken away.
    Changed,
    /// The person chose this command, and the list is gone.
    Chose(&'static Entry),
}

/// The list over the page.
#[derive(Debug, Clone, Default)]
pub struct CommandCard {
    /// What was typed and which line is chosen.
    pub search: Search,
}

impl CommandCard {
    /// A key while the list is up. Every key is the list's: what is no letter and moves nothing does
    /// nothing. `writes` is whether a character is typed, which with Control or Alt it is not.
    pub fn key(&mut self, key: &Key<&str>, writes: bool, lines: &[Line]) -> CommandPress {
        match key {
            Key::Named(NamedKey::Escape) => self.search.toggle(),
            Key::Named(NamedKey::Enter) => {
                return self.choose(lines, self.search.at(lines.len()));
            }
            Key::Named(NamedKey::ArrowUp) => self.search.step(-1, lines.len()),
            Key::Named(NamedKey::ArrowDown) => self.search.step(1, lines.len()),
            Key::Named(NamedKey::PageUp) => self.search.step(-8, lines.len()),
            Key::Named(NamedKey::PageDown) => self.search.step(8, lines.len()),
            Key::Named(NamedKey::Backspace) => self.search.backspace(),
            Key::Named(NamedKey::Space) => self.search.write(" "),
            Key::Character(text) if writes => self.search.write(text),
            _ => return CommandPress::Nothing,
        }
        CommandPress::Changed
    }

    /// A press at `at`, in the window's device pixels: a command is chosen, and a press beside the card
    /// closes it.
    pub fn press(
        &mut self,
        at: (f32, f32),
        window: (u32, u32, f32),
        lines: &[Line],
    ) -> CommandPress {
        let layout = Layout::of(window, lines.len(), self.search.at(lines.len()));
        if !within(layout.card, at) {
            self.search.toggle();
            return CommandPress::Changed;
        }
        match layout.line_at(at) {
            Some(line) => {
                self.search.point_at(line);
                self.choose(lines, line)
            }
            None => CommandPress::Nothing,
        }
    }

    /// The line at `at` in `lines` is done, where it can be; where it cannot, the choice stays on it.
    fn choose(&mut self, lines: &[Line], at: usize) -> CommandPress {
        lines
            .get(at)
            .and_then(|line| self.search.choose(line))
            .map_or(CommandPress::Changed, CommandPress::Chose)
    }

    /// The card in device pixels of the window, where it is up.
    #[must_use]
    pub fn draw(
        &self,
        chrome: &Chrome,
        window: (u32, u32, f32),
        lines: &[Line],
    ) -> Option<DisplayList> {
        if !self.search.shown {
            return None;
        }
        let (width, height, scale) = window;
        let chosen = self.search.at(lines.len());
        let layout = Layout::of(window, lines.len(), chosen);
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's extent in pixels, which is thousands"
        )]
        let mut list = dimmed(width as f32, height as f32);
        rectangle(&mut list, layout.card, CARD_PAPER);
        self.draw_field(&mut list, chrome, &layout, scale);
        for (nth, line) in lines
            .iter()
            .enumerate()
            .skip(layout.first)
            .take(layout.shown)
        {
            draw_line(
                &mut list,
                chrome,
                line,
                layout.row(nth),
                nth == chosen,
                scale,
            );
        }
        let size = TEXT_SIZE * scale;
        let left = layout.field.0;
        if lines.is_empty() {
            let mut baseline = layout.rows + size * 1.5;
            for label in wrap(
                chrome,
                &nothing_found(self.search.typed()),
                size,
                layout.field.2,
            ) {
                chrome.label(
                    &mut list,
                    &label,
                    (left, baseline),
                    size,
                    Style::default(),
                    CARD_INK,
                );
                baseline += size * 1.5;
            }
        }
        let foot = layout.card.1 + layout.card.3 - CARD_PADDING * scale * 0.7;
        let keys = elide(chrome, KEYS, size, Style::default(), layout.field.2);
        chrome.text(
            &mut list,
            &keys,
            (left, foot),
            size,
            Style::default(),
            DIMMED,
        );
        Some(list)
    }

    /// The field, with what was typed and the caret behind it, or what to type.
    fn draw_field(&self, list: &mut DisplayList, chrome: &Chrome, layout: &Layout, scale: f32) {
        let (x, y, wide, tall) = layout.field;
        rectangle(list, layout.field, EDGE);
        rectangle(
            list,
            (x + scale, y + scale, wide - 2.0 * scale, tall - 2.0 * scale),
            PASSWORD_FIELD,
        );
        let size = (TEXT_SIZE + 1.0) * scale;
        let inner = 10.0 * scale;
        let baseline = y + tall / 2.0 + size * 0.35;
        let typed = self.search.typed();
        let after = if typed.is_empty() {
            let prompt = elide(chrome, PROMPT, size, Style::default(), wide - 2.0 * inner);
            chrome.text(
                list,
                &prompt,
                (x + inner + 3.0 * scale, baseline),
                size,
                Style::default(),
                DIMMED,
            );
            x + inner
        } else {
            let typed = elide(chrome, typed, size, Style::default(), wide - 2.0 * inner);
            chrome.text(
                list,
                &typed,
                (x + inner, baseline),
                size,
                Style::default(),
                CARD_INK,
            )
        };
        rectangle(
            list,
            (after + scale, y + tall * 0.22, scale.max(1.0), tall * 0.56),
            CARD_INK,
        );
    }

    /// The card in words, where it is up: the lines on the screen, the chosen one named.
    #[must_use]
    pub fn aloud(&self, lines: &[Line]) -> Option<Asked> {
        if !self.search.shown {
            return None;
        }
        let chosen = self.search.at(lines.len());
        let mut parts = vec![Part::Entry {
            name: PROMPT.to_owned(),
            shows: self.search.typed().to_owned(),
            password: false,
        }];
        if lines.is_empty() {
            parts.push(Part::Status(nothing_found(self.search.typed())));
        }
        let first = first_shown(chosen, MOST, lines.len());
        parts.extend(
            lines
                .iter()
                .enumerate()
                .skip(first)
                .take(MOST)
                .map(|(nth, line)| Part::Row {
                    words: match &line.key {
                        Some(key) => format!("{}, {key}. {}", line.name, line.beneath()),
                        None => format!("{}. {}", line.name, line.beneath()),
                    },
                    chosen: nth == chosen,
                }),
        );
        parts.push(Part::Words(KEYS.to_owned()));
        Some(Asked {
            title: TITLE.to_owned(),
            parts,
        })
    }
}

/// The picture of the command called `name` as a menu has it, where it has one, with its corner at `at`.
pub(super) fn draw_picture(
    list: &mut DisplayList,
    name: &str,
    at: (f32, f32),
    scale: f32,
    faint: bool,
) {
    draw_picture_of(list, name, at, scale, faint, PictureSize::Menu);
}

/// [`draw_picture`] at another size.
pub(super) fn draw_picture_of(
    list: &mut DisplayList,
    name: &str,
    at: (f32, f32),
    scale: f32,
    faint: bool,
    size: PictureSize,
) {
    let Some(picture) = picture(name) else {
        return;
    };
    let shapes = picture.shapes(size, false);
    let place = Transform::scale(scale, scale).then(Transform::translate(at.0, at.1));
    let (ink, red) = if faint {
        (DIMMED, DIMMED)
    } else {
        (CARD_INK, RED)
    };
    for (path, colour) in [(Some(shapes.ink), ink), (shapes.destructive, red)] {
        let Some(path) = path else { continue };
        list.push(Command::Fill {
            path: Arc::new(path),
            transform: place,
            fill_rule: FillRule::NonZero,
            paint: Paint::Solid(colour),
            clip: None,
            mask: None,
            blend: pdf_render::BlendMode::Normal,
        });
    }
}

/// One command: its picture, its name with its key at the right, and what is beneath the name.
fn draw_line(
    list: &mut DisplayList,
    chrome: &Chrome,
    line: &Line,
    row: Rectangle,
    chosen: bool,
    scale: f32,
) {
    let (x, y, wide, tall) = row;
    if chosen {
        rectangle(list, row, RESTRICTION_CURSOR);
    }
    let ink = if line.dimmed.is_some() {
        DIMMED
    } else {
        CARD_INK
    };
    let padding = CARD_PADDING * scale;
    let square = PictureSize::Menu.extent() * scale;
    let corner = (x + padding, y + (tall - square) / 2.0);
    draw_picture(list, line.name, corner, scale, line.dimmed.is_some());
    let left = x + padding + square + 12.0 * scale;
    let right = x + wide - padding;
    let (size, small) = ((TEXT_SIZE + 1.0) * scale, (TEXT_SIZE - 1.0) * scale);
    let baseline = y + tall * 0.42;
    let key = line.key.as_deref().unwrap_or_default();
    let key_wide = chrome.width(key, small, Style::default());
    chrome.text(
        list,
        key,
        (right - key_wide, baseline),
        small,
        Style::default(),
        DIMMED,
    );
    let name = elide(
        chrome,
        line.name,
        size,
        Style::default(),
        right - key_wide - left,
    );
    chrome.text(list, &name, (left, baseline), size, Style::default(), ink);
    let beneath = elide(
        chrome,
        &line.beneath(),
        small,
        Style::default(),
        right - left,
    );
    chrome.text(
        list,
        &beneath,
        (left, y + tall * 0.80),
        small,
        Style::default(),
        DIMMED,
    );
}

/// Left, top, width and height, in the window's device pixels.
pub(super) type Rectangle = (f32, f32, f32, f32);

/// Whether `at` is in `rectangle`.
pub(super) fn within((x, y, wide, tall): Rectangle, at: (f32, f32)) -> bool {
    (x..x + wide).contains(&at.0) && (y..y + tall).contains(&at.1)
}

/// The first line shown so that `chosen` is in the middle of `shown` where the ends allow it.
fn first_shown(chosen: usize, shown: usize, lines: usize) -> usize {
    chosen
        .saturating_sub(shown / 2)
        .min(lines.saturating_sub(shown))
}

/// Where everything on the card is.
struct Layout {
    /// The card.
    card: Rectangle,
    /// The field one types in.
    field: Rectangle,
    /// The top of the first line.
    rows: f32,
    /// How tall a line is.
    row: f32,
    /// The first line shown.
    first: usize,
    /// How many are shown.
    shown: usize,
}

impl Layout {
    /// The card in a window of this width, height and scale, with `lines` lines of which `chosen` is.
    fn of((width, height, scale): (u32, u32, f32), lines: usize, chosen: usize) -> Self {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's extent in pixels, which is thousands"
        )]
        let (window_wide, window_tall) = (width as f32, height as f32);
        let (padding, margin, row) = (CARD_PADDING * scale, MARGIN * scale, ROW * scale);
        let around = padding * 0.7 + FIELD * scale + padding * 0.5 + FOOT * scale;
        let room = (window_tall - 2.0 * margin - around) / row;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped between one and a dozen"
        )]
        #[expect(clippy::cast_precision_loss, reason = "a dozen")]
        let most = room.clamp(1.0, MOST as f32) as usize;
        let shown = lines.min(most);
        #[expect(clippy::cast_precision_loss, reason = "a dozen")]
        // Two lines' room for the sentence where nothing was found.
        let tall = around + row * shown.max(2) as f32;
        let wide = (WIDTH * scale).min(window_wide - margin);
        let (left, top) = ((window_wide - wide) / 2.0, margin);
        let field = (
            left + padding,
            top + padding * 0.7,
            wide - 2.0 * padding,
            FIELD * scale,
        );
        Self {
            card: (left, top, wide, tall),
            field,
            rows: field.1 + field.3 + padding * 0.5,
            row,
            first: first_shown(chosen, shown, lines),
            shown,
        }
    }

    /// Where line `nth` is, for one that is shown.
    fn row(&self, nth: usize) -> Rectangle {
        #[expect(clippy::cast_precision_loss, reason = "a dozen")]
        let above = nth.saturating_sub(self.first) as f32;
        (
            self.card.0,
            self.rows + self.row * above,
            self.card.2,
            self.row,
        )
    }

    /// Which line is at `at`.
    fn line_at(&self, at: (f32, f32)) -> Option<usize> {
        (self.first..self.first.saturating_add(self.shown)).find(|&nth| within(self.row(nth), at))
    }
}

#[cfg(test)]
mod tests {
    use viewer_accessibility::Part;
    use viewer_host::keys::System;
    use viewer_host::menu::Needs;
    use winit::keyboard::{Key, NamedKey};

    use super::{CommandCard, CommandPress, Layout};

    /// The command called `name`.
    fn named(name: &str) -> &'static viewer_host::menu::Entry {
        viewer_host::menu::ENTRIES
            .iter()
            .find(|entry| entry.label == name)
            .expect("the command is in the table")
    }

    /// The window the tests are in.
    const WINDOW: (u32, u32, f32) = (900, 700, 1.0);

    /// The lines of `card`, where nothing is marked on the page.
    fn lines(card: &CommandCard) -> Vec<viewer_host::command_search::Line> {
        card.search.lines(System::Plain, &|entry| {
            entry.missing(entry.needs == Needs::Nothing)
        })
    }

    /// A card that is up, with `typed` typed.
    fn typed(typed: &str) -> CommandCard {
        let mut card = CommandCard::default();
        card.search.toggle();
        for letter in typed.chars() {
            let now = lines(&card);
            let letter = letter.to_string();
            card.key(&Key::Character(letter.as_str()), true, &now);
        }
        card
    }

    /// Letters, Enter: the command is chosen and the list is gone.
    #[test]
    fn a_word_and_enter_do_the_command() {
        let mut card = typed("print");
        let now = lines(&card);
        assert_eq!(
            card.key(&Key::Named(NamedKey::Enter), false, &now),
            CommandPress::Chose(named("Print…"))
        );
        assert!(!card.search.shown);
    }

    /// A command that can do nothing now keeps the list up, its reason in its line.
    #[test]
    fn a_command_that_can_do_nothing_stays_with_its_reason() {
        let mut card = typed("highlight");
        let now = lines(&card);
        assert!(now[0].dimmed.is_some());
        card.key(&Key::Named(NamedKey::Enter), false, &now);
        assert!(card.search.shown);
    }

    /// A press does the command it is drawn on, at the top of the list and after it has moved, and one
    /// beside the card closes it.
    #[test]
    fn a_press_does_the_line_under_it() {
        for down in [0, 40] {
            let mut card = typed("");
            let now = lines(&card);
            card.search.step(down, now.len());
            let layout = Layout::of(WINDOW, now.len(), card.search.at(now.len()));
            let nth = (layout.first..layout.first + layout.shown)
                .find(|&nth| now[nth].dimmed.is_none())
                .expect("one that can be done");
            let (x, y, wide, tall) = layout.row(nth);
            assert_eq!(
                card.press((x + wide / 2.0, y + tall / 2.0), WINDOW, &now),
                CommandPress::Chose(named(now[nth].name))
            );
        }
        let mut card = typed("");
        let now = lines(&card);
        assert_eq!(card.press((2.0, 2.0), WINDOW, &now), CommandPress::Changed);
        assert!(!card.search.shown);
    }

    /// A small window shows fewer lines, all of them inside it, and the chosen one among them.
    #[test]
    fn a_small_window_shows_the_chosen_line() {
        for chosen in [0, 30, 59] {
            let layout = Layout::of((360, 260, 1.0), 60, chosen);
            assert!(layout.card.1 + layout.card.3 <= 260.0);
            assert!(layout.card.2 <= 360.0);
            assert!((layout.first..layout.first + layout.shown).contains(&chosen));
        }
    }

    /// The words of the chosen line say its name, its key and the way to it.
    #[test]
    fn the_chosen_line_is_read_out() {
        let card = typed("print");
        let asked = card.aloud(&lines(&card)).expect("it is up");
        assert!(asked.parts.iter().any(|part| matches!(
            part,
            Part::Row { chosen: true, words } if words == "Print…, Ctrl+P. File"
        )));
    }
}
