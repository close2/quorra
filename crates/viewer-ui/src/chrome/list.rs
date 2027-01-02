//! A card with a list on it, for the dialogues that are one in this window: the ticks of *Save a
//! Clean Copy…* (ADR 11330), the states of *Earlier States…* (ADR 11332) and the lines of *Save a Copy
//! with a Password…* (ADR 11375).
//!
//! The words are the caller's, and so is what an answer means. The card wraps them to the window, keeps
//! the row the keys are on in sight, and has its two buttons in the window whatever else there is no
//! room for.

use std::ops::Range;

use pdf_font::shaping::Label;
use pdf_render::{Command, DisplayList, Image, Transform};
use viewer_accessibility::{Asked, Part};
use viewer_host::list_dialogue::{ListAnswer, ListAsked, ListRow, Role, Typed};
use viewer_host::picture::PictureSize;
use viewer_host::remembered::pictures;
use winit::keyboard::{Key, NamedKey};

use super::commands::draw_picture_of;
use super::{
    CARD_INK, CARD_PADDING, CARD_PAPER, Chrome, DIMMED, RESTRICTION_CURSOR, Style, TEXT_SIZE,
    dimmed, rectangle, rows_in_view, wrap,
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
    up: Option<Up>,
}

/// What stands before a row's words for a small picture.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Room {
    /// Nothing: the words begin at the row's left.
    #[default]
    None,
    /// The room for one that is not there, or not yet.
    Empty,
    /// It.
    Picture(Image),
    /// The picture of this command of the menus, in the same room.
    Command(&'static str),
}

impl Room {
    /// The room of a row that has one, with `picture` where it is there.
    #[must_use]
    pub fn of(picture: Option<Image>) -> Self {
        picture.map_or(Self::Empty, Self::Picture)
    }
}

/// A card that is over the page.
#[derive(Debug, Clone)]
struct Up {
    asked: ListAsked,
    /// The row the keys are on.
    at: usize,
    /// What is typed, a line for each row that is typed in.
    typed: Typed,
    /// Whether what is typed can be read.
    shows: bool,
    /// Whether the rows that are [`ListRow::further`] are in sight.
    more: bool,
    /// What stands before each row's words, for as many rows as were told of.
    pictures: Vec<Room>,
    /// How many of the first rows a press of the pointer chooses at once.
    at_once: usize,
}

impl Up {
    /// The rows in sight. Those that are out of it come last in every dialogue that has some.
    fn rows(&self) -> &[ListRow] {
        let rows = &self.asked.rows;
        let near = rows.iter().take_while(|row| !row.further).count();
        let many = if self.more { rows.len() } else { near };
        rows.get(..many).unwrap_or(rows)
    }

    /// Which of the lines row `row` is.
    fn line(&self, row: usize) -> Option<usize> {
        let typed = |row: &ListRow| row.role.is_typed();
        self.asked.rows.get(row).filter(|row| typed(row))?;
        let before = self.asked.rows.iter().take(row);
        Some(before.filter(|row| typed(row)).count())
    }

    /// The line the keys are on.
    fn typed_in(&mut self) -> Option<&mut viewer_core::Secret> {
        let line = self.line(self.at)?;
        self.typed.0.get_mut(line)
    }

    fn answer(&self) -> ListAnswer {
        ListAnswer {
            ticked: self
                .asked
                .rows
                .iter()
                .filter_map(|row| match row.role {
                    Role::Tick(ticked) => Some(ticked),
                    _ => None,
                })
                .collect(),
            row: self.at,
            typed: self.typed.clone(),
            other: false,
        }
    }

    /// What is said of the answer as it stands.
    fn says(&self) -> String {
        self.asked.judged(&self.answer()).says
    }

    /// What row `row` holds: a box with a tick or without one, or a line.
    fn mark(&self, row: usize) -> Mark {
        match self.asked.rows.get(row).map(|row| row.role) {
            Some(Role::Tick(ticked)) => Mark::Tick(ticked),
            Some(Role::Shows) => Mark::Tick(self.shows),
            Some(Role::More) => Mark::More(self.more),
            Some(Role::Password | Role::Line) => Mark::Line,
            Some(Role::Choice | Role::Gone) | None => match self.pictures.get(row) {
                None | Some(Room::None) => Mark::Nothing,
                Some(Room::Empty | Room::Picture(_) | Room::Command(_)) => Mark::Picture,
            },
        }
    }

    /// The line of row `row` as it is drawn: a dot for each letter unless they are to be seen, and the
    /// caret where the keys are on it.
    fn shown(&self, row: usize) -> String {
        let typed = self.line(row).map_or("", |line| self.typed.line(line));
        let read = self.asked.rows.get(row).map(|row| row.role) == Some(Role::Line);
        let mut shown: String = if self.shows || read {
            typed.to_owned()
        } else {
            typed.chars().map(|_| '\u{2022}').collect()
        };
        if row == self.at {
            shown.push('|');
        }
        shown
    }
}

/// What stands before a row's words, or under them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    Nothing,
    Tick(bool),
    /// The arrow of what brings more into sight, and whether it has.
    More(bool),
    /// A line to type in.
    Line,
    /// A small picture, or its room.
    Picture,
}

impl ListCard {
    /// Whether the card is over the page.
    #[must_use]
    pub const fn shown(&self) -> bool {
        self.up.is_some()
    }

    /// Puts the card up, with the keys on its first row.
    pub fn show(&mut self, asked: ListAsked) {
        let lines = asked.rows.iter().filter(|row| row.role.is_typed());
        let typed = Typed(lines.map(|_| viewer_core::Secret::new()).collect());
        self.up = Some(Up {
            asked,
            at: 0,
            typed,
            shows: false,
            more: false,
            pictures: Vec::new(),
            at_once: 0,
        });
    }

    /// Puts a small picture before the words of each row of the card that is up, and an empty page where it
    /// is not there.
    pub fn picture(&mut self, pictures: Vec<Room>) {
        if let Some(up) = &mut self.up {
            up.pictures = pictures;
        }
    }

    /// The keys begin on `row` of the card that is up, where it has as many.
    pub fn begin_at(&mut self, row: usize) {
        if let Some(up) = &mut self.up {
            up.at = row.min(up.rows().len().saturating_sub(1));
        }
    }

    /// The first `rows` of the card that is up are commands: a press of the pointer on one is the answer,
    /// as on a button, and on any other row it only moves the keys there.
    pub fn at_once(&mut self, rows: usize) {
        if let Some(up) = &mut self.up {
            up.at_once = rows;
        }
    }

    /// Takes the card down, unanswered.
    pub fn close(&mut self) {
        self.up = None;
    }

    /// A key while the card is up. Every key is the card's, which is modal.
    pub fn key(&mut self, key: &Key<&str>) -> ListPress {
        let Some(up) = &mut self.up else {
            return ListPress::Nothing;
        };
        let last = up.rows().len().saturating_sub(1);
        let next = up.at.saturating_add(1);
        if let Some(typed) = up.typed_in() {
            match key {
                Key::Character(text) => typed.push_str(text),
                Key::Named(NamedKey::Space) => typed.push_str(" "),
                Key::Named(NamedKey::Backspace) => {
                    typed.backspace();
                }
                _ => return self.moves(key, last, next),
            }
            return ListPress::Moved;
        }
        self.moves(key, last, next)
    }

    /// A key that types nothing.
    fn moves(&mut self, key: &Key<&str>, last: usize, next: usize) -> ListPress {
        let Some(up) = &self.up else {
            return ListPress::Nothing;
        };
        let to = match key {
            Key::Named(NamedKey::Escape) => {
                self.close();
                return ListPress::Closed;
            }
            // From a line that is not the last thing wanted the keys go on to the next.
            Key::Named(NamedKey::Enter) => match self.go() {
                ListPress::Nothing => next.min(last),
                gone => return gone,
            },
            Key::Named(NamedKey::Space) | Key::Character(" ") => return self.tick(up.at),
            Key::Named(NamedKey::ArrowUp) => up.at.saturating_sub(1),
            Key::Named(NamedKey::ArrowDown) => next.min(last),
            Key::Named(NamedKey::Tab) => {
                if next > last {
                    0
                } else {
                    next
                }
            }
            Key::Named(NamedKey::Delete) if up.asked.files_title().is_none() => {
                return self.go_the_other_way();
            }
            Key::Named(NamedKey::Insert) | Key::Character("+")
                if up.asked.files_title().is_some() =>
            {
                return self.go_the_other_way();
            }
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
        let Some(up) = &self.up else {
            return ListPress::Nothing;
        };
        let layout = Layout::of(chrome, up, window);
        let inside = |(left, top, wide, tall): (f32, f32, f32, f32)| {
            (left..left + wide).contains(&x) && (top..top + tall).contains(&y)
        };
        if inside(layout.go) {
            return self.go();
        }
        if layout.other.is_some_and(inside) {
            return self.go_the_other_way();
        }
        if inside(layout.cancel) {
            self.close();
            return ListPress::Closed;
        }
        let row = layout.shown.clone().find(|row| inside(layout.row(*row)));
        match row {
            Some(row) if matches!(up.mark(row), Mark::Tick(_) | Mark::More(_)) => {
                let _moved = self.on(row);
                self.tick(row)
            }
            Some(row) if row < up.at_once => {
                let _moved = self.on(row);
                self.go()
            }
            Some(row) => self.on(row),
            None => ListPress::Nothing,
        }
    }

    fn on(&mut self, row: usize) -> ListPress {
        match &mut self.up {
            Some(up) if up.at != row => {
                up.at = row;
                ListPress::Moved
            }
            _ => ListPress::Nothing,
        }
    }

    fn tick(&mut self, row: usize) -> ListPress {
        let Some(up) = &mut self.up else {
            return ListPress::Nothing;
        };
        match up.asked.rows.get_mut(row).map(|row| &mut row.role) {
            Some(Role::Tick(ticked)) => *ticked = !*ticked,
            Some(Role::Shows) => up.shows = !up.shows,
            Some(Role::More) => up.more = !up.more,
            Some(Role::Choice | Role::Gone | Role::Password | Role::Line) | None => {
                return ListPress::Nothing;
            }
        }
        ListPress::Moved
    }

    /// The card taken down with its answer, where the answer is one its button takes.
    fn go(&mut self) -> ListPress {
        let good = |up: &mut Up| up.asked.judged(&up.answer()).good;
        self.up
            .take_if(good)
            .map_or(ListPress::Nothing, |up| ListPress::Chosen(up.answer()))
    }

    /// The card taken down by its second button, where it has one.
    fn go_the_other_way(&mut self) -> ListPress {
        self.up
            .take_if(|up| up.asked.other.is_some())
            .map_or(ListPress::Nothing, |up| {
                ListPress::Chosen(ListAnswer {
                    other: true,
                    ..up.answer()
                })
            })
    }

    /// The keys as they are said on the card's last line.
    fn keys(asked: &ListAsked) -> &'static str {
        if asked.files_title().is_some() {
            if asked.is_a_choice() {
                "↑ ↓ row   ·   Enter chooses   ·   + adds a file   ·   Escape closes"
            } else {
                "↑ ↓ row   ·   Space ticks   ·   + adds a file   ·   Enter goes on   ·   Escape closes"
            }
        } else if asked.people.is_some() && asked.is_a_choice() {
            "↑ ↓ row   ·   Delete takes off the list   ·   Enter goes back   ·   Escape closes"
        } else if asked.pages.is_some() {
            "Enter chooses   ·   Escape closes"
        } else if asked.has_passwords() {
            "↑ ↓ line   ·   Space ticks   ·   Enter goes on   ·   Escape closes"
        } else if asked.is_a_choice() && asked.other.is_some() {
            "↑ ↓ row   ·   Enter opens   ·   Delete forgets   ·   Escape closes"
        } else if asked.is_a_choice() {
            "↑ ↓ row   ·   Enter opens   ·   Escape closes"
        } else if asked.rows.is_empty() {
            "Enter goes on   ·   Escape closes"
        } else {
            "↑ ↓ row   ·   Space ticks   ·   Enter goes on   ·   Escape closes"
        }
    }

    /// The card in words, where it is up.
    #[must_use]
    pub fn aloud(&self) -> Option<Asked> {
        let up = self.up.as_ref()?;
        let asked = &up.asked;
        let mut parts: Vec<Part> = asked.about.iter().cloned().map(Part::Words).collect();
        parts.extend(up.rows().iter().enumerate().map(|(index, row)| {
            let stands = match up.mark(index) {
                Mark::Tick(true) => ", ticked",
                Mark::Tick(false) => ", not ticked",
                Mark::More(true) => ", open",
                Mark::More(false) => ", closed",
                // How long a password is, is nobody's business in the room.
                Mark::Line
                    if up
                        .line(index)
                        .is_some_and(|line| up.typed.line(line).is_empty()) =>
                {
                    ", empty"
                }
                Mark::Line => ", typed",
                Mark::Nothing | Mark::Picture => "",
            };
            Part::Row {
                words: format!("{}{stands}. {}", row.title, row.sentence)
                    .trim_end()
                    .to_owned(),
                chosen: index == up.at,
            }
        }));
        if asked.says_something() {
            parts.push(Part::Status(up.says()));
        }
        parts.push(Part::Words(Self::keys(asked).to_owned()));
        Some(Asked {
            title: asked.title.clone(),
            parts,
        })
    }

    /// The card, in device pixels of the window.
    #[must_use]
    pub fn draw(&self, chrome: &Chrome, window: (u32, u32, f32)) -> Option<DisplayList> {
        let up = self.up.as_ref()?;
        let asked = &up.asked;
        let layout = Layout::of(chrome, up, window);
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
            let at = (left, baseline);
            chrome.label(&mut list, label, at, layout.size, *style, *ink);
            baseline += layout.line;
        }
        for row in layout.shown.clone() {
            let place = layout.row(row);
            if row == up.at {
                rectangle(&mut list, place, RESTRICTION_CURSOR);
            }
            let Some((lines, mark)) = layout.rows.get(row) else {
                continue;
            };
            let mut baseline = place.1 + layout.size * 1.2;
            draw_mark(chrome, &mut list, &layout, up, (row, baseline));
            if *mark == Mark::Picture {
                #[expect(clippy::cast_precision_loss, reason = "the lines of one card")]
                let words = lines.len() as f32 * layout.line;
                // Beside the middle of the picture, where that is the taller of the two.
                baseline += (place.3 - layout.line * 0.5 - words).max(0.0) / 2.0;
            }
            let gone = up.rows().get(row).map(|row| row.role) == Some(Role::Gone);
            let title = if gone { DIMMED } else { CARD_INK };
            for (index, label) in lines.iter().enumerate() {
                let typed = *mark == Mark::Line && index == layout.titles(row);
                if typed {
                    let across = layout.card.2 - layout.pad * 2.0 - layout.indent;
                    let top = baseline - layout.size * 1.05;
                    let place = (left + layout.indent, top, across, layout.line);
                    framed(&mut list, place, layout.size / 12.0);
                    let at = (left + layout.indent + layout.size * 0.4, baseline);
                    chrome.label(&mut list, label, at, layout.size, plain, CARD_INK);
                    baseline += layout.line;
                    continue;
                }
                let (style, ink) = if index < layout.titles(row) {
                    (BOLD, title)
                } else {
                    (plain, DIMMED)
                };
                let at = (left + layout.indent + layout.beside(*mark), baseline);
                chrome.label(&mut list, label, at, layout.size, style, ink);
                baseline += layout.line;
            }
        }
        for (index, label) in layout.says.iter().enumerate() {
            #[expect(clippy::cast_precision_loss, reason = "a few lines")]
            let up = layout.says.len().saturating_sub(index) as f32 * layout.line;
            let at = (left, layout.go.1 - up + layout.size * 0.6);
            chrome.label(&mut list, label, at, layout.size, plain, CARD_INK);
        }
        let ink = if asked.judged(&up.answer()).good {
            CARD_INK
        } else {
            DIMMED
        };
        let other = layout.other.zip(asked.other.as_deref());
        for (place, says, style, ink) in [
            (layout.go, asked.go.as_str(), BOLD, ink),
            (layout.cancel, CANCEL, plain, CARD_INK),
        ]
        .into_iter()
        .chain(other.map(|(place, says)| (place, says, plain, CARD_INK)))
        {
            framed(&mut list, place, layout.size / 12.0);
            chrome.text(
                &mut list,
                says,
                (place.0 + layout.size, place.1 + layout.size * 1.35),
                layout.size,
                style,
                ink,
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

/// What stands before the words of row `row`, whose first line is on `baseline`.
fn draw_mark(
    chrome: &Chrome,
    list: &mut DisplayList,
    layout: &Layout,
    up: &Up,
    (row, baseline): (usize, f32),
) {
    let at = (layout.card.0 + layout.pad, baseline);
    match up.mark(row) {
        Mark::Tick(ticked) => draw_tick(list, at, layout.size, ticked),
        Mark::More(open) => {
            let arrow = if open { "▾" } else { "▸" };
            chrome.text(list, arrow, at, layout.size, Style::default(), CARD_INK);
        }
        Mark::Picture => {
            let top = layout.row(row).1 + layout.line * 0.25;
            draw_picture(list, up.pictures.get(row), (at.0, top), layout.picture);
        }
        Mark::Line | Mark::Nothing => {}
    }
}

/// A small picture in the middle of its room at `left` and `top`, or an empty page there.
fn draw_picture(
    list: &mut DisplayList,
    picture: Option<&Room>,
    (left, top): (f32, f32),
    (wide, high): (f32, f32),
) {
    if let Some(Room::Command(name)) = picture {
        let size = PictureSize::Ribbon;
        // As much of the room's height as a ribbon's picture has of its button's.
        let extent = (high * 0.55).min(wide);
        let at = (left + (wide - extent) / 2.0, top + (high - extent) / 2.0);
        return draw_picture_of(list, name, at, extent / size.extent(), false, size);
    }
    let Some(Room::Picture(image)) = picture else {
        let across = high * std::f32::consts::FRAC_1_SQRT_2;
        let place = (left + (wide - across) / 2.0, top, across, high);
        return framed(list, place, 1.0);
    };
    #[expect(clippy::cast_precision_loss, reason = "a small picture's pixels")]
    let (across, down) = (image.width as f32, image.height as f32);
    let zoom = (wide / across).min(high / down);
    let (across, down) = ((across * zoom).round(), (down * zoom).round());
    list.push(Command::Image {
        image: image.clone().into(),
        transform: Transform {
            a: across,
            b: 0.0,
            c: 0.0,
            d: -down,
            e: (left + (wide - across) / 2.0).round(),
            f: (top + (high - down) / 2.0).round() + down,
        },
        alpha: 1.0,
        clip: None,
        mask: None,
        blend: pdf_render::BlendMode::Normal,
    });
}

/// A box with a tick in it, or without: its middle on the letters' middle.
pub(super) fn draw_tick(
    list: &mut DisplayList,
    (left, baseline): (f32, f32),
    size: f32,
    ticked: bool,
) {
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
pub(super) fn framed(list: &mut DisplayList, (x, y, wide, tall): (f32, f32, f32, f32), thick: f32) {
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
    /// The room of a small picture.
    picture: (f32, f32),
    above: Vec<(Label, Style, pdf_render::Color)>,
    /// Each row's lines, and what stands before them or under them.
    rows: Vec<(Vec<Label>, Mark)>,
    /// How many of a row's lines are its title.
    titles: Vec<usize>,
    /// The rows there is room for.
    shown: Range<usize>,
    /// Where the first of them begins.
    top: f32,
    /// What is said of what is typed, over the buttons.
    says: Vec<Label>,
    keys: Vec<Label>,
    go: (f32, f32, f32, f32),
    /// The second button, where the card has one.
    other: Option<(f32, f32, f32, f32)>,
    cancel: (f32, f32, f32, f32),
}

impl Layout {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a window's extent in pixels and the lines of one card, which are thousands"
    )]
    fn of(chrome: &Chrome, up: &Up, window: (u32, u32, f32)) -> Self {
        let (asked, at) = (&up.asked, up.at);
        let (window_wide, window_tall, scale) = (window.0 as f32, window.1 as f32, window.2);
        let size = TEXT_SIZE * scale;
        let line = size * STEP;
        let pad = (CARD_PADDING * scale).min(window_wide / 12.0);
        let wide = (WIDTH * scale).min(window_wide - pad);
        let inner = (wide - pad * 2.0).max(size);
        let marked = (0..asked.rows.len()).any(|row| matches!(up.mark(row), Mark::Tick(_)));
        let indent = if marked { size * 1.6 } else { 0.0 };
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
        let picture = (pictures::WIDE as f32 * scale, pictures::HIGH as f32 * scale);
        let (rows, titles) = Self::measured(chrome, up, (size, inner, indent, picture.0));
        let says = if asked.says_something() {
            wrap(chrome, &up.says(), size, inner)
        } else {
            Vec::new()
        };
        let keys = wrap(chrome, ListCard::keys(asked), size, inner);
        let gap = line * 0.5;
        let button = size * 2.0;
        // What stands whatever the list does: the words over it, the buttons and the keys.
        let fixed = pad * 2.0
            + line
                * (above
                    .len()
                    .saturating_add(keys.len())
                    .saturating_add(says.len())) as f32
            + gap * 2.0
            + button
            + line * 0.4;
        let heights: Vec<f32> = rows
            .iter()
            .map(|row| tall_of(row, line, picture.1))
            .collect();
        let room = (window_tall - fixed).max(0.0);
        let (shown, taken) = rows_in_view(&heights, at, room);
        let tall = fixed + taken;
        let card = (
            (window_wide - wide).max(0.0) / 2.0,
            (window_tall - tall).max(0.0) / 2.0,
            wide,
            tall,
        );
        let top = card.1 + pad + line * above.len() as f32 + gap;
        let left = card.0 + pad;
        let buttons = top + taken + gap + line * says.len() as f32;
        let go = (
            left,
            buttons,
            chrome.width(&asked.go, size, BOLD) + size * 2.0,
            button,
        );
        let other = asked.other.as_ref().map(|says| {
            let across = chrome.width(says, size, Style::default()) + size * 2.0;
            (left + go.2 + size, buttons, across, button)
        });
        let before = other.unwrap_or(go);
        let cancel = (
            before.0 + before.2 + size,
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
            picture,
            above,
            rows,
            titles,
            shown,
            top,
            says,
            keys,
            go,
            other,
            cancel,
        }
    }

    /// Each row as the lines it is written in, and how many of them are its title.
    fn measured(
        chrome: &Chrome,
        up: &Up,
        (size, inner, indent, picture): (f32, f32, f32, f32),
    ) -> (Vec<(Vec<Label>, Mark)>, Vec<usize>) {
        let of = |(index, row): (usize, &ListRow)| {
            let mark = up.mark(index);
            let indent = indent
                + if mark == Mark::Picture {
                    picture + size
                } else {
                    0.0
                };
            // Bold is wider than what `wrap` measures by, so a title has less room.
            let mut lines = wrap(chrome, &row.title, size, (inner - indent) * 0.9);
            let titles = lines.len();
            if mark == Mark::Line {
                let room = inner - indent - size;
                lines.push(last_of(chrome, &up.shown(index), size, room));
            }
            if !row.sentence.is_empty() {
                lines.extend(wrap(chrome, &row.sentence, size, inner - indent));
            }
            ((lines, mark), titles)
        };
        up.rows().iter().enumerate().map(of).unzip()
    }

    fn titles(&self, row: usize) -> usize {
        self.titles.get(row).copied().unwrap_or(0)
    }

    /// How far a row's words stand from its left for what is beside them.
    fn beside(&self, mark: Mark) -> f32 {
        if mark == Mark::Picture {
            self.picture.0 + self.size
        } else {
            0.0
        }
    }

    /// The place of a row that is shown.
    fn row(&self, row: usize) -> (f32, f32, f32, f32) {
        let tall = |row: usize| {
            self.rows
                .get(row)
                .map_or(0.0, |row| tall_of(row, self.line, self.picture.1))
        };
        let above: f32 = (self.shown.start..row).map(tall).sum();
        (self.card.0, self.top + above, self.card.2, tall(row))
    }
}

/// How tall a row is whose lines are `line` apart, with a small picture's `high` where it has one.
#[expect(clippy::cast_precision_loss, reason = "the lines of one card")]
fn tall_of((lines, mark): &(Vec<Label>, Mark), line: f32, high: f32) -> f32 {
    let words = line * lines.len() as f32;
    let whole = if *mark == Mark::Picture {
        words.max(high)
    } else {
        words
    };
    whole + line * 0.5
}

/// The end of `words`, as much of it as `wide` holds: where one types is in sight.
pub(super) fn last_of(chrome: &Chrome, words: &str, size: f32, wide: f32) -> Label {
    let mut from = words;
    while chrome.width(from, size, Style::default()) > wide {
        let mut letters = from.chars();
        if letters.next().is_none() {
            break;
        }
        from = letters.as_str();
    }
    Label::new(from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(many: usize, role: Role) -> ListAsked {
        ListAsked {
            pages: None,
            title: "A list".to_owned(),
            about: vec!["What it is for, in a sentence that a narrow window breaks.".to_owned()],
            rows: (0..many)
                .map(|row| ListRow {
                    title: format!("Row {row}"),
                    sentence: "What it does.".to_owned(),
                    role,
                    further: false,
                })
                .collect(),
            go: "Go On".to_owned(),
            other: None,
            people: None,
        }
    }

    fn middle((x, y, wide, tall): (f32, f32, f32, f32)) -> (f32, f32) {
        (x + wide / 2.0, y + tall / 2.0)
    }

    /// A command is pressed as a button is, and a row under the commands only takes the keys.
    #[test]
    fn a_command_answers_at_the_first_press() {
        let chrome = Chrome::new().expect("the faces are compiled in");
        let window = (900, 700, 1.0);
        let mut card = ListCard::default();
        card.show(asked(3, Role::Choice));
        card.at_once(1);
        let layout = Layout::of(&chrome, card.up.as_ref().expect("up"), window);
        let (command, below) = (middle(layout.row(0)), middle(layout.row(1)));
        assert_eq!(card.press(&chrome, below, window), ListPress::Moved);
        let ListPress::Chosen(answer) = card.press(&chrome, command, window) else {
            panic!("the command is the answer");
        };
        assert_eq!(answer.row, 0);
        assert!(!card.shown());
    }

    /// A press on a row ticks it, Space ticks it back, and the button answers with the rows as they
    /// stand.
    #[test]
    fn a_tick_is_where_it_is_drawn() {
        let chrome = Chrome::new().expect("the faces are compiled in");
        let window = (900, 700, 1.0);
        let mut card = ListCard::default();
        card.show(asked(3, Role::Tick(false)));
        let layout = Layout::of(&chrome, card.up.as_ref().expect("up"), window);
        let (second, go) = (middle(layout.row(1)), middle(layout.go));
        assert_eq!(card.press(&chrome, second, window), ListPress::Moved);
        assert_eq!(card.key(&Key::Named(NamedKey::ArrowDown)), ListPress::Moved);
        assert_eq!(card.key(&Key::Named(NamedKey::Space)), ListPress::Moved);
        assert_eq!(card.key(&Key::Named(NamedKey::Space)), ListPress::Moved);
        assert_eq!(
            card.press(&chrome, go, window),
            ListPress::Chosen(ListAnswer {
                ticked: vec![false, true, false],
                row: 2,
                typed: Typed::default(),
                other: false,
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
            card.show(asked(60, Role::Choice));
            for at in 0..60 {
                let layout = Layout::of(&chrome, card.up.as_ref().expect("up"), window);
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

    /// A row that is gone is not opened, and the second button takes it as it takes any other; all
    /// three buttons are on the card in the narrowest window.
    #[test]
    fn a_row_that_is_gone_is_for_the_second_button() {
        let chrome = Chrome::new().expect("the faces are compiled in");
        let window = (320, 480, 1.0);
        let gone = || ListAsked {
            pages: None,
            go: "Open".to_owned(),
            other: Some("Forget This File".to_owned()),
            ..asked(2, Role::Gone)
        };
        let forgotten = ListPress::Chosen(ListAnswer {
            row: 1,
            other: true,
            ..ListAnswer::default()
        });
        let mut card = ListCard::default();
        card.show(gone());
        let layout = Layout::of(&chrome, card.up.as_ref().expect("up"), window);
        let other = layout.other.expect("a second button");
        assert!(other.0 >= layout.go.0 + layout.go.2);
        assert!(layout.cancel.0 >= other.0 + other.2);
        assert!(layout.cancel.0 + layout.cancel.2 <= layout.card.0 + layout.card.2);
        let go = middle(layout.go);
        assert_eq!(card.press(&chrome, go, window), ListPress::Nothing);
        assert_eq!(card.key(&Key::Named(NamedKey::Enter)), ListPress::Moved);
        assert_eq!(card.press(&chrome, middle(other), window), forgotten);
        card.show(gone());
        assert_eq!(card.key(&Key::Named(NamedKey::ArrowDown)), ListPress::Moved);
        assert_eq!(card.key(&Key::Named(NamedKey::Delete)), forgotten);
        assert!(!card.shown());
    }

    /// Escape and *Cancel* choose nothing.
    #[test]
    fn a_card_can_be_put_away() {
        let chrome = Chrome::new().expect("the faces are compiled in");
        let window = (900, 700, 1.0);
        let mut card = ListCard::default();
        card.show(asked(1, Role::Choice));
        let layout = Layout::of(&chrome, card.up.as_ref().expect("up"), window);
        assert_eq!(
            card.press(&chrome, middle(layout.cancel), window),
            ListPress::Closed
        );
        card.show(asked(1, Role::Choice));
        assert_eq!(card.key(&Key::Named(NamedKey::Escape)), ListPress::Closed);
        assert!(!card.shown());
    }

    /// A password is typed in its two lines, is a row of dots until it is asked for, and the button
    /// takes it when the two are the same. No word of the card to a screen reader has it.
    #[test]
    fn a_password_is_typed_twice() {
        let chrome = Chrome::new().expect("the faces are compiled in");
        let mut card = ListCard::default();
        card.show(viewer_host::locked::Told::default().asked());
        let types = |card: &mut ListCard, words: &str| {
            for letter in words.chars() {
                let _ = card.key(&Key::Character(letter.to_string().as_str()));
            }
        };
        types(&mut card, "zither anchovy");
        assert_eq!(card.key(&Key::Named(NamedKey::Enter)), ListPress::Moved);
        types(&mut card, "zither anchovx");
        let _ = card.key(&Key::Named(NamedKey::Backspace));
        let _ = card.key(&Key::Character("y"));
        let up = card.up.as_ref().expect("up");
        assert_eq!(up.shown(0), "\u{2022}".repeat(14));
        assert_eq!(up.rows().len(), 4, "the rest is behind More");
        let aloud = format!("{:?}{card:?}", card.aloud());
        assert!(!aloud.contains("zither"), "{aloud}");
        for window in [(320, 300, 1.0), (1200, 900, 1.0)] {
            assert!(card.draw(&chrome, window).is_some());
        }
        let ListPress::Chosen(answer) = card.key(&Key::Named(NamedKey::Enter)) else {
            unreachable!("the two are the same")
        };
        assert_eq!(answer.typed.line(1), "zither anchovy");
        assert_eq!(answer.ticked, [false; 4]);
    }

    /// *More* brings the rest into sight and puts it away again, by the pointer and by the keys.
    #[test]
    fn more_is_behind_more() {
        let chrome = Chrome::new().expect("the faces are compiled in");
        let window = (900, 900, 1.0);
        let mut card = ListCard::default();
        card.show(viewer_host::locked::Told::default().asked());
        let more = middle(Layout::of(&chrome, card.up.as_ref().expect("up"), window).row(3));
        assert_eq!(card.press(&chrome, more, window), ListPress::Moved);
        assert_eq!(card.up.as_ref().expect("up").rows().len(), 10);
        assert_eq!(card.key(&Key::Named(NamedKey::Space)), ListPress::Moved);
        assert_eq!(card.up.as_ref().expect("up").rows().len(), 4);
    }
}
