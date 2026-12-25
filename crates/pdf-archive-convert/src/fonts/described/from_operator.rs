//! A simple font stating no `/FontDescriptor`, given the program the operator named for it with
//! `--font` and a descriptor measured off that program (`doc/adr/10101`).
//!
//! ISO 19005-2 section 6.2.11.4.1 and ISO 19005-4 section 6.2.10.4.1 ask for the program of every
//! font shown, and ISO 32000-2 §9.6.2.1's Table 109 carries it in the font's descriptor. A font that
//! states no descriptor is given one here, whichever face goes in: the descriptor says what
//! Table 120 asks of the program beside it, so it is read off that program. What the window drew the
//! font from has no part in it. The outlines are the operator's statement, and the font as written is
//! held to two things only: every shown code selects the glyph §9.6.5's route selects in the
//! operator's face, and every code advances as the window advanced it.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use pdf_archive::survey::SelectedFont;
use pdf_font::LoadedFont;
use pdf_font::substitute::{Family, Format};
use pdf_syntax::Document;
use pdf_syntax::object::{Name, Object};

use super::super::super::decision::{Because, Loss, Losses};
use super::super::super::prepare::Spare;
use super::super::{
    Face, FaceWidths, MetricRoute, NO_SPARE_OBJECT, SUPPLIED_FACE_NOT_READ, SubstitutedFont,
    Substitutes, base_font, face_widths, gains, key_for, name_of, no_row, proves,
    renamed_modified_face, selected,
};
use super::from_machine::program_written;
use super::{
    Described, Measured, Restated, layout_of, operator_glyphs_selected, restated_encoding,
    restated_entries, truetype_encoding,
};

/// Embeds `program`, which the operator named `named`, for `used`, with a descriptor of its own.
///
/// # Errors
///
/// [`Because::NotBuiltYet`] where the program is in no format Table 124 admits, its advances cannot
/// be restated to the file's or its extents measured, no object is spare, or the font as written
/// does not read back to the face's glyphs at the file's advances.
#[expect(
    clippy::too_many_lines,
    reason = "one font's substitution, its record written field by field as `SubstitutedFont` \
              states it, beside the steps that fill it"
)]
pub(in crate::fonts) fn described_from_operator(
    document: &Document,
    used: &SelectedFont,
    spare: &mut Spare,
    substitutes: &mut Substitutes,
    (named, program): (String, &Arc<[u8]>),
) -> Result<(), Because> {
    let requested = base_font(document, &used.dict);
    let stated_subtype = name_of(document, &used.dict, "Subtype").unwrap_or_default();
    let layout = layout_of(document, used, &stated_subtype, &requested)?;
    let source = LoadedFont::load(document, &used.dict, &used.name)
        .map_err(|error| Because::not_built_yet_from(super::super::FONT_NOT_READ, error))?;
    let supplied =
        pdf_font::standard::supplied_face(document, &used.dict, &used.name, Arc::clone(program))
            .map_err(|error| Because::not_built_yet_from(SUPPLIED_FACE_NOT_READ, error))?;
    let request = supplied.request;
    let face = Face::Supplied(supplied, named);
    let FaceWidths { widths, route, .. } = face_widths(&source, &face, used, (&[], false))?;
    let program = if route == MetricRoute::RestatedProgram {
        let restated = pdf_font::restate::with_widths(face.program(), face.format(), &widths)
            .map_err(|error| Because::not_built_yet_from(NOT_RESTATABLE, error))?;
        Cow::Owned(renamed_modified_face(
            &restated,
            face.format(),
            face.authority(),
        )?)
    } else {
        Cow::Borrowed(face.program())
    };
    proves(&program, face.format(), &widths, &BTreeMap::new())?;

    // Table 124 carries `glyf` outlines under a `TrueType` dictionary and `CFF ` ones under a
    // `Type1` one, so the dictionary's kind follows the program.
    let compact =
        face.format() == Format::BareCff || pdf_font::embed::has_cff_outlines(face.program());
    let subtype = if compact { "Type1" } else { "TrueType" };
    let row = key_for(subtype, &program)
        .ok_or_else(|| Because::NotBuiltYet(no_row(subtype, face.format(), &program)))?;
    let latin = !matches!(request.family, Family::Symbol | Family::ZapfDingbats);
    let measured = match face.format() {
        Format::BareCff => Measured::of_cff(face.program(), latin),
        _ => Measured::of_sfnt(face.program(), latin),
    }
    .ok_or(Because::NotBuiltYet(NOT_MEASURED))?;
    // §9.6.5.1 gives a `Type1` font without an encoding its program's built-in one, which need not
    // be the one the file's codes are read by, so the names they are read by are stated.
    let encoding = if !compact {
        truetype_encoding(document, &used.dict, &source)
    } else if document.get_key(&used.dict, "Encoding").is_null() {
        Some(restated_encoding(&source, None, &BTreeMap::new()))
    } else {
        None
    };
    let restated_names = encoding.is_some();
    let descriptor_at = spare
        .take(document)
        .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
    // The name the operator named the font by, as the file spells it.
    let font_name = document
        .get_key(&used.dict, "BaseFont")
        .as_name()
        .map_or_else(
            || requested.as_bytes().to_vec(),
            |name| name.as_bytes().to_vec(),
        );
    let mut descriptor = measured.descriptor(&font_name, request, None);
    let entries = restated_entries(
        document,
        used,
        &Restated {
            descriptor_at,
            subtype,
            stated_subtype: &stated_subtype,
            font_name: &font_name,
            layout: &layout,
        },
        encoding,
        &source,
    );
    operator_glyphs_selected(
        document,
        used,
        (&source, &|byte| face.glyph(byte)),
        row,
        (&entries, &descriptor),
        &program,
    )?;

    let program_at = program_written(
        document,
        row,
        (&program, face.program()),
        spare,
        substitutes,
    )?;
    descriptor.insert(Name::new(row.key.as_bytes()), Object::Reference(program_at));
    substitutes
        .written
        .insert(descriptor_at, Object::Dictionary(descriptor));
    gains(document, used, entries, spare, substitutes)?;
    // The shapes are the operator's to state and cost nothing; the widths of a font stating none
    // are this viewer's whichever face they are written beside.
    let losses = if layout.is_this_viewers() {
        Losses::one(Loss::LayoutFromThisViewer)
    } else {
        Losses::default()
    };
    substitutes.done.push(SubstitutedFont {
        resource: used.name.clone(),
        requested,
        face: face.describe(),
        authority: face.authority(),
        route,
        described: Some(match (compact, restated_names) {
            (true, false) => Described::Type1,
            (true, true) => Described::Type1EncodingRestated,
            (false, false) => Described::TrueType,
            (false, true) => Described::TrueTypeEncodingRestated,
        }),
        losses,
        fitting: None,
        empty_glyphs: Vec::new(),
        unreached_glyphs: Vec::new(),
        empty_cids: Vec::new(),
        descendant_written: false,
        twin_codes: Vec::new(),
        cut_program: None,
        machine_face_left: None,
        font: selected(used),
    });
    Ok(())
}

/// Why an operator's face whose advances cannot be restated is not embedded.
const NOT_RESTATABLE: &str = "the font program named with --font would have to have its advances \
     restated to the widths this file states, as ISO 19005-2 section 6.2.11.5 asks, and one of its \
     glyphs states its advance in a place pdf_font::restate does not rewrite";

/// Why an operator's face no descriptor could be measured off is not embedded.
const NOT_MEASURED: &str = "the font program named with --font could not be read for the bounding \
     box, italic angle and glyph extents ISO 32000-2 \u{a7}9.8.1's Table 120 requires of the \
     descriptor this conversion would write beside it";
