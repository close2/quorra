//! A page showing an `Adobe-Identity` composite font no reader can name, photographed as the window
//! draws it (owner answer A570's second remedy, ADR 2394).
//!
//! The expected values come from ISO 32000-2: §9.7.5.2 (an identity `CMap` over a font the file does
//! not embed is the invalidity the photograph repairs), §9.10.2 (a font with no `/ToUnicode` and a
//! character collection of `Identity` names no character for its codes, so the page reads back
//! nothing), §8.3.2.3 (72 units to the inch, so the fixture's 200-unit page at 300 dpi is 833⅓
//! pixels, which `TargetSpec::for_page` rounds up to 834 — the rounding is that function's choice,
//! ADR 0064, the standard stating none), §8.9.4 (an image fills the unit square of
//! the space `cm` sets up) and §7.7.3.3's `/Rotate`; and from A570's reading: the loss is
//! `text-as-image`, both shipped profiles carry it, and a page whose text a reader can extract is
//! never photographed.
use super::annotation_flags::shipped;
use super::{ArchivePlan, decision, holds, written};
use super::{Conforming, Decision, Level, Target, a_supplied_font, conversion, convert_with_plan};
use pdf_archive::Verdict;
use pdf_archive_convert::{Authorisations, Loss};
use pdf_model::Pages;
use pdf_syntax::object::Object;
use pdf_syntax::{Document, Limits};
use pdf_transform::render::{Drawing, Sizing};
use std::fmt::Write as _;

/// The fixture's page: a grey block in `CalGray`, then a string in `Identity-H` over an
/// `Adobe-Identity` `CIDFontType2` named `Arial` with no program and no `/ToUnicode`, then
/// `extra` — and `page` added to the page dictionary, `fonts` to its font resources and `more` as
/// objects 9 and up.
pub(super) fn a_page_no_reader_can_read(
    fonts: &str,
    extra: &[u8],
    page: &str,
    more: &[&str],
) -> Vec<u8> {
    Conforming {
        resources: format!(
            "/Font << /F1 6 0 R {fonts} >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
             [0.9505 1.0 1.089] >>] >>"
        ),
        page: page.to_owned(),
        contents: Some((
            String::new(),
            [
                &b"/CS0 cs 0.5 sc 20 30 120 40 re f BT /F1 12 Tf 10 100 Td <00240025> Tj ET "[..],
                extra,
            ]
            .concat(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /Type0 /BaseFont /Arial /Encoding /Identity-H \
             /DescendantFonts [7 0 R] >>"
                .to_owned(),
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Arial /CIDSystemInfo \
             << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 8 0 R \
             /DW 1000 /W [36 [667 667]] >>"
                .to_owned(),
            "<< /Type /FontDescriptor /FontName /Arial /Flags 32 \
             /FontBBox [-665 -325 2000 1006] /ItalicAngle 0 /Ascent 905 /Descent -212 \
             /CapHeight 716 /StemV 80 >>"
                .to_owned(),
        ]
        .into_iter()
        .chain(more.iter().map(|object| (*object).to_owned()))
        .collect(),
        ..Conforming::part_two()
    }
    .build()
}

/// A plan converting to `target` with `text-as-image` authorised and nothing else.
fn photographing(target: Target) -> ArchivePlan {
    let mut plan = a_supplied_font(target, "NotThisFont", &[]);
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::TextAsImage);
    plan.authorised = authorised;
    plan
}

/// The first page of `bytes` as the oracle backend draws it at 300 dpi.
pub(super) fn drawn(bytes: &[u8]) -> pdf_render::Raster {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = Pages::new(&document).get(0).expect("a first page");
    pdf_transform::render::render_page(
        &document,
        &page,
        &pdf_model::view::ViewState::of(&document),
        &pdf_model::content::FontCache::new(),
        &mut render_cpu::CpuRasterizer::new(),
        Drawing {
            size: Sizing::Dpi(300.0),
            page_box: None,
            annotations: true,
        },
        &pdf_transform::Budget::default(),
    )
    .expect("the page draws")
    .raster
}

/// The largest difference of one channel between two rasters of one size.
pub(super) fn largest_difference(left: &pdf_render::Raster, right: &pdf_render::Raster) -> u8 {
    assert_eq!(
        (left.width, left.height),
        (right.width, right.height),
        "one grid"
    );
    left.data
        .iter()
        .zip(&right.data)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap_or(0)
}

/// Converts `source` with `text-as-image` authorised and holds the output to the target and to
/// the window's own drawing of the source.
fn photographed_and_drawn_alike(source: &[u8], target: Target) -> Vec<u8> {
    let (report, output) = convert_with_plan(source, &photographing(target));
    let Decision::Authorised { losses, .. } = decision(&report, "fonts/font-programs-embedded")
    else {
        panic!(
            "the page is photographed under the one loss: {:?}",
            decision(&report, "fonts/font-programs-embedded")
        );
    };
    assert!(losses.iter().eq([Loss::TextAsImage]), "{}", losses.words());
    let output = output.expect("a file is written");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let pages = &conversion(&report).photographed;
    assert_eq!(pages.len(), 1, "{pages:?}");
    assert_eq!((pages[0].page, pages[0].dots_per_inch), (1, 300));
    assert_eq!(pages[0].fonts, ["Arial"]);
    // The sRGB profile read back as an `ICCBased` source is the identity to one level of 255
    // (`pdf_colour::icc`'s own test), and the image's samples are the source raster's at the same
    // grid, so the output drawn at 300 dpi is the source drawn at 300 dpi to that level.
    let difference = largest_difference(&drawn(source), &drawn(&output));
    assert!(
        difference <= 1,
        "the photograph moved a level by {difference}"
    );
    output
}

#[test]
fn a_page_no_reader_can_read_is_photographed_as_it_is_drawn() {
    let source = a_page_no_reader_can_read("", b"", "", &[]);
    let output = photographed_and_drawn_alike(&source, Target::Two(Level::B));
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let page = Pages::new(&held).get(0).expect("a first page");
    let images = held.get_key(&page.resources, "XObject");
    let images = held.resolve(&images);
    let image = held.get_key(
        images.as_dict().expect("an XObject dictionary"),
        "Photograph",
    );
    let Object::Stream(image) = held.resolve(&image) else {
        panic!("the photograph is an image stream");
    };
    assert_eq!(
        (
            held.get_key(&image.dict, "Width"),
            held.get_key(&image.dict, "Height")
        ),
        (Object::Integer(834), Object::Integer(834)),
        "200 units at 300 dpi is 833⅓ pixels, and `for_page`'s choice of rounding up gives 834"
    );
    assert!(
        held.get_key(&page.resources, "Font").is_null(),
        "the page names no font"
    );
}

#[test]
fn a_quarter_turned_page_keeps_its_turn_and_is_drawn_alike() {
    let source = a_page_no_reader_can_read("", b"", "/Rotate 90", &[]);
    photographed_and_drawn_alike(&source, Target::Four(pdf_archive::Flavour::Plain));
}

#[test]
fn the_photograph_is_a_loss_a_caller_authorises() {
    let plan = a_supplied_font(Target::Two(Level::B), "NotThisFont", &[]);
    let (report, output) = convert_with_plan(&a_page_no_reader_can_read("", b"", "", &[]), &plan);
    assert!(output.is_none(), "no file is written");
    let Decision::Unauthorised { losses, .. } = decision(&report, "fonts/font-programs-embedded")
    else {
        panic!("the photograph waits for its authorisation");
    };
    assert!(losses.iter().eq([Loss::TextAsImage]), "{}", losses.words());
}

#[test]
fn a_page_whose_other_text_a_reader_can_extract_is_not_photographed() {
    // Object 9: Helvetica under WinAnsiEncoding, whose codes §9.10.2 names by their glyph names.
    let source = a_page_no_reader_can_read(
        "/F2 9 0 R",
        b"BT /F2 12 Tf 10 150 Td (Hi) Tj ET",
        "",
        &["<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"],
    );
    let (report, output) = convert_with_plan(&source, &photographing(Target::Two(Level::B)));
    assert!(output.is_none(), "no file is written");
    let Decision::Refused(because) = decision(&report, "fonts/font-programs-embedded") else {
        panic!("a page with extractable text is refused by name");
    };
    assert!(
        because.sentence().contains("text a reader can extract"),
        "{}",
        because.sentence()
    );
}

#[test]
fn level_u_refuses_a_page_whose_codes_name_no_character() {
    let source = a_page_no_reader_can_read("", b"", "", &[]);
    let mut plan = photographing(Target::Two(Level::U));
    plan.authorised.authorise(Loss::TextAsImage);
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(output.is_none(), "no file is written");
    let Decision::Refused(because) = decision(&report, "fonts/font-programs-embedded") else {
        panic!("Level U is not offered a page with no text");
    };
    assert!(
        because
            .sentence()
            .contains("PDF/A-2b does not, and would convert"),
        "{}",
        because.sentence()
    );
}

#[test]
fn both_shipped_profiles_carry_the_photograph_and_as_shown_nothing_else_of_the_site() {
    for (name, machine_face) in [("at-least-a-scan", true), ("as-shown", false)] {
        let profile = pdf_archive_convert::profiles::named(name).expect("a shipped profile");
        let configuration =
            pdf_archive_convert::Configuration::read(profile.text, Target::Two(Level::B))
                .expect("the shipped profile reads");
        let authorised = configuration.authorisations(Target::Two(Level::B));
        assert!(authorised.grants(Loss::TextAsImage), "{name}");
        assert_eq!(authorised.grants(Loss::MachineFace), machine_face, "{name}");
    }
}

/// Converts `source` with `text-as-image` and every font loss authorised, and returns what the
/// report lists as substituted, what it lists as photographed, and the output's bytes.
fn photographed_beside(source: &[u8]) -> (Vec<String>, usize, Vec<u8>) {
    let target = Target::Two(Level::B);
    let mut plan = photographing(target);
    plan.authorised.authorise(Loss::MachineFace);
    plan.authorised.authorise(Loss::SubstituteStretch);
    let (report, output) = convert_with_plan(source, &plan);
    let output = output.unwrap_or_else(|| {
        panic!(
            "the page is photographed: {:?}",
            decision(&report, "fonts/font-programs-embedded")
        )
    });
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let converted = conversion(&report);
    let substituted = converted
        .substituted
        .iter()
        .map(|font| font.requested.clone())
        .collect();
    (substituted, converted.photographed.len(), output)
}

/// Object 9, a simple font with no program and no descriptor, which the conversion embeds a
/// shipped face for (ISO 19005-2 section 6.2.11.4.1).
const HELVETICA: &str =
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>";

#[test]
fn a_font_only_the_photographed_content_selected_is_not_reported_embedded() {
    // The page's resources go with its content (`doc/adr/2394`), so a font only that content
    // selected is in no object the output holds: neither the report nor the file's
    // `xmpMM:History` may say a face was embedded for it (`doc/adr/2454`). A space reads back as
    // white space, so the owner's gate still admits the page (§9.10.2).
    let source = a_page_no_reader_can_read(
        "/F2 9 0 R",
        b"BT /F2 12 Tf 10 150 Td ( ) Tj ET",
        "",
        &[HELVETICA],
    );
    let (substituted, photographed, output) = photographed_beside(&source);
    assert_eq!(photographed, 1);
    assert!(substituted.is_empty(), "{substituted:?}");
    let written = String::from_utf8_lossy(&output);
    assert!(
        !written.contains("Helvetica"),
        "no font, no report and no history entry names it"
    );
}

#[test]
fn a_font_an_annotation_on_the_photographed_page_still_shows_is_reported_embedded() {
    // The control: the annotation stays an annotation over the photograph (ADR 2394), and its
    // appearance's resources still select the font, so the output carries it and its face, and
    // the report and the history say so.
    let appearance = "BT /F2 12 Tf 2 2 Td ( ) Tj ET";
    let source = a_page_no_reader_can_read(
        "/F2 9 0 R",
        b"BT /F2 12 Tf 10 150 Td ( ) Tj ET",
        "/Annots [11 0 R]",
        &[
            HELVETICA,
            &format!(
                "<< /Type /XObject /Subtype /Form /BBox [0 0 40 20] /Resources << /Font << /F2 9 \
                 0 R >> >> /Length {} >>\nstream\n{appearance}\nendstream",
                appearance.len() + 1
            ),
            "<< /Type /Annot /Subtype /Square /Rect [150 150 190 170] /F 4 /AP << /N 10 0 R >> >>",
        ],
    );
    let (substituted, photographed, output) = photographed_beside(&source);
    assert_eq!(photographed, 1);
    assert_eq!(substituted, ["Helvetica"]);
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let page = Pages::new(&held).get(0).expect("a first page");
    let annotations = held.get_key(&page.dict, "Annots");
    let annotation = held
        .resolve(&annotations)
        .as_array()
        .and_then(|annotations| annotations.first().cloned())
        .expect("the annotation stays");
    let annotation = held.resolve(&annotation);
    let appearances = held.get_key(annotation.as_dict().expect("a dictionary"), "AP");
    let normal = held.get_key(held.resolve(&appearances).as_dict().expect("an AP"), "N");
    let Object::Stream(normal) = held.resolve(&normal) else {
        panic!("the normal appearance is a stream");
    };
    let resources = held.get_key(&normal.dict, "Resources");
    let fonts = held.get_key(
        held.resolve(&resources).as_dict().expect("resources"),
        "Font",
    );
    let font = held.get_key(held.resolve(&fonts).as_dict().expect("fonts"), "F2");
    let font = held.resolve(&font);
    let descriptor = held.get_key(font.as_dict().expect("the font"), "FontDescriptor");
    let descriptor = held.resolve(&descriptor);
    assert!(
        descriptor
            .as_dict()
            .is_some_and(|descriptor| descriptor.get("FontFile2").is_some()
                || descriptor.get("FontFile").is_some()
                || descriptor.get("FontFile3").is_some()),
        "and the face reported is the face written: {descriptor:?}"
    );
}

// ---------------------------------------------------------------------------------------------
// The wider gate (A694 item 1, ADR 2516): `at-least-a-scan` photographs a page whatever text it shows
// ---------------------------------------------------------------------------------------------
//
// Expected values: §9.10.2 (a Type 1 font under `WinAnsiEncoding` names its characters, so the
// fixture's string reads back as `Hello`), ISO 32000-2 Annex A (the operator summary the base
// standard defines, which `Frobnicate` is not on) and A694 (the loss is `text-as-image` per page,
// the page's text is named in the report, `as-shown`, Level U and Level A keep the refusal).

/// A page showing `Hello` in Helvetica and then an operator the base standard does not define.
pub(super) fn a_page_with_text_and_an_undefined_operator() -> Vec<u8> {
    Conforming {
        resources: "/Font << /F1 6 0 R >>".to_owned(),
        contents: Some((
            String::new(),
            b"BT /F1 12 Tf 10 100 Td (Hello) Tj ET 1 2 Frobnicate".to_vec(),
        )),
        objects: vec![HELVETICA.to_owned()],
        ..Conforming::part_two()
    }
    .build()
}

/// The authorisations a shipped profile states for `target`.
fn authorised_by(profile: &str, target: Target) -> Authorisations {
    let profile = pdf_archive_convert::profiles::named(profile).expect("a shipped profile");
    pdf_archive_convert::Configuration::read(profile.text, target)
        .expect("the shipped profile reads")
        .authorisations(target)
}

/// A plan converting to `target` under what `profile` authorises.
pub(super) fn printing(profile: &str, target: Target) -> ArchivePlan {
    let mut plan = a_supplied_font(target, "NotThisFont", &[]);
    plan.authorised = authorised_by(profile, target);
    plan
}

/// The page of `source`, which fails `row` and which no earlier step of `at-least-a-scan` answers, is
/// kept as its picture under that profile: the output conforms and draws what the source drew
/// (ADR 9870).
pub(super) fn assert_pictured(source: &[u8], target: Target, row: &str) {
    assert_pictured_by(source, &shipped("at-least-a-scan", target), row);
}

/// [`assert_pictured`] under `plan`.
pub(super) fn assert_pictured_by(source: &[u8], plan: &ArchivePlan, row: &str) {
    let target = plan.target;
    let (report, output) = convert_with_plan(source, plan);
    let Decision::Authorised { losses, .. } = decision(&report, row) else {
        panic!("{target}: {row}: {:?}", decision(&report, row));
    };
    assert!(losses.contains(Loss::PageAsImage), "{}", losses.words());
    let output = written(&report, output);
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(conversion(&report).photographed.len(), 1, "{target}");
    assert!(largest_difference(&drawn(source), &drawn(&output)) <= 1);
}

const OPERATORS: &str = "graphics/only-operators-the-base-standard-defines";

#[test]
fn a_page_with_a_fault_of_its_content_stream_is_photographed_under_as_if_printed() {
    let source = a_page_with_text_and_an_undefined_operator();
    let target = Target::Two(Level::B);
    let (report, output) = convert_with_plan(&source, &printing("at-least-a-scan", target));
    let Decision::Authorised { losses, .. } = decision(&report, OPERATORS) else {
        panic!("{:?}", decision(&report, OPERATORS));
    };
    assert!(
        losses.iter().eq([Loss::TextAsImage, Loss::PageAsImage]),
        "{}",
        losses.words()
    );
    let output = output.expect("a file is written");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let pages = &conversion(&report).photographed;
    assert_eq!(pages.len(), 1, "{pages:?}");
    assert_eq!(pages[0].page, 1);
    assert_eq!(pages[0].text, "Hello");
    assert_eq!(pages[0].requirements, [OPERATORS]);
    assert!(pages[0].anywhere);
    // The file's own history says that the page's text lies under its picture, the JSON report names
    // that text, and the operator is in no content stream of the output.
    let recorded = conversion(&report)
        .recorded
        .as_ref()
        .expect("a history entry");
    assert!(recorded.contains("invisible"), "{recorded}");
    let packet = String::from_utf8(super::document_packet(&output)).expect("the packet is UTF-8");
    assert!(
        packet.contains("invisible"),
        "the file's own history says where the text is:\n{packet}"
    );
    let json = conversion(&report).to_json().render();
    assert!(json.contains("\"text\": \"Hello\""), "{json}");
    assert!(json.contains("page-as-image"), "{json}");
    // The photograph is the window's drawing of the source at 300 dpi.
    let difference = largest_difference(&drawn(&source), &drawn(&output));
    assert!(
        difference <= 1,
        "the photograph moved a level by {difference}"
    );
}

/// A page whose `/Contents` is the object the catalog names as its `/Metadata`, the shape a
/// producer leaves that reuses an object number in an update while an older page still names it.
/// Read as a content stream the packet is undefined operators and hexadecimal strings of every
/// length, so the page is photographed; what is left of the object is the packet, and the
/// content-stream rewrites leave it to the packet's writers (`doc/adr/2640`).
#[test]
fn a_photographed_page_whose_contents_are_the_packet_keeps_the_packet() {
    let source = Conforming {
        objects: vec![
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> \
             /Contents 5 0 R >>"
                .to_owned(),
        ],
        more_pages: vec![6],
        ..Conforming::part_two()
    }
    .build();
    for target in [
        Target::Two(Level::B),
        Target::Four(pdf_archive::Flavour::Plain),
    ] {
        let (report, output) = convert_with_plan(&source, &printing("at-least-a-scan", target));
        let output = output.unwrap_or_else(|| panic!("a file is written: {report:?}"));
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{:?}",
            holds(&output, target)
        );
        let pages = &conversion(&report).photographed;
        assert_eq!(
            pages.iter().map(|page| page.page).collect::<Vec<_>>(),
            [2],
            "{pages:?}"
        );
        let packet =
            String::from_utf8(super::document_packet(&output)).expect("the packet is UTF-8");
        assert!(
            !packet.contains("0>"),
            "a digit was written into the packet:\n{packet}"
        );
        // §7.3.4.3's digit had nowhere left to go, so the photograph answers the row.
        let Decision::Authorised { losses, .. } =
            decision(&report, "file-structure/hexadecimal-string-digits")
        else {
            panic!(
                "{:?}",
                decision(&report, "file-structure/hexadecimal-string-digits")
            );
        };
        assert!(
            losses.iter().any(|loss| loss == Loss::PageAsImage),
            "{}",
            losses.words()
        );
    }
}

/// A page whose text and undefined operator share a content stream with `extra`.
fn a_page_with_a_fault_and(extra: &[u8], objects: Vec<String>, resources: &str) -> Vec<u8> {
    let mut content = b"BT /F1 12 Tf 10 100 Td (Hello) Tj ET 1 2 Frobnicate ".to_vec();
    content.extend_from_slice(extra);
    let mut all = vec![HELVETICA.to_owned()];
    all.extend(objects);
    Conforming {
        resources: format!("/Font << /F1 6 0 R >> {resources}"),
        contents: Some((String::new(), content)),
        objects: all,
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn a_fault_of_the_page_s_own_content_is_photographed_as_the_window_draws_it() {
    // `re` wants four operands; the window skips it and draws the rest (ISO 32000-2 section 7.8.2).
    let source = a_page_with_a_fault_and(b"10 re f", Vec::new(), "");
    let target = Target::Two(Level::B);
    let (report, output) = convert_with_plan(&source, &printing("at-least-a-scan", target));
    let output = output.unwrap_or_else(|| panic!("{:?}", decision(&report, OPERATORS)));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(conversion(&report).photographed.len(), 1);
}

#[test]
fn a_text_object_the_stream_ends_inside_and_a_keyword_inside_an_array_are_baked_in() {
    // ISO 32000-2 section 7.8.2 has the window act on the stream's objects in order, so the glyphs
    // shown before the stream's end are painted (section 9.3.6 clips only at `ET`), and a keyword
    // inside an array (section 7.3.6) draws nothing while the strings around it are the stream's.
    for extra in [
        &b"BT /F1 12 Tf 10 50 Td (World) Tj"[..],
        &b"BT /F1 12 Tf 10 50 Td [(Wor) Tj (ld)] TJ ET"[..],
    ] {
        let source = a_page_with_a_fault_and(extra, Vec::new(), "");
        let target = Target::Two(Level::B);
        let (report, output) = convert_with_plan(&source, &printing("at-least-a-scan", target));
        let output = output.unwrap_or_else(|| panic!("{:?}", decision(&report, OPERATORS)));
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        assert_eq!(
            conversion(&report).photographed.len(),
            1,
            "{}",
            conversion(&report).render()
        );
        let difference = largest_difference(&drawn(&source), &drawn(&output));
        assert!(
            difference <= 1,
            "the photograph moved a level by {difference}"
        );
    }
}

#[test]
fn a_page_whose_own_content_stream_is_damaged_part_way_is_photographed_as_the_window_draws_it() {
    // A Flate stream whose RFC 1950 check value disagrees: every byte decodes (ISO 32000-2
    // section 7.4.4.1), and the window draws the page's own `/Contents` from them.
    let marks = b"BT /F1 12 Tf 10 100 Td (Hello) Tj ET 1 2 Frobnicate 0 0 1 rg 20 20 50 50 re f";
    let mut data = pdf_syntax::serialize::flate_encode(marks, 9).expect("the marks compress");
    let last = data.last_mut().expect("a check value ends the stream");
    *last ^= 0xff;
    let source = Conforming {
        resources: "/Font << /F1 6 0 R >>".to_owned(),
        contents: Some(("/Filter /FlateDecode".to_owned(), data)),
        objects: vec![HELVETICA.to_owned()],
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::B);
    let (report, output) = convert_with_plan(&source, &printing("at-least-a-scan", target));
    let output = output.unwrap_or_else(|| panic!("{:?}", decision(&report, OPERATORS)));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(conversion(&report).photographed.len(), 1);
    let difference = largest_difference(&drawn(&source), &drawn(&output));
    assert!(
        difference <= 1,
        "the photograph moved a level by {difference}"
    );
}

#[test]
fn a_page_the_window_could_not_draw_whole_is_photographed_at_a_loss_of_its_own() {
    // An image behind a filter this reader does not run: the window draws a page without the
    // picture, and the photograph takes it at a loss that says so. An image whose own bytes stop
    // short of its grid is the file's fault instead, and is drawn as the file carries it (ADR 3325).
    let image = String::from_utf8_lossy(&super::stream(
        "/Type /XObject /Subtype /Image /Width 4 /Height 4 /ColorSpace /DeviceGray \
         /BitsPerComponent 8 /Filter /Frobnicate /Length 16",
        &[0; 16],
    ))
    .into_owned();
    let source = a_page_with_a_fault_and(
        b"q 10 0 0 10 0 0 cm /Im0 Do Q",
        vec![image],
        "/XObject << /Im0 7 0 R >>",
    );
    let target = Target::Two(Level::B);
    let mut plan = printing("at-least-a-scan", target);
    plan.authorised.picture_incomplete = false;
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(output.is_none(), "no file is written");
    assert_eq!(
        conversion(&report).photographed,
        [] as [pdf_archive_convert::PhotographedPage; 0]
    );
    assert!(matches!(
        decision(&report, OPERATORS),
        Decision::Refused(pdf_archive_convert::Because::TheFence(_))
    ));
    let (report, output) = convert_with_plan(&source, &printing("at-least-a-scan", target));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(conversion(&report).photographed[0].missing.len(), 1);
}

#[test]
fn as_shown_keeps_the_refusal_of_a_fault_of_the_content_stream() {
    let source = a_page_with_text_and_an_undefined_operator();
    let (report, output) = convert_with_plan(&source, &shipped("as-shown", Target::Two(Level::B)));
    assert!(output.is_none(), "no file is written");
    assert!(matches!(
        decision(&report, OPERATORS),
        Decision::Refused(pdf_archive_convert::Because::TheFence(_))
    ));
}

#[test]
fn nothing_is_photographed_where_the_loss_was_not_authorised() {
    let source = a_page_with_text_and_an_undefined_operator();
    let mut plan = printing("at-least-a-scan", Target::Two(Level::B));
    plan.authorised.page_as_image = false;
    // Nor is the whole document taken as pictures, which the profile grants as a loss of its own.
    plan.authorised.document_as_images = false;
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(output.is_none(), "no file is written");
    assert!(matches!(
        decision(&report, OPERATORS),
        Decision::Refused(pdf_archive_convert::Because::TheFence(_))
    ));
}

#[test]
fn level_a_keeps_the_refusal_of_a_fault_of_the_content_stream() {
    let source = a_page_with_text_and_an_undefined_operator();
    let (report, output) =
        convert_with_plan(&source, &printing("at-least-a-scan", Target::Two(Level::A)));
    assert!(output.is_none(), "no file is written");
    assert!(
        matches!(
            decision(&report, OPERATORS),
            Decision::Refused(pdf_archive_convert::Because::TheFence(_))
        ),
        "2a"
    );
    assert_eq!(
        conversion(&report).photographed,
        [] as [pdf_archive_convert::PhotographedPage; 0]
    );
}

#[test]
fn every_part_four_flavour_photographs_a_page_under_as_if_printed() {
    let source = Conforming {
        target: Target::Four(pdf_archive::Flavour::Plain),
        resources: "/Font << /F1 6 0 R >>".to_owned(),
        contents: Some((
            String::new(),
            b"BT /F1 12 Tf 10 100 Td (Hello) Tj ET 1 2 Frobnicate".to_vec(),
        )),
        objects: vec![HELVETICA.to_owned()],
        ..Conforming::default()
    }
    .build();
    let target = Target::Four(pdf_archive::Flavour::Plain);
    let (report, output) = convert_with_plan(&source, &printing("at-least-a-scan", target));
    let output = output.expect("a file is written");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(conversion(&report).photographed.len(), 1);
}

#[test]
fn the_text_a_report_names_is_cut_where_a_page_holds_more_than_the_bound() {
    let text = "word ".repeat(pdf_archive_convert::MAX_TEXT_CHARS);
    let shown = format!(
        "BT /F1 12 Tf 10 100 Td ({}) Tj ET 1 2 Frobnicate",
        text.trim_end()
    );
    let source = Conforming {
        resources: "/Font << /F1 6 0 R >>".to_owned(),
        contents: Some((String::new(), shown.into_bytes())),
        objects: vec![HELVETICA.to_owned()],
        ..Conforming::part_two()
    }
    .build();
    let (report, _) =
        convert_with_plan(&source, &printing("at-least-a-scan", Target::Two(Level::B)));
    let pages = &conversion(&report).photographed;
    assert_eq!(pages.len(), 1, "{pages:?}");
    assert!(pages[0].text.chars().count() <= pdf_archive_convert::MAX_TEXT_CHARS);
    assert!(pages[0].text_elided > 0, "{}", pages[0].text_elided);
}

#[test]
fn a_photograph_is_in_the_files_own_history_at_level_b_whatever_else_the_packet_needs() {
    // The fixture's packet already states Level B's identification, so nothing else asks for the
    // packet to be edited and the loss is recorded for its own sake (ADR 2394 item 5).
    let source = a_page_no_reader_can_read("", b"", "", &[]);
    let output = photographed_and_drawn_alike(&source, Target::Two(Level::B));
    let packet = String::from_utf8(super::document_packet(&output)).expect("the packet is UTF-8");
    assert!(packet.contains("xmpMM:History"), "{packet}");
    assert!(packet.contains("losing text-as-image"), "{packet}");
}

/// `bytes` with `faulty` more pages that share the first page's content and `clean` more that show
/// one word, added by an incremental update (§7.5.6) of the page tree.
pub(super) fn with_more_pages(bytes: Vec<u8>, faulty: usize, clean: usize) -> Vec<u8> {
    with_more_pages_in("6 0 R", bytes, faulty, clean)
}

/// [`with_more_pages`], `font` being what each page added shows its text in.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "a fixture builder: object numbers and counts a few dozen at most, no input is hostile"
)]
fn with_more_pages_in(font: &str, mut bytes: Vec<u8>, faulty: usize, clean: usize) -> Vec<u8> {
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let previous = text
        .rsplit_once("startxref\n")
        .expect("xref")
        .1
        .lines()
        .next()
        .expect("offset")
        .to_owned();
    let first_new = 14_usize;
    let pages = faulty + clean;
    let content = first_new + pages;
    let kids = (0..pages).fold(String::new(), |mut kids, index| {
        let _ = write!(kids, " {} 0 R", first_new + index);
        kids
    });
    let mut offsets = Vec::new();
    let tree = bytes.len();
    bytes.extend_from_slice(
        format!(
            "2 0 obj\n<< /Type /Pages /Kids [3 0 R{kids}] /Count {} >>\nendobj\n",
            pages + 1
        )
        .as_bytes(),
    );
    for index in 0..pages {
        offsets.push(bytes.len());
        let contents = if index < faulty { 4 } else { content };
        bytes.extend_from_slice(
            format!(
                "{} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << \
                 /Font << /F1 {font} >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                 [0.9505 1.0 1.089] >>] >> >> /Contents {contents} 0 R >>\nendobj\n",
                first_new + index
            )
            .as_bytes(),
        );
    }
    let shown = "BT /F1 12 Tf 10 100 Td (Clean) Tj ET";
    offsets.push(bytes.len());
    bytes.extend_from_slice(
        format!(
            "{content} 0 obj\n<< /Length {} >>\nstream\n{shown}\nendstream\nendobj\n",
            shown.len()
        )
        .as_bytes(),
    );
    let xref = bytes.len();
    let mut table = format!(
        "xref\n2 1\n{tree:010} 00000 n \n{first_new} {}\n",
        pages + 1
    );
    for offset in offsets {
        let _ = writeln!(table, "{offset:010} 00000 n ");
    }
    bytes.extend_from_slice(
        format!(
            "{table}trailer\n<< /Size {} /Root 1 0 R /Prev {previous} /ID \
             [<12345678901234567890123456789012> <12345678901234567890123456789012>] >>\n\
             startxref\n{xref}\n%%EOF\n",
            content + 1
        )
        .as_bytes(),
    );
    bytes
}

/// A page showing an `Adobe-Identity` font no reader can read beside an undefined operator, and two
/// more showing a `TrueType` font whose program stops part way.
///
/// The first page cannot be photographed for its font while the operator stands, so no face is
/// embedded and the damaged program stays; with the operator's page pictured, both are answered.
///
/// `page` is added to the first page's dictionary, `encoding` to the damaged font's and `shown` to
/// the first page's text; object 12 is an appearance painting red beside an undefined operator, and
/// object 13 content with a string that does not end.
fn a_fault_that_holds_back_the_font_of_other_pages(
    page: &str,
    encoding: &str,
    shown: &str,
) -> Vec<u8> {
    let whole = super::cut_program::zlib_stored(super::LIBERATION_SANS);
    let cut = whole.get(..4096).expect("the face is far longer");
    let advances = super::LIBERATION_SANS_ADVANCES;
    let marks = b"1 0 0 rg 0 0 40 40 re f 1 2 zz\n";
    let unended = b"0 0 1 rg 9 9 9 9 re f (ab\n";
    let first = Conforming {
        page: page.to_owned(),
        resources: "/Font << /F1 6 0 R /F2 8 0 R >>".to_owned(),
        contents: Some((
            String::new(),
            format!("BT /F2 12 Tf 10 100 Td <00240025> Tj {shown} ET 1 2 Frobnicate").into_bytes(),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /TrueType /BaseFont /LiberationSans /FirstChar 32 \
                 /LastChar 126 /Widths [{advances}] /FontDescriptor 7 0 R {encoding} >>"
            ),
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 /FontBBox \
             [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 \
             /StemV 80 /FontFile2 11 0 R >>"
                .to_owned(),
            "<< /Type /Font /Subtype /Type0 /BaseFont /Arial /Encoding /Identity-H \
             /DescendantFonts [9 0 R] >>"
                .to_owned(),
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Arial /CIDSystemInfo \
             << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 10 0 R \
             /DW 1000 /W [36 [667 667]] >>"
                .to_owned(),
            "<< /Type /FontDescriptor /FontName /Arial /Flags 32 /FontBBox \
             [-665 -325 2000 1006] /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 \
             /StemV 80 >>"
                .to_owned(),
        ],
        binary_objects: vec![
            super::stream(
                &format!(
                    "/Filter /FlateDecode /Length {} /Length1 {}",
                    cut.len(),
                    super::LIBERATION_SANS.len()
                ),
                cut,
            ),
            super::stream(
                &format!(
                    "/Type /XObject /Subtype /Form /BBox [0 0 40 40] /Length {}",
                    marks.len()
                ),
                marks,
            ),
            super::stream(&format!("/Length {}", unended.len()), unended),
        ],
        ..Conforming::part_two()
    }
    .build();
    with_more_pages(first, 0, 2)
}

/// The pages (from 1) `at-least-a-scan` keeps as pictures of `source`, whose output conforms.
fn pictured_pages(source: &[u8]) -> Vec<usize> {
    let target = Target::Two(Level::B);
    let (report, output) = convert_with_plan(source, &shipped("at-least-a-scan", target));
    let text = conversion(&report).render();
    let output = output.unwrap_or_else(|| panic!("{text}"));
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "{text}"
    );
    conversion(&report)
        .photographed
        .iter()
        .map(|page| page.page)
        .collect()
}

const WIN_ANSI: &str = "/Encoding /WinAnsiEncoding";

#[test]
fn a_page_whose_font_another_pages_picture_answers_keeps_its_text() {
    // Where the first page shows the damaged font too, that font's row holds all three pages.
    for shown in ["", "/F1 12 Tf (A) Tj"] {
        let source = a_fault_that_holds_back_the_font_of_other_pages("", WIN_ANSI, shown);
        assert_eq!(pictured_pages(&source), [1], "{shown}");
    }
}

#[test]
fn the_row_on_the_most_pages_is_the_first_to_give_its_picture_back() {
    // Page 2 also holds a string that does not end, which the font's picture of the page answers
    // too. Were that row's picture given back first, on as many pages, the font's could not be.
    let source = a_fault_that_holds_back_the_font_of_other_pages("", WIN_ANSI, "");
    let content = b"/Contents 16 0 R";
    let at = source
        .windows(content.len())
        .position(|bytes| bytes == content)
        .expect("page 2 names the shared content");
    let mut source = source;
    source
        .get_mut(at..at.saturating_add(content.len()))
        .expect("it was found there")
        .copy_from_slice(b"/Contents 13 0 R");
    assert_eq!(pictured_pages(&source), [1, 2]);
}

#[test]
fn a_page_whose_font_fails_two_rows_another_pages_picture_answers_keeps_its_text() {
    // With no `/Encoding` the font fails section 6.2.11.6's row beside the program's own, and each
    // row's picture takes the same pages: neither alone gives a page back.
    let source = a_fault_that_holds_back_the_font_of_other_pages("", "", "");
    let (report, _) = convert_with_plan(&source, &shipped("as-shown", Target::Two(Level::B)));
    for row in [
        "fonts/non-symbolic-truetype-uses-a-standard-encoding",
        "fonts/sfnt-programs-follow-their-format",
    ] {
        assert!(
            conversion(&report)
                .decided
                .iter()
                .any(|decided| decided.requirement == row),
            "{row} fails"
        );
    }
    assert_eq!(pictured_pages(&source), [1]);
}

#[test]
fn a_page_keeps_its_text_where_the_answering_picture_is_drawn_with_an_annotations_marks() {
    // The Sound's own marks hold an operator no standard defines, so they are drawn into page 1's
    // picture (ADR 9871); the font's other pages are answered by it all the same.
    let sound = "/Annots [<< /Type /Annot /Subtype /Sound /Rect [20 30 60 70] /F 4 /AP << /N 12 0 R \
                 >> >>]";
    for encoding in [WIN_ANSI, ""] {
        let source = a_fault_that_holds_back_the_font_of_other_pages(sound, encoding, "");
        assert_eq!(pictured_pages(&source), [1], "{encoding}");
    }
}

#[test]
fn only_the_page_holding_the_fault_is_photographed_and_the_others_keep_their_text() {
    let source = with_more_pages(a_page_with_text_and_an_undefined_operator(), 0, 1);
    let target = Target::Two(Level::B);
    let (report, output) = convert_with_plan(&source, &printing("at-least-a-scan", target));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let pages = &conversion(&report).photographed;
    assert_eq!(pages.len(), 1, "{pages:?}");
    assert_eq!(pages[0].page, 1);
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let second = Pages::new(&held).get(1).expect("a second page");
    let resources = held.get_key(&second.dict, "Resources");
    assert!(
        held.resolve(&resources)
            .as_dict()
            .is_some_and(|resources| resources.get("Font").is_some()),
        "the second page keeps its fonts"
    );
}

#[test]
fn the_narrow_gate_photographs_as_many_pages_as_there_are() {
    let target = Target::Two(Level::B);
    let source = with_more_pages(a_page_no_reader_can_read("", b"", "", &[]), 39, 0);
    let (report, output) = convert_with_plan(&source, &photographing(target));
    assert!(output.is_some(), "{}", conversion(&report).render());
    let pages = &conversion(&report).photographed;
    assert_eq!(pages.len(), 40);
    assert!(pages.iter().all(|page| !page.anywhere), "{pages:?}");
}

/// A page showing `count` composite fonts, each of a character collection no route knows, which
/// every route refuses by name (§9.7.5.2: an identity `CMap` over a font the file does not embed).
#[expect(
    clippy::arithmetic_side_effects,
    reason = "a fixture builder: object numbers a few dozen at most, no input is hostile"
)]
fn a_page_of_unknown_collections(count: usize) -> Vec<u8> {
    let mut fonts = String::new();
    let mut shown = Vec::new();
    let mut objects = Vec::new();
    for index in 0..count {
        let type0 = 9 + 2 * index;
        let _ = write!(fonts, "/G{index} {type0} 0 R ");
        shown.extend_from_slice(format!("BT /G{index} 12 Tf 10 100 Td <0024> Tj ET ").as_bytes());
        objects.push(format!(
            "<< /Type /Font /Subtype /Type0 /BaseFont /Unknown{index} /Encoding /Identity-H \
             /DescendantFonts [{} 0 R] >>",
            type0 + 1
        ));
        objects.push(
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Unknown /CIDSystemInfo \
             << /Registry (Custom) /Ordering (Collection) /Supplement 0 >> /FontDescriptor 8 0 R \
             /DW 1000 >>"
                .to_owned(),
        );
    }
    let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
    a_page_no_reader_can_read(&fonts, &shown, "", &objects)
}

/// A `TrueType` face of the letters `A` and `B` alone.
const TWO_LETTERS: &[u8] =
    include_bytes!("../../../pdf-model/tests/fixtures/opentype-selection/glyf.ttf");

/// The operator's face draws no `D`, and nothing names the character of any code the page shows: the
/// page no reader can read is its picture under the narrow gate, the font a simple one too.
#[test]
fn a_simple_font_no_face_goes_in_for_is_photographed_through_the_narrow_gate() {
    let target = Target::Two(Level::B);
    let source = Conforming {
        resources: "/Font << /F1 << /Type /Font /Subtype /TrueType /BaseFont /Unknown0 /FirstChar \
                    68 /LastChar 68 /Widths [600] /Encoding << /Type /Encoding /Differences [68 \
                    /g17] >> /FontDescriptor << /Type /FontDescriptor /FontName /Unknown0 /Flags \
                    32 /FontBBox [0 0 1000 1000] /ItalicAngle 0 /Ascent 800 /Descent -200 \
                    /CapHeight 700 /StemV 80 >> >> >>"
            .to_owned(),
        contents: Some((String::new(), b"BT /F1 12 Tf 10 100 Td (D) Tj ET".to_vec())),
        ..Conforming::part_two()
    }
    .build();
    let mut plan = photographing(target);
    plan.supplied_fonts
        .insert("Unknown0".to_owned(), TWO_LETTERS.into());
    // The letter is a mark the picture lacks, and a face with the glyph would have shown it: that is
    // `picture-incomplete`, which this plan does not take.
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(output.is_none(), "{}", conversion(&report).render());
    plan.authorised.authorise(Loss::PictureIncomplete);
    let (report, output) = convert_with_plan(&source, &plan);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let [page] = conversion(&report).photographed.as_slice() else {
        panic!("{}", conversion(&report).render());
    };
    assert_eq!(page.losses(), [Loss::TextAsImage, Loss::PictureIncomplete]);
    assert!(page.missing[0].contains("F1"), "{:?}", page.missing);
    // The font drawn again would keep the page's content, so where a profile takes that it is asked
    // before the picture; here the window drew no outline to write.
    plan.authorised.authorise(Loss::ProgramRedrawn);
    plan.authorised.authorise(Loss::StandInOutlines);
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(output.is_some(), "{}", conversion(&report).render());
    assert_eq!(conversion(&report).photographed.len(), 1);
    assert_eq!(conversion(&report).redrawn.not_redrawn.len(), 1);
}

#[test]
fn a_font_of_a_collection_no_route_knows_is_photographed_through_the_narrow_gate_too() {
    let target = Target::Two(Level::B);
    let (report, output) =
        convert_with_plan(&a_page_of_unknown_collections(1), &photographing(target));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let pages = &conversion(&report).photographed;
    assert_eq!(pages.len(), 1, "{pages:?}");
    // Its codes choose glyphs of the program the file lacks (§9.7.4.2), so no face could show them.
    assert_eq!(pages[0].losses(), [Loss::TextAsImage]);
}

/// §9.6.2.2 defines the standard fourteen by name, and a content stream that names one no resource
/// dictionary defines is drawn by that name. The face the operator named draws no `C`, so no face goes
/// in, and the page is kept as its picture as it is for a font the file defines.
#[test]
fn a_standard_font_nothing_defines_is_photographed_where_the_operators_face_lacks_a_code() {
    let target = Target::Two(Level::B);
    let source = Conforming {
        contents: Some((
            String::new(),
            b"BT /Helvetica 12 Tf 10 100 Td (AC) Tj ET".to_vec(),
        )),
        ..Conforming::part_two()
    }
    .build();
    let mut plan = printing("at-least-a-scan", target);
    plan.supplied_fonts
        .insert("Helvetica".to_owned(), TWO_LETTERS.into());
    let (report, output) = convert_with_plan(&source, &plan);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let pages = &conversion(&report).photographed;
    assert_eq!(pages.len(), 1, "{pages:?}");
}

/// A page showing `count` simple fonts in the letter `C`, none of which the file embeds.
fn a_page_of_fonts_showing_a_c(count: usize) -> Vec<u8> {
    let mut fonts = String::new();
    let mut shown = String::new();
    for index in 0..count {
        let _ = write!(
            fonts,
            "/G{index} << /Type /Font /Subtype /TrueType /BaseFont /Unknown{index} /Encoding \
             /WinAnsiEncoding /FirstChar 67 /LastChar 67 /Widths [600] /FontDescriptor << /Type \
             /FontDescriptor /FontName /Unknown{index} /Flags 32 /FontBBox [0 0 1000 1000] \
             /ItalicAngle 0 /Ascent 800 /Descent -200 /CapHeight 700 /StemV 80 >> >> "
        );
        let _ = write!(shown, "BT /G{index} 12 Tf 10 100 Td (C) Tj ET ");
    }
    Conforming {
        resources: format!("/Font << {fonts}>>"),
        contents: Some((String::new(), shown.into_bytes())),
        ..Conforming::part_two()
    }
    .build()
}

/// What the tests below convert with: `at-least-a-scan` without the font drawn again, which would write
/// each font so that no page is a picture, and [`TWO_LETTERS`] for each of 300 fonts.
fn pictures_around_refused_fonts(target: Target) -> ArchivePlan {
    let mut plan = printing("at-least-a-scan", target);
    let granted = plan.authorised;
    plan.authorised = Authorisations::default();
    for loss in Loss::ALL {
        if granted.grants(loss) && loss != Loss::ProgramRedrawn {
            plan.authorised.authorise(loss);
        }
    }
    for index in 0..300 {
        plan.supplied_fonts
            .insert(format!("Unknown{index}"), TWO_LETTERS.into());
    }
    plan
}

/// The operator named a face for each font and it draws no `C`, which every one of them shows: each
/// is a refusal of its own. The file is written with the page as its picture however many there are.
#[test]
fn a_document_of_more_refused_fonts_than_are_tried_one_by_one_is_written() {
    let target = Target::Two(Level::B);
    let plan = pictures_around_refused_fonts(target);
    for count in [1, 256, 257, 300] {
        let (report, output) = convert_with_plan(&a_page_of_fonts_showing_a_c(count), &plan);
        let output = output.unwrap_or_else(|| panic!("{count}: {}", conversion(&report).render()));
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        assert_eq!(
            conversion(&report).photographed.len(),
            1,
            "{}",
            conversion(&report).render()
        );
    }
}

/// A font past the last one tried is not refused: no face was looked for it. The page that shows it is a
/// picture for that reason, which the report and the history say, and of no other page.
#[test]
fn a_font_no_face_was_looked_for_is_said_to_be_one() {
    let target = Target::Two(Level::B);
    let mut plan = pictures_around_refused_fonts(target);
    plan.supplied_fonts
        .insert("Sound".to_owned(), super::LIBERATION_SANS.into());
    let sound_font = format!(
        "<< /Type /Font /Subtype /TrueType /BaseFont /Sound /Encoding /WinAnsiEncoding /FirstChar 32 \
         /LastChar 126 /Widths [{}] /FontDescriptor << /Type /FontDescriptor /FontName /Sound /Flags \
         32 /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 \
         /StemV 80 >> >>",
        super::LIBERATION_SANS_ADVANCES
    );
    for (refused, tried) in [(256, true), (257, false)] {
        let source = with_more_pages_in(&sound_font, a_page_of_fonts_showing_a_c(refused), 0, 1);
        let (report, output) = convert_with_plan(&source, &plan);
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        let pages = &conversion(&report).photographed;
        let not_tried: Vec<(usize, &[String])> = pages
            .iter()
            .map(|page| (page.page, page.fonts_not_tried.as_slice()))
            .collect();
        let sound = ["Sound".to_owned()];
        let expected: &[(usize, &[String])] = if tried {
            &[(1, &[])]
        } else {
            &[(1, &[]), (2, &sound)]
        };
        assert_eq!(not_tried, expected, "{refused}");
        let said = "no face was looked for here for Sound";
        assert_eq!(conversion(&report).render().contains(said), !tried);
        let packet = String::from_utf8_lossy(&output).into_owned();
        assert_eq!(packet.contains(said), !tried, "{refused}");
    }
}

// ---------------------------------------------------------------------------------------------
// A tagged document (A707, ADR 2516): the photographed page's leaves leave the structure tree
// ---------------------------------------------------------------------------------------------
//
// Expected values: ISO 32000-2 §14.7.5.2 (an integer in a structure element's `/K` is a
// marked-content identifier on the page the element's `/Pg` names, and a marked-content reference
// names the page its own `/Pg` names), §14.7.5.4 (a page's `/StructParents`), and A707 (under
// `at-least-a-scan`, at 2b and every part 4 flavour, the leaves that name a photographed page go and
// the rest of the tree stays, under `tagging-of-photographed-pages`, per page in the report and
// in the history; Level A keeps the refusal).

/// Two tagged pages: the first shows `Hello` and then an operator the base standard does not
/// define, the second `Kept`. One paragraph element names each page's first marked-content
/// sequence, and the second's also names the first page's second sequence through a
/// marked-content reference.
fn a_tagged_document_with_a_fault_on_its_first_page(target: Target) -> Vec<u8> {
    tagged_with_a_fault(target, super::Packet::Identification)
}

/// [`a_tagged_document_with_a_fault_on_its_first_page`], its catalog's packet `metadata`.
pub(super) fn tagged_with_a_fault(target: Target, metadata: super::Packet) -> Vec<u8> {
    let kept = "/P <</MCID 0>> BDC BT /F1 12 Tf 10 100 Td (Kept) Tj ET EMC";
    let header = Conforming::part_two().header;
    Conforming {
        target,
        header: if matches!(target, Target::Two(_)) {
            header
        } else {
            None
        },
        catalog: "/MarkInfo << /Marked true >> /StructTreeRoot 9 0 R".to_owned(),
        page: "/StructParents 0".to_owned(),
        resources: "/Font << /F1 6 0 R >>".to_owned(),
        contents: Some((
            String::new(),
            b"/P <</MCID 0>> BDC BT /F1 12 Tf 10 100 Td (Hello) Tj ET EMC \
              /P <</MCID 1>> BDC 1 2 Frobnicate EMC"
                .to_vec(),
        )),
        objects: vec![
            HELVETICA.to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 6 \
             0 R >> >> /Contents 8 0 R /StructParents 1 >>"
                .to_owned(),
            format!("<< /Length {} >>\nstream\n{kept}\nendstream", kept.len()),
            "<< /Type /StructTreeRoot /K 10 0 R /ParentTree 13 0 R /ParentTreeNextKey 2 >>"
                .to_owned(),
            "<< /Type /StructElem /S /Document /P 9 0 R /K [11 0 R 12 0 R] >>".to_owned(),
            "<< /Type /StructElem /S /P /P 10 0 R /Pg 3 0 R /K 0 >>".to_owned(),
            "<< /Type /StructElem /S /P /P 10 0 R /Pg 7 0 R /K [0 << /Type /MCR /Pg 3 0 R \
             /MCID 1 >>] >>"
                .to_owned(),
            "<< /Nums [0 [11 0 R 12 0 R] 1 [12 0 R]] >>".to_owned(),
        ],
        more_pages: vec![7],
        metadata,
        ..Conforming::default()
    }
    .build()
}

#[test]
fn a_photographed_page_of_a_tagged_document_leaves_the_structure_tree_and_the_rest_stays() {
    for target in [
        Target::Two(Level::B),
        Target::Four(pdf_archive::Flavour::Plain),
    ] {
        let source = a_tagged_document_with_a_fault_on_its_first_page(target);
        let (report, output) = convert_with_plan(&source, &printing("at-least-a-scan", target));
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{target:?}"
        );
        if let Some(directory) = std::env::var_os("TAGGED_PHOTOGRAPH_ARTIFACTS") {
            let path = std::path::Path::new(&directory).join(format!("tagged-{target:?}.pdf"));
            std::fs::write(path, &output).expect("the artifact is written");
        }
        let Decision::Authorised { losses, .. } = decision(&report, OPERATORS) else {
            panic!("{:?}", decision(&report, OPERATORS));
        };
        assert!(
            losses.iter().eq([
                Loss::TextAsImage,
                Loss::PageAsImage,
                Loss::TaggingOfPhotographedPages
            ]),
            "{}",
            losses.words()
        );
        // The first page's two leaves went: the integer of its own paragraph and the second
        // paragraph's marked-content reference.
        let pages = &conversion(&report).photographed;
        assert_eq!(pages.len(), 1, "{pages:?}");
        assert_eq!((pages[0].page, pages[0].structure_leaves), (1, 2));
        let json = conversion(&report).to_json().render();
        assert!(json.contains("\"structure_leaves\": 2"), "{json}");
        assert!(json.contains("tagging-of-photographed-pages"), "{json}");
        let packet = String::from_utf8(super::document_packet(&output)).expect("UTF-8");
        assert!(
            packet.contains("tagging-of-photographed-pages")
                && packet.contains("2 leaves of the structure tree"),
            "{packet}"
        );
        // The tree is kept, and only the second page's leaf is in it; the photographed page no
        // longer states the parent-tree key of content it does not hold.
        let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
        let catalog = held.catalog().expect("a catalog");
        let root = held.resolve(&held.get_key(&catalog, "StructTreeRoot"));
        let root = root.as_dict().expect("the structure tree is kept");
        let document_element = held.resolve(&held.get_key(root, "K"));
        let document_element = document_element.as_dict().expect("an element");
        let Object::Array(paragraphs) = held.get_key(document_element, "K") else {
            panic!("two paragraphs");
        };
        assert_eq!(paragraphs.len(), 2, "both elements are kept");
        let first = held.resolve(&paragraphs[0]);
        assert!(first.as_dict().expect("an element").get("K").is_none());
        let second = held.resolve(&paragraphs[1]);
        assert_eq!(
            held.get_key(second.as_dict().expect("an element"), "K"),
            Object::Array(vec![Object::Integer(0)].into())
        );
        let every = Pages::new(&held).every();
        let page = |index: usize| every[index].as_ref().expect("a page").dict.clone();
        assert!(page(0).get("StructParents").is_none());
        assert_eq!(page(1).get("StructParents"), Some(&Object::Integer(1)));
    }
}

#[test]
fn a_tagged_document_keeps_the_refusal_where_the_tagging_loss_was_not_authorised() {
    let target = Target::Two(Level::B);
    let source = a_tagged_document_with_a_fault_on_its_first_page(target);
    let mut plan = printing("at-least-a-scan", target);
    plan.authorised.tagging_of_photographed_pages = false;
    // Nor is the whole document taken as pictures, which the profile grants as a loss of its own.
    plan.authorised.document_as_images = false;
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(output.is_none(), "no file is written");
    assert_eq!(
        conversion(&report).photographed,
        [] as [pdf_archive_convert::PhotographedPage; 0]
    );
    // Level A exists to keep the tagging, and is offered no photograph at all.
    let level_a = Target::Two(Level::A);
    let source = a_tagged_document_with_a_fault_on_its_first_page(level_a);
    let (report, output) = convert_with_plan(&source, &printing("at-least-a-scan", level_a));
    assert!(output.is_none(), "no file is written at Level A");
    assert_eq!(
        conversion(&report).photographed,
        [] as [pdf_archive_convert::PhotographedPage; 0]
    );
}

// ---------------------------------------------------------------------------------------------
// A document with optional content (A717): the photograph bakes in the configuration shown
// ---------------------------------------------------------------------------------------------
//
// Expected values: ISO 32000-2 §8.11.4.5 (on opening, `/BaseState` applies to every group and the
// `/OFF` array then adjusts the groups it names: "[t]his state shall be the initial state used by
// all PDF processors"), §8.11.3.2 (content between `BDC /OC` and `EMC` belongs to the group its
// property list names, through the page's `/Properties`), Table 96 (a group's `/Name`), and A717
// (under `at-least-a-scan`, at 2b and every part 4 flavour, a photographed page of such a document is
// drawn in the configuration this viewer shows, under `optional-content-of-photographed-pages`, the
// groups it fixed named per page in the report and in the history; the other pages keep their
// optional content; Level A and Level U keep the refusal).

/// Two pages and two optional content groups, `Shown` on and `Hidden` off by `/D`'s `/OFF`. The
/// first page shows `Hello`, a blue square in `Shown`, a red square in `Hidden`, and then an
/// operator the base standard does not define; the second draws only the blue square in `Shown`.
pub(super) fn a_layered_document_with_a_fault_on_its_first_page(target: Target) -> Vec<u8> {
    let kept = "/OC /L1 BDC 0 0 1 rg 10 10 50 50 re f EMC";
    let header = Conforming::part_two().header;
    Conforming {
        target,
        header: if matches!(target, Target::Two(_)) {
            header
        } else {
            None
        },
        catalog: "/OCProperties << /OCGs [9 0 R 10 0 R] /D << /Name (Default) /Order [9 0 R 10 \
                  0 R] /OFF [10 0 R] >> >>"
            .to_owned(),
        resources: "/Font << /F1 6 0 R >> /Properties << /L1 9 0 R /L2 10 0 R >>".to_owned(),
        contents: Some((
            String::new(),
            b"BT /F1 12 Tf 10 100 Td (Hello) Tj ET \
              /OC /L1 BDC 0 0 1 rg 10 10 50 50 re f EMC \
              /OC /L2 BDC 1 0 0 rg 100 10 50 50 re f EMC \
              1 2 Frobnicate"
                .to_vec(),
        )),
        objects: vec![
            HELVETICA.to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Properties << \
             /L1 9 0 R >> >> /Contents 8 0 R >>"
                .to_owned(),
            format!("<< /Length {} >>\nstream\n{kept}\nendstream", kept.len()),
            "<< /Type /OCG /Name (Shown) >>".to_owned(),
            "<< /Type /OCG /Name (Hidden) >>".to_owned(),
        ],
        more_pages: vec![7],
        ..Conforming::default()
    }
    .build()
}

/// How many pixels of a raster are mostly red, and how many mostly blue.
fn red_and_blue(raster: &pdf_render::Raster) -> (usize, usize) {
    let mut counted = (0_usize, 0_usize);
    for pixel in raster.data.as_chunks::<4>().0 {
        let [red, green, blue, _] = [pixel[0], pixel[1], pixel[2], pixel[3]];
        if red > 200 && green < 60 && blue < 60 {
            counted.0 = counted.0.saturating_add(1);
        }
        if blue > 200 && red < 60 && green < 60 {
            counted.1 = counted.1.saturating_add(1);
        }
    }
    counted
}

#[test]
fn a_photographed_page_of_a_layered_document_is_drawn_as_shown_and_names_the_groups_it_fixed() {
    for target in [
        Target::Two(Level::B),
        Target::Four(pdf_archive::Flavour::Plain),
    ] {
        let source = a_layered_document_with_a_fault_on_its_first_page(target);
        let (report, output) = convert_with_plan(&source, &printing("at-least-a-scan", target));
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{target:?}"
        );
        if let Some(directory) = std::env::var_os("LAYERED_PHOTOGRAPH_ARTIFACTS") {
            let path = std::path::Path::new(&directory).join(format!("layered-{target:?}.pdf"));
            std::fs::write(path, &output).expect("the artifact is written");
        }
        let Decision::Authorised { losses, .. } = decision(&report, OPERATORS) else {
            panic!("{:?}", decision(&report, OPERATORS));
        };
        assert!(
            losses.iter().eq([
                Loss::TextAsImage,
                Loss::PageAsImage,
                Loss::OptionalContentOfPhotographedPages
            ]),
            "{}",
            losses.words()
        );
        let pages = &conversion(&report).photographed;
        assert_eq!(pages.len(), 1, "{pages:?}");
        let fixed = pages[0].optional_content.as_ref().expect("groups recorded");
        let named: Vec<(&str, Option<bool>)> = fixed
            .groups
            .iter()
            .map(|group| (group.name.as_str(), group.drawn))
            .collect();
        assert_eq!(named, [("Shown", Some(true)), ("Hidden", Some(false))]);
        let json = conversion(&report).to_json().render();
        assert!(
            json.contains("optional-content-of-photographed-pages")
                && json.contains("\"drawn\": \"off\""),
            "{json}"
        );
        assert!(
            conversion(&report).render().contains("\"Hidden\" off"),
            "{}",
            conversion(&report).render()
        );
        let packet = String::from_utf8(super::document_packet(&output)).expect("UTF-8");
        assert!(
            packet.contains("optional-content-of-photographed-pages")
                && (packet.contains("&quot;Hidden&quot; off") || packet.contains("\"Hidden\" off")),
            "{packet}"
        );
        // The photograph is the configuration shown: the hidden square is not in it, the shown
        // one is, and the page draws as the source's page did.
        let photographed = drawn(&output);
        let (red, blue) = red_and_blue(&photographed);
        assert_eq!(
            red, 0,
            "the group /D turns off is not drawn into the photograph"
        );
        assert!(blue > 0, "the group /D leaves on is");
        assert!(largest_difference(&drawn(&source), &photographed) <= 1);
        // The other page and the document keep their optional content.
        let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
        let catalog = held.catalog().expect("a catalog");
        assert!(catalog.get("OCProperties").is_some());
        let every = Pages::new(&held).every();
        let second = every[1].as_ref().expect("a second page");
        assert!(
            held.get_key(&second.resources, "Properties")
                .as_dict()
                .is_some()
        );
    }
}

#[test]
fn a_layered_document_keeps_the_refusal_where_the_optional_content_loss_was_not_authorised() {
    let target = Target::Two(Level::B);
    let source = a_layered_document_with_a_fault_on_its_first_page(target);
    let mut plan = printing("at-least-a-scan", target);
    plan.authorised.optional_content_of_photographed_pages = false;
    // Nor is the whole document taken as pictures, which the profile grants as a loss of its own.
    plan.authorised.document_as_images = false;
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(output.is_none(), "no file is written");
    assert_eq!(
        conversion(&report).photographed,
        [] as [pdf_archive_convert::PhotographedPage; 0]
    );
    let rendered = conversion(&report).render();
    assert!(
        rendered.contains("states optional content")
            && rendered.contains("authorise optional-content-of-photographed-pages"),
        "{rendered}"
    );
    // Level A is offered no photograph at all.
    {
        let target = Target::Two(Level::A);
        let source = a_layered_document_with_a_fault_on_its_first_page(target);
        let (report, output) = convert_with_plan(&source, &printing("at-least-a-scan", target));
        assert!(output.is_none(), "no file is written at {target:?}");
        assert_eq!(
            conversion(&report).photographed,
            [] as [pdf_archive_convert::PhotographedPage; 0]
        );
    }
}

#[test]
fn the_groups_a_photographed_page_names_are_listed_to_the_bound_and_the_rest_counted() {
    use pdf_archive_convert::{MAX_GROUP_NAME_CHARS, MAX_GROUPS_NAMED};
    let target = Target::Two(Level::B);
    let count = MAX_GROUPS_NAMED + 2;
    // Objects 7 onwards are the groups; the first states a name longer than the bound.
    let numbers: Vec<usize> = (7..7 + count).collect();
    let references: Vec<String> = numbers.iter().map(|n| format!("{n} 0 R")).collect();
    let properties: Vec<String> = numbers.iter().map(|n| format!("/G{n} {n} 0 R")).collect();
    let mut objects = vec![HELVETICA.to_owned()];
    objects.push(format!(
        "<< /Type /OCG /Name ({}) >>",
        "L".repeat(MAX_GROUP_NAME_CHARS + 1)
    ));
    objects.extend((1..count).map(|n| format!("<< /Type /OCG /Name (Group {n}) >>")));
    let source = Conforming {
        target,
        header: Conforming::part_two().header,
        catalog: format!(
            "/OCProperties << /OCGs [{0}] /D << /Name (Default) /Order [{0}] >> >>",
            references.join(" ")
        ),
        resources: format!(
            "/Font << /F1 6 0 R >> /Properties << {} >>",
            properties.join(" ")
        ),
        contents: Some((
            String::new(),
            b"BT /F1 12 Tf 10 100 Td (Hello) Tj ET /OC /G7 BDC 0 0 1 rg 10 10 50 50 re f EMC \
              1 2 Frobnicate"
                .to_vec(),
        )),
        objects,
        ..Conforming::default()
    }
    .build();
    let (report, output) = convert_with_plan(&source, &printing("at-least-a-scan", target));
    assert!(output.is_some(), "{}", conversion(&report).render());
    let pages = &conversion(&report).photographed;
    let fixed = pages[0].optional_content.as_ref().expect("groups recorded");
    assert_eq!((fixed.groups.len(), fixed.left_out), (MAX_GROUPS_NAMED, 2));
    let first = &fixed.groups[0].name;
    assert_eq!(
        first.chars().filter(|c| *c == 'L').count(),
        MAX_GROUP_NAME_CHARS,
        "{first}"
    );
    assert!(first.ends_with(" ..."), "{first}");
    assert!(fixed.named().ends_with(" and 2 more"), "{}", fixed.named());
}

#[test]
fn an_operator_inside_an_annotation_appearance_is_drawn_into_the_picture_with_the_pages_own() {
    // The page's content and an annotation's appearance stream (ISO 32000-2 §12.5.5) each use an
    // operator the base standard does not define. A photograph replaces the page's /Contents and
    // /Resources and leaves its /Annots, so the appearance's marks go into it too and the
    // annotation keeps one that draws nothing (ADR 9980).
    let source = Conforming {
        resources: "/Font << /F1 6 0 R >>".to_owned(),
        page: "/Annots [7 0 R]".to_owned(),
        contents: Some((
            String::new(),
            b"BT /F1 12 Tf 10 100 Td (Hello) Tj ET 1 2 Frobnicate".to_vec(),
        )),
        objects: vec![
            HELVETICA.to_owned(),
            "<< /Type /Annot /Subtype /Square /Rect [0 0 50 50] /F 4 /AP << /N 8 0 R >> >>"
                .to_owned(),
            "<< /Type /XObject /Subtype /Form /BBox [0 0 50 50] /Resources << >> /Length 22 >>\n\
             stream\n0 0 10 10 re f 3 Twirl\nendstream"
                .to_owned(),
        ],
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::B);
    let (report, output) = convert_with_plan(&source, &printing("at-least-a-scan", target));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(conversion(&report).photographed.len(), 1);
    assert_eq!(conversion(&report).photographed[0].annotations_drawn, 1);
    assert!(largest_difference(&drawn(&source), &drawn(&output)) <= 1);
}

#[test]
fn a_run_in_a_stream_whose_filter_does_not_decode_whole_is_photographed() {
    // `20.5.5` is a run this reader draws as 20.5 (ADR 2638), in a page content stream whose
    // ASCII85 data ends in a group past 2^32 (ISO 32000-2 §7.4.3), so the window draws the
    // bytes before it. The whole decode the number would be written back into does not exist, so
    // the run stays and its page is photographed under at-least-a-scan (ADR 2803). The form the
    // page draws holds a run in a stream that decodes, so the writer has a stream to write.
    let source = Conforming {
        resources: "/XObject << /Fm0 6 0 R >>".to_owned(),
        contents: Some((
            "/Filter /ASCII85Decode".to_owned(),
            b"01Ke4+@L,j0H`%l0d(LL+>PW'2(ga/1,'h.0H`5,+ED$9AdTY'uuuuu~>".to_vec(),
        )),
        objects: vec![
            "<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] /Resources << >> /Length 26 >>\n\
             stream\n1 0 0 rg 10.5.5 0 5 5 re f\nendstream"
                .to_owned(),
        ],
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::B);
    let (report, output) = convert_with_plan(&source, &printing("at-least-a-scan", target));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(conversion(&report).photographed.len(), 1);
    assert!(
        conversion(&report).settled.is_empty(),
        "a first-pass construction"
    );
    let difference = largest_difference(&drawn(&source), &drawn(&output));
    assert!(
        difference <= 1,
        "the photograph moved a level by {difference}"
    );
}

#[test]
fn a_page_group_the_photograph_takes_off_its_page_is_given_no_default() {
    // ISO 19005-2 section 6.2.10 judges a transparency group's CS. The page's /Group blends in
    // DeviceCMYK beside the sRGB intent, and the page is photographed for its unreadable text,
    // which writes it without its /Group: the photograph answers the row, and no DefaultCMYK
    // over a press is written for a group that is gone (ADR 2804).
    let source = a_page_no_reader_can_read(
        "",
        b"",
        "/Group << /S /Transparency /CS /DeviceCMYK >>",
        &[],
    );
    let target = Target::Two(Level::B);
    let (report, output) = convert_with_plan(&source, &printing("at-least-a-scan", target));
    let Decision::Authorised { losses, .. } = decision(
        &report,
        "graphics/transparency-group-colour-spaces-obey-the-colour-rules",
    ) else {
        panic!("{}", conversion(&report).render());
    };
    assert!(
        !losses.iter().any(|loss| loss == Loss::PressAssumed),
        "{}",
        losses.words()
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(conversion(&report).photographed.len(), 1);
    // The archive writes no object stream, so every dictionary is in the file's own bytes.
    assert!(
        !output.windows(11).any(|window| window == b"DefaultCMYK"),
        "no DefaultCMYK: {}",
        conversion(&report).render()
    );
}

const TYPE3_WIDTHS: &str = "fonts/type3-glyph-procedures-state-their-width";

/// A page showing `A` in a Type 3 font whose `/Widths` states 1000 and whose glyph procedure's `d0`
/// states 500.
fn a_type3_glyph_whose_procedure_contradicts_its_width() -> Vec<u8> {
    let glyph = b"500 0 d0 0 0 500 500 re f";
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (A) Tj ET".to_vec(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1000 1000] \
             /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs 7 0 R /Encoding 8 0 R /FirstChar 65 \
             /LastChar 65 /Widths [1000] /Resources << >> >>"
                .to_owned(),
            "<< /A 9 0 R >>".to_owned(),
            "<< /Type /Encoding /Differences [65 /A] >>".to_owned(),
        ],
        binary_objects: vec![super::stream(&format!("/Length {}", glyph.len()), glyph)],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn a_type3_font_whose_procedure_contradicts_its_width_is_photographed_with_the_pages_it_is_on() {
    // ISO 19005-4 section 6.2.10.5: "the operands of the d0 and d1 operators of each CharProc
    // shall be consistent with the glyph's width"; here d0 says 500 and /Widths 1000. The fault
    // is reported at the font, which no page holds, so the pages are the ones whose resources
    // reach it, and under a plan that grants the photograph and not `type3-width-as-drawn` —
    // `state-every-loss`'s authorisations with that one loss withdrawn, as a caller may — they are
    // photographed as the window draws them, the font leaving the output with their resources
    // (ADR 2847). Every shipped profile that grants the photograph grants the width instead and
    // keeps the text (ADRs 2907 and 2917, `type3_width_as_drawn.rs`).
    let source = a_type3_glyph_whose_procedure_contradicts_its_width();
    let target = Target::Four(pdf_archive::Flavour::Plain);
    let mut plan = printing("state-every-loss", target);
    plan.authorised.type3_width_as_drawn = false;
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(
        conversion(&report).settled.is_empty(),
        "the first pass answers it, not ADR 2534's second"
    );
    let Decision::Authorised { losses, .. } = decision(&report, TYPE3_WIDTHS) else {
        panic!("{:?}", decision(&report, TYPE3_WIDTHS));
    };
    assert!(
        losses.iter().eq([Loss::TextAsImage, Loss::PageAsImage]),
        "{}",
        losses.words()
    );
    let output = output.expect("a file is written");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let pages = &conversion(&report).photographed;
    assert_eq!(pages.len(), 1, "{pages:?}");
    assert_eq!(pages[0].page, 1);
    assert_eq!(pages[0].requirements, [TYPE3_WIDTHS]);
}

/// A page showing `A` in an embedded TrueType program whose `/BaseFont` and `/FontName` are the
/// GBK bytes `BA DA CC E5`, which are no UTF-8 sequence (ISO 19005-2 section 6.1.8).
fn a_font_embedded_under_a_gbk_name() -> Vec<u8> {
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (A) Tj ET".to_vec(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /TrueType /BaseFont /#ba#da#cc#e5 /FirstChar 65 \
             /LastChar 65 /Widths [667] /FontDescriptor 7 0 R /Encoding /WinAnsiEncoding >>"
                .to_owned(),
            "<< /Type /FontDescriptor /FontName /#ba#da#cc#e5 /Flags 32 \
             /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 \
             /CapHeight 716 /StemV 80 /FontFile2 8 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![super::stream(
            &format!("/Length {}", super::LIBERATION_SANS.len()),
            super::LIBERATION_SANS,
        )],
        ..Conforming::part_two()
    }
    .build()
}

const BOUND_NAMES: &str = "file-structure/bound-names-are-valid-utf8";

#[test]
fn an_embedded_font_named_in_no_utf8_keeps_its_page_under_a_name_that_is() {
    // The name is the program's, and nothing drawn or read turns on it: it is written as the UTF-8 of the
    // characters its bytes are in Latin-1, and the page stays a page (ADR 10628, which replaces the
    // picture of ADR 3127 here).
    let source = a_font_embedded_under_a_gbk_name();
    let target = Target::Two(Level::B);
    for profile in ["at-least-a-scan", "as-shown"] {
        let (report, output) = convert_with_plan(&source, &shipped(profile, target));
        let output = output.unwrap_or_else(|| panic!("{:?}", decision(&report, BOUND_NAMES)));
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        assert_eq!(conversion(&report).photographed.len(), 0);
        assert!(conversion(&report).losses().contains(Loss::NameRenamed));
        assert_eq!(largest_difference(&drawn(&source), &drawn(&output)), 0);
    }
}

/// A part 2 page no reader can name the text of, which also draws `/F`, the first of `forms`:
/// objects 9 and up.
fn a_page_to_picture_drawing(forms: &[String]) -> Vec<u8> {
    let forms: Vec<&str> = forms.iter().map(String::as_str).collect();
    // The font dictionary is closed early, so that the page's resources name the form beside it.
    a_page_no_reader_can_read(">> /XObject << /F 9 0 R", b" /F Do", "", &forms)
}

/// A form drawing `content`, whose own `/F` is object `next`.
fn a_form_drawing(content: &str, next: usize) -> String {
    format!(
        "<< /Type /XObject /Subtype /Form /BBox [0 0 200 200] /Resources << /XObject \
         << /F {next} 0 R >> >> /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    )
}

#[test]
fn a_page_whose_form_invokes_itself_twice_ends_and_is_never_a_wait() {
    // §8.10.1 has a form paint the same results each time it is invoked, so one that contains
    // itself has no finite result: each level began as the one around it did. The conversion ends,
    // and what it keeps of the page draws what the source draws.
    let source =
        a_page_to_picture_drawing(&[a_form_drawing("0 g 100 100 20 20 re f /F Do /F Do", 9)]);
    let target = Target::Two(Level::B);
    let (report, output) = convert_with_plan(&source, &printing("at-least-a-scan", target));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(conversion(&report).photographed.len(), 1);
    // What ended the page is the chain closing and not the allowance running out, which would end
    // it as well and a million readings later.
    let said = conversion(&report).render();
    assert!(said.contains("NestingCycle"), "{said}");
    assert!(!said.contains("FormEntryAllowance"), "{said}");
}

#[test]
fn a_page_whose_forms_fan_out_past_the_allowance_ends_and_its_picture_says_what_it_lacks() {
    // Forty forms each drawing the next one twice end, after 2^40 readings, so nothing in them is
    // cut; an unwatched conversion reads up to its allowance of forms, and the picture it takes
    // is one the report calls incomplete, with the allowance as the reason.
    let forms: Vec<String> = (0..40)
        .map(|level| match level {
            39 => a_form_drawing("0 0 9 9 re f", 9 + 39),
            _ => a_form_drawing("0 g /F Do /F Do", 10 + level),
        })
        .collect();
    let source = a_page_to_picture_drawing(&forms);
    let target = Target::Two(Level::B);
    let (report, output) = convert_with_plan(&source, &printing("at-least-a-scan", target));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let said = conversion(&report).render();
    assert!(
        said.contains("picture-incomplete") && said.contains("FormEntryAllowance"),
        "{said}"
    );
}
