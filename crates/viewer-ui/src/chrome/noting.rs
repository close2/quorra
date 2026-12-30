//! The box of a note and the bar at the marked words, as the window that draws its own controls draws
//! them (ADRs 11354, 11355).
//!
//! What they say is [`viewer_host::noting`]'s and [`viewer_host::marked_bar`]'s. Here are their shape and
//! where a press lands. **The geometry is computed once and used twice**, for [`super::ContextCard`]'s
//! reason.

use pdf_font::shaping::Label;
use pdf_render::{DisplayList, Size};
use viewer_accessibility::{Asked, Part};
use viewer_host::menu::ENTRIES;
use viewer_host::noting::{Button, MARGIN, Shown, beside};
use viewer_host::picture::PictureSize;

use super::commands::{Rectangle, draw_picture_of, within};
use super::{
    CARD_INK, CARD_PAPER, Chrome, DIMMED, EDGE, PopupCaret, RESTRICTION_CURSOR, Style, TEXT_SIZE,
    plain_carets, rectangle, wrap,
};

/// How wide the box is, in logical pixels, where the window has the room.
const WIDE: f32 = 320.0;

/// The room inside its edge.
const PADDING: f32 = 10.0;

/// One line of its words.
const LINE: f32 = 17.0;

/// The most lines of it that are read at once; more are scrolled to.
const MOST_READ: usize = 15;

/// The lines of the field a note is written in.
const WRITTEN: usize = 5;

/// How far one answer stands in from what it answers.
const STEP: f32 = 14.0;

/// How tall a button is.
const BUTTON: f32 = 28.0;

/// One line that is read.
enum Read {
    /// Who, and when beside it.
    Head(String, String, f32),
    /// Words, or a state where they are faint.
    Words(Label, f32, bool),
}

/// The box as it stands: what it says and what this window keeps of it.
#[derive(Debug, Clone, Copy)]
pub struct NoteCard<'a> {
    /// What it says.
    pub shown: &'a Shown,
    /// Where the caret is in the field's text, a byte offset.
    pub caret: usize,
    /// Which of its stops has the keyboard: the field where there is one, then the buttons that can be
    /// pressed.
    pub focus: usize,
    /// The first line of its reading part that is seen.
    pub from: usize,
}

/// Where a press on the box landed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotePress {
    /// Beside it.
    Beside,
    /// On it, on nothing that does anything.
    Nothing,
    /// In the field, at this byte of its text.
    Field(usize),
    /// On this button.
    Button(Button),
}

/// Everything of the box in its place.
struct Laid {
    card: Rectangle,
    lines: Vec<Read>,
    /// The first line that is seen, and how many are.
    seen: (usize, usize),
    /// Where the reading part and the field begin.
    read_at: f32,
    label: Vec<Label>,
    label_at: f32,
    field: Option<Rectangle>,
    /// The places of the caret, moved so that the caret's own line is in the field.
    carets: Vec<PopupCaret>,
    written: Vec<(Label, f32)>,
    buttons: Vec<(Rectangle, usize)>,
}

/// The two sizes of its letters.
pub(super) fn sizes(scale: f32) -> (f32, f32) {
    ((TEXT_SIZE + 1.0) * scale, TEXT_SIZE * scale)
}

/// `text` cut so that it fits `room`, with an ellipsis where it was cut.
pub(super) fn cut(chrome: &Chrome, text: &str, size: f32, style: Style, room: f32) -> String {
    if chrome.width(text, size, style) <= room {
        return text.to_owned();
    }
    let mut short = text.to_owned();
    while short.pop().is_some() {
        let tried = format!("{}…", short.trim_end());
        if chrome.width(&tried, size, style) <= room {
            return tried;
        }
    }
    String::new()
}

impl NoteCard<'_> {
    /// The buttons that can be pressed, by their place among all.
    fn pressable(&self) -> impl Iterator<Item = usize> {
        let buttons = self.shown.buttons.iter().enumerate();
        buttons.filter_map(|(nth, button)| button.dimmed.is_none().then_some(nth))
    }

    /// How many stops Tab has in it.
    #[must_use]
    pub fn stops(&self) -> usize {
        usize::from(self.shown.field.is_some()).saturating_add(self.pressable().count())
    }

    /// Whether the keyboard is in the field.
    #[must_use]
    pub fn in_the_field(&self) -> bool {
        self.shown.field.is_some() && self.focus == 0
    }

    /// The button with the keyboard, by its place among all.
    fn on_button(&self) -> Option<usize> {
        let nth = self
            .focus
            .checked_sub(usize::from(self.shown.field.is_some()))?;
        self.pressable().nth(nth)
    }

    /// The button with the keyboard.
    #[must_use]
    pub fn button(&self) -> Option<Button> {
        self.on_button()
            .and_then(|nth| self.shown.buttons.get(nth))
            .map(|button| button.button)
    }

    /// Everything that is read, line by line, wrapped to `room`.
    fn reading(&self, chrome: &Chrome, room: f32, scale: f32) -> Vec<Read> {
        let (_, size) = sizes(scale);
        let mut lines = Vec::new();
        let words = |lines: &mut Vec<Read>, text: &str, indent: f32, faint: bool| {
            for (_, paragraph) in viewer_host::popup::paragraphs(text) {
                for line in wrap(chrome, paragraph, size, (room - indent).max(size)) {
                    lines.push(Read::Words(line, indent, faint));
                }
            }
        };
        if !self.shown.words.is_empty() {
            words(&mut lines, &self.shown.words, 0.0, false);
        }
        for state in &self.shown.states {
            words(&mut lines, state, 0.0, true);
        }
        for answer in &self.shown.thread {
            #[expect(
                clippy::cast_precision_loss,
                reason = "how deep an answer stands, which the box keeps to a few"
            )]
            let indent = STEP * scale * (answer.depth as f32 + 1.0).min(6.0);
            let who = if answer.who.is_empty() {
                "Answer"
            } else {
                &answer.who
            };
            lines.push(Read::Head(who.to_owned(), answer.when.clone(), indent));
            words(&mut lines, &answer.words, indent, false);
            for state in &answer.states {
                words(&mut lines, state, indent, true);
            }
        }
        if let Some(more) = self.shown.left_out() {
            words(&mut lines, &more, 0.0, true);
        }
        lines
    }

    /// The box laid out over a window of this size, `above` of it covered by the window's rows, beside
    /// what [`Shown::about`] names once it is moved by `edge`.
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a window's extent in pixels and a few dozen lines"
    )]
    fn laid(&self, chrome: &Chrome, on: Over) -> Laid {
        let scale = on.scale;
        let (big, size) = sizes(scale);
        let room = (
            on.edge.0,
            on.above,
            (on.width as f32 - on.edge.0).max(1.0),
            (on.height as f32 - on.above).max(1.0),
        );
        let wide = (WIDE * scale).min(room.2 - 2.0 * MARGIN * scale).max(1.0);
        let pad = PADDING * scale;
        let line = LINE * scale;
        let inner = (wide - 2.0 * pad).max(size);
        let head = !self.shown.who.is_empty() || !self.shown.when.is_empty();
        let label = self
            .shown
            .field
            .as_ref()
            .map_or_else(Vec::new, |field| wrap(chrome, &field.label, size, inner));
        // The buttons, in as many rows as they need.
        let mut rows = 1.0_f32;
        let mut across = 0.0_f32;
        let mut buttons = Vec::new();
        for (nth, button) in self.shown.buttons.iter().enumerate() {
            let tick = if button.on.is_some() {
                20.0 * scale
            } else {
                0.0
            };
            let needs =
                chrome.width(button.button.label(), big, Style::default()) + 2.0 * pad + tick;
            if across > 0.0 && across + needs > inner {
                rows += 1.0;
                across = 0.0;
            }
            buttons.push(((across, rows - 1.0, needs), nth));
            across += needs + 4.0 * scale;
        }
        let field_tall = self.shown.field.as_ref().map_or(0.0, |field| {
            let lines = if field.one_line { 1 } else { WRITTEN };
            lines as f32 * line + pad
        });
        let gap = 6.0 * scale;
        let fixed = 2.0 * pad
            + if head { line + gap } else { 0.0 }
            + if label.is_empty() {
                0.0
            } else {
                label.len() as f32 * line + field_tall + gap
            }
            + rows * (BUTTON * scale + gap);
        let lines = self.reading(chrome, inner, scale);
        let room_for = ((room.3 - 2.0 * MARGIN * scale - fixed) / line).max(0.0) as usize;
        let many = lines.len().min(MOST_READ).min(room_for);
        let from = self.from.min(lines.len().saturating_sub(many));
        let read_tall = many as f32 * line + if many > 0 { gap } else { 0.0 };
        let tall = fixed + read_tall;
        let (left, top, about_wide, about_tall) = self.shown.about;
        let (x, y) = beside(
            (left + on.edge.0, top + on.edge.1, about_wide, about_tall),
            (wide, tall),
            room,
            MARGIN * scale,
        );
        // An answer stands under what it answers; a note's own words where the note's words were.
        let answers = !self.shown.words.is_empty();
        let below_head = y + pad + if head { line + gap } else { 0.0 };
        let field_part = if label.is_empty() {
            0.0
        } else {
            label.len() as f32 * line + field_tall + gap
        };
        let (read_at, label_at) = if answers {
            (below_head, below_head + read_tall)
        } else {
            (below_head + field_part, below_head)
        };
        let field = self.shown.field.as_ref().map(|_| {
            let top = label_at + label.len() as f32 * line;
            (x + pad, top, inner, field_tall)
        });
        let (carets, written) =
            field.map_or_else(Default::default, |at| self.written(chrome, at, size, scale));
        let first = y + tall - pad - rows * (BUTTON * scale + gap) + gap;
        Laid {
            card: (x, y, wide, tall),
            lines,
            seen: (from, many),
            read_at,
            label,
            label_at,
            field,
            carets,
            written,
            buttons: buttons
                .into_iter()
                .map(|((across, row, wide), nth)| {
                    let top = first + row * (BUTTON * scale + gap);
                    ((x + pad + across, top, wide, BUTTON * scale), nth)
                })
                .collect(),
        }
    }

    /// The field's lines and the places of its caret, moved so that the caret is in sight.
    fn written(
        &self,
        chrome: &Chrome,
        (x, y, wide, tall): Rectangle,
        size: f32,
        scale: f32,
    ) -> (Vec<PopupCaret>, Vec<(Label, f32)>) {
        let text = self
            .shown
            .field
            .as_ref()
            .map_or("", |field| field.text.as_str());
        let pad = PADDING * scale / 2.0;
        let room = (wide - 2.0 * pad).max(size);
        let first = y + pad + size;
        let mut carets = plain_carets(chrome, text, (x + pad, first, room, f32::INFINITY), size);
        let step = size * 1.25;
        let stands = carets
            .iter()
            .min_by_key(|caret| caret.offset.abs_diff(self.caret))
            .map_or(first, |caret| caret.baseline);
        let last = y + tall - pad;
        let mut up = 0.0;
        while stands - up > last {
            up += step;
        }
        for caret in &mut carets {
            caret.baseline -= up;
        }
        let mut baseline = first - up;
        let mut lines = Vec::new();
        for (_, paragraph) in viewer_host::popup::paragraphs(text) {
            for line in wrap(chrome, paragraph, size, room) {
                if baseline >= first - 0.5 && baseline <= last {
                    lines.push((line, baseline));
                }
                baseline += step;
            }
        }
        (carets, lines)
    }

    /// Where the box lies.
    #[must_use]
    pub fn place(&self, chrome: &Chrome, on: Over) -> Rectangle {
        self.laid(chrome, on).card
    }

    /// Where a press at `at` lands.
    #[must_use]
    pub fn press(&self, at: (f32, f32), chrome: &Chrome, on: Over) -> NotePress {
        let laid = self.laid(chrome, on);
        if !within(laid.card, at) {
            return NotePress::Beside;
        }
        for (place, nth) in &laid.buttons {
            if within(*place, at)
                && let Some(button) = self.shown.buttons.get(*nth)
                && button.dimmed.is_none()
            {
                return NotePress::Button(button.button);
            }
        }
        if laid.field.is_some_and(|field| within(field, at)) {
            let middle = |caret: &PopupCaret| (at.1 - caret.baseline + caret.height * 0.4).abs();
            let line = laid
                .carets
                .iter()
                .min_by(|a, b| middle(a).total_cmp(&middle(b)))
                .map(|caret| caret.baseline);
            let near = laid
                .carets
                .iter()
                .filter(|caret| line.is_some_and(|line| caret.baseline.total_cmp(&line).is_eq()))
                .min_by(|a, b| (a.x - at.0).abs().total_cmp(&(b.x - at.0).abs()));
            return NotePress::Field(near.map_or(0, |caret| caret.offset));
        }
        NotePress::Nothing
    }

    /// Where the caret goes from its line to the one below, or above: nothing at the last.
    #[must_use]
    pub fn line(&self, down: bool, chrome: &Chrome, on: Over) -> Option<usize> {
        let laid = self.laid(chrome, on);
        let now = laid
            .carets
            .iter()
            .min_by_key(|caret| caret.offset.abs_diff(self.caret))?;
        let (x, baseline) = (now.x, now.baseline);
        let next = laid
            .carets
            .iter()
            .filter(|caret| {
                if down {
                    caret.baseline > baseline + 0.5
                } else {
                    caret.baseline < baseline - 0.5
                }
            })
            .map(|caret| caret.baseline)
            .min_by(|a, b| (a - baseline).abs().total_cmp(&(b - baseline).abs()))?;
        laid.carets
            .iter()
            .filter(|caret| (caret.baseline - next).abs() < 0.5)
            .min_by(|a, b| (a.x - x).abs().total_cmp(&(b.x - x).abs()))
            .map(|caret| caret.offset)
    }

    /// The first line that is seen once the reading part is scrolled by `lines`.
    #[must_use]
    pub fn scrolled(&self, by: isize, chrome: &Chrome, on: Over) -> usize {
        let laid = self.laid(chrome, on);
        let last = laid.lines.len().saturating_sub(laid.seen.1);
        laid.seen.0.saturating_add_signed(by).min(last)
    }

    /// The box, drawn.
    #[must_use]
    pub fn draw(&self, chrome: &Chrome, on: Over) -> DisplayList {
        let laid = self.laid(chrome, on);
        let scale = on.scale;
        let (big, size) = sizes(scale);
        let mut list = on.empty();
        paper(&mut list, laid.card, scale);
        let pad = PADDING * scale;
        let left = laid.card.0 + pad;
        let inner = laid.card.2 - 2.0 * pad;
        let line = LINE * scale;
        head(
            chrome,
            &mut list,
            (&self.shown.who, &self.shown.when),
            (left, laid.card.1 + pad + size, inner),
            size,
        );
        let mut baseline = laid.read_at + size;
        for read in laid.lines.iter().skip(laid.seen.0).take(laid.seen.1) {
            match read {
                Read::Head(who, when, indent) => head(
                    chrome,
                    &mut list,
                    (who, when),
                    (left + indent, baseline, inner - indent),
                    size,
                ),
                Read::Words(label, indent, faint) => {
                    let ink = if *faint { DIMMED } else { CARD_INK };
                    let at = (left + indent, baseline);
                    chrome.label(&mut list, label, at, size, Style::default(), ink);
                }
            }
            baseline += line;
        }
        // Where there is more than is seen, a bar at the right says how far one is.
        if laid.lines.len() > laid.seen.1 && laid.seen.1 > 0 {
            #[expect(clippy::cast_precision_loss, reason = "a few hundred lines")]
            let share = |lines: usize| lines as f32 / laid.lines.len() as f32;
            #[expect(clippy::cast_precision_loss, reason = "a few hundred lines")]
            let tall = laid.seen.1 as f32 * line;
            let bar = (
                laid.card.0 + laid.card.2 - 5.0 * scale,
                laid.read_at + tall * share(laid.seen.0),
                3.0 * scale,
                tall * share(laid.seen.1),
            );
            rectangle(&mut list, bar, DIMMED);
        }
        for (nth, label) in laid.label.iter().enumerate() {
            #[expect(clippy::cast_precision_loss, reason = "a line or two")]
            let at = (left, laid.label_at + size + nth as f32 * line);
            chrome.label(&mut list, label, at, size, Style::default(), CARD_INK);
        }
        if let Some(field) = laid.field {
            self.draw_field(chrome, &mut list, &laid, field, (size, scale));
        }
        let on_button = self.on_button();
        for (place, nth) in &laid.buttons {
            let Some(shown) = self.shown.buttons.get(*nth) else {
                continue;
            };
            draw_button(
                chrome,
                &mut list,
                *place,
                shown,
                on_button == Some(*nth),
                (big, scale),
            );
        }
        list
    }

    /// The field, its words and its caret.
    fn draw_field(
        &self,
        chrome: &Chrome,
        list: &mut DisplayList,
        laid: &Laid,
        (x, y, wide, tall): Rectangle,
        (size, scale): (f32, f32),
    ) {
        let edge = scale.max(1.0);
        let round = if self.in_the_field() {
            CARD_INK
        } else {
            DIMMED
        };
        rectangle(list, (x, y, wide, tall), round);
        let inside = (x + edge, y + edge, wide - 2.0 * edge, tall - 2.0 * edge);
        rectangle(list, inside, CARD_PAPER);
        for (label, baseline) in &laid.written {
            let at = (x + PADDING * scale / 2.0, *baseline);
            chrome.label(list, label, at, size, Style::default(), CARD_INK);
        }
        if self.in_the_field() {
            let caret = laid
                .carets
                .iter()
                .min_by_key(|caret| caret.offset.abs_diff(self.caret));
            let (at, baseline) = caret.map_or(
                (x + PADDING * scale / 2.0, y + PADDING * scale / 2.0 + size),
                |caret| (caret.x, caret.baseline),
            );
            rectangle(
                list,
                (at, baseline - size, 1.5 * edge, size * 1.25),
                CARD_INK,
            );
        }
    }

    /// The box for a screen reader: what it is, who wrote what, the states, and where the keyboard is.
    #[must_use]
    pub fn aloud(&self) -> Asked {
        let mut parts = Vec::new();
        for words in [&self.shown.who, &self.shown.when, &self.shown.words] {
            if !words.is_empty() {
                parts.push(Part::Words(words.clone()));
            }
        }
        parts.extend(self.shown.states.iter().cloned().map(Part::Status));
        let thread = self.shown.thread_text();
        if !thread.is_empty() {
            parts.push(Part::Words(thread));
        }
        if let Some(field) = &self.shown.field
            && self.in_the_field()
        {
            parts.push(Part::Entry {
                name: field.label.clone(),
                shows: field.text.clone(),
                password: false,
            });
        }
        let on = self.on_button();
        parts.extend(self.shown.buttons.iter().enumerate().map(|(nth, shown)| {
            let ticked = match shown.on {
                Some(true) => ", ticked",
                Some(false) => ", not ticked",
                None => "",
            };
            let why = shown
                .dimmed
                .map_or_else(String::new, |why| format!(", {why}"));
            Part::Row {
                words: format!("{}{ticked}{why}", shown.button.label()),
                chosen: on == Some(nth),
            }
        }));
        Asked {
            title: self.shown.name.clone(),
            parts,
        }
    }
}

/// The window a card is drawn over.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Over {
    /// The window's inside, in device pixels.
    pub width: u32,
    /// Its height.
    pub height: u32,
    /// The display's scale.
    pub scale: f32,
    /// Where the page begins in it: beside the panel and beneath the rows.
    pub edge: (f32, f32),
    /// How much of its top the rows lie over.
    pub above: f32,
}

impl Over {
    /// Nothing drawn over it yet.
    pub(super) fn empty(&self) -> DisplayList {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's extent in pixels, which is thousands"
        )]
        let size = Size::new(self.width as f32, self.height as f32);
        DisplayList::new(size)
    }
}

/// Paper with a line round it.
pub(super) fn paper(list: &mut DisplayList, (x, y, wide, tall): Rectangle, scale: f32) {
    let edge = scale.max(1.0);
    rectangle(
        list,
        (x - edge, y - edge, wide + 2.0 * edge, tall + 2.0 * edge),
        DIMMED,
    );
    rectangle(list, (x, y, wide, tall), CARD_PAPER);
}

/// Who, in bold, and when at the right.
fn head(
    chrome: &Chrome,
    list: &mut DisplayList,
    (who, when): (&str, &str),
    (x, baseline, room): (f32, f32, f32),
    size: f32,
) {
    let plain = Style::default();
    let bold = Style {
        bold: true,
        ..plain
    };
    let time = chrome.width(when, size, plain).min(room / 2.0);
    let name = cut(chrome, who, size, bold, (room - time - size).max(0.0));
    chrome.text(list, &name, (x, baseline), size, bold, CARD_INK);
    let when = cut(chrome, when, size, plain, room / 2.0);
    let at = x + room - chrome.width(&when, size, plain);
    chrome.text(list, &when, (at, baseline), size, plain, DIMMED);
}

/// One button: a tick has its square before its name.
fn draw_button(
    chrome: &Chrome,
    list: &mut DisplayList,
    (x, y, wide, tall): Rectangle,
    shown: &viewer_host::noting::ShownButton,
    chosen: bool,
    (size, scale): (f32, f32),
) {
    let edge = scale.max(1.0);
    rectangle(
        list,
        (x, y, wide, tall),
        if chosen { CARD_INK } else { EDGE },
    );
    let inside = (x + edge, y + edge, wide - 2.0 * edge, tall - 2.0 * edge);
    let paper = if chosen {
        RESTRICTION_CURSOR
    } else {
        CARD_PAPER
    };
    rectangle(list, inside, paper);
    let ink = if shown.dimmed.is_some() {
        DIMMED
    } else {
        CARD_INK
    };
    let mut left = x + PADDING * scale;
    if let Some(on) = shown.on {
        let square = 12.0 * scale;
        let top = y + (tall - square) / 2.0;
        rectangle(list, (left, top, square, square), ink);
        let hole = (
            left + edge,
            top + edge,
            square - 2.0 * edge,
            square - 2.0 * edge,
        );
        rectangle(list, hole, paper);
        if on {
            let third = 3.0 * edge;
            let mark = (
                left + third,
                top + third,
                square - 2.0 * third,
                square - 2.0 * third,
            );
            rectangle(list, mark, ink);
        }
        left += 20.0 * scale;
    }
    let baseline = y + tall / 2.0 + size * 0.35;
    chrome.text(
        list,
        shown.button.label(),
        (left, baseline),
        size,
        Style::default(),
        ink,
    );
}

/// How large one button of the bar at the marked words is, in logical pixels.
const SQUARE: f32 = 32.0;

/// The bar at the marked words, as it stands.
#[derive(Debug, Clone, Copy)]
pub struct MarkedButtons<'a> {
    /// Its commands, by their place in [`ENTRIES`].
    pub commands: &'a [usize],
    /// Where its corner is.
    pub at: (f32, f32),
    /// The one the pointer or the keyboard is on.
    pub chosen: Option<usize>,
}

impl MarkedButtons<'_> {
    /// How large the bar for `many` commands is.
    #[must_use]
    pub fn size(many: usize, scale: f32) -> (f32, f32) {
        #[expect(clippy::cast_precision_loss, reason = "half a dozen commands")]
        let wide = many as f32 * SQUARE;
        ((wide + 4.0) * scale, (SQUARE + 4.0) * scale)
    }

    /// Where button `nth` is.
    fn square(&self, nth: usize, scale: f32) -> Rectangle {
        #[expect(clippy::cast_precision_loss, reason = "half a dozen commands")]
        let across = nth as f32 * SQUARE + 2.0;
        (
            self.at.0 + across * scale,
            self.at.1 + 2.0 * scale,
            SQUARE * scale,
            SQUARE * scale,
        )
    }

    /// The button at `at`, by its place in the bar.
    #[must_use]
    pub fn button_at(&self, at: (f32, f32), scale: f32) -> Option<usize> {
        (0..self.commands.len()).find(|&nth| within(self.square(nth, scale), at))
    }

    /// The bar, with the name of the chosen command beside it where there is room.
    #[must_use]
    pub fn draw(&self, chrome: &Chrome, on: Over) -> DisplayList {
        let scale = on.scale;
        let mut list = on.empty();
        let (wide, tall) = Self::size(self.commands.len(), scale);
        paper(&mut list, (self.at.0, self.at.1, wide, tall), scale);
        for (nth, &command) in self.commands.iter().enumerate() {
            let square = self.square(nth, scale);
            if self.chosen == Some(nth) {
                rectangle(&mut list, square, RESTRICTION_CURSOR);
            }
            let side = PictureSize::Row.extent() * scale;
            let at = (
                square.0 + (square.2 - side) / 2.0,
                square.1 + (square.3 - side) / 2.0,
            );
            let name = ENTRIES.get(command).map_or("", |entry| entry.label);
            draw_picture_of(&mut list, name, at, scale, false, PictureSize::Row);
        }
        if let Some(name) = self.chosen.and_then(|nth| self.named(nth)) {
            self.draw_name(chrome, &mut list, &name, (wide, tall), on);
        }
        list
    }

    /// What the button at `nth` is called, with its key.
    fn named(&self, nth: usize) -> Option<String> {
        let entry = ENTRIES.get(*self.commands.get(nth)?)?;
        let key = entry
            .chord(crate::winit_input::SYSTEM)
            .map(viewer_host::command_search::chord_words);
        Some(key.map_or_else(
            || entry.label.to_owned(),
            |key| format!("{} ({key})", entry.label),
        ))
    }

    /// The words about a button, above the bar, or beneath it at the window's top.
    fn draw_name(
        &self,
        chrome: &Chrome,
        list: &mut DisplayList,
        name: &str,
        (_, tall): (f32, f32),
        on: Over,
    ) {
        let (scale, size) = (on.scale, sizes(on.scale).1);
        let pad = 6.0 * scale;
        let wide = chrome.width(name, size, Style::default()) + 2.0 * pad;
        let high = size + 2.0 * pad;
        let above = self.at.1 - high - 4.0 * scale;
        let y = if above > on.above {
            above
        } else {
            self.at.1 + tall + 4.0 * scale
        };
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's extent in pixels, which is thousands"
        )]
        let x = self.at.0.min(on.width as f32 - wide - pad).max(0.0);
        paper(list, (x, y, wide, high), scale);
        let at = (x + pad, y + pad + size * 0.85);
        chrome.text(list, name, at, size, Style::default(), CARD_INK);
    }

    /// The bar for a screen reader, while the keyboard is in it.
    #[must_use]
    pub fn aloud(&self) -> Asked {
        Asked {
            title: viewer_host::marked_bar::NAME.to_owned(),
            parts: (0..self.commands.len())
                .filter_map(|nth| {
                    Some(Part::Row {
                        words: self.named(nth)?,
                        chosen: self.chosen == Some(nth),
                    })
                })
                .collect(),
        }
    }
}
