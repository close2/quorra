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
//! items tagged as *List Layout* places them (page 1218, ADR 8278). Where the object's locale
//! flows right to left each paragraph is resolved by UAX #9 and its lines start at the right and
//! are reordered (pages 57–58, [`super::direction`]), lists mirrored (page 1219, ADR 8293). What
//! the subset admits and this module does not set is declined by name rather than drawn as plain
//! text: stretched glyphs, pair kerning, a property chapter 27 names that the reader does not
//! carry out (ADR 7798), and a tab on a line that is reordered.

use super::cuts::Kept;
use super::direction::{self, Resolved as Bidi};
use super::tabs::{self, Stops};
use super::text;
use super::{LeaderRule, LineMetrics, Neighbours, PageLeader, TextMetrics, TextRun};
use crate::rich_text::markup::{self, Embed, ListIndent, Piece, ReadPast, RichText};
use crate::rich_text::style::{
    Align, Block as Formatting, Character, Kerning, LEADER_TO_PAGE, Leader, LeaderPattern, Linear,
    NORMAL_STRETCH, PAIR_KERNING, Spacing, TabStop, VerticalAlign,
};
use crate::template::{Decoration, Font, HAlign, LetterSpacing, Line as Drawn, Para, VAlign};

/// Rich text read for the layout: its paragraphs, and what it states that is not set here.
pub(super) struct Read {
    rich: RichText,
    /// The constructions declined, by what each says.
    pub(super) declined: Vec<&'static str>,
}

/// `written` read as rich text over the object's `font` (pages 43 and 45: the font the markup
/// does not override is the containing element's), each embedded object replaced by the text
/// `embedded` resolves it to, in the span's style (page 1222), or by nothing where `embedded`
/// names why it is not resolved; a run that asks for pair kerning is declined where `metrics`
/// does not kern it ([`TextMetrics::unkerned`], ADR 8445). `Err` names why nothing of it is laid
/// out.
pub(super) fn read(
    written: &str,
    font: &Font,
    metrics: &dyn TextMetrics,
    embedded: &mut dyn FnMut(&Embed) -> Result<String, &'static str>,
) -> Result<Read, &'static str> {
    let root = Character {
        families: [font.typeface.clone()].into(),
        // Chapter 27's sizes are points (page 1200); XFA's `size` is too (page 743).
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a font size in points is far inside f32's range and precision"
        )]
        size: Linear::points(font.size as f32),
        weight: if font.bold { 700 } else { 400 },
        italic: font.italic,
        colour: Some(font.colour.map(|channel| f32::from(channel) / 255.0)),
        // Page 57's subproperties are the container's, and the markup overrides what it states
        // (page 45), chapter 27 naming the same ones (pages 1202–1204, ADR 8405). The
        // container's `baselineShift` is not a rise: it moves every run off the line's baseline
        // and not the line (`font_of`).
        letter_spacing: match font.letter_spacing {
            LetterSpacing::Points(points) => Spacing::Length(Linear::points(narrow(points))),
            LetterSpacing::OfSpace(share) => Spacing::OfSpace(narrow(share)),
        },
        horizontal_scale: narrow(font.horizontal_scale),
        vertical_scale: narrow(font.vertical_scale),
        kerning: if font.pair_kerning {
            Kerning::Pair
        } else {
            Kerning::None
        },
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
    // Pair kerning is the host's to set, and declined below where the host does not, and each
    // embedded object by its own resolution, above; a leader aligned to the page is placed (ADR 8013).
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
            if let Piece::Text(text, character) = piece {
                declined.extend(unset(character));
                if character.kerning == Kerning::Pair
                    && let Some(why) = metrics.unkerned(&font_of(character, font), text)
                {
                    declined.push(why);
                }
            }
        }
    }
    if rich.breaks_pages {
        declined.push(
            "states a page-break-before or a page-break-after in its rich text (page 1193), which \
             this layout does not carry out",
        );
    }
    let [above, _, below, _] = rich.body.margins;
    if [above, below]
        .into_iter()
        .flatten()
        .any(|margin| margin != Linear::default())
    {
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
    if character.stretch != NORMAL_STRETCH {
        unset.push("stretches rich text's glyphs (page 1200), which this layout does not set yet");
    }
    unset
}

/// `value` as chapter 27's `f32`.
fn narrow(value: f64) -> f32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a template font's spacing, scale or shift is a few points or a small factor, far \
                  inside f32's range"
    )]
    let narrowed = value as f32;
    narrowed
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
    let root_points = points(root.size);
    let size = f64::from(character.size.at(root_points));
    let letter_spacing = match character.letter_spacing {
        Spacing::Length(length) => LetterSpacing::Points(f64::from(length.at(root_points))),
        Spacing::OfSpace(share) => LetterSpacing::OfSpace(f64::from(share)),
    };
    Font {
        typeface,
        size,
        bold: character.bold(),
        italic: character.italic,
        colour: character
            .colour
            // not a repair: the markup states no colour, so the containing element's stands.
            .map_or(root.colour, |colour| colour.map(channel)),
        letter_spacing,
        horizontal_scale: f64::from(character.horizontal_scale),
        vertical_scale: f64::from(character.vertical_scale),
        // A span's own rise is placed by this layout, which moves its baseline (`Span::rise`);
        // the container's shift is the host's to draw, as it is for plain text.
        baseline_shift: root.baseline_shift,
        // The host kerns the run by its face's pairs, or says why not (`read`).
        pair_kerning: character.kerning == Kerning::Pair,
        // Page 45: the markup's own decoration, where it states one, in the font's place. An
        // overline is the font's alone, which chapter 27 has no name for.
        decoration: character
            .decoration
            .map_or(root.decoration, |stated| Decoration {
                underline: Drawn {
                    count: stated.underline.lines(),
                    by_word: stated.underline.by_word(),
                },
                line_through: Drawn {
                    count: u8::from(stated.line_through),
                    by_word: false,
                },
                overline: root.decoration.overline,
            }),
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
    /// Its UAX #9 level after rule L1 (page 57), odd where its characters flow right to left;
    /// zero wherever the paragraph and every character in it are left to right.
    level: u8,
    /// Its line's text either side of it, which its letters join across (ADR 8351).
    neighbours: Neighbours,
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
    /// The item tag it carries (page 1218), in display order: from the region's left edge where
    /// the line flows left to right, and from the content's right edge where it flows right to
    /// left (page 1219). A tag holds more than one run only where UAX #9 cuts it.
    tag: Vec<Segment>,
    /// Its paragraph's direction (pages 57 and 1219): `Some(true)` right to left, `Some(false)`
    /// left to right with a right-to-left segment in it, and `None` where every character is
    /// left to right, which displays in its stored order.
    direction: Option<bool>,
}

/// One text layout unit of a line that may be spread (page 59): its runs, each at its offset from
/// where the unit starts; its advance; and how many breaking white-space characters follow it
/// before the next unit, each of which a spread line replaces by one blank region.
struct Unit {
    segments: Vec<Segment>,
    advance: f64,
    blanks: f64,
    /// The UAX #9 level of the white space after it, which a blank region that replaces it
    /// takes when a right-to-left line is reordered (page 58).
    blank_level: u8,
    /// That blank region's own run, holding no text and as yet no width, where the white space it
    /// replaces carries a line that crosses a word break (pages 744 and 1208).
    blank_run: Option<Segment>,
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
    /// The constructions it states that the measure did not set, by what each says.
    pub(super) declined: Vec<&'static str>,
    pub(super) width: f64,
    pub(super) height: f64,
    /// `text-valign`, where the markup states one.
    v_align: Option<VAlign>,
    /// Beside each paragraph, how many of its lines a split keeps together.
    pub(super) kept: Vec<Kept>,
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
    /// How many of its lines a split keeps together.
    kept: Kept,
}

impl Resolved {
    /// Plain text's formatting, which is the `para`'s alone (pages 58–61): plain text states no
    /// markup to override it.
    fn plain(para: &Para, right_to_left: bool) -> Self {
        Self {
            align: para_align(para, right_to_left),
            left: para.margin_left,
            right: para.margin_right,
            indent: para.text_indent,
            line_height: para.line_height,
            above: para.space_above,
            below: para.space_below,
            kept: Kept::of(para),
        }
    }

    /// A line's height: page 61's "greater of the calculated line height and the specified
    /// lineHeight".
    fn height(&self, metrics: LineMetrics) -> f64 {
        self.line_height
            .map_or(metrics.height(), |stated| stated.max(metrics.height()))
    }

    /// Where a line `indent` in from its start lies, from the region's left and right edges:
    /// page 58's "first line indent is at the left for left-to-right text flow or at the right for
    /// right-to-left text flow".
    fn edges(&self, indent: f64, right_to_left: bool) -> (f64, f64) {
        if right_to_left {
            (self.left, self.right + indent)
        } else {
            (self.left + indent, self.right)
        }
    }
}

/// A paragraph's formatting: the markup's where it states it, the `para`'s otherwise. Page 45
/// makes the markup "take precedence over formatting specifications in the containing element,
/// which appear in the font and para elements", and the markup's own value is its innermost
/// element's (page 1214), so margins do not add.
fn resolve(
    formatting: &Formatting,
    body: &Formatting,
    para: &Para,
    size: f64,
    right_to_left: bool,
) -> Resolved {
    let at = |linear: Linear| f64::from(linear.at(points(size)));
    let align = match formatting.align.or(body.align) {
        Some(Align::Left) => HAlign::Left,
        Some(Align::Centre) => HAlign::Center,
        Some(Align::Right) => HAlign::Right,
        Some(Align::Justify) => HAlign::Justify,
        Some(Align::JustifyAll) => HAlign::JustifyAll,
        None => para_align(para, right_to_left),
    };
    let [top, right, bottom, left] = formatting.margins.map(|margin| margin.map(at));
    // A stated negative space is none, page 61 taking the greater of one paragraph's and the next's.
    let space = |stated: Option<f64>, para: f64| stated.map_or(para, |space| space.max(0.0));
    let kept = Kept::of(para);
    Resolved {
        align,
        // not a repair: page 45, what the markup does not state is the `para`'s.
        left: left.unwrap_or(para.margin_left),
        // not a repair: page 45, the `para`'s.
        right: right.unwrap_or(para.margin_right),
        indent: formatting.indent.map_or(para.text_indent, at),
        line_height: formatting
            .line_height
            .or(body.line_height)
            .map(at)
            .or(para.line_height),
        above: space(top, para.space_above),
        below: space(bottom, para.space_below),
        kept: Kept {
            // A paragraph that avoids a break inside is one no split leaves a line of behind.
            orphans: if formatting.kept_whole {
                u32::MAX
            } else {
                // not a repair: page 45, the `para`'s.
                formatting.orphans.unwrap_or(kept.orphans)
            },
            // not a repair: page 45, the `para`'s.
            widows: formatting.widows.unwrap_or(kept.widows),
        },
    }
}

/// The `para`'s alignment, where the text states none of its own. Page 282: an unstated
/// alignment is "left for Left-To-Right layout and right for Right-To-Left layout" (ADR 8293).
fn para_align(para: &Para, right_to_left: bool) -> HAlign {
    if right_to_left && !para.h_align_stated {
        HAlign::Right
    } else {
        para.h_align
    }
}

/// The reach above and below the baseline of a line holding `segments` and `tag`, or of
/// `strut`, the paragraph's own font, where it holds nothing.
fn tallest(
    segments: &[Segment],
    tag: &[Segment],
    metrics: &dyn TextMetrics,
    strut: &Font,
) -> LineMetrics {
    segments
        .iter()
        .chain(tag)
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
        .unwrap_or_else(|| metrics.line(strut))
}

/// What the locale of the object holding rich text decides for it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Localised {
    /// The character a decimal stop aligns (page 62).
    pub(super) radix: char,
    /// Whether its text flows right to left (pages 57, 282 and 1219).
    pub(super) right_to_left: bool,
}

/// `read` measured: each paragraph's records broken into lines no wider than `limit` less the
/// paragraph's margins, where there is a limit (pages 56 and 58), a record that holds a tab laid
/// out stop by stop ([`tabbed`]). `localised` is what the object's locale decides: the character a
/// decimal stop aligns, and whether the text flows right to left, each paragraph's lines then
/// reordered by UAX #9 (page 57, [`super::direction`]). `unread_breaks` is set where a broken
/// record holds a character whose UAX #14 class is not read.
pub(super) fn measure(
    read: &Read,
    metrics: &dyn TextMetrics,
    font: &Font,
    para: &Para,
    limit: Option<f64>,
    localised: Localised,
    unread_breaks: &mut bool,
) -> Block {
    let rich = &read.rich;
    let repeats = std::cell::Cell::new(tabs::MOST_REPEATED);
    let mut measuring = Measuring::new(metrics, limit, localised, para.hyphenate);
    for (index, paragraph) in rich.paragraphs.iter().enumerate() {
        let strut = font_of(&paragraph.strut, font);
        let mut resolved = resolve(
            &paragraph.block,
            &rich.body,
            para,
            strut.size,
            localised.right_to_left,
        );
        let tag = listed(
            paragraph,
            &mut resolved,
            font,
            metrics,
            localised.right_to_left,
        );
        let cut = records(&paragraph.pieces, font);
        let stops = paragraph_stops(paragraph, para, &strut, &repeats);
        measuring.paragraph(index, &cut, &resolved, tag, &stops, &strut);
    }
    // The text is one block in its region, so one alignment places it: the body's, or where it states
    // none its first paragraph's, which is where page 1197's Example 27.14 states it.
    let first = rich.paragraphs.first();
    let stated = rich
        .body
        .valign
        .or_else(|| first.and_then(|first| first.block.valign));
    if repeats.get() == 0 {
        measuring.declined.push(LEADERS_PAST_BOUND);
    }
    let v_align = stated.map(|valign| match valign {
        VerticalAlign::Top => VAlign::Top,
        VerticalAlign::Middle => VAlign::Middle,
        VerticalAlign::Bottom => VAlign::Bottom,
    });
    measuring.block(v_align, unread_breaks)
}

/// Plain text measured as [`measure`] measures rich text, for text whose direction is not simply
/// left to right (ADR 8317): page 57 states one flow-direction rule for "a paragraph", plain or
/// rich, and plain text is rich text of one span — the reading [`plain_tabbed`] already makes of
/// page 61's tabs — so one resolution by UAX #9 serves both. Paragraphs are separated by U+2029
/// and records by a line feed (page 56), and every paragraph takes the `para`'s formatting.
pub(super) fn measure_plain(
    text: &str,
    metrics: &dyn TextMetrics,
    font: &Font,
    para: &Para,
    limit: Option<f64>,
    localised: Localised,
    unread_breaks: &mut bool,
) -> Block {
    let resolved = Resolved::plain(para, localised.right_to_left);
    let repeats = std::cell::Cell::new(tabs::MOST_REPEATED);
    let stops = para_stops(para, font, &repeats);
    let mut measuring = Measuring::new(metrics, limit, localised, para.hyphenate);
    for (index, paragraph) in text.split('\u{2029}').enumerate() {
        let cut: Vec<Record> = paragraph
            .split('\n')
            .map(|record| plain_record(record.trim_end_matches('\r'), font))
            .collect();
        measuring.paragraph(index, &cut, &resolved, Vec::new(), &stops, font);
    }
    if repeats.get() == 0 {
        measuring.declined.push(LEADERS_PAST_BOUND);
    }
    measuring.block(None, unread_breaks)
}

/// Lines being measured, paragraph by paragraph, and what the measure declined on the way.
struct Measuring<'m> {
    metrics: &'m dyn TextMetrics,
    limit: Option<f64>,
    localised: Localised,
    lines: Vec<Line>,
    declined: Vec<&'static str>,
    unread_breaks: bool,
    /// Whether the `para` enables auto-hyphenation, which this measure does not do: a record that
    /// wraps is then declined by name (page 56, ADR 8463).
    hyphenate: bool,
    /// The space below the paragraph before, which page 61 sets against the next one's above.
    previous_below: Option<f64>,
    /// Beside each paragraph, how many of its lines a split keeps together.
    kept: Vec<Kept>,
}

impl<'m> Measuring<'m> {
    fn new(
        metrics: &'m dyn TextMetrics,
        limit: Option<f64>,
        localised: Localised,
        hyphenate: bool,
    ) -> Self {
        Self {
            metrics,
            limit,
            localised,
            lines: Vec::new(),
            declined: Vec::new(),
            unread_breaks: false,
            hyphenate,
            previous_below: None,
            kept: Vec::new(),
        }
    }

    /// The paragraph `index`, cut into `records`, measured at its `resolved` formatting, `tag`
    /// on its first line, its tabs reaching `stops`, and `strut` its own font.
    fn paragraph(
        &mut self,
        index: usize,
        records: &[Record],
        resolved: &Resolved,
        mut tag: Vec<Segment>,
        stops: &Stops<'_>,
        strut: &Font,
    ) {
        let (metrics, radix) = (self.metrics, self.localised.radix);
        let bidi = resolved_whole(records, self.localised.right_to_left);
        let mut offset = 0_usize;
        let paragraph_start = self.lines.len();
        // Page 61: between lines of different paragraphs the greater of the one's space below
        // and the other's above; nothing above the first.
        let mut above = self
            .previous_below
            .map_or(0.0, |below| below.max(resolved.above));
        self.previous_below = Some(resolved.below);
        self.kept.push(resolved.kept);
        let room = self
            .limit
            .map(|limit| limit - resolved.left - resolved.right);
        let mut first = true;
        for record in records {
            let indent = if first { resolved.indent } else { 0.0 };
            let at = bidi.as_ref().map(|bidi| (bidi, offset));
            offset = offset
                .saturating_add(record.text.len())
                .saturating_add(LINE_SEPARATOR.len());
            // A line that holds a tab is set from its margin (ADR 7869) and is not reordered.
            let direction = bidi
                .as_ref()
                .filter(|_| record.tabs.is_empty())
                .map(Bidi::right_to_left);
            let built = if record.tabs.is_empty() {
                let built = untabbed(record, metrics, room, indent, resolved.align, at);
                self.unread_breaks |=
                    built.len() > 1 && text::unread_break_class(&record.text).is_some();
                built
            } else {
                if bidi.is_some() {
                    self.declined.push(RIGHT_TO_LEFT_TABS);
                }
                let laid = tabbed(record, metrics, stops, room, indent, radix, strut);
                self.unread_breaks |=
                    laid.len() > 1 && text::unread_break_class(&record.text).is_some();
                laid
            };
            if self.hyphenate && built.len() > 1 {
                self.declined.push(super::AUTO_HYPHENATION);
            }
            first = false;
            for line in built {
                // The tag sits on its item's first line, which is as tall as it needs.
                let tag = std::mem::take(&mut tag);
                let line_metrics = tallest(&line.segments, &tag, metrics, strut);
                let (left, right) = resolved.edges(line.indent, direction == Some(true));
                let height = resolved.height(line_metrics);
                self.lines.push(Line {
                    segments: line.segments,
                    paragraph: index,
                    advance: line.advance,
                    reach: line.reach,
                    metrics: line_metrics,
                    height,
                    above,
                    left,
                    right,
                    align: line.align,
                    units: line.units,
                    last: false,
                    tag,
                    direction,
                });
                above = 0.0;
            }
        }
        // not a repair: `paragraph_start` is this paragraph's first line, at most `lines.len()`.
        mark_last(self.lines.get_mut(paragraph_start..).unwrap_or_default());
    }

    /// The lines measured as a block, set at `v_align` where the markup states one;
    /// `unread_breaks` set where a broken record held a character whose UAX #14 class is not read.
    fn block(mut self, v_align: Option<VAlign>, unread_breaks: &mut bool) -> Block {
        *unread_breaks |= self.unread_breaks;
        let width = self
            .lines
            .iter()
            .map(|line| line.advance + line.left + line.right)
            .fold(0.0, f64::max);
        let height = self.lines.iter().map(|line| line.height + line.above).sum();
        self.declined.sort_unstable();
        self.declined.dedup();
        Block {
            lines: self.lines,
            declined: self.declined,
            width,
            height,
            v_align,
            kept: self.kept,
        }
    }
}

/// The tab stops of `paragraph`, set in `strut`: page 45 takes the markup's stops and interval
/// where it states them, the `para`'s otherwise (pages 61 and 1206 make them the container-level
/// counterparts).
fn paragraph_stops<'a>(
    paragraph: &'a markup::Paragraph,
    para: &'a Para,
    strut: &Font,
    repeats: &'a std::cell::Cell<usize>,
) -> Stops<'a> {
    let stated: &[TabStop] = if paragraph.block.tab_stops.is_empty() {
        &para.tab_stops
    } else {
        &paragraph.block.tab_stops
    };
    let interval = paragraph.block.tab_interval.or(para.tab_default);
    Stops::new(stated, interval, points(strut.size), repeats)
}

/// A paragraph's records resolved by UAX #9 as one text, right to left where `right_to_left`:
/// page 57 divides the paragraph into segments of one direction, and a `br` is a line break
/// inside it (page 1207), UAX #9's white space, so the records are joined by U+2028. `None`
/// where the paragraph and all its characters are left to right.
fn resolved_whole(records: &[Record], right_to_left: bool) -> Option<Bidi> {
    let joined = records
        .iter()
        .map(|record| record.text.as_str())
        .collect::<Vec<_>>()
        .join(LINE_SEPARATOR);
    Bidi::new(&joined, right_to_left)
}

/// What joins a paragraph's records for UAX #9: U+2028 LINE SEPARATOR, whose class is white
/// space, as a `br`'s line break is.
const LINE_SEPARATOR: &str = "\u{2028}";

/// What an object is declined as whose leaders repeat past [`tabs::MOST_REPEATED`].
pub(super) const LEADERS_PAST_BOUND: &str = "fills its tabs with more repetitions of their \
                                             leaders than one object is given, a resource bound XFA \
                                             3.3 states none of; the leaders past them are not drawn";

/// What a right-to-left paragraph's line that holds a tab is declined as, plain or rich (ADR 8317):
/// page 61 says of the next tab stop "Depending upon the overall direction of text flow this could
/// be the next tab stop on the right or the next tab stop on the left", and page 802 gives each
/// stop as "the distance of the tab stop from the left margin" while for right-to-left text "the
/// affected region starts at the right margin and extends to the leftmost tab stop in the list",
/// the default stops then right-aligned (page 61's `after`). Neither page says where the cursor
/// stands after the text before a tab, nor where an aligned group's segments of the other
/// direction stand against its stop, so the line is set as a left-to-right one is.
const RIGHT_TO_LEFT_TABS: &str = "holds a tab in text that flows right to left or holds a \
                                  right-to-left segment (pages 57, 61-62 and 802), which this \
                                  layout sets from the left margin in stored order";

/// `paragraph`'s place in a list (page 1218): its `resolved` left edge moved by its list indent —
/// "List content then starts at a position calculated as the sum of the left margin plus the list
/// indent" — and its item tag, in the item's own style, right aligned the tag gap short of where
/// the content starts, its `x` from the region's left edge. `list-style-type:none` tags an item
/// with nothing (page 1213), which is no run.
///
/// Where the text flows right to left page 1219 mirrors it: "List content is placed at a position
/// measured as the sum of the right margin plus the list indent. The item gap is measured to the
/// right of list content and the item tag is left-aligned at that position." The tag's runs are
/// then in display order, each `x` from the content's right edge, its characters ordered by UAX
/// #9 in a right-to-left paragraph of their own.
fn listed(
    paragraph: &markup::Paragraph,
    resolved: &mut Resolved,
    root: &Font,
    metrics: &dyn TextMetrics,
    right_to_left: bool,
) -> Vec<Segment> {
    let tag = paragraph.tag.as_ref().filter(|tag| !tag.text.is_empty());
    let font = tag.map(|tag| font_of(&tag.style, root));
    let advance = tag
        .zip(font.as_ref())
        .map_or(0.0, |(tag, font)| metrics.advance(font, &tag.text));
    let indent = match paragraph.list {
        ListIndent::None => 0.0,
        ListIndent::Levels(levels) => f64::from(levels) * SINGLE_LIST_INDENT,
        // Page 1217: an item outside any list has "minimal list indent", the room its tag and
        // the tag gap take; an item tagged with nothing takes the gap alone.
        ListIndent::Minimal => advance + TAG_GAP,
    };
    // Page 1214's `text-indent`: "this property is ignored for list items", so that the first
    // line meets its tag.
    if paragraph.tag.is_some() {
        resolved.indent = 0.0;
    }
    if right_to_left {
        resolved.right += indent;
    } else {
        resolved.left += indent;
    }
    let (Some(tag), Some(font)) = (tag, font) else {
        return Vec::new();
    };
    let run = |text: String, x: f64, advance: f64, level: u8| Segment {
        neighbours: Neighbours::default(),
        text,
        font: font.clone(),
        x,
        advance,
        decoration: Decoration::default(),
        rule: None,
        page: None,
        rise: 0.0,
        level,
    };
    if !right_to_left {
        return vec![run(
            tag.text.clone(),
            resolved.left - TAG_GAP - advance,
            advance,
            0,
        )];
    }
    let mut x = TAG_GAP;
    let mut runs = Vec::new();
    for (range, level) in direction::display_runs(&tag.text, true) {
        let Some(text) = tag.text.get(range) else {
            continue;
        };
        let advance = metrics.advance(&font, text);
        runs.push(run(text.to_owned(), x, advance, level));
        x += advance;
    }
    runs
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
    bidi: Option<(&Bidi, usize)>,
) -> Vec<Built> {
    // Rule L1 reads the whole line, the white space it ends in included; `bidi`'s text is the
    // paragraph's, in which the record starts at its offset.
    let levels_of = |start: usize, end: usize| {
        bidi.map(|(bidi, offset)| {
            bidi.line_levels(offset.saturating_add(start)..offset.saturating_add(end))
        })
    };
    let advance = |start: usize, end: usize| {
        record.advance(metrics, start, end, levels_of(start, end).as_deref())
    };
    let broken = match room {
        Some(room) => text::break_measured(&record.text, room - indent, room, &advance),
        None => vec![(0, record.text.len())],
    };
    let mut built = Vec::with_capacity(broken.len());
    for (start, end) in broken {
        let units_end = record.text.get(start..end).map_or(end, |line| {
            start.saturating_add(line.trim_end_matches(text::breaks_after).len())
        });
        let levels = levels_of(start, end).map(|mut levels| {
            levels.truncate(units_end.saturating_sub(start));
            levels
        });
        // The white space a line ends in is not drawn, so it carries no decoration
        // (CSS 2.1 section 16.6.1 removes it, and with it the underline beneath it).
        let mut segments = record.segments(metrics, start, units_end, levels.as_deref());
        let mut x = 0.0;
        for segment in &mut segments {
            segment.x = x;
            x += segment.advance;
        }
        let units = if matches!(align, HAlign::Justify | HAlign::JustifyAll) {
            spread_units(record, metrics, start, units_end, levels.as_deref())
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
/// `levels` are the line's bytes' UAX #9 levels from `start`, where it is reordered.
fn spread_units(
    record: &Record,
    metrics: &dyn TextMetrics,
    start: usize,
    end: usize,
    levels: Option<&[u8]>,
) -> Vec<Unit> {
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
            // not a repair: `from` lies inside the line the levels cover; past it there are none.
            let from_levels = levels.map(|levels| levels.get(from..).unwrap_or_default());
            // not a repair: the white space after the last unit is no blank region, and its
            //   level is read nowhere.
            let blank_level = levels
                .and_then(|levels| levels.get(to))
                .copied()
                .unwrap_or(0);
            let (from, to) = (start.saturating_add(from), start.saturating_add(to));
            let mut segments = record.segments(metrics, from, to, from_levels);
            let mut x = 0.0;
            for segment in &mut segments {
                segment.x = x;
                x += segment.advance;
            }
            Unit {
                segments,
                advance: x,
                blanks,
                blank_level,
                blank_run: record.blank(to, blank_level),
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
/// room starts a new line at the margin rather than splitting the unit at the stop (a tab with no
/// text after it starts none, ADR 8520), and a line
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
                None,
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
                // A tab with no text after it has no unit to pass the room, and starts no line:
                // its stop may lie past the room, and only its leader reaches it (ADR 8520).
                if units > 0
                    && room.is_some_and(|room| x + first_unit > room)
                    && !line.segments.is_empty()
                {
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
                            (metrics, stops),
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
                None,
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
    pub(super) decoration: Decoration,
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
    let record = plain_record(record, font);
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
                    decoration: segment.decoration,
                    rule: segment.rule,
                    page_leader: segment.page,
                })
                .collect(),
            advance: line.advance,
            reach: line.reach,
        })
        .collect()
}

/// A plain-text `record` in `font` as a record of one span, each tab in it one that advances by one
/// stop (page 61: "a tab character (U+0009) is interpreted as a command to align with the next tab
/// stop").
fn plain_record(record: &str, font: &Font) -> Record {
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
        decoration: font.decoration,
        rise: 0.0,
    }];
    Record { text, spans, tabs }
}

/// The stops plain text in `font` reaches by its `para`: `tabStops`, and `tabDefault`'s beyond the
/// last (page 61), relative lengths taken against the font's size.
pub(super) fn para_stops<'a>(
    para: &'a Para,
    font: &Font,
    repeats: &'a std::cell::Cell<usize>,
) -> Stops<'a> {
    Stops::new(
        &para.tab_stops,
        para.tab_default,
        points(font.size),
        repeats,
    )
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
    (metrics, stops): (&dyn TextMetrics, &Stops<'_>),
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
        level: 0,
        neighbours: Neighbours::default(),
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
    let starts = tabs::cycles(from, to, cycle);
    let each = pattern.len().saturating_add(super::RUN_COST);
    if !stops.repeat(starts.len().saturating_mul(each)) {
        return Vec::new();
    }
    tabs::repetitions(pattern, own, cycle, &starts)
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
            level: 0,
            neighbours: Neighbours::default(),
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
            let right_to_left = line.direction == Some(true);
            let spreads = match line.align {
                HAlign::JustifyAll => true,
                HAlign::Justify => !line.last,
                HAlign::Left | HAlign::Center | HAlign::Right | HAlign::Radix => false,
            };
            let (segments, spread) = if line.direction.is_none() {
                match spreads.then(|| spread(line.units, right - left)).flatten() {
                    Some(spread) => (spread, true),
                    None => (line.segments, false),
                }
            } else {
                let spread = spreads
                    .then(|| spread_cells(line.units, right - left))
                    .flatten();
                let spreading = spread.is_some();
                // not a repair: a line that is not spread is set as it was measured.
                let cells = spread.unwrap_or_else(|| {
                    line.segments
                        .into_iter()
                        .map(|segment| Cell::Run(Box::new(segment)))
                        .collect()
                });
                (displayed(cells), spreading)
            };
            let x = match line.align {
                HAlign::Right => right - line.reach,
                HAlign::Center => left + (right - left - line.reach) / 2.0,
                // Page 58: a line "starts at either the left or right margin, depending upon the
                // direction of flow", and page 60 aligns `justify`'s last line "right aligned if
                // the initial flow direction is right to left"; a spread line fills its room.
                HAlign::Justify | HAlign::JustifyAll if right_to_left && !spread => {
                    right - line.reach
                }
                HAlign::Left | HAlign::Justify | HAlign::JustifyAll | HAlign::Radix => left,
            };
            // The tag's place is from the region's left edge, or in right-to-left text from the
            // content's right edge (page 1219).
            let tag_origin = if right_to_left { right } else { region.x };
            let tag: Vec<Segment> = line
                .tag
                .into_iter()
                .map(|mut tag| {
                    tag.x += tag_origin - x;
                    tag
                })
                .collect();
            last = super::LastLine {
                runs: segments.len().saturating_add(tag.len()),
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
                        right_to_left: segment.level % 2 == 1,
                        neighbours: segment.neighbours,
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
/// is replaced, not drawn, and a line it carries across the word break crosses the region in its
/// place. `None` where no white space
/// lies between units, or the units alone are wider than `width`, which leaves the line set at
/// the left, as plain text's is.
fn spread(units: Vec<Unit>, width: f64) -> Option<Vec<Segment>> {
    let blank = blank_region(&units, width)?;
    let mut x = 0.0;
    let mut segments = Vec::new();
    let last = units.len().saturating_sub(1);
    for (at, unit) in units.into_iter().enumerate() {
        segments.extend(unit.segments.into_iter().map(|mut segment| {
            segment.x += x;
            segment
        }));
        x += unit.advance;
        let blank = blank * unit.blanks;
        if let Some(run) = unit.blank_run.filter(|_| at < last && blank > 0.0) {
            segments.push(Segment {
                x,
                advance: blank,
                ..run
            });
        }
        x += blank;
    }
    Some(segments)
}

/// The size of each blank region that spreads `units` over `width` (page 59); `None` where no
/// white space lies between units, or the units alone are wider than `width`.
fn blank_region(units: &[Unit], width: f64) -> Option<f64> {
    // White space after the last unit lies between no units, so it is no blank region.
    let blanks: f64 = units
        .split_last()
        .map(|(_, before)| before.iter().map(|unit| unit.blanks).sum())
        .filter(|&blanks| blanks > 0.0)?;
    let filled: f64 = units.iter().map(|unit| unit.advance).sum();
    let blank = (width - filled) / blanks;
    (blank >= 0.0).then_some(blank)
}

/// A piece of a line that UAX #9's rule L2 orders (page 58): a run, or a blank region a spread
/// line puts in place of white space, with that white space's level. A run is boxed: a segment
/// carries its line's text either side of it (ADR 8351), and a blank region is a number.
enum Cell {
    Run(Box<Segment>),
    Blank(f64, u8),
}

impl Cell {
    fn level(&self) -> u8 {
        match self {
            Self::Run(segment) => segment.level,
            Self::Blank(_, level) => *level,
        }
    }
}

/// A reordered line's `units` spread over `width` as [`spread`] spreads a line in stored order,
/// each blank region a cell of its own so that rule L2 moves it with the white space it replaces.
fn spread_cells(units: Vec<Unit>, width: f64) -> Option<Vec<Cell>> {
    let blank = blank_region(&units, width)?;
    let mut cells = Vec::new();
    let count = units.len();
    for (at, unit) in units.into_iter().enumerate() {
        cells.extend(
            unit.segments
                .into_iter()
                .map(|segment| Cell::Run(Box::new(segment))),
        );
        if at.saturating_add(1) < count && unit.blanks > 0.0 {
            let advance = blank * unit.blanks;
            cells.push(match unit.blank_run {
                Some(run) => Cell::Run(Box::new(Segment { advance, ..run })),
                None => Cell::Blank(advance, unit.blank_level),
            });
        }
    }
    Some(cells)
}

/// A line's `cells` in display order (page 58: "the layout units within the line are reordered
/// in accordance with the direction of the segment in which each is embedded"), by UAX #9's rule
/// L2 over their levels, each run's `x` its offset from where the line starts on the left.
fn displayed(cells: Vec<Cell>) -> Vec<Segment> {
    let levels: Vec<u8> = cells.iter().map(Cell::level).collect();
    let mut cells: Vec<Option<Cell>> = cells.into_iter().map(Some).collect();
    let mut x = 0.0;
    let mut segments = Vec::new();
    for at in direction::visual_order(&levels) {
        match cells.get_mut(at).and_then(Option::take) {
            Some(Cell::Run(mut segment)) => {
                segment.x = x;
                x += segment.advance;
                segments.push(*segment);
            }
            Some(Cell::Blank(width, _)) => x += width,
            None => {}
        }
    }
    segments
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
    /// The advance of the bytes `start..end`, each span measured in its own font as it is shown,
    /// with the text of `start..end` either side of it (ADR 8351), and where `levels` — the UAX
    /// #9 level of each byte from `start` — are given, each stretch of a span at one level in its
    /// own direction, as [`Self::segments`] measures the runs it places (ADR 8445).
    fn advance(
        &self,
        metrics: &dyn TextMetrics,
        start: usize,
        end: usize,
        levels: Option<&[u8]>,
    ) -> f64 {
        let broken = self.broken_at(end);
        let mut advance = 0.0;
        for span in self.crossed(start, end) {
            let (from, to) = (span.from.max(start), span.to.min(end));
            for (from, to, level) in level_runs(levels, start, from, to) {
                let Some(part) = self.text.get(from..to) else {
                    continue;
                };
                let part = text::shown(part, broken && to == end);
                let neighbours = self.neighbours(start, end, from, to);
                advance += metrics.advance_between(&span.font, &part, &neighbours, level % 2 == 1);
            }
        }
        advance
    }

    /// The text of the line `start..end` before and after the bytes `from..to` of it: what a
    /// run of those bytes meets at its ends inside the line, a tab's group being a line of its
    /// own here. A word whose letters a style change puts in two runs joins across the boundary
    /// as it joins inside a run (ADR 8351), and its neighbours are where the host reads that.
    fn neighbours(&self, start: usize, end: usize, from: usize, to: usize) -> Neighbours {
        // not a repair: `start`, `end` and every span bound are character boundaries of the
        //   record's own text, and the clamps keep them ordered inside it.
        let (from, to) = (from.clamp(start, end), to.clamp(start, end));
        let before = self.text.get(start..from).unwrap_or_default();
        let after = self.text.get(to..end).unwrap_or_default();
        // not a repair: a line that holds no more characters before the run is taken whole.
        let cut = before
            .char_indices()
            .rev()
            .nth(Neighbours::MOST.saturating_sub(1))
            .map_or(0, |(at, _)| at);
        // not a repair: `cut` is where one of `before`'s own characters begins.
        Neighbours {
            before: before.get(cut..).unwrap_or_default().to_owned(),
            after: after.chars().take(Neighbours::MOST).collect(),
        }
    }

    /// The spans the bytes `start..end` cross. The spans follow one another through the record, so
    /// the first is found by halving: a look at each of the record's for each of its lines would
    /// cost their product (ADR 9548).
    fn crossed(&self, start: usize, end: usize) -> impl Iterator<Item = &Span> {
        let first = self.spans.partition_point(|span| span.to <= start);
        let spans = self.spans.iter().skip(first);
        spans.take_while(move |span| span.from < end)
    }

    /// The bytes `start..end` as runs, one for each span they cross that shows something, and
    /// where `levels` — the UAX #9 level of each byte from `start` — are given, one for each
    /// stretch of a span at one level (page 57's segments).
    fn segments(
        &self,
        metrics: &dyn TextMetrics,
        start: usize,
        end: usize,
        levels: Option<&[u8]>,
    ) -> Vec<Segment> {
        let broken = self.broken_at(end);
        let mut segments = Vec::new();
        for span in self.crossed(start, end) {
            let (from, to) = (span.from.max(start), span.to.min(end));
            for (from, to, level) in level_runs(levels, start, from, to) {
                let Some(part) = self.text.get(from..to) else {
                    continue;
                };
                let part = text::shown(part, broken && to == end);
                if part.is_empty() {
                    continue;
                }
                let neighbours = self.neighbours(start, end, from, to);
                segments.push(Segment {
                    advance: metrics.advance_between(
                        &span.font,
                        &part,
                        &neighbours,
                        level % 2 == 1,
                    ),
                    text: part.into_owned(),
                    font: span.font.clone(),
                    x: 0.0,
                    decoration: span.decoration,
                    rule: None,
                    page: None,
                    rise: span.rise,
                    level,
                    neighbours,
                });
            }
        }
        segments
    }

    /// The run of the blank region that replaces the white space at byte `at`, of level `level`:
    /// the lines of the span it lies in that cross a word break, where it has any.
    fn blank(&self, at: usize, level: u8) -> Option<Segment> {
        let span = self.crossed(at, at.saturating_add(1)).next()?;
        let decoration = span.decoration.unbroken();
        (!decoration.is_none()).then(|| Segment {
            text: String::new(),
            font: span.font.clone(),
            x: 0.0,
            advance: 0.0,
            decoration,
            rule: None,
            page: None,
            rise: span.rise,
            level,
            neighbours: Neighbours::default(),
        })
    }

    /// Whether a line ending at byte `end` breaks there: inside the record, at no tab, and
    /// before no white space.
    fn broken_at(&self, end: usize) -> bool {
        !self.tabs.iter().any(|tab| tab.at == end) && text::breaks_at(&self.text, end)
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

/// The bytes `from..to` cut where their level changes, each piece with its level; `levels` are
/// the levels of the bytes from `start`, and where there are none the bytes are one piece at
/// level 0. A character's bytes share its level, so every cut lies on a character boundary.
fn level_runs(
    levels: Option<&[u8]>,
    start: usize,
    from: usize,
    to: usize,
) -> Vec<(usize, usize, u8)> {
    if from >= to {
        return Vec::new();
    }
    let Some(levels) = levels else {
        return vec![(from, to, 0)];
    };
    // not a repair: a byte past the levels — none is, since they cover the line — reads as
    //   level 0, the stored order.
    let level_at = |at: usize| levels.get(at.saturating_sub(start)).copied().unwrap_or(0);
    let mut runs = Vec::new();
    let mut run_from = from;
    for at in from.saturating_add(1)..to {
        if level_at(at) != level_at(run_from) {
            runs.push((run_from, at, level_at(run_from)));
            run_from = at;
        }
    }
    runs.push((run_from, to, level_at(run_from)));
    runs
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
                    let font = font_of(character, root);
                    record.spans.push(Span {
                        from,
                        to: record.text.len(),
                        // Page 1208: the decoration is the span's own, drawn by the host in the
                        // run's colour.
                        decoration: font.decoration,
                        font,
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
