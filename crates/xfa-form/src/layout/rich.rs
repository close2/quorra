//! XFA 3.3's rich text laid out: a `draw`'s or a field's `exData` of `text/html` (page 708) set
//! into lines of runs, each in the font its markup computes.
//!
//! Pages 43 and 45 make the markup's formatting take precedence over the containing element's
//! `font` and `para`, and chapter 27 (the Rich Text Reference, page 1187) is the subset it is read
//! by, which [`crate::rich_text`] holds. This module carries out what that subset states for a
//! run's typeface, size, weight, posture and colour, and for a paragraph's alignment, margins,
//! first-line indent, line height and the space between paragraphs; it breaks a paragraph's lines
//! with [`super::text`]'s one algorithm, measuring each run in its own font. Each run carries its
//! underline and line through (page 1208), which the host draws (ADR 7845), and advances each
//! tab to its stop, filling the room it crosses with the stop's leader (pages 61–65 and 1205–1208,
//! ADR 7869), a rule leader as a run that carries its rule (ADR 7941), and a raised or lowered
//! run on its own baseline (page 1199, ADR 8133). A justified paragraph's lines are spread by
//! blank regions as page 59 spreads plain text's, and a list's paragraphs are indented and its
//! items tagged as *List Layout* places them (page 1218, ADR 8278). What the subset admits and this
//! module does not set is declined by name rather than drawn as plain text: spaced, scaled or
//! stretched glyphs, pair kerning and a property chapter 27 names that the reader does not carry
//! out (ADR 7798).

use std::borrow::Cow;

use super::tabs::{self, Stops};
use super::text;
use super::{Decoration, LeaderRule, LineMetrics, PageLeader, TextMetrics, TextRun};
use crate::rich_text::markup::{self, Embed, ListIndent, Piece, ReadPast, RichText};
use crate::rich_text::style::{
    Align, Block as Formatting, Character, Kerning, LEADER_TO_PAGE, Leader, LeaderPattern, Linear,
    NORMAL_STRETCH, PAIR_KERNING, Spacing, TabStop, VerticalAlign,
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
    // object by its own resolution, above; a leader aligned to the page is placed (ADR 8013).
    if rich.unapplied.0.iter().any(|noted| {
        *noted != PAIR_KERNING && !noted.contains("xfa:embed") && !noted.ends_with(LEADER_TO_PAGE)
    }) {
        declined.push(
            "states a rich text property chapter 27 names (page 1187) that this reader does not \
             carry out",
        );
    }
    for paragraph in &rich.paragraphs {
        for piece in &paragraph.pieces {
            if let Piece::Text(_, character) = piece {
                declined.extend(unset(character));
            }
        }
    }
    if rich.body.margins[0] != Linear::default() || rich.body.margins[2] != Linear::default() {
        declined.push(
            "states a margin above or below the rich text's body (page 1195), which this layout \
             does not set yet",
        );
    }
    declined.sort_unstable();
    declined.dedup();
    Ok(Read { rich, declined })
}

/// What `character` states that this module does not set, each by name.
fn unset(character: &Character) -> Vec<&'static str> {
    let mut unset = Vec::new();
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

/// One run of a line: characters in one font, `x` past where the line starts.
struct Segment {
    text: String,
    font: Font,
    x: f64,
    advance: f64,
    decoration: Decoration,
    /// The rule a leader draws across this segment, which is then the leader's room and holds no
    /// text.
    rule: Option<LeaderRule>,
    /// The leader aligned to the page whose room this segment is, which then holds no text.
    page: Option<PageLeader>,
    /// How far its baseline lies above the line's: chapter 27's *Baseline Adjustment* (page
    /// 1199), zero for a leader, which page 63 sets on the line's own baseline.
    rise: f64,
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
    /// Its text layout units, where its alignment spreads it (page 59); empty otherwise.
    units: Vec<Unit>,
    /// Whether it is its paragraph's last line holding text, which `justify` does not spread
    /// (pages 60 and 1190).
    last: bool,
    /// The item tag it carries, its `x` from the region's left edge (page 1218).
    tag: Option<Segment>,
}

/// One text layout unit of a line that may be spread (page 59): its runs, each at its offset from
/// where the unit starts; its advance; and how many breaking white-space characters follow it
/// before the next unit, each of which a spread line replaces by one blank region.
struct Unit {
    segments: Vec<Segment>,
    advance: f64,
    blanks: f64,
}

/// *List Layout*'s single list indent, "the additional amount that a list indents its content
/// over its left margin and the accumulated list indents of its list element ancestry": 0.5 in,
/// in points (page 1218).
const SINGLE_LIST_INDENT: f64 = 36.0;

/// *List Layout*'s tag gap, "the width of the space between the right-most edge of the list item
/// tag and the start of the list content": 6 pt (page 1218).
const TAG_GAP: f64 = 6.0;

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
/// paragraph's margins, where there is a limit (pages 56 and 58), a record that holds a tab laid
/// out stop by stop ([`tabbed`]). `radix` is the character a decimal stop aligns. `unread_breaks`
/// is set where a broken record holds a character whose UAX #14 class is not read.
pub(super) fn measure(
    read: &Read,
    metrics: &dyn TextMetrics,
    font: &Font,
    para: &Para,
    limit: Option<f64>,
    radix: char,
    unread_breaks: &mut bool,
) -> Block {
    let rich = &read.rich;
    let mut lines: Vec<Line> = Vec::new();
    let mut previous_below: Option<f64> = None;
    for (index, paragraph) in rich.paragraphs.iter().enumerate() {
        let strut = font_of(&paragraph.strut, font);
        let mut resolved = resolve(&paragraph.block, &rich.body, para, strut.size);
        let mut tag = listed(paragraph, &mut resolved, font, metrics);
        let paragraph_start = lines.len();
        // Page 45: the markup's stops and interval where it states them, the `para`'s otherwise
        // (pages 61 and 1206 make them the container-level counterparts).
        let stated: &[TabStop] = if paragraph.block.tab_stops.is_empty() {
            &para.tab_stops
        } else {
            &paragraph.block.tab_stops
        };
        let interval = paragraph.block.tab_interval.or(para.tab_default);
        let stops = Stops::new(stated, interval, points(strut.size));
        // Page 61: between lines of different paragraphs the greater of the one's space below
        // and the other's above; nothing above the first.
        let mut above = previous_below.map_or(0.0, |below| below.max(resolved.above));
        previous_below = Some(resolved.below);
        let room = limit.map(|limit| limit - resolved.left - resolved.right);
        let mut first = true;
        for record in records(&paragraph.pieces, font) {
            let indent = if first { resolved.indent } else { 0.0 };
            let built = if record.tabs.is_empty() {
                let built = untabbed(&record, metrics, room, indent, resolved.align);
                *unread_breaks |=
                    built.len() > 1 && text::unread_break_class(&record.text).is_some();
                built
            } else {
                let laid = tabbed(&record, metrics, &stops, room, indent, radix, &strut);
                *unread_breaks |=
                    laid.len() > 1 && text::unread_break_class(&record.text).is_some();
                laid
            };
            first = false;
            for line in built {
                // The tag sits on its item's first line, which is as tall as it needs.
                let tag = tag.take();
                let line_metrics = line
                    .segments
                    .iter()
                    .chain(tag.as_ref())
                    .map(|segment| {
                        // Page 1191 derives a line's spacing "from the tallest object on any
                        // given line"; a raised run reaches as far above the baseline as it is
                        // raised, and a lowered one as far below (ADR 8133).
                        let own = metrics.line(&segment.font);
                        LineMetrics {
                            ascent: own.ascent + segment.rise,
                            descent: own.descent - segment.rise,
                        }
                    })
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
                    segments: line.segments,
                    paragraph: index,
                    advance: line.advance,
                    reach: line.reach,
                    metrics: line_metrics,
                    height,
                    above,
                    left: resolved.left + line.indent,
                    right: resolved.right,
                    align: line.align,
                    units: line.units,
                    last: false,
                    tag,
                });
                above = 0.0;
            }
        }
        // not a repair: `paragraph_start` is this paragraph's first line, at most `lines.len()`.
        mark_last(lines.get_mut(paragraph_start..).unwrap_or_default());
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

/// `paragraph`'s place in a list (page 1218): its `resolved` left edge moved by its list indent —
/// "List content then starts at a position calculated as the sum of the left margin plus the list
/// indent" — and its item tag, in the item's own style, right aligned the tag gap short of where
/// the content starts, its `x` from the region's left edge. `list-style-type:none` tags an item
/// with nothing (page 1213), which is no run.
fn listed(
    paragraph: &markup::Paragraph,
    resolved: &mut Resolved,
    root: &Font,
    metrics: &dyn TextMetrics,
) -> Option<Segment> {
    let mut tag = paragraph
        .tag
        .as_ref()
        .filter(|tag| !tag.text.is_empty())
        .map(|tag| {
            let font = font_of(&tag.style, root);
            Segment {
                advance: metrics.advance(&font, &tag.text),
                text: tag.text.clone(),
                font,
                x: 0.0,
                decoration: Decoration::default(),
                rule: None,
                page: None,
                rise: 0.0,
            }
        });
    resolved.left += match paragraph.list {
        ListIndent::None => 0.0,
        ListIndent::Levels(levels) => f64::from(levels) * SINGLE_LIST_INDENT,
        // Page 1217: an item outside any list has "minimal list indent", the room its tag and
        // the tag gap take; an item tagged with nothing takes the gap alone.
        ListIndent::Minimal => tag.as_ref().map_or(0.0, |tag| tag.advance) + TAG_GAP,
    };
    if let Some(tag) = &mut tag {
        tag.x = resolved.left - TAG_GAP - tag.advance;
    }
    tag
}

/// Marks a paragraph's last line among its `lines`, which `justify` does not spread: page 60's
/// "All lines are justified except the last one in the paragraph", read as the last that holds
/// text, so that the empty record after a closing `br` is not it (ADR 8278).
fn mark_last(lines: &mut [Line]) {
    let holding = lines.iter().rposition(|line| !line.segments.is_empty());
    if let Some(line) = holding
        .or(lines.len().checked_sub(1))
        .and_then(|at| lines.get_mut(at))
    {
        line.last = true;
    }
}

/// A record that holds no tab broken into lines (pages 56 and 58): the first no wider than `room`
/// less `indent`, the rest no wider than `room`, each at its paragraph's `align`ment, its runs
/// one after another.
fn untabbed(
    record: &Record,
    metrics: &dyn TextMetrics,
    room: Option<f64>,
    indent: f64,
    align: HAlign,
) -> Vec<Built> {
    let advance = |start: usize, end: usize| record.advance(metrics, start, end);
    let broken = match room {
        Some(room) => text::break_measured(&record.text, room - indent, room, &advance),
        None => vec![(0, record.text.len())],
    };
    let mut built = Vec::with_capacity(broken.len());
    for (start, end) in broken {
        let units_end = record.text.get(start..end).map_or(end, |line| {
            start.saturating_add(line.trim_end_matches(text::breaks_after).len())
        });
        // The white space a line ends in is not drawn, so it carries no decoration
        // (CSS 2.1 section 16.6.1 removes it, and with it the underline beneath it).
        let mut segments = record.segments(metrics, start, units_end);
        let mut x = 0.0;
        for segment in &mut segments {
            segment.x = x;
            x += segment.advance;
        }
        let units = if matches!(align, HAlign::Justify | HAlign::JustifyAll) {
            spread_units(record, metrics, start, units_end)
        } else {
            Vec::new()
        };
        built.push(Built {
            segments,
            indent: if built.is_empty() { indent } else { 0.0 },
            advance: advance(start, end),
            reach: advance(start, units_end),
            align,
            units,
        });
    }
    built
}

/// One line of a record before it is placed: its runs, each at its offset from where the line
/// starts, the indent it starts at from the paragraph's margin, how far it advances and how far
/// its last unit reaches, and its alignment.
struct Built {
    segments: Vec<Segment>,
    indent: f64,
    advance: f64,
    reach: f64,
    align: HAlign,
    units: Vec<Unit>,
}

/// The bytes `start..end` of `record`, one line, cut into the units page 59 spreads: text layout
/// units ([`text::unit_bounds`]) joined wherever no white space lies between them, since only a
/// breaking white-space character becomes a blank region, each unit's runs measured in their own
/// fonts.
fn spread_units(record: &Record, metrics: &dyn TextMetrics, start: usize, end: usize) -> Vec<Unit> {
    let Some(line) = record.text.get(start..end) else {
        return Vec::new();
    };
    let mut joined: Vec<(usize, usize, f64)> = Vec::new();
    for (from, to, blanks) in text::unit_bounds(line) {
        match joined.last_mut() {
            Some(last) if last.2 == 0.0 => *last = (last.0, to, blanks),
            _ => joined.push((from, to, blanks)),
        }
    }
    joined
        .into_iter()
        .map(|(from, to, blanks)| {
            let (from, to) = (start.saturating_add(from), start.saturating_add(to));
            let mut segments = record.segments(metrics, from, to);
            let mut x = 0.0;
            for segment in &mut segments {
                segment.x = x;
                x += segment.advance;
            }
            Unit {
                segments,
                advance: x,
                blanks,
            }
        })
        .collect()
}

/// A record that holds a tab laid out stop by stop (pages 61–62 and 1205–1207, ADR 7869): the text
/// before the first tab from where the line starts, `indent` in from the margin; each tab advancing
/// by its count of `stops` from where the text before it ends (page 1206), the text after it set
/// against the stop it reaches by the stop's alignment, and the room it crosses filled with the
/// stop's leader (page 63). Text that passes `room` breaks as any record does, the rest of the
/// line its first line's room, and a line after a break starts again at the margin, as a `br`
/// restarts the cursor (page 1207).
///
/// Two choices the chapters leave open (ADR 7869): a tab whose text's first unit would pass the
/// room starts a new line at the margin rather than splitting the unit at the stop, and a line
/// that holds a tab is set from its margin whatever the paragraph's alignment, its stops being
/// distances from that margin.
fn tabbed(
    record: &Record,
    metrics: &dyn TextMetrics,
    stops: &Stops<'_>,
    room: Option<f64>,
    indent: f64,
    radix: char,
    strut: &Font,
) -> Vec<Built> {
    let fresh = |indent: f64| Built {
        segments: Vec::new(),
        indent,
        advance: 0.0,
        reach: 0.0,
        align: HAlign::Left,
        units: Vec::new(),
    };
    let mut built = Vec::new();
    let mut line = fresh(indent);
    // Where the text has reached, from the margin (page 1207: "The cursor position starts at the
    // left margin").
    let mut cursor = indent;
    let starts = std::iter::once(0).chain(record.tabs.iter().map(|tab| tab.at));
    let ends = record
        .tabs
        .iter()
        .map(|tab| tab.at)
        .chain(std::iter::once(record.text.len()));
    for (group, (start, end)) in starts.zip(ends).enumerate() {
        // not a repair: `start` and `end` are the record's own tab positions, character
        //   boundaries of its text, not values the file states.
        let part = record.text.get(start..end).unwrap_or_default();
        let advance = |from: usize, to: usize| {
            record.advance(
                metrics,
                start.saturating_add(from),
                start.saturating_add(to),
            )
        };
        let units = part.trim_end_matches(text::breaks_after).len();
        if let Some(tab) = group.checked_sub(1).and_then(|at| record.tabs.get(at)) {
            let reach = advance(0, units);
            let to_radix = part.find(radix).map(|at| advance(0, at));
            if let Some(stop) = stops.advance(cursor, tab.count) {
                let x = tabs::place(&stop, cursor, reach, to_radix);
                let first_unit = part
                    .find(text::breaks_after)
                    .map_or(reach, |at| advance(0, at));
                if room.is_some_and(|room| x + first_unit > room) && !line.segments.is_empty() {
                    built.push(std::mem::replace(&mut line, fresh(0.0)));
                    cursor = 0.0;
                } else {
                    if let Some(leader) = stop.leader {
                        let font = record.font_at(start, strut);
                        line.segments.extend(leader_runs(
                            leader,
                            cursor,
                            x,
                            line.indent,
                            &font,
                            metrics,
                        ));
                    }
                    cursor = x;
                }
            }
        }
        if part.is_empty() {
            continue;
        }
        let broken = match room {
            Some(room) => text::break_measured(part, room - cursor, room, &advance),
            None => vec![(0, part.len())],
        };
        for (piece, (from, to)) in broken.into_iter().enumerate() {
            if piece > 0 {
                built.push(std::mem::replace(&mut line, fresh(0.0)));
                cursor = 0.0;
            }
            let units_to = part.get(from..to).map_or(to, |text| {
                from.saturating_add(text.trim_end_matches(text::breaks_after).len())
            });
            let mut x = cursor - line.indent;
            for mut segment in record.segments(
                metrics,
                start.saturating_add(from),
                start.saturating_add(units_to),
            ) {
                segment.x = x;
                x += segment.advance;
                line.segments.push(segment);
            }
            if units_to > from {
                line.reach = x;
            }
            cursor += advance(from, to);
            line.advance = cursor - line.indent;
        }
    }
    built.push(line);
    built
}

/// One line of a plain-text record that holds a tab: its runs, all in the object's one font; how
/// far it advances; and how far its last unit reaches.
pub(super) struct PlainTabbed {
    pub(super) runs: Vec<TabbedRun>,
    pub(super) advance: f64,
    pub(super) reach: f64,
}

/// One run of a plain-text line that holds a tab: its characters, its offset from where the line
/// starts, its advance, and the rule or the page-aligned leader it carries where it is a leader's
/// room.
pub(super) struct TabbedRun {
    pub(super) text: String,
    pub(super) x: f64,
    pub(super) advance: f64,
    pub(super) rule: Option<LeaderRule>,
    pub(super) page_leader: Option<PageLeader>,
}

/// A plain-text `record` that holds a tab, in `font`, laid out stop by stop as [`tabbed`] lays
/// rich text's. Page 61 makes them one operation: within plain text "a tab character (U+0009) is
/// interpreted as a command to align with the next tab stop", the aligned group running from the
/// character after it "until end of record or another tab character is encountered" — a rich
/// tab whose `xfa-tab-count` is one, in a record of one span. The stops are the `para`'s, the only
/// ones plain text has (page 61: "Tab stops are properties of the enclosing container").
pub(super) fn plain_tabbed(
    record: &str,
    font: &Font,
    metrics: &dyn TextMetrics,
    stops: &Stops<'_>,
    room: Option<f64>,
    indent: f64,
    radix: char,
) -> Vec<PlainTabbed> {
    let mut text = String::with_capacity(record.len());
    let mut tabs = Vec::new();
    for (at, group) in record.split('\t').enumerate() {
        if at > 0 {
            tabs.push(Tab {
                at: text.len(),
                count: 1,
            });
        }
        text.push_str(group);
    }
    let spans = vec![Span {
        from: 0,
        to: text.len(),
        font: font.clone(),
        decoration: Decoration::default(),
        rise: 0.0,
    }];
    let record = Record { text, spans, tabs };
    tabbed(&record, metrics, stops, room, indent, radix, font)
        .into_iter()
        .map(|line| PlainTabbed {
            runs: line
                .segments
                .into_iter()
                .map(|segment| TabbedRun {
                    text: segment.text,
                    x: segment.x,
                    advance: segment.advance,
                    rule: segment.rule,
                    page_leader: segment.page,
                })
                .collect(),
            advance: line.advance,
            reach: line.reach,
        })
        .collect()
}

/// The stops plain text in `font` reaches by its `para`: `tabStops`, and `tabDefault`'s beyond the
/// last (page 61), relative lengths taken against the font's size.
pub(super) fn para_stops<'a>(para: &'a Para, font: &Font) -> Stops<'a> {
    Stops::new(&para.tab_stops, para.tab_default, points(font.size))
}

/// A leader's runs across `from` to `to`, distances from the margin, as offsets from a line that
/// starts `indent` in: its pattern in `font` at each whole repetition [`tabs::cycles`] lays down,
/// a repetition being the larger of the pattern's own width and `leaderPatternWidth` (page 64).
/// `dots()` is drawn as the font's full stop, which page 63 permits ("free to draw the rule
/// graphically or using text"). A rule is one run across the whole room, holding no text and
/// carrying the rule, its thickness taken against the font's size (page 64: "a relative
/// measurement"), which the host draws (ADR 7941). A leader aligned to the page is that one run
/// for any pattern, carrying its [`PageLeader`], until its page's edge is known (ADR 8013).
fn leader_runs(
    leader: &Leader,
    from: f64,
    to: f64,
    indent: f64,
    font: &Font,
    metrics: &dyn TextMetrics,
) -> Vec<Segment> {
    if to <= from {
        return Vec::new();
    }
    // The room as one run holding no text: a rule's, and a page-aligned leader's until its page
    // is placed (ADR 8013).
    let room = |rule: Option<LeaderRule>, page: Option<PageLeader>| Segment {
        text: String::new(),
        font: font.clone(),
        x: from - indent,
        advance: to - from,
        decoration: Decoration::default(),
        rule,
        page,
        rise: 0.0,
    };
    let pattern = match &leader.pattern {
        LeaderPattern::Dots => ".",
        LeaderPattern::Content(content) => content.as_str(),
        LeaderPattern::Rule { style, thickness } => {
            let rule = LeaderRule {
                style: *style,
                thickness: thickness.map(|thickness| f64::from(thickness.at(points(font.size)))),
                from_grid: from,
            };
            return vec![room(Some(rule), leader.to_page.then_some(PageLeader::Rule))];
        }
    };
    let own = metrics.advance(font, pattern);
    // not a repair: a leader that states no `leaderPatternWidth` repeats at its pattern's own
    //   width (page 64).
    let stated = leader
        .width
        .map_or(0.0, |width| f64::from(width.at(points(font.size))));
    let cycle = own.max(stated);
    if leader.to_page {
        let page = PageLeader::Text {
            pattern: pattern.to_owned(),
            own,
            cycle,
            from_margin: from,
        };
        return vec![room(None, Some(page))];
    }
    tabs::repetitions(pattern, own, cycle, &tabs::cycles(from, to, cycle))
        .into_iter()
        .map(|(at, text)| Segment {
            advance: metrics.advance(font, &text),
            text,
            font: font.clone(),
            x: at - indent,
            decoration: Decoration::default(),
            rule: None,
            page: None,
            rise: 0.0,
        })
        .collect()
}

impl Block {
    /// The block set in `region` (pages 58–61): `text-valign`, or the `para`'s `vAlign`, places
    /// it in the region's height; each line lies between its paragraph's margins and is placed
    /// there by its alignment, each run at the advance of the runs before it, on the line's
    /// baseline — its tallest font's descent above the bottom of its height (ADR 7581) — each run
    /// where the line's measure put it.
    pub(super) fn set(self, region: super::Rect, para: &Para) -> Vec<(TextRun, usize)> {
        self.set_lines(region, para).0
    }

    /// Its last line's lead and width, which an inline caption's text content makes room for
    /// (page 643: "inline with, and prior to, the text content"): the height of the lines before
    /// it with the space above it, and its advance between its paragraph's margins. `None` where
    /// it holds no line.
    pub(super) fn last_line(&self) -> Option<(f64, f64)> {
        let last = self.lines.last()?;
        Some((
            self.height - last.height,
            last.left + last.advance + last.right,
        ))
    }

    /// The block set as [`Block::set`] sets it, with its last line's place among the runs: how
    /// many runs end the set, and the line's own baseline, which a raised or lowered run's does
    /// not state (page 1199).
    pub(super) fn set_lines(
        self,
        region: super::Rect,
        para: &Para,
    ) -> (Vec<(TextRun, usize)>, super::LastLine) {
        let mut last = super::LastLine::default();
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
            let x = match line.align {
                HAlign::Right => right - line.reach,
                HAlign::Center => left + (right - left - line.reach) / 2.0,
                HAlign::Left | HAlign::Justify | HAlign::JustifyAll | HAlign::Radix => left,
            };
            let spreads = match line.align {
                HAlign::JustifyAll => true,
                HAlign::Justify => !line.last,
                HAlign::Left | HAlign::Center | HAlign::Right | HAlign::Radix => false,
            };
            let segments = match spreads.then(|| spread(line.units, right - left)).flatten() {
                Some(spread) => spread,
                None => line.segments,
            };
            let tag = line.tag.map(|mut tag| {
                tag.x += region.x - x;
                tag
            });
            last = super::LastLine {
                runs: segments.len().saturating_add(usize::from(tag.is_some())),
                baseline,
            };
            for segment in tag.into_iter().chain(segments) {
                runs.push((
                    TextRun {
                        text: segment.text,
                        font: segment.font,
                        x: x + segment.x,
                        // Page 1199: "raised for a positive measurement or lowered for a
                        // negative measurement in relation to the calculated baseline for the
                        // surrounding line of text"; the page's y runs downward.
                        baseline: baseline - segment.rise,
                        advance: segment.advance,
                        decoration: segment.decoration,
                        rule: segment.rule,
                        page_leader: segment.page,
                    },
                    line.paragraph,
                ));
            }
        }
        (runs, last)
    }
}

/// A line's `units` spread over `width` as page 59's `justifyAll` spreads plain text: "blank
/// regions are inserted between layout units, one per breaking whitespace character in the
/// original text, sized, until the line fills the region from left to right". The white space
/// is replaced, not drawn, and so is the decoration it would carry. `None` where no white space
/// lies between units, or the units alone are wider than `width`, which leaves the line set at
/// the left, as plain text's is.
fn spread(units: Vec<Unit>, width: f64) -> Option<Vec<Segment>> {
    // White space after the last unit lies between no units, so it is no blank region.
    let blanks: f64 = units
        .split_last()
        .map(|(_, before)| before.iter().map(|unit| unit.blanks).sum())
        .filter(|&blanks| blanks > 0.0)?;
    let filled: f64 = units.iter().map(|unit| unit.advance).sum();
    let blank = (width - filled) / blanks;
    if blank < 0.0 {
        return None;
    }
    let mut x = 0.0;
    let mut segments = Vec::new();
    for unit in units {
        segments.extend(unit.segments.into_iter().map(|mut segment| {
            segment.x += x;
            segment
        }));
        x += unit.advance + blank * unit.blanks;
    }
    Some(segments)
}

/// One record of a paragraph — the characters between two `br`s (page 56: a record ends at a
/// line break) — the font of each byte range of it, and its tabs.
struct Record {
    text: String,
    spans: Vec<Span>,
    tabs: Vec<Tab>,
}

/// A tab in a record: the byte it stands before and how many stops it advances by (page 1206's
/// `xfa-tab-count`).
struct Tab {
    at: usize,
    count: u16,
}

/// One byte range of a record set in one font, with the lines its markup draws with it.
struct Span {
    from: usize,
    to: usize,
    font: Font,
    decoration: Decoration,
    /// How far its baseline lies above the line's, in points (page 1199).
    rise: f64,
}

impl Record {
    /// The advance of the bytes `start..end`, each span measured in its own font as it is shown.
    fn advance(&self, metrics: &dyn TextMetrics, start: usize, end: usize) -> f64 {
        self.shown(start, end)
            .map(|(span, part)| metrics.advance(&span.font, &part))
            .sum()
    }

    /// The bytes `start..end` as runs, one for each span they cross that shows something.
    fn segments(&self, metrics: &dyn TextMetrics, start: usize, end: usize) -> Vec<Segment> {
        self.shown(start, end)
            .filter(|(_, part)| !part.is_empty())
            .map(|(span, part)| Segment {
                advance: metrics.advance(&span.font, &part),
                text: part.into_owned(),
                font: span.font.clone(),
                x: 0.0,
                decoration: span.decoration,
                rule: None,
                page: None,
                rise: span.rise,
            })
            .collect()
    }

    /// The part of each span the bytes `start..end` cross, as it is [`text::shown`]: the line
    /// breaks after `end` where `end` is inside the record, at no tab, and before no white
    /// space.
    fn shown(&self, start: usize, end: usize) -> impl Iterator<Item = (&Span, Cow<'_, str>)> {
        let broken = !self.tabs.iter().any(|tab| tab.at == end) && text::breaks_at(&self.text, end);
        self.spans.iter().filter_map(move |span| {
            let to = span.to.min(end);
            let part = self.text.get(span.from.max(start)..to)?;
            Some((span, text::shown(part, broken && to == end)))
        })
    }

    /// The font of the text at byte `at` — the text after a tab there, or where nothing follows
    /// it the text before — and `strut`, the paragraph's own, where the record holds none. Page
    /// 1208 sets a leader on the baseline of the text that precedes and follows it.
    fn font_at(&self, at: usize, strut: &Font) -> Font {
        self.spans
            .iter()
            .find(|span| span.to > at)
            .or_else(|| self.spans.last())
            .map_or_else(|| strut.clone(), |span| span.font.clone())
    }
}

/// A paragraph's pieces cut into records at each line break, its runs' fonts computed.
fn records(pieces: &[Piece], root: &Font) -> Vec<Record> {
    let mut records = vec![Record {
        text: String::new(),
        spans: Vec::new(),
        tabs: Vec::new(),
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
                        // Page 1199: the measurement is the baseline's distance above the
                        // surrounding line's, and a percentage or an em is of the run's own size.
                        rise: f64::from(character.rise.at(points(root.size))),
                    });
                }
            }
            Piece::Break => records.push(Record {
                text: String::new(),
                spans: Vec::new(),
                tabs: Vec::new(),
            }),
            Piece::Tab(count) => {
                if let Some(record) = records.last_mut() {
                    record.tabs.push(Tab {
                        at: record.text.len(),
                        count: *count,
                    });
                }
            }
            // An embedded object is replaced by its text when the text is read.
            Piece::Embed(_) => {}
        }
    }
    records
}
