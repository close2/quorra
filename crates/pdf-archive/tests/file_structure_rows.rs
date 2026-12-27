//! What the rows read off a file's own structure say of it, and that a bound of the reader they
//! stand on is said as one.
//!
//! ISO 19005-2 section 6.1 and ISO 19005-4 section 6.1 bind the file's bytes, its trailer and its
//! page tree, and section 5.1 of each binds the base standard's own rules over them. A row that
//! reads part of what it binds may neither fail a file for the part it did not read nor pass it in
//! silence (ADRs 9629 to 9632).

#![expect(
    clippy::expect_used,
    reason = "standalone generated exact-xref fixtures"
)]

use std::fmt::Write as _;

use pdf_archive::version_survey::VersionSurvey;
use pdf_archive::{Examination, Flavour, Level, Outcome, Report, Target, check};
use pdf_syntax::Document;

const TWO: Target = Target::Two(Level::B);
const TWO_A: Target = Target::Two(Level::A);
const FOUR: Target = Target::Four(Flavour::Plain);

const DIGITS: &str = "file-structure/hexadecimal-string-digits";
const IDENTIFIER: &str = "file-structure/file-identifier";
const INTEGERS: &str = "implementation-limits/integer-values";
const OBJECTS: &str = "file-structure/indirect-object-syntax";
const VERSION: &str = "file-structure/catalog-version-key";
const NAMES: &str = "file-structure/bound-names-are-valid-utf8";
const CIDS: &str = "implementation-limits/character-identifiers";
const COUNTS: &str = "file-structure/page-tree-node-count-counts-its-leaves";
const NO_PARENT: &str = "file-structure/page-tree-root-states-no-parent";

/// Two halves of sixteen bytes, as a trailer's `/ID`.
const ID: &str = "/ID [<000102030405060708090A0B0C0D0E0F> <000102030405060708090A0B0C0D0E0F>]";

/// A file of `objects`, each written whole and numbered from 1, whose first is the catalog.
fn written(objects: &[String], trailer: &str) -> Vec<u8> {
    let mut bytes = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in objects {
        offsets.push(bytes.len());
        bytes.push_str(object);
    }
    let start = bytes.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(bytes, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(bytes, "{offset:010} 00000 n ");
    }
    let _ = write!(
        bytes,
        "trailer\n<< /Size {size} /Root 1 0 R {trailer} >>\nstartxref\n{start}\n%%EOF\n"
    );
    bytes.into_bytes()
}

fn opened(objects: &[String], trailer: &str) -> Document {
    let document = Document::open(written(objects, trailer)).expect("the fixture opens");
    assert!(!document.was_recovered(), "the fixture's xref is exact");
    document
}

/// `bodies` as objects numbered from 1, each keyword on a line of its own.
fn objects(bodies: &[&str]) -> Vec<String> {
    bodies
        .iter()
        .enumerate()
        .map(|(index, body)| format!("{} 0 obj\n{body}\nendobj\n", index.saturating_add(1)))
        .collect()
}

/// The catalog, the page tree's root and one page of nothing, then `more`, numbered from 4.
fn one_page<'a>(more: &[&'a str]) -> Vec<&'a str> {
    let mut bodies = vec![
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] >>",
    ];
    bodies.extend(more);
    bodies
}

/// Whether `target`'s report on the file fails the row `id`.
fn fails(document: &Document, target: Target, id: &str) -> bool {
    let report = check(document, target);
    let judgement = report
        .judgements
        .iter()
        .find(|judgement| judgement.id == id)
        .expect("the row binds the target");
    matches!(judgement.outcome, Outcome::Failed { .. })
}

/// The bounds the report on the file names as cuts.
fn cuts(report: &Report) -> Vec<&'static str> {
    report.cuts.iter().map(|cut| cut.bound.name).collect()
}

/// A hexadecimal string's digits are counted over the string the file wrote, wherever a window
/// this reader read it through ended (ISO 32000-2 §7.3.4.3).
#[test]
fn a_long_hexadecimal_strings_digits_are_counted_whole() {
    for pad in ["", " "] {
        for (digits, odd) in [(70_000, false), (70_001, true), (300_001, true)] {
            let body = format!("<< /Contents{pad} <{}> >>", "1".repeat(digits));
            let document = opened(&objects(&one_page(&[&body])), ID);
            for target in [TWO, FOUR] {
                assert_eq!(
                    fails(&document, target, DIGITS),
                    odd,
                    "{digits} digits after {pad:?} at {target:?}"
                );
            }
        }
    }
}

/// ISO 32000-2 §7.5.5: the trailer is a dictionary of the file, and the rows about every string
/// and every value read it.
#[test]
fn an_entry_placing_an_object_inside_a_streams_data_reads_no_strings_there() {
    // ISO 32000-2 §7.3.10 opens an indirect object with its number, its generation and `obj`. A
    // stream's data is not syntax, whatever a damaged section says stands in it.
    let data = "<abc> <4z0>";
    let stream = format!("<< /Length {} >>\nstream\n{data}\nendstream", data.len());
    let bytes = written(&objects(&one_page(&[&stream, "null"])), ID);
    let mut text = String::from_utf8(bytes).expect("the fixture is ASCII");
    let own = format!("{:010}", text.find("5 0 obj").expect("the fifth object"));
    let inside = format!("{:010}", text.find(data).expect("the data"));
    text = text.replace(&own, &inside);
    let document = Document::open(text.into_bytes()).expect("the fixture opens");
    assert!(!fails(&document, TWO, DIGITS));
}

#[test]
fn a_classic_trailers_values_are_judged() {
    let odd = opened(&objects(&one_page(&[])), "/ID [<901FA> <901FA>]");
    for target in [TWO, FOUR] {
        assert!(fails(&odd, target, DIGITS), "{target:?}");
    }
    let even = opened(&objects(&one_page(&[])), ID);
    assert!(!fails(&even, TWO, DIGITS));
    let wide = opened(&objects(&one_page(&[])), "/Private 4294967296");
    assert!(fails(&wide, TWO, INTEGERS));
    assert!(!fails(&even, TWO, INTEGERS));
}

/// ISO 32000-2 §7.3.10: a value may be a reference, and Table 15 asks for direct strings in `/ID`
/// only beside an `/Encrypt`.
#[test]
fn an_identifier_by_reference_is_an_identifier() {
    let array = "[<000102030405060708090A0B0C0D0E0F> <000102030405060708090A0B0C0D0E0F>]";
    let document = opened(&objects(&one_page(&[array])), "/ID 4 0 R");
    let dangling = opened(&objects(&one_page(&[])), "/ID 99 0 R");
    for target in [TWO, FOUR] {
        assert!(!fails(&document, target, IDENTIFIER), "{target:?}");
        assert!(fails(&dangling, target, IDENTIFIER), "{target:?}");
    }
}

/// ISO 32000-2 Table 15 states the shortest identifier, and ISO 32000-1 states none.
#[test]
fn a_short_identifier_fails_part_four_alone() {
    let short = opened(&objects(&one_page(&[])), "/ID [<01> <01>]");
    assert!(!fails(&short, TWO, IDENTIFIER));
    for flavour in [Flavour::Plain, Flavour::F, Flavour::E] {
        assert!(fails(&short, Target::Four(flavour), IDENTIFIER));
    }
    let long = opened(&objects(&one_page(&[])), ID);
    assert!(!fails(&long, FOUR, IDENTIFIER));
}

/// ISO 19005-4 section 6.1.12 states the shape of the entry's value; a null one is no entry.
#[test]
fn a_catalog_version_that_is_no_name_fails() {
    for (value, wrong) in [
        ("(1.7)", true),
        ("2.0", true),
        ("/2.0", false),
        ("null", false),
        ("99 0 R", false),
    ] {
        let catalog = format!("<< /Type /Catalog /Pages 2 0 R /Version {value} >>");
        let mut bodies = one_page(&[]);
        bodies[0] = &catalog;
        let document = opened(&objects(&bodies), ID);
        assert_eq!(fails(&document, FOUR, VERSION), wrong, "{value}");
    }
}

/// The last object's `endobj` stands before the cross-reference table, however long the table is,
/// and an object's own is judged rather than that of one no section names.
#[test]
fn an_objects_own_endobj_is_judged() {
    let mut many = objects(&one_page(&[]));
    for number in 4..300 {
        many.push(format!("{number} 0 obj\n(x)\nendobj\n"));
    }
    assert!(!fails(&opened(&many, ID), TWO, OBJECTS));
    many.push("300 0 obj\n(x)endobj\n".to_owned());
    assert!(fails(&opened(&many, ID), TWO, OBJECTS));

    // An earlier revision's object, which no section names now, stands after object 4.
    let mut superseded = objects(&one_page(&["(x)", "(y)"]));
    superseded[3].push_str("7 0 obj\n(x)endobj\n");
    assert!(!fails(&opened(&superseded, ID), TWO, OBJECTS));

    // A stream's stands past data that spells the word.
    let mut stream = objects(&one_page(&[
        "<< /Length 8 >>\nstream\n(endobj)\nendstream",
        "(y)",
    ]));
    assert!(!fails(&opened(&stream, ID), TWO, OBJECTS));
    stream[3] = "4 0 obj\n<< /Length 8 >>\nstream\n(endobj)\nendstream endobj\n".to_owned();
    assert!(fails(&opened(&stream, ID), TWO, OBJECTS));

    // An object with no `endobj` at all is said by the reader's log.
    let mut without = objects(&one_page(&["(x)", "(y)"]));
    without[3] = "4 0 obj\n(x)\n".to_owned();
    assert!(fails(&opened(&without, ID), TWO, OBJECTS));
}

/// A fault of an object that is only a reference is a fault of that object and not of the one it leads
/// to (ISO 32000-2 §7.3.10), and two such objects are two faults.
#[test]
fn a_fault_of_a_links_own_definition_is_placed_at_the_link() {
    // The entries of objects 4 and 5 place both at the file's header (§7.5.4).
    let links = objects(&one_page(&["6 0 R", "6 0 R", "(x)"]));
    let mut astray = String::from_utf8(written(&links, ID)).expect("the fixture is text");
    for object in ["4 0 obj", "5 0 obj"] {
        let at = astray.find(object).expect("the object");
        astray = astray.replace(&format!("{at:010} 00000 n"), "0000000000 00000 n");
    }
    let document = Document::open(astray.into_bytes()).expect("the fixture opens");
    assert!(!document.was_recovered(), "two entries are wrong");
    assert_eq!(placed(&document, "syntax/xref-offset-searched"), [4, 5]);

    // §7.5.7: "An object in an object stream shall not consist solely of an object reference."
    let mut bytes = String::from("%PDF-1.7\n");
    let mut entries = String::from("00000000");
    for object in objects(&one_page(&[
        "<< /Type /ObjStm /N 2 /First 10 /Length 21 >>\nstream\n\
         12 0 13 6 3 0 R 3 0 R\nendstream",
    ])) {
        let _ = write!(entries, "01{:04X}00", bytes.len());
        bytes.push_str(&object);
    }
    let start = bytes.len();
    let _ = write!(entries, "01{start:04X}000200040002000401");
    let _ = write!(
        bytes,
        "5 0 obj\n<< /Type /XRef /Size 14 /Index [0 6 12 2] /W [1 2 1] /Root 1 0 R {ID} /Filter \
         /ASCIIHexDecode /Length {} >>\nstream\n{entries}\nendstream\nendobj\nstartxref\n{start}\n\
         %%EOF\n",
        entries.len()
    );
    let document = Document::open(bytes.into_bytes()).expect("the fixture opens");
    assert!(!document.was_recovered(), "the fixture's section is exact");
    assert_eq!(
        placed(&document, "syntax/object-stream-member-a-reference"),
        [12, 13]
    );
}

/// The numbers of the objects section 5.1's row finds a repair of `class` at.
fn placed(document: &Document, class: &str) -> Vec<u32> {
    let report = check(document, TWO);
    let judgement = report
        .judgements
        .iter()
        .find(|judgement| judgement.id == "conformance/adheres-to-the-base-standard")
        .expect("the row binds the target");
    let places = match &judgement.outcome {
        Outcome::Failed { places, .. } => places.as_slice(),
        _ => &[],
    };
    places
        .iter()
        .filter(|finding| finding.what.starts_with(class))
        .filter_map(|finding| finding.place.object)
        .map(|id| id.number)
        .collect()
}

/// ISO 32000-2 §7.5.8.1 makes a cross-reference stream an indirect object, and its section need
/// not name it.
#[test]
fn a_cross_reference_stream_no_section_names_is_judged_as_an_object() {
    let judged = |close: &str, digits: &str| {
        let mut bytes = String::from("%PDF-1.7\n");
        let mut entries = String::from("00000000");
        for object in objects(&one_page(&[])) {
            let _ = write!(entries, "01{:04X}00", bytes.len());
            bytes.push_str(&object);
        }
        let start = bytes.len();
        let length = entries.len();
        let _ = write!(
            bytes,
            "4 0 obj\n<< /Type /XRef /Size 4 /W [1 2 1] /Root 1 0 R {ID} /Filter /ASCIIHexDecode \
             /Private <{digits}> /Length {length} >>\nstream\n{entries}\nendstream\nendobj{close}\n\
             startxref\n{start}\n%%EOF\n"
        );
        let document = Document::open(bytes.into_bytes()).expect("the fixture opens");
        assert!(!document.was_recovered(), "the fixture's section is exact");
        (
            fails(&document, TWO, OBJECTS),
            fails(&document, TWO, DIGITS),
        )
    };
    assert_eq!(judged("", "ab"), (false, false));
    assert_eq!(judged(" ", "abc"), (true, true));
}

/// ISO 32000-2 Table 355 makes an element's `/Type` optional, §14.7.4's Table 356 gives a
/// namespace a role map, and a name may be written as a reference.
#[test]
fn the_names_section_6_1_8_binds_are_all_read() {
    let tagged = |element: &str, rest: &str| {
        let catalog =
            format!("<< /Type /Catalog /Pages 2 0 R /StructTreeRoot << /K 4 0 R {rest} >> >>");
        let mut bodies = one_page(&[element, "/#FF"]);
        bodies[0] = &catalog;
        opened(&objects(&bodies), ID)
    };
    assert!(!fails(&tagged("<< /S /P >>", ""), TWO, NAMES));
    assert!(fails(&tagged("<< /S /#FF >>", ""), TWO, NAMES));
    assert!(fails(&tagged("<< /S 5 0 R >>", ""), TWO, NAMES));
    assert!(fails(
        &tagged("<< /Type /StructElem /S 5 0 R >>", ""),
        TWO,
        NAMES
    ));
    for map in ["/#FF /P", "/A /#FF", "/A [/#FF 9 0 R]"] {
        let namespace = format!("/Namespaces [<< /NS (n) /RoleMapNS << {map} >> >>]");
        let document = tagged("<< /S /P >>", &namespace);
        assert!(fails(&document, FOUR, NAMES), "{map}");
        assert!(!fails(&document, TWO, NAMES), "{map}: no entry of part 2's");
    }
    let font = opened(
        &objects(&one_page(&[
            "<< /Type /Font /Subtype /TrueType /BaseFont 5 0 R >>",
            "/#FF",
        ])),
        ID,
    );
    assert!(fails(&font, TWO, NAMES));
}

/// A font written directly in a resource dictionary embeds its `CMap` as any other does.
#[test]
fn a_direct_fonts_cmap_is_held_to_the_cid_limit() {
    for (cid, past) in [(70_000, true), (65_535, false)] {
        let map = format!(
            "1 begincodespacerange <00> <FF> endcodespacerange 1 begincidchar <01> {cid} endcidchar"
        );
        let stream = format!(
            "<< /Type /CMap /CMapName /X /Length {} >>\nstream\n{map}\nendstream",
            map.len()
        );
        let mut bodies = one_page(&[&stream]);
        bodies[2] = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] /Resources << /Font << /F \
                     << /Type /Font /Subtype /Type0 /BaseFont /A /Encoding 4 0 R /DescendantFonts \
                     [<< /Type /Font /Subtype /CIDFontType2 /BaseFont /A >>] >> >> >> >>";
        assert_eq!(fails(&opened(&objects(&bodies), ID), TWO, CIDS), past);
    }
}

/// A page tree of `nested` nodes, one in another, over one page.
fn nested_tree(nested: usize) -> Document {
    let mut bodies = vec!["<< /Type /Catalog /Pages 2 0 R >>".to_owned()];
    for node in 0..nested {
        let parent = if node == 0 {
            String::new()
        } else {
            format!("/Parent {} 0 R", node.saturating_add(1))
        };
        bodies.push(format!(
            "<< /Type /Pages {parent} /Count 1 /Kids [{} 0 R] >>",
            node.saturating_add(3)
        ));
    }
    bodies.push(format!(
        "<< /Type /Page /Parent {} 0 R /MediaBox [0 0 9 9] >>",
        nested.saturating_add(1)
    ));
    let bodies: Vec<&str> = bodies.iter().map(String::as_str).collect();
    opened(&objects(&bodies), ID)
}

/// No clause bounds the page tree's depth, so a node above a bound of this walk's is not failed
/// for the leaves nobody counted, and the report says the tree was not read whole.
#[test]
fn a_page_tree_past_the_walks_depth_is_a_cut() {
    let shallow = nested_tree(12);
    assert!(!fails(&shallow, TWO, COUNTS));
    assert_eq!(cuts(&check(&shallow, TWO)), Vec::<&str>::new());
    let deep = nested_tree(66);
    assert!(!fails(&deep, TWO, COUNTS));
    assert_eq!(cuts(&check(&deep, TWO)), ["archive/page-tree-depth"]);
    // Past `pdf_model`'s own depth the reader's bound is said beside it.
    let past = nested_tree(1_100);
    assert!(cuts(&check(&past, TWO)).contains(&"model/page-tree-depth"));
}

/// ISO 32000-2 §7.3.7 and §7.3.10: a null value, and a reference to no object, state no entry.
#[test]
fn a_root_whose_parent_is_null_states_none() {
    for (value, stated) in [("99 0 R", false), ("null", false), ("1 0 R", true)] {
        let root = format!("<< /Type /Pages /Kids [3 0 R] /Count 1 /Parent {value} >>");
        let mut bodies = one_page(&[]);
        bodies[1] = &root;
        let document = opened(&objects(&bodies), ID);
        assert_eq!(fails(&document, TWO, NO_PARENT), stated, "{value}");
    }
}

/// A page whose content is `content`, in `resources`, with `more` numbered from 5.
fn drawing(content: &str, resources: &str, more: &[&str]) -> Document {
    let page = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] /Contents 4 0 R /Resources << \
         {resources} >> >>"
    );
    let stream = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    let mut bodies = one_page(&[&stream]);
    bodies[2] = &page;
    bodies.extend(more);
    opened(&objects(&bodies), ID)
}

/// Each bound the reader keeps is a cut, printed as not fully read, and never a departure of the
/// file's (`doc/questions/A1746`).
#[test]
fn a_bound_of_the_content_reader_is_a_cut() {
    let elements = |count: usize| format!("/A << /K [{}] >> BDC EMC", "0 ".repeat(count));
    let fits = check(&drawing(&elements(65_536), "", &[]), TWO);
    assert_eq!(cuts(&fits), Vec::<&str>::new());
    let long = check(&drawing(&elements(65_537), "", &[]), TWO);
    assert_eq!(cuts(&long), ["model/content-array-elements"]);
    assert!(long.render().contains("model/content-array-elements"));

    let deep = format!("/A << /K {}{} >> BDC EMC", "[".repeat(12), "]".repeat(12));
    let deep = check(&drawing(&deep, "", &[]), TWO);
    assert!(cuts(&deep).contains(&"model/content-object-depth"));

    // The same bound inside a form, whose reader the survey holds itself.
    let form = "/A << /K [[[[[[[[[[[[]]]]]]]]]]]] >> BDC EMC";
    let form = format!(
        "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /Resources << >> /Length {} >>\n\
         stream\n{form}\nendstream",
        form.len()
    );
    let form = check(&drawing("/X Do", "/XObject << /X 5 0 R >>", &[&form]), TWO);
    assert!(cuts(&form).contains(&"model/content-object-depth"));

    let image = format!(
        "BI /W 1 /H 1 /BPC 8 /CS /G /D {}{} ID x EI",
        "[".repeat(600),
        "]".repeat(600)
    );
    let image = check(&drawing(&image, "", &[]), TWO);
    assert!(cuts(&image).contains(&"model/inline-image-value"));
}

/// A chain of references past the reader's depth is a cut, and one that comes back to itself is
/// the file's fault.
#[test]
fn a_long_reference_chain_is_a_cut_and_a_cycle_is_not() {
    let chain: Vec<String> = (5..80_u32)
        .map(|next| format!("{next} 0 R"))
        .chain(["(end)".to_owned()])
        .collect();
    let chain: Vec<&str> = chain.iter().map(String::as_str).collect();
    let mut bodies = one_page(&chain);
    bodies[0] = "<< /Type /Catalog /Pages 2 0 R /Lang 4 0 R >>";
    let report = check(&opened(&objects(&bodies), ID), TWO_A);
    assert_eq!(cuts(&report), ["syntax/reference-chain-depth"]);

    let mut bodies = one_page(&["5 0 R", "4 0 R"]);
    bodies[0] = "<< /Type /Catalog /Pages 2 0 R /Lang 4 0 R >>";
    let document = opened(&objects(&bodies), ID);
    let report = check(&document, TWO_A);
    assert_eq!(cuts(&report), Vec::<&str>::new());
    assert!(
        document
            .repairs()
            .iter()
            .any(|repair| repair.class.name == "syntax/reference-cycle")
    );
}

/// A `/ToUnicode` past the entries this reader keeps is a cut.
#[test]
fn a_to_unicode_past_its_bound_is_a_cut() {
    let mut map = String::from("1 begincodespacerange <000000> <FFFFFF> endcodespacerange\n");
    let _ = writeln!(map, "{} beginbfrange", 16_400);
    for at in 0..16_400_u32 {
        let code = at.saturating_mul(4);
        let _ = writeln!(map, "<{code:06X}> <{:06X}> <0041>", code.saturating_add(1));
    }
    map.push_str("endbfrange");
    let stream = format!("<< /Length {} >>\nstream\n{map}\nendstream", map.len());
    let font = "/Font << /F << /Type /Font /Subtype /Type1 /BaseFont /Helvetica /ToUnicode 5 0 R \
                >> >>";
    let report = check(&drawing("BT /F 9 Tf (a) Tj ET", font, &[&stream]), TWO);
    assert_eq!(cuts(&report), ["font/to-unicode-ranges"]);
}

/// A link annotation whose `/H` its type does not list is a link annotation still, so the `/ca`
/// PDF 2.0 gave it is found.
#[test]
fn a_value_one_name_contradicts_is_read_as_the_closest_type() {
    for highlight in ["/X", "/N"] {
        let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] /Annots [4 0 R] >>";
        let link = format!(
            "<< /Type /Annot /Subtype /Link /Rect [0 0 9 9] /H {highlight} /ca 0.5 /F 4 >>"
        );
        let mut bodies = one_page(&[&link]);
        bodies[2] = page;
        let document = opened(&objects(&bodies), ID);
        let exam = Examination::new(&document, TWO);
        let survey = VersionSurvey::of_what_part_two_admits(&exam);
        let found: Vec<String> = survey
            .constructs()
            .map(|(construct, _)| construct.to_string())
            .collect();
        assert!(
            found.iter().any(|construct| construct.contains("/ca")),
            "{highlight}: {found:?}"
        );
    }
}
