//! The text of a photographed page, laid invisibly under its picture (ADR 9981).
//!
//! # What is written
//!
//! The producer's own characters, as ISO 32000-2 section 9.10.2 and section 14.9.4 have a reader
//! extract them, each at the place its glyph stood on the page. Nothing is recognised in the
//! picture and nothing is guessed: a code that names no character is left out and counted, and so is
//! one whose character is this reader's own assumption and no statement of the file's (ADR 10001). One
//! kind of these is laid at a loss of its own, the character this reader counted on to past the last code
//! a range of the font's map defines ([`to_unicode::unknown::Counting`], ADR 10626).
//! Text the picture does not show is left out too. Which pieces the text is laid in and the box of
//! each are [`super::pieces`]'s.
//!
//! # In which font
//!
//! ISO 19005-2 section 6.2.11.4.1 and ISO 19005-4 section 6.2.10.4.1 ask no font program of a font
//! whose glyphs are referenced only in text rendering mode 3, so a font that is merely named would
//! do. Each font here holds its program all the same, because a Type 3 font is its own (section
//! 9.6.4): glyph procedures that state a width and mark nothing. The font then names no face the
//! file does not hold, no reader looks for one, and the widths it states are the program's. The
//! text is shown in mode 3 too, the mode section 9.3.6 has for text that makes no mark, which is
//! how other tools tell such a layer.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use pdf_model::content::Interpretation;
use pdf_model::content::ledger::{Ledger, ShownFont};
use pdf_render::{Point, Transform};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use super::super::super::decision::Because;
use super::super::super::prepare::Spare;
use super::super::super::to_unicode::{self, unknown::Counting};
use super::{NO_SPARE_OBJECT, pieces};

/// The em of the fonts written, section 9.6.4's glyph space to the unit of text space.
const EM: f32 = 1000.0;

/// How far under the baseline a glyph's box reaches, in ems. The box of a glyph is as tall as
/// its font's ascent and descent together (`pdf_model::content::Placed::quad`), which the em here is
/// taken to be; where in it the baseline runs is not known any more, and a quarter is where Latin
/// type puts it.
pub(super) const RAISED: f32 = 0.25;

/// The widest glyph written, in thousandths of the em, which is as far as `f32` counts whole numbers.
/// A replacement is one glyph over all it stands for, so a line of small type makes it as wide as a
/// page is; what is wider still is laid this wide.
const WIDEST: f32 = 16_777_216.0;

/// The most glyphs one `TJ` shows, so that no line of the content stream is a page long.
const MOST_IN_ONE_ARRAY: usize = 500;

/// The codes of one font: section 9.6.4's `/Encoding` maps one byte.
const CODES: usize = 255;

/// One glyph of the layer's fonts: the characters it stands for and its width in the em.
type Glyph = (String, u32);

/// The fonts of a document's text layers, shared by its pages.
#[derive(Debug, Default)]
pub(super) struct Fonts {
    /// Where each glyph is: its font and its code.
    codes: BTreeMap<Glyph, (usize, u8)>,
    /// Each font: its object and its glyphs in the order of their codes, from 1.
    fonts: Vec<(ObjectId, Vec<Glyph>)>,
}

/// The text layer of one page.
#[derive(Debug, Default)]
pub(super) struct Layer {
    /// The text object, empty for a page that shows no text a reader can name.
    pub(super) operators: String,
    /// The fonts it selects, by their names in the page's resources.
    pub(super) fonts: Dictionary,
    /// The codes in it whose character this reader counted on to, by the font each is shown in.
    pub(super) counted_in: BTreeMap<ShownFont, usize>,
    /// How many of the page's codes name no character: they are not in it, or U+FFFD is.
    pub(super) unnamed: usize,
    /// How many of those are shown in each font.
    pub(super) unnamed_in: BTreeMap<ShownFont, usize>,
    /// How many characters of the page's text it does not show, so that they are not in it.
    pub(super) unseen: usize,
    /// How many characters stand for content this reader could not draw and could not place.
    pub(super) unplaced: usize,
}

/// One character code of the page as it is laid.
struct Laid {
    /// The glyph's font and code.
    glyph: (usize, u8),
    /// The glyph's width in the em.
    width: u32,
    /// The em's horizontal and vertical directions, in default user space.
    across: Point,
    /// The vertical one.
    up: Point,
    /// Where its origin is.
    origin: Point,
}

/// Whether two directions are one, to a thousandth of their length.
fn alike(one: Point, other: Point) -> bool {
    let length = one.x.hypot(one.y);
    (one.x - other.x).hypot(one.y - other.y) <= length * 0.001
}

impl Fonts {
    /// The font and code of `glyph`, given a font of its own where every other is full.
    fn code(
        &mut self,
        document: &Document,
        spare: &mut Spare,
        glyph: Glyph,
    ) -> Result<(usize, u8), Because> {
        if let Some(&at) = self.codes.get(&glyph) {
            return Ok(at);
        }
        if self
            .fonts
            .last()
            .is_none_or(|(_, glyphs)| glyphs.len() >= CODES)
        {
            let id = spare
                .take(document)
                .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
            self.fonts.push((id, Vec::new()));
        }
        let font = self.fonts.len().saturating_sub(1);
        let mut code = 0_u8;
        if let Some((_, glyphs)) = self.fonts.last_mut() {
            glyphs.push(glyph.clone());
            code = u8::try_from(glyphs.len()).unwrap_or(u8::MAX);
        }
        self.codes.insert(glyph, (font, code));
        Ok((font, code))
    }

    /// The layer of the page `read` was interpreted from, `into_user` taking the display list's
    /// space to the default user space of the page's content, and `ledger` that interpretation's.
    pub(super) fn layer(
        &mut self,
        document: &Document,
        spare: &mut Spare,
        (read, ledger): (&Interpretation, &Ledger),
        into_user: Transform,
        (unknown, counting): (bool, Counting),
    ) -> Result<Layer, Because> {
        let pieces = pieces::of_page(read, ledger);
        let mut layer = Layer {
            unseen: pieces.unseen,
            unplaced: pieces.unplaced,
            ..Layer::default()
        };
        let mut laid = Vec::new();
        for piece in &pieces.shown {
            // Text at a size of nothing leaves no mark, whatever its codes name.
            if box_of(piece.quad, into_user).is_none() {
                layer.unseen = layer.unseen.saturating_add(pieces::characters(&piece.text));
                continue;
            }
            // A character this reader chose for itself is not the file's to state (ADR 10001), and one it
            // counted on to is written as this reader's where that is accepted.
            let usable = piece.text.chars().all(pieces::is_usable);
            let counted = piece.counted && usable && counting.writes(&piece.text, true);
            if let Some(font) = piece.assumed.filter(|_| counted) {
                let codes = layer.counted_in.entry(font.clone()).or_default();
                *codes = codes.saturating_add(1);
            }
            let named = usable && (piece.assumed.is_none() || counted);
            if !named {
                layer.unnamed = layer.unnamed.saturating_add(1);
                if let Some(font) = piece.assumed {
                    let codes = layer.unnamed_in.entry(font.clone()).or_default();
                    *codes = codes.saturating_add(1);
                }
                if !unknown {
                    continue;
                }
            }
            let parts = if named {
                pieces::in_codes(piece)
            } else {
                vec![(to_unicode::unknown::UNKNOWN, piece.quad)]
            };
            for (text, quad) in parts {
                // Each part has the em of the whole, which has one.
                let Some((width, across, up, origin)) = box_of(quad, into_user) else {
                    continue;
                };
                laid.push(Laid {
                    glyph: self.code(document, spare, (text.to_owned(), width))?,
                    width,
                    across,
                    up,
                    origin,
                });
            }
        }
        if laid.is_empty() {
            return Ok(layer);
        }
        layer.operators = shown(&laid)?;
        for font in laid.iter().map(|one| one.glyph.0) {
            if let Some((id, _)) = self.fonts.get(font) {
                layer
                    .fonts
                    .insert(Name::new(resource(font).as_bytes()), Object::Reference(*id));
            }
        }
        Ok(layer)
    }

    /// The fonts, their glyph procedures and their maps to characters, as the objects they are.
    pub(super) fn written(
        self,
        document: &Document,
        spare: &mut Spare,
    ) -> Result<BTreeMap<ObjectId, Object>, Because> {
        let mut out = BTreeMap::new();
        let mut procedures: BTreeMap<u32, ObjectId> = BTreeMap::new();
        let mut take = || {
            spare
                .take(document)
                .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))
        };
        for (id, glyphs) in self.fonts {
            let mut procs = Dictionary::new();
            let mut names = vec![Object::Integer(1)];
            let mut widths = Vec::new();
            let mut characters = BTreeMap::new();
            for (code, (text, width)) in (1_u8..=u8::MAX).zip(glyphs) {
                let procedure = if let Some(procedure) = procedures.get(&width) {
                    *procedure
                } else {
                    let at = take()?;
                    // Table 111: `d0` states the width and nothing after it marks the page.
                    out.insert(
                        at,
                        to_unicode::stream_object(format!("{width} 0 d0\n").into_bytes()),
                    );
                    procedures.insert(width, at);
                    at
                };
                let name = Name::new(format!("g{code}").as_bytes());
                procs.insert(name.clone(), Object::Reference(procedure));
                names.push(Object::Name(name));
                widths.push(Object::Integer(i64::from(width)));
                characters.insert(code, text);
            }
            let (map, descriptor) = (take()?, take()?);
            out.insert(map, to_unicode::cmap_stream(&characters));
            out.insert(descriptor, Object::Dictionary(descriptor_of()));
            out.insert(
                id,
                Object::Dictionary(font_of(procs, names, widths, (map, descriptor))),
            );
        }
        Ok(out)
    }
}

/// A dictionary of these entries.
fn dictionary(entries: impl IntoIterator<Item = (&'static str, Object)>) -> Dictionary {
    let mut dict = Dictionary::new();
    for (key, value) in entries {
        dict.insert(Name::new(key.as_bytes()), value);
    }
    dict
}

/// A name object.
fn name(word: &str) -> Object {
    Object::Name(Name::new(word.as_bytes()))
}

/// The box every glyph of a font lies in.
fn font_box() -> Object {
    Object::Array(
        [0, -250, 1000, 750]
            .into_iter()
            .map(Object::Integer)
            .collect::<Vec<_>>()
            .into(),
    )
}

/// The `/FontDescriptor`, which states the ascent and the descent a reader marks a selection by.
/// Its `/Flags` are Table 121's Symbolic, because the encoding is the font's own.
fn descriptor_of() -> Dictionary {
    dictionary([
        ("Type", name("FontDescriptor")),
        ("FontName", name("TextUnderThePicture")),
        ("Flags", Object::Integer(4)),
        ("FontBBox", font_box()),
        ("ItalicAngle", Object::Integer(0)),
        ("Ascent", Object::Integer(750)),
        ("Descent", Object::Integer(-250)),
        ("StemV", Object::Integer(0)),
    ])
}

/// The Type 3 font dictionary, section 9.6.4's Table 110.
fn font_of(
    procedures: Dictionary,
    names: Vec<Object>,
    widths: Vec<Object>,
    (map, descriptor): (ObjectId, ObjectId),
) -> Dictionary {
    let last = i64::try_from(widths.len()).unwrap_or(i64::MAX);
    dictionary([
        ("Type", name("Font")),
        ("Subtype", name("Type3")),
        ("FontBBox", font_box()),
        (
            "FontMatrix",
            Object::Array(
                [0.001, 0.0, 0.0, 0.001, 0.0, 0.0]
                    .into_iter()
                    .map(Object::Real)
                    .collect::<Vec<_>>()
                    .into(),
            ),
        ),
        ("CharProcs", Object::Dictionary(procedures)),
        (
            "Encoding",
            Object::Dictionary(dictionary([
                ("Type", name("Encoding")),
                ("Differences", Object::Array(names.into())),
            ])),
        ),
        ("FirstChar", Object::Integer(1)),
        ("LastChar", Object::Integer(last)),
        ("Widths", Object::Array(widths.into())),
        ("FontDescriptor", Object::Reference(descriptor)),
        ("Resources", Object::Dictionary(Dictionary::new())),
        ("ToUnicode", Object::Reference(map)),
    ])
}

/// What the font numbered `font` goes under in a page's resources.
fn resource(font: usize) -> String {
    format!("Text{font}")
}

/// A glyph's width in the em, the em's two directions and its origin, from the box its glyph has on
/// the page (`pdf_model::content::Placed::quad`), or `None` where the box has no height.
fn box_of(quad: [f32; 8], into_user: Transform) -> Option<(u32, Point, Point, Point)> {
    let corner = |x: usize, y: usize| into_user.apply(Point::new(quad[x], quad[y]));
    let (low, ahead, high) = (corner(0, 1), corner(2, 3), corner(6, 7));
    let up = Point::new(high.x - low.x, high.y - low.y);
    let advance = Point::new(ahead.x - low.x, ahead.y - low.y);
    let em = up.x.hypot(up.y);
    let length = advance.x.hypot(advance.y);
    let origin = Point::new(low.x + up.x * RAISED, low.y + up.y * RAISED);
    let width = (length / em * EM).round().min(WIDEST);
    if !(em > 0.0 && origin.x.is_finite() && origin.y.is_finite() && length.is_finite()) {
        return None;
    }
    // A mark that combines with the one before it advances by nothing, and is laid along the
    // direction a line across `up` has.
    let across = if width > 0.0 {
        Point::new(advance.x / length * em, advance.y / length * em)
    } else {
        Point::new(up.y, -up.x)
    };
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "between nothing and WIDEST"
    )]
    let width = width as u32;
    Some((width, across, up, origin))
}

/// The text object showing `laid`: glyphs that follow one another on one line are one `TJ`, whose
/// numbers are the spaces between them, and any other starts at a text matrix of its own.
fn shown(laid: &[Laid]) -> Result<String, Because> {
    let mut out = String::from("BT 3 Tr\n");
    let mut font = None;
    let mut line: Option<Line> = None;
    for one in laid {
        let selects = font != Some(one.glyph.0);
        let gap = line.as_ref().and_then(|line| line.gap_before(one));
        if let Some(line) = &mut line
            && (selects || gap.is_none() || line.is_full())
        {
            line.close(&mut out);
        }
        if selects {
            font = Some(one.glyph.0);
            let _ = writeln!(out, "/{} 1 Tf", resource(one.glyph.0));
        }
        if gap.is_none() {
            let _ = writeln!(out, "{} Tm", matrix(one)?);
        }
        line.take_if(|_| gap.is_none());
        line.get_or_insert_with(|| Line::from(one))
            .show(&mut out, gap.unwrap_or(0), one);
    }
    if let Some(line) = &mut line {
        line.close(&mut out);
    }
    out.push_str("ET\n");
    Ok(out)
}

/// The operands of the `Tm` that starts a line at `one`, whose em is the unit of text space.
fn matrix(one: &Laid) -> Result<String, Because> {
    let mut operands = Vec::new();
    for value in [
        one.across.x,
        one.across.y,
        one.up.x,
        one.up.y,
        one.origin.x,
        one.origin.y,
    ] {
        operands.push(super::super::super::operand(value)?);
    }
    Ok(operands.join(" "))
}

/// A run of glyphs along one baseline.
struct Line {
    /// The em's directions and the origin of the first glyph.
    across: Point,
    /// The vertical one.
    up: Point,
    /// The first glyph's origin.
    origin: Point,
    /// How far the text position is from it, in thousandths of the em, as the numbers written say.
    at: i64,
    /// The glyphs in the array being written, and whether one is open and a string inside it.
    glyphs: usize,
    /// Whether the string is open.
    string: bool,
}

impl Line {
    /// The line `first` starts.
    fn from(first: &Laid) -> Self {
        Self {
            across: first.across,
            up: first.up,
            origin: first.origin,
            at: 0,
            glyphs: 0,
            string: false,
        }
    }

    /// Whether the array is as long as one is let be.
    fn is_full(&self) -> bool {
        self.glyphs >= MOST_IN_ONE_ARRAY
    }

    /// How far `next` stands from where the text position is, in thousandths of the em, or `None`
    /// where it is not on this line.
    fn gap_before(&self, next: &Laid) -> Option<i64> {
        if !(alike(self.across, next.across) && alike(self.up, next.up)) {
            return None;
        }
        let em = self.across.x.hypot(self.across.y);
        let from = Point::new(next.origin.x - self.origin.x, next.origin.y - self.origin.y);
        let along = (from.x * self.across.x + from.y * self.across.y) / (em * em) * EM;
        let off = (from.x * self.across.y - from.y * self.across.x) / (em * em);
        // A hundredth of the em off the line is a raised letter or another line; ten ems along it
        // is another column.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a float cast saturates, and the distance is held to ten ems after it"
        )]
        let gap = (along.round() as i64).saturating_sub(self.at);
        (off.abs() <= 0.01 && gap.abs() <= 10_000).then_some(gap)
    }

    /// Writes `gap` and the glyph `one`.
    fn show(&mut self, out: &mut String, gap: i64, one: &Laid) {
        if self.glyphs == 0 {
            out.push('[');
        }
        if gap != 0 {
            if self.string {
                out.push('>');
                self.string = false;
            }
            // Section 9.4.3: the number is subtracted.
            let _ = write!(out, "{}", gap.saturating_neg());
        }
        if !self.string {
            out.push('<');
            self.string = true;
        }
        let _ = write!(out, "{:02X}", one.glyph.1);
        self.glyphs = self.glyphs.saturating_add(1);
        self.at = self
            .at
            .saturating_add(gap)
            .saturating_add(i64::from(one.width));
    }

    /// Ends the array, where one is open.
    fn close(&mut self, out: &mut String) {
        if self.glyphs == 0 {
            return;
        }
        if self.string {
            out.push('>');
            self.string = false;
        }
        out.push_str("] TJ\n");
        self.glyphs = 0;
    }
}
