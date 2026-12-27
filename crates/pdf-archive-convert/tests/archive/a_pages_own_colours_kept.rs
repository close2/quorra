//! The colours a page states for itself, kept where the page's own dictionaries hold them: its
//! default colour spaces beneath a form that names no resources, and the destination profile of
//! its own output intent.
//!
//! ISO 32000-2 §7.8.3 has such a form read against the resource dictionary of the page it is used
//! on, and §8.6.5.6 finds `DefaultRGB` in that dictionary, so a form dictionary the conversion
//! writes has to carry the default the form was drawn through. ISO 19005-4 section 6.2.3 defines a
//! PDF/A output intent once and lets it sit on a page, so the page's profile answers the rules the
//! catalog's does.

use pdf_syntax::object::Object;

use super::*;

/// The row a page's own `OutputIntents` array is judged by.
const PAGE_ROW: &str = "graphics/page-output-intents-have-the-same-shape";

/// A colour space whose primaries are far from any the conversion ships: red and blue exchanged.
const EXCHANGED: &str = "[/CalRGB << /WhitePoint [0.9505 1 1.089] \
                         /Matrix [0.1805 0.0722 0.9505 0.3576 0.7152 0.1192 0.4124 0.2126 0.0193] >>]";

/// A form painting in `DeviceRGB` that states no resource dictionary.
const UNRESOURCED: &str = "<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] /Length 28 >>\n\
                           stream\n1 0.25 0 rg 0 0 100 100 re f\nendstream";

/// The commands every page of `bytes` draws.
fn every_page_drawn(bytes: &[u8]) -> Vec<String> {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    pdf_model::Pages::new(&document)
        .every()
        .into_iter()
        .flatten()
        .map(|page| {
            format!(
                "{:?}",
                pdf_model::interpret(&document, &page)
                    .display_list
                    .commands()
            )
        })
        .collect()
}

#[test]
fn a_form_without_resources_keeps_the_default_rgb_of_its_page() {
    let source = a_duplicated_profile(
        true,
        &format!("/ColorSpace << /DefaultRGB {EXCHANGED} >> /XObject << /F 8 0 R >>"),
        "",
        "/F Do",
        &[UNRESOURCED],
    );
    let (report, output) = to_part_two(&source);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert_eq!(every_page_drawn(&source), every_page_drawn(&output));
}

#[test]
fn a_form_two_pages_colour_differently_is_written_once_for_each() {
    // Object 9 is a second page whose resources state no default, so one dictionary on the form
    // would recolour it on one of the two pages: each page is given its own copy.
    let source = under_a_cmyk_intent(
        &format!("/ColorSpace << /DefaultRGB {EXCHANGED} >> /XObject << /F 8 0 R >>"),
        b"/F Do",
        &[
            UNRESOURCED.to_owned(),
            a_page("/XObject << /F 8 0 R >>", "4 0 R", ""),
        ],
        vec![9],
    );
    let [first, second] = every_page_drawn(&source)
        .try_into()
        .expect("the fixture has two pages");
    assert_ne!(first, second, "the two pages colour the form differently");
    each_page_keeps_its_colours(&source, Some(2));
}

/// How many forms `bytes` holds that paint [`UNRESOURCED`]'s rectangle.
fn copies_of_the_form(bytes: &[u8]) -> usize {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    (1..document.next_object_number_searched())
        .filter(|number| {
            document
                .get(document.defined_id(*number))
                .as_stream()
                .and_then(|stream| document.decoded_stream_data(stream))
                .is_some_and(|content| content.starts_with(b"1 0.25 0 rg 0 0 100 100"))
        })
        .count()
}

/// Converts `source` to part 2, and holds the output to what every page of the source draws and,
/// where `copies` says so, to the number of forms it holds.
fn each_page_keeps_its_colours(source: &[u8], copies: Option<usize>) {
    let (report, output) = to_part_two(source);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let (before, after) = (every_page_drawn(source), every_page_drawn(&output));
    assert_eq!(before.len(), after.len());
    for (before, after) in before.iter().zip(&after) {
        assert_drawn_within(before, after, 1.0 / 255.0);
    }
    if let Some(copies) = copies {
        assert_eq!(copies_of_the_form(&output), copies);
    }
}

/// A page object stating `resources` in its own dictionary.
fn a_page(resources: &str, contents: &str, more: &str) -> String {
    format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents {contents} \
         /Resources << {resources} >> {more} >>"
    )
}

/// A document whose catalog states a CMYK output intent, so that every `DeviceRGB` mark wants a
/// default: its first page states `resources` and draws `contents` (object 4), and `objects` begin
/// at number 8, `more_pages` among them.
fn under_a_cmyk_intent(
    resources: &str,
    contents: &[u8],
    objects: &[String],
    more_pages: Vec<usize>,
) -> Vec<u8> {
    under_a_cmyk_intent_and("", resources, contents, objects, more_pages)
}

/// [`under_a_cmyk_intent`] with `catalog` in the catalog.
fn under_a_cmyk_intent_and(
    catalog: &str,
    resources: &str,
    contents: &[u8],
    objects: &[String],
    more_pages: Vec<usize>,
) -> Vec<u8> {
    let mut fixture = Conforming {
        catalog: format!("/OutputIntents [7 0 R] {catalog}"),
        resources: resources.to_owned(),
        contents: Some((String::new(), contents.to_vec())),
        ..Conforming::default()
    };
    let icc = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/icc/GRACoL2006_Coated1v2.icc"
    ))
    .expect("the shipped profile is in the tree");
    let mut hex = String::new();
    for byte in &icc {
        let _ = write!(hex, "{byte:02X}");
    }
    hex.push('>');
    fixture.objects = vec![
        format!(
            "<< /N 4 /Filter /ASCIIHexDecode /Length {} >> stream\n{hex}\nendstream",
            hex.len()
        ),
        "<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (Custom) \
         /DestOutputProfile 6 0 R >>"
            .to_owned(),
    ];
    fixture.objects.extend_from_slice(objects);
    fixture.more_pages = more_pages;
    fixture.build()
}

#[test]
fn a_page_that_lists_a_form_and_draws_none_of_it_colours_nothing() {
    // ISO 19005-2 section 6.2.2 exempts a resource no content stream names, so the second page's
    // default is not one of the form's: the form is written once, in the first page's colours.
    let source = under_a_cmyk_intent(
        "/XObject << /F 8 0 R >>",
        b"/F Do",
        &[
            UNRESOURCED.to_owned(),
            a_page(
                &format!("/ColorSpace << /DefaultRGB {EXCHANGED} >> /XObject << /F 8 0 R >>"),
                "10 0 R",
                "",
            ),
            "<< /Length 22 >>\nstream\n0.5 g 0 0 50 50 re f  \nendstream".to_owned(),
        ],
        vec![9],
    );
    each_page_keeps_its_colours(&source, Some(1));
}

#[test]
fn three_hundred_pages_in_two_sets_of_colours_write_a_form_twice() {
    // Every page's dictionary differs in a graphics state's name, and only two sets of colours
    // are among them: what a form is drawn through is counted and not the pages.
    let mut objects = vec![
        UNRESOURCED.to_owned(),
        format!("<< /DefaultRGB {EXCHANGED} >>"),
    ];
    objects.push(EXCHANGED.to_owned());
    for page in 0..299 {
        // The same colours stated three ways: by the table's object, by the space's, and directly.
        let spaces = match page % 3 {
            0 => "9 0 R".to_owned(),
            1 => "<< /DefaultRGB 10 0 R >>".to_owned(),
            _ => format!("<< /DefaultRGB {EXCHANGED} >>"),
        };
        objects.push(a_page(
            &format!(
                "/ColorSpace {spaces} /XObject << /F 8 0 R >> \
                 /ExtGState << /G{page} << /Type /ExtGState /LW 1 >> >>"
            ),
            "4 0 R",
            "",
        ));
    }
    let source = under_a_cmyk_intent(
        "/XObject << /F 8 0 R >>",
        b"/F Do",
        &objects,
        (11..310).collect(),
    );
    each_page_keeps_its_colours(&source, Some(2));
}

#[test]
fn a_form_within_a_form_is_written_once_for_each_set_of_colours() {
    // §7.8.3 reads /F against the page also where a form with resources of its own draws it, and
    // the outer form is one object both pages name.
    let outer = "<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] \
                 /Resources << /XObject << /F 8 0 R >> >> /Length 5 >>\nstream\n/F Do\nendstream";
    let source = under_a_cmyk_intent(
        &format!("/ColorSpace << /DefaultRGB {EXCHANGED} >> /XObject << /G 9 0 R >>"),
        b"/G Do",
        &[
            UNRESOURCED.to_owned(),
            outer.to_owned(),
            a_page("/XObject << /G 9 0 R >>", "4 0 R", ""),
        ],
        vec![10],
    );
    each_page_keeps_its_colours(&source, Some(2));
}

#[test]
fn an_appearance_two_pages_colour_differently_is_written_once_for_each() {
    let annotation = |page: u32| {
        format!(
            "<< /Type /Annot /Subtype /Stamp /Rect [10 10 110 110] /F 4 /P {page} 0 R \
             /Contents (stamped) /AP << /N 8 0 R >> >>"
        )
    };
    let source = under_a_cmyk_intent(
        "",
        b"",
        &[
            UNRESOURCED.to_owned(),
            a_page(
                &format!("/ColorSpace << /DefaultRGB {EXCHANGED} >>"),
                "4 0 R",
                "/Annots [10 0 R]",
            ),
            annotation(9),
            a_page("", "4 0 R", "/Annots [12 0 R]"),
            annotation(11),
        ],
        vec![9, 11],
    );
    each_page_keeps_its_colours(&source, Some(2));
}

#[test]
fn an_object_reference_names_the_copy_its_page_draws() {
    // ISO 32000-2 §14.7.5.3 gives a form drawn on two pages an object reference for each, whose
    // `/Pg` is the page the object is rendered on. Object 11 is the element holding both.
    let form = UNRESOURCED.replace("/Subtype /Form", "/Subtype /Form /StructParent 0");
    let item = |page: u32| format!("<< /Type /OBJR /Pg {page} 0 R /Obj 8 0 R >>");
    let more = [
        form,
        a_page("/XObject << /F 8 0 R >>", "4 0 R", "/StructParents 1"),
        "<< /Type /StructTreeRoot /K 11 0 R /ParentTree << /Nums [0 11 0 R] >> \
         /ParentTreeNextKey 1 >>"
            .to_owned(),
        format!(
            "<< /Type /StructElem /S /Figure /Alt (a square) /P 10 0 R /K [{} {}] >>",
            item(3),
            item(9)
        ),
    ];
    let source = under_a_cmyk_intent_and(
        "/StructTreeRoot 10 0 R",
        &format!("/ColorSpace << /DefaultRGB {EXCHANGED} >> /XObject << /F 8 0 R >>"),
        b"/F Do",
        &more,
        vec![9],
    );
    let (report, output) = to_part_two(&source);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let catalog = held.catalog().expect("a catalog");
    let root = held.get_key(&catalog, "StructTreeRoot");
    let element = held.get_key(root.as_dict().expect("the tree stays"), "K");
    let items = held.get_key(element.as_dict().expect("the element"), "K");
    let named: Vec<(ObjectId, ObjectId)> = items
        .as_array()
        .expect("two items")
        .iter()
        .map(|item| {
            let item = held.resolve(item);
            let item = item.as_dict().expect("an object reference");
            let of = |key| item.get(key).and_then(Object::as_reference).expect(key);
            (of("Pg"), of("Obj"))
        })
        .collect();
    let drawn: Vec<(ObjectId, ObjectId)> = pdf_model::Pages::new(&held)
        .every()
        .into_iter()
        .flatten()
        .map(|page| {
            let table = held.get_key(&page.resources, "XObject");
            let form = table.as_dict().and_then(|table| table.get("F")).cloned();
            (
                page.id.expect("an object"),
                form.and_then(|form| form.as_reference()).expect("the form"),
            )
        })
        .collect();
    assert_eq!(drawn.len(), 2);
    assert_ne!(drawn[0].1, drawn[1].1, "each page has its own copy");
    assert_eq!(named, drawn);
}

/// A part 4 page whose own output intent, and not the catalog's, names `profile`.
fn a_page_intent_over(profile: &[u8]) -> Vec<u8> {
    Conforming {
        page: "/OutputIntents [6 0 R]".to_owned(),
        contents: Some((String::new(), b"1 0.25 0 rg 10 10 50 50 re f".to_vec())),
        objects: vec![
            "<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (Custom) \
             /DestOutputProfile 7 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![stream(&format!("/N 3 /Length {}", profile.len()), profile)],
        ..Conforming::default()
    }
    .build()
}

#[test]
fn a_page_profile_whose_header_misstates_it_is_restated_and_draws_the_same() {
    // The page's half of `a_version_five_header_on_a_1998_destination_profile_...`: a version 2
    // matrix-and-curve profile whose header names ICC.2:2023, which builds no profile that way.
    let mut profile = SRGB.to_vec();
    profile[8..12].copy_from_slice(&[5, 0, 0, 0]);
    let source = a_page_intent_over(&profile);
    let (report, output) = to_part_four(&source);
    assert!(
        matches!(
            decision(&report, PAGE_ROW),
            Decision::Mechanical(Rewrite::PageSharedDestinationProfile)
        ),
        "{:?}",
        decision(&report, PAGE_ROW)
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert_eq!(drawn(&source), drawn(&output));
}

/// The shipped sRGB profile under a version 4.4 header, without the red primary that edition
/// requires of a matrix-and-curve display profile.
fn a_profile_short_of_a_tag() -> Vec<u8> {
    let mut profile = SRGB.to_vec();
    profile[8..12].copy_from_slice(&[4, 0x40, 0, 0]);
    rename_tag(&mut profile, *b"rXYZ", *b"zzzz");
    profile
}

#[test]
fn a_page_profile_short_of_a_tag_under_its_own_edition_is_replaced_at_a_named_loss() {
    // ISO 19005-4 section 6.2.3 wants a valid profile, and no header makes this one valid: the
    // conversion asks for the loss, and the profiles that take it write the document.
    let source = a_page_intent_over(&a_profile_short_of_a_tag());
    let target = Target::Four(Flavour::Plain);
    let (report, output) = to_part_four(&source);
    assert!(
        matches!(decision(&report, PAGE_ROW), Decision::Unauthorised { .. }),
        "{:?}",
        decision(&report, PAGE_ROW)
    );
    assert!(output.is_none());
    for profile in ["as-shown", "at-least-a-scan"] {
        let (report, output) =
            convert_with_plan(&source, &annotation_flags::shipped(profile, target));
        let said = conversion(&report).render();
        let output = output.unwrap_or_else(|| panic!("{profile}: {said}"));
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        assert!(said.contains("destination-profile-replaced"), "{said}");
        assert!(said.contains("of page 1's own output intent"), "{said}");
    }
}

#[test]
fn a_lone_page_intent_of_another_standard_is_not_asked_for_a_valid_profile() {
    // The clause asks a valid profile of a PDF/A output intent and of each of several entries. A
    // page's one `GTS_PDFX` entry is neither, so its profile is that standard's to judge.
    let profile = a_profile_short_of_a_tag();
    let mut fixture = Conforming {
        page: "/OutputIntents [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /OutputIntent /S /GTS_PDFX /OutputConditionIdentifier (Custom) \
             /DestOutputProfile 7 0 R >>"
                .to_owned(),
        ],
        ..Conforming::default()
    };
    fixture.binary_objects = vec![stream(&format!("/N 3 /Length {}", profile.len()), &profile)];
    let held = holds(&fixture.build(), Target::Four(Flavour::Plain));
    assert!(
        !held.failures().any(|judgement| judgement.id == PAGE_ROW),
        "{}",
        held.render()
    );
}
