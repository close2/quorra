//! Names, strings, numbers and nesting past the limits of ISO 19005-2 section 6.1.13, and names section
//! 6.1.8 and ISO 19005-4 section 6.1.7 bind to UTF-8 (ADRs 10628 and 10629).
//!
//! The bounds are section 6.1.13's: 127 bytes of a name, 32 767 of a string, 2 147 483 647 for an integer,
//! 3.403 × 10³⁸ and 1.175 × 10⁻³⁸ for a real and 28 levels of `q`. What a value may be written as instead is
//! ISO 32000-2's: §7.3.3 lets a real stand for a number, §7.3.5 makes two names the same only byte for byte,
//! Table 226 and Table 172 admit a text stream, and §9.4.3 shows the strings of one `TJ` side by side.
use super::annotation_flags::shipped;
use super::photographed::{drawn, largest_difference};
use super::*;
use pdf_syntax::Object;

const B: Target = Target::Two(Level::B);
const NAMES: &str = "implementation-limits/name-lengths";
const STRINGS: &str = "implementation-limits/string-lengths";
const INTEGERS: &str = "implementation-limits/integer-values";
const REALS: &str = "implementation-limits/real-values";
const VALUES: &str = "implementation-limits/values-written-in-content-streams";
const NESTING: &str = "implementation-limits/graphics-state-nesting";
const BOUND_NAMES: &str = "file-structure/bound-names-are-valid-utf8";

/// The three profiles that aim at what the window shows, each of which converts every file here.
const SHOWING: [&str; 3] = ["as-shown", "at-least-a-scan", "state-every-loss"];

/// `source` converted under the shipped profile `name`, the output conforming.
fn converted(source: &[u8], name: &str, target: Target) -> (Converted, Vec<u8>) {
    let (report, output) = convert_with_plan(source, &shipped(name, target));
    let output = output.unwrap_or_else(|| panic!("{name}: {}", conversion(&report).render()));
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "{name}"
    );
    (report, output)
}

/// The as-shown plan with `row` answered by `answer` alone.
fn answered(rows: &[(&str, &str)], target: Target) -> ArchivePlan {
    let mut text = "[profile]\nname = \"bounds\"\ntargets = [\"2b\"]\n".to_owned();
    for (row, answer) in rows {
        let _ = write!(text, "[site.\"{row}\"]\ntry = [\"{answer}\"]\n");
    }
    let config = pdf_archive_convert::Configuration::read(&text, target).expect("it reads");
    ArchivePlan {
        authorised: config.everywhere(),
        stopped: config.stopped(target),
        ..plan_from(&text, target)
    }
}

fn packet(output: &[u8]) -> String {
    String::from_utf8(document_packet(output)).expect("UTF-8")
}

fn open(bytes: &[u8]) -> Document {
    Document::open(bytes.to_vec()).expect("it opens")
}

fn page(document: &Document) -> pdf_syntax::object::Dictionary {
    let page = pdf_model::Pages::new(document).get(0).expect("a page");
    page.dict.clone()
}

/// Every name of the first page's entry `key`, a dictionary.
fn keys(
    document: &Document,
    resources: &pdf_syntax::object::Dictionary,
    key: &str,
) -> Vec<Vec<u8>> {
    document
        .get_key(resources, key)
        .as_dict()
        .expect("a dictionary")
        .iter()
        .map(|(name, _)| name.as_bytes().to_vec())
        .collect()
}

/// Two forms under names of 130 bytes that share their first 127, a red square and a blue one.
fn two_long_names() -> (Vec<u8>, [String; 2]) {
    let long = |last: &str| format!("{}{last}", "N".repeat(127));
    let names = [long("one"), long("two")];
    let square = |colour: &str, x: usize| {
        let content = format!("{colour} rg {x} 20 60 60 re f");
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 200 200] /Resources << >> /Length {} >>\nstream\n\
             {content}\nendstream",
            content.len()
        )
    };
    let source = Conforming {
        resources: format!("/XObject << /{} 6 0 R /{} 7 0 R >>", names[0], names[1]),
        objects: vec![square("1 0 0", 10), square("0 0 1", 110)],
        contents: Some((
            String::new(),
            format!("/{} Do /{} Do", names[0], names[1]).into_bytes(),
        )),
        ..Conforming::part_two()
    };
    (source.build(), names)
}

/// A name has one new spelling in the objects and in the content that names them, two names stay two, and
/// what is kept of the old ones is what the profile said.
#[test]
fn two_long_names_stay_two_and_the_page_draws_what_it_drew() {
    let (source, names) = two_long_names();
    for profile in SHOWING {
        let (report, output) = converted(&source, profile, B);
        assert_eq!(drawn(&source), drawn(&output), "{profile}");
        assert!(conversion(&report).photographed.is_empty(), "{profile}");
        assert!(conversion(&report).losses().contains(Loss::NameRenamed));
        for name in &names {
            assert!(packet(&output).contains(name), "{profile}");
            assert!(conversion(&report).render().contains(name), "{profile}");
        }
    }
    let plan = answered(
        &[(NAMES, "discard:name-cut"), (VALUES, "discard:name-cut")],
        B,
    );
    let (report, output) = convert_with_plan(&source, &plan);
    assert_eq!(
        decision(&report, NAMES),
        Decision::Authorised {
            losses: Losses::one(Loss::NameCut),
            rewrite: Rewrite::WithinTheLimits
        }
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, B).verdict(), Verdict::Conforms);
    assert_eq!(drawn(&source), drawn(&output));
    let held = open(&output);
    let kept = keys(
        &held,
        document_resources(&held).as_dict().expect("resources"),
        "XObject",
    );
    assert_eq!(kept.len(), 2);
    assert!(kept.iter().all(|name| name.len() <= 127), "{kept:?}");
    assert!(
        kept.contains(&"N".repeat(127).into_bytes()),
        "the plain cut"
    );
    assert!(
        !packet(&output).contains(&names[0]),
        "the rest is kept nowhere"
    );
}

fn document_resources(document: &Document) -> Object {
    document.get_key(&page(document), "Resources")
}

/// A private key of the page, which nothing refers to.
#[test]
fn a_long_private_key_is_renamed_with_its_value_kept() {
    let key = "K".repeat(128);
    let source = Conforming {
        page: format!("/{key} (kept)"),
        ..Conforming::part_two()
    }
    .build();
    for profile in
        SHOWING
            .into_iter()
            .chain(["no-data-loss", "keep-everything", "only-metadata-loss"])
    {
        let (_, output) = converted(&source, profile, B);
        let held = open(&output);
        let value = page(&held)
            .iter()
            .find(|(name, _)| name.as_bytes().starts_with(b"KKK"))
            .map(|(_, value)| value.clone());
        assert_eq!(
            value,
            Some(Object::String(b"kept".to_vec().into())),
            "{profile}"
        );
        assert!(packet(&output).contains(&key), "{profile}");
    }
    let (_, output) = convert_with_plan(&source, &shipped("refuse-any-loss", B));
    assert!(output.is_none());
}

/// A structure type in Latin 1 is the same word in UTF-8, in the role map and in the element.
#[test]
fn a_name_that_is_no_utf_8_is_written_as_the_utf_8_of_its_characters() {
    for target in [B, Target::Four(Flavour::Plain)] {
        let base = if target == B {
            Conforming::part_two()
        } else {
            Conforming::default()
        };
        let source = Conforming {
            catalog: "/StructTreeRoot 6 0 R".to_owned(),
            objects: vec![
                "<< /Type /StructTreeRoot /K 7 0 R /RoleMap << /Caf#E9 /P >> >>".to_owned(),
                "<< /Type /StructElem /S /Caf#E9 /P 6 0 R >>".to_owned(),
            ],
            ..base
        }
        .build();
        let (report, output) = converted(&source, "as-shown", target);
        assert_eq!(
            decision(&report, BOUND_NAMES),
            Decision::Authorised {
                losses: Losses::one(Loss::NameRenamed),
                rewrite: Rewrite::WithinTheLimits
            }
        );
        let held = open(&output);
        let root = held.get_key(&held.catalog().expect("a catalog"), "StructTreeRoot");
        let root = root.as_dict().expect("the tree");
        assert_eq!(keys(&held, root, "RoleMap"), ["Café".as_bytes().to_vec()]);
        let element = held.get_key(root, "K");
        let element = element.as_dict().expect("the element");
        assert_eq!(
            element
                .get("S")
                .and_then(Object::as_name)
                .map(|name| name.as_bytes().to_vec()),
            Some("Café".as_bytes().to_vec())
        );
        assert!(packet(&output).contains("Caf#E9"));
    }
}

/// A text field's value stands whole as a text stream, losing nothing; any other long string is cut and stands
/// whole beside, or is only cut.
#[test]
fn a_long_string_stands_whole_as_a_stream_or_beside_the_cut_one() {
    let long = "abcdefghij".repeat(4_000);
    let field = Conforming {
        catalog: "/AcroForm << /Fields [6 0 R] >>".to_owned(),
        objects: vec![format!("<< /FT /Tx /T (a) /V ({long}) >>")],
        ..Conforming::part_two()
    }
    .build();
    for profile in SHOWING.into_iter().chain(["refuse-any-loss"]) {
        let (report, output) = converted(&field, profile, B);
        assert_eq!(
            decision(&report, STRINGS),
            Decision::Mechanical(Rewrite::WithinTheLimits)
        );
        let held = open(&output);
        let form = held.get_key(&held.catalog().expect("a catalog"), "AcroForm");
        let fields = held.get_key(form.as_dict().expect("a form"), "Fields");
        let field = held.resolve(&fields.as_array().expect("fields")[0]);
        let value = held.get_key(field.as_dict().expect("a field"), "V");
        let value = held.decoded_stream_data(value.as_stream().expect("a text stream"));
        assert_eq!(
            value.expect("it decodes").as_ref(),
            long.as_bytes(),
            "{profile}"
        );
    }

    let private = Conforming {
        page: format!("/Note ({long})"),
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = converted(&private, "as-shown", B);
    assert!(conversion(&report).losses().contains(Loss::StringMoved));
    let held = open(&output);
    let beside = held.get_key(&page(&held), "XXWholeNote");
    let beside = held.decoded_stream_data(beside.as_stream().expect("the whole"));
    assert_eq!(beside.expect("it decodes").as_ref(), long.as_bytes());
    let cut = held.get_key(&page(&held), "Note");
    assert_eq!(cut.as_string(), long.as_bytes().get(..32_767));

    let (report, output) =
        convert_with_plan(&private, &answered(&[(STRINGS, "discard:string-cut")], B));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, B).verdict(), Verdict::Conforms);
    let held = open(&output);
    assert!(held.get_key(&page(&held), "XXWholeNote").is_null());
    assert_eq!(
        held.get_key(&page(&held), "Note").as_string(),
        long.as_bytes().get(..32_767)
    );
}

/// §9.4.3's `TJ` sets the strings of its array side by side, so a long shown string stands as several and the
/// page draws and reads the same, whatever the profile accepts.
#[test]
fn a_long_shown_string_is_shown_as_several() {
    let source = cid_cff_notdef_glyph::a_page_showing_under(
        &"0001".repeat(17_000),
        "/Identity-H",
        Vec::new(),
    );
    assert!(
        holds(&source, B)
            .failures()
            .any(|failed| failed.id == VALUES)
    );
    for profile in ["as-shown", "refuse-any-loss"] {
        let (report, output) = converted(&source, profile, B);
        assert!(conversion(&report).photographed.is_empty(), "{profile}");
        assert!(conversion(&report).losses().is_empty(), "{profile}");
        assert_eq!(drawn(&source), drawn(&output), "{profile}");
    }
}

/// UTF-16 is cut between characters: 32 767 is odd, and a surrogate pair is one character.
#[test]
fn a_utf_16_string_is_cut_at_a_whole_character() {
    let mut text = "FEFF".to_owned();
    text.push_str(&"0041".repeat(16_381));
    text.push_str("D83DDE00D83DDE00");
    let source = Conforming {
        page: format!("/Note <{text}>"),
        ..Conforming::part_two()
    }
    .build();
    let (_, output) = converted(&source, "as-shown", B);
    let held = open(&output);
    let cut = held.get_key(&page(&held), "Note");
    let cut = cut.as_string().expect("a string");
    assert_eq!(
        cut.len(),
        2 + 2 * 16_381,
        "the pair begins at 32 764 and does not fit"
    );
}

/// An integer past 32 bits where a number may stand is the real of its value; flags are the same 32 bits; an
/// entry that takes an integer only, and a real past every bound, are the nearest value.
#[test]
fn a_number_keeps_its_value_where_a_form_of_it_is_admitted() {
    let source = Conforming {
        page: "/Mine 2147483648 /Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Link /F 4294967300 /Rect [0 0 2147483648 10] >>".to_owned(),
        ],
        ..Conforming::part_two()
    }
    .build();
    for profile in ["as-shown", "refuse-any-loss", "no-data-loss"] {
        let (report, output) = converted(&source, profile, B);
        assert_eq!(
            decision(&report, INTEGERS),
            Decision::Mechanical(Rewrite::WithinTheLimits)
        );
        let held = open(&output);
        assert_eq!(
            page(&held).get("Mine"),
            Some(&Object::Real(2_147_483_648.0)),
            "{profile}"
        );
        let text = String::from_utf8_lossy(&output).into_owned();
        assert!(
            text.contains("2147483648."),
            "{profile}: the period tells it from an integer"
        );
    }

    let source = Conforming {
        page: format!(
            "/Mine 0.{}1 /Other 9{} /StructParents 2147483648",
            "0".repeat(40),
            "0".repeat(39)
        ),
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = convert_with_plan(&source, &shipped("no-data-loss", B));
    let lost = Losses::one(Loss::NumberClamped);
    for row in [INTEGERS, REALS] {
        assert!(
            matches!(decision(&report, row), Decision::Unauthorised { losses, .. } if losses == lost),
            "{row}: {:?}",
            decision(&report, row)
        );
    }
    assert!(output.is_none());
    for profile in SHOWING {
        let (report, output) = converted(&source, profile, B);
        let held = open(&output);
        let page = page(&held);
        assert_eq!(
            page.get("Mine").and_then(Object::as_number),
            Some(0.0),
            "{profile}"
        );
        assert_eq!(
            page.get("Other").and_then(Object::as_number),
            Some(3.403e38),
            "{profile}"
        );
        assert_eq!(
            page.get("StructParents"),
            Some(&Object::Integer(2_147_483_647)),
            "{profile}"
        );
        assert!(
            conversion(&report)
                .render()
                .contains("2147483648 is 2147483647")
        );
    }
}

/// What a content stream writes: a number past every form as the nearest, and the page keeps its text.
#[test]
fn a_content_streams_number_is_the_nearest_and_the_page_is_no_picture() {
    let source = Conforming {
        contents: Some((
            String::new(),
            format!("q 0.{}1 w 0 0 m 100 100 l S Q", "0".repeat(40)).into_bytes(),
        )),
        ..Conforming::part_two()
    }
    .build();
    for profile in SHOWING {
        let (report, output) = converted(&source, profile, B);
        assert_eq!(
            decoded_contents(&output),
            b"q 0 w 0 0 m 100 100 l S Q",
            "{profile}"
        );
        assert!(conversion(&report).photographed.is_empty(), "{profile}");
        assert!(conversion(&report).losses().contains(Loss::NumberClamped));
    }
    let (_, output) = convert_with_plan(&source, &shipped("keep-everything", B));
    assert!(output.is_none());
}

/// Sixty squares, each a level deeper than the one before and every one under its own matrix, after `before`
/// and with `inside` at the deepest.
fn nested(before: &str, inside: &str) -> Vec<u8> {
    let mut content = before.to_owned();
    for level in 0..60 {
        let _ = writeln!(content, "q 1 0 0 1 2 2 cm 0.{level:02} g 0 0 20 20 re f");
    }
    content.push_str(inside);
    for _ in 0..60 {
        content.push_str("Q 5 0 3 3 re f\n");
    }
    Conforming {
        contents: Some((String::new(), content.into_bytes())),
        ..Conforming::part_two()
    }
    .build()
}

/// The deep part is painted from forms, one inside the other where one is not enough, and every profile
/// converts without a picture.
#[test]
fn what_nests_too_deep_is_painted_from_forms_and_draws_the_same() {
    let source = nested("", "");
    assert!(
        holds(&source, B)
            .failures()
            .any(|failed| failed.id == NESTING)
    );
    for profile in SHOWING.into_iter().chain(["refuse-any-loss"]) {
        let (report, output) = converted(&source, profile, B);
        assert_eq!(drawn(&source), drawn(&output), "{profile}");
        assert!(conversion(&report).photographed.is_empty(), "{profile}");
        assert!(
            conversion(&report).render().contains("2 form XObject(s)"),
            "{profile}"
        );
        assert!(packet(&output).contains("2 form XObject(s)"), "{profile}");
    }
}

/// Half of a marked-content sequence does not stand by itself, so nothing is moved and the page is a picture
/// where the profile takes one.
#[test]
fn a_deep_part_that_ends_a_marked_sequence_is_left_to_the_picture() {
    let source = nested("/Artifact BMC\n", "EMC\n");
    let (report, output) = convert_with_plan(&source, &shipped("as-shown", B));
    assert!(output.is_none(), "{}", conversion(&report).render());
    let (report, _) = converted(&source, "at-least-a-scan", B);
    assert_eq!(conversion(&report).photographed.len(), 1);
}

/// ISO 19005-2 section 6.1.13 holds a `CMap`'s syntax to 65 535 (`TechNote` 0010 A007), whether or not a page
/// shows the code. The font written from the window's outlines counts its identifiers from the first, so the
/// page keeps its text (ADR 10631).
#[test]
fn a_character_identifier_past_the_bound_goes_with_the_font_drawn_again() {
    const IDENTIFIERS: &str = "implementation-limits/character-identifiers";
    let cmap = "/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CIDSystemInfo << /Registry \
                (Adobe) /Ordering (Identity) /Supplement 0 >> def /CMapName /Past def /CMapType 1 def 1 \
                begincodespacerange <0000> <FFFF> endcodespacerange 2 begincidchar <0001> 1 <0002> 70000 \
                endcidchar endcmap CMapName currentdict /CMap defineresource pop end end";
    let source = |shown| {
        cid_cff_notdef_glyph::a_page_showing_under(
            shown,
            "9 0 R",
            vec![format!(
                "<< /Type /CMap /CMapName /Past /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) \
                 /Supplement 0 >> /Length {} >>\nstream\n{cmap}\nendstream",
                cmap.len()
            )],
        )
    };
    let source = source("0001");
    assert!(
        holds(&source, B)
            .failures()
            .any(|failed| failed.id == IDENTIFIERS)
    );
    for profile in SHOWING {
        let (report, output) = converted(&source, profile, B);
        let said = conversion(&report);
        assert!(said.photographed.is_empty(), "{profile}: {}", said.render());
        assert_eq!(said.redrawn.fonts.len(), 1, "{profile}");
        assert!(largest_difference(&drawn(&source), &drawn(&output)) <= 1);
    }
    let (report, output) = convert_with_plan(&source, &shipped("refuse-any-loss", B));
    assert!(output.is_none());
    assert!(matches!(
        decision(&report, IDENTIFIERS),
        Decision::Refused(_)
    ));
}
