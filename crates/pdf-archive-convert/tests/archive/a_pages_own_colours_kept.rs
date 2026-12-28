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

/// `profile` under a version 4.4 header, without the tag `missing` that edition requires.
fn short_of(profile: &[u8], missing: [u8; 4]) -> Vec<u8> {
    let mut profile = profile.to_vec();
    profile[8..12].copy_from_slice(&[4, 0x40, 0, 0]);
    rename_tag(&mut profile, missing, *b"zzzz");
    profile
}

/// The shipped sRGB profile without its copyright, which no transform reads: this reader draws
/// through it, and no edition calls it valid.
fn a_profile_short_of_a_tag() -> Vec<u8> {
    short_of(SRGB, *b"cprt")
}

/// The same without its red primary is no profile a reader can draw through, so the page was drawn
/// as though it stated no intent, which is as the shipped profile draws it.
#[test]
fn a_page_profile_nobody_could_read_is_replaced_at_no_loss() {
    keeps_every_colour(&a_page_intent_over(&short_of(SRGB, *b"rXYZ")));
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

/// What part 4 makes of `source` with nothing authorised, which has to lose nothing: every page
/// drawn as it was. The document written, and what the report says.
fn keeps_every_colour(source: &[u8]) -> (Vec<u8>, String) {
    let (report, output) = to_part_four(source);
    let said = conversion(&report).render();
    assert!(
        matches!(
            decision(&report, PAGE_ROW),
            Decision::Mechanical(Rewrite::PageSharedDestinationProfile)
        ),
        "{said}"
    );
    let output = output.unwrap_or_else(|| panic!("{said}"));
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let (before, after) = (every_page_drawn(source), every_page_drawn(&output));
    assert_eq!(before.len(), after.len());
    for (before, after) in before.iter().zip(&after) {
        assert_drawn_within(before, after, 1.0 / 255.0);
    }
    (output, said)
}

/// What part 4 makes of `source`, which moves a colour: the loss asked for, and the document the
/// profile `as-shown` writes at it, `with` a destination profile the operator names.
fn moves_a_colour(source: &[u8], with: Option<Vec<u8>>) -> (Vec<u8>, String) {
    let target = Target::Four(Flavour::Plain);
    let (report, output) = to_part_four(source);
    assert_eq!(
        decision(&report, PAGE_ROW),
        Decision::Unauthorised {
            losses: Losses::one(Loss::DestinationProfileReplaced),
            rewrite: Rewrite::PageSharedDestinationProfile
        }
    );
    assert!(output.is_none());
    let mut plan = annotation_flags::shipped("as-shown", target);
    plan.profile = with.map(Into::into);
    let (report, output) = convert_with_plan(source, &plan);
    let said = conversion(&report).render();
    let output = output.unwrap_or_else(|| panic!("{said}"));
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert!(said.contains("destination-profile-replaced"), "{said}");
    (output, said)
}

/// A part 4 document whose first page's own intent names object 7, `profile` of `components`, and
/// whose first page states `resources` and draws `contents`. Objects from 8 are `more`.
fn a_page_drawn_through(
    (components, profile): (u8, &[u8]),
    resources: &str,
    contents: &[u8],
    more: &[String],
    more_pages: Vec<usize>,
) -> Vec<u8> {
    let mut binary_objects = vec![stream(
        &format!("/N {components} /Length {}", profile.len()),
        profile,
    )];
    binary_objects.extend(more.iter().map(|body| body.clone().into_bytes()));
    Conforming {
        page: "/OutputIntents [6 0 R]".to_owned(),
        resources: resources.to_owned(),
        contents: Some((String::new(), contents.to_vec())),
        objects: vec![
            "<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (Custom) \
             /DestOutputProfile 7 0 R >>"
                .to_owned(),
        ],
        binary_objects,
        more_pages,
        ..Conforming::default()
    }
    .build()
}

/// The shipped sRGB profile with two colorant tags exchanged, as a scanner's: ISO 32000-2
/// §8.6.5.5's Table 67 admits it in an `ICCBased` space, and section 6.2.3 does not in an intent.
fn a_scanners() -> Vec<u8> {
    a_destination_profile_drawn_through::exchanged(*b"scnr")
}

/// 3436-C02. The object a page's intent names is a colour space's as well, and the profile written
/// for the intent is not that space's: every mark is `ICCBased`, and none may move.
#[test]
fn a_colour_space_over_the_replaced_profile_of_a_page_keeps_it() {
    let source = a_page_drawn_through(
        (3, &a_scanners()),
        "/ColorSpace << /C [/ICCBased 7 0 R] >>",
        b"/C cs 1 0.25 0 sc 10 10 50 50 re f",
        &[],
        vec![],
    );
    let (_, said) = keeps_every_colour(&source);
    assert!(said.contains("draws a colour that this moves"), "{said}");
}

/// The same of the catalog's intent (ADR 9816), at part 2.
#[test]
fn a_colour_space_over_the_replaced_profile_of_the_document_keeps_it() {
    let source = Conforming {
        catalog: "/OutputIntents [<< /Type /OutputIntent /S /GTS_PDFA1 \
                  /OutputConditionIdentifier (Custom) /DestOutputProfile 6 0 R >>]"
            .to_owned(),
        resources: "/ColorSpace << /C [/ICCBased 6 0 R] >>".to_owned(),
        contents: Some((
            String::new(),
            b"/C cs 1 0.25 0 sc 10 10 50 50 re f".to_vec(),
        )),
        binary_objects: vec![stream("/N 3", &a_scanners())],
        ..Conforming::part_two()
    }
    .build();
    each_page_keeps_its_colours(&source, None);
}

/// And where the catalog's entry is an object, named by the profile's `/Alternate` as well.
#[test]
fn a_replaced_profile_that_is_an_alternate_stays_the_alternate() {
    let source = Conforming {
        catalog: "/OutputIntents [6 0 R]".to_owned(),
        resources: "/ColorSpace << /C [/ICCBased 8 0 R] >>".to_owned(),
        contents: Some((
            String::new(),
            b"/C cs 1 0.25 0 sc 10 10 50 50 re f 0 0.4 0.6 rg 70 70 50 50 re f".to_vec(),
        )),
        objects: vec![
            "<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (Custom) \
             /DestOutputProfile 7 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream("/N 3", &a_scanners()),
            stream("/N 3 /Alternate [/ICCBased 7 0 R]", SRGB),
        ],
        ..Conforming::part_two()
    }
    .build();
    each_page_keeps_its_colours(&source, None);
}

/// 3436-C05. ISO 32000-2 §8.6.5.6 has `DefaultRGB` stand in for `DeviceRGB` on the page that states
/// it, so the scanner's profile goes there and the colours stay.
#[test]
fn a_scanners_profile_of_a_page_becomes_that_pages_default_colour_space() {
    let source = a_page_drawn_through(
        (3, &a_scanners()),
        "",
        b"1 0.25 0 rg 10 10 50 50 re f",
        &[a_page("", "9 0 R", ""), blue()],
        vec![8],
    );
    let (output, said) = keeps_every_colour(&source);
    assert!(said.contains("DefaultRGB of the pages it drew"), "{said}");
    let [first, second] = defaults_stated(&output)
        .try_into()
        .expect("the fixture has two pages");
    assert!(first && !second, "the default is the first page's alone");
}

/// The contents of a page of its own colour, blue.
fn blue() -> String {
    let drawn = "0 0 1 rg 0 0 50 50 re f";
    format!("<< /Length {} >>\nstream\n{drawn}\nendstream", drawn.len())
}

/// Whether each page of `bytes` states a `DefaultRGB`.
fn defaults_stated(bytes: &[u8]) -> Vec<bool> {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    pdf_model::Pages::new(&document)
        .every()
        .into_iter()
        .flatten()
        .map(|page| {
            document
                .get_key(&page.resources, "ColorSpace")
                .as_dict()
                .is_some_and(|spaces| spaces.get("DefaultRGB").is_some())
        })
        .collect()
}

/// Two pages that name one resource dictionary, one of them with an intent of its own: a default
/// written there would colour the other page too, so the profile is replaced and the loss named.
#[test]
fn a_page_that_shares_its_resources_is_given_no_default_of_its_own() {
    let shared = |more: &str| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
             /Resources 10 0 R {more} >>"
        )
    };
    let source = a_page_drawn_through(
        (3, &a_scanners()),
        "",
        b"1 0.25 0 rg 10 10 50 50 re f",
        &[
            shared("/OutputIntents [6 0 R]"),
            shared(""),
            "<< /ProcSet [/PDF] >>".to_owned(),
        ],
        vec![8, 9],
    );
    let (output, _) = moves_a_colour(&source, None);
    let (before, after) = (every_page_drawn(&source), every_page_drawn(&output));
    assert_drawn_within(&before[2], &after[2], 1.0 / 255.0);
}

/// Two pages that name one resource dictionary and one intent share the default as well.
#[test]
fn pages_that_share_their_resources_and_their_profile_share_the_default() {
    let shared = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
                  /Resources 10 0 R /OutputIntents [6 0 R] >>"
        .to_owned();
    let source = a_page_drawn_through(
        (3, &a_scanners()),
        "",
        b"1 0.25 0 rg 10 10 50 50 re f",
        &[shared.clone(), shared, "<< /ProcSet [/PDF] >>".to_owned()],
        vec![8, 9],
    );
    let (output, _) = keeps_every_colour(&source);
    assert_eq!(defaults_stated(&output), [true; 3]);
}

/// 3436-C06. The loss is asked of the pages the profile drew: this one draws nothing, and the page
/// that draws a grey states no intent.
#[test]
fn a_page_profile_replaced_beside_another_pages_grey_loses_nothing() {
    let source = a_page_drawn_through(
        (3, &a_profile_short_of_a_tag()),
        "",
        b"",
        &[
            a_page("", "9 0 R", ""),
            "<< /Length 22 >>\nstream\n0.5 g 0 0 50 50 re f  \nendstream".to_owned(),
        ],
        vec![8],
    );
    keeps_every_colour(&source);
}

/// 3436-C07. The profile the operator names is the one written where it is of the family the page
/// needs, and where it is not the report says so and names the one written.
#[test]
fn a_page_profile_is_replaced_by_the_one_the_operator_names() {
    let press = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/icc/GRACoL2006_Coated1v2.icc"
    ))
    .expect("the shipped profile is in the tree");
    let short = short_of(&press, *b"cprt");
    let source = a_page_drawn_through(
        (4, &short),
        "",
        b"1 0.25 0 0 k 10 10 50 50 re f",
        &[],
        vec![],
    );
    let (output, said) = moves_a_colour(&source, Some(press.clone()));
    assert!(
        said.contains("named with --output-intent-profile"),
        "{said}"
    );
    assert_eq!(page_profile(&output), press);
    let (output, said) = moves_a_colour(&source, Some(SRGB.to_vec()));
    assert!(said.contains("is not an output or a monitor"), "{said}");
    assert_ne!(page_profile(&output), press);
}

/// The profile the first page's own output intent names.
fn page_profile(bytes: &[u8]) -> Vec<u8> {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document)
        .every()
        .into_iter()
        .flatten()
        .next()
        .expect("a page");
    let intents = document.get_key(&page.dict, "OutputIntents");
    let intent = document.resolve(&intents.as_array().expect("an array")[0]);
    let profile = document.get_key(intent.as_dict().expect("an intent"), "DestOutputProfile");
    document
        .decoded_stream_data(profile.as_stream().expect("a stream"))
        .expect("it decodes")
        .to_vec()
}

/// Whether part 2 writes `source`; every page of what it writes is drawn as it was.
fn no_page_is_recoloured(source: &[u8]) -> bool {
    let (_, output) = to_part_two(source);
    if let Some(output) = &output {
        for (before, after) in every_page_drawn(source)
            .iter()
            .zip(&every_page_drawn(output))
        {
            assert_drawn_within(before, after, 1.0 / 255.0);
        }
    }
    output.is_some()
}

/// 3436-C04. An annotation is one object with one appearance, so where two pages of different
/// defaults list it no copy is right on both, and no page is recoloured to have one.
#[test]
fn an_annotation_listed_by_two_pages_of_different_colours_is_not_recoloured() {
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
            "<< /Type /Annot /Subtype /Stamp /Rect [10 10 110 110] /F 4 /Contents (stamped) \
             /AP << /N 8 0 R >> >>"
                .to_owned(),
            a_page("", "4 0 R", "/Annots [10 0 R]"),
        ],
        vec![9, 11],
    );
    assert!(!no_page_is_recoloured(&source));
}

/// 3436-C11. A Type 3 font is one object on every page that shows it, and a form its glyphs draw is
/// drawn in the colours of each: whatever is written, both pages stay as they were.
#[test]
fn a_form_a_type_3_glyph_draws_on_two_pages_is_not_recoloured() {
    let glyph = "100 0 d0 /F Do";
    let shown = "BT /T 50 Tf 20 20 Td (a) Tj ET";
    let source = under_a_cmyk_intent(
        &format!(
            "/ColorSpace << /DefaultRGB {EXCHANGED} >> /XObject << /F 8 0 R >> \
             /Font << /T 9 0 R >>"
        ),
        shown.as_bytes(),
        &[
            UNRESOURCED.to_owned(),
            "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 100 100] \
             /FontMatrix [0.01 0 0 0.01 0 0] /FirstChar 97 /LastChar 97 /Widths [100] \
             /Encoding << /Type /Encoding /Differences [97 /a] >> /CharProcs << /a 10 0 R >> >>"
                .to_owned(),
            format!("<< /Length {} >>\nstream\n{glyph}\nendstream", glyph.len()),
            a_page("/XObject << /F 8 0 R >> /Font << /T 9 0 R >>", "4 0 R", ""),
        ],
        vec![11],
    );
    assert!(no_page_is_recoloured(&source));
}

/// The same where the glyph and a form beside it name resources of the page, which the conversion
/// writes into each.
#[test]
fn a_form_beside_the_resources_a_type_3_glyph_is_given_is_not_recoloured() {
    let glyph = "100 0 d0 /E gs /F Do";
    let named = "/E gs 0 0 5 5 re f";
    let table = "/XObject << /F 8 0 R /G 12 0 R >> /Font << /T 9 0 R >> \
                 /ExtGState << /E << /Type /ExtGState /LW 1 >> >>";
    let contents = "/G Do BT /T 50 Tf 20 20 Td (a) Tj ET";
    let source = under_a_cmyk_intent(
        &format!("/ColorSpace << /DefaultRGB {EXCHANGED} >> {table}"),
        contents.as_bytes(),
        &[
            UNRESOURCED.to_owned(),
            "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 100 100] \
             /FontMatrix [0.01 0 0 0.01 0 0] /FirstChar 97 /LastChar 97 /Widths [100] \
             /Encoding << /Type /Encoding /Differences [97 /a] >> /CharProcs << /a 10 0 R >> >>"
                .to_owned(),
            format!("<< /Length {} >>\nstream\n{glyph}\nendstream", glyph.len()),
            a_page(table, "4 0 R", ""),
            format!(
                "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /Length {} >>\n\
                 stream\n{named}\nendstream",
                named.len()
            ),
        ],
        vec![11],
    );
    assert!(no_page_is_recoloured(&source));
}

/// 3436-C01. A default colour space written as a small nest of arrays that reach each other ten
/// ways at every level is read once for each object, and one that leads to itself ends.
#[test]
fn a_default_colour_space_of_many_ways_ends() {
    let ten = |object: usize| format!("[{}]", format!("{object} 0 R ").repeat(10));
    let mut objects = vec![UNRESOURCED.to_owned()];
    objects.extend((10..21).map(ten));
    objects.push("[/ICCBased 6 0 R]".to_owned());
    objects.push("[/DeviceN [/A] 21 0 R 21 0 R]".to_owned());
    let resources = "/ColorSpace << /DefaultCMYK 9 0 R /DefaultGray 21 0 R >> \
                     /XObject << /F 8 0 R >>";
    let _ = to_part_two(&under_a_cmyk_intent(resources, b"/F Do", &objects, vec![]));
}

/// The pages, objects 3 and 9, and whether the object reference of each names the form its page
/// draws, for a structure tree of `items`, objects from 10.
fn each_reference_names_its_pages_form(items: &[String]) {
    let mut more = vec![
        UNRESOURCED.replace("/Subtype /Form", "/Subtype /Form /StructParent 0"),
        a_page("/XObject << /F 8 0 R >>", "4 0 R", "/StructParents 1"),
    ];
    more.extend_from_slice(items);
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
    let mut named = BTreeSet::new();
    for number in 1..held.next_object_number_searched() {
        let object = held.get(held.defined_id(number));
        let direct = object
            .as_array()
            .map_or_else(|| vec![object.clone()], <[Object]>::to_vec);
        for item in direct {
            let Some(item) = item.as_dict() else { continue };
            if let Some(form) = item.get("Obj").and_then(Object::as_reference) {
                named.insert(form);
            }
        }
    }
    let drawn: BTreeSet<ObjectId> = pdf_model::Pages::new(&held)
        .every()
        .into_iter()
        .flatten()
        .filter_map(|page| {
            held.get_key(&page.resources, "XObject")
                .as_dict()?
                .get("F")?
                .as_reference()
        })
        .collect();
    assert_eq!(drawn.len(), 2, "each page has its own copy");
    assert_eq!(named, drawn);
}

/// The structure tree root of [`each_reference_names_its_pages_form`], object 10, over element 11.
const TREE: &str = "<< /Type /StructTreeRoot /K 11 0 R /ParentTree << /Nums [0 11 0 R] >> \
                    /ParentTreeNextKey 1 >>";

/// 3436-C08. The children of an element may be an array of its own.
#[test]
fn object_references_in_an_array_of_their_own_name_their_pages_forms() {
    each_reference_names_its_pages_form(&[
        TREE.to_owned(),
        "<< /Type /StructElem /S /Figure /Alt (a square) /P 10 0 R /K 12 0 R >>".to_owned(),
        "[<< /Type /OBJR /Pg 3 0 R /Obj 8 0 R >> << /Type /OBJR /Pg 9 0 R /Obj 8 0 R >>]"
            .to_owned(),
    ]);
}

/// ISO 32000-2 §14.7.5.3, Table 358: an object reference that states no `/Pg` is on the page its
/// element states.
#[test]
fn an_object_reference_without_a_page_is_on_its_elements() {
    let element = |page: u32, item: u32| {
        format!(
            "<< /Type /StructElem /S /Figure /Alt (a square) /P 10 0 R /Pg {page} 0 R \
             /K {item} 0 R >>"
        )
    };
    each_reference_names_its_pages_form(&[
        "<< /Type /StructTreeRoot /K [11 0 R 12 0 R] /ParentTree << /Nums [0 11 0 R] >> \
         /ParentTreeNextKey 1 >>"
            .to_owned(),
        element(3, 13),
        element(9, 14),
        "<< /Type /OBJR /Obj 8 0 R >>".to_owned(),
        "<< /Type /OBJR /Obj 8 0 R >>".to_owned(),
    ]);
}
