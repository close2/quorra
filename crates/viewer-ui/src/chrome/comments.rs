//! The list of every comment, drawn by this window itself (ADR 11378).
//!
//! What it holds, finds and does is [`viewer_host::comment_list`]'s. Here is where each row and each
//! button stands, how it is drawn, and what is under the pointer. A row's height is measured once, as it
//! arrives, so that a frame costs the rows on the screen.

use pdf_render::{Color, DisplayList};
use viewer_accessibility::{Asked, Part};
use viewer_host::answering::Answering;
use viewer_host::comment_list::{
    Act, CommentList, Entry, Offer, PALE, PIN, Row, SEARCH_HINT, ShownAct,
};

use super::commands::{Rectangle, within};
use super::{
    BACKGROUND, Chrome, DIMMED, EDGE, HOVER, PANEL_WIDTH, RESTRICTION_CURSOR, Style, TABS,
    TEXT_SIZE, elide, rectangle, wrap,
};

/// One line of words, against the size of its letters.
pub(super) const LEADING: f32 = 1.35;
/// The space round things, in logical pixels.
const GAP: f32 = 6.0;
/// The strip in a comment's colour.
const STRIP: f32 = 4.0;
/// How tall a button, the search and a switch are.
const TALL: f32 = 24.0;
/// How many rows are read out on either side of the current one.
pub(super) const SPOKEN: usize = 50;

/// What is under a point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum On {
    /// The line one searches in.
    Search,
    /// The switch *Pale on the page*.
    Pale,
    /// The switch that holds the list still.
    Pin,
    /// The way to go on of this number.
    Offer(usize),
    /// An act of what is chosen.
    Act(Act),
    /// A row.
    Row(usize),
    /// Nothing that does anything.
    Nothing,
}

/// What a drawing of the list needs besides its own state.
#[derive(Clone, Copy)]
#[expect(
    missing_debug_implementations,
    reason = "it borrows a viewer, which has none"
)]
pub struct Seen<'a> {
    /// The list.
    pub list: &'a CommentList,
    /// What names its pages.
    pub viewer: &'a dyn Answering,
    /// How tall the panel is, in device pixels.
    pub height: u32,
    /// Device pixels for each logical one.
    pub scale: f32,
}

/// Where the list is scrolled, what is typed in and pointed at, and how tall its rows are.
#[derive(Debug, Clone, Default)]
pub struct CommentsPane {
    /// The keys go into the search.
    pub seeking: bool,
    scroll: f32,
    /// Where each row begins and the last ends, in logical pixels.
    tops: Vec<f32>,
    /// The row with the acts in it.
    acts_in: Option<usize>,
    acts: Vec<ShownAct>,
    offers: Vec<Offer>,
    several: bool,
    hovered: Option<On>,
}

/// A row's words, broken into lines.
struct Laid {
    lines: Vec<(pdf_font::shaping::Label, Style, Color)>,
    tall: f32,
}

fn colour_of([red, green, blue]: [u8; 3]) -> Color {
    let part = |of: u8| f32::from(of) / 255.0;
    Color {
        r: part(red),
        g: part(green),
        b: part(blue),
        a: 1.0,
    }
}

const BOLD: Style = Style {
    bold: true,
    italic: false,
};

impl Laid {
    /// `row` in the panel's width, measured in logical pixels.
    fn of(chrome: &Chrome, row: &Row) -> Self {
        let mut lines = Vec::new();
        let left = GAP + STRIP + GAP;
        let room = PANEL_WIDTH - left - GAP;
        let mut say = |words: &str, style: Style, colour: Color, most: usize| {
            let mut wrapped: Vec<_> = words
                .lines()
                .flat_map(|line| wrap(chrome, line, TEXT_SIZE, room))
                .collect();
            wrapped.truncate(most);
            lines.extend(wrapped.into_iter().map(|line| (line, style, colour)));
        };
        let mut tall = 2.0 * GAP;
        match row {
            Row::Heading(page) => {
                say(page, BOLD, Color::BLACK, 1);
                tall += GAP;
            }
            Row::Comment(entry) => {
                say(&entry.head, BOLD, Color::BLACK, 2);
                say(&entry.words, Style::default(), Color::BLACK, usize::MAX);
                say(&entry.marked, Style::default(), DIMMED, 2);
                say(&entry.said_of_it(), Style::default(), DIMMED, usize::MAX);
            }
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "the lines of one bounded comment"
        )]
        let words = lines.len() as f32 * TEXT_SIZE * LEADING;
        tall += words;
        Self { lines, tall }
    }
}

/// How wide a button with this label is, in logical pixels.
fn button_wide(chrome: &Chrome, act: ShownAct) -> f32 {
    if matches!(act.act, Act::Colour(_)) {
        return TALL;
    }
    let tick = if act.on.is_some() {
        TEXT_SIZE + 4.0
    } else {
        0.0
    };
    chrome.width(act.act.label(), TEXT_SIZE, Style::default()) + tick + 2.0 * GAP
}

/// A place in logical pixels one of them smaller on every side, on the device.
fn inside((left, top, wide, tall): Rectangle, scale: f32) -> Rectangle {
    (
        (left + 1.0) * scale,
        (top + 1.0) * scale,
        (wide - 2.0) * scale,
        (tall - 2.0) * scale,
    )
}

impl CommentsPane {
    /// The panel brought up to the list: what changed of it is measured, and the row it is to begin
    /// with goes to the top. `reader` is the name the person writes under.
    pub fn follow(
        &mut self,
        chrome: &Chrome,
        list: &mut CommentList,
        viewer: &dyn Answering,
        reader: &str,
    ) {
        if self.tops.is_empty() {
            self.tops.push(0.0);
        }
        let changes = list.take_changes();
        let shown = &*list;
        let measured = |at: usize| {
            shown
                .row(viewer, at)
                .map_or(0.0, |row| Laid::of(chrome, &row).tall)
        };
        let current = list.current().filter(|_| list.chosen() == 1);
        // A list this pane does not know, which is another document's, is measured whole.
        let known = self.tops.len().saturating_sub(1);
        let after = changes.iter().fold(known, |rows, change| {
            rows.saturating_sub(change.removed)
                .saturating_add(change.added)
        });
        if after != list.rows().len() {
            self.rebuild((0..list.rows().len()).map(measured));
            self.acts_in = None;
        } else if !changes.is_empty() {
            // The first row in sight stays where it is, whatever is read above it.
            let mut first = self
                .tops
                .partition_point(|top| *top <= self.scroll)
                .saturating_sub(1);
            let into_it = self.scroll - self.tops.get(first).copied().unwrap_or(0.0);
            let acts_in = self.acts_in.take();
            let mut tall: Vec<Option<f32>> = self
                .tops
                .windows(2)
                .map(|pair| Some(pair[1] - pair[0]))
                .collect();
            // The room of the acts is put back once the rows are what they are.
            if let Some(Some(with_acts)) = acts_in.and_then(|row| tall.get_mut(row)) {
                *with_acts -= TALL;
            }
            for change in &changes {
                let past = change.at.saturating_add(change.removed);
                if past <= first {
                    first = first
                        .saturating_sub(change.removed)
                        .saturating_add(change.added);
                } else if change.at <= first && change.removed != change.added {
                    first = change.at;
                }
                let end = past.min(tall.len());
                tall.splice(change.at.min(end)..end, vec![None; change.added]);
            }
            self.rebuild(
                tall.into_iter()
                    .enumerate()
                    .map(|(at, tall)| tall.unwrap_or_else(|| measured(at))),
            );
            self.scroll = self.tops.get(first).copied().unwrap_or(0.0) + into_it;
        }
        self.acts = list.acts(viewer, reader);
        self.several = list.chosen() > 1;
        if self.acts_in != current {
            for (row, by) in [(self.acts_in, -TALL), (current, TALL)] {
                if let Some(row) = row {
                    for top in self.tops.iter_mut().skip(row.saturating_add(1)) {
                        *top += by;
                    }
                }
            }
            self.acts_in = current;
        }
        self.offers = if self.seeking && !list.text().is_empty() {
            list.offers()
        } else {
            Vec::new()
        };
        if let Some(top) = list.take_top() {
            self.scroll = self.tops.get(top).copied().unwrap_or(0.0);
        }
    }

    fn rebuild(&mut self, tall: impl Iterator<Item = f32>) {
        let mut tops = vec![0.0];
        let mut top = 0.0;
        for tall in tall {
            top += tall;
            tops.push(top);
        }
        self.tops = tops;
    }

    /// Where the rows begin, below the search and what is under it, in logical pixels.
    fn head(&self) -> f32 {
        #[expect(clippy::cast_precision_loss, reason = "six offers at most")]
        let offers = self.offers.len() as f32 * TALL;
        let several = if self.several { TALL + GAP } else { 0.0 };
        // The search, the switches and the line of what there is.
        TABS + GAP + TALL + offers + GAP + TALL + TEXT_SIZE * LEADING * 2.0 + several + GAP
    }

    /// Everything above the rows that can be pressed, in logical pixels.
    fn controls(&self, chrome: &Chrome) -> Vec<(Rectangle, On)> {
        let wide = PANEL_WIDTH - 2.0 * GAP;
        let mut top = TABS + GAP;
        let mut all = vec![((GAP, top, wide, TALL), On::Search)];
        top += TALL;
        for nth in 0..self.offers.len() {
            all.push(((GAP, top, wide, TALL), On::Offer(nth)));
            top += TALL;
        }
        top += GAP;
        let pin = chrome.width(PIN, TEXT_SIZE, Style::default()) + 2.0 * GAP;
        all.push(((GAP, top, wide - pin - GAP, TALL), On::Pale));
        all.push(((GAP + wide - pin, top, pin, TALL), On::Pin));
        top += TALL + TEXT_SIZE * LEADING * 2.0;
        if self.several {
            all.extend(self.buttons(chrome, GAP, top));
        }
        all
    }

    /// The acts in a line from `left` at `top`.
    fn buttons(&self, chrome: &Chrome, left: f32, top: f32) -> Vec<(Rectangle, On)> {
        let mut left = left;
        self.acts
            .iter()
            .map(|act| {
                let wide = button_wide(chrome, *act);
                let at = (left, top, wide, TALL);
                left += wide + 2.0;
                (at, On::Act(act.act))
            })
            .collect()
    }

    /// Row `at` on the screen: where it begins and how tall it is, in logical pixels.
    fn place(&self, at: usize) -> Option<(f32, f32)> {
        let (top, end) = (self.tops.get(at)?, self.tops.get(at.saturating_add(1))?);
        Some((self.head() + top - self.scroll, end - top))
    }

    /// The acts in the row of the one chosen comment.
    fn buttons_in_the_row(&self, chrome: &Chrome) -> Vec<(Rectangle, On)> {
        self.acts_in
            .filter(|_| !self.several)
            .and_then(|at| self.place(at))
            .map_or_else(Vec::new, |(top, tall)| {
                self.buttons(chrome, GAP + STRIP + GAP, top + tall - TALL - 2.0)
            })
    }

    /// What is at `at`, in device pixels of the panel.
    #[must_use]
    pub fn on(&self, chrome: &Chrome, at: (f32, f32), scale: f32) -> On {
        let at = (at.0 / scale, at.1 / scale);
        let among = |all: Vec<(Rectangle, On)>| {
            all.into_iter()
                .find(|(place, _)| within(*place, at))
                .map(|(_, on)| on)
        };
        if at.1 < self.head() {
            return among(self.controls(chrome)).unwrap_or(On::Nothing);
        }
        if let Some(on) = among(self.buttons_in_the_row(chrome)) {
            return on;
        }
        let down = at.1 - self.head() + self.scroll;
        let row = self.tops.partition_point(|top| *top <= down);
        match row.checked_sub(1) {
            Some(row) if row.saturating_add(1) < self.tops.len() => On::Row(row),
            _ => On::Nothing,
        }
    }

    /// Whether what is lit under the pointer changed.
    pub fn hover(&mut self, on: Option<On>) -> bool {
        std::mem::replace(&mut self.hovered, on) != on
    }

    /// The way to go on of this number.
    #[must_use]
    pub fn offer(&self, nth: usize) -> Option<&Offer> {
        self.offers.get(nth)
    }

    /// Scrolls by `by` logical pixels, to the ends of the list and no further.
    pub fn scroll(&mut self, by: f32, height: u32, scale: f32) {
        self.scroll += by;
        self.keep_within(height, scale);
    }

    fn room(&self, height: u32, scale: f32) -> f32 {
        #[expect(clippy::cast_precision_loss, reason = "a window's height")]
        let tall = height as f32 / scale;
        (tall - self.head()).max(0.0)
    }

    fn keep_within(&mut self, height: u32, scale: f32) {
        let all = self.tops.last().copied().unwrap_or(0.0);
        let furthest = (all - self.room(height, scale)).max(0.0);
        self.scroll = self.scroll.clamp(0.0, furthest);
    }

    /// Scrolls no further than brings row `at` whole into sight.
    pub fn bring(&mut self, at: usize, height: u32, scale: f32) {
        let (Some(&top), Some(&end)) = (self.tops.get(at), self.tops.get(at.saturating_add(1)))
        else {
            return;
        };
        let room = self.room(height, scale);
        self.scroll = self.scroll.max(end - room).min(top);
        self.keep_within(height, scale);
    }

    /// Draws it into the panel's own list, under the strip of tabs.
    pub fn draw(&self, into: &mut DisplayList, chrome: &Chrome, seen: Seen<'_>) {
        let scale = seen.scale;
        #[expect(clippy::cast_precision_loss, reason = "a window's height")]
        let foot = seen.height as f32 / scale;
        let from = self
            .tops
            .partition_point(|top| *top <= self.scroll)
            .saturating_sub(1);
        for at in from..seen.list.rows().len() {
            let Some((top, tall)) = self.place(at) else {
                break;
            };
            if top > foot {
                break;
            }
            if let Some(row) = seen.list.row(seen.viewer, at) {
                self.draw_row(into, chrome, &row, (at, top, tall), seen);
            }
        }
        for (place, on) in self.buttons_in_the_row(chrome) {
            self.draw_button(into, chrome, place, on, scale);
        }
        self.draw_head(into, chrome, seen);
    }

    fn draw_row(
        &self,
        into: &mut DisplayList,
        chrome: &Chrome,
        row: &Row,
        (at, top, tall): (usize, f32, f32),
        seen: Seen<'_>,
    ) {
        let scale = seen.scale;
        let mut fill = |x: f32, y: f32, w: f32, h: f32, colour| {
            rectangle(into, (x * scale, y * scale, w * scale, h * scale), colour);
        };
        let wide = PANEL_WIDTH - 1.0;
        if seen.list.is_chosen(at) {
            fill(0.0, top, wide, tall, RESTRICTION_CURSOR);
        } else if self.hovered == Some(On::Row(at)) && matches!(row, Row::Comment(_)) {
            fill(0.0, top, wide, tall, HOVER);
        }
        let mut baseline = top + GAP + TEXT_SIZE;
        let mut left = GAP + STRIP + GAP;
        match row {
            Row::Heading(_) => {
                left = GAP;
                baseline += GAP;
            }
            Row::Comment(entry) => {
                fill(0.0, top, wide, 1.0, EDGE);
                if let Some(colour) = entry.colour {
                    fill(GAP, top + GAP, STRIP, tall - 2.0 * GAP, colour_of(colour));
                }
            }
        }
        for (line, style, colour) in &Laid::of(chrome, row).lines {
            chrome.label(
                into,
                line,
                (left * scale, baseline * scale),
                TEXT_SIZE * scale,
                *style,
                *colour,
            );
            baseline += TEXT_SIZE * LEADING;
        }
    }

    /// The part that stays: the search, what it offers, the switches, the count and the acts for
    /// several. Drawn last, over a row that is scrolled half under it.
    fn draw_head(&self, into: &mut DisplayList, chrome: &Chrome, seen: Seen<'_>) {
        let scale = seen.scale;
        let list = seen.list;
        let head = self.head();
        rectangle(
            into,
            (
                0.0,
                TABS * scale,
                PANEL_WIDTH * scale,
                (head - TABS) * scale,
            ),
            BACKGROUND,
        );
        rectangle(
            into,
            (0.0, head * scale - scale, PANEL_WIDTH * scale, scale),
            EDGE,
        );
        let mut under = 0.0;
        for (place, on) in self.controls(chrome) {
            let (left, top, wide, tall) = place;
            let device = (left * scale, top * scale, wide * scale, tall * scale);
            let baseline = (top + tall * 0.5 + TEXT_SIZE * 0.35) * scale;
            let size = TEXT_SIZE * scale;
            match on {
                On::Search => self.draw_the_search(into, chrome, list.text(), (place, scale)),
                On::Offer(nth) => {
                    if self.hovered == Some(on) {
                        rectangle(into, device, HOVER);
                    }
                    if let Some(offer) = self.offers.get(nth) {
                        let label = elide(chrome, &offer.label, size, Style::default(), device.2);
                        chrome.text(
                            into,
                            &label,
                            ((left + GAP) * scale, baseline),
                            size,
                            Style::default(),
                            Color::BLACK,
                        );
                    }
                }
                On::Pale => {
                    under = top + tall;
                    self.draw_tick(
                        into,
                        (left, top + (tall - TEXT_SIZE) * 0.5),
                        list.pales(),
                        scale,
                    );
                    chrome.text(
                        into,
                        PALE,
                        ((left + TEXT_SIZE + 4.0) * scale, baseline),
                        size,
                        Style::default(),
                        Color::BLACK,
                    );
                }
                On::Pin => self.draw_the_pin(into, chrome, list.is_pinned(), (place, scale)),
                On::Act(_) => self.draw_button(into, chrome, place, on, scale),
                On::Row(_) | On::Nothing => {}
            }
        }
        let mut baseline = under + TEXT_SIZE * 1.1;
        for line in wrap(chrome, &list.status(), TEXT_SIZE, PANEL_WIDTH - 2.0 * GAP)
            .iter()
            .take(2)
        {
            chrome.label(
                into,
                line,
                (GAP * scale, baseline * scale),
                TEXT_SIZE * scale,
                Style::default(),
                DIMMED,
            );
            baseline += TEXT_SIZE * LEADING;
        }
    }

    /// The box to search in, with what is typed and the caret after it.
    fn draw_the_search(
        &self,
        into: &mut DisplayList,
        chrome: &Chrome,
        text: &str,
        ((left, top, wide, tall), scale): (Rectangle, f32),
    ) {
        let size = TEXT_SIZE * scale;
        let from = (left + GAP) * scale;
        let baseline = (top + tall * 0.5 + TEXT_SIZE * 0.35) * scale;
        rectangle(
            into,
            (left * scale, top * scale, wide * scale, tall * scale),
            if self.seeking { DIMMED } else { EDGE },
        );
        rectangle(into, inside((left, top, wide, tall), scale), Color::WHITE);
        let typed = tail(chrome, text, size, (wide - 2.0 * GAP) * scale);
        let (label, colour) = if typed.is_empty() && !self.seeking {
            (SEARCH_HINT, DIMMED)
        } else {
            (typed.as_str(), Color::BLACK)
        };
        chrome.text(
            into,
            label,
            (from, baseline),
            size,
            Style::default(),
            colour,
        );
        if self.seeking {
            let at = chrome.width(&typed, size, Style::default());
            rectangle(
                into,
                (
                    from + at,
                    (top + 4.0) * scale,
                    1.5 * scale,
                    (tall - 8.0) * scale,
                ),
                Color::BLACK,
            );
        }
    }

    /// The button that holds the list still, dark while it does.
    fn draw_the_pin(
        &self,
        into: &mut DisplayList,
        chrome: &Chrome,
        held: bool,
        ((left, top, wide, tall), scale): (Rectangle, f32),
    ) {
        let ground = match (held, self.hovered == Some(On::Pin)) {
            (true, _) => RESTRICTION_CURSOR,
            (false, true) => HOVER,
            (false, false) => BACKGROUND,
        };
        super::frame(
            into,
            (left * scale, top * scale, wide * scale, tall * scale),
            scale * 0.6,
        );
        rectangle(into, inside((left, top, wide, tall), scale), ground);
        chrome.text(
            into,
            PIN,
            (
                (left + GAP) * scale,
                (top + tall * 0.5 + TEXT_SIZE * 0.35) * scale,
            ),
            TEXT_SIZE * scale,
            Style::default(),
            Color::BLACK,
        );
    }

    /// A box to tick, `TEXT_SIZE` wide, at a place in logical pixels.
    #[expect(clippy::unused_self, reason = "drawn beside the others")]
    fn draw_tick(&self, into: &mut DisplayList, (x, y): (f32, f32), on: bool, scale: f32) {
        let side = TEXT_SIZE;
        super::frame(
            into,
            (x * scale, y * scale, side * scale, side * scale),
            scale * 0.7,
        );
        if on {
            rectangle(
                into,
                (
                    (x + 3.0) * scale,
                    (y + 3.0) * scale,
                    (side - 6.0) * scale,
                    (side - 6.0) * scale,
                ),
                Color::BLACK,
            );
        }
    }

    fn draw_button(
        &self,
        into: &mut DisplayList,
        chrome: &Chrome,
        (left, top, wide, tall): Rectangle,
        on: On,
        scale: f32,
    ) {
        let On::Act(act) = on else {
            return;
        };
        let Some(shown) = self.acts.iter().find(|shown| shown.act == act) else {
            return;
        };
        if self.hovered == Some(on) && shown.dimmed.is_none() {
            rectangle(
                into,
                (left * scale, top * scale, wide * scale, tall * scale),
                HOVER,
            );
        }
        if let Act::Colour(swatch) = act {
            rectangle(
                into,
                (
                    (left + 5.0) * scale,
                    (top + 5.0) * scale,
                    (wide - 10.0) * scale,
                    (tall - 10.0) * scale,
                ),
                colour_of(swatch.shown()),
            );
            return;
        }
        let mut at = left + GAP;
        if let Some(on) = shown.on {
            self.draw_tick(into, (at, top + (tall - TEXT_SIZE) * 0.5), on, scale);
            at += TEXT_SIZE + 4.0;
        }
        chrome.text(
            into,
            act.label(),
            (at * scale, (top + tall * 0.5 + TEXT_SIZE * 0.35) * scale),
            TEXT_SIZE * scale,
            Style::default(),
            if shown.dimmed.is_some() {
                DIMMED
            } else {
                Color::BLACK
            },
        );
    }

    /// The list in words round the row the keyboard is on.
    #[must_use]
    pub fn aloud(&self, list: &CommentList, viewer: &dyn Answering) -> Asked {
        let current = list.current().unwrap_or(0);
        let from = current.saturating_sub(SPOKEN);
        let to = current.saturating_add(SPOKEN).min(list.rows().len());
        let said = |entry: &Entry| entry.spoken.clone();
        Asked {
            title: format!("Comments, {}", list.status()),
            parts: (from..to)
                .filter_map(|at| {
                    Some(Part::Row {
                        chosen: list.current() == Some(at),
                        words: match list.row(viewer, at)? {
                            Row::Heading(page) => page,
                            Row::Comment(entry) => said(&entry),
                        },
                    })
                })
                .collect(),
        }
    }
}

/// The end of `typed` that has room, since that is where one writes.
pub(super) fn tail(chrome: &Chrome, typed: &str, size: f32, room: f32) -> String {
    let mut from = 0;
    while chrome.width(&typed[from..], size, Style::default()) > room {
        let Some(next) = typed[from..].chars().next() else {
            break;
        };
        from = from.saturating_add(next.len_utf8());
    }
    typed[from..].to_owned()
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;
    use std::time::{Duration, Instant};

    use viewer_core::{Command, DocumentId};
    use viewer_host::comment_list::{Act, CommentList};
    use viewer_seat::Seat;

    use super::{CommentsPane, On};
    use crate::chrome::Chrome;

    const DOCUMENT: DocumentId = DocumentId(1);
    const TALL: u32 = 600;

    /// So many pages with a note on each.
    fn document(pages: usize) -> Vec<u8> {
        let (mut kids, mut objects) = (String::new(), String::new());
        for (at, page) in (3_usize..).step_by(2).take(pages).enumerate() {
            let note = page.saturating_add(1);
            write!(kids, "{page} 0 R ").expect("a string takes it");
            write!(
                objects,
                "{page} 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] \
                 /Annots [{note} 0 R] >> endobj\n\
                 {note} 0 obj << /Type /Annot /Subtype /Text /Rect [100 300 120 320] /T (Ada) \
                 /Contents (Note {at}) >> endobj\n"
            )
            .expect("a string takes it");
        }
        format!(
            "%PDF-2.0\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
             2 0 obj << /Type /Pages /Kids [{kids}] /Count {pages} >> endobj\n{objects}\
             trailer << /Root 1 0 R >>\n%%EOF\n"
        )
        .into_bytes()
    }

    struct Window {
        viewer: Seat,
        list: CommentList,
        pane: CommentsPane,
        chrome: Chrome,
    }

    impl Window {
        fn on(pages: usize) -> Self {
            let mut viewer = Seat::here(400, 400, 1.0);
            viewer
                .handle(Command::Open {
                    id: DOCUMENT,
                    bytes: document(pages).into(),
                    password: None,
                    fragment: None,
                })
                .into_iter()
                .for_each(drop);
            let mut window = Self {
                viewer,
                list: CommentList::default(),
                pane: CommentsPane::default(),
                chrome: Chrome::new().expect("the faces are compiled in"),
            };
            let began = Instant::now();
            window.look();
            while window.list.wants_a_look() {
                assert!(began.elapsed() < Duration::from_secs(60), "it ends");
                std::thread::sleep(Duration::from_millis(1));
                window.look();
            }
            window
        }

        fn look(&mut self) {
            self.list.attend(&self.viewer, DOCUMENT);
            self.pane
                .follow(&self.chrome, &mut self.list, &self.viewer, "Bert");
        }

        /// What is met from the top of the panel to its foot, each thing once.
        fn down_the_panel(&self, across: f32) -> Vec<On> {
            let mut met: Vec<On> = (0..TALL)
                .filter_map(|down| u16::try_from(down).ok())
                .map(|down| self.pane.on(&self.chrome, (across, f32::from(down)), 1.0))
                .collect();
            met.dedup();
            met
        }
    }

    /// Every row is where it is drawn, and the acts are in the chosen row and in no other.
    #[test]
    fn a_press_meets_the_row_and_the_act_it_is_on() {
        let mut window = Window::on(2);
        let met = window.down_the_panel(200.0);
        assert!(met.ends_with(&[On::Row(0), On::Row(1), On::Row(2), On::Row(3), On::Nothing]));
        assert!(!met.iter().any(|on| matches!(on, On::Act(_))));
        assert!(window.list.press(1, false, false).is_some());
        window.look();
        let met = window.down_the_panel(80.0);
        let place = met
            .iter()
            .position(|on| *on == On::Act(Act::Done))
            .expect("it can be ticked off");
        assert_eq!(met[place - 1], On::Row(1), "in its own row");
        assert!(met[place..].contains(&On::Row(2)), "and the next below it");
    }

    /// A row read again is as tall as it was, whatever was chosen meanwhile, so that nothing under it
    /// moves.
    #[test]
    fn what_is_read_again_moves_nothing() {
        let mut window = Window::on(60);
        let before = window.pane.tops.clone();
        assert!(window.list.press(1, false, false).is_some());
        window.look();
        assert!(window.list.press(3, false, false).is_some());
        window.look();
        for text in ["Note 1", ""] {
            window.list.seek(text);
            window.look();
        }
        window.list.choose(&[], None);
        window.look();
        assert_eq!(window.pane.tops.len(), before.len());
        for (now, was) in window.pane.tops.iter().zip(&before) {
            assert!((now - was).abs() < 0.5, "{now} was {was}");
        }
    }
}
