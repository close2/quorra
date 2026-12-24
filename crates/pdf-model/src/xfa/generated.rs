//! A page generated from an XFA form's template: `xfa-form`'s layout tree converted into this
//! program's display list (A1607, ADRs 4293 and 4294).
//!
//! The layout ([`xfa_form::layout`]) places every object in points from the page's top-left
//! corner, y down (XFA 3.3 pages 37 and 267). The display list is in ISO 32000-2's user space,
//! y up from the bottom-left (§8.3.2.3), which for a page of height `H` is the map `(x, y) → (x,
//! H − y)`; that map is the whole of the conversion's geometry.
//!
//! **What each node of the tree becomes**, in the order page 288 adds them, which is the order
//! they are drawn in:
//!
//! - the **page area** is the page: its extent, the `medium`'s size, is the list's page size, and
//!   a page area that states none is not converted ([`Unconverted::NoSize`]);
//! - a **content area**, a **container** and a **`draw`** are boxes, positioned as the layout
//!   placed them; a container's or a `draw`'s `border` and its `fill` are drawn under what it
//!   holds, and a `draw`'s `line`, `rectangle` or `arc` in its content region — the `drawing`
//!   module says how, page by page;
//! - a **text run** is its glyphs, each the outline of the face [`FormFonts`] measured the run with,
//!   its text shaped as the measure shaped it (Arabic joining, ADR 8318) and advanced by the same
//!   width the layout measured (§9.2.4), its baseline where the layout put it,
//!   and filled in the font's colour (page 734), an sRGB triple drawn as `DeviceRGB` draws one;
//!   a run that is a **rule leader**'s room is its rule, drawn in that colour across it (page 63,
//!   ADR 7941);
//! - a field's **widget** draws its own border about the region it fills, inside the field's, and
//!   a check box its outline and its mark (pages 38, 54 and 650–651); an **image** is decoded and
//!   drawn where its `aspect` maps it, or refused by name in [`Unpainted`] (pages 750–751), and a
//!   **barcode**'s symbol is filled where the layout placed its bars, or its refusal is said in
//!   [`Unpainted`] by name (chapter 12) — the `drawing` module says how;
//! - a **signature** widget is its frame alone (page 1517 leaves its content to the
//!   implementation); in a document whose `/Sig` field is signed, the state it displays (pages 496
//!   and 567) is declined by name (ADR 7781);
//! - an object that is not visible (`invisible`, page 732) is placed and not drawn.
//!
//! **Nothing on the launch path calls this.** A `/NeedsRendering` document shows the page its
//! producer wrote for processors that decline (CLAUDE.md's XFA amendment) until the slices make a
//! generated page complete; ADR 4294 says what switches it on, and [`switch::shown`] decides it.

use std::sync::Arc;

use pdf_render::{
    BlendMode, Color, Command, DisplayList, FillRule, Paint, Path, PathCommand, Point, Rect, Size,
    Transform,
};
use pdf_syntax::{Document, RepairClass};
use xfa_form::layout::{self, Layout, LayoutError, Remark};
use xfa_form::template::Font;

use super::MergeError;
use crate::forms_data::{MAX_FIELD_DEPTH, MAX_FIELDS};

mod drawing;
pub mod scripted;
pub mod switch;
use super::form_fonts::{Face, FaceSource, FormFonts, Set, Unset, Unsupplied, same_face};

/// Why a laid-out page was not converted.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unconverted {
    /// The page's page area states no size: its `medium` names neither edge (pages 780–781).
    #[error("the page area states no medium size")]
    NoSize,
    /// The layout made no page.
    #[error("the layout made no page")]
    NoPage,
    /// A pattern fill's clip would pass the most clips a display list numbers.
    #[error(transparent)]
    List(#[from] pdf_render::DisplayListError),
}

/// A text run's font that no face would load for, so its glyphs are not drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct Undrawn {
    /// The template's font.
    pub font: Font,
    /// The load's refusal.
    pub refusal: String,
}

/// An image or a barcode the conversion did not draw (XFA 3.3 pages 750–751 and chapter 12), and
/// why.
#[derive(Debug, Clone, PartialEq)]
pub struct Unpainted {
    /// The node that holds it.
    pub source: layout::Source,
    /// Why: an external `href` never fetched, a kind not decoded, the decoder's words, or a
    /// barcode's refusal.
    pub refusal: String,
}

/// One page converted: its display list, and what the conversion could not draw.
#[derive(Debug)]
pub struct Converted {
    /// The page.
    pub list: DisplayList,
    /// The fonts whose runs were not drawn, each once.
    pub undrawn: Vec<Undrawn>,
    /// The fonts runs were drawn in that `/AcroForm /DR` did not supply, each once, with what stood
    /// in.
    pub unsupplied: Vec<Unsupplied>,
    /// The images and barcodes not drawn, each with why.
    pub unpainted: Vec<Unpainted>,
    /// The repairs decoding the page's images made, each as its class, once.
    pub repaired: Vec<&'static RepairClass>,
}

/// Converts `page`, laid out with `fonts` as its measure, into a display list.
///
/// # Errors
///
/// [`Unconverted`]: the page has no page area, or its page area no size.
pub fn display_list(page: &layout::Page, fonts: &FormFonts<'_>) -> Result<Converted, Unconverted> {
    let sheet = page.nodes.first().ok_or(Unconverted::NoPage)?.extent;
    if sheet.w <= 0.0 || sheet.h <= 0.0 {
        return Err(Unconverted::NoSize);
    }
    let height = sheet.h;
    let mut list = DisplayList::new(Size::new(narrow(sheet.w), narrow(height)));
    list.set_content_clip(Rect::from_corners(
        Point::new(0.0, 0.0),
        Point::new(narrow(sheet.w), narrow(height)),
    ));
    let mut undrawn: Vec<Undrawn> = Vec::new();
    let mut unsupplied: Vec<Unsupplied> = Vec::new();
    let mut unpainted: Vec<Unpainted> = Vec::new();
    let mut repaired: Vec<&'static RepairClass> = Vec::new();
    let mut pictures = drawing::Pictures::new();
    for (at, node) in page
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, node)| node.visible)
    {
        let place = page
            .matrix(at)
            .map_or(Transform::IDENTITY, |matrix| turned(matrix, height));
        let painted = drawing::node(&mut list, node, height, place, &mut pictures)?;
        if let Some(refusal) = painted.refused {
            unpainted.push(Unpainted {
                source: node.source,
                refusal,
            });
        }
        for class in painted.repaired {
            if !repaired.iter().any(|kept| kept.name == class.name) {
                repaired.push(class);
            }
        }
        for run in &node.text {
            if let Some(rule) = run.rule {
                leader_rule(&mut list, run, rule, (height, place));
                continue;
            }
            if run.text.is_empty() {
                blank_run(&mut list, run, (height, place));
                continue;
            }
            let face = match fonts.face(&run.font) {
                Ok(face) => face,
                Err(refusal) => {
                    if !undrawn.iter().any(|kept| kept.font == run.font) {
                        undrawn.push(Undrawn {
                            font: run.font.clone(),
                            refusal,
                        });
                    }
                    continue;
                }
            };
            if !matches!(face.source, FaceSource::Supplied { .. })
                && !unsupplied
                    .iter()
                    .any(|kept| same_face(&kept.font, &run.font))
            {
                unsupplied.push(Unsupplied {
                    font: run.font.clone(),
                    source: face.source.clone(),
                });
            }
            text_run(&mut list, fonts, &face, run, (height, place));
        }
    }
    for lent in fonts.supplemented() {
        // A character another typeface's face lent is said beside the font's own stand-in, each
        // lender once (ADRs 8446, 8477).
        let other_typeface = matches!(
            lent.source,
            FaceSource::Lent { .. } | FaceSource::Installed { .. }
        );
        if !unsupplied.iter().any(|kept| {
            same_face(&kept.font, &lent.font) && (!other_typeface || kept.source == lent.source)
        }) {
            unsupplied.push(lent);
        }
    }
    Ok(Converted {
        list,
        undrawn,
        unsupplied,
        unpainted,
        repaired,
    })
}

/// `run`'s glyphs drawn in its colour, each in the face [`FormFonts::glyphs`] reached it in, widened
/// by the font's `horizontal_scale`, heightened by its `vertical_scale`, followed by its
/// `letter_spacing` and kerned by its face's pairs as they were measured ([`FormFonts::set`];
/// pages 741–742, 1202 and 1204; ADRs 8375, 8405 and 8445), and then its decorations; glyphs and
/// decorations together raised by the font's `baseline_shift` (page 741).
fn text_run(
    list: &mut DisplayList,
    fonts: &FormFonts<'_>,
    face: &Face,
    run: &layout::TextRun,
    (height, place): (f64, Transform),
) {
    let paint = Paint::Solid(colour(run.font.colour));
    let size = run.font.size;
    // The list is y up, so raising the run is drawing it as though the area were that much
    // taller above it.
    let height = height + run.font.baseline_shift;
    let mut pen = run.x;
    let mut words = Words::default();
    for drawn in displayed(fonts, face, run) {
        // A pair's room lies between a glyph and the one after it in logical order, which in a
        // run read right to left is displayed before it.
        if run.right_to_left {
            pen += drawn.kern;
        }
        words.at(pen, drawn.glyph.character.is_whitespace());
        if let Some(outline) = drawn.glyph.face.outline(drawn.glyph.code) {
            list.push(glyph(
                outline,
                Transform::new(
                    narrow(size * run.font.horizontal_scale),
                    0.0,
                    0.0,
                    narrow(size * run.font.vertical_scale),
                    narrow(pen + drawn.shift),
                    narrow(height - run.baseline),
                )
                .then(place),
                paint.clone(),
            ));
        }
        pen += drawn.advance;
        if !run.right_to_left {
            pen += drawn.kern;
        }
    }
    let words = words.ended(pen);
    decorate(list, run, (&words, (run.x, pen)), (height, place), &paint);
}

/// The lines that cross a spread line's blank region, `run`, which holds no text (page 744's
/// `all`: "The rendered line extends across word breaks").
fn blank_run(list: &mut DisplayList, run: &layout::TextRun, (height, place): (f64, Transform)) {
    let paint = Paint::Solid(colour(run.font.colour));
    let whole = (run.x, run.x + run.advance);
    let height = height + run.font.baseline_shift;
    decorate(list, run, (&[], whole), (height, place), &paint);
}

/// The words of a run, each from where it starts to where it ends: the stretches a line whose
/// period is `word` is drawn along (page 744, and chapter 27's `word` and `double word`, page
/// 1208).
#[derive(Default)]
struct Words {
    spans: Vec<(f64, f64)>,
    open: Option<f64>,
}

impl Words {
    /// A character drawn at `pen`: white space closes the word before it.
    fn at(&mut self, pen: f64, space: bool) {
        if space {
            if let Some(from) = self.open.take() {
                self.spans.push((from, pen));
            }
        } else if self.open.is_none() {
            self.open = Some(pen);
        }
    }

    /// The words, the run ending at `pen`.
    fn ended(mut self, pen: f64) -> Vec<(f64, f64)> {
        if let Some(from) = self.open.take() {
            self.spans.push((from, pen));
        }
        self.spans
    }
}

/// `run`'s glyphs in the order they are drawn, left to right, each with the stored character it
/// came from and how it is set: its text shaped as [`FormFonts::glyphs`] shapes it (ADR 8318) and
/// set as [`FormFonts::set`] sets it, and a right-to-left run (XFA 3.3 page 57) drawn from its
/// right end, UAX #9's rule L2 displaying its characters last first and rule L4 each by its
/// mirrored glyph (ADR 8293).
fn displayed(fonts: &FormFonts<'_>, face: &Face, run: &layout::TextRun) -> Vec<Set> {
    let mut glyphs = fonts.set(
        &run.font,
        face,
        &run.text,
        run.right_to_left,
        &run.neighbours,
    );
    if run.right_to_left {
        glyphs.reverse();
    }
    glyphs
}

/// `run`'s underline, line through and overline, filled in its colour, each along the whole run or
/// along each of its words by its period: page 1208 has underlining "rendered on the baseline in
/// the same color as the associated text", and no page states a line's offset or thickness. These
/// are the program's one choice for decorations (ADR 1634, the constants beside
/// [`crate::rich_text`]'s layout): the underline's top a tenth of an em below the baseline, a second
/// line a tenth of an em below the first, a line through at 0.28 em above the baseline, each a
/// twentieth of an em thick (ADR 7845); a second line through a tenth of an em above the first, and
/// an overline at [`OVERLINE_ABOVE`], its second line as far above it (ADR 9579).
fn decorate(
    list: &mut DisplayList,
    run: &layout::TextRun,
    (words, whole): (&[(f64, f64)], (f64, f64)),
    (height, place): (f64, Transform),
    paint: &Paint,
) {
    use crate::rich_text::layout::{
        DECORATION_THICKNESS, LINE_THROUGH_ABOVE, SECOND_UNDERLINE_BELOW, UNDERLINE_BELOW,
    };
    let size = run.font.size;
    let thickness = f64::from(DECORATION_THICKNESS);
    let apart = f64::from(SECOND_UNDERLINE_BELOW);
    // The list is y up from the page's bottom; the layout's baseline is y down from its top.
    let base = height - run.baseline;
    let whole = [whole];
    // Each kind's first line, by its top in ems above the baseline, and where the next one lies.
    let lines = [
        (
            run.decoration.underline,
            -f64::from(UNDERLINE_BELOW),
            -apart,
        ),
        (
            run.decoration.line_through,
            f64::from(LINE_THROUGH_ABOVE) + thickness,
            apart,
        ),
        (run.decoration.overline, OVERLINE_ABOVE + thickness, apart),
    ];
    for (line, top, apart) in lines {
        let spans = if line.by_word { words } else { &whole };
        for number in 0..line.count {
            let top = base + apart.mul_add(f64::from(number), top) * size;
            for &span in spans {
                bar(list, span, (top, thickness * size), place, paint);
            }
        }
    }
}

/// Where an overline's lower edge lies above the baseline, in ems. **A choice**, the pages stating
/// none: above the capitals and ascenders of a Latin face, and inside its em.
const OVERLINE_ABOVE: f64 = 0.85;

/// The rule a tab leader draws across `run`, its room (page 63: "drawn in the current text
/// color"), with the choices ADR 1660 made for the same leader in a field's rich text, where the
/// pages state none: the rule is centred on the baseline, as thick as an underline where the stop
/// states no `ruleThickness`; a dash is two thicknesses long in a cycle of four, a dot a square
/// one thickness across in a cycle of two; and the cycles are whole ones on the grid the layout
/// names, from the margin or from the page's edge (page 65: "The XFA processor does not render
/// these partial cycles"), so that leaders on different lines line up.
fn leader_rule(
    list: &mut DisplayList,
    run: &layout::TextRun,
    rule: layout::LeaderRule,
    (height, place): (f64, Transform),
) {
    use crate::rich_text::layout::{DASH_CYCLE, DECORATION_THICKNESS, DOT_CYCLE};
    use xfa_form::rich_text::style::RuleStyle;
    let size = run.font.size;
    // not a repair: page 64 makes `ruleThickness` optional and states no default; the underline's
    //   thickness stands in, as ADR 1660 chose for a field's rich text.
    let thickness = rule
        .thickness
        .unwrap_or(f64::from(DECORATION_THICKNESS) * size);
    let (from, to) = (run.x, run.x + run.advance);
    if !thickness.is_finite() || thickness <= 0.0 || !from.is_finite() || !to.is_finite() {
        return;
    }
    if to <= from {
        return;
    }
    let origin = from - rule.from_grid;
    let cycles = |cycle: f64, piece: f64| -> Vec<(f64, f64)> {
        let mut index = ((from - origin) / cycle - CYCLE_SLACK).ceil();
        let mut pieces = Vec::new();
        while origin + (index + 1.0) * cycle <= to + CYCLE_SLACK && pieces.len() < MOST_CYCLES {
            let at = origin + index * cycle;
            pieces.push((at, at + piece));
            index += 1.0;
        }
        pieces
    };
    let pieces = match rule.style {
        RuleStyle::Solid => vec![(from, to)],
        RuleStyle::Dashed => {
            let cycle = f64::from(DASH_CYCLE) * thickness;
            cycles(cycle, cycle / 2.0)
        }
        RuleStyle::Dotted => cycles(f64::from(DOT_CYCLE) * thickness, thickness),
    };
    let top = height - run.baseline + thickness / 2.0;
    let paint = Paint::Solid(colour(run.font.colour));
    for piece in pieces {
        bar(list, piece, (top, thickness), place, &paint);
    }
}

/// How far past the room a cycle may reach and still be whole, for a sum's rounding.
const CYCLE_SLACK: f64 = 1e-6;

/// The most dashes or dots one rule leader is drawn in: a page's width over the thinnest rule's
/// cycle is far below it, and a hair's thickness is not a reason to draw a million pieces.
const MOST_CYCLES: usize = 4096;

/// A bar from `from` to `to` whose top lies at `top`, `thickness` deep, filled with `paint` under
/// `place`, its node's turn: one of a run's decoration lines or a piece of a rule leader.
fn bar(
    list: &mut DisplayList,
    (from, to): (f64, f64),
    (top, thickness): (f64, f64),
    place: Transform,
    paint: &Paint,
) {
    if to <= from {
        return;
    }
    let corners = [
        (from, top),
        (to, top),
        (to, top - thickness),
        (from, top - thickness),
    ];
    let mut path = Path::new();
    for (at, (x, y)) in corners.into_iter().enumerate() {
        let corner = Point::new(narrow(x), narrow(y));
        path.push(if at == 0 {
            PathCommand::MoveTo(corner)
        } else {
            PathCommand::LineTo(corner)
        });
    }
    path.push(PathCommand::Close);
    list.push(Command::Fill {
        path: Arc::new(path),
        transform: place,
        fill_rule: FillRule::NonZero,
        paint: paint.clone(),
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    });
}

/// A node's turn, `matrix` on the layout's coordinates (XFA 3.3 pages 55 and 732), as a map of the
/// list's user space on a page `height` points tall: out of user space into the layout's y-down
/// coordinates, turned, and back.
fn turned(matrix: layout::Matrix, height: f64) -> Transform {
    let flip = Transform::new(1.0, 0.0, 0.0, -1.0, 0.0, narrow(height));
    let layout::Matrix { a, b, c, d, e, f } = matrix;
    let turn = Transform::new(
        narrow(a),
        narrow(b),
        narrow(c),
        narrow(d),
        narrow(e),
        narrow(f),
    );
    flip.then(turn).then(flip)
}

/// A glyph's outline, in ems, filled by the non-zero rule as §9.7.2's glyphs are.
fn glyph(path: Arc<Path>, transform: Transform, paint: Paint) -> Command {
    Command::Fill {
        path,
        transform,
        fill_rule: FillRule::NonZero,
        paint,
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    }
}

/// Page 656's sRGB components, 0 to 255, as the list's opaque colour.
fn colour([red, green, blue]: [u8; 3]) -> Color {
    let unit = |component: u8| f32::from(component) / 255.0;
    Color {
        r: unit(red),
        g: unit(green),
        b: unit(blue),
        a: 1.0,
    }
}

/// Narrows a length in points to the precision the display list carries.
fn narrow(value: f64) -> f32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a page's lengths are bounded by its medium, far inside f32's range"
    )]
    {
        value as f32
    }
}

/// Page one generated from a document's XFA resource, and everything said on the way.
#[derive(Debug)]
pub struct Generated {
    /// The page.
    pub list: DisplayList,
    /// What the layout declined to place, each by name.
    pub declined: Vec<Remark>,
    /// What the layout warned of (page 277).
    pub warned: Vec<Remark>,
    /// The typefaces `/AcroForm /DR` did not supply, with the face that stood in.
    pub unsupplied: Vec<Unsupplied>,
    /// The characters a face had no code for.
    pub unset: Vec<Unset>,
    /// The fonts no face loaded for.
    pub undrawn: Vec<Undrawn>,
    /// The images not drawn, each with why.
    pub unpainted: Vec<Unpainted>,
    /// The repairs decoding the page's images made, each as its class, once; [`page_one`] has
    /// recorded each on the document.
    pub repaired: Vec<&'static RepairClass>,
    /// The containers whose `initialize` or `docReady` script sets a presence, which no script
    /// run left as the template states it ([`scripted`], A2569).
    pub scripted: Vec<scripted::Scripted>,
}

/// Why page one was not generated.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum GenerateError {
    /// The template would not read, or the merge refused.
    #[error(transparent)]
    Merge(#[from] MergeError),
    /// The layout refused.
    #[error(transparent)]
    Layout(#[from] LayoutError),
    /// The page laid out was not converted.
    #[error(transparent)]
    Unconverted(#[from] Unconverted),
}

/// Page one of `document`'s XFA form: the resource read and merged (chapter 4), laid out from
/// its first content area (page 288) with `/AcroForm /DR`'s fonts as the measure, and converted.
/// `None` where the document states no XFA resource in either of §K.2's forms.
///
/// No script runs: the reader's level `off` is the default, and at it page one is laid out from
/// the template and the data alone (`doc/todo/78` section 5). The scripts that would have set a
/// presence before the page is shown are named in [`Generated::scripted`], for the switch.
///
/// # Errors
///
/// [`GenerateError`]: the merge, the layout or the conversion refused.
pub fn page_one(document: &Document) -> Option<Result<Generated, GenerateError>> {
    let merged = super::merged_with_template(document)?;
    Some(
        merged
            .map_err(GenerateError::from)
            .and_then(|(template, form, locales)| {
                let fonts = FormFonts::new(document);
                let layout = layout::lay_out(&template, &form, &locales, &fonts)?;
                let mut page = generated(&layout, &fonts)?;
                page.scripted = scripted::presence_scripts(&template, &form);
                // The image's data may be the template's or the data's, and the conversion keeps
                // neither stream, so the repair is recorded at the file as a whole.
                for class in &page.repaired {
                    document.record_repair(class, pdf_syntax::Site::WholeFile);
                }
                if !layout.signatures.is_empty() && signed(document) {
                    page.declined
                        .extend(layout.signatures.iter().map(|name| Remark {
                            object: name.clone(),
                            what: SIGNED_VISIBLY,
                        }));
                }
                Ok(page)
            }),
    )
}

/// A signature widget in a document holding a visible signed signature. XFA 3.3 page 499 leaves how
/// the widget shows the signed state "implementation-defined"; ISO 32000-2 §12.7.5.5: the widget
/// annotation's appearance "defines the field's visual appearance on the page", and this page does
/// not draw a PDF appearance stream in an XFA widget's region (ADRs 8750, 8815).
const SIGNED_VISIBLY: &str = "is a signature widget in a document that holds a visible signed \
                              signature, whose signed state pages 496 and 567 say the widget \
                              displays and whose widget annotation's appearance stream shows it \
                              (ISO 32000-2 §12.7.5.5), which this page does not draw; its frame \
                              alone is drawn";

/// Whether `document`'s interactive form holds a signed signature field that has a visual
/// appearance: a field whose type, inherited (§12.7.4.1, Table 226), is `/Sig`, whose `/V` is a
/// signature dictionary (§12.7.5.5, Table 234), and whose widget §12.7.5.5 does not make not
/// visible ([`visible`]). XFA's signature widget displays this state (XFA 3.3 pages 496 and 567),
/// and the form's data never holds it (page 567); an invisible signature has no appearance for
/// any widget to display, so its widget is its frame (ADR 8750). The walk is bounded by the
/// field tree's depth and count as the forms data reader's is; a cycle is visited once.
fn signed(document: &Document) -> bool {
    // not a repair: a document with no readable catalog or form holds no signature field.
    let Ok(catalog) = document.catalog() else {
        return false;
    };
    let form = document.get_key(&catalog, "AcroForm");
    let fields = form.as_dict().map(|form| document.get_key(form, "Fields"));
    let Some(roots) = fields.as_ref().and_then(pdf_syntax::Object::as_array) else {
        return false;
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut pending: Vec<(pdf_syntax::Object, bool, usize)> = roots
        .iter()
        .map(|field| (field.clone(), false, 0))
        .collect();
    while let Some((field, inherited, depth)) = pending.pop() {
        // not a repair: a tree past the forms data reader's bounds is read no further, and what
        //   it was not read for is not answered as signed; the frame drawn is the same either way.
        if seen.len() >= MAX_FIELDS || depth > MAX_FIELD_DEPTH {
            return false;
        }
        if let Some(id) = field.as_reference()
            && !seen.insert(id)
        {
            continue;
        }
        let resolved = document.resolve(&field);
        let Some(dict) = resolved.as_dict() else {
            continue;
        };
        let kind = document.get_key(dict, "FT");
        let signature = kind
            .as_name()
            .map_or(inherited, |kind| kind.as_bytes() == b"Sig");
        let kids = document.get_key(dict, "Kids");
        let kids = kids.as_array();
        if signature && document.get_key(dict, "V").as_dict().is_some() {
            // §12.5.6.19: a field with one widget may be merged with it; otherwise its widget is
            // its kid, and §12.7.5.5 says "signature fields shall never refer to more than one
            // annotation".
            let widgets = kids.map_or_default(|kids| {
                kids.iter()
                    .filter_map(|kid| document.resolve(kid).as_dict().cloned())
                    .collect::<Vec<_>>()
            });
            if visible(document, dict) || widgets.iter().any(|widget| visible(document, widget)) {
                return true;
            }
            continue;
        }
        if let Some(kids) = kids {
            pending.extend(
                kids.iter()
                    .map(|kid| (kid.clone(), signature, depth.saturating_add(1))),
            );
        }
    }
    false
}

/// Whether the widget annotation `widget` is visible by ISO 32000-2 §12.7.5.5: "Signature fields
/// that are not intended to be visible shall have an annotation rectangle that has zero height and
/// width. PDF processors shall treat such signatures as not visible." It treats them so, too,
/// where Table 167's `Hidden` or `NoView` is set in `/F`. A dictionary with no `/Rect` is no widget (Table 166 requires one), and is not visible.
fn visible(document: &Document, widget: &pdf_syntax::Dictionary) -> bool {
    /// Table 167's `Hidden` (bit 2) and `NoView` (bit 6).
    const HIDDEN_OR_NO_VIEW: i64 = (1 << 1) | (1 << 5);
    let rect = document.get_key(widget, "Rect");
    let corners: Vec<f64> = rect.as_array().map_or_default(|rect| {
        rect.iter()
            // Each value's meaning is its place, so nothing is read past one that is no number.
            .map_while(|n| document.resolve(n).as_number())
            .collect()
    });
    let [x0, y0, x1, y1] = corners.as_slice() else {
        return false;
    };
    // not a repair: Table 166 gives `/F` the default value 0, no flag set.
    let flags = document.get_key(widget, "F").as_integer().unwrap_or(0);
    let empty = (x1 - x0).abs() <= 0.0 && (y1 - y0).abs() <= 0.0;
    !empty && flags & HIDDEN_OR_NO_VIEW == 0
}

/// Converts `layout`'s first page, laid out with `fonts`. Its [`Generated::scripted`] is empty:
/// the scripts are the Form DOM's, which [`page_one`] reads.
///
/// # Errors
///
/// [`GenerateError::Unconverted`]: the layout made no page, or one with no size.
pub fn generated(layout: &Layout, fonts: &FormFonts<'_>) -> Result<Generated, GenerateError> {
    let page = layout.pages.first().ok_or(Unconverted::NoPage)?;
    let converted = display_list(page, fonts)?;
    Ok(Generated {
        list: converted.list,
        declined: layout.declined.clone(),
        warned: layout.warned.clone(),
        unsupplied: converted.unsupplied,
        unset: fonts.unset(),
        undrawn: converted.undrawn,
        unpainted: converted.unpainted,
        repaired: converted.repaired,
        scripted: Vec::new(),
    })
}

#[cfg(test)]
mod tests;
