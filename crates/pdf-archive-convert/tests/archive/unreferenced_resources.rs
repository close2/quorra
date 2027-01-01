//! A named resource no content stream names, exempt under ISO 19005 section 6.2.2, is removed
//! where the exemption withdrew a finding at what it reaches (ADR 3410).
//!
//! Both parts' section 6.2.2 close with the sentence that such a resource is not used for rendering
//! and is exempt, so this tree's validator withdraws the finding; a validator that does
//! not apply the exemption fails the file, and the converter removes the entry, which draws
//! nothing, so that neither reading fails the output.

use pdf_archive_convert::profiles::named;

use super::*;

/// What a shipped profile contributes at `target`.
fn authorised_by(profile: &str, target: Target) -> Authorisations {
    pdf_archive_convert::Configuration::read(
        named(profile).expect("a shipped profile").text,
        target,
    )
    .expect("a shipped profile reads")
    .authorisations(target)
}

/// A page whose `/XObject` resource names an image the validator fails, interpolated, and whose
/// content stream either names it or does not.
fn an_interpolated_image(drawn: bool) -> Vec<u8> {
    let content: &[u8] = if drawn {
        b"q 10 0 0 10 0 0 cm /Im0 Do Q"
    } else {
        b"0 0 m 10 10 l S"
    };
    Conforming {
        objects: vec![
            String::from_utf8_lossy(&stream(
                "/Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray \
                 /BitsPerComponent 8 /Interpolate true /Length 1",
                b"\x00",
            ))
            .into_owned(),
        ],
        resources: "/XObject << /Im0 6 0 R >>".to_owned(),
        contents: Some((String::new(), content.to_vec())),
        ..Conforming::default()
    }
    .build()
}

#[test]
fn an_unnamed_resource_whose_finding_the_exemption_withdrew_is_not_written() {
    let source = an_interpolated_image(false);
    let row = "graphics/image-interpolation-is-off";
    let held = holds(&source, Target::Four(Flavour::Plain));
    let judgement = held
        .judgements
        .iter()
        .find(|judgement| judgement.id == row)
        .expect("the row binds part 4");
    assert!(
        matches!(judgement.outcome, Outcome::Met) && judgement.withdrawn > 0,
        "the exemption withdraws the image's finding: {:?}, {}",
        judgement.outcome,
        judgement.withdrawn
    );
    let (report, output) = to_part_four(&source);
    let output = output.expect("the document converts");
    assert_eq!(
        conversion(&report).removed_unreferenced_resources.len(),
        1,
        "{:?}",
        conversion(&report).removed_unreferenced_resources
    );
    let text = String::from_utf8_lossy(&output);
    assert!(
        !text.contains("/Im0") && !text.contains("/Interpolate"),
        "neither the entry nor the image it alone reached is written"
    );
    assert_eq!(
        holds(&output, Target::Four(Flavour::Plain)).verdict(),
        Verdict::Conforms
    );
}

#[test]
fn a_resource_the_page_draws_is_kept_whatever_it_fails() {
    // The same image drawn: the exemption withdraws nothing, and the removal never runs, so the
    // row asks its own remedy and the resource stays.
    let (report, _) = to_part_four(&an_interpolated_image(true));
    assert_eq!(
        conversion(&report).removed_unreferenced_resources,
        Vec::<String>::new()
    );
    assert!(matches!(
        decision(&report, "graphics/image-interpolation-is-off"),
        Decision::Unauthorised { .. }
    ));
}

#[test]
fn a_resource_a_form_stating_no_resources_names_is_kept() {
    // pdf.js `issue6541`'s shape: the page draws a form that states no `/Resources` of its own,
    // and the form names the image from the page's dictionary. The page's own content never
    // names the image, but a removal has to be safe for every stream that could look the name up,
    // so the entry stays (ADR 3410).
    let source = Conforming {
        objects: vec![
            String::from_utf8_lossy(&stream(
                "/Type /XObject /Subtype /Form /BBox [0 0 10 10] /Length 7",
                b"/Im0 Do",
            ))
            .into_owned(),
            String::from_utf8_lossy(&stream(
                "/Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray \
                 /BitsPerComponent 8 /Interpolate true /Length 1",
                b"\x00",
            ))
            .into_owned(),
        ],
        resources: "/XObject << /Fm0 6 0 R /Im0 7 0 R >>".to_owned(),
        contents: Some((String::new(), b"/Fm0 Do".to_vec())),
        ..Conforming::default()
    }
    .build();
    let authorised = Authorisations {
        image_smoothing: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, Target::Four(Flavour::Plain), authorised);
    assert_eq!(
        conversion(&report).removed_unreferenced_resources,
        Vec::<String>::new()
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let document = Document::open(output).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("a page");
    let objects = document.get_key(&page.resources, "XObject");
    let image = document.get_key(objects.as_dict().expect("the page's objects"), "Im0");
    let image = image.as_stream().expect("the image the form names is kept");
    assert_eq!(
        document.decoded_stream_data(image).as_deref(),
        Some(&b"\x00"[..])
    );
}

/// A page that strokes a line and names no font, whose `/Font` resource holds `font` as `/F2`:
/// a font no content stream names, its `/BaseFont` written in GBK's bytes for a face name, as
/// pdf.js `issue3521` writes three of its four fonts.
fn an_unnamed_font(font: &str) -> Vec<u8> {
    Conforming {
        objects: vec![font.to_owned()],
        resources: "/Font << /F2 6 0 R >>".to_owned(),
        contents: Some((String::new(), b"0 0 m 10 10 l S".to_vec())),
        ..Conforming::default()
    }
    .build()
}

/// The bound names row's places, read from a report of the source.
fn bound_name_places(source: &[u8], target: Target) -> usize {
    let held = holds(source, target);
    let judgement = held
        .judgements
        .iter()
        .find(|judgement| judgement.id == "file-structure/bound-names-are-valid-utf8")
        .expect("the row binds every part");
    match &judgement.outcome {
        Outcome::Failed { total, .. } => *total,
        _ => 0,
    }
}

#[test]
fn a_font_no_content_stream_names_whose_name_is_no_utf8_leaves_with_its_entry() {
    // ISO 19005-2 section 6.1.8 holds the name to UTF-8 although section 6.2.2's exemption covers
    // the font: TechNote 0010's A010 excepts subclauses 6.1.2 to 6.1.13 from it. The page names
    // no font, so the entry draws nothing and its removal answers the row (ADR 8437).
    let source = an_unnamed_font("<< /Type /Font /Subtype /Type1 /BaseFont /#BA#DA#CC#E5 >>");
    for (name, target) in [
        ("2b", Target::Two(Level::B)),
        ("4", Target::Four(Flavour::Plain)),
    ] {
        assert_eq!(bound_name_places(&source, target), 1, "{target:?}");
        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(
            matches!(
                decision(&report, "file-structure/bound-names-are-valid-utf8"),
                Decision::Mechanical(Rewrite::UnreferencedResourceRemoved)
            ),
            "{target:?}: {:?}",
            decision(&report, "file-structure/bound-names-are-valid-utf8")
        );
        let output = output.expect("the document converts");
        assert_eq!(
            conversion(&report).removed_unreferenced_resources.len(),
            1,
            "{:?}",
            conversion(&report).removed_unreferenced_resources
        );
        let text = String::from_utf8_lossy(&output);
        assert!(
            !text.contains("/F2") && !text.contains("BaseFont"),
            "{target:?}: neither the entry nor the font it alone reached is written"
        );
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        assert_eq!(
            decoded_contents(&output),
            b"0 0 m 10 10 l S",
            "{target:?}: the page's content is the producer's"
        );
        for_verapdf(&format!("unnamed-font-{name}.pdf"), &output);
    }
}

#[test]
fn a_font_failing_only_its_name_is_removed_where_the_exemption_withdrew_nothing() {
    // A Type 3 font is never embedded, so the one finding at this font is section 6.1.8's, which
    // the exemption does not withdraw: the removal is asked for by the name alone.
    let source = an_unnamed_font(
        "<< /Type /Font /Subtype /Type3 /BaseFont /#BA#DA#CC#E5 /FontBBox [0 0 0 0] \
         /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs << >> /Encoding << /Differences [] >> \
         /FirstChar 32 /LastChar 32 /Widths [0] /Resources << >> >>",
    );
    let target = Target::Two(Level::B);
    let held = holds(&source, target);
    assert!(
        held.judgements
            .iter()
            .all(|judgement| judgement.withdrawn == 0),
        "the exemption withdraws nothing here"
    );
    let (report, output) = convert(&source, target, Authorisations::default());
    let output = output.expect("the document converts");
    assert_eq!(conversion(&report).removed_unreferenced_resources.len(), 1);
    assert!(!String::from_utf8_lossy(&output).contains("/F2"));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
}

#[test]
fn a_font_the_page_names_keeps_the_rows_refusal() {
    // The same font shown: the entry is the page's, nothing removes it, and where no route
    // embeds a program for the font its name is a loss nobody accepted here (ADR 10628).
    let source = Conforming {
        objects: vec![
            "<< /Type /Font /Subtype /Type3 /BaseFont /#BA#DA#CC#E5 /FontBBox [0 0 0 0] \
             /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs << >> /Encoding << /Differences [] >> \
             /FirstChar 32 /LastChar 32 /Widths [0] /Resources << >> >>"
                .to_owned(),
        ],
        resources: "/Font << /F2 6 0 R >>".to_owned(),
        contents: Some((String::new(), b"BT /F2 12 Tf ( ) Tj ET".to_vec())),
        ..Conforming::default()
    }
    .build();
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    assert!(output.is_none());
    assert_eq!(
        conversion(&report).removed_unreferenced_resources,
        Vec::<String>::new()
    );
    assert!(matches!(
        decision(&report, "file-structure/bound-names-are-valid-utf8"),
        Decision::Unauthorised { losses, .. } if losses == Losses::one(Loss::NameRenamed)
    ));
}

#[test]
fn a_page_reaching_only_a_removed_font_is_not_photographed_under_as_if_printed() {
    // The photograph would take the name with the page's resources, but the removal already
    // takes it, and the page keeps its content (ADR 8437).
    let source = an_unnamed_font("<< /Type /Font /Subtype /Type1 /BaseFont /#BA#DA#CC#E5 >>");
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let (report, output) = convert(&source, target, authorised_by("at-least-a-scan", target));
        assert!(
            matches!(
                decision(&report, "file-structure/bound-names-are-valid-utf8"),
                Decision::Mechanical(Rewrite::UnreferencedResourceRemoved)
            ),
            "{target}: {:?}",
            decision(&report, "file-structure/bound-names-are-valid-utf8")
        );
        assert!(
            conversion(&report).photographed.is_empty(),
            "{target}: {:?}",
            conversion(&report).photographed
        );
        let output = output.expect("the document converts");
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        assert_eq!(decoded_contents(&output), b"0 0 m 10 10 l S");
    }
}
