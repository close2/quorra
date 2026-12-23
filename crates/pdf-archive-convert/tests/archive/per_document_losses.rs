//! A loss each document decides is stated on the page `append-statement` appends (ADR 6973).
//!
//! The rows `decision::conditional` answers `PerDocument` cost their loss only where the document
//! makes the rewrite costly, so the page is composed after the decisions and lists such a row
//! exactly where this document's decision took the loss. Each case converts a source that takes
//! the loss under `state-every-loss` and under `no-data-loss`, reads the requirement and the loss
//! off the page the report names, and reads the object the rewrite changed back from the written
//! file; `no-data-loss` names none of these rows, so its default `stop` refuses each loss.

use super::every_loss_stated::{
    PAINTS_IN_DEVICE_RGB, assert_requirement_stated, converted_with_statement,
};
use super::statement::stated;
use super::*;
use pdf_archive_convert::Configuration;
use pdf_syntax::object::Object;

/// The plan a shipped profile makes at `target`, with the authorisations its `discard` steps stand
/// for.
fn under(profile: &str, target: Target) -> ArchivePlan {
    let text = pdf_archive_convert::profiles::named(profile)
        .expect("a shipped profile")
        .text;
    let config = Configuration::read(text, target).expect("it reads");
    ArchivePlan {
        authorised: config.everywhere(),
        stopped: config.stopped(target),
        ..plan_from(text, target)
    }
}

/// The header a source at `target` states.
fn base(target: Target) -> Conforming {
    match target {
        Target::Two(_) => Conforming::part_two(),
        Target::Four(_) => Conforming::default(),
    }
}

/// Every object of `output` whose dictionary `holds`.
fn objects_where(output: &[u8], holds: impl Fn(&Document, &Object) -> bool) -> usize {
    let document =
        Document::open_with_limits(output.to_vec(), Limits::DEFAULT).expect("the output opens");
    document
        .xref()
        .object_numbers()
        .filter(|number| holds(&document, &document.get(document.defined_id(*number))))
        .count()
}

/// Whether `object`'s dictionary states `key`.
fn states(document: &Document, object: &Object, key: &str) -> bool {
    object
        .as_dict()
        .is_some_and(|dict| !matches!(document.get_key(dict, key), Object::Null))
}

/// Whether `object`'s dictionary's `/Type` or `/Subtype` is `name`.
fn typed(document: &Document, object: &Object, name: &str) -> bool {
    object.as_dict().is_some_and(|dict| {
        ["Type", "Subtype"].into_iter().any(|key| {
            document
                .get_key(dict, key)
                .as_name()
                .is_some_and(|got| *got == name)
        })
    })
}

/// One `PerDocument` row a shipped profile states: the source taking its loss, the loss word, and
/// what the written file holds where the rewrite was carried out.
struct Case {
    site: &'static str,
    target: Target,
    source: Vec<u8>,
    loss: &'static str,
    written: fn(&[u8]) -> bool,
}

/// A 1 × 1 `DeviceRGB` image of one colour, as an object body.
fn one_colour(rgb: [u8; 3], extra: &str) -> String {
    String::from_utf8_lossy(&stream(
        &format!(
            "/Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceRGB \
             /BitsPerComponent 8 {extra} /Length 3"
        ),
        &rgb,
    ))
    .into_owned()
}

/// ISO 32000-2 §8.9.5.4 as Errata Collection 3's Issue #79 amends it: on screen step d) draws the
/// red alternate the visible group 8 marks, and in print step c) the green `DefaultForPrinting`
/// one, so removing `/Alternates` (ISO 19005-4 section 6.2.7.1) keeps the screen's rendition and
/// costs the printed one (ADR 4187).
fn alternates_drawn_differently_on_paper() -> Vec<u8> {
    Conforming {
        catalog: "/OCProperties << /OCGs [8 0 R] /D << /Name (Default) /ON [8 0 R] >> >>"
            .to_owned(),
        objects: vec![
            one_colour(
                [0, 0, 255],
                "/Alternates [<< /Image 7 0 R /OC 8 0 R >> << /Image 9 0 R \
                 /DefaultForPrinting true >>]",
            ),
            one_colour([255, 0, 0], ""),
            "<< /Type /OCG /Name (Red) >>".to_owned(),
            one_colour([0, 255, 0], ""),
        ],
        resources: "/XObject << /Im0 6 0 R >>".to_owned(),
        contents: Some((String::new(), b"q 612 0 0 792 0 0 cm /Im0 Do Q".to_vec())),
        ..Conforming::default()
    }
    .build()
}

/// A page painting in `DeviceRGB` and drawing image 6, whose filter `/XXXDecode` no reader
/// decodes (ISO 32000-2 §7.4.1, ADR 2689).
fn an_undecodable_image(target: Target) -> Vec<u8> {
    let dict = "/Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray \
                /BitsPerComponent 8 /Filter /XXXDecode /Length 3";
    let mut contents = PAINTS_IN_DEVICE_RGB.to_vec();
    contents.extend_from_slice(b" q 10 0 0 10 0 0 cm /X0 Do Q");
    Conforming {
        objects: vec![String::from_utf8_lossy(&stream(dict, b"xyz")).into_owned()],
        resources: "/XObject << /X0 6 0 R >>".to_owned(),
        contents: Some((String::new(), contents)),
        ..base(target)
    }
    .build()
}

/// The content this reader decodes from the damaged stream: a square painted in `DeviceRGB`, then
/// white space, which draws nothing wherever the cut falls in it.
const DAMAGED_CONTENT: &[u8] = b"1 0 0 rg 0 0 10 10 re f\n";

/// A page whose one content stream is Flate data cut short (ISO 19005-2 and ISO 19005-4 section
/// 5.1 over ISO 32000-2 §7.4.4), which this reader decodes as far as the data goes (ADR 3521).
fn a_damaged_content_stream(target: Target) -> Vec<u8> {
    let mut content = DAMAGED_CONTENT.to_vec();
    content.extend(std::iter::repeat_n(b' ', 4096));
    let whole = pdf_syntax::serialize::flate_encode(&content, 0).expect("flate encodes");
    let cut = whole.get(..whole.len() / 2).expect("half of it").to_vec();
    Conforming {
        contents: Some(("/Filter /FlateDecode".to_owned(), cut)),
        ..base(target)
    }
    .build()
}

/// A page setting text in text rendering mode 3 in a TrueType font outside ISO 32000-2 §9.6.2.2's
/// fourteen that states no `/Widths` (§9.6.2.1), beside a square in `DeviceRGB`: the invisible
/// text owes no program (ISO 19005-2 section 6.2.11.4.1), and the widths written are this
/// viewer's layout (ADR 2898).
fn a_font_stating_no_widths(target: Target) -> Vec<u8> {
    let mut contents = PAINTS_IN_DEVICE_RGB.to_vec();
    contents.extend_from_slice(b" BT /F1 12 Tf 3 Tr 10 100 Td (AB) Tj ET");
    Conforming {
        resources: "/Font << /F1 6 0 R >>".to_owned(),
        contents: Some((String::new(), contents)),
        objects: vec![
            "<< /Type /Font /Subtype /TrueType /BaseFont /Arial /Encoding /WinAnsiEncoding >>"
                .to_owned(),
        ],
        ..base(target)
    }
    .build()
}

/// A free text annotation stating no appearance, its `/DA` naming a font no `/DR` defines, beside
/// a square in `DeviceRGB`: the appearance is set in this viewer's stand-in face (ADR 2162).
fn a_note_in_an_undefined_font(target: Target) -> Vec<u8> {
    Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /FreeText /Rect [20 20 300 80] /F 4 \
             /DA (/Rufscript 12 Tf 0 0 0.5 rg) /Contents (Phil Smith) >>"
                .to_owned(),
        ],
        contents: Some((String::new(), PAINTS_IN_DEVICE_RGB.to_vec())),
        ..base(target)
    }
    .build()
}

/// A `DeviceGray` 0.5 painted into a `DeviceCMYK` mask group, beside a `0.5 g` patch on the page:
/// the grey in the group withholds the `/DefaultGray`, so the CMYK intent alone draws the patch as
/// the press's black ink where the source drew the grey, the loss `grey-as-the-press-black`
/// (ISO 19005-2 and ISO 19005-4 section 6.2.4.3, ADR 4146 as ADR 4188 narrows it).
fn a_grey_beside_a_cmyk_mask(target: Target) -> Vec<u8> {
    Conforming {
        resources: "/ExtGState << /M << /Type /ExtGState /SMask << /Type /Mask /S /Luminosity \
                    /G 6 0 R >> >> >>"
            .to_owned(),
        binary_objects: vec![stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 200 100] /Group << /S /Transparency \
             /CS /DeviceCMYK >> /Resources << >>",
            b"0.5 g 0 0 100 100 re f\n0.5 g 100 0 100 100 re f\n",
        )],
        contents: Some((
            String::new(),
            b"0.5 g 0 0 1 1 re f\n0 0 0 1 k 0 100 200 100 re f\nq /M gs 0 0 0 1 k 0 0 200 100 re f Q\n"
                .to_vec(),
        )),
        ..base(target)
    }
    .build()
}

/// The catalog's output intent is a CMYK one (its destination profile's `/N` is 4, ISO 32000-2
/// §8.6.5.5's Table 65) and no object states a `/DefaultGray`: the grey is drawn through the intent.
fn grey_through_the_intent(output: &[u8]) -> bool {
    let document =
        Document::open_with_limits(output.to_vec(), Limits::DEFAULT).expect("the output opens");
    let catalog = document.catalog().expect("a catalog");
    let intents = document.get_key(&catalog, "OutputIntents");
    let cmyk = intents
        .as_array()
        .and_then(<[Object]>::first)
        .is_some_and(|intent| {
            let intent = document.resolve(intent);
            intent.as_dict().is_some_and(|intent| {
                let profile = document.get_key(intent, "DestOutputProfile");
                profile
                    .as_dict()
                    .is_some_and(|profile| document.get_key(profile, "N").as_integer() == Some(4))
            })
        });
    cmyk && objects_where(output, |document, object| {
        states(document, object, "DefaultGray")
    }) == 0
}

/// No image of the output states `/Alternates`.
fn no_alternates(output: &[u8]) -> bool {
    objects_where(output, |document, object| {
        states(document, object, "Alternates")
    }) == 0
        && objects_where(output, |document, object| typed(document, object, "Image")) > 0
}

/// No object of the output states the filter no reader decodes.
fn no_undecodable_filter(output: &[u8]) -> bool {
    objects_where(output, |document, object| {
        object.as_dict().is_some_and(|dict| {
            document
                .get_key(dict, "Filter")
                .as_name()
                .is_some_and(|name| *name == "XXXDecode")
        })
    }) == 0
}

/// The page's content decodes whole to the bytes this reader drew from the damaged stream.
fn content_decoded_whole(output: &[u8]) -> bool {
    let document =
        Document::open_with_limits(output.to_vec(), Limits::DEFAULT).expect("the output opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("a page");
    let Object::Stream(content) = document.get_key(&page.dict, "Contents") else {
        return false;
    };
    document
        .decoded_stream_data(&content)
        .is_some_and(|data| data.starts_with(DAMAGED_CONTENT))
}

/// Every font of the output states `/Widths`.
fn widths_stated(output: &[u8]) -> bool {
    let fonts = |document: &Document, object: &Object| {
        typed(document, object, "Font") && typed(document, object, "TrueType")
    };
    objects_where(output, fonts) > 0
        && objects_where(output, |document, object| {
            fonts(document, object) && !states(document, object, "Widths")
        }) == 0
}

/// The annotation states the appearance dictionary written for it.
fn appearance_written(output: &[u8]) -> bool {
    objects_where(output, |document, object| {
        typed(document, object, "FreeText") && states(document, object, "AP")
    }) == 1
}

/// Every `PerDocument` row `state-every-loss` answers with `append-statement`, each with a source
/// taking its loss at a target the row binds.
fn cases() -> Vec<Case> {
    let two = Target::Two(Level::B);
    let four = Target::Four(Flavour::Plain);
    let mut cases = vec![
        Case {
            site: "graphics/no-image-alternates-or-opi",
            target: four,
            source: alternates_drawn_differently_on_paper(),
            loss: "printed-rendition",
            written: no_alternates,
        },
        Case {
            site: "annotations/appearance-dictionary-present",
            target: two,
            source: a_note_in_an_undefined_font(two),
            loss: "stand-in-face",
            written: appearance_written,
        },
        Case {
            site: "annotations/appearance-dictionary-present-from-base-standard",
            target: four,
            source: a_note_in_an_undefined_font(four),
            loss: "stand-in-face",
            written: appearance_written,
        },
    ];
    for (target, site) in [
        (
            two,
            "graphics/device-gray-needs-a-default-or-an-output-intent",
        ),
        (
            four,
            "graphics/device-gray-needs-a-default-or-a-current-output-intent",
        ),
    ] {
        cases.push(Case {
            site,
            target,
            source: a_grey_beside_a_cmyk_mask(target),
            loss: "grey-as-the-press-black",
            written: grey_through_the_intent,
        });
    }
    for target in [two, four] {
        cases.extend([
            Case {
                site: "file-structure/stream-filters-are-standard",
                target,
                source: an_undecodable_image(target),
                loss: "undecodable-stream",
                written: no_undecodable_filter,
            },
            Case {
                site: "conformance/adheres-to-the-base-standard",
                target,
                source: a_damaged_content_stream(target),
                loss: "damaged-data-as-decoded",
                written: content_decoded_whole,
            },
            Case {
                site: "fonts/simple-font-states-its-widths",
                target,
                source: a_font_stating_no_widths(target),
                loss: "layout-from-this-viewer",
                written: widths_stated,
            },
        ]);
    }
    cases
}

#[test]
fn each_loss_a_document_decides_is_stated_under_state_every_loss() {
    for case in cases() {
        let (site, target) = (case.site, case.target);
        let (report, output, statement) = converted_with_statement(&case.source, target);
        assert!(
            matches!(
                decision(&report, site),
                Decision::Authorised { losses, .. } if !losses.is_empty()
            ),
            "{site} at {target} takes its loss: {}",
            conversion(&report).render()
        );
        assert!(
            statement.sites.contains(&site),
            "{site} at {target} is listed: {:?}",
            statement.sites
        );
        assert!(
            !conversion(&report)
                .unstated
                .iter()
                .any(|unstated| unstated.site == site),
            "{site} at {target} was not handed on unstated: {:?}",
            conversion(&report).unstated
        );
        let page = stated(&output, &statement);
        assert_requirement_stated(&page, &case.source, target, site, case.loss);
        assert!(
            (case.written)(&output),
            "{site} at {target}: the rewrite is read back from the written file"
        );
        let flavour = match target {
            Target::Two(_) => "2b",
            Target::Four(_) => "4",
        };
        let slug = site.rsplit('/').next().unwrap_or(site);
        for_verapdf(&format!("per-document-{flavour}-{slug}.pdf"), &output);
    }
}

#[test]
fn no_data_loss_takes_none_of_the_losses_a_document_decides() {
    for case in cases() {
        let (site, target) = (case.site, case.target);
        let (report, output) = convert_with_plan(&case.source, &under("no-data-loss", target));
        assert!(
            !matches!(decision(&report, site), Decision::Authorised { .. }),
            "{site} at {target}: no-data-loss names no such row, so its default stops"
        );
        assert!(
            output.is_none()
                || conversion(&report)
                    .statement
                    .as_ref()
                    .is_none_or(|page| !page.sites.contains(&site)),
            "{site} at {target} is listed by nothing"
        );
    }
}

#[test]
fn a_row_whose_document_takes_no_loss_is_not_listed() {
    // ISO 32000-2 §8.9.5.4: an image whose alternates no step draws is drawn as its base, so
    // removing `/Alternates` loses nothing (ADR 4143) and the page owes the row no entry; the
    // report names no statement handed on for it either.
    let source = Conforming {
        objects: vec![
            one_colour([0, 0, 255], "/Alternates [<< /Image 7 0 R >>]"),
            one_colour([255, 0, 0], ""),
        ],
        resources: "/XObject << /Im0 6 0 R >>".to_owned(),
        contents: Some((String::new(), b"q 612 0 0 792 0 0 cm /Im0 Do Q".to_vec())),
        ..Conforming::default()
    }
    .build();
    let target = Target::Four(Flavour::Plain);
    let site = "graphics/no-image-alternates-or-opi";
    let (report, output) = convert_with_plan(&source, &under("state-every-loss", target));
    assert!(output.is_some(), "{}", conversion(&report).render());
    assert_eq!(
        decision(&report, site),
        Decision::Mechanical(Rewrite::ImageAlternatesAndOpi)
    );
    assert!(
        conversion(&report)
            .statement
            .as_ref()
            .is_none_or(|page| !page.sites.contains(&site)),
        "nothing lost, nothing listed"
    );
    assert!(
        conversion(&report).unstated.is_empty(),
        "{:?}",
        conversion(&report).unstated
    );
}
