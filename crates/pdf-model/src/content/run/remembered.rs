//! What one reading of a Type 3 glyph description gives, kept for the shows that follow it.
//!
//! ISO 32000-2 §9.6.4 draws a glyph by running its description, a content stream, at every show of
//! its code, and a page set in a bitmap font shows the same few descriptions thousands of times.
//! Most of a run is the same each time: the stream is decoded, its operators are told apart, an
//! inline image's dictionary and data are found. None of that asks anything of the page, so it is
//! done once and what it came to is kept ([`Reading`]). What does depend on where and how the glyph
//! is shown is done at each show, by the functions that do it for every other mark: the colour, the
//! clip, the blend, the matrices multiplied in the order the description multiplies them, the
//! layer the show stands in (ADR 10186).
//!
//! **What it buys**: a show of a small bitmap glyph takes 12 000 instructions, against 32 000 where
//! its description is interpreted each time. What it costs is that `q`, `Q`, `cm`, a filled path and
//! an inline image are carried out in a second place, [`Interpreter::draw_remembered`], which has to
//! say what [`Interpreter::run`] says; a test here holds the two to one answer.
//!
//! **What a reading may hold is a closed list** ([`Act`]): the glyph's declaration, `q`, `Q` and
//! `cm`, paths that are filled, and inline images. The first operator outside it leaves the
//! description to be interpreted at every show, and so does anything a run would report or repair,
//! because a report is made where the page is and not where the glyph was read.
//!
//! **What a reading is kept under** is the object the description is and the resources it was read
//! with ([`GlyphReadings::recall`]). Not the code, nor the glyph's name: two fonts may give one
//! name to two descriptions. The resources are part of it because an inline image's `/CS` may name
//! an entry of theirs (§8.9.7), and Issue #128 lets one description be read with the font's in one
//! font and with another font's in the next.

use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use pdf_render::geom::PathCommand;
use pdf_render::{FillRule, Path, Point, Transform};
use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId, Stream};

use super::operands::{corners_from, matrix_from, number_at, operands_before, points_from};
use super::steps::{Step, next_step};
use crate::content::path::{begin_subpath, close_subpath};
use crate::content::reader::{ContentReader, NestedContent, Operator, Strings, WINDOW};
use crate::content::{GraphicsState, Interpreter, MAX_FORM_DEPTH, MAX_STATE_DEPTH};

/// How many bytes one interpretation keeps in glyph readings; past it, no further description is
/// remembered and each is interpreted at every show.
///
/// A bitmap font of 256 glyphs at 600 dots an inch is about 100 KiB of image data, so this is the
/// fonts of a long page many times over, and a small part of what one page's marks may take.
const MOST_BYTES: usize = 8 << 20;

/// One thing a description does that depends on where the glyph is shown.
#[derive(Debug)]
enum Act {
    /// Table 111's `d1`: the description states a shape and no colour (§8.6.8).
    ShapeOnly,
    /// `q`.
    Save,
    /// `Q`, one that a `q` of the same description opened.
    Restore,
    /// `cm`, with its matrix.
    Concatenate(Transform),
    /// `f`, `F` or `f*`, with the path it paints in the coordinates it was written in.
    Fill(Path, FillRule),
    /// `BI`: the image read from it, and the resource its `/CS` named.
    Image(Arc<Stream>, Option<Name>),
}

/// One reading of a glyph description.
#[derive(Debug)]
pub(in crate::content) struct Reading {
    /// The dictionary the description was read with. Held, so that the map its identity is the
    /// address of cannot be another by the time it is asked.
    resources: Dictionary,
    /// How many operators a run counts, those that do nothing among them.
    operators: usize,
    acts: Vec<Act>,
}

/// What is known of a description this interpretation has met.
#[derive(Debug)]
enum Met {
    /// Shown once. Reading it for keeps is worth its cost only from the second show.
    Once,
    /// Read, and kept.
    Read(Rc<Reading>),
    /// Interpreted at every show.
    AsWritten,
}

/// The descriptions one interpretation has met, each under the object it is.
#[derive(Debug, Default)]
pub(in crate::content) struct GlyphReadings {
    met: BTreeMap<ObjectId, Met>,
    bytes: usize,
}

impl GlyphReadings {
    /// The reading kept of `description`, where it was read with `resources`.
    pub(in crate::content) fn recall(
        &self,
        description: ObjectId,
        resources: &Dictionary,
    ) -> Option<Rc<Reading>> {
        match self.met.get(&description)? {
            Met::Read(reading) if reading.resources.is_the_same_map(resources) => {
                Some(Rc::clone(reading))
            }
            _ => None,
        }
    }

    /// Notes that `description` was shown, and on its second show reads `content`, its stream, for
    /// the shows to come.
    pub(in crate::content) fn note_shown(
        &mut self,
        document: &Document,
        description: ObjectId,
        content: &NestedContent,
        resources: &Dictionary,
    ) {
        let met = match self.met.get(&description) {
            None => Met::Once,
            Some(Met::Once) => match Reading::of(document, content, resources) {
                Some(reading) => Met::Read(Rc::new(reading)),
                None => Met::AsWritten,
            },
            Some(Met::Read(_) | Met::AsWritten) => return,
        };
        let bytes = size_of::<(ObjectId, Met)>().saturating_add(match &met {
            Met::Read(reading) => reading.bytes(),
            Met::Once | Met::AsWritten => 0,
        });
        if self.bytes.saturating_add(bytes) <= MOST_BYTES {
            self.bytes = self.bytes.saturating_add(bytes);
            self.met.insert(description, met);
        }
    }
}

impl Reading {
    /// Reads `content` as [`Interpreter::run`] reads it, or answers `None` where a run does
    /// anything a reading may not hold.
    fn of(document: &Document, content: &NestedContent, resources: &Dictionary) -> Option<Self> {
        if content.windowed() || content.stated_damage().is_some() {
            return None;
        }
        let mut reader = content.reader();
        let mut reading = Self {
            resources: resources.clone(),
            operators: 0,
            acts: Vec::new(),
        };
        let mut drawn = Drawn::nothing();
        let mut pending: Vec<Object> = Vec::new();
        let mut array_depth = 0_usize;
        let empty: Arc<[u8]> = Arc::from(&[][..]);
        loop {
            // Strings are stepped over as a run steps over them where no font is set, and one that
            // stands before an operator of the list is no operand of it.
            let step = next_step::<true>(
                &mut reader,
                Strings::StepOver,
                &mut pending,
                &mut array_depth,
                &empty,
            );
            let operator = match step {
                Step::End => break,
                Step::Operand => continue,
                Step::Operator(operator) => operator,
                Step::Unknown(_)
                | Step::InsideAnArray(_)
                | Step::Dictionary
                | Step::TooManyOperands => return None,
            };
            reading.operators = reading.operators.saturating_add(1);
            // §8.6.8's colour operators, which do nothing once `d1` was read.
            if !(drawn.is_shape_only && operator.is_colour()) {
                let count = operator.operands_counted::<true>();
                let operands = operands_before(&pending, count);
                let is_plain = count == Some(pending.len())
                    && operands.iter().all(|operand| operand.as_number().is_some());
                if !is_plain {
                    return None;
                }
                if operator == Operator::BeginImage {
                    reading.acts.push(image(document, &mut reader, resources)?);
                } else {
                    drawn.read(operator, operands, &mut reading.acts)?;
                }
            }
            pending.clear();
        }
        let is_quiet = reader.lexical_repairs().is_empty()
            && reader.take_issues().is_empty()
            && !reader.was_cut();
        (is_quiet && drawn.is_closed()).then_some(reading)
    }

    /// What keeping it costs.
    fn bytes(&self) -> usize {
        self.acts.iter().fold(size_of::<Self>(), |total, act| {
            total
                .saturating_add(size_of::<Act>())
                .saturating_add(match act {
                    Act::Fill(path, _) => path
                        .commands()
                        .len()
                        .saturating_mul(size_of::<PathCommand>()),
                    Act::Image(stream, _) => stream.data.len().saturating_add(
                        stream
                            .dict
                            .len()
                            .saturating_mul(size_of::<(Name, Object)>()),
                    ),
                    Act::ShapeOnly | Act::Save | Act::Restore | Act::Concatenate(_) => 0,
                })
        })
    }
}

/// The inline image `reader` stands in, its `BI` read.
fn image(
    document: &Document,
    reader: &mut ContentReader<'_>,
    resources: &Dictionary,
) -> Option<Act> {
    let (ahead, is_all) = reader.lookahead(WINDOW);
    let scanned = crate::inline_image::scan(document, ahead, 0, resources, is_all);
    reader.skip(scanned.resume);
    // An image that cannot be read is reported where the description is interpreted, at each show.
    let Ok(stream) = scanned.image else {
        return None;
    };
    let is_plain = is_all
        && scanned.repairs.is_empty()
        && super::xobject_ops::missing_extent(&stream.dict).is_none();
    is_plain.then(|| Act::Image(Arc::new(stream), scanned.colour_space_resource))
}

/// The path and the saved states of a description, as far as it is read.
struct Drawn {
    path: Path,
    start: Point,
    current: Point,
    saved: usize,
    is_shape_only: bool,
}

impl Drawn {
    fn nothing() -> Self {
        Self {
            path: Path::new(),
            start: Point::new(0.0, 0.0),
            current: Point::new(0.0, 0.0),
            saved: 0,
            is_shape_only: false,
        }
    }

    /// Takes `operator` into the reading, adding what it comes to at a show to `acts`; `None` where
    /// a reading may not hold it.
    fn read(&mut self, operator: Operator, operands: &[Object], acts: &mut Vec<Act>) -> Option<()> {
        let point = || Some(Point::new(number_at(operands, 0)?, number_at(operands, 1)?));
        match operator {
            // A width, and `/Widths` is what says how far a glyph advances (Table 110).
            Operator::GlyphWidth => {}
            Operator::GlyphWidthAndBox => {
                self.is_shape_only = true;
                acts.push(Act::ShapeOnly);
            }
            Operator::Save if self.saved < MAX_STATE_DEPTH => {
                self.saved = self.saved.saturating_add(1);
                acts.push(Act::Save);
            }
            Operator::Restore => {
                self.saved = self.saved.checked_sub(1)?;
                acts.push(Act::Restore);
            }
            Operator::Concatenate => acts.push(Act::Concatenate(matrix_from(operands)?)),
            Operator::MoveTo => {
                self.current = point()?;
                self.start = self.current;
                begin_subpath(&mut self.path, self.current);
            }
            Operator::LineTo => {
                let to = point()?;
                self.extend(PathCommand::LineTo(to), to)?;
            }
            Operator::CurveTo => {
                let [first, second, to] = points_from(operands)?;
                self.extend(PathCommand::CurveTo(first, second, to), to)?;
            }
            Operator::CurveInitialReplicated => {
                let [second, to] = points_from(operands)?;
                self.extend(PathCommand::CurveTo(self.current, second, to), to)?;
            }
            Operator::CurveFinalReplicated => {
                let [first, to] = points_from(operands)?;
                self.extend(PathCommand::CurveTo(first, to, to), to)?;
            }
            Operator::ClosePath => {
                close_subpath(&mut self.path);
                self.current = self.start;
            }
            Operator::Rectangle => {
                let (near, far) = corners_from::<true>(operands)?;
                begin_subpath(&mut self.path, near);
                for corner in [Point::new(far.x, near.y), far, Point::new(near.x, far.y)] {
                    self.path.push(PathCommand::LineTo(corner));
                }
                self.path.push(PathCommand::Close);
                (self.start, self.current) = (near, near);
            }
            Operator::Fill | Operator::FillObsolete => acts.push(self.fill(FillRule::NonZero)?),
            Operator::FillEvenOdd => acts.push(self.fill(FillRule::EvenOdd)?),
            _ => return None,
        }
        Some(())
    }

    /// Adds a segment ending at `to`; `None` where there is no current point, which a run counts.
    fn extend(&mut self, segment: PathCommand, to: Point) -> Option<()> {
        if self.path.is_empty() {
            return None;
        }
        self.path.push(segment);
        self.current = to;
        Some(())
    }

    /// The path so far, filled; `None` where there is none, which a run may report.
    fn fill(&mut self, rule: FillRule) -> Option<Act> {
        (!self.path.is_empty()).then(|| Act::Fill(std::mem::take(&mut self.path), rule))
    }

    /// Whether the description ends with nothing left open.
    fn is_closed(&self) -> bool {
        self.saved == 0 && self.path.is_empty()
    }
}

impl Interpreter<'_> {
    /// Draws a glyph from `reading` as [`Interpreter::run`] would from its description, and says
    /// whether it did: `false` leaves everything as it was, for the caller to run the description.
    ///
    /// `state` is what the description begins under, the glyph's matrix in it. What is asked first
    /// is what a run would ask on the way and answer by stopping or reporting: the depth of nested
    /// streams, and whether the loop's check of the display list's size falls inside this glyph.
    ///
    /// Two things a run sets for what it runs are left alone, because no [`Act`] asks for them:
    /// the state a pattern set *by* this stream would begin with, and the stream's place on the
    /// chain that names a cycle, which a description met again while it runs never reaches. And a
    /// glyph of a hidden layer is not drawn at all (§8.11.3.1), so no act asks whether it is.
    pub(in crate::content) fn draw_remembered(
        &mut self,
        reading: &Reading,
        state: &mut GraphicsState,
        resources: &Dictionary,
    ) -> bool {
        let operations = self.operations.saturating_add(reading.operators);
        if self.nesting >= MAX_FORM_DEPTH || operations >= self.list_budget.next_check() {
            return false;
        }
        if !self.admit_form_entry() {
            return true;
        }
        self.nesting = self.nesting.saturating_add(1);
        self.operations = operations;

        // Only the matrix is saved and restored, since nothing else of the state can change; what
        // the account of saved states is charged is the whole state all the same.
        let held = state.saved_bytes();
        self.charge_saved_state(held);
        let mut saved: Vec<Transform> = Vec::new();
        for act in &reading.acts {
            match act {
                Act::ShapeOnly => self.run_type3_op(Operator::GlyphWidthAndBox),
                Act::Save => {
                    self.charge_saved_state(held);
                    saved.push(state.transform);
                }
                Act::Restore => {
                    self.release_saved_state(held);
                    if let Some(transform) = saved.pop() {
                        state.transform = transform;
                    }
                }
                Act::Concatenate(matrix) => state.transform = matrix.then(state.transform),
                Act::Fill(path, rule) => {
                    self.charge_painted(path);
                    self.end_path(&mut path.clone(), &mut None, state, Some(*rule), None);
                }
                Act::Image(stream, space) => self.draw_image(
                    crate::image::NamedStream::inline(stream),
                    ("<inline>", space.as_ref()),
                    resources,
                    state,
                ),
            }
        }
        self.release_saved_state(held);
        self.note_alpha_source(state.alpha_is_shape);

        self.nesting = self.nesting.saturating_sub(1);
        true
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId};

    use super::Reading;
    use crate::content::reader::NestedContent;

    /// A bitmap glyph as a typesetter writes one: a stencil under the page's colour.
    const STENCIL: &str = "8 0 0 0 8 8 d1 q 8 0 0 8 0 0 cm\n\
        BI /W 8 /H 8 /IM true /BPC 1 ID \u{2a}\u{55}\u{2a}\u{55}\u{2a}\u{55}\u{2a}\u{55}\nEI Q";
    /// Every operator that takes a path further, filled twice under two matrices, with a colour
    /// that §8.6.8 has ignored.
    const SHAPE: &str = "8 0 0 0 8 8 d1 1 0 0 rg 0 0 m 4 0 l 5 1 5 3 4 4 c 3 5 1 5 v 0 4 0 2 y h f \
        q .5 0 0 .5 4 4 cm 0 0 8 8 re 2 2 4 4 re f* Q 3 0 1 1 re f";
    /// A description that states no shape and takes every colour from the show.
    const INHERITS: &str = "8 0 d0 0 0 6 6 re f";
    /// An image whose colour space is an entry of the resources it is read with.
    const NAMES_A_SPACE: &str =
        "8 0 d0 q 8 0 0 8 0 0 cm\nBI /W 1 /H 1 /BPC 8 /CS /C ID \u{01}\nEI Q";
    /// Samples that state a colour, where `d1` said that none is stated.
    const COLOURED_AFTER_ALL: &str =
        "8 0 0 0 8 8 d1 0 0 2 2 re f q 8 0 0 8 0 0 cm\nBI /W 1 /H 1 /BPC 8 /CS /G ID \u{01}\nEI Q";
    /// An image in a space that is reported wherever it is painted.
    const NAMES_A_BAD_SPACE: &str =
        "8 0 d0 q 8 0 0 8 0 0 cm\nBI /W 1 /H 1 /BPC 8 /CS /Bad ID \u{01}\u{02}\u{03}\nEI Q";
    /// The descriptions a reading holds.
    const KEPT: [&str; 6] = [
        STENCIL,
        SHAPE,
        INHERITS,
        NAMES_A_SPACE,
        COLOURED_AFTER_ALL,
        NAMES_A_BAD_SPACE,
    ];
    /// Descriptions that take from outside, or say to the page, what a reading does not hold.
    const AS_WRITTEN: [&str; 15] = [
        "8 0 d0 0 0 6e0 6 re f",
        "8 0 d0 1 0 0 rg 0 0 6 6 re f",
        "8 0 d0 /C cs 1 sc 0 0 6 6 re f",
        "8 0 d0 /G gs 0 0 6 6 re f",
        "8 0 d0 /X Do",
        "8 0 d0 2 w 0 0 6 6 re S",
        "8 0 d0 1 1 4 4 re W n 0 0 6 6 re f",
        "8 0 d0 /OC /Off BDC 0 0 6 6 re f EMC 1 1 2 2 re f",
        "8 0 d0 BT /T0 4 Tf (a) Tj ET",
        "8 0 d0 0 0 6 6 re f Q",
        "8 0 d0 q 0 0 6 6 re f",
        "8 0 d0 9 0 0 6 6 re f",
        "8 0 d0 6 6 re f 1 1 l 0 0 2 2 re f",
        "8 0 d0 0 0 6 6 re f nonsense",
        "8 0 d0 BI /W 1 /BPC 8 /CS /G ID \u{01}\nEI 0 0 2 2 re f",
    ];
    /// What the page's text is shown under, one after another.
    const SHOWN: [&str; 8] = [
        "BT /T0 10 Tf 1 0 0 1 10 100 Tm",
        "q 0 .5 0 rg BT /T0 10 Tf 1 0 0 1 10 120.3 Tm",
        "q /Pattern cs /P scn BT /T0 10 Tf 1 .2 0 1 10.7 140 Tm",
        "q 3 w /Pattern cs /P scn BT /T0 10 Tf 1 0 0 1 10 60 Tm",
        "q /G gs 0 0 500 170 re W n BT /T0 7 Tf 1 0 0 1 10 160 Tm",
        "q BT /T1 10 Tf 1 0 0 1 10 180 Tm",
        "/OC /Off BDC BT /T1 10 Tf 1 0 0 1 10 40 Tm",
        "q BT /T0 10 Tf 1 Tr .6 g 1 0 0 1 10 20 Tm",
    ];

    /// A page that shows every description of `glyphs`, one code each, three times in each of
    /// `settings`, in two fonts that differ in the resources their descriptions are read with and
    /// give the first two names to each other's descriptions.
    fn page(glyphs: &[&str], settings: &[&str]) -> Document {
        let mut objects: Vec<String> = Vec::new();
        let codes: String = (0..glyphs.len())
            .map(|at| char::from(b'a'.saturating_add(u8::try_from(at).expect("few glyphs"))))
            .collect();
        let mut content = String::new();
        for shown in settings {
            write!(
                content,
                "{shown} ({codes}) Tj ({codes}) Tj ({codes}) Tj ET "
            )
            .expect("written");
            let closed = if shown.starts_with('q') { "Q\n" } else { "\n" };
            let closed = if shown.starts_with("/OC") {
                "EMC\n"
            } else {
                closed
            };
            content.push_str(closed);
        }
        objects.push(
            "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [9 0 R] /D << /OFF [9 0 R] >> \
             >> >>"
                .to_owned(),
        );
        objects.push("<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned());
        objects.push(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 500 200] /Contents 4 0 R /Resources << \
             /Font << /T0 5 0 R /T1 6 0 R >> /ExtGState << /G 7 0 R >> /Pattern << /P 8 0 R >> \
             /Properties << /Off 9 0 R >> /XObject << /X 10 0 R >> /ColorSpace << /C /DeviceGray \
             >> >> >>"
                .to_owned(),
        );
        objects.push(stream("", &content));
        for (font, space) in [
            (0_usize, "[/Indexed /DeviceRGB 1 <ff000000ff00>]"),
            (1, "/DeviceGray"),
        ] {
            let mut described = String::new();
            let mut named = String::new();
            for at in 0..glyphs.len() {
                let of = if at < 2 { at ^ font } else { at };
                write!(described, "/g{at} {} 0 R ", of.saturating_add(12)).expect("written");
                write!(named, "/g{at} ").expect("written");
            }
            objects.push(format!(
                "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 8 8] /FontMatrix [.125 0 0 .125 0 0] \
                 /CharProcs << {described}>> /Encoding << /Type /Encoding /Differences [97 {named}] \
                 >> /FirstChar 97 /LastChar 110 /Widths [8 8 8 8 8 8 8 8 8 8 8 8 8 8] /Resources << \
                 /ColorSpace << /C {space} /Bad [/ICCBased 11 0 R] >> /ExtGState << /G 7 0 R >> /XObject << /X 10 0 R >> \
                 /Properties << /Off 9 0 R >> /Font << /T0 5 0 R >> >> >>"
            ));
        }
        objects.push("<< /ca .5 /BM /Multiply /AIS true >>".to_owned());
        objects.push(stream(
            "/PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 4 4] /XStep 4 /YStep 4 \
             /Resources << >>",
            "0 0 1 rg 0 0 2 2 re f 0 3 m 4 3 l S",
        ));
        objects.push("<< /Type /OCG /Name (Off) >>".to_owned());
        objects.push(stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 8 8]",
            "0 0 5 5 re f",
        ));
        objects.push(stream(
            "/N 3 /Alternate /DeviceRGB /Filter /ASCIIHexDecode",
            &profile_past_a_bound(),
        ));
        objects.extend(glyphs.iter().map(|glyph| stream("", glyph)));

        let mut file = String::from("%PDF-1.7\n");
        for (at, object) in objects.iter().enumerate() {
            write!(file, "{} 0 obj\n{object}\nendobj\n", at.saturating_add(1)).expect("written");
        }
        file.push_str("trailer << /Root 1 0 R >>\n");
        Document::open(file.into_bytes()).expect("the page opens")
    }

    /// An ICC profile whose one table states 255 points along each of three axes, which is more
    /// than is read of one, in hexadecimal.
    fn profile_past_a_bound() -> String {
        let nothing = |bytes| "00".repeat(bytes);
        let matrix = format!("00010000{}", nothing(12)).repeat(2) + "00010000";
        [
            "000000d0 00000000 02000000 6d6e7472 52474220 58595a20",
            &nothing(12),
            "61637370",
            &nothing(88),
            "00000001 41324230 00000090 00000040",
            "6d667432 00000000 0303ff00",
            &matrix,
            "0002 0002",
            &"0000ffff".repeat(3),
            ">",
        ]
        .concat()
    }

    fn stream(entries: &str, data: &str) -> String {
        format!(
            "<< {entries} /Length {} >>\nstream\n{data}\nendstream",
            data.len()
        )
    }

    /// The whole of what a page is read as, its display list command by command, its text, its
    /// notes and its charges, read once with glyphs remembered and once with every description
    /// interpreted at every show, which is how a page is read for a ledger. Every mark is on the
    /// page: a form off it is left out of a page that is read for no ledger.
    fn both(glyphs: &[&str], settings: &[&str]) -> (crate::Interpretation, crate::Interpretation) {
        let document = page(glyphs, settings);
        let shown = crate::Pages::new(&document).get(0).expect("the page");
        let remembered = crate::interpret(&document, &shown);
        let again = page(glyphs, settings);
        let shown = crate::Pages::new(&again).get(0).expect("the page");
        (
            remembered,
            crate::content::interpret_ledgered(&again, &shown).0,
        )
    }

    fn reading(glyph: &str) -> Option<Reading> {
        let document = Document::empty();
        let content = NestedContent::constructed(glyph.as_bytes().into(), String::new());
        let mut spaces = Dictionary::new();
        spaces.insert(
            Name::new(b"C".to_vec()),
            Object::Name(Name::new(b"DeviceGray".to_vec())),
        );
        spaces.insert(
            Name::new(b"Bad".to_vec()),
            Object::Array(vec![Object::Name(Name::new(b"Separation".to_vec()))].into()),
        );
        let mut resources = Dictionary::new();
        resources.insert(
            Name::new(b"ColorSpace".to_vec()),
            Object::Dictionary(spaces),
        );
        Reading::of(&document, &content, &resources)
    }

    #[test]
    fn what_a_reading_holds_is_the_closed_list() {
        for glyph in KEPT {
            assert!(reading(glyph).is_some(), "{glyph}");
        }
        for glyph in AS_WRITTEN {
            assert!(reading(glyph).is_none(), "{glyph}");
        }
    }

    /// §9.6.4's "the graphics state shall be inherited from the graphics state at the point of
    /// invocation of the text-showing operator": what a show takes from there is taken at each.
    #[test]
    fn a_page_of_remembered_glyphs_is_the_page_as_written() {
        let every: Vec<&str> = KEPT.into_iter().chain(AS_WRITTEN).collect();
        for (glyphs, shown) in [
            (&every[..14], &SHOWN[..]),
            (&every[7..], &SHOWN),
            (&KEPT, &SHOWN),
            (&KEPT, &["/OC /Off BDC BT /T0 10 Tf 1 0 0 1 10 40 Tm"]),
        ] {
            let (mut remembered, mut as_written) = both(glyphs, shown);
            let one = remembered.display_list.commands();
            let other = as_written.display_list.commands();
            assert_eq!(
                one.len() > 60,
                shown.len() > 1,
                "a page draws, or is hidden"
            );
            for (at, (one, other)) in one.iter().zip(other).enumerate() {
                assert_eq!(one, other, "command {at}");
            }
            assert_eq!(remembered.display_list, as_written.display_list);
            // The list was compared by what it states; printed, it also shows which of its memos
            // were asked for, and those a clone leaves behind.
            as_written.display_list = remembered.display_list.clone();
            remembered.display_list = remembered.display_list.clone();
            assert_eq!(format!("{remembered:?}"), format!("{as_written:?}"));
        }
    }

    /// A description is asked for by the object it is and the resources it is read with, and past
    /// the bound no more of them are kept.
    #[test]
    fn a_reading_is_recalled_for_its_own_object_and_resources() {
        let document = Document::empty();
        let content = NestedContent::constructed(INHERITS.as_bytes().into(), String::new());
        let mut resources = Dictionary::new();
        resources.insert(Name::new(b"Font".to_vec()), Object::Null);
        let mut others = Dictionary::new();
        others.insert(Name::new(b"Font".to_vec()), Object::Null);
        let (this, next) = (ObjectId::new(7, 0), ObjectId::new(8, 0));

        let mut readings = super::GlyphReadings::default();
        readings.note_shown(&document, this, &content, &resources);
        assert!(readings.recall(this, &resources).is_none(), "shown once");
        readings.note_shown(&document, this, &content, &resources);
        assert!(readings.recall(this, &resources).is_some());
        assert!(readings.recall(next, &resources).is_none());
        assert!(readings.recall(this, &others).is_none());

        readings.bytes = super::MOST_BYTES;
        readings.note_shown(&document, next, &content, &resources);
        readings.note_shown(&document, next, &content, &resources);
        assert!(readings.recall(next, &resources).is_none());
        assert_eq!(readings.met.len(), 1);
    }
}
