//! What the interaction and document-level rows ask of the dictionaries they walk, and that a walk
//! or an embedded report that stopped at a bound is said as one.
//!
//! ISO 19005-2 sections 6.3 to 6.9 and ISO 19005-4 sections 6.3 to 6.10 bind entries a row reaches
//! through a reference, an array or another document. A shape the row does not read has to be a
//! finding or a cut, and never a pass (ADRs 9655 to 9657).

#![expect(
    clippy::expect_used,
    reason = "standalone generated exact-xref fixtures"
)]

use std::fmt::Write as _;

use pdf_archive::{Flavour, Level, Outcome, Report, Target, check};
use pdf_syntax::{Document, ObjectId, Site};

const TWO: Target = Target::Two(Level::B);
const TWO_A: Target = Target::Two(Level::A);
const FOUR: Target = Target::Four(Flavour::Plain);
const FOUR_E: Target = Target::Four(Flavour::E);

const TYPES: &str = "metadata/metadata-streams-state-their-type";
const WIDGETS: &str = "signatures/signature-widgets-meet-the-annotation-rules";
const ARTWORK: &str = "annotations/three-dimensional-stream-format";
const EMBEDDED: &str = "embedded-files/embedded-file-is-itself-pdfa";
const EMBEDDED_FOUR: &str = "embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile";
const LANGUAGES: &str = "logical-structure/element-and-property-list-language-identifiers";
const ORDER: &str = "optional-content/order-lists-every-group";

/// A file of `bodies`, numbered from 1, whose first is the catalog.
fn written(bodies: &[Vec<u8>]) -> Vec<u8> {
    let mut bytes = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in bodies.iter().enumerate() {
        offsets.push(bytes.len());
        bytes.extend(format!("{} 0 obj\n", index.saturating_add(1)).into_bytes());
        bytes.extend(body);
        bytes.extend(b"\nendobj\n");
    }
    let start = bytes.len();
    let size = bodies.len().saturating_add(1);
    let mut tail = format!("xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(tail, "{offset:010} 00000 n ");
    }
    let id = "<000102030405060708090A0B0C0D0E0F>";
    let _ = write!(
        tail,
        "trailer\n<< /Size {size} /Root 1 0 R /ID [{id} {id}] >>\nstartxref\n{start}\n%%EOF\n"
    );
    bytes.extend(tail.into_bytes());
    bytes
}

/// A stream object's body: `entries` beside the `/Length`, then `data`.
fn stream(entries: &str, data: &[u8]) -> Vec<u8> {
    let mut body = format!("<< {entries} /Length {} >>\nstream\n", data.len()).into_bytes();
    body.extend(data);
    body.extend(b"\nendstream");
    body
}

/// A catalog stating `catalog`, the page tree's root, one page stating `page`, then `more`,
/// numbered from 4.
fn file(catalog: &str, page: &str, more: &[Vec<u8>]) -> Vec<u8> {
    let mut bodies = vec![
        format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>").into_bytes(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] /Resources << >> {page} >>")
            .into_bytes(),
    ];
    bodies.extend_from_slice(more);
    written(&bodies)
}

/// [`file`] with every further object given as text, opened.
fn opened(catalog: &str, page: &str, more: &[&str]) -> Document {
    let more: Vec<Vec<u8>> = more.iter().map(|body| body.as_bytes().to_vec()).collect();
    open(file(catalog, page, &more))
}

fn open(bytes: Vec<u8>) -> Document {
    let document = Document::open(bytes).expect("the fixture opens");
    assert!(!document.was_recovered(), "the fixture's xref is exact");
    document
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

/// An XMP packet identifying its file as of `part`, level B.
fn packet(part: u8) -> Vec<u8> {
    format!(
        "<?xpacket begin=\"\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
         <x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF \
         xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description rdf:about=\"\" \
         xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\"><pdfaid:part>{part}</pdfaid:part>\
         <pdfaid:conformance>B</pdfaid:conformance></rdf:Description></rdf:RDF></x:xmpmeta>\n\
         <?xpacket end=\"w\"?>"
    )
    .into_bytes()
}

/// A file declaring `part` at level B, with `more` numbered from 5.
fn declaring(part: u8, catalog: &str, page: &str, more: &[Vec<u8>]) -> Vec<u8> {
    let mut all = vec![stream("/Type /Metadata /Subtype /XML", &packet(part))];
    all.extend_from_slice(more);
    file(&format!("/Metadata 4 0 R {catalog}"), page, &all)
}

/// A file declaring PDF/A-2b that embeds `inner` as object 6, under a specification stating `more`.
fn embedding(inner: &[u8], more: &str, others: &[Vec<u8>]) -> Vec<u8> {
    let mut all = vec![
        format!(
            "<< /Type /Filespec /F (a.pdf) /UF (a.pdf) /AFRelationship /Data \
             /EF << /F 6 0 R /UF 6 0 R >> {more} >>"
        )
        .into_bytes(),
        stream(
            "/Type /EmbeddedFile /Subtype /application#2Fpdf /Params << /Size 1 >>",
            inner,
        ),
    ];
    all.extend_from_slice(others);
    declaring(
        2,
        "/Names << /EmbeddedFiles << /Names [(a.pdf) 5 0 R] >> >>",
        "",
        &all,
    )
}

/// ISO 32000-2 Table 347 requires `/Subtype /XML` of a metadata stream beside `/Type /Metadata`,
/// and ISO 19005-2 section 6.6.2.1 binds every metadata stream to the table.
#[test]
fn a_metadata_stream_states_its_subtype() {
    for (entries, wrong) in [
        ("/Type /Metadata /Subtype /XML", false),
        ("/Type /Metadata", true),
        ("/Type /Metadata /Subtype /Text", true),
        ("/Subtype /XML", true),
    ] {
        let document = open(file("", "/Metadata 4 0 R", &[stream(entries, &packet(2))]));
        for target in [TWO, FOUR] {
            assert_eq!(
                fails(&document, target, TYPES),
                wrong,
                "{entries} at {target}"
            );
        }
    }
}

/// An outline nested or continued past the reader's bound leaves actions the action rows do not
/// read, and the report says so.
#[test]
fn an_outline_past_a_bound_is_not_fully_read() {
    let nested = |levels: usize| {
        let mut more = vec!["<< /Type /Outlines /First 5 0 R /Last 5 0 R /Count 1 >>".to_owned()];
        for level in 0..levels {
            let child = level.saturating_add(6);
            let first = if level.saturating_add(1) < levels {
                format!("/First {child} 0 R /Last {child} 0 R /Count -1")
            } else {
                String::new()
            };
            more.push(format!(
                "<< /Title (a) /Parent {} 0 R {first} >>",
                child - 2
            ));
        }
        more
    };
    let flat = |items: usize| {
        let last = items.saturating_add(4);
        let mut more = vec![format!(
            "<< /First 5 0 R /Last {last} 0 R /Count {items} >>"
        )];
        for item in 5..=last {
            let next = if item < last {
                format!("/Next {} 0 R", item + 1)
            } else {
                String::new()
            };
            more.push(format!("<< /Title (a) /Parent 4 0 R {next} >>"));
        }
        more
    };
    for (more, cut) in [
        (nested(33), None),
        (nested(34), Some("model/outline-depth")),
        (flat(1 << 16), None),
        (flat((1 << 16) + 1), Some("model/outline-items")),
    ] {
        let bodies: Vec<&str> = more.iter().map(String::as_str).collect();
        let document = opened("/Outlines 4 0 R", "", &bodies);
        let report = check(&document, TWO);
        assert_eq!(
            cuts(&report),
            cut.into_iter().collect::<Vec<_>>(),
            "{} items",
            more.len()
        );
    }
}

/// ISO 19005-2 section 6.4.3 and ISO 19005-4 section 6.5.1 hold a signature field's annotation to
/// both annotation subclauses, and a widget no page lists is held by this row alone.
#[test]
fn a_signature_widget_on_no_page_has_an_appearance_of_the_right_shape() {
    let widget = |entries: &str| {
        opened(
            "/AcroForm << /Fields [4 0 R] >>",
            "",
            &[
                &format!("<< /FT /Sig /T (s) /Type /Annot /Subtype /Widget /F 4 {entries} >>"),
                "<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] /Length 0 >>\nstream\n\nendstream",
            ],
        )
    };
    for (entries, wrong) in [
        ("/Rect [0 0 100 50]", true),
        ("/Rect [0 0 100 50] /AP << >>", true),
        ("/Rect [0 0 0 0]", false),
        ("/Rect [0 0 100 50] /AP << /N 5 0 R >>", false),
        ("/Rect [0 0 100 50] /AP << /N << /On 5 0 R >> >>", true),
        ("/Rect [0 0 100 50] /AP << /N 5 0 R /D 5 0 R >>", true),
    ] {
        let document = widget(entries);
        for target in [TWO, FOUR] {
            assert_eq!(
                fails(&document, target, WIDGETS),
                wrong,
                "{entries} at {target}"
            );
        }
    }
}

/// ISO 32000-2 §13.6.2 lets a 3D annotation's `/3DD` name a 3D reference dictionary, whose own
/// `/3DD` is the stream ISO 19005-4 section B.2.2 is about.
#[test]
fn a_three_dimensional_stream_is_reached_through_its_reference_dictionary() {
    let artwork = |format: &str, second: &str| {
        opened(
            "",
            "/Annots [4 0 R 7 0 R]",
            &[
                "<< /Type /Annot /Subtype /3D /F 4 /Rect [0 0 9 9] /3DD 5 0 R >>",
                "<< /Type /3DRef /3DD 6 0 R >>",
                &format!("<< /Subtype /{format} /Length 0 >>\nstream\n\nendstream"),
                &format!("<< /Type /Annot /Subtype /3D /F 4 /Rect [0 0 9 9] /3DD {second} >>"),
            ],
        )
    };
    assert!(!fails(&artwork("U3D", "5 0 R"), FOUR_E, ARTWORK));
    for second in ["5 0 R", "6 0 R", "<< /3DD 6 0 R >>"] {
        let report = check(&artwork("STEP", second), FOUR_E);
        let judgement = report
            .judgements
            .iter()
            .find(|judgement| judgement.id == ARTWORK)
            .expect("the row binds PDF/A-4e");
        // One stream is one fault, however many annotations reach it.
        assert!(
            matches!(judgement.outcome, Outcome::Failed { total: 1, .. }),
            "{second}: {:?}",
            judgement.outcome
        );
    }
}

/// A structure tree deeper than the reader's bound holds elements neither logical structure row
/// has judged, and the report says so.
#[test]
fn a_structure_tree_past_a_bound_is_not_fully_read() {
    let tree = |levels: usize| {
        let mut more = vec!["<< /Type /StructTreeRoot /K 5 0 R >>".to_owned()];
        for level in 0..levels {
            let kid = if level.saturating_add(1) < levels {
                format!("/K {} 0 R", level.saturating_add(6))
            } else {
                "/Lang (not a language)".to_owned()
            };
            more.push(format!(
                "<< /Type /StructElem /S /Div /P {} 0 R {kid} >>",
                level.saturating_add(4)
            ));
        }
        let bodies: Vec<&str> = more.iter().map(String::as_str).collect();
        opened(
            "/MarkInfo << /Marked true >> /StructTreeRoot 4 0 R",
            "",
            &bodies,
        )
    };
    let shallow = tree(60);
    assert!(fails(&shallow, TWO_A, LANGUAGES));
    assert!(!cuts(&check(&shallow, TWO_A)).contains(&"model/structure-depth"));
    let deep = tree(70);
    assert!(!fails(&deep, TWO_A, LANGUAGES));
    assert!(cuts(&check(&deep, TWO_A)).contains(&"model/structure-depth"));
}

/// What the row about embedded files could not decide is said: the embedded report's own cuts, a
/// chain nested past the levels it follows, and a file taken on its declaration of part 1.
#[test]
fn an_embedded_file_not_judged_whole_is_said_to_be() {
    let plain = declaring(2, "", "", &[]);
    let outer = open(embedding(&plain, "", &[]));
    let report = check(&outer, TWO);
    assert!(!fails(&outer, TWO, EMBEDDED), "{}", report.render());
    assert_eq!(cuts(&report), Vec::<&str>::new());

    // An outline item 40 levels down is past the outline reader's bound in the inner file.
    let mut nested = vec![b"<< /First 6 0 R /Last 6 0 R >>".to_vec()];
    for level in 0..40 {
        nested.push(
            format!(
                "<< /Title (a) /Parent {} 0 R /First {1} 0 R /Last {1} 0 R /Count -1 >>",
                level + 5,
                level + 7
            )
            .into_bytes(),
        );
    }
    nested.push(b"<< /Title (a) /Parent 45 0 R >>".to_vec());
    let partly = declaring(2, "/Outlines 5 0 R", "", &nested);
    let outer = open(embedding(&partly, "", &[]));
    let report = check(&outer, TWO);
    let cut = report.cuts.first().expect("the inner report's cut is said");
    assert_eq!(cut.bound.name, "model/outline-depth");
    assert_eq!(cut.at, Site::Object(ObjectId::new(6, 0)));

    // Three embedded files deep, and the innermost conforms to nothing.
    let innermost = declaring(2, "/NeedsRendering true", "", &[]);
    let chain = embedding(
        &embedding(&embedding(&innermost, "", &[]), "", &[]),
        "",
        &[],
    );
    let outer = open(chain);
    let report = check(&outer, TWO);
    assert_eq!(cuts(&report), ["archive/embedded-document-depth"]);
    // Two deep, it is found.
    let chain = open(embedding(&embedding(&innermost, "", &[]), "", &[]));
    assert!(fails(&chain, TWO, EMBEDDED));

    let outer = open(embedding(&declaring(1, "", "", &[]), "", &[]));
    let report = check(&outer, TWO);
    assert!(!fails(&outer, TWO, EMBEDDED));
    assert!(
        report.render().contains("declares part 1"),
        "{}",
        report.render()
    );
    assert!(report.to_json().contains("declares part 1"));
}

/// ISO 32000-2 §7.11.4.2 embeds a file through a related files array's second elements, and ISO
/// 19005-2 section 6.8 and ISO 19005-4 section 6.9 bind an embedded file however it is reached.
#[test]
fn a_related_file_is_held_to_the_embedded_files_rule() {
    let plain = declaring(2, "", "", &[]);
    let text = stream("/Type /EmbeddedFile", b"Test text");
    let good = stream("/Type /EmbeddedFile", &plain);
    for (related, others, wrong) in [
        ("/RF << /F [(b) 7 0 R] >>", vec![good.clone()], false),
        ("/RF << /F [(b) 7 0 R] >>", vec![text.clone()], true),
        (
            "/RF << /UF [(b) 7 0 R (c) 8 0 R] >>",
            vec![good, text],
            true,
        ),
    ] {
        let document = open(embedding(&plain, related, &others));
        assert_eq!(fails(&document, TWO, EMBEDDED), wrong, "{related}");
        assert_eq!(fails(&document, FOUR, EMBEDDED_FOUR), wrong, "{related}");
    }
}

/// ISO 32000-2 §8.11.2.1 makes a group a dictionary: a reference to no object in `/OCGs` is null
/// (§7.3.10), and an `/Order` cannot leave out a group the file does not hold.
#[test]
fn a_reference_to_nothing_in_ocgs_is_no_group() {
    let layered = |order: &str| {
        opened(
            &format!(
                "/OCProperties << /OCGs [4 0 R 99 0 R 5 0 R] /D << /Name (d) /Order {order} >> >>"
            ),
            "",
            &["<< /Type /OCG /Name (a) >>", "42"],
        )
    };
    for target in [TWO, FOUR] {
        assert!(!fails(&layered("[4 0 R]"), target, ORDER), "{target}");
        assert!(fails(&layered("[]"), target, ORDER), "{target}");
    }
}
