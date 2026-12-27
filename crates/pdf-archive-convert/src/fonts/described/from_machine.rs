//! A simple font that states no descriptor, given the machine's face the window drew it from
//! (`doc/questions/A2746`, ADR 10019).
//!
//! ISO 32000-2 §9.6.2.1's Table 109 lets one of the fourteen standard fonts state neither
//! `/FontDescriptor` nor `/Widths`, and real files leave them out of other fonts too. ISO 19005-2
//! section 6.2.11.4.1 asks an embedded program of each all the same. Where the window drew the font
//! from a face of the machine's (ADR 0270), that face is the one that shows what the window showed.
//! So it goes in as it does over a file's own descriptor (ADR 2773), and the descriptor written here
//! is measured off it, as [`super::describe`] measures the shipped face's off that one:
//!
//! - its advances are restated to the ones the window laid the text out by, where they differ;
//! - the scale the window fitted it by is written into its outlines, where it was fitted
//!   (ADR 2769);
//! - Table 124 decides the dictionary's kind from the face: `Type1` over Compact Font Format
//!   outlines, `TrueType` over `glyf` ones;
//! - the whole is loaded back and held to the window's drawing, code by code, before it is written.
//!
//! The face this program ships for the font is asked only what it is, so a font of characters that
//! face has none of goes in all the same.
//!
//! Anything that does not hold is a refusal of this route alone: [`super::describe`] then takes the
//! pack's face or the shipped one, at the loss `machine-face`.

use std::borrow::Cow;
use std::collections::BTreeMap;

use pdf_archive::survey::SelectedFont;
use pdf_font::LoadedFont;
use pdf_font::substitute::{Family, Format};
use pdf_syntax::Document;
use pdf_syntax::object::{Object, ObjectId};

use super::super::super::decision::{Because, Loss, Losses};
use super::super::super::prepare::Spare;
use super::super::{
    FaceAuthority, FaceWidths, Fitting, MACHINE_FACE_NOT_RESTATABLE, MetricRoute, NO_SPARE_OBJECT,
    PROGRAM_NOT_ENCODED, SubstitutedFont, Substitutes, Table124, base_font, face_widths, gains,
    key_for, machine_face, name_of, no_row, notices, program_stream, proves, renamed_modified_face,
    selected, shared_programs, subtype_dictionary,
};
use super::{
    Described, Drawn, HeldTo, Measured, PROGRAM_NOT_MEASURED, Restated, layout_of, proved,
    restated_encoding, restated_entries, truetype_encoding, with_the_fitting, written_within,
};

/// Embeds the machine's face the window drew `used` from, with a descriptor of its own;
/// `Ok(false)` where the window drew none, or one whose licence or container keeps it out.
///
/// # Errors
///
/// [`Because::NotBuiltYet`] where the face's advances cannot be restated or measured, or the font as
/// written does not read back to the window's drawing.
#[expect(
    clippy::too_many_lines,
    reason = "one font's substitution, its record written field by field as `SubstitutedFont` \
              states it, beside the steps that fill it"
)]
pub(super) fn described_from_machine(
    document: &Document,
    used: &SelectedFont,
    spare: &mut Spare,
    substitutes: &mut Substitutes,
) -> Result<bool, Because> {
    let requested = base_font(document, &used.dict);
    let stated_subtype = name_of(document, &used.dict, "Subtype").unwrap_or_default();
    let layout = layout_of(document, used, &stated_subtype, &requested)?;
    let source = LoadedFont::load(document, &used.dict, &used.name)
        .map_err(|error| Because::not_built_yet_from(super::super::FONT_NOT_READ, error))?;
    let shipped =
        pdf_font::standard::stood_in_for(document, &used.dict, &used.name).map_err(|error| {
            Because::not_built_yet_from(super::super::NO_SHIPPED_FACE_COVERS_IT, error)
        })?;
    let Some(face) = machine_face(document, used, &source, &shipped)? else {
        return Ok(false);
    };
    let FaceWidths { widths, route, .. } = face_widths(&source, &face, used, (&[], false))?;
    // The face is the one the window drew, so the fitting it was drawn at is the only thing between
    // the two drawings.
    let fitted = with_the_fitting(
        face.program(),
        face.format(),
        Some(Drawn::FromTheShippedFace),
        &source,
        true,
    );
    let base = fitted
        .as_ref()
        .map_or(face.program(), |(program, _)| program.as_slice());
    let program = if route == MetricRoute::RestatedProgram {
        let restated = pdf_font::restate::with_widths(base, face.format(), &widths)
            .map_err(|error| Because::not_built_yet_from(MACHINE_FACE_NOT_RESTATABLE, error))?;
        Cow::Owned(renamed_modified_face(
            &restated,
            face.format(),
            face.authority(),
        )?)
    } else if fitted.is_some() {
        Cow::Owned(renamed_modified_face(
            base,
            face.format(),
            face.authority(),
        )?)
    } else {
        Cow::Borrowed(base)
    };
    proves(&program, face.format(), &widths, &BTreeMap::new())?;

    let compact =
        face.format() == Format::BareCff || pdf_font::embed::has_cff_outlines(face.program());
    let subtype = if compact { "Type1" } else { "TrueType" };
    let row = key_for(subtype, &program)
        .ok_or_else(|| Because::NotBuiltYet(no_row(subtype, face.format(), &program)))?;
    let latin = !matches!(
        shipped.request.family,
        Family::Symbol | Family::ZapfDingbats
    );
    let measured = match face.format() {
        Format::BareCff => Measured::of_cff(face.program(), latin),
        _ => Measured::of_sfnt(face.program(), latin),
    }
    .ok_or(Because::NotBuiltYet(PROGRAM_NOT_MEASURED))?;
    // §9.6.5.1 gives a `Type1` font without an encoding its program's built-in one, which is not
    // the one the window drew the file's codes by, so the names it drew by are stated.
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
    let font_name = layout.font_name(&requested, &shipped);
    let mut descriptor = measured.descriptor(&font_name, shipped.request, None);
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
    let stretch = fitted.as_ref().map(|(_, stretch)| *stretch);
    proved(
        document,
        used,
        HeldTo {
            source: &source,
            drawn: Drawn::FromTheShippedFace,
            face: &shipped,
            written: written_within(&program, stretch)?,
        },
        &entries,
        &descriptor,
        row,
        &program,
    )?;

    let program_at = program_written(
        document,
        row,
        (&program, face.program()),
        spare,
        substitutes,
    )?;
    descriptor.insert(
        pdf_syntax::object::Name::new(row.key.as_bytes()),
        Object::Reference(program_at),
    );
    substitutes
        .written
        .insert(descriptor_at, Object::Dictionary(descriptor));
    gains(document, used, entries, spare, substitutes)?;
    let (mut losses, fitting) = match stretch {
        Some(stretch) => (Losses::default(), Some(Fitting::Written(stretch))),
        None => super::losses_of(Drawn::FromTheShippedFace, &source),
    };
    if layout.is_this_viewers() {
        losses = losses.with(Loss::LayoutFromThisViewer);
    }
    substitutes.done.push(SubstitutedFont {
        resource: used.name.clone(),
        requested,
        face: face.describe(),
        authority: FaceAuthority::Machine,
        route,
        described: Some(match (compact, restated_names) {
            (true, false) => Described::Type1,
            (true, true) => Described::Type1EncodingRestated,
            (false, false) => Described::TrueType,
            (false, true) => Described::TrueTypeEncodingRestated,
        }),
        losses,
        fitting,
        empty_glyphs: Vec::new(),
        unreached_glyphs: Vec::new(),
        empty_cids: Vec::new(),
        descendant_written: false,
        twin_codes: Vec::new(),
        cut_program: None,
        machine_face_left: None,
        font: selected(used),
    });
    Ok(true)
}

/// The object holding `program`'s stream under `row`: the one a font before it was given the same
/// bytes in, or one of its own, carrying the licence and copyright records of `face`, the face the
/// program was written from.
///
/// # Errors
///
/// [`Because::NotBuiltYet`] where no object is spare or the stream cannot be encoded.
pub(super) fn program_written(
    document: &Document,
    row: Table124,
    (program, face): (&[u8], &[u8]),
    spare: &mut Spare,
    substitutes: &mut Substitutes,
) -> Result<ObjectId, Because> {
    let digest = shared_programs::digest(program);
    if let Some(at) = substitutes.embedded.find(row, &digest) {
        return Ok(at);
    }
    let at = spare
        .take(document)
        .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
    let mut stream = program_stream(
        subtype_dictionary(row).as_ref(),
        program,
        row.key == "FontFile2",
    )
    .ok_or(Because::NotBuiltYet(PROGRAM_NOT_ENCODED))?;
    notices::attach(document, face, &mut stream, spare, &mut substitutes.written)?;
    substitutes.written.insert(at, stream);
    substitutes.embedded.insert(row, digest, at);
    Ok(at)
}
