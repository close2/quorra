//! What a report may say of content the survey judged in one starting state, or did not read.
//!
//! ISO 19005-2 and ISO 19005-4 section 6.2 bind every content stream of a file, and ISO 32000-2
//! §8.10.1 begins a form `XObject` in the state in force at its `Do`. So a stream is judged in
//! each state it is begun in, and a survey one of its bounds stopped says so instead of reporting
//! the rows over the unread part met (ADRs 9583 to 9590).

#![expect(
    clippy::expect_used,
    reason = "standalone generated exact-xref fixtures"
)]

use std::fmt::Write as _;

use pdf_archive::{Flavour, Level, Outcome, Report, Target, check};
use pdf_syntax::Document;

const TWO: Target = Target::Two(Level::B);
const TWO_A: Target = Target::Two(Level::A);
const FOUR: Target = Target::Four(Flavour::Plain);

const GRAY: [(Target, &str); 2] = [
    (
        TWO,
        "graphics/device-gray-needs-a-default-or-an-output-intent",
    ),
    (
        FOUR,
        "graphics/device-gray-needs-a-default-or-a-current-output-intent",
    ),
];
const RGB: [(Target, &str); 2] = [
    (
        TWO,
        "graphics/device-rgb-needs-a-default-or-an-rgb-output-intent",
    ),
    (FOUR, RGB_IN_FOUR),
];
const RGB_IN_FOUR: &str =
    "graphics/device-rgb-needs-a-default-a-blending-space-or-an-rgb-output-intent";
const GROUPS: &str = "graphics/transparency-group-colour-spaces-obey-the-colour-rules-of-part-four";
const DUPLICATE: &str = "graphics/no-icc-space-duplicating-the-output-intent-profile";
const DEFINED: &str = "fonts/embedded-programs-define-every-glyph-shown";
const COVERED: &str = "fonts/actual-text-covers-private-use-characters";

/// The report on a file of `objects`, numbered from 1, whose first is the catalog.
fn report(objects: &[String], target: Target) -> Report {
    let mut bytes = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(bytes.len());
        let _ = writeln!(bytes, "{} 0 obj\n{body}\nendobj", index.saturating_add(1));
    }
    let start = bytes.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(bytes, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(bytes, "{offset:010} 00000 n ");
    }
    let _ = write!(
        bytes,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    );
    let document = Document::open(bytes.into_bytes()).expect("the fixture opens");
    assert!(!document.was_recovered(), "the fixture's xref is exact");
    check(&document, target)
}

fn stream(entries: &str, data: &str) -> String {
    format!(
        "<< /Length {} {entries} >>\nstream\n{data}\nendstream",
        data.len()
    )
}

/// A form over `entries`, which hold its resources and its group where it has them.
fn form(entries: &str, data: &str) -> String {
    stream(
        &format!("/Type /XObject /Subtype /Form /BBox [0 0 9 9] {entries}"),
        data,
    )
}

/// One page of `content`, whose dictionary also holds `page`; `more` is numbered from 5.
fn one_page(page: &str, content: &str, more: Vec<String>) -> Vec<String> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot << /Type /StructTreeRoot /ParentTree \
         << /Nums [0 [<< /S /Span >>] 1 [<< /S /Span /ActualText (x) >>]] >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] /Contents 4 0 R {page} >>"),
        stream("", content),
    ];
    objects.extend(more);
    objects
}

#[track_caller]
fn assert_row(report: &Report, id: &str, met: bool, why: &str) {
    let outcome = &report
        .judgements
        .iter()
        .find(|judgement| judgement.id == id)
        .expect("the row binds the target")
        .outcome;
    let as_expected = if met {
        matches!(outcome, Outcome::Met)
    } else {
        matches!(outcome, Outcome::Failed { .. })
    };
    assert!(as_expected, "{why}: {outcome:?}");
}

fn cuts(report: &Report) -> Vec<&'static str> {
    report.cuts.iter().map(|cut| cut.bound.name).collect()
}

/// A Type 3 font describing the glyph of code 65 (A) and naming none for code 66 (B): ISO 32000-2
/// §9.6.4's step a) finds no name for B, so a file that renders it renders an undefined glyph.
fn type3(extra: &str, glyph: usize) -> String {
    format!(
        "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 9 9] /FontMatrix [0.001 0 0 0.001 0 0] \
         /CharProcs << /a {glyph} 0 R >> /Encoding << /Type /Encoding /Differences [65 /a] >> \
         /FirstChar 65 /LastChar 65 /Widths [500] /Resources << >> {extra} >>"
    )
}

/// The glyph [`type3`] describes.
fn glyph() -> String {
    stream("", "500 0 0 0 9 9 d1 0 0 9 9 re f")
}

/// ISO 19005 section 6.2.4.3 binds a nested form however deep it stands: a chain of nine, one past
/// where the survey once stopped without a word, is read.
#[test]
fn a_form_nine_deep_is_judged() {
    let mut more: Vec<String> = (6..14)
        .map(|next| {
            form(
                &format!("/Resources << /XObject << /F {next} 0 R >> >>"),
                "/F Do",
            )
        })
        .collect();
    more.push(form("/Resources << >>", "1 0 0 rg 0 0 5 5 re f"));
    let objects = one_page("/Resources << /XObject << /F 5 0 R >> >>", "/F Do", more);
    for (target, row) in RGB {
        let report = report(&objects, target);
        assert_row(&report, row, false, "nine nested forms");
        assert_eq!(cuts(&report), [] as [&str; 0]);
    }
}

/// A chain past the bound is a cut, and the report names it (ADR 4397's reading of every cut).
#[test]
fn a_form_past_the_depth_bound_is_a_cut() {
    let mut more: Vec<String> = (6..75)
        .map(|next| {
            form(
                &format!("/Resources << /XObject << /F {next} 0 R >> >>"),
                "/F Do",
            )
        })
        .collect();
    more.push(form("/Resources << >>", "1 0 0 rg 0 0 5 5 re f"));
    let objects = one_page("/Resources << /XObject << /F 5 0 R >> >>", "/F Do", more);
    for (target, _) in RGB {
        let report = report(&objects, target);
        assert_eq!(cuts(&report), ["archive/survey-stream-depth"]);
        assert!(report.render().contains("not fully read"));
    }
}

/// 4 097 sibling forms, the last painting `DeviceRGB`: a count an ordinary file reaches with a
/// Type 3 font shown on seventy pages.
#[test]
fn the_last_of_many_sibling_forms_is_judged() {
    let (mut names, mut content, mut more) = (String::new(), String::new(), Vec::new());
    for at in 0..4097 {
        let _ = write!(names, "/F{at} {} 0 R ", 5 + at);
        let _ = writeln!(content, "/F{at} Do");
        let paints = if at == 4096 {
            "1 0 0 rg 0 0 5 5 re f"
        } else {
            "q Q"
        };
        more.push(form("/Resources << >>", paints));
    }
    let objects = one_page(
        &format!("/Resources << /XObject << {names} >> >>"),
        &content,
        more,
    );
    for (target, row) in RGB {
        assert_row(&report(&objects, target), row, false, "4 097 forms");
    }
}

/// ISO 19005-4 section 6.2.4.3 licenses `DeviceRGB` in an ICC RGB blending space, for an image as
/// for a path; section 6.2.4.2 forbids an image the blending space's own CMYK profile.
#[test]
fn an_image_is_judged_in_the_blending_space_in_force() {
    let image = |space: &str| {
        stream(
            &format!(
                "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
                 /ColorSpace {space}"
            ),
            "AAAA",
        )
    };
    let page = "/Resources << /XObject << /Im0 6 0 R >> >> \
                /Group << /S /Transparency /CS [/ICCBased 5 0 R] >>";
    let rgb = one_page(
        page,
        "/Im0 Do",
        vec![stream("/N 3", "profile"), image("/DeviceRGB")],
    );
    assert_row(
        &report(&rgb, FOUR),
        RGB_IN_FOUR,
        true,
        "the page blends in ICC RGB",
    );
    let inline = one_page(
        page,
        "BI /W 1 /H 1 /BPC 8 /CS /RGB ID AAA EI",
        vec![stream("/N 3", "profile")],
    );
    assert_row(
        &report(&inline, FOUR),
        RGB_IN_FOUR,
        true,
        "an inline image too",
    );
    let cmyk = one_page(
        page,
        "/Im0 Do",
        vec![stream("/N 4", "profile"), image("[/ICCBased 5 0 R]")],
    );
    assert_row(
        &report(&cmyk, FOUR),
        DUPLICATE,
        false,
        "the image uses the blending space's profile",
    );
}

/// A form begun twice on a page is judged in both states: invisible text first and painted text
/// second, in a font the file does not embed.
#[test]
fn a_form_begun_in_another_text_state_is_judged_again() {
    let objects = |content: &str| {
        one_page(
            "/Resources << /XObject << /F 5 0 R >> /Font << /F1 << /Type /Font /Subtype /Type1 \
             /BaseFont /Helvetica >> >> >>",
            content,
            vec![form("", "BT (A) Tj ET")],
        )
    };
    for target in [TWO, FOUR] {
        let twice = report(&objects("/F1 9 Tf 3 Tr /F Do 0 Tr /F Do"), target);
        assert_row(&twice, "fonts/font-programs-embedded", false, "mode 0");
        let once = report(&objects("/F1 9 Tf 3 Tr /F Do 3 Tr /F Do"), target);
        assert_row(&once, "fonts/font-programs-embedded", true, "mode 3 alone");
    }
}

/// ISO 19005-4 section 6.2.4.3: the first `Do` stands in a group licensing `DeviceRGB`, the second
/// does not.
#[test]
fn a_form_begun_outside_the_licensing_group_is_judged_again() {
    let objects = |content: &str| {
        one_page(
            "/Resources << /XObject << /G 6 0 R /F 7 0 R >> >>",
            content,
            vec![
                stream("/N 3", "profile"),
                form(
                    "/Resources << /XObject << /F 7 0 R >> >> \
                     /Group << /S /Transparency /I true /CS [/ICCBased 5 0 R] >>",
                    "/F Do",
                ),
                form("/Resources << >>", "1 0 0 rg 0 0 5 5 re f"),
            ],
        )
    };
    assert_row(
        &report(&objects("/G Do"), FOUR),
        RGB_IN_FOUR,
        true,
        "inside the group alone",
    );
    assert_row(
        &report(&objects("/G Do /F Do"), FOUR),
        RGB_IN_FOUR,
        false,
        "outside it as well",
    );
}

/// A form that shows no text is one walk however many marked-content identifiers it is invoked
/// under, and a form that invokes itself in a changing state ends.
#[test]
fn a_form_is_walked_again_only_for_what_it_reads() {
    let opened = |content: &str, data: &str| {
        let objects = one_page(
            "/Resources << /XObject << /F 5 0 R >> /Font << /F1 << >> >> >>",
            content,
            vec![form("", data)],
        );
        cuts(&report(&objects, TWO)).len()
    };
    let mut content = String::new();
    for mcid in 0..200_000 {
        let _ = writeln!(content, "/P << /MCID {mcid} >> BDC /F Do EMC");
    }
    assert_eq!(opened(&content, "0 0 5 5 re f"), 0);
    assert_eq!(opened("/F1 9 Tf /F Do", "(A) Tj 1 Tr /F Do 2 Tr /F Do"), 0);
}

/// ISO 32000-2 §8.9.6.2 paints a stencil mask in the current colour, which §8.4.1 starts as
/// `DeviceGray` black.
#[test]
fn a_stencil_mask_paints_in_the_initial_space() {
    let mask = stream(
        "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 1 /ImageMask true",
        "A",
    );
    let page = "/Resources << /XObject << /Im0 5 0 R >> \
                /ColorSpace << /C [/CalGray << /WhitePoint [1 1 1] >>] >> >>";
    for (target, row) in GRAY {
        for (content, met) in [
            ("/Im0 Do", false),
            ("BI /W 1 /H 1 /IM true ID A EI", false),
            ("/C cs 0 sc /Im0 Do", true),
        ] {
            let objects = one_page(page, content, vec![mask.clone()]);
            assert_row(&report(&objects, target), row, met, content);
        }
    }
}

/// ISO 19005-4 section 6.2.9 sends a group's `CS` to section 6.2.4, whose third licence is the
/// blending space current where the group is painted.
#[test]
fn a_group_is_licensed_by_the_space_it_is_painted_into() {
    let objects = |page: &str| {
        one_page(
            &format!("/Resources << /XObject << /F 6 0 R >> >> {page}"),
            "/F Do",
            vec![
                stream("/N 3", "profile"),
                form(
                    "/Resources << >> /Group << /S /Transparency /I true /CS /DeviceRGB >>",
                    "",
                ),
            ],
        )
    };
    let inside = objects("/Group << /S /Transparency /CS [/ICCBased 5 0 R] >>");
    assert_row(&report(&inside, FOUR), GROUPS, true, "inside an ICC group");
    assert_row(&report(&objects(""), FOUR), GROUPS, false, "in no group");
}

/// ISO 19005-4 section 6.2.10.8 binds an `ActualText` written into a resource dictionary's
/// `Properties` table, which is no object of its own (ISO 32000-2 §14.6.2).
#[test]
fn a_directly_written_property_list_states_no_private_use() {
    let row = "fonts/actual-text-states-no-private-use";
    for (text, met) in [("<FEFFE000>", false), ("<FEFF0041>", true)] {
        let objects = one_page(
            &format!("/Resources << /Properties << /MC0 << /ActualText {text} >> >> >>"),
            "/Span /MC0 BDC EMC",
            Vec::new(),
        );
        assert_row(&report(&objects, FOUR), row, met, text);
    }
}

/// Past the budget for shown strings a font is judged on those kept, and the rest is a cut.
#[test]
fn a_font_showing_more_than_the_budget_is_judged_on_what_was_kept() {
    let mut rest = String::new();
    let filler = "A".repeat(32_000);
    for length in 0..150 {
        let _ = writeln!(rest, "({}{filler}) Tj", "A".repeat(length));
    }
    for (first, met) in [("B", false), ("A", true)] {
        let objects = one_page(
            "/Resources << /Font << /T 5 0 R >> >>",
            &format!("BT /T 9 Tf ({first}) Tj {rest} ET"),
            vec![type3("", 6), glyph()],
        );
        for target in [TWO, FOUR] {
            let report = report(&objects, target);
            assert_row(&report, DEFINED, met, first);
            assert_eq!(cuts(&report), ["archive/survey-shown-bytes"]);
        }
    }
}

/// ISO 19005-2 section 6.2.11.4.1 and ISO 19005-4 section 6.2.10.4.1 excuse a glyph referenced in
/// text rendering mode 3 only, whatever else its font paints.
#[test]
fn a_glyph_shown_only_in_mode_three_is_excused() {
    for (content, met) in [
        ("0 Tr (A) Tj 3 Tr (B) Tj", true),
        ("0 Tr (B) Tj", false),
        ("3 Tr (B) Tj 0 Tr (B) Tj", false),
    ] {
        let objects = one_page(
            "/Resources << /Font << /T 5 0 R >> >>",
            &format!("BT /T 9 Tf {content} ET"),
            vec![type3("", 6), glyph()],
        );
        for target in [TWO, FOUR] {
            assert_row(&report(&objects, target), DEFINED, met, content);
        }
    }
}

/// ISO 19005-2 section 6.2.11.7.3 asks about each character shown, so every code of a `bfrange`
/// onto the Private Use Area counts, in a font written where the resources name it as in one of
/// its own object.
#[test]
fn every_code_of_a_private_use_range_owes_replacement_text() {
    let map = stream("", "1 beginbfrange <20> <7E> <F020> endbfrange");
    let direct = one_page(
        &format!(
            "/StructParents 0 /Resources << /Font << /T {} >> >>",
            type3("/ToUnicode 5 0 R", 6)
        ),
        "/Span << /MCID 0 >> BDC BT /T 9 Tf (A) Tj ET EMC",
        vec![map.clone(), glyph()],
    );
    let indirect = one_page(
        "/StructParents 0 /Resources << /Font << /T 7 0 R >> >>",
        "/Span << /MCID 0 >> BDC BT /T 9 Tf (A) Tj ET EMC",
        vec![map, glyph(), type3("/ToUnicode 5 0 R", 6)],
    );
    for objects in [direct, indirect] {
        assert_row(&report(&objects, TWO_A), COVERED, false, "code 65");
    }
}

/// ISO 32000-2 §14.7.5.4 looks a marked-content identifier up by the `StructParents` of the stream
/// its sequence stands in. The parent tree's entry 0 holds an element without replacement text and
/// its entry 1 one with it.
#[test]
fn an_identifier_inside_a_form_is_the_forms_own() {
    for (page, own, met) in [(0, 1, true), (1, 0, false)] {
        let objects = one_page(
            &format!(
                "/StructParents {page} /Resources << /XObject << /F 7 0 R >> \
                 /Font << /T 8 0 R >> >>"
            ),
            "/F Do",
            vec![
                stream("", "1 beginbfchar <41> <E000> endbfchar"),
                glyph(),
                form(
                    &format!("/StructParents {own}"),
                    "/Span << /MCID 0 >> BDC BT /T 9 Tf (A) Tj ET EMC",
                ),
                type3("/ToUnicode 5 0 R", 6),
            ],
        );
        assert_row(&report(&objects, TWO_A), COVERED, met, "the form's element");
    }
}

/// A page showing code 65 with `font` (object 5 names it `/F`), over `more` from object 6.
fn showing(font: &str, more: Vec<String>) -> Vec<String> {
    let mut objects = vec![font.to_owned()];
    objects.extend(more);
    one_page(
        "/Resources << /Font << /F 5 0 R >> >>",
        "BT /F 9 Tf (A) Tj ET",
        objects,
    )
}

/// A Type 0 font over the `CMap` stream 7 and a `CIDFont` written into it, both stating `entries`
/// where they are given.
fn composite(cmap: String, cid_font: &str) -> Vec<String> {
    showing(
        "<< /Type /Font /Subtype /Type0 /BaseFont /F /Encoding 7 0 R /DescendantFonts [6 0 R] >>",
        vec![
            format!("<< /Type /Font /Subtype /CIDFontType0 /BaseFont /F {cid_font} >>"),
            cmap,
        ],
    )
}

const COLLECTION: &str = "/CIDSystemInfo << /Registry (Adobe) /Ordering (GB1) /Supplement 0 >>";

/// ISO 32000-2 Table 124 makes a font file a stream, so a dictionary under its name embeds nothing.
#[test]
fn a_dictionary_in_place_of_a_font_file_embeds_no_program() {
    let objects = showing(
        "<< /Type /Font /Subtype /TrueType /BaseFont /F /FirstChar 65 /LastChar 65 /Widths [500] \
         /FontDescriptor 6 0 R >>",
        vec![
            "<< /Type /FontDescriptor /FontName /F /Flags 32 /FontFile2 7 0 R >>".to_owned(),
            "<< /Length 0 >>".to_owned(),
        ],
    );
    for target in [TWO, FOUR] {
        let why = "FontFile2 holds a dictionary";
        assert_row(
            &report(&objects, target),
            "fonts/font-programs-embedded",
            false,
            why,
        );
    }
}

/// ISO 19005-2 section 6.2.11.3.3: a font's Encoding stream is its embedded `CMap` whether or not
/// the stream states its Type, and its program's `usecmap` is what it builds on.
#[test]
fn an_encoding_stream_without_a_type_is_an_embedded_cmap() {
    const MODE: &str = "fonts/embedded-cmap-states-its-own-write-mode";
    const BUILT: &str = "fonts/cmap-uses-only-predefined-cmaps";
    for (program, id, met) in [
        ("/WMode 1 def", MODE, false),
        ("/WMode 0 def", MODE, true),
        ("/Private-H usecmap", BUILT, false),
        ("/H usecmap", BUILT, true),
    ] {
        let objects = composite(
            stream(&format!("/WMode 0 {COLLECTION}"), program),
            COLLECTION,
        );
        for target in [TWO, FOUR] {
            assert_row(&report(&objects, target), id, met, program);
        }
    }
}

/// ISO 19005-2 section 6.2.11.3.1 has the two collections be the same, which one that is not
/// stated is not.
#[test]
fn a_collection_one_side_leaves_out_does_not_agree() {
    const AGREES: &str = "fonts/cid-system-info-agrees-with-the-cmap";
    for (cmap, cid_font, met) in [
        (COLLECTION, COLLECTION, true),
        (COLLECTION, "", false),
        ("", COLLECTION, false),
    ] {
        let objects = composite(stream(&format!("/Type /CMap {cmap}"), ""), cid_font);
        for target in [TWO, FOUR] {
            assert_row(
                &report(&objects, target),
                AGREES,
                met,
                "one side's collection",
            );
        }
    }
}

/// ISO 32000-2 Table 110 has a glyph procedure open with `d0` or `d1`, and the widths compared are
/// displacements the whole matrix places in text space.
#[test]
fn a_type3_glyph_states_its_width_and_a_turned_matrix_compares_it() {
    const WIDTHS: &str = "fonts/type3-glyph-procedures-state-their-width";
    let turned = "/FontMatrix [0 0.001 -0.001 0 0 0]";
    let upright = "/FontMatrix [0.001 0 0 0.001 0 0]";
    for (matrix, procedure, met) in [
        (upright, "0 0 500 500 re f", false),
        (upright, "500 0 d0 0 0 500 500 re f", true),
        (turned, "500 0 d0", true),
        (turned, "900 0 d0", false),
    ] {
        let font = type3("", 6).replace(upright, matrix);
        let objects = showing(&font, vec![stream("", procedure)]);
        for target in [TWO, FOUR] {
            assert_row(&report(&objects, target), WIDTHS, met, procedure);
        }
    }
}

/// ISO 19005-2 section 6.2.11.7.2 exempts four Adobe collections by name and no fifth.
#[test]
fn only_the_four_named_adobe_collections_are_exempt_from_to_unicode() {
    for (registry, ordering, met) in [
        ("Adobe", "Japan1", true),
        ("Adobe", "Korea1", true),
        ("Adobe", "KR", false),
        ("Other", "Japan1", false),
    ] {
        let info = format!(
            "/CIDSystemInfo << /Registry ({registry}) /Ordering ({ordering}) /Supplement 0 >>"
        );
        let objects = composite(stream(&format!("/Type /CMap {info}"), ""), &info);
        let report = report(&objects, Target::Two(Level::U));
        assert_row(&report, "fonts/to-unicode-present", met, ordering);
    }
}

/// ISO 32000-2 Table 120 requires Flags of a font descriptor, and without it no row can say
/// whether a `TrueType` font is symbolic.
#[test]
fn a_descriptor_without_flags_is_reported() {
    for (flags, met) in [("", false), ("/Flags (32)", false), ("/Flags 32", true)] {
        let objects = showing(
            "<< /Type /Font /Subtype /TrueType /BaseFont /F /FirstChar 65 /LastChar 65 \
             /Widths [500] /FontDescriptor 6 0 R >>",
            vec![format!("<< /Type /FontDescriptor /FontName /F {flags} >>")],
        );
        for target in [TWO, FOUR] {
            let id = "fonts/simple-font-states-its-widths";
            assert_row(&report(&objects, target), id, met, flags);
        }
    }
}

/// A descriptor written directly in its font names a program like any other: the program is judged
/// against its format wherever the name of it stands.
#[test]
fn a_program_named_by_a_direct_descriptor_is_judged() {
    let named = |descriptor: &str| {
        showing(
            &format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /F /FirstChar 65 /LastChar 65 \
                 /Widths [500] /FontDescriptor {descriptor} >>"
            ),
            vec![
                stream("/Subtype /Type1C", "no compact font program"),
                "<< /Type /FontDescriptor /FontName /F /Flags 32 /FontFile3 6 0 R >>".to_owned(),
            ],
        )
    };
    let direct = "<< /Type /FontDescriptor /FontName /F /Flags 32 /FontFile3 6 0 R >>";
    for descriptor in ["7 0 R", direct] {
        let mut objects = named(descriptor);
        if descriptor == direct {
            objects.pop();
        }
        for target in [TWO, FOUR] {
            let id = "fonts/compact-font-programs-follow-their-format";
            assert_row(&report(&objects, target), id, false, descriptor);
        }
    }
}

/// A stream walked again in each state it is begun in is charged for its length and not for its
/// tokens alone: a megabyte of white space under seven hundred identifiers is stopped, and said.
#[test]
fn a_long_stream_of_few_tokens_is_charged_for_its_length() {
    let mut content = String::from("BT /F 9 Tf ET ");
    for identifier in 0..700 {
        let _ = write!(content, "/S << /MCID {identifier} >> BDC /X Do EMC ");
    }
    let padded = format!("BT (A) Tj ET{}", " ".repeat(1 << 20));
    let page = "/Resources << /Font << /F 6 0 R >> /XObject << /X 5 0 R >> >>";
    let font = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned();
    let resources = "/Resources << /Font << /F 6 0 R >> >>";
    let objects = one_page(page, &content, vec![form(resources, &padded), font]);
    assert_eq!(cuts(&report(&objects, FOUR)), ["archive/survey-tokens"]);
}

/// A page's own content is charged for its length as a form's is: many pages naming one long stream
/// of white space are stopped, and said.
#[test]
fn a_pages_long_content_of_few_tokens_is_charged_for_its_length() {
    let pages = 700;
    let mut kids = String::new();
    for page in 4..pages + 4 {
        let _ = write!(kids, "{page} 0 R ");
    }
    let content = format!("0 g{}", " ".repeat(1 << 20));
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!("<< /Type /Pages /Kids [{kids}] /Count {pages} /MediaBox [0 0 9 9] >>"),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
    ];
    for _ in 0..pages {
        objects.push("<< /Type /Page /Parent 2 0 R /Contents 3 0 R >>".to_owned());
    }
    assert_eq!(cuts(&report(&objects, FOUR)), ["archive/survey-tokens"]);
    // As many pages of short content reach no bound.
    objects[2] = "<< /Length 3 >>\nstream\n0 g\nendstream".to_owned();
    assert_eq!(cuts(&report(&objects, FOUR)), [] as [&str; 0]);
}

/// Review 3171's G05. ISO 32000-2 §8.6.8 reserves four names of those `cs` takes, and `RGB` is not
/// one: §8.9.7's abbreviations are an inline image's. So a resource a producer named so is an
/// `ICCBased` space, whatever its name, and a name no resource defines is a resource missing (ISO
/// 19005 section 6.2.2), whatever this reader draws for it.
#[test]
fn an_inline_images_word_for_a_space_is_a_resource_name_elsewhere() {
    let defined = one_page(
        "/Resources << /ColorSpace << /RGB [/ICCBased 5 0 R] >> >>",
        "/RGB cs 1 0 0 sc 0 0 9 9 re f",
        vec![stream("/N 3", "profile")],
    );
    let undefined = one_page(
        "/Resources << >>",
        "/RGB cs 1 0 0 sc 0 0 9 9 re f",
        Vec::new(),
    );
    let inline = one_page(
        "/Resources << /ColorSpace << /RGB [/ICCBased 5 0 R] >> >>",
        "BI /W 1 /H 1 /BPC 8 /CS /RGB ID AAA EI",
        vec![stream("/N 3", "profile")],
    );
    let names = "graphics/named-resources-are-defined";
    for (target, row) in RGB {
        assert_row(
            &report(&defined, target),
            row,
            true,
            "the resource is ICCBased",
        );
        assert_row(&report(&defined, target), names, true, "it is defined");
        assert_row(
            &report(&undefined, target),
            names,
            false,
            "nothing defines it",
        );
        assert_row(
            &report(&inline, target),
            row,
            false,
            "an inline image's is the device's",
        );
    }
}
