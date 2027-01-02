//! The card of *Make Smaller…* and of the archive's three steps (ADRs 11587, 11667): `viewer_host::smaller`'s rows, drawn by this window, with one
//! row the keys are on and three buttons.
//!
//! What each row is, says and does is the caller's. The rows change while the card is up, as sizes come;
//! the keys stay on the row they were on as long as there is one.
//!
//! **A page that is looked at takes the room there is** (ADR 11695): the card is as wide as the window, the page
//! as wide as the card, and what of it does not fit is reached with the arrow keys before they leave its row.

use std::cell::Cell;
use std::ops::Range;
use std::sync::Arc;

use pdf_font::shaping::Label;
use pdf_render::{
    Clip, Command, DisplayList, FillRule, Image, Path, PathCommand, Point, Transform,
};
use viewer_accessibility::{Asked, Part};
use viewer_host::smaller::{CLOSE, Did, Id, Kind, Picture, Row, STOP, Shown};
use winit::keyboard::{Key, NamedKey};

use super::list::{draw_tick, framed, last_of};
use super::{
    CARD_INK, CARD_PADDING, CARD_PAPER, Chrome, DIMMED, RESTRICTION_CURSOR, Style, TEXT_SIZE,
    dimmed, outline_of, rectangle, rows_in_view, wrap,
};

/// How wide the card is, in logical pixels, where the window is wider.
const WIDTH: f32 = 600.0;

/// How far one line is from the next, in letters' sizes.
const STEP: f32 = 1.4;

const BOLD: Style = Style {
    bold: true,
    italic: false,
};

/// The keys as they are said on the card's last line.
const KEYS: &str = "↑ ↓ row   ·   Space chooses, ticks or opens   ·   Enter goes on   ·   S stops   ·   \
     Escape closes";

/// The same while a page is looked at.
const KEYS_AT_A_PAGE: &str = "↑ ↓ along the page and to the next row   ·   Space held down shows the page as it is now   ·   \
     Escape goes back";

/// How many lines a press of an arrow key goes along a page.
const ALONG: f32 = 4.0;

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmallerPress {
    /// Nothing there is to draw anew.
    Nothing,
    /// The card is to be drawn anew.
    Moved,
    /// A person did this, which the caller takes in and shows what it became.
    Did(Did),
    /// The button that goes on was pressed.
    Goes,
    /// The card is to go.
    Closed,
    /// What is in sight is to go: a page that is looked at, or else the card.
    Back,
}

/// The card.
#[derive(Debug, Clone, Default)]
pub struct SmallerCard {
    up: Option<Up>,
}

#[derive(Debug, Clone)]
struct Up {
    shown: Shown,
    /// The row the keys are on.
    at: Id,
    page: Option<Page>,
    /// Whether a page is held in sight as it is now.
    held: bool,
}

/// A page that is looked at.
#[derive(Debug, Clone)]
struct Page {
    /// Which drawing it is.
    number: u64,
    /// As it is now, and as it will be.
    two: [Image; 2],
    /// How much of it is above what is in sight, in device pixels.
    down: f32,
    /// The most that can be, and how far a key goes, as the card was drawn last: the keys know no window.
    reach: Cell<(f32, f32)>,
}

impl Page {
    /// The drawings of `shown`: those there were, where it is the same page still.
    fn of(shown: &Shown, before: Option<Self>) -> Option<Self> {
        let picture = shown.rows.iter().find_map(|row| match &row.kind {
            Kind::Picture(picture) => Some(picture),
            _ => None,
        })?;
        let same = before.filter(|page| page.number == picture.number);
        let drawn = picture.drawn.as_ref()?;
        same.or_else(|| {
            let image = |dots: &Vec<u8>| Image {
                width: drawn.width,
                height: drawn.height,
                data: Arc::new(dots.clone()),
                layout: pdf_render::SampleLayout::Rgba,
                interpolate: true,
                sample_alpha: pdf_render::SampleAlpha::Opacity,
            };
            Some(Self {
                number: picture.number,
                two: [image(&drawn.was), image(&drawn.is)],
                down: 0.0,
                reach: Cell::new((0.0, 0.0)),
            })
        })
    }

    /// Goes along the page, `down` or up; whether there was more of it that way.
    fn goes(&mut self, down: bool) -> bool {
        let (most, step) = self.reach.get();
        let to = if down {
            (self.down + step).min(most)
        } else {
            (self.down - step).max(0.0)
        };
        let moved = (to - self.down).abs() > 0.5;
        self.down = to;
        moved
    }
}

impl Up {
    /// Where the row the keys are on stands.
    fn place(&self) -> usize {
        let on = |row: &Row| row.id == self.at;
        self.shown.rows.iter().position(on).unwrap_or(0) // the first, where that row went.
    }

    fn row(&self) -> Option<&Row> {
        self.shown.rows.get(self.place())
    }
}

impl SmallerCard {
    /// Whether the card is over the page.
    #[must_use]
    pub const fn shown(&self) -> bool {
        self.up.is_some()
    }

    /// Shows this from now on: a card that is not up is put up. The keys stay on their row, and where that is
    /// not there they are on the one that is first.
    pub fn show(&mut self, shown: Shown) {
        let stays = |at: &Id| shown.rows.iter().any(|row| row.id == *at);
        let at = self.up.as_ref().map(|up| up.at).filter(stays);
        let at = at.unwrap_or(shown.first); // where a card begins.
        let (before, held) = (self.up.take()).map_or((None, false), |up| (up.page, up.held));
        let page = Page::of(&shown, before);
        let held = held && shown.rows.iter().any(is_a_page);
        self.up = Some(Up {
            shown,
            at,
            page,
            held,
        });
    }

    /// Takes the card down.
    pub fn close(&mut self) {
        self.up = None;
    }

    /// A key while the card is up. Every key is the card's, which is modal.
    pub fn key(&mut self, key: &Key<&str>) -> SmallerPress {
        let Some(up) = &mut self.up else {
            return SmallerPress::Nothing;
        };
        // A size takes what is in a number; any other letter means what it means on every row.
        if let Some(Row {
            id,
            kind: Kind::Line(typed),
            ..
        }) = up.row()
        {
            let mut typed = typed.clone();
            let changed = match key {
                Key::Character(text) => {
                    let of_a_number = |letter: &char| matches!(letter, '0'..='9' | '.' | ',');
                    let before = typed.len();
                    typed.extend(text.chars().filter(of_a_number));
                    typed.len() > before
                }
                Key::Named(NamedKey::Backspace) => typed.pop().is_some(),
                _ => false,
            };
            if changed {
                return SmallerPress::Did(Did::Typed(*id, typed));
            }
        }
        if let Some(down) = match key {
            Key::Named(NamedKey::ArrowDown) => Some(true),
            Key::Named(NamedKey::ArrowUp) => Some(false),
            _ => None,
        } && up.along(down)
        {
            return SmallerPress::Moved;
        }
        let leads = matches!(up.row().map(|row| &row.kind), Some(Kind::Opens { .. }));
        let (at, last) = (up.place(), up.shown.rows.len().saturating_sub(1));
        let to = match key {
            Key::Named(NamedKey::Escape) => return SmallerPress::Back,
            Key::Named(NamedKey::Enter) if leads => return up.pressed(),
            Key::Named(NamedKey::Enter) if up.shown.good => return SmallerPress::Goes,
            Key::Character("s" | "S") if up.shown.works => return SmallerPress::Did(Did::Stopped),
            Key::Named(NamedKey::Space) | Key::Character(" ") => return up.pressed(),
            Key::Named(NamedKey::ArrowUp) => at.saturating_sub(1),
            Key::Named(NamedKey::ArrowDown) => at.saturating_add(1).min(last),
            Key::Named(NamedKey::Tab) if at >= last => 0,
            Key::Named(NamedKey::Tab) => at.saturating_add(1),
            Key::Named(NamedKey::Home) => 0,
            Key::Named(NamedKey::End) => last,
            _ => return SmallerPress::Nothing,
        };
        up.on(to)
    }

    /// A key or the pointer is let go of: what it did while it was held ends.
    #[must_use]
    pub fn let_go(&mut self) -> SmallerPress {
        let Some(up) = &mut self.up else {
            return SmallerPress::Nothing;
        };
        if !std::mem::take(&mut up.held) {
            return SmallerPress::Nothing;
        }
        let page = up.shown.rows.iter().find(|row| is_a_page(row));
        page.map_or(SmallerPress::Nothing, |row| {
            SmallerPress::Did(Did::Held(row.id, false))
        })
    }

    /// The wheel was turned, `down` or up: along a page that is looked at.
    pub fn wheel(&mut self, down: bool) -> SmallerPress {
        let page = self.up.as_mut().and_then(|up| up.page.as_mut());
        if page.is_some_and(|page| page.goes(down)) {
            SmallerPress::Moved
        } else {
            SmallerPress::Nothing
        }
    }

    /// A press at `at`, in the window's device pixels.
    pub fn press(
        &mut self,
        chrome: &Chrome,
        (x, y): (f32, f32),
        window: (u32, u32, f32),
    ) -> SmallerPress {
        let Some(up) = &mut self.up else {
            return SmallerPress::Nothing;
        };
        let layout = Layout::of(chrome, up, window);
        let inside = |(left, top, wide, tall): (f32, f32, f32, f32)| {
            (left..left + wide).contains(&x) && (top..top + tall).contains(&y)
        };
        let [go, stop, close] = layout.buttons;
        if inside(go) && up.shown.good {
            return SmallerPress::Goes;
        }
        if inside(stop) && up.shown.works {
            return SmallerPress::Did(Did::Stopped);
        }
        if inside(close) {
            return SmallerPress::Closed;
        }
        let Some(row) = layout.shown.clone().find(|row| inside(layout.row(*row))) else {
            return SmallerPress::Nothing;
        };
        let moved = up.on(row);
        match up.pressed() {
            SmallerPress::Nothing => moved,
            did => did,
        }
    }

    /// The card in words, where it is up.
    #[must_use]
    pub fn aloud(&self) -> Option<Asked> {
        let up = self.up.as_ref()?;
        let at = up.place();
        let mut parts: Vec<Part> = up.shown.about.iter().cloned().map(Part::Words).collect();
        parts.extend(
            up.shown
                .rows
                .iter()
                .enumerate()
                .map(|(index, row)| Part::Row {
                    words: row.aloud(),
                    chosen: index == at,
                }),
        );
        parts.push(Part::Status(up.shown.says.clone()));
        parts.push(Part::Words(up.keys().to_owned()));
        Some(Asked {
            title: up.shown.title.to_owned(),
            parts,
        })
    }

    /// The card, in device pixels of the window.
    #[must_use]
    pub fn draw(&self, chrome: &Chrome, window: (u32, u32, f32)) -> Option<DisplayList> {
        let up = self.up.as_ref()?;
        let layout = Layout::of(chrome, up, window);
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's extent in pixels, which is thousands"
        )]
        let mut list = dimmed(window.0 as f32, window.1 as f32);
        rectangle(&mut list, layout.card, CARD_PAPER);
        let (left, size, line) = (layout.card.0 + layout.pad, layout.size, layout.line);
        let plain = Style::default();
        let mut baseline = layout.card.1 + layout.pad + size;
        for (index, label) in layout.above.iter().enumerate() {
            let style = if index < layout.titles { BOLD } else { plain };
            chrome.label(&mut list, label, (left, baseline), size, style, CARD_INK);
            baseline += line;
        }
        let at = up.place();
        for index in layout.shown.clone() {
            if index == at {
                rectangle(&mut list, layout.row(index), RESTRICTION_CURSOR);
            }
            if let Some((row, words)) = up.shown.rows.get(index).zip(layout.rows.get(index)) {
                draw_row(chrome, &mut list, &layout, layout.row(index), (row, words));
                if let (Kind::Picture(picture), Some(page)) = (&row.kind, &up.page) {
                    draw_page(
                        &mut list,
                        &layout,
                        layout.row(index),
                        (picture, page, words),
                    );
                }
            }
        }
        for (index, label) in layout.says.iter().enumerate() {
            #[expect(clippy::cast_precision_loss, reason = "a few lines")]
            let up = layout.says.len().saturating_sub(index) as f32 * line;
            let at = (left, layout.buttons[0].1 - up + size * 0.6);
            chrome.label(&mut list, label, at, size, plain, CARD_INK);
        }
        let ink = |there: bool| if there { CARD_INK } else { DIMMED };
        let inks = [ink(up.shown.good), ink(up.shown.works), CARD_INK];
        for ((place, says), ink) in layout.buttons.into_iter().zip(up.buttons()).zip(inks) {
            framed(&mut list, place, size / 12.0);
            let at = (place.0 + size, place.1 + size * 1.35);
            chrome.text(&mut list, says, at, size, plain, ink);
        }
        for (index, label) in layout.keys.iter().enumerate() {
            #[expect(clippy::cast_precision_loss, reason = "a few lines")]
            let down = index as f32 * line;
            let lowest = layout.buttons[2];
            let at = (left, lowest.1 + lowest.3 + line + down);
            chrome.label(&mut list, label, at, size, plain, DIMMED);
        }
        Some(list)
    }
}

impl Up {
    /// Goes along the page where the keys are on it; whether there was more of it that way.
    fn along(&mut self, down: bool) -> bool {
        let on_it = self.row().is_some_and(is_a_page);
        on_it && self.page.as_mut().is_some_and(|page| page.goes(down))
    }

    /// What a press on the row of the keys does. A key that is held is told again and again, and holds once.
    fn pressed(&mut self) -> SmallerPress {
        let did = pressed(self.row());
        if matches!(did, SmallerPress::Did(Did::Held(..)))
            && std::mem::replace(&mut self.held, true)
        {
            return SmallerPress::Nothing;
        }
        did
    }

    /// What is said of the keys.
    fn keys(&self) -> &'static str {
        if self.shown.rows.iter().any(is_a_page) {
            KEYS_AT_A_PAGE
        } else {
            KEYS
        }
    }

    /// The keys on row `row`.
    fn on(&mut self, row: usize) -> SmallerPress {
        match self.shown.rows.get(row) {
            Some(row) if row.id != self.at => {
                self.at = row.id;
                SmallerPress::Moved
            }
            _ => SmallerPress::Nothing,
        }
    }

    /// What the buttons say, in the order they stand in.
    const fn buttons(&self) -> [&'static str; 3] {
        [self.shown.go, STOP, CLOSE]
    }
}

fn is_a_page(row: &Row) -> bool {
    matches!(row.kind, Kind::Picture(_))
}

/// What a press on `row` does: nothing for one that only says something.
fn pressed(row: Option<&Row>) -> SmallerPress {
    match row {
        Some(Row {
            id,
            kind:
                Kind::Part { .. }
                | Kind::Choice { .. }
                | Kind::Tick(_)
                | Kind::More(_)
                | Kind::Opens { .. },
            ..
        }) => SmallerPress::Did(Did::Pressed(*id)),
        Some(Row {
            id,
            kind: Kind::Picture(_),
            ..
        }) => SmallerPress::Did(Did::Held(*id, true)),
        _ => SmallerPress::Nothing,
    }
}

/// One row in its place.
fn draw_row(
    chrome: &Chrome,
    list: &mut DisplayList,
    layout: &Layout,
    place: (f32, f32, f32, f32),
    (row, words): (&Row, &Words),
) {
    let (size, line, plain) = (layout.size, layout.line, Style::default());
    let left = layout.card.0 + layout.pad;
    let right = layout.card.0 + layout.card.2 - layout.pad;
    let mut baseline = place.1 + size * 1.2;
    draw_mark(chrome, list, (left, baseline), size, &row.kind);
    let from = left + words.indent;
    let style = style_of(&row.kind);
    for label in &words.title {
        let ink = if row.kind == Kind::Barred {
            DIMMED
        } else {
            CARD_INK
        };
        chrome.label(list, label, (from, baseline), size, style, ink);
        baseline += line;
    }
    if let Some((value, wide)) = &words.value {
        // Beside the name, or under it where the two do not stand on one line.
        let at = if words.beside {
            (right - wide, place.1 + size * 1.2)
        } else {
            baseline += line;
            (from, baseline - line)
        };
        chrome.label(list, value, at, size, plain, CARD_INK);
    }
    match &row.kind {
        Kind::Bar(slices) => {
            let mut across = left;
            for slice in slices {
                let wide = (right - left) * f32::from(slice.wide) / 1000.0;
                let bar = (across, baseline - size * 0.9, wide, size);
                rectangle(list, bar, colour(slice.shade));
                across += wide;
            }
            baseline += line;
        }
        Kind::Line(_) => {
            let box_of_it = (from, baseline - size * 1.05, size * 9.0, line);
            framed(list, box_of_it, size / 12.0);
            if let Some(typed) = &words.typed {
                let at = (from + size * 0.4, baseline);
                chrome.label(list, typed, at, size, plain, CARD_INK);
            }
            baseline += line;
        }
        _ => {}
    }
    for label in &words.sentence {
        chrome.label(list, label, (from, baseline), size, plain, DIMMED);
        baseline += line;
    }
}

/// What is in sight of a page, under the words of its row.
fn draw_page(
    list: &mut DisplayList,
    layout: &Layout,
    row: (f32, f32, f32, f32),
    (picture, page, words): (&Picture, &Page, &Words),
) {
    let (wide, tall) = layout.page;
    let see = words.page;
    let most = (tall - see).max(0.0);
    page.reach.set((most, layout.line * ALONG));
    let left = (layout.card.0 + (layout.card.2 - wide) / 2.0).round();
    let top = (row.1 + row.3 - layout.size * 0.3 - see).round();
    let mut path = Path::new();
    path.push(PathCommand::MoveTo(Point::new(left, top)));
    for (x, y) in [
        (left + wide, top),
        (left + wide, top + see),
        (left, top + see),
    ] {
        path.push(PathCommand::LineTo(Point::new(x, y)));
    }
    path.push(PathCommand::Close);
    let clip = list.add_clip(Clip {
        path,
        transform: Transform::IDENTITY,
        fill_rule: FillRule::NonZero,
        parent: None,
    });
    let Ok(clip) = clip else {
        return; // A list that holds no further region has no room for the picture either.
    };
    let [was, is] = &page.two;
    list.push(Command::Image {
        image: if picture.original { was } else { is }.clone().into(),
        transform: Transform {
            a: wide.round(),
            b: 0.0,
            c: 0.0,
            d: -tall.round(),
            e: left,
            f: (top - page.down.min(most)).round() + tall.round(),
        },
        alpha: 1.0,
        clip: Some(clip),
        mask: None,
        blend: pdf_render::BlendMode::Normal,
    });
}

const fn style_of(kind: &Kind) -> Style {
    match kind {
        Kind::Bar(_) | Kind::Choice { .. } | Kind::Tick(_) | Kind::Picture(_) => BOLD,
        _ => Style {
            bold: false,
            italic: false,
        },
    }
}

fn colour((red, green, blue): (u8, u8, u8)) -> pdf_render::Color {
    let part = |of: u8| f32::from(of) / 255.0;
    pdf_render::Color {
        r: part(red),
        g: part(green),
        b: part(blue),
        ..CARD_INK
    }
}

/// What stands before a row's words, whose first line is on `at`'s height.
fn draw_mark(chrome: &Chrome, list: &mut DisplayList, at: (f32, f32), size: f32, kind: &Kind) {
    let plain = Style::default();
    let arrow = |open: bool| if open { "▾" } else { "▸" };
    match kind {
        Kind::Part { open, shade } => {
            chrome.text(list, arrow(*open), at, size, plain, CARD_INK);
            swatch(list, (at.0 + size * 1.6, at.1), size, *shade);
        }
        Kind::Rest { shade } => swatch(list, (at.0 + size * 1.6, at.1), size, *shade),
        Kind::More(open) => {
            chrome.text(list, arrow(*open), at, size, plain, CARD_INK);
        }
        Kind::Opens { back } => {
            let arrow = if *back { "◂" } else { "▸" };
            chrome.text(list, arrow, at, size, plain, CARD_INK);
        }
        Kind::Tick(on) => draw_tick(list, at, size, *on),
        // A diamond and not a box: one of several, and not one by itself.
        Kind::Choice { on, .. } => {
            let middle = (at.0 + size * 0.45, at.1 - size * 0.35);
            diamond(list, middle, size * 0.55, DIMMED);
            diamond(
                list,
                middle,
                size * 0.55 - (size / 9.0).max(1.0),
                CARD_PAPER,
            );
            if *on {
                diamond(list, middle, size * 0.3, CARD_INK);
            }
        }
        Kind::Bar(_)
        | Kind::One
        | Kind::Line(_)
        | Kind::Words
        | Kind::Barred
        | Kind::Picture(_) => {}
    }
}

fn swatch(list: &mut DisplayList, (left, baseline): (f32, f32), size: f32, shade: (u8, u8, u8)) {
    let place = (left, baseline - size * 0.75, size * 0.8, size * 0.8);
    rectangle(list, place, colour(shade));
}

fn diamond(list: &mut DisplayList, (x, y): (f32, f32), reach: f32, ink: pdf_render::Color) {
    let corners = [
        (x, y - reach),
        (x + reach, y),
        (x, y + reach),
        (x - reach, y),
    ];
    outline_of(list, &corners, ink);
}

/// A row's words in the lines they are written in.
struct Words {
    /// How far they stand in from the card's left.
    indent: f32,
    title: Vec<Label>,
    /// The value and how wide it is.
    value: Option<(Label, f32)>,
    /// Whether it stands on the name's own line, at the right.
    beside: bool,
    typed: Option<Label>,
    sentence: Vec<Label>,
    /// How much of a page is in sight under them.
    page: f32,
    tall: f32,
}

/// Where everything stands, for drawing and for a press alike.
struct Layout {
    card: (f32, f32, f32, f32),
    size: f32,
    pad: f32,
    line: f32,
    /// How wide and how high a page that is looked at is.
    page: (f32, f32),
    above: Vec<Label>,
    /// How many of those are the card's title.
    titles: usize,
    rows: Vec<Words>,
    /// The rows there is room for.
    shown: Range<usize>,
    /// Where the first of them begins.
    top: f32,
    says: Vec<Label>,
    keys: Vec<Label>,
    /// The places of [`Up::buttons`].
    buttons: [(f32, f32, f32, f32); 3],
}

impl Layout {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a window's extent in pixels and the lines of one card, which are thousands"
    )]
    fn of(chrome: &Chrome, up: &Up, window: (u32, u32, f32)) -> Self {
        let (window_wide, window_tall, scale) = (window.0 as f32, window.1 as f32, window.2);
        let size = TEXT_SIZE * scale;
        let line = size * STEP;
        let pad = (CARD_PADDING * scale).min(window_wide / 12.0);
        let dots = up.page.as_ref().map(|page| {
            let [was, _] = &page.two;
            (was.width as f32, was.height as f32)
        });
        let widest = dots.map_or(0.0, |(across, _)| across + pad * 2.0);
        let wide = (WIDTH * scale).max(widest).min(window_wide - pad);
        let inner = (wide - pad * 2.0).max(size);
        let page = dots.map_or((0.0, 0.0), |(across, high)| {
            let wide = across.min(inner);
            (wide, high * wide / across)
        });
        let title = wrap(chrome, up.shown.title, size, inner * 0.9);
        let titles = title.len();
        let mut rows: Vec<Words> = (up.shown.rows.iter())
            .map(|row| Self::words(chrome, row, (size, inner), row.id == up.at))
            .collect();
        let mut heights: Vec<f32> = rows.iter().map(|row| row.tall).collect();
        let at = up.place();
        // Of a page a part is enough, for it is gone along.
        let least = page.1.min(line * 6.0);
        let own = heights.get(at).copied().unwrap_or_default() + least; // no row, no height.
        let says = wrap(chrome, &up.shown.says, size, inner);
        let mut keys = wrap(chrome, up.keys(), size, inner);
        let (gap, button) = (line * 0.5, size * 2.0);
        let mut places = buttons(chrome, up.buttons(), size, inner);
        let lowest = places.iter().map(|place| place.1).fold(0.0, f32::max);
        let foot = |keys: &[Label]| {
            let words = line * says.len().saturating_add(keys.len()) as f32;
            pad * 2.0 + gap * 2.0 + words + lowest + button + line * 0.4
        };
        // The row of the keys, what is said of it and the buttons are in the window before anything else:
        // where there is no room the words about the keys go, and then those over the rows.
        let mut above = title;
        let sentences = up.shown.about.iter();
        above.extend(sentences.flat_map(|sentence| wrap(chrome, sentence, size, inner)));
        let over = |above: &[Label]| line * above.len() as f32;
        if foot(&keys) + over(&above) + own > window_tall {
            keys.clear();
        }
        if foot(&keys) + over(&above) + own > window_tall {
            above.truncate(titles);
        }
        let fixed = foot(&keys) + over(&above);
        let room = (window_tall - fixed).max(0.0);
        if let Some(of_the_page) = up.shown.rows.iter().position(is_a_page)
            && let (Some(words), Some(high)) =
                (rows.get_mut(of_the_page), heights.get(of_the_page).copied())
        {
            // The other rows stay beside it where that leaves half of the room.
            let left = room - heights.iter().sum::<f32>();
            let see = if left * 2.0 >= room {
                left
            } else {
                room - high
            };
            words.page = page.1.min(see.max(line));
            words.tall += words.page;
            if let Some(high) = heights.get_mut(of_the_page) {
                *high = words.tall;
            }
        }
        let (shown, taken) = rows_in_view(&heights, at, room);
        let tall = fixed + taken;
        let card = (
            (window_wide - wide).max(0.0) / 2.0,
            (window_tall - tall).max(0.0) / 2.0,
            wide,
            tall,
        );
        let top = card.1 + pad + over(&above) + gap;
        let under = top + taken + gap + line * says.len() as f32;
        for place in &mut places {
            place.0 += card.0 + pad;
            place.1 += under;
        }
        Self {
            card,
            size,
            pad,
            line,
            page,
            above,
            titles,
            rows,
            shown,
            top,
            says,
            keys,
            buttons: places,
        }
    }

    #[expect(clippy::cast_precision_loss, reason = "the lines of one row")]
    fn words(chrome: &Chrome, row: &Row, (size, inner): (f32, f32), on: bool) -> Words {
        let indent = size
            * match row.kind {
                Kind::Bar(_) | Kind::Words => 0.0,
                Kind::Part { .. } | Kind::Rest { .. } => 2.9,
                Kind::One => 4.0,
                _ => 1.6,
            };
        let room = (inner - indent).max(size);
        let style = style_of(&row.kind);
        let value = (!row.value.is_empty()).then(|| {
            let wide = chrome.width(&row.value, size, Style::default());
            (Label::new(&row.value), wide)
        });
        let beside = value.as_ref().is_some_and(|(_, wide)| {
            // A name in a document can be long, and then its size has a line of its own.
            chrome.width(&row.title, size, style) + size + wide <= room
        });
        // Bold is wider than what `wrap` measures by, so a name has less room.
        let title = if row.title.is_empty() {
            Vec::new()
        } else {
            wrap(chrome, &row.title, size, room * 0.9)
        };
        let sentence = if row.sentence.is_empty() {
            Vec::new()
        } else {
            wrap(chrome, &row.sentence, size, room)
        };
        let typed = matches!(row.kind, Kind::Line(_)).then(|| {
            let caret = if on { "|" } else { "" };
            last_of(
                chrome,
                &format!("{}{caret}", row.kind.typed()),
                size,
                size * 8.0,
            )
        });
        let further = usize::from(value.is_some() && !beside)
            .saturating_add(usize::from(matches!(
                row.kind,
                Kind::Bar(_) | Kind::Line(_)
            )))
            .saturating_add(title.len())
            .saturating_add(sentence.len());
        Words {
            indent,
            title,
            value,
            beside,
            typed,
            sentence,
            page: 0.0,
            tall: size * STEP * (further as f32 + 0.5),
        }
    }

    /// The place of a row that is shown.
    fn row(&self, row: usize) -> (f32, f32, f32, f32) {
        let tall = |row: usize| self.rows.get(row).map_or(0.0, |row| row.tall);
        let above: f32 = (self.shown.start..row).map(tall).sum();
        (self.card.0, self.top + above, self.card.2, tall(row))
    }
}

/// The places of the buttons that say `says` from the first one's own, on as many lines as `inner` makes of them.
fn buttons(chrome: &Chrome, says: [&str; 3], size: f32, inner: f32) -> [(f32, f32, f32, f32); 3] {
    let (mut left, mut top) = (0.0, 0.0);
    says.map(|says| {
        let wide = chrome.width(says, size, Style::default()) + size * 2.0;
        if left > 0.0 && left + wide > inner {
            left = 0.0;
            top += size * 2.5;
        }
        let place = (left, top, wide, size * 2.0);
        left += wide + size;
        place
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use viewer_host::smaller::{Choice, GO, Slice};

    fn row(id: Id, kind: Kind) -> Row {
        Row {
            id,
            kind,
            title: "A name that is not short".to_owned(),
            value: "12.3 MB, 45 %".to_owned(),
            sentence: "What it does, in a sentence that a narrow window breaks.".to_owned(),
        }
    }

    fn shown(good: bool) -> Shown {
        let bar = Slice {
            wide: 500,
            shade: (1, 2, 3),
        };
        let mut rows = vec![row(Id::Bar, Kind::Bar(vec![bar, bar]))];
        rows.extend(Choice::ALL.map(|of| row(Id::Choice(of), Kind::Choice { on: false, of: 0 })));
        rows.push(row(Id::Size, Kind::Line("1".to_owned())));
        rows.push(row(Id::Draw, Kind::Tick(false)));
        rows.push(row(Id::More, Kind::More(false)));
        Shown {
            title: "Make Smaller",
            about: vec!["A smaller copy is saved where you say.".to_owned()],
            rows,
            says: "12 MB becomes 3 MB.".to_owned(),
            go: GO,
            first: Id::Choice(Choice::Nothing),
            good,
            works: !good,
        }
    }

    fn middle((x, y, wide, tall): (f32, f32, f32, f32)) -> (f32, f32) {
        (x + wide / 2.0, y + tall / 2.0)
    }

    /// In the smallest window and with large text the row of the keys and all three buttons are in the
    /// window and inside the card, whichever row it is.
    #[test]
    fn the_row_of_the_keys_and_the_buttons_are_in_sight() {
        let chrome = Chrome::new().expect("the faces are compiled in");
        for window in [(320_u32, 480_u32, 1.0), (640, 960, 2.0), (1200, 900, 1.0)] {
            let mut card = SmallerCard::default();
            card.show(shown(true));
            let _ = card.key(&Key::Named(NamedKey::Home));
            for at in 0..8 {
                let layout = Layout::of(&chrome, card.up.as_ref().expect("up"), window);
                let bottom = f32::from(u16::try_from(window.1).expect("small"));
                let place = layout.row(at);
                assert!(layout.shown.contains(&at));
                assert!(
                    place.1 >= 0.0 && place.1 + place.3 <= bottom,
                    "{window:?} {at} {place:?}"
                );
                for button in layout.buttons {
                    assert!(button.1 + button.3 <= bottom, "{window:?} {button:?}");
                    assert!(button.0 + button.2 <= layout.card.0 + layout.card.2);
                }
                assert!(card.draw(&chrome, window).is_some());
                let _ = card.key(&Key::Named(NamedKey::ArrowDown));
            }
        }
    }

    /// A press means the row and the button it is on, and Space the row the keys are on.
    #[test]
    fn a_press_is_where_it_is_drawn() {
        let chrome = Chrome::new().expect("the faces are compiled in");
        let window = (900, 1100, 1.0);
        let mut card = SmallerCard::default();
        card.show(shown(false));
        let layout = Layout::of(&chrome, card.up.as_ref().expect("up"), window);
        let second = SmallerPress::Did(Did::Pressed(Id::Choice(Choice::Good)));
        assert_eq!(
            card.press(&chrome, middle(layout.row(2)), window),
            second.clone()
        );
        assert_eq!(card.key(&Key::Named(NamedKey::Space)), second);
        let [go, stop, close] = layout.buttons.map(middle);
        assert_eq!(card.press(&chrome, go, window), SmallerPress::Nothing);
        assert_eq!(
            card.key(&Key::Named(NamedKey::Enter)),
            SmallerPress::Nothing
        );
        let stopped = SmallerPress::Did(Did::Stopped);
        assert_eq!(card.press(&chrome, stop, window), stopped.clone());
        assert_eq!(card.key(&Key::Character("s")), stopped);
        assert_eq!(card.press(&chrome, close, window), SmallerPress::Closed);
        card.show(shown(true));
        assert_eq!(card.press(&chrome, go, window), SmallerPress::Goes);
        assert_eq!(card.key(&Key::Named(NamedKey::Enter)), SmallerPress::Goes);
        assert_eq!(card.press(&chrome, stop, window), SmallerPress::Nothing);
    }

    /// The line takes a number and nothing else, and what it holds is the caller's.
    #[test]
    fn a_size_is_typed() {
        let mut card = SmallerCard::default();
        card.show(shown(false));
        for _ in 0..4 {
            let _ = card.key(&Key::Named(NamedKey::ArrowDown));
        }
        let typed = |typed: &str| SmallerPress::Did(Did::Typed(Id::Size, typed.to_owned()));
        assert_eq!(card.key(&Key::Character("9")), typed("19"));
        assert_eq!(card.key(&Key::Character("x")), SmallerPress::Nothing);
        assert_eq!(card.key(&Key::Named(NamedKey::Backspace)), typed(""));
        assert_eq!(
            card.key(&Key::Character("s")),
            SmallerPress::Did(Did::Stopped)
        );
        let aloud = card.aloud().expect("up");
        assert!(aloud.parts.iter().any(|part| matches!(
            part,
            Part::Row { words, chosen: true } if words.contains(". 1. ")
        )));
    }

    /// Where the row of the keys goes they are on the one that is first, and a row that cannot be chosen is
    /// reached by them and does nothing.
    #[test]
    fn the_keys_follow_what_is_shown() {
        let mut card = SmallerCard::default();
        card.show(shown(true));
        let _ = card.key(&Key::Named(NamedKey::End));
        let barred = Id::Archive(11);
        let mut next = shown(true);
        next.rows = vec![
            row(Id::Archive(0), Kind::More(true)),
            row(barred, Kind::Barred),
        ];
        next.first = Id::Archive(0);
        next.go = "Next";
        card.show(next);
        assert_eq!(
            card.key(&Key::Named(NamedKey::Space)),
            SmallerPress::Did(Did::Pressed(Id::Archive(0)))
        );
        assert_eq!(
            card.key(&Key::Named(NamedKey::ArrowDown)),
            SmallerPress::Moved
        );
        assert_eq!(
            card.key(&Key::Named(NamedKey::Space)),
            SmallerPress::Nothing
        );
        assert_eq!(card.up.expect("up").buttons()[0], "Next");
    }

    /// What is shown while a page of `dots` is looked at.
    fn a_page(dots: (u32, u32), original: bool) -> Shown {
        let bytes = vec![
            255;
            (dots.0 as usize)
                .saturating_mul(dots.1 as usize)
                .saturating_mul(4)
        ];
        let drawn = viewer_host::smaller::Drawn {
            width: dots.0,
            height: dots.1,
            dots: 2.0,
            was: bytes.clone(),
            is: bytes,
        };
        let picture = Picture {
            number: 1,
            drawn: Some(Arc::new(drawn)),
            original,
        };
        let rows = vec![
            row(Id::Beside(3), Kind::Opens { back: true }),
            row(Id::Beside(4), Kind::Picture(picture)),
            row(Id::Beside(5), Kind::Tick(false)),
        ];
        Shown {
            rows,
            first: Id::Beside(4),
            ..shown(true)
        }
    }

    /// A page is as wide as the card and never wider than it was drawn, in the smallest window too, and the
    /// arrow keys go along what of it is out of sight before they leave its row.
    #[test]
    fn a_page_is_gone_along() {
        let chrome = Chrome::new().expect("the faces are compiled in");
        for window in [(320_u32, 480_u32, 1.0), (640, 960, 2.0), (1200, 900, 1.0)] {
            let mut card = SmallerCard::default();
            card.show(a_page((1190, 1684), false));
            assert!(card.draw(&chrome, window).is_some());
            let up = card.up.as_ref().expect("up");
            let layout = Layout::of(&chrome, up, window);
            let (wide, tall) = layout.page;
            assert!(wide <= layout.card.2 && layout.card.0 >= 0.0, "{window:?}");
            let bottom = f32::from(u16::try_from(window.1).expect("small"));
            assert!(layout.card.1 + layout.card.3 <= bottom, "{window:?}");
            let see = layout.rows[1].page;
            assert!(
                see >= layout.line && see < tall,
                "{window:?} {see} of {tall}"
            );
            let mut presses = 0;
            while up_is_at(&card) == 1 {
                let went = card.key(&Key::Named(NamedKey::ArrowDown));
                assert_eq!(went, SmallerPress::Moved);
                presses += 1;
                assert!(presses < 100, "it never ends");
            }
            assert!(presses > 2);
            assert!(
                (card.up.as_ref().unwrap().page.as_ref().unwrap().down - (tall - see)).abs() < 1.0
            );
        }
        // A small one is not enlarged, and the keys leave it at once.
        let mut card = SmallerCard::default();
        card.show(a_page((100, 100), false));
        assert!(card.draw(&chrome, (1200, 900, 1.0)).is_some());
        let _ = card.key(&Key::Named(NamedKey::ArrowDown));
        assert_eq!(up_is_at(&card), 2);
    }

    fn up_is_at(card: &SmallerCard) -> usize {
        card.up.as_ref().expect("up").place()
    }

    /// Space held down is told once, and once more when it is let go of; Enter follows a row that leads
    /// somewhere, and Escape wants out of the page.
    #[test]
    fn a_page_is_held() {
        let mut card = SmallerCard::default();
        card.show(a_page((10, 10), false));
        let held = |down| SmallerPress::Did(Did::Held(Id::Beside(4), down));
        assert_eq!(card.let_go(), SmallerPress::Nothing);
        assert_eq!(card.key(&Key::Named(NamedKey::Space)), held(true));
        card.show(a_page((10, 10), true));
        assert_eq!(
            card.key(&Key::Named(NamedKey::Space)),
            SmallerPress::Nothing
        );
        assert_eq!(card.let_go(), held(false));
        assert_eq!(card.let_go(), SmallerPress::Nothing);
        let _ = card.key(&Key::Named(NamedKey::ArrowUp));
        let back = SmallerPress::Did(Did::Pressed(Id::Beside(3)));
        assert_eq!(card.key(&Key::Named(NamedKey::Enter)), back);
        assert_eq!(card.key(&Key::Named(NamedKey::Escape)), SmallerPress::Back);
    }
}
