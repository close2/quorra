//! XFA 3.3's rich text laid out: a `draw`'s or a field's `exData` of `text/html` (page 708) set
//! into lines of runs, each in the font its markup computes.
//!
//! Pages 43 and 45 make the markup's formatting take precedence over the containing element's
//! `font` and `para`, and chapter 27 (the Rich Text Reference, page 1187) is the subset it is read
//! by, which [`crate::rich_text`] holds. This module carries out what that subset states for a
//! run's typeface, size, weight, posture and colour, and for a paragraph's alignment, margins,
//! first-line indent, line height and the space between paragraphs; it breaks a paragraph's lines
//! with [`super::text`]'s one algorithm, measuring each run in its own font. Each run carries its
//! underline and line through (page 1208), which the host draws (ADR 7845). What the subset
//! admits and this module does not set is declined by name rather than drawn as plain text: a
//! raised or lowered run, spaced, scaled or stretched glyphs, pair kerning, a tab, a list, a
//! justified rich line and a property chapter 27 names that the reader does not carry out
//! (ADR 7798).

use super::text;
use super::{Decoration, LineMetrics, TextMetrics, TextRun};
use crate::rich_text::markup::{self, Embed, ListIndent, Piece, ReadPast, RichText};
use crate::rich_text::style::{
    Align, Block as Formatting, Character, Kerning, Linear, NORMAL_STRETCH, PAIR_KERNING, Spacing,
    VerticalAlign,
};
use crate::template::{Font, HAlign, Para, VAlign};

/// Rich text read for the layout: its paragraphs, and what it states that is not set here.
pub(super) struct Read {
    rich: RichText,
    /// The constructions declined, by what each says.
    pub(super) declined: Vec<&'static str>,
}

/// `written` read as rich text over the object's `font` (pages 43 and 45: the font the markup
/// does not override is the containing element's), each embedded object replaced by the text
/// `embedded` resolves it to, in the span's style (page 1222), or by nothing where `embedded`
/// names why it is not resolved. `Err` names why nothing of it is laid out.
pub(super) fn read(
    written: &str,
    font: &Font,
    embedded: &mut dyn FnMut(&Embed) -> Result<String, &'static str>,
) -> Result<Read, &'static str> {
    let root = Character {
        families: vec![font.typeface.clone()],
        // Chapter 27's sizes are points (page 1200); XFA's `size` is too (page 743).
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a font size in points is far inside f32's range and precision"
        )]
        size: Linear::points(font.size as f32),
        weight: if font.bold { 700 } else { 400 },
        italic: font.italic,
        colour: Some(font.colour.map(|channel| f32::from(channel) / 255.0)),
        ..Character::root()
    };
    let (rich, read_past) = markup::parse_noting(written, None, root);
    // Pages 217 and 220: rich text is markup with one outer element; what is not well formed is
    // not laid out as though it were plain characters, which would show its tags.
    let Some(mut rich) = rich.filter(|_| !read_past.contains(&ReadPast::Malformed)) else {
        return Err(
            "holds rich text (exData, page 708) that is not well-formed XHTML, which this layout \
             does not set",
        );
    };
    let mut declined = Vec::new();
    if read_past.contains(&ReadPast::AttributeUnusable) {
        declined.push(
            "holds rich text an attribute of which does not read as its grammar's value (chapter \
             27), which this layout does not set as absent",
        );
    }
    // Page 1222: "the referenced data is inserted at the point where the external reference
    // appears", and page 221 formats it by its picture clauses, which `embedded` does.
    for paragraph in &mut rich.paragraphs {
        let pieces = std::mem::take(&mut paragraph.pieces);
        for piece in pieces {
            match piece {
                Piece::Embed(embed) => match embedded(&embed) {
                    Ok(text) if text.is_empty() => {}
                    Ok(text) => paragraph.pieces.push(Piece::Text(text, embed.style)),
                    Err(what) => declined.push(what),
                },
                other => paragraph.pieces.push(other),
            }
        }
    }
    // Pair kerning is declined by its own name where a run states it, below, and each embedded
    // object by its own resolution, above.
    if rich
        .unapplied
        .0
        .iter()
        .any(|noted| *noted != PAIR_KERNING && !noted.contains("xfa:embed"))
    {
        declined.push(
            "states a rich text property chapter 27 names (page 1187) that this reader does not \
             carry out",
        );
    }
    for paragraph in &rich.paragraphs {
        if paragraph.tag.is_some() || paragraph.list != ListIndent::None {
            declined.push("holds a rich text list (page 1209), which this layout does not set yet");
        }
        if paragraph.block.tab_interval.is_some() || !paragraph.block.tab_stops.is_empty() {
            declined
                .push("states rich text tab stops (page 1205), which this layout does not set yet");
        }
        if matches!(
            paragraph.block.align,
            Some(Align::Justify | Align::JustifyAll)
        ) {
            declined.push("justifies rich text (page 1190), which this layout does not spread yet");
        }
        for piece in &paragraph.pieces {
            match piece {
                Piece::Text(_, character) => declined.extend(unset(character)),
                Piece::Tab(_) => declined.push(
                    "holds a rich text tab (page 1205), whose stops this layout does not set yet",
                ),
                Piece::Break | Piece::Embed(_) => {}
            }
        }
    }
    if rich.body.tab_interval.is_some() || !rich.body.tab_stops.is_empty() {
        declined.push("states rich text tab stops (page 1205), which this layout does not set yet");
    }
    if rich.body.margins[0] != Linear::default() || rich.body.margins[2] != Linear::default() {
        declined.push(
            "states a margin above or below the rich text's body (page 1195), which this layout \
             does not set yet",
        );
    }
    if matches!(rich.body.align, Some(Align::Justify | Align::JustifyAll)) {
        declined.push("justifies rich text (page 1190), which this layout does not spread yet");
    }
    declined.sort_unstable();
    declined.dedup();
    Ok(Read { rich, declined })
}

/// What `character` states that this module does not set, each by name.
fn unset(character: &Character) -> Vec<&'static str> {
    let mut unset = Vec::new();
    if character.rise != Linear::default() {
        unset.push(
            "raises or lowers rich text (vertical-align, sub or sup, page 1197), which this \
             layout does not set yet",
        );
    }
    let spaced = character.letter_spacing != Spacing::Length(Linear::default());
    #[expect(
        clippy::float_cmp,
        reason = "a scale the markup does not state is exactly 1, the value `Character::root` holds"
    )]
    let scaled = character.horizontal_scale != 1.0 || character.vertical_scale != 1.0;
    if spaced || scaled || character.stretch != NORMAL_STRETCH {
        unset.push(
            "spaces, scales or stretches rich text's glyphs (pages 1200 and 1204), which this \
             layout does not set yet",
        );
    }
    if character.kerning != Kerning::None {
        unset.push("kerns rich text by its pairs (page 1203), which this layout does not set yet");
    }
    if character.tab_count > 0 {
        unset.push("holds a rich text tab (page 1205), whose stops this layout does not set yet");
    }
    unset
}

/// The font a run is set in: its character properties as XFA's `font` states the same facts
/// (page 743), the family list's first name its typeface — the host decides which face stands
/// for it, as it does for a `font`'s `typeface` (page 58).
fn font_of(character: &Character, root: &Font) -> Font {
    // not a repair: the markup states no family, so the containing element's typeface stands
    //   (page 45: the markup overrides only what it states).
    let typeface = character
        .families
        .first()
        .cloned()
        .unwrap_or_else(|| root.typeface.clone());
    let size = f64::from(character.size.at(points(root.size)));
    Font {
        typeface,
        size,
        bold: character.bold(),
        italic: character.italic,
        colour: character
            .colour
            // not a repair: the markup states no colour, so the containing element's stands.
            .map_or(root.colour, |colour| colour.map(channel)),
    }
}

/// A colour channel from 0 to 1 as XFA's 0 to 255 (page 698).
fn channel(value: f32) -> u8 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to 0..=255 and rounded first"
    )]
    // not a repair: chapter 27's colours are 0 to 255 (page 1200), so a channel is never outside
    //   the range the clamp holds it to; the clamp only keeps the cast exact.
    let byte = (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    byte
}

/// A font size as chapter 27's quantities take it.
fn points(size: f64) -> f32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a font size in points is far inside f32's range and precision"
    )]
    let points = size as f32;
    points
}

/// One run of a line: characters in one font.
struct Segment {
    text: String,
    font: Font,
    advance: f64,
    decoration: Decoration,
}

/// One line of rich text, measured.
struct Line {
    segments: Vec<Segment>,
    /// Its paragraph's index.
    paragraph: usize,
    /// Its advance, trailing white space included.
    advance: f64,
    /// How far its last unit reaches, which alignment places (page 59).
    reach: f64,
    /// Its tallest run's reach above and below the baseline.
    metrics: LineMetrics,
    /// Its height: the greater of its runs' and its paragraph's line height (page 61).
    height: f64,
    /// The space above it, between its paragraph and the one before (page 61).
    above: f64,
    /// Where it starts and ends, from the region's left and right edges.
    left: f64,
    right: f64,
    /// Its alignment.
    align: HAlign,
}

/// Rich text measured: its lines and the size it fills.
pub(super) struct Block {
    lines: Vec<Line>,
    pub(super) width: f64,
    pub(super) height: f64,
    /// `text-valign`, where the markup's body states one.
    v_align: Option<VAlign>,
}

/// One paragraph's formatting resolved against the containing element's `para` (pages 43, 45
/// and 58–61, ADR 7798).
struct Resolved {
    align: HAlign,
    left: f64,
    right: f64,
    indent: f64,
    line_height: Option<f64>,
    above: f64,
    below: f64,
}

/// A paragraph's formatting: the markup's where it states it, the `para`'s otherwise. A CSS
/// margin is the paragraph's own box inside the body's, so the body's margins, the paragraph's
/// and the `para`'s add (ADR 7798).
fn resolve(formatting: &Formatting, body: &Formatting, para: &Para, size: f64) -> Resolved {
    let at = |linear: Linear| f64::from(linear.at(points(size)));
    let align = match formatting.align.or(body.align) {
        Some(Align::Left) => HAlign::Left,
        Some(Align::Centre) => HAlign::Center,
        Some(Align::Right) => HAlign::Right,
        Some(Align::Justify) => HAlign::Justify,
        Some(Align::JustifyAll) => HAlign::JustifyAll,
        None => para.h_align,
    };
    let [top, right, bottom, left] = formatting.margins.map(at);
    let [_, body_right, _, body_left] = body.margins.map(at);
    let stated = |linear: Linear| (linear != Linear::default()).then(|| at(linear));
    Resolved {
        align,
        left: para.margin_left + body_left + left,
        right: para.margin_right + body_right + right,
        // not a repair: a paragraph that states no `text-indent` keeps the `para`'s (page 45).
        indent: stated(formatting.indent).unwrap_or(para.text_indent),
        line_height: formatting
            .line_height
            .or(body.line_height)
            .map(at)
            .or(para.line_height),
        above: if top > 0.0 { top } else { para.space_above },
        below: if bottom > 0.0 {
            bottom
        } else {
            para.space_below
        },
    }
}

/// `read` measured: each paragraph's records broken into lines no wider than `limit` less the
/// paragraph's margins, where there is a limit (pages 56 and 58). `unread_breaks` is set where a
/// broken record holds a character whose own UAX #14 opportunities are not taken.
pub(super) fn measure(
    read: &Read,
    metrics: &dyn TextMetrics,
    font: &Font,
    para: &Para,
    limit: Option<f64>,
    unread_breaks: &mut bool,
) -> Block {
    let rich = &read.rich;
    let mut lines: Vec<Line> = Vec::new();
    let mut previous_below: Option<f64> = None;
    for (index, paragraph) in rich.paragraphs.iter().enumerate() {
        let strut = font_of(&paragraph.strut, font);
        let resolved = resolve(&paragraph.block, &rich.body, para, strut.size);
        // Page 61: between lines of different paragraphs the greater of the one's space below
        // and the other's above; nothing above the first.
        let mut above = previous_below.map_or(0.0, |below| below.max(resolved.above));
        previous_below = Some(resolved.below);
        let room = limit.map(|limit| limit - resolved.left - resolved.right);
        let mut first = true;
        for record in records(&paragraph.pieces, font) {
            let advance = |start: usize, end: usize| record.advance(metrics, start, end);
            let indent = if first { resolved.indent } else { 0.0 };
            let broken = match room {
                Some(room) => text::break_measured(&record.text, room - indent, room, &advance),
                None => vec![(0, record.text.len())],
            };
            *unread_breaks |= broken.len() > 1 && text::unread_break_class(&record.text).is_some();
            for (start, end) in broken {
                let indent = if first { resolved.indent } else { 0.0 };
                first = false;
                let units_end = record.text.get(start..end).map_or(end, |line| {
                    start.saturating_add(line.trim_end_matches(text::breaks_after).len())
                });
                // The white space a line ends in is not drawn, so it carries no decoration
                // (CSS 2.1 section 16.6.1 removes it, and with it the underline beneath it).
                let segments = record.segments(metrics, start, units_end);
                let line_metrics = segments
                    .iter()
                    .map(|segment| metrics.line(&segment.font))
                    // not a repair: a line holding no characters is as tall as its paragraph's
                    //   own font, chapter 27's strut.
                    .reduce(|a, b| LineMetrics {
                        ascent: a.ascent.max(b.ascent),
                        descent: a.descent.max(b.descent),
                    })
                    .unwrap_or_else(|| metrics.line(&strut));
                // Page 61: the greater of the font's line height and the stated one.
                let height = resolved
                    .line_height
                    .map_or(line_metrics.height(), |stated| {
                        stated.max(line_metrics.height())
                    });
                lines.push(Line {
                    segments,
                    paragraph: index,
                    advance: advance(start, end),
                    reach: advance(start, units_end),
                    metrics: line_metrics,
                    height,
                    above,
                    left: resolved.left + indent,
                    right: resolved.right,
                    align: resolved.align,
                });
                above = 0.0;
            }
        }
    }
    let width = lines
        .iter()
        .map(|line| line.advance + line.left + line.right)
        .fold(0.0, f64::max);
    let height = lines.iter().map(|line| line.height + line.above).sum();
    let v_align = rich.body.valign.map(|valign| match valign {
        VerticalAlign::Top => VAlign::Top,
        VerticalAlign::Middle => VAlign::Middle,
        VerticalAlign::Bottom => VAlign::Bottom,
    });
    Block {
        lines,
        width,
        height,
        v_align,
    }
}

impl Block {
    /// The block set in `region` (pages 58–61): `text-valign`, or the `para`'s `vAlign`, places
    /// it in the region's height; each line lies between its paragraph's margins and is placed
    /// there by its alignment, each run at the advance of the runs before it, on the line's
    /// baseline — its tallest font's descent above the bottom of its height (ADR 7581).
    pub(super) fn set(self, region: super::Rect, para: &Para) -> Vec<(TextRun, usize)> {
        // not a repair: a body that states no `text-valign` leaves the `para`'s (page 45).
        let mut y = match self.v_align.unwrap_or(para.v_align) {
            VAlign::Top => region.y,
            VAlign::Middle => region.y + (region.h - self.height) / 2.0,
            VAlign::Bottom => region.bottom() - self.height,
        };
        let mut runs = Vec::new();
        for line in self.lines {
            y += line.above;
            let baseline = y + line.height - line.metrics.descent;
            y += line.height;
            let left = region.x + line.left;
            let right = region.right() - line.right;
            let mut x = match line.align {
                HAlign::Right => right - line.reach,
                HAlign::Center => left + (right - left - line.reach) / 2.0,
                // A justified rich line is declined by name when it is read, and set at the left.
                HAlign::Left | HAlign::Justify | HAlign::JustifyAll | HAlign::Radix => left,
            };
            for segment in line.segments {
                let advance = segment.advance;
                runs.push((
                    TextRun {
                        text: segment.text,
                        font: segment.font,
                        x,
                        baseline,
                        advance,
                        decoration: segment.decoration,
                    },
                    line.paragraph,
                ));
                x += advance;
            }
        }
        runs
    }
}

/// One record of a paragraph — the characters between two `br`s (page 56: a record ends at a
/// line break) — and the font of each byte range of it.
struct Record {
    text: String,
    spans: Vec<Span>,
}

/// One byte range of a record set in one font, with the lines its markup draws with it.
struct Span {
    from: usize,
    to: usize,
    font: Font,
    decoration: Decoration,
}

impl Record {
    /// The advance of the bytes `start..end`, each span measured in its own font.
    fn advance(&self, metrics: &dyn TextMetrics, start: usize, end: usize) -> f64 {
        self.spans
            .iter()
            .filter_map(|span| {
                let part = self.text.get(span.from.max(start)..span.to.min(end))?;
                Some(metrics.advance(&span.font, part))
            })
            .sum()
    }

    /// The bytes `start..end` as runs, one for each span they cross.
    fn segments(&self, metrics: &dyn TextMetrics, start: usize, end: usize) -> Vec<Segment> {
        self.spans
            .iter()
            .filter_map(|span| {
                let part = self.text.get(span.from.max(start)..span.to.min(end))?;
                (!part.is_empty()).then(|| Segment {
                    text: part.to_owned(),
                    font: span.font.clone(),
                    advance: metrics.advance(&span.font, part),
                    decoration: span.decoration,
                })
            })
            .collect()
    }
}

/// A paragraph's pieces cut into records at each line break, its runs' fonts computed.
fn records(pieces: &[Piece], root: &Font) -> Vec<Record> {
    let mut records = vec![Record {
        text: String::new(),
        spans: Vec::new(),
    }];
    for piece in pieces {
        match piece {
            Piece::Text(characters, character) => {
                if let Some(record) = records.last_mut() {
                    let from = record.text.len();
                    record.text.push_str(characters);
                    record.spans.push(Span {
                        from,
                        to: record.text.len(),
                        font: font_of(character, root),
                        // Page 1208: the decoration is the span's own, drawn by the host in the
                        // run's colour.
                        decoration: Decoration {
                            underline: character.underline,
                            line_through: character.line_through,
                        },
                    });
                }
            }
            Piece::Break => records.push(Record {
                text: String::new(),
                spans: Vec::new(),
            }),
            // A tab is declined by name when the text is read, and an embedded object is
            // replaced by its text there.
            Piece::Tab(_) | Piece::Embed(_) => {}
        }
    }
    records
}
