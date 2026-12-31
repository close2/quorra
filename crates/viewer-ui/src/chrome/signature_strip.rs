//! The strip beside the page, who signed and what only looks signed, as the window that draws its own
//! controls draws it (ADRs 11102, 11106 and 11427).
//!
//! What stands in it, where and in which colours is [`viewer_host::signature_strip`]'s. Here are its look
//! in this window and which plate a point is on.

use std::sync::Arc;

use pdf_render::{
    BlendMode, Color, Command, DisplayList, FillRule, Paint, Path, PathCommand, Point, Stroke,
    Transform,
};
use viewer_accessibility::{Asked, Part};
use viewer_host::signature_strip::{self, NAME, Plate, Shown};

use super::commands::{Rectangle, within};
use super::noting::{Over, cut, paper, sizes};
use super::{
    BACKGROUND, CARD_INK, CARD_PAPER, Chrome, DIMMED, EDGE, RESTRICTION_CURSOR, Style, rectangle,
    wrap,
};

/// The room between a plate and the strip's edges, in logical pixels.
const ROUND: f32 = 4.0;

/// How large a plate's shape is, in logical pixels.
const SHAPE: f32 = 22.0;

/// How wide the words beside a plate that shows none are, in logical pixels.
const TIP: f32 = 260.0;

/// The strip as it stands in this window.
#[derive(Debug, Clone, Copy)]
pub struct SignatureStrip<'a> {
    /// What stands in it.
    pub shown: &'a Shown,
    /// Where it begins, in device pixels of the window.
    pub corner: (f32, f32),
    /// The plate the keyboard or the pointer is on.
    pub chosen: Option<usize>,
}

/// A path through `points`.
fn through(points: impl Iterator<Item = (f32, f32)>, closed: bool) -> Path {
    let mut path = Path::new();
    for (index, (x, y)) in points.enumerate() {
        let point = Point::new(x, y);
        path.push(if index == 0 {
            PathCommand::MoveTo(point)
        } else {
            PathCommand::LineTo(point)
        });
    }
    if closed {
        path.push(PathCommand::Close);
    }
    path
}

/// `path` drawn as a line.
fn stroked(list: &mut DisplayList, path: Path, stroke: Stroke, colour: Color) {
    list.push(Command::Stroke {
        path: Arc::new(path),
        transform: Transform::IDENTITY,
        stroke,
        paint: Paint::Solid(colour),
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    });
}

/// A colour of [`viewer_host::signature_strip::Tone`].
fn colour([r, g, b]: [u8; 3]) -> Color {
    let part = |value: u8| f32::from(value) / 255.0;
    Color {
        r: part(r),
        g: part(g),
        b: part(b),
        a: 1.0,
    }
}

impl SignatureStrip<'_> {
    /// Where `plate` is in the window.
    fn place(&self, plate: &Plate, scale: f32) -> Rectangle {
        (
            self.corner.0 + ROUND * scale,
            self.corner.1 + plate.top * scale,
            (self.shown.width - 2.0 * ROUND) * scale,
            plate.height * scale,
        )
    }

    /// The plate at `at`, by its place from the top.
    #[must_use]
    pub fn plate_at(&self, at: (f32, f32), scale: f32) -> Option<usize> {
        self.shown
            .plates
            .iter()
            .position(|plate| within(self.place(plate, scale), at))
    }

    /// Whether `at` is on the strip.
    #[must_use]
    pub fn is_under(&self, at: (f32, f32)) -> bool {
        at.0 >= self.corner.0 && at.1 >= self.corner.1
    }

    /// The strip, with the words of the chosen plate beside it where the strip itself shows none.
    #[must_use]
    pub fn draw(&self, chrome: &Chrome, on: Over) -> DisplayList {
        let scale = on.scale;
        let mut list = on.empty();
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's extent in pixels, which is thousands"
        )]
        let tall = on.height as f32 - self.corner.1;
        let wide = self.shown.width * scale;
        rectangle(
            &mut list,
            (self.corner.0, self.corner.1, wide, tall),
            BACKGROUND,
        );
        rectangle(
            &mut list,
            (self.corner.0, self.corner.1, scale.max(1.0), tall),
            EDGE,
        );
        for (nth, plate) in self.shown.plates.iter().enumerate() {
            self.plate(chrome, &mut list, plate, self.chosen == Some(nth), scale);
        }
        if !self.shown.wide
            && let Some(plate) = self.chosen.and_then(|nth| self.shown.plates.get(nth))
        {
            self.tip(chrome, &mut list, plate, on);
        }
        list
    }

    /// One plate.
    fn plate(
        &self,
        chrome: &Chrome,
        list: &mut DisplayList,
        plate: &Plate,
        chosen: bool,
        scale: f32,
    ) {
        let area = self.place(plate, scale);
        let (x, y, wide, tall) = area;
        rectangle(
            list,
            area,
            if chosen {
                RESTRICTION_CURSOR
            } else {
                CARD_PAPER
            },
        );
        let edge = scale.max(1.0);
        let dash = if plate.dashed {
            vec![4.0 * scale, 3.0 * scale]
        } else {
            Vec::new()
        };
        stroked(
            list,
            through(
                [(x, y), (x + wide, y), (x + wide, y + tall), (x, y + tall)].into_iter(),
                true,
            ),
            Stroke {
                width: if chosen { 2.0 * edge } else { edge },
                dash_array: dash,
                ..Stroke::default()
            },
            if chosen { CARD_INK } else { DIMMED },
        );
        // A flag has a pole at its left, which no plate has.
        if plate.of.is_a_flag() {
            rectangle(
                list,
                (x, y, 3.0 * scale, tall),
                colour(plate.tone.colour(false)),
            );
        }
        let side = SHAPE * scale;
        let left = if self.shown.wide {
            x + 6.0 * scale
        } else {
            x + (wide - side) / 2.0
        };
        let top = y + (tall - side) / 2.0;
        for line in plate.shape.lines() {
            let points = line
                .points
                .iter()
                .map(|(x, y)| (x.mul_add(side, left), y.mul_add(side, top)));
            stroked(
                list,
                through(points, line.closed),
                Stroke {
                    width: side * 0.09,
                    ..Stroke::default()
                },
                colour(plate.tone.colour(false)),
            );
        }
        if !self.shown.wide {
            return;
        }
        let letters = sizes(scale).1;
        let line = letters * 1.25;
        let from = left + side + 7.0 * scale;
        let room = (x + wide - 5.0 * scale - from).max(letters);
        let plain = Style::default();
        let bold = Style {
            bold: true,
            ..plain
        };
        let under = two_lines(chrome, &plate.under, letters, room);
        #[expect(clippy::cast_precision_loss, reason = "three lines at most")]
        let lines = under.len() as f32 + 1.0;
        let mut baseline = y + (tall - lines * line) / 2.0 + letters;
        let heading = cut(chrome, &plate.heading, letters, bold, room);
        chrome.text(list, &heading, (from, baseline), letters, bold, CARD_INK);
        for words in under {
            baseline += line;
            chrome.text(list, &words, (from, baseline), letters, plain, CARD_INK);
        }
    }

    /// The sentences of `plate` at its left, over the page.
    fn tip(&self, chrome: &Chrome, list: &mut DisplayList, plate: &Plate, on: Over) {
        let scale = on.scale;
        let letters = sizes(scale).1;
        let pad = 6.0 * scale;
        let room = (TIP * scale).min(self.corner.0 - 4.0 * pad);
        if room < letters {
            return;
        }
        let lines = wrap(chrome, &plate.sentence, letters, room);
        let line = letters * 1.35;
        #[expect(clippy::cast_precision_loss, reason = "a few lines of words")]
        let tall = lines.len() as f32 * line + 2.0 * pad;
        let x = self.corner.0 - room - 3.0 * pad;
        let y = self.place(plate, scale).1;
        paper(list, (x, y, room + 2.0 * pad, tall), scale);
        let mut baseline = y + pad + letters;
        for words in &lines {
            chrome.label(
                list,
                words,
                (x + pad, baseline),
                letters,
                Style::default(),
                CARD_INK,
            );
            baseline += line;
        }
    }

    /// The strip for a screen reader, while the keyboard is in it: its plates as whole sentences.
    #[must_use]
    pub fn aloud(&self) -> Asked {
        Asked {
            title: NAME.to_owned(),
            parts: self
                .shown
                .plates
                .iter()
                .enumerate()
                .map(|(nth, plate)| Part::Row {
                    words: plate.sentence.clone(),
                    chosen: self.chosen == Some(nth),
                })
                .collect(),
        }
    }
}

/// `text` on two lines at most, the second one cut where there is more.
fn two_lines(chrome: &Chrome, text: &str, size: f32, room: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(last)
                if chrome.width(&format!("{last} {word}"), size, Style::default()) <= room =>
            {
                last.push(' ');
                last.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }
    if lines.len() > 2 {
        let rest = lines.split_off(1).join(" ");
        lines.push(rest);
    }
    lines
        .iter()
        .map(|line| cut(chrome, line, size, Style::default(), room))
        .collect()
}

/// What the signature layer draws over the page: the shade while a card is up, then the frames and
/// leaders. `page` is where the page's area is in the window; `None` where there is nothing to draw.
#[must_use]
pub fn over_the_page(
    over: &signature_strip::Over,
    page: Rectangle,
    on: Over,
) -> Option<DisplayList> {
    if over.strokes.is_empty() && over.shade.is_none() {
        return None;
    }
    let mut list = on.empty();
    let (left, top, wide, tall) = page;
    let moved = |(x, y): (f32, f32)| (x + left, y + top);
    if let Some((dark, light)) = over.shade {
        let mut path = through(
            [(0.0, 0.0), (wide, 0.0), (wide, tall), (0.0, tall)]
                .into_iter()
                .map(moved),
            true,
        );
        if let Some(light) = light {
            let corners = light
                .as_chunks::<2>()
                .0
                .iter()
                .map(|[x, y]| moved((*x, *y)));
            for command in through(corners, true).commands() {
                path.push(*command);
            }
        }
        list.push(Command::Fill {
            path: Arc::new(path),
            transform: Transform::IDENTITY,
            fill_rule: FillRule::EvenOdd,
            paint: Paint::Solid(Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: f32::from(dark) / 255.0,
            }),
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        });
    }
    for stroke in &over.strokes {
        stroked(
            &mut list,
            through(stroke.points.iter().copied().map(moved), stroke.closed),
            Stroke {
                width: stroke.width,
                dash_array: if stroke.dashed {
                    vec![stroke.dash, stroke.dash]
                } else {
                    Vec::new()
                },
                ..Stroke::default()
            },
            colour(stroke.colour),
        );
    }
    Some(list)
}
