//! ISO 19005 section 6.2.2 asks every content stream's resources to be explicit and to define each
//! name the stream uses; the verb answers both without changing a byte of a content stream
//! (`doc/adr/2500`).
//!
//! Each shape is converted to both targets and the output is held to the target again by
//! `pdf_archive`, independently of the verb. A shape the verb refuses is planted beside the one it
//! carries out, so that a refusal that quietly became a partial fix would fail here.
use super::{
    Authorisations, Because, Conforming, Decision, Flavour, Level, Limits, Loss, Losses, Rewrite,
    Target, Verdict, convert, decision, holds, stream,
};
use pdf_syntax::Document;
use std::fmt::Write as _;

use pdf_syntax::object::{Dictionary, Object};

const NAMED: &str = "graphics/named-resources-are-defined";
const EXPLICIT: &str = "graphics/content-streams-have-an-explicit-resources-dictionary";
const TARGETS: [Target; 2] = [Target::Two(Level::B), Target::Four(Flavour::Plain)];

/// The fixture for `target`, with the page's resources and content stream as written.
fn page_of(target: Target, resources: &str, content: &str) -> Conforming {
    let base = if matches!(target, Target::Two(_)) {
        Conforming::part_two()
    } else {
        Conforming::default()
    };
    Conforming {
        resources: resources.to_owned(),
        contents: Some((String::new(), content.as_bytes().to_vec())),
        ..base
    }
}

/// A content stream that selects `count` graphics states, each by a name of its own.
fn graphics_states_named(count: u32) -> String {
    (0..count).fold(String::new(), |mut content, index| {
        // Writing into a `String` cannot fail.
        let _ = writeln!(content, "/N{index} gs");
        content
    })
}

/// A form that marks a square and names `/G1` in the page's graphics states.
fn form_naming_g1() -> Vec<u8> {
    stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 10 10]",
        b"/G1 gs 0 0 5 5 re f",
    )
}

/// The first page of a converted file.
fn first_page(output: &[u8]) -> (Document, Dictionary) {
    let document = Document::open_with_limits(output.to_vec(), Limits::DEFAULT).expect("output");
    let page = pdf_model::Pages::new(&document).get(0).expect("page");
    (document, page.dict)
}

/// The names a resource category of a dictionary holds.
fn names_in(document: &Document, resources: &Dictionary, category: &str) -> Vec<String> {
    document
        .get_key(resources, category)
        .as_dict()
        .map_or_default(|table| {
            table
                .iter()
                .map(|(name, _)| String::from_utf8_lossy(name.as_bytes()).into_owned())
                .collect()
        })
}

/// The decoded bytes of the stream a resource name stands for.
fn content_of(document: &Document, object: &Object) -> Vec<u8> {
    let object = document.resolve(object);
    let stream = object.as_stream().expect("a stream");
    document
        .decoded_stream_data(stream)
        .expect("decodes")
        .to_vec()
}

#[test]
fn a_form_stating_no_resources_is_given_the_page_s_and_its_bytes_are_untouched() {
    for target in TARGETS {
        let source = Conforming {
            objects: vec!["<< /Type /ExtGState /CA 1 >>".to_owned()],
            binary_objects: vec![form_naming_g1()],
            ..page_of(
                target,
                "/ExtGState << /G1 6 0 R >> /XObject << /F1 7 0 R >>",
                "/F1 Do",
            )
        }
        .build();
        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(matches!(
            decision(&report, EXPLICIT),
            Decision::Mechanical(Rewrite::PageResources)
        ));
        let output = output.unwrap_or_else(|| panic!("{}", super::conversion(&report).render()));
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        let (document, page) = first_page(&output);
        let resources = document.get_key(&page, "Resources");
        let resources = resources.as_dict().expect("the page's resources");
        let forms = document.get_key(resources, "XObject");
        let form = document.get_key(forms.as_dict().expect("table"), "F1");
        let form_dict = form.as_stream().expect("form").dict.clone();
        let own = document.get_key(&form_dict, "Resources");
        assert_eq!(
            names_in(
                &document,
                own.as_dict().expect("the form's resources"),
                "ExtGState"
            ),
            vec!["G1".to_owned()]
        );
        assert_eq!(content_of(&document, &form), b"/G1 gs 0 0 5 5 re f");
    }
}

#[test]
fn a_graphics_state_and_a_form_nothing_defines_are_defined_empty() {
    for target in TARGETS {
        let source = Conforming {
            objects: vec!["<< /Type /ExtGState /CA 1 >>".to_owned()],
            ..page_of(
                target,
                "/ExtGState << /G1 6 0 R >>",
                "/Nope gs /Gone Do 0 0 5 5 re f",
            )
        }
        .build();
        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(matches!(
            decision(&report, NAMED),
            Decision::Mechanical(Rewrite::EmptyResourceDefined)
        ));
        let output = output.expect("both names are defined");
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        let (document, page) = first_page(&output);
        let resources = document.get_key(&page, "Resources");
        let resources = resources.as_dict().expect("resources");
        assert_eq!(
            names_in(&document, resources, "ExtGState"),
            vec!["G1".to_owned(), "Nope".to_owned()]
        );
        let states = document.get_key(resources, "ExtGState");
        let empty = document.get_key(states.as_dict().expect("table"), "Nope");
        assert!(
            empty
                .as_dict()
                .expect("a dictionary")
                .iter()
                .next()
                .is_none()
        );
        let forms = document.get_key(resources, "XObject");
        let form = document.get_key(forms.as_dict().expect("table"), "Gone");
        let form = form.as_stream().expect("an empty form");
        assert_eq!(
            document
                .get_key(&form.dict, "Subtype")
                .as_name()
                .map(|n| n.as_bytes().to_vec()),
            Some(b"Form".to_vec())
        );
        let area = document.get_key(&form.dict, "BBox");
        assert!(
            area.as_array()
                .expect("box")
                .iter()
                .all(|n| n.as_number() == Some(0.0)),
            "a form with no area marks nothing"
        );
        assert!(
            document
                .decoded_stream_data(form)
                .expect("decodes")
                .is_empty()
        );
    }
}

/// ISO 32000-2 §7.3.9: a reference to a nonexistent object "shall be treated the same as a null
/// object", and a null entry "shall be equivalent to omitting the entry entirely". So a name whose
/// entry is either defines nothing, the page draws nothing for it, and the name is defined empty
/// in place of the entry — `veraPDFHiResWrongObjectID`'s `/Im0 99 0 R` is the first shape
/// (`doc/adr/2550`).
#[test]
fn a_name_whose_entry_is_null_or_names_no_object_is_defined_empty_in_its_place() {
    for target in TARGETS {
        let source = page_of(
            target,
            "/XObject << /Gone 99 0 R /Null null >>",
            "/Gone Do /Null Do 0 0 5 5 re f",
        )
        .build();
        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(
            matches!(
                decision(&report, NAMED),
                Decision::Mechanical(Rewrite::EmptyResourceDefined)
            ),
            "the source defines neither name"
        );
        let output = output.expect("both names are defined");
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        let (document, page) = first_page(&output);
        let resources = document.get_key(&page, "Resources");
        let resources = resources.as_dict().expect("resources");
        let forms = document.get_key(resources, "XObject");
        let forms = forms.as_dict().expect("table");
        for name in ["Gone", "Null"] {
            let form = document.get_key(forms, name);
            let form = form
                .as_stream()
                .expect("an empty form in the entry's place");
            assert!(
                document
                    .decoded_stream_data(form)
                    .expect("decodes")
                    .is_empty(),
                "{name} draws nothing, as the source's entry drew nothing"
            );
        }
    }
}

#[test]
fn a_font_nothing_defines_is_an_empty_type_3_font_where_only_glyphs_were_shown() {
    // Each content stream shows text under a name no dictionary defines and moves the position by
    // nothing but the widths: the reader drew nothing and moved nothing, and so does the font.
    for content in [
        "BT /Nope 12 Tf (abc) Tj ET",
        "BT /Nope 12 Tf 0 Tc 0 Tw [(a) 0 (b)] TJ ET",
        "BT /Nope 12 Tf 3 Tc 0 Tc (abc) Tj ET",
        "BT q 3 Tc Q /Nope 12 Tf (abc) Tj ET",
    ] {
        for target in TARGETS {
            let source = page_of(target, "", content).build();
            let (report, output) = convert(&source, target, Authorisations::default());
            assert!(
                matches!(
                    decision(&report, NAMED),
                    Decision::Mechanical(Rewrite::EmptyResourceDefined)
                ),
                "{content}"
            );
            let output = output.expect("the font is defined");
            assert_eq!(
                holds(&output, target).verdict(),
                Verdict::Conforms,
                "{content}"
            );
            let (document, page) = first_page(&output);
            let resources = document.get_key(&page, "Resources");
            let fonts = document.get_key(resources.as_dict().expect("resources"), "Font");
            let font = document.get_key(fonts.as_dict().expect("table"), "Nope");
            let font = font.as_dict().expect("a font dictionary");
            assert_eq!(
                document
                    .get_key(font, "Subtype")
                    .as_name()
                    .map(|n| n.as_bytes().to_vec()),
                Some(b"Type3".to_vec())
            );
            let widths = document.get_key(font, "Widths");
            let widths = widths.as_array().expect("widths");
            assert_eq!(widths.len(), 256);
            assert!(widths.iter().all(|width| width.as_number() == Some(0.0)));
        }
    }
}

/// A Type 3 font, object 6, whose glyph `a` (code 97) fills a square of its width (§9.6.4).
const SQUARE_FONT: &str = "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 750 750] \
     /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs << /a 7 0 R >> \
     /Encoding << /Type /Encoding /Differences [97 /a] >> /FirstChar 97 /LastChar 97 \
     /Widths [1000] /Resources << >> >>";

/// The square glyph of [`SQUARE_FONT`], object 7.
fn square_glyph() -> Vec<u8> {
    stream("", b"1000 0 0 0 750 750 d1 0 0 750 750 re f")
}

/// A page that draws `content` with [`SQUARE_FONT`] as `/F1`, and no definition of `/Nope`.
fn page_with_square_font(target: Target, content: &str) -> Vec<u8> {
    Conforming {
        objects: vec![SQUARE_FONT.to_owned()],
        binary_objects: vec![square_glyph()],
        ..page_of(target, "/Font << /F1 6 0 R >>", content)
    }
    .build()
}

/// Where the first page of a file is dark, drawn on the processor at twice 72 dpi.
///
/// The mask and not the pixels, because the output's intent manages the device colours the
/// source left unmanaged (`doc/adr/2691`), and the question is where the marks stand.
fn dark_pixels(bytes: &[u8]) -> Vec<bool> {
    dark_pixels_on(bytes, 0)
}

/// [`dark_pixels`] for page `index`.
fn dark_pixels_on(bytes: &[u8], index: usize) -> Vec<bool> {
    use pdf_render::Rasterizer as _;
    let document = Document::open(bytes.to_vec()).expect("document");
    let page = pdf_model::Pages::new(&document).get(index).expect("page");
    let drawn = pdf_model::interpret(&document, &page);
    let target =
        pdf_render::TargetSpec::for_page(&drawn.display_list, 2.0, 32 << 20).expect("target");
    let raster = render_cpu::CpuRasterizer::new()
        .rasterize(&drawn.display_list, target)
        .expect("raster");
    raster.data.chunks(4).map(|pixel| pixel[0] < 128).collect()
}

#[test]
fn a_font_nothing_defines_is_empty_where_no_later_glyph_is_placed_from_where_it_moved() {
    // ISO 32000-2 §9.4.4: a glyph moves the position by `((w0 - Tj/1000) × Tfs + Tc + Tw) × Th`.
    // A `TJ` adjustment and the line a `'` or `"` starts move it by amounts no font enters, so
    // the reader with no font and the empty font move alike; a spacing moves only the empty
    // font, and only a later glyph placed from that text matrix could show it. `Td`, `Tm`, `T*`
    // and a new `BT` set the matrix again from the line matrix (§9.4.2, Table 106), and a show
    // under the same undefined name places nothing.
    for content in [
        "BT /Nope 12 Tf 2 Tc (abc) Tj ET",
        "BT /Nope 12 Tf 5 Tw (a c) Tj ET",
        "BT /Nope 12 Tf 14 TL (abc) ' ET",
        "BT /Nope 12 Tf 1 2 (abc) \" ET",
        "BT /Nope 24 Tf 10 50 Td [(aa) -500 (a)] TJ /F1 24 Tf (a) Tj ET",
        "BT /Nope 24 Tf 10 50 Td 3 Tc (aaa) Tj 0 30 Td /F1 24 Tf 0 Tc (a) Tj ET",
        "BT /Nope 24 Tf 10 50 Td 3 Tc (aaa) Tj 1 0 0 1 40 40 Tm /F1 24 Tf (a) Tj ET",
        "BT /Nope 24 Tf 30 TL 10 50 Td 3 Tc (aaa) Tj T* /F1 24 Tf (a) Tj ET",
        "BT /Nope 24 Tf 10 50 Td 3 Tc (aaa) Tj (a) Tj ET BT 10 50 Td /F1 24 Tf (a) Tj ET",
        "BT /Nope 24 Tf 10 50 Td 3 Tc (aaa) Tj 30 TL /F1 24 Tf (a) ' ET",
    ] {
        for target in TARGETS {
            let source = page_with_square_font(target, content);
            let (report, output) = convert(&source, target, Authorisations::default());
            assert!(
                matches!(
                    decision(&report, NAMED),
                    Decision::Mechanical(Rewrite::EmptyResourceDefined)
                ),
                "{content}"
            );
            let output = output.expect("the font is defined");
            assert_eq!(
                holds(&output, target).verdict(),
                Verdict::Conforms,
                "{content}"
            );
            assert_eq!(
                dark_pixels(&output),
                dark_pixels(&source),
                "{content}: the output places its marks where the source did"
            );
        }
    }
}

#[test]
fn a_font_nothing_defines_stays_refused_where_a_later_glyph_is_placed_from_where_it_moved() {
    // The plant for the span above: each is a shape it accepts with the operator that set the
    // matrix again taken out, so a glyph drawn by `/F1` stands where the empty font's spacing
    // left the position and the reader's did not. A clipping mode adds the glyphs to the clip
    // whatever follows.
    for content in [
        "BT /Nope 24 Tf 10 50 Td 3 Tc (aaa) Tj /F1 24 Tf 0 Tc (a) Tj ET",
        "BT /Nope 24 Tf 10 50 Td 5 Tw (a a) Tj /F1 24 Tf 0 Tw [(a)] TJ ET",
        "BT /Nope 24 Tf 10 50 Td 3 Tc (aaa) Tj (a) Tj /F1 24 Tf (a) Tj ET",
        "BT /Nope 24 Tf 10 50 Td 0 3 (aaa) \" /F1 24 Tf (a) Tj ET",
        "BT /Nope 12 Tf 7 Tr (abc) Tj ET",
    ] {
        let target = Target::Two(Level::B);
        let source = page_with_square_font(target, content);
        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(
            matches!(
                decision(&report, NAMED),
                Decision::Refused(Because::NotBuiltYet(_))
            ),
            "{content}"
        );
        assert!(output.is_none(), "{content}");
    }
}

/// The entry a converted page's resources state for `name` in `category`, resolved.
fn defined_on_first_page(output: &[u8], category: &str, name: &str) -> Object {
    let (document, page) = first_page(output);
    let resources = document.get_key(&page, "Resources");
    let table = document.get_key(resources.as_dict().expect("resources"), category);
    let entry = table
        .as_dict()
        .and_then(|table| table.get(name))
        .cloned()
        .expect("the name is defined");
    document.resolve(&entry)
}

#[test]
fn a_pattern_or_a_shading_nothing_defines_paints_the_nothing_the_reader_painted() {
    // This reader leaves a `scn` naming nothing in a `Pattern` space at ISO 32000-2 §8.6.8's
    // initial value, "a pattern object that causes nothing to be painted", and paints nothing for
    // an `sh` naming nothing. The names are defined as a tiling pattern whose cell marks nothing
    // and a mesh shading of no triangles, which is this reader's drawing and not the producer's
    // statement: the loss `content-as-drawn` (ADR 8773). Each page paints a dark square first,
    // so a definition that painted anything over it, or anywhere else, changes the dark pixels.
    // Planted beside each: the same page unauthorised is refused at that loss.
    let shapes = [
        (
            "0 g 0 0 10 10 re f /Pattern cs /Nope scn 0 0 5 5 re f \
             /Pattern CS /Nope SCN 1 w 6 6 m 9 9 l S",
            "Pattern",
            "PatternType",
        ),
        ("0 g 0 0 10 10 re f /Nope sh", "Shading", "ShadingType"),
    ];
    for (content, category, kind) in shapes {
        for target in TARGETS {
            let source = page_of(target, "", content).build();
            let (report, output) = convert(&source, target, Authorisations::default());
            assert_eq!(
                decision(&report, NAMED),
                Decision::Unauthorised {
                    losses: Losses::one(Loss::ContentAsDrawn),
                    rewrite: Rewrite::EmptyResourceDefined,
                },
                "{content} {target:?}"
            );
            assert!(output.is_none(), "{content} {target:?}");

            let mut authorised = Authorisations::default();
            authorised.authorise(Loss::ContentAsDrawn);
            let (report, output) = convert(&source, target, authorised);
            assert_eq!(
                decision(&report, NAMED),
                Decision::Authorised {
                    losses: Losses::one(Loss::ContentAsDrawn),
                    rewrite: Rewrite::EmptyResourceDefined,
                },
                "{content} {target:?}"
            );
            let output = output.expect("the page converts");
            let held = holds(&output, target);
            assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
            let defined = defined_on_first_page(&output, category, "Nope");
            let dict = match &defined {
                Object::Stream(stream) => stream.dict.clone(),
                other => panic!("{category} /Nope is {other:?}"),
            };
            let expected = if category == "Pattern" { 1 } else { 4 };
            assert_eq!(
                dict.get(kind).and_then(Object::as_integer),
                Some(expected),
                "{content} {target:?}"
            );
            assert!(
                dark_pixels(&source).iter().any(|dark| *dark),
                "the square is drawn"
            );
            assert_eq!(
                dark_pixels(&output),
                dark_pixels(&source),
                "{content} {target:?}"
            );
        }
    }
}

#[test]
fn a_colour_space_nothing_defines_is_the_device_gray_the_reader_drew_at_content_as_drawn() {
    // This reader selects `DeviceGray` for a `cs` naming nothing and reads the `sc` after it in
    // that space; ISO 32000-2 states no colour space of that name, so defining it as the family is
    // this reader's drawing and not the producer's statement, the loss `content-as-drawn`
    // (ADR 8733). Planted beside it: the same page unauthorised is refused at that loss.
    let content = "/Nope cs 0.3 sc 0 0 5 5 re f /Nope CS 0.2 SC 1 w 6 6 m 9 9 l S";
    for target in TARGETS {
        let source = page_of(target, "", content).build();
        let (report, output) = convert(&source, target, Authorisations::default());
        assert_eq!(
            decision(&report, NAMED),
            Decision::Unauthorised {
                losses: Losses::one(Loss::ContentAsDrawn),
                rewrite: Rewrite::EmptyResourceDefined,
            },
            "{target:?}"
        );
        assert!(output.is_none(), "{target:?}");

        let mut authorised = Authorisations::default();
        authorised.authorise(Loss::ContentAsDrawn);
        let (report, output) = convert(&source, target, authorised);
        assert_eq!(
            decision(&report, NAMED),
            Decision::Authorised {
                losses: Losses::one(Loss::ContentAsDrawn),
                rewrite: Rewrite::EmptyResourceDefined,
            },
            "{target:?}"
        );
        let output = output.expect("the page converts");
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        let (document, page) = first_page(&output);
        let resources = document.get_key(&page, "Resources");
        let spaces = document.get_key(resources.as_dict().expect("resources"), "ColorSpace");
        let defined = spaces
            .as_dict()
            .and_then(|table| table.get("Nope"))
            .and_then(Object::as_name)
            .map(|name| name.as_bytes().to_vec());
        assert_eq!(defined, Some(b"DeviceGray".to_vec()), "{target:?}");
        assert_eq!(
            content_of(&document, &document.get_key(&page, "Contents")),
            content.as_bytes(),
            "the content stream is the producer's"
        );
        assert_eq!(dark_pixels(&output), dark_pixels(&source), "{target:?}");
    }
}

#[test]
fn a_colour_space_nothing_defines_stays_refused_where_the_dictionary_states_a_default_gray() {
    // ISO 32000-2 §8.6.5.6 draws a `DeviceGray` selected under a `/DefaultGray` in that space, and
    // the reader's own `DeviceGray` for a name nothing defines does not go through it, so the name
    // defined there would draw what the reader did not (ADR 8733).
    let target = Target::Four(Flavour::Plain);
    let source = page_of(
        target,
        "/ColorSpace << /DefaultGray [/CalGray << /WhitePoint [0.9505 1 1.089] /Gamma 2.2 >>] >>",
        "/Nope cs 0.3 sc 0 0 5 5 re f",
    )
    .build();
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::ContentAsDrawn);
    let (report, output) = convert(&source, target, authorised);
    assert!(
        matches!(
            decision(&report, NAMED),
            Decision::Refused(Because::NotBuiltYet(text)) if text.contains("DefaultGray")
        ),
        "{:?}",
        decision(&report, NAMED)
    );
    assert!(output.is_none());
}

#[test]
fn a_walk_stopped_at_its_bound_defines_nothing_rather_than_some() {
    // More distinct missing names than the survey records (its bound is 100 000 observations):
    // the walk stops short, so the names it did record are not all of them and none is defined.
    let content = graphics_states_named(100_100);
    let target = Target::Two(Level::B);
    let source = page_of(target, "", &content).build();
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(matches!(
        decision(&report, NAMED),
        Decision::Refused(Because::NotBuiltYet(_))
    ));
    assert!(output.is_none());
}

#[test]
fn a_stream_naming_tens_of_thousands_of_missing_resources_is_defined_whole() {
    // Under the survey's bound, so every name is recorded and every one is defined, and the
    // output is read again by the validator: the plan, the rewrite and that second walk each
    // handle a table of tens of thousands of names without copying it once per name.
    let content = graphics_states_named(50_000);
    let target = Target::Two(Level::B);
    let source = page_of(target, "", &content).build();
    let (_, output) = convert(&source, target, Authorisations::default());
    let output = output.expect("every name is defined");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let (document, page) = first_page(&output);
    let resources = document.get_key(&page, "Resources");
    assert_eq!(
        names_in(
            &document,
            resources.as_dict().expect("resources"),
            "ExtGState"
        )
        .len(),
        50_000
    );
}

#[test]
fn a_standard_font_name_nothing_defines_is_the_font_the_reader_drew_not_an_empty_one() {
    // The reader draws the fourteen names of §9.6.2.2 from its own faces without a resource,
    // so the text is on the page; an empty Type 3 font would erase it.
    for (name, target) in [
        ("Helvetica", Target::Two(Level::B)),
        ("Times-Roman", Target::Two(Level::B)),
        ("Helvetica", Target::Four(Flavour::Plain)),
        ("Times-Roman", Target::Four(Flavour::Plain)),
    ] {
        let source = page_of(
            target,
            "",
            &format!("BT /{name} 24 Tf 10 10 Td (Hello) Tj ET"),
        )
        .build();
        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(
            matches!(
                decision(&report, NAMED),
                Decision::Mechanical(Rewrite::EmptyResourceDefined)
            ),
            "{name} {target}"
        );
        // The definition is embedded through the standard fourteen's own route, so the file
        // stands and the font carries the shipped face (`doc/adr/2522`).
        let output =
            output.unwrap_or_else(|| panic!("{name}: {}", super::conversion(&report).render()));
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{name}"
        );
        let (document, page) = first_page(&output);
        let resources = document.get_key(&page, "Resources");
        let fonts = document.get_key(resources.as_dict().expect("resources"), "Font");
        let font = document.get_key(fonts.as_dict().expect("table"), name);
        let font = font.as_dict().expect("a font dictionary");
        assert_eq!(
            document
                .get_key(font, "Subtype")
                .as_name()
                .map(|n| n.as_bytes().to_vec()),
            // Liberation Sans, the Helvetica face, is a `glyf` program that goes under a
            // TrueType dictionary (§9.9, Table 124); the others are bare CFF under Type1.
            Some(if name == "Helvetica" {
                b"TrueType".to_vec()
            } else {
                b"Type1".to_vec()
            }),
            "{name}"
        );
        let descriptor = document.get_key(font, "FontDescriptor");
        let descriptor = descriptor.as_dict().expect("a descriptor");
        assert!(
            ["FontFile", "FontFile2", "FontFile3"]
                .iter()
                .any(|key| !document.get_key(descriptor, key).is_null()),
            "{name}: a program is embedded"
        );
    }
}

#[test]
fn a_standard_font_defined_for_a_name_is_one_object_whatever_number_of_streams_name_it() {
    // Sixty forms and the page all show `/Helvetica`, which no resource dictionary defines: each
    // definition names the one font object, and its face is embedded once.
    let target = Target::Two(Level::B);
    let forms = 60_usize;
    let mut xobjects = String::new();
    let mut invoked = String::from("BT /Helvetica 12 Tf 10 10 Td (Hello) Tj ET\n");
    let binary_objects: Vec<Vec<u8>> = (0..forms)
        .map(|index| {
            let _ = write!(xobjects, "/F{index} {} 0 R ", 6 + index);
            let _ = writeln!(invoked, "/F{index} Do");
            stream(
                "/Type /XObject /Subtype /Form /BBox [0 0 100 100] /Resources << >>",
                b"BT /Helvetica 12 Tf 10 20 Td (World) Tj ET",
            )
        })
        .collect();
    let source = Conforming {
        binary_objects,
        ..page_of(target, &format!("/XObject << {xobjects} >>"), &invoked)
    }
    .build();
    let (report, output) = convert(&source, target, Authorisations::default());
    let output = output.unwrap_or_else(|| panic!("{}", super::conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let (document, page) = first_page(&output);
    let mut fonts = std::collections::BTreeSet::new();
    let page_fonts = document.get_key(
        document
            .get_key(&page, "Resources")
            .as_dict()
            .expect("resources"),
        "Font",
    );
    fonts.insert(
        page_fonts
            .as_dict()
            .and_then(|table| table.get("Helvetica"))
            .and_then(Object::as_reference)
            .expect("the page's font is an object"),
    );
    let xobjects = document.get_key(
        document
            .get_key(&page, "Resources")
            .as_dict()
            .expect("resources"),
        "XObject",
    );
    for index in 0..forms {
        let form = document.get_key(xobjects.as_dict().expect("table"), &format!("F{index}"));
        let own = document.get_key(&form.as_stream().expect("form").dict, "Resources");
        let table = document.get_key(own.as_dict().expect("resources"), "Font");
        fonts.insert(
            table
                .as_dict()
                .and_then(|table| table.get("Helvetica"))
                .and_then(Object::as_reference)
                .expect("the form's font is an object"),
        );
    }
    assert_eq!(fonts.len(), 1, "one font object serves every definition");
    assert!(
        output.len() < 400_000,
        "{} bytes: the face was embedded more than once",
        output.len()
    );
}

#[test]
fn a_spacing_set_by_the_quote_operator_refuses_a_font_nothing_defines_for_a_later_show() {
    // `aw ac string "` sets Tw and Tc (§9.4.3, Table 107), so the show after it under an empty
    // font would have moved by the spacing the reader never applied.
    let target = Target::Two(Level::B);
    let source = Conforming {
        objects: vec!["<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned()],
        ..page_of(
            target,
            "/Font << /F1 6 0 R >>",
            "BT /F1 24 Tf 10 50 Td 0 30 (a) \" /Nope 24 Tf (aaa) Tj /F1 24 Tf (a) Tj ET",
        )
    }
    .build();
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(matches!(
        decision(&report, NAMED),
        Decision::Refused(Because::NotBuiltYet(_))
    ));
    assert!(output.is_none());
}

#[test]
fn forms_stating_no_resources_under_a_direct_page_dictionary_share_one_object() {
    // The page's dictionary is written directly and large; each of the forms is given a
    // reference to one object holding it, and a name only the forms used is defined in it.
    let target = Target::Two(Level::B);
    let forms = 60_usize;
    let mut states = String::new();
    let mut objects = Vec::new();
    for index in 0..2_000_usize {
        let _ = write!(states, "/G{index} 6 0 R ");
        if index == 0 {
            objects.push("<< /Type /ExtGState /CA 1 >>".to_owned());
        }
    }
    let mut xobjects = String::new();
    let mut invoked = String::new();
    let binary_objects: Vec<Vec<u8>> = (0..forms)
        .map(|index| {
            let _ = write!(xobjects, "/F{index} {} 0 R ", 7 + index);
            let _ = writeln!(invoked, "/F{index} Do");
            stream(
                "/Type /XObject /Subtype /Form /BBox [0 0 10 10]",
                b"/G0 gs /Only gs 0 0 5 5 re f",
            )
        })
        .collect();
    let source = Conforming {
        objects,
        binary_objects,
        ..page_of(
            target,
            &format!("/ExtGState << {states} >> /XObject << {xobjects} >>"),
            &invoked,
        )
    }
    .build();
    let (_, output) = convert(&source, target, Authorisations::default());
    let output = output.expect("the forms are given the page's resources");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let (document, page) = first_page(&output);
    let resources = document.get_key(&page, "Resources");
    let forms_table = document.get_key(resources.as_dict().expect("resources"), "XObject");
    let mut shared = std::collections::BTreeSet::new();
    for index in 0..forms {
        let form = document.get_key(forms_table.as_dict().expect("table"), &format!("F{index}"));
        let reference = form
            .as_stream()
            .expect("a form")
            .dict
            .get("Resources")
            .and_then(Object::as_reference)
            .expect("the form's resources are an object");
        shared.insert(reference);
    }
    assert_eq!(shared.len(), 1, "one object serves every form");
    let held = document.get(*shared.iter().next().expect("one"));
    let held = held.as_dict().expect("a dictionary");
    assert!(names_in(&document, held, "ExtGState").contains(&"Only".to_owned()));
    assert!(
        output.len() < forms * 2_000,
        "{} bytes for {forms} forms: the dictionary was copied per form",
        output.len()
    );
}

/// A document of `copies + 1` pages that all draw `/F1`, one form stating no `/Resources`.
///
/// The first page states its resources directly; each of the others names an object of its own,
/// whose graphics state `/G1` is an object of its own too, so that the pages resolve the form's
/// one name to different things (ISO 32000-2 §7.8.3).
#[expect(
    clippy::arithmetic_side_effects,
    reason = "object numbers of a generated fixture, at most 3 * 257 + 10"
)]
fn pages_sharing_a_form(target: Target, copies: usize, form: Vec<u8>) -> Vec<u8> {
    let form_number = 7 + 3 * copies;
    let mut objects = vec!["<< /Type /ExtGState /LW 1 >>".to_owned()];
    let mut more_pages = Vec::new();
    for index in 0..copies {
        let first = 7 + 3 * index;
        objects.push(format!("<< /Type /ExtGState /LW {} >>", index + 2));
        objects.push(format!(
            "<< /ExtGState << /G1 {first} 0 R >> /XObject << /F1 {form_number} 0 R >> >>"
        ));
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources {} 0 R \
             /Contents 4 0 R >>",
            first + 1
        ));
        more_pages.push(first + 2);
    }
    Conforming {
        objects,
        more_pages,
        binary_objects: vec![form],
        ..page_of(
            target,
            &format!("/ExtGState << /G1 6 0 R >> /XObject << /F1 {form_number} 0 R >>"),
            "/F1 Do",
        )
    }
    .build()
}

/// The form page `index` draws as `/F1`, and the graphics state it resolves `/G1` to through the
/// form's own resources and through the page's.
fn form_and_states(document: &Document, index: usize) -> (Object, Object, Object) {
    let page = pdf_model::Pages::new(document)
        .get(index)
        .expect("page")
        .dict;
    let resources = document.get_key(&page, "Resources");
    let resources = resources.as_dict().expect("the page's resources");
    let table = document.get_key(resources, "XObject");
    let form = document.get_key(table.as_dict().expect("table"), "F1");
    let own = document.get_key(&form.as_stream().expect("form").dict, "Resources");
    let through_form = document.get_key(
        document
            .get_key(own.as_dict().expect("the form's resources"), "ExtGState")
            .as_dict()
            .expect("states"),
        "G1",
    );
    let through_page = document.get_key(
        document
            .get_key(resources, "ExtGState")
            .as_dict()
            .expect("states"),
        "G1",
    );
    (form, through_form, through_page)
}

#[test]
fn a_form_reached_from_pages_with_different_resources_is_copied_for_each_dictionary() {
    for target in TARGETS {
        let source = pages_sharing_a_form(target, 2, form_naming_g1());
        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(matches!(
            decision(&report, EXPLICIT),
            Decision::Mechanical(Rewrite::PageResources)
        ));
        let output = output.unwrap_or_else(|| panic!("{}", super::conversion(&report).render()));
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        let document = Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("output");
        let mut seen = Vec::new();
        for index in 0..3 {
            let (form, through_form, through_page) = form_and_states(&document, index);
            assert_eq!(
                through_form, through_page,
                "page {index}: the form resolves /G1 to what the page's own resources say"
            );
            assert_eq!(content_of(&document, &form), b"/G1 gs 0 0 5 5 re f");
            seen.push(through_page);
        }
        assert!(
            seen[0] != seen[1] && seen[1] != seen[2] && seen[0] != seen[2],
            "the three pages resolve /G1 to three different states"
        );
    }
}

/// Three pages drawing `/F1`, a form stating no `/Resources` that draws `/S`, each page writing
/// its resources in its own page dictionary: the first page's `/S` marks the lower left corner,
/// the second's and the third's, equal dictionaries, the upper right.
fn direct_pages_sharing_a_form(target: Target) -> Vec<u8> {
    let page = |square: u32| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << \
             /F1 8 0 R /S {square} 0 R >> >> /Contents 4 0 R >>"
        )
    };
    let square = |at: &str| {
        stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 200 200]",
            format!("{at} 50 50 re f").as_bytes(),
        )
    };
    Conforming {
        objects: vec![page(10), page(10)],
        more_pages: vec![6, 7],
        binary_objects: vec![
            stream(
                "/Type /XObject /Subtype /Form /BBox [0 0 200 200]",
                b"/S Do",
            ),
            square("0 0"),
            square("100 100"),
        ],
        ..page_of(target, "/XObject << /F1 8 0 R /S 9 0 R >>", "/F1 Do")
    }
    .build()
}

/// The form page `index` names `/F1`, and the object its own resources and the page's resolve
/// `/S` to.
fn form_and_squares(document: &Document, index: usize) -> (Object, Object, Object) {
    let page = pdf_model::Pages::new(document)
        .get(index)
        .expect("page")
        .dict;
    let resources = document.get_key(&page, "Resources");
    let table = document.get_key(resources.as_dict().expect("resources"), "XObject");
    let table = table.as_dict().expect("the page's table");
    let form = table.get("F1").cloned().expect("/F1");
    let own = document.get_key(
        &document.resolve(&form).as_stream().expect("a form").dict,
        "Resources",
    );
    let through_form = document
        .get_key(own.as_dict().expect("the form's resources"), "XObject")
        .as_dict()
        .and_then(|table| table.get("S").cloned())
        .expect("/S through the form");
    (form, through_form, table.get("S").cloned().expect("/S"))
}

#[test]
fn a_form_reached_from_pages_writing_different_resources_in_their_own_dictionaries_is_copied() {
    // ISO 32000-2 §7.8.3 hands a form stating no resources the page's, so `/S` inside `/F1` is
    // each page's own square; ISO 19005-2 section 6.2.2 asks the association to be explicit. The
    // pages write their dictionaries in themselves, so the page's own table is made to name a
    // copy stating that page's bindings, equal dictionaries sharing one copy (ADR 8310, ADR
    // 2523's construction for a page's direct dictionary). The proof is the drawing: each page
    // marks where it marked before.
    for target in TARGETS {
        let source = direct_pages_sharing_a_form(target);
        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(
            matches!(
                decision(&report, EXPLICIT),
                Decision::Mechanical(Rewrite::PageResources)
            ),
            "{}",
            super::conversion(&report).render()
        );
        let output = output.unwrap_or_else(|| panic!("{}", super::conversion(&report).render()));
        let slug = target.to_string().replace(['/', ' '], "-");
        super::for_verapdf(&format!("form-copied-for-direct-pages-{slug}.pdf"), &output);
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        let document = Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("output");
        let mut forms = Vec::new();
        for index in 0..3 {
            let (form, through_form, through_page) = form_and_squares(&document, index);
            assert_eq!(
                through_form, through_page,
                "page {index}: the form resolves /S to the page's own square"
            );
            assert_eq!(content_of(&document, &form), b"/S Do");
            forms.push(form);
            let before = dark_pixels_on(&source, index);
            assert!(before.contains(&true), "page {index} marks something");
            assert_eq!(dark_pixels_on(&output, index), before, "page {index}");
        }
        assert_ne!(forms[0], forms[1], "the first page keeps a form of its own");
        assert_eq!(forms[1], forms[2], "equal dictionaries share one copy");
        assert_ne!(dark_pixels_on(&source, 0), dark_pixels_on(&source, 1));
    }
}

/// Three pages drawing `/F1`, a form stating no `/Resources` that draws `/S`: the first page writes
/// its resources in its own dictionary and `/S` marks the lower left corner; the second and the
/// third state none and inherit, each from a page tree node of its own, a dictionary written
/// directly in that node, whose `/S` marks the upper right and the upper left corners.
fn inheriting_pages_sharing_a_form(target: Target) -> Vec<u8> {
    let node = |page: u32, square: u32| {
        format!(
            "<< /Type /Pages /Parent 2 0 R /Kids [{page} 0 R] /Count 1 /Resources << /XObject << \
             /F1 10 0 R /S {square} 0 R >> >> >>"
        )
    };
    let page = |parent: u32| {
        format!("<< /Type /Page /Parent {parent} 0 R /MediaBox [0 0 200 200] /Contents 4 0 R >>")
    };
    let square = |at: &str| {
        stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 200 200]",
            format!("{at} 50 50 re f").as_bytes(),
        )
    };
    Conforming {
        objects: vec![node(8, 12), node(9, 13), page(6), page(7)],
        more_pages: vec![6, 7],
        binary_objects: vec![
            stream(
                "/Type /XObject /Subtype /Form /BBox [0 0 200 200]",
                b"/S Do",
            ),
            square("0 0"),
            square("100 100"),
            square("0 100"),
        ],
        ..page_of(target, "/XObject << /F1 10 0 R /S 11 0 R >>", "/F1 Do")
    }
    .build()
}

#[test]
fn a_form_reached_from_pages_inheriting_different_resources_from_the_page_tree_is_copied() {
    // ISO 32000-2 §7.8.3 hands a form stating no resources the page's, and §7.7.3.4 makes a page
    // stating none use "in its entirety" the first dictionary found up its ancestry, so `/S`
    // inside `/F1` is each page's own square. ISO 19005-2 section 6.2.2, as TechNote 0010's A003
    // reads "explicitly associated", has each inheriting page name that dictionary
    // itself: written directly in the node, it is given an object number, so the node and its page
    // share the one (ADR 9853). Its table is made to name a copy of the form stating those bindings
    // (ADR 8381, widening ADR 8310). The
    // proof is the drawing: each page marks where it marked before.
    for target in TARGETS {
        let source = inheriting_pages_sharing_a_form(target);
        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(
            matches!(
                decision(&report, EXPLICIT),
                Decision::Mechanical(Rewrite::PageResources)
            ),
            "{}",
            super::conversion(&report).render()
        );
        let output = output.unwrap_or_else(|| panic!("{}", super::conversion(&report).render()));
        let slug = target.to_string().replace(['/', ' '], "-");
        super::for_verapdf(
            &format!("form-copied-for-inheriting-pages-{slug}.pdf"),
            &output,
        );
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        let document = Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("output");
        let mut forms = Vec::new();
        for index in 0..3 {
            let (form, through_form, through_page) = form_and_squares(&document, index);
            assert_eq!(
                through_form, through_page,
                "page {index}: the form resolves /S to the page's own square"
            );
            assert_eq!(content_of(&document, &form), b"/S Do");
            forms.push(form);
            let before = dark_pixels_on(&source, index);
            assert!(before.contains(&true), "page {index} marks something");
            assert_eq!(dark_pixels_on(&output, index), before, "page {index}");
        }
        assert!(
            forms[0] != forms[1] && forms[1] != forms[2] && forms[0] != forms[2],
            "each differing dictionary names a form of its own"
        );
        for index in [1, 2] {
            let page = pdf_model::Pages::new(&document)
                .get(index)
                .expect("page")
                .dict;
            let node = document.get_key(&page, "Parent");
            let resources = document.get_key(node.as_dict().expect("a node"), "Resources");
            let table = document.get_key(resources.as_dict().expect("the node's"), "XObject");
            assert_eq!(
                table
                    .as_dict()
                    .and_then(|table| table.get("F1").cloned())
                    .as_ref(),
                Some(&forms[index]),
                "page {index}: its node's dictionary is the one the page names"
            );
        }
        assert_ne!(dark_pixels_on(&source, 1), dark_pixels_on(&source, 2));
    }
}

#[test]
fn a_form_also_named_by_a_form_with_resources_of_its_own_is_not_copied() {
    // `/F2` states resources of its own and draws `/F1` through them: the original form is named
    // by a table that is not the page's, so a copy for the page's table would leave that route
    // reading the wrong resources, and the conversion refuses instead.
    let target = Target::Two(Level::B);
    let outer = stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 10 10] /Resources << /XObject << /F1 10 0 R >> >>",
        b"/F1 Do",
    );
    let source = Conforming {
        objects: vec![
            "<< /Type /ExtGState /LW 1 >>".to_owned(),
            "<< /Type /ExtGState /LW 2 >>".to_owned(),
            "<< /ExtGState << /G1 7 0 R >> /XObject << /F1 10 0 R /F2 11 0 R >> >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources 8 0 R \
             /Contents 4 0 R >>"
                .to_owned(),
        ],
        more_pages: vec![9],
        binary_objects: vec![form_naming_g1(), outer],
        ..page_of(
            target,
            "/ExtGState << /G1 6 0 R >> /XObject << /F1 10 0 R /F2 11 0 R >>",
            "/F1 Do /F2 Do",
        )
    }
    .build();
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(matches!(
        decision(&report, EXPLICIT),
        Decision::Refused(Because::NotBuiltYet(text)) if text.contains("differ")
    ));
    assert!(output.is_none());
}

#[test]
fn copies_of_a_form_stop_at_their_count_and_at_their_bytes() {
    let target = Target::Two(Level::B);
    // 256 is `MAX_FORM_COPIES`: the copies for 256 pages are written, one more is refused.
    let at = pages_sharing_a_form(target, 256, form_naming_g1());
    let (report, output) = convert(&at, target, Authorisations::default());
    assert!(output.is_some(), "{}", super::conversion(&report).render());
    let over = pages_sharing_a_form(target, 257, form_naming_g1());
    let (report, output) = convert(&over, target, Authorisations::default());
    assert!(matches!(
        decision(&report, EXPLICIT),
        Decision::Refused(Because::NotBuiltYet(text)) if text.contains("more copies")
    ));
    assert!(output.is_none());
    // 32 MiB is `MAX_COPIED_BYTES`: a form of one MiB is copied for 32 pages and not 33.
    let big = |copies: usize| {
        let mut data = b"/G1 gs 0 0 5 5 re f\n".repeat((1 << 20) / 20);
        data.resize(1 << 20, b' ');
        pages_sharing_a_form(
            target,
            copies,
            stream("/Type /XObject /Subtype /Form /BBox [0 0 10 10]", &data),
        )
    };
    let (report, output) = convert(&big(32), target, Authorisations::default());
    assert!(output.is_some(), "{}", super::conversion(&report).render());
    let (report, output) = convert(&big(33), target, Authorisations::default());
    assert!(matches!(
        decision(&report, EXPLICIT),
        Decision::Refused(Because::NotBuiltYet(text)) if text.contains("more copies")
    ));
    assert!(output.is_none());
}

/// The type a membership dictionary a name stands for states, read through the reference.
fn property_type(document: &Document, resources: &Dictionary, name: &str) -> Option<Vec<u8>> {
    let table = document.get_key(resources, "Properties");
    let list = document.get_key(table.as_dict()?, name);
    let list = list.as_dict()?;
    document
        .get_key(list, "Type")
        .as_name()
        .map(|type_name| type_name.as_bytes().to_vec())
}

/// `issue14438`'s shape: an annotation appearance opens `/OC /MC0 BDC` and its resources hold no
/// `/Properties`, and the page's own content does the same. ISO 19005-4 section 6.2.2 asks the
/// dictionary to define the name; ISO 32000-2 §8.11.3.2 asks the list of an `OC` section to be a
/// group or a membership dictionary, and Table 97 makes one that names no group hide nothing, which
/// is what the reader drew. So each name is defined as `<< /Type /OCMD >>` and no content byte
/// changes (`doc/adr/2684`).
#[test]
fn a_property_list_nothing_defines_is_a_membership_dictionary_naming_no_group() {
    let appearance = b"/OC /MC0 BDC 0 0 5 5 re f EMC".to_vec();
    let page_content = "/OC /MC1 BDC 0 0 5 5 re f EMC";
    for target in TARGETS {
        let source = Conforming {
            page: "/Annots [6 0 R]".to_owned(),
            objects: vec![
                "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /F 4 /AP << /N 7 0 R >> >>"
                    .to_owned(),
            ],
            binary_objects: vec![stream(
                "/Type /XObject /Subtype /Form /BBox [0 0 10 10] /Resources << >>",
                &appearance,
            )],
            ..page_of(target, "", page_content)
        }
        .build();
        // The fixture fails the row at both names before it is converted.
        let before = holds(&source, target);
        let places = before
            .failures()
            .find(|judgement| judgement.id == NAMED)
            .and_then(|judgement| match &judgement.outcome {
                pdf_archive::Outcome::Failed { total, .. } => Some(*total),
                _ => None,
            });
        assert_eq!(places, Some(2), "{target:?}");
        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(
            matches!(
                decision(&report, NAMED),
                Decision::Mechanical(Rewrite::EmptyResourceDefined)
            ),
            "{target:?}"
        );
        let output = output.expect("both names are defined");
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        let (document, page) = first_page(&output);
        let resources = document.get_key(&page, "Resources");
        let resources = resources.as_dict().expect("resources");
        assert_eq!(
            property_type(&document, resources, "MC1"),
            Some(b"OCMD".to_vec())
        );
        let annots = document.get_key(&page, "Annots");
        let annotation = document.resolve(&annots.as_array().expect("annots")[0]);
        let shown = document.get_key(annotation.as_dict().expect("annotation"), "AP");
        let normal = document.get_key(shown.as_dict().expect("AP"), "N");
        let form = normal.as_stream().expect("appearance");
        let own = document.get_key(&form.dict, "Resources");
        assert_eq!(
            property_type(&document, own.as_dict().expect("its resources"), "MC0"),
            Some(b"OCMD".to_vec())
        );
        assert_eq!(content_of(&document, &normal), appearance);
    }
}

/// A Type 3 font stating no `/Resources`, object 6, whose glyph `a` (code 97) selects `/G1` and
/// glyph `b` (code 98) selects `/G2` before filling a square (§9.6.4). Code 99 is in no
/// `Differences` entry.
const PAGE_READ_FONT: &str = "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 750 750] \
     /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs << /a 7 0 R /b 8 0 R >> \
     /Encoding << /Type /Encoding /Differences [97 /a /b] >> /FirstChar 97 /LastChar 99 \
     /Widths [1000 1000 1000] >>";

/// Two pages that show `text` in [`PAGE_READ_FONT`]: the first states its resources directly,
/// with `/G1`; the second names object 11, with `/G1` and `second` as its other graphics states.
///
/// Objects: 6 the font, 7 and 8 its glyph procedures, 9 and 10 two graphics states, 11 the
/// second page's resources, 12 the second page.
fn pages_showing_a_page_read_font(target: Target, text: &str, second: &str) -> Vec<u8> {
    Conforming {
        objects: vec![
            PAGE_READ_FONT.to_owned(),
            glyph_selecting("/G1"),
            glyph_selecting("/G2"),
            "<< /Type /ExtGState /LW 1 >>".to_owned(),
            "<< /Type /ExtGState /LW 2 >>".to_owned(),
            format!("<< /Font << /T3 6 0 R >> /ExtGState << {second} >> >>"),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources 11 0 R \
             /Contents 4 0 R >>"
                .to_owned(),
        ],
        more_pages: vec![12],
        ..page_of(
            target,
            "/Font << /T3 6 0 R >> /ExtGState << /G1 9 0 R >>",
            &format!("BT /T3 24 Tf 10 50 Td ({text}) Tj ET"),
        )
    }
    .build()
}

/// A glyph procedure that selects graphics state `state` and fills a square of its width.
fn glyph_selecting(state: &str) -> String {
    let body = stream(
        "",
        format!("1000 0 0 0 750 750 d1 {state} gs 0 0 750 750 re f").as_bytes(),
    );
    String::from_utf8(body).expect("the procedure is text")
}

/// The font `/T3` of a converted file's page `index`, and its `/Resources`.
fn page_read_font(document: &Document, index: usize) -> Dictionary {
    let page = pdf_model::Pages::new(document)
        .get(index)
        .expect("page")
        .dict;
    let resources = document.get_key(&page, "Resources");
    let fonts = document.get_key(resources.as_dict().expect("resources"), "Font");
    let font = document.get_key(fonts.as_dict().expect("fonts"), "T3");
    let own = document.get_key(font.as_dict().expect("the font"), "Resources");
    own.as_dict().expect("the font's resources").clone()
}

#[test]
fn a_type_3_font_stating_no_resources_is_given_the_bindings_its_pages_read_it_against() {
    // ISO 32000-2 §9.6.4 reads the glyph procedures of a Type 3 font stating no Resources against
    // the page's, and ISO 19005 section 6.2.2 asks them for an explicit dictionary that defines
    // each name (`pr4922`'s shape). `/G2` is defined on the second page only, and the procedure
    // naming it, `b`, is shown on neither, so on each page every glyph shown resolves its names to
    // what that page's dictionary says, and the union of the two says the same.
    for target in TARGETS {
        let source = pages_showing_a_page_read_font(target, "a", "/G1 9 0 R /G2 10 0 R");
        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(matches!(
            decision(&report, EXPLICIT),
            Decision::Mechanical(Rewrite::PageResources)
        ));
        let output = output.unwrap_or_else(|| panic!("{}", super::conversion(&report).render()));
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        let document = Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("output");
        for index in 0..2 {
            let own = page_read_font(&document, index);
            assert_eq!(names_in(&document, &own, "ExtGState"), ["G1", "G2"]);
            assert_eq!(names_in(&document, &own, "Font"), ["T3"]);
        }
        assert_eq!(dark_pixels(&output), dark_pixels(&source));
    }
}

#[test]
fn a_type_3_font_whose_pages_read_a_glyph_differently_stays_refused() {
    // Each is the shape above with one thing changed so that no one dictionary in the font draws
    // what both pages drew: the first page shows `b`, whose `/G2` it does not define and the
    // second page does; the second page binds `/G1` to another object; the first page shows a
    // code no `Differences` entry names, so which procedures it ran is not known.
    for (text, second) in [
        ("ab", "/G1 9 0 R /G2 10 0 R"),
        ("a", "/G1 10 0 R"),
        ("ac", "/G1 9 0 R /G2 10 0 R"),
    ] {
        let target = Target::Two(Level::B);
        let source = pages_showing_a_page_read_font(target, text, second);
        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(
            matches!(
                decision(&report, EXPLICIT),
                Decision::Refused(Because::NotBuiltYet(_))
            ),
            "{text} {second}"
        );
        assert!(output.is_none(), "{text} {second}");
    }
}

#[test]
fn a_name_a_type_3_glyph_looks_up_and_no_page_defines_is_defined_empty_in_the_font() {
    // `b` names `/G2`, which neither page defines: the reader drew `b` with no graphics state
    // change, and an empty graphics state (§8.4.5, Table 57: every entry optional) draws the same.
    // It is written into the font's dictionary, where the glyph now reads its names.
    for target in TARGETS {
        let source = pages_showing_a_page_read_font(target, "ab", "/G1 9 0 R");
        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(matches!(
            decision(&report, NAMED),
            Decision::Mechanical(Rewrite::EmptyResourceDefined)
        ));
        let output = output.unwrap_or_else(|| panic!("{}", super::conversion(&report).render()));
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        let document = Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("output");
        let own = page_read_font(&document, 0);
        assert_eq!(names_in(&document, &own, "ExtGState"), ["G1", "G2"]);
        let states = document.get_key(&own, "ExtGState");
        let empty = document.get_key(states.as_dict().expect("states"), "G2");
        assert_eq!(empty.as_dict().map(Dictionary::len), Some(0));
        assert_eq!(dark_pixels(&output), dark_pixels(&source));
    }
}

#[path = "pattern_resource_audit.rs"]
mod pattern_resource_audit;

/// ISO 32000-2 §7.3.10 makes a reference to an undefined object one to the null object, and the
/// conversion adds objects of its own: here the output intent and its profile. The page names
/// object 6, which the file lost and which is the number after its last object; it names nothing
/// in the archive either, whether the file's table still stands or was cut off (3350-C05).
#[test]
fn a_lost_object_s_reference_names_no_object_the_conversion_adds() {
    let target = Target::Two(Level::B);
    let whole = page_of(
        target,
        "/XObject << /Lost 6 0 R >>",
        "0 0 1 rg 10 10 50 50 re f",
    )
    .build();
    let table = whole
        .windows(5)
        .rposition(|window| window == b"xref\n")
        .expect("a table");
    for source in [whole.clone(), whole[..table].to_vec()] {
        let read = Document::open(source.clone()).expect("the source opens");
        assert_eq!(read.xref().past_every_stated_number(), 6);
        let (report, output) = convert(&source, target, Authorisations::default());
        let output = output.unwrap_or_else(|| panic!("{}", super::conversion(&report).render()));
        let (document, page) = first_page(&output);
        let catalog = document.catalog().expect("a catalog");
        assert!(catalog.get("OutputIntents").is_some(), "one is added");
        let resources = document.get_key(&page, "Resources");
        let forms = document.get_key(resources.as_dict().expect("resources"), "XObject");
        // Absent, or null: §7.3.7 makes the two the same.
        let lost = forms
            .as_dict()
            .map_or(Object::Null, |forms| document.get_key(forms, "Lost"));
        assert_eq!(lost, Object::Null);
    }
}
