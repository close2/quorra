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
//!   advanced by the same width the layout measured (§9.2.4), its baseline where the layout put it,
//!   and filled in the font's colour (page 734), an sRGB triple drawn as `DeviceRGB` draws one;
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
    BlendMode, Color, Command, DisplayList, FillRule, Paint, Point, Rect, Size, Transform,
};
use pdf_syntax::Document;
use xfa_form::layout::{self, Layout, LayoutError, Remark};
use xfa_form::template::Font;

use super::MergeError;
use crate::forms_data::{MAX_FIELD_DEPTH, MAX_FIELDS};

mod drawing;
pub mod switch;
use super::form_fonts::{FaceSource, FormFonts, Unset, Unsupplied, same_face};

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
    for node in page.nodes.iter().filter(|node| node.visible) {
        if let Some(refusal) = drawing::node(&mut list, node, height)? {
            unpainted.push(Unpainted {
                source: node.source,
                refusal,
            });
        }
        for run in &node.text {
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
            let paint = Paint::Solid(colour(run.font.colour));
            let size = run.font.size;
            let mut pen = run.x;
            for character in run.text.chars() {
                let Some(code) = fonts.code(&run.font, &face, character) else {
                    continue;
                };
                if let Some(outline) = face.font.outline(code) {
                    list.push(glyph(
                        outline,
                        Transform::new(
                            narrow(size),
                            0.0,
                            0.0,
                            narrow(size),
                            narrow(pen),
                            narrow(height - run.baseline),
                        ),
                        paint.clone(),
                    ));
                }
                pen += f64::from(face.font.advance(code)) * size;
            }
        }
    }
    Ok(Converted {
        list,
        undrawn,
        unsupplied,
        unpainted,
    })
}

/// A glyph's outline, in ems, filled by the non-zero rule as §9.7.2's glyphs are.
fn glyph(path: Arc<pdf_render::Path>, transform: Transform, paint: Paint) -> Command {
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
/// the template and the data alone (`doc/todo/78` section 5).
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
                if !layout.signatures.is_empty() && signed(document) {
                    page.declined
                        .extend(layout.signatures.iter().map(|name| Remark {
                            object: name.clone(),
                            what: "is a signature widget in a document that holds a signature, \
                                   whose signed state pages 496 and 567 say the widget displays \
                                   and no page draws; its frame alone is drawn",
                        }));
                }
                Ok(page)
            }),
    )
}

/// Whether `document`'s interactive form holds a signed signature field: a field whose type,
/// inherited (§12.7.4.1, Table 226), is `/Sig` and whose `/V` is a signature dictionary
/// (§12.7.5.5, Table 234). XFA's signature widget displays this state (XFA 3.3 pages 496 and
/// 567), and the form's data never holds it (page 567). The walk is bounded by the field tree's
/// depth and count as the forms data reader's is; a cycle is visited once.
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
        if signature && document.get_key(dict, "V").as_dict().is_some() {
            return true;
        }
        if let Some(kids) = document.get_key(dict, "Kids").as_array() {
            pending.extend(
                kids.iter()
                    .map(|kid| (kid.clone(), signature, depth.saturating_add(1))),
            );
        }
    }
    false
}

/// Converts `layout`'s first page, laid out with `fonts`.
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
    })
}

#[cfg(test)]
mod tests;
