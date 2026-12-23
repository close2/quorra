//! ISO 32000-2 §7.5's structure written whole, and then read back.
//!
//! # Why the reader is the test, again
//!
//! `incremental_update.rs` says it for §7.5.6 and it is truer here: a whole file is a header, a
//! body, a cross-reference section and a trailer that have to agree with each other about where
//! every object is, and none of that is visible in a diff. So every test writes a file, opens
//! the result from scratch with this tree's own reader — the one 974 corpus documents go
//! through — and asks it what the document now says.
//!
//! # The hostile half
//!
//! Three of these are not about a well-formed source at all. A serializer is the first code in
//! this project that *produces* bytes another parser will read (RFC 0002 section 11.3), so the
//! constructions it must not propagate are pinned here: an object referring to one that is not
//! in the output, a stream whose `/Length` disagrees with its own bytes, and a cycle in the
//! object graph.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use std::fmt::Write as _;

use pdf_syntax::linearize::{
    LinearizeError, Plan, serialize_linearized, serialize_linearized_encrypted,
};
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};
use pdf_syntax::serialize::{
    Assembly, AssemblyError, Form, ObjectStreams, Options, SerializeError, Streams, serialize,
};
use pdf_syntax::{Document, Limits, Protection, SystemEntropy, Version};

/// Assembles a file out of object bodies, with a §7.5.4 classic cross-reference table.
///
/// The bodies are numbered from 1 in the order given, which is what every fixture here wants.
fn file_of(bodies: &[&str], trailer_extra: &str) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in bodies.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R {trailer_extra} >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// One page, one content stream, one font-free resource dictionary.
fn one_page() -> Vec<u8> {
    file_of(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R \
             /Resources << /ProcSet [/PDF] >> >>",
            "<< /Length 26 >>\nstream\n0 0 1 rg 10 10 50 50 re f\nendstream",
        ],
        "/ID [<0102> <0304>]",
    )
}

/// Opens bytes, failing loudly.
fn open(bytes: Vec<u8>) -> Document {
    Document::open_with_limits(bytes, Limits::DEFAULT).expect("the fixture opens")
}

/// Copies every object of a document into an assembly, keeping its catalog as the root.
fn copy_whole(assembly: &mut Assembly<'_>, document: &Document, highest: u32) {
    for number in 1..=highest {
        assembly
            .copy(0, ObjectId::new(number, 0))
            .expect("source 0 exists");
    }
    let root = document
        .trailer()
        .get("Root")
        .and_then(Object::as_reference)
        .expect("the fixture states /Root");
    let mapped = assembly.copied(0, root).expect("the catalog was copied");
    assembly.set_root(mapped);
}

/// Writes an assembly, failing loudly.
fn write_out(assembly: &Assembly<'_>, form: Form) -> (Vec<u8>, pdf_syntax::Written) {
    let mut bytes = Vec::new();
    let written = serialize(
        assembly,
        Version { major: 1, minor: 7 },
        Options::new(form),
        &mut bytes,
    )
    .expect("the assembly writes");
    (bytes, written)
}

/// The whole document, copied object for object, is the same document.
///
/// §7.5.1's order — header, body, cross-reference section, trailer — has to hold together for
/// this to pass at all: a wrong offset, a miscounted subsection or a `/Root` that does not
/// resolve all show up as a document with no pages.
#[test]
fn a_document_copied_object_for_object_reads_back_as_itself() {
    for form in [Form::Table, Form::Stream] {
        let source = open(one_page());
        let mut assembly = Assembly::new(vec![&source]);
        copy_whole(&mut assembly, &source, 4);
        let (bytes, written) = write_out(&assembly, form);

        assert_eq!(written.objects, 4, "{form:?}");
        assert_eq!(written.dangling, 0, "{form:?}");
        assert_eq!(
            u64::try_from(bytes.len()).unwrap(),
            written.bytes,
            "{form:?}"
        );
        assert!(bytes.starts_with(b"%PDF-1."), "{form:?}");
        assert!(bytes.ends_with(b"%%EOF\n"), "{form:?}");

        let read = open(bytes);
        let catalog = read.catalog().expect("the output has a catalog");
        let pages = read.get_key(&catalog, "Pages");
        let kids = read.get_key(pages.as_dict().expect("a page tree"), "Kids");
        let kids = kids.as_array().expect("/Kids is an array");
        assert_eq!(kids.len(), 1, "{form:?}");
        let page = read.resolve(&kids[0]);
        let page = page.as_dict().expect("a page");
        let contents = read.get_key(page, "Contents");
        let stream = contents.as_stream().expect("the content stream survived");
        assert_eq!(
            &*stream.data, b"0 0 1 rg 10 10 50 50 re f\n",
            "the producer's content stream crossed byte for byte ({form:?})"
        );
    }
}

/// §7.5.8.1 introduces the cross-reference stream at PDF 1.5, so an output that uses one says
/// at least 1.5 in its header whatever version the caller asked for.
#[test]
fn a_cross_reference_stream_raises_the_headers_version_to_the_clauses() {
    let source = open(one_page());
    let mut assembly = Assembly::new(vec![&source]);
    copy_whole(&mut assembly, &source, 4);
    let mut bytes = Vec::new();
    serialize(
        &assembly,
        Version { major: 1, minor: 3 },
        Options::new(Form::Stream),
        &mut bytes,
    )
    .expect("the assembly writes");
    assert!(bytes.starts_with(b"%PDF-1.5\n"), "header was not raised");
    let read = open(bytes);
    assert_eq!(read.header_version(), Some(Version { major: 1, minor: 5 }));
}

/// The form follows the sources: a document whose own last section is a table gets a table.
#[test]
fn the_form_of_a_document_is_the_kind_its_own_last_section_uses() {
    let classic = open(one_page());
    assert_eq!(Form::of(&classic), Form::Table);
    assert_eq!(Form::of_all([&classic]), Form::Table);
    // Nothing to follow is nothing to raise: an assembly with no source at all writes the form
    // every reader has always understood.
    assert_eq!(Form::of_all(std::iter::empty()), Form::Table);
}

/// ISO 32000-2 §7.3.10: a reference to an object that is not there is null, not an error.
///
/// > An indirect reference to an undefined object shall not be considered an error by a PDF
/// > processor; it shall be treated as a reference to the null object.
///
/// A transform makes these deliberately — a page's closure stops at the piece's edge — so the
/// requirement is that the reference becomes null *and is counted*, never that it is quietly
/// carried into a file naming an object number nothing defines.
///
/// **The null is dropped from the file, and §7.3.7 is why** (ADR 0842): "[a] dictionary entry whose
/// value is null … shall be treated the same as if the entry does not exist", and `crate::parser`
/// already drops a direct null on the way *in* for that same sentence. Writing one out would make
/// this program's writer and its reader disagree about what the file said — invisibly by the
/// clause, and visibly in bytes on a second pass, which is what `optimize`'s idempotence gate
/// measures. The count is unchanged and is what carries the fact.
#[test]
fn a_reference_the_assembly_does_not_hold_is_written_as_null_and_counted() {
    let source = open(file_of(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 /Absent 9 0 R >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        ],
        "",
    ));
    let mut assembly = Assembly::new(vec![&source]);
    copy_whole(&mut assembly, &source, 3);
    let (bytes, written) = write_out(&assembly, Form::Table);
    assert_eq!(
        written.dangling, 1,
        "the one reference out of the assembly was not counted"
    );
    assert!(
        !bytes.windows(7).any(|window| window == b"/Absent"),
        "§7.3.7 makes the entry the same as no entry, so it is not written"
    );

    let read = open(bytes);
    let catalog = read.catalog().unwrap();
    let pages = read.get_key(&catalog, "Pages");
    let pages = pages.as_dict().unwrap();
    // §7.3.7 makes the two indistinguishable to a reader — "[a] dictionary entry whose value is
    // null … shall be treated the same as if the entry does not exist" — so a reader of the
    // output finds exactly what a reader of the source found through the dangling reference.
    assert!(
        read.get_key(pages, "Absent").is_null(),
        "the dangling entry must not resolve to anything"
    );
    assert!(
        read.get_key(pages, "Kids")
            .as_array()
            .is_some_and(|kids| kids.len() == 1),
        "the references that were in the assembly still resolve"
    );
}

/// ISO 32000-2 §7.3.8.2 makes `/Length` a statement about the bytes actually written.
///
/// > Every stream dictionary shall have a Length entry that indicates how many bytes of the PDF
/// > file are used for the stream's data. (If the stream has a filter, Length shall be the
/// > number of bytes of encoded data.)
///
/// The source here says 4 and holds 26. What is written must say 26, and the count of
/// corrections must be one — a serializer that copied the lie would be putting this program's
/// name on a file its own reader has to recover.
#[test]
fn a_stream_whose_length_lies_is_written_with_the_length_it_has() {
    let source = open(file_of(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 4 0 R >>",
            "<< /Length 4 >>\nstream\n0 0 1 rg 10 10 50 50 re f\nendstream",
        ],
        "",
    ));
    let stated = source
        .get(ObjectId::new(4, 0))
        .as_stream()
        .expect("a stream")
        .data
        .len();
    assert_eq!(stated, 25, "the reader recovered the real extent");

    let mut assembly = Assembly::new(vec![&source]);
    copy_whole(&mut assembly, &source, 4);
    let (bytes, written) = write_out(&assembly, Form::Table);
    assert_eq!(written.relengthed, 1, "the lie was not counted");

    let read = open(bytes);
    let stream = read.get(ObjectId::new(4, 0));
    let stream = stream.as_stream().expect("the stream survived");
    assert_eq!(
        stream.dict.get("Length").and_then(Object::as_integer),
        Some(25),
        "the written /Length must describe the bytes written"
    );
    assert_eq!(&*stream.data, b"0 0 1 rg 10 10 50 50 re f");
}

/// A cycle in the object graph is written once and read back whole.
///
/// `copy` is idempotent, so a walk that arrives twice numbers once and terminates; and the
/// renumbering walks one object's value tree, which is finite whatever the graph does. Both
/// halves are asserted: the output holds three objects, and both directions of the cycle
/// resolve.
#[test]
fn a_cycle_in_the_object_graph_is_written_once_and_reads_back_whole() {
    let source = open(file_of(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Self 3 0 R >>",
        ],
        "",
    ));
    let mut assembly = Assembly::new(vec![&source]);
    // The walk a transform performs, arriving at every object by every path there is.
    for _ in 0..3 {
        for number in [1_u32, 2, 3, 2, 3, 1] {
            assembly.copy(0, ObjectId::new(number, 0)).unwrap();
        }
    }
    assert_eq!(
        assembly.len(),
        3,
        "an idempotent copy numbers each object once"
    );
    let root = assembly.copied(0, ObjectId::new(1, 0)).unwrap();
    assembly.set_root(root);

    let (bytes, written) = write_out(&assembly, Form::Table);
    assert_eq!(written.objects, 3);
    assert_eq!(written.dangling, 0);

    let read = open(bytes);
    let page = read.get(ObjectId::new(3, 0));
    let page = page.as_dict().expect("the page");
    assert_eq!(
        page.get("Self").and_then(Object::as_reference),
        Some(ObjectId::new(3, 0)),
        "the self-reference survived renumbering"
    );
    assert_eq!(
        page.get("Parent").and_then(Object::as_reference),
        Some(ObjectId::new(2, 0)),
        "and so did the other direction"
    );
}

/// §7.5.5's Table 15 makes `/Root` required, so an assembly that names none is refused.
#[test]
fn an_assembly_with_no_root_is_refused() {
    let source = open(one_page());
    let mut assembly = Assembly::new(vec![&source]);
    assembly.copy(0, ObjectId::new(1, 0)).unwrap();
    let mut bytes = Vec::new();
    let error = serialize(
        &assembly,
        Version { major: 1, minor: 7 },
        Options::new(Form::Table),
        &mut bytes,
    )
    .expect_err("a file with no catalog is not a file");
    assert!(matches!(error, SerializeError::NoRoot), "{error:?}");
}

/// A number promised to whatever referred to it, and never filled, is a caller's mistake and is
/// refused rather than written as null.
#[test]
fn a_slot_reserved_and_never_placed_is_refused() {
    let source = open(one_page());
    let mut assembly = Assembly::new(vec![&source]);
    let root = assembly.reserve().unwrap();
    let orphan = assembly.reserve().unwrap();
    let mut catalog = Dictionary::new();
    catalog.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"Catalog"[..])),
    );
    assembly.place(root, Object::Dictionary(catalog)).unwrap();
    assembly.set_root(root);

    let mut bytes = Vec::new();
    let error = serialize(
        &assembly,
        Version { major: 1, minor: 7 },
        Options::new(Form::Table),
        &mut bytes,
    )
    .expect_err("an unplaced slot is refused");
    assert!(
        matches!(error, SerializeError::Unplaced { id } if id == orphan),
        "{error:?}"
    );
}

/// A slot may be filled once, and a copied object's number is not a slot at all.
#[test]
fn a_slot_is_filled_once_and_a_copied_objects_number_is_not_a_slot() {
    let source = open(one_page());
    let mut assembly = Assembly::new(vec![&source]);
    let copied = assembly.copy(0, ObjectId::new(1, 0)).unwrap();
    let slot = assembly.reserve().unwrap();
    assembly.place(slot, Object::Integer(1)).unwrap();
    assert!(matches!(
        assembly.place(slot, Object::Integer(2)),
        Err(AssemblyError::AlreadyPlaced { .. })
    ));
    assert!(matches!(
        assembly.place(copied, Object::Integer(3)),
        Err(AssemblyError::NotReserved { .. })
    ));
    assert!(matches!(
        assembly.place(ObjectId::new(99, 0), Object::Integer(4)),
        Err(AssemblyError::NotReserved { .. })
    ));
    assert!(matches!(
        assembly.copy(1, ObjectId::new(1, 0)),
        Err(AssemblyError::NoSuchSource {
            at: 1,
            count: 1,
            ..
        })
    ));
}

/// RFC 0002 section 9's first layer: same sources, same plan, same bytes, with no flag needed.
///
/// This is what makes every other layer a test instead of a demo, and it is the reason §14.4's
/// identifier is a digest of the output rather than a clock or a random string.
#[test]
fn the_same_plan_over_the_same_sources_writes_the_same_bytes() {
    let once = {
        let source = open(one_page());
        let mut assembly = Assembly::new(vec![&source]);
        copy_whole(&mut assembly, &source, 4);
        write_out(&assembly, Form::Table).0
    };
    let twice = {
        let source = open(one_page());
        let mut assembly = Assembly::new(vec![&source]);
        copy_whole(&mut assembly, &source, 4);
        write_out(&assembly, Form::Table).0
    };
    assert_eq!(once, twice, "the serializer is a function of its inputs");
    assert!(
        once.windows(4).any(|window| window == b"/ID "),
        "§14.4's identifier is required in the trailer"
    );
}

/// Two documents, one output: renumbering is total, and each source's references follow it.
#[test]
fn two_sources_are_renumbered_into_one_file() {
    let first = open(one_page());
    let second = open(file_of(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 42 42] /Marker (second) >>",
        ],
        "",
    ));
    let mut assembly = Assembly::new(vec![&first, &second]);
    let page_one = assembly.copy(0, ObjectId::new(3, 0)).unwrap();
    assembly.copy(0, ObjectId::new(4, 0)).unwrap();
    let page_two = assembly.copy(1, ObjectId::new(3, 0)).unwrap();
    assert_ne!(page_one, page_two, "two sources' object 3 are two objects");

    let tree = assembly.reserve().unwrap();
    let catalog = assembly.reserve().unwrap();
    // The copied pages keep the `/Parent` their source stated, which no longer names anything
    // in this output; the transform above this layer is what replaces it, and this test is
    // about the renumbering rather than about a well-formed page tree.
    let mut pages = Dictionary::new();
    pages.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"Pages"[..])),
    );
    pages.insert(
        Name::new(&b"Kids"[..]),
        Object::Array(vec![Object::Reference(page_one), Object::Reference(page_two)].into()),
    );
    pages.insert(Name::new(&b"Count"[..]), Object::Integer(2));
    assembly.place(tree, Object::Dictionary(pages)).unwrap();
    let mut root = Dictionary::new();
    root.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"Catalog"[..])),
    );
    root.insert(Name::new(&b"Pages"[..]), Object::Reference(tree));
    assembly.place(catalog, Object::Dictionary(root)).unwrap();
    assembly.set_root(catalog);

    let (bytes, _) = write_out(&assembly, Form::Table);
    let read = open(bytes);
    let catalog = read.catalog().unwrap();
    let tree = read.get_key(&catalog, "Pages");
    let kids = read.get_key(tree.as_dict().unwrap(), "Kids");
    let kids = kids.as_array().unwrap().to_vec();
    assert_eq!(kids.len(), 2);
    let second_page = read.resolve(&kids[1]);
    assert_eq!(
        second_page
            .as_dict()
            .and_then(|dict| dict.get("Marker"))
            .and_then(Object::as_string),
        Some(&b"second"[..]),
        "the second source's page came across"
    );
}

/// §7.5.7's two prohibitions this writer has to test for, and what it keeps outside because of
/// them.
///
/// > The following objects shall not be stored in an object stream:
///
/// — whose first bullet is "Stream objects" — and, further down the clause:
///
/// > An object in an object stream shall not consist solely of an object reference.
///
/// The fixture states one of each — the page's content stream, and an object whose whole value
/// is `3 0 R` — so a carrier that took either would be visible as a member count.
#[test]
fn an_object_stream_carries_what_the_clause_permits_and_nothing_it_forbids() {
    let source = open(file_of(
        &[
            "<< /Type /Catalog /Pages 2 0 R /OpenAction 5 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R >>",
            "<< /Length 26 >>\nstream\n0 0 1 rg 10 10 50 50 re f\nendstream",
            "3 0 R",
        ],
        "",
    ));
    let mut assembly = Assembly::new(vec![&source]);
    copy_whole(&mut assembly, &source, 5);
    let mut bytes = Vec::new();
    let written = serialize(
        &assembly,
        Version { major: 1, minor: 7 },
        Options {
            form: Form::Table,
            object_streams: ObjectStreams::DEFAULT,
            streams: Streams::Carry,
        },
        &mut bytes,
    )
    .expect("the assembly writes");

    assert_eq!(written.object_streams, 1, "one carrier for five objects");
    assert_eq!(
        written.compressed, 3,
        "the catalog, the page tree and the page are compressed; the content stream and the \
         bare reference are not"
    );

    let read = open(bytes);
    // Table 18's type 2 entry only exists in a cross-reference stream, so asking for object
    // streams asked for one of those whatever `Options::form` said.
    assert_eq!(
        read.trailer()
            .get("Type")
            .and_then(Object::as_name)
            .map(|name| name.as_bytes().to_vec()),
        Some(b"XRef".to_vec())
    );
}

/// A generated object stream is one this tree's own reader reads back, member for member.
///
/// RFC 0002 section 9's second layer over the construct §7.5.7 owed: every object that went
/// into a carrier comes out of it with the value it went in with, and the file states the same
/// document it did before.
#[test]
fn a_generated_object_stream_reads_back_through_this_trees_own_reader() {
    // Forty small dictionaries beside the page, because the construct pays off over many
    // objects and not over three: one carrier's `FlateDecode` container and its Table 16
    // entries cost more than they save on a document of four objects, which is the honest
    // shape of NOTE 1's "more compactly" and is why this fixture is not `one_page`.
    const EXTRA: u32 = 40;
    let mut bodies: Vec<String> = vec![
        format!(
            "<< /Type /Catalog /Pages 2 0 R /Filler [{}] >>",
            (5..5 + EXTRA)
                .map(|number| format!("{number} 0 R"))
                .collect::<Vec<_>>()
                .join(" ")
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R >>".to_owned(),
        "<< /Length 26 >>\nstream\n0 0 1 rg 10 10 50 50 re f\nendstream".to_owned(),
    ];
    for number in 0..EXTRA {
        bodies.push(format!(
            "<< /Index {number} /Note (a dictionary that says very little, at some length) >>"
        ));
    }
    let highest = 4 + EXTRA;
    let refs: Vec<&str> = bodies.iter().map(String::as_str).collect();
    let source = open(file_of(&refs, ""));

    let mut plain = Assembly::new(vec![&source]);
    copy_whole(&mut plain, &source, highest);
    let (loose, _) = write_out(&plain, Form::Stream);

    let mut assembly = Assembly::new(vec![&source]);
    copy_whole(&mut assembly, &source, highest);
    let mut packed = Vec::new();
    let written = serialize(
        &assembly,
        Version { major: 1, minor: 7 },
        Options {
            form: Form::Stream,
            object_streams: ObjectStreams::DEFAULT,
            streams: Streams::Carry,
        },
        &mut packed,
    )
    .expect("the assembly writes");
    assert!(written.compressed >= 3);
    assert!(
        packed.len() < loose.len(),
        "§7.5.7 NOTE 1: object streams store objects \"more compactly\""
    );

    let loose = open(loose);
    let packed = open(packed);
    for number in 1..=highest {
        let id = ObjectId::new(number, 0);
        assert_eq!(
            format!("{:?}", packed.get(id)),
            format!("{:?}", loose.get(id)),
            "object {number} came out of its carrier as something else"
        );
    }
}

/// A stream re-encoded states the same decoded bytes, and one that cannot shrink is carried.
///
/// `CLAUDE.md`'s amended exclusion permits recompression "without reinterpretation", which is
/// exactly this pair of claims: what the stream decodes to does not change, and a stream whose
/// re-encoding is not smaller keeps its producer's bytes.
#[test]
fn a_recompressed_stream_decodes_to_what_it_did_and_never_grows() {
    // A content stream long enough to be worth deflating, stored with no filter at all.
    let content = "0 0 1 rg ".repeat(200);
    let source = open(file_of(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R >>",
            &format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            ),
        ],
        "",
    ));
    let before = source.get(ObjectId::new(4, 0));
    let before = before.as_stream().expect("the fixture states a stream");

    let mut assembly = Assembly::new(vec![&source]);
    copy_whole(&mut assembly, &source, 4);
    let mut bytes = Vec::new();
    let written = serialize(
        &assembly,
        Version { major: 1, minor: 7 },
        Options {
            form: Form::Table,
            object_streams: ObjectStreams::Disable,
            streams: Streams::DEFAULT,
        },
        &mut bytes,
    )
    .expect("the assembly writes");
    assert_eq!(written.recompressed, 1, "the one stream was re-encoded");
    assert!(written.saved > 0);

    let read = open(bytes);
    let after = read.get(ObjectId::new(4, 0));
    let after = after.as_stream().expect("the output states a stream");
    assert!(
        after.data.len() < before.data.len(),
        "a re-encoding that is not smaller must not be taken"
    );
    assert_eq!(
        read.decoded_stream_data(after).map(|data| data.to_vec()),
        Some(content.into_bytes()),
        "the decoded bytes are the producer's"
    );

    // A second pass over this writer's own output finds nothing left to save, which is what
    // makes `optimize` idempotent one clause down.
    let mut again = Assembly::new(vec![&read]);
    copy_whole(&mut again, &read, 4);
    let mut second = Vec::new();
    let written = serialize(
        &again,
        Version { major: 1, minor: 7 },
        Options {
            form: Form::Table,
            object_streams: ObjectStreams::Disable,
            streams: Streams::DEFAULT,
        },
        &mut second,
    )
    .expect("the assembly writes");
    assert_eq!(written.recompressed, 0);
    assert_eq!(written.saved, 0);
}

/// The 184 bytes that made the `serialize` fuzz target abort on its first seed pass, and the
/// refusal that answers them — ISO 32000-2 §7.5.5's Table 15 and §7.3.10.
///
/// # What the file is
///
/// A damaged file with no `endobj`, no `xref` and an unterminated stream, whose trailer says
/// `/Root 1 0 R`. Nothing closes object 1's dictionary, so the scan that recovers this document
/// finds no object 1 at all and `Document::catalog` reports the file has no catalog. The
/// trailer's claim survives the recovery because it is what the file's own bytes state.
///
/// Copied object for object into an assembly — which is what every transform does, and what the
/// fuzz target does — that claim would go straight back out: a trailer naming object 1, above an
/// object 1 written as `null`. §7.3.10 makes a reference to an undefined object "a reference to
/// the null object", and Table 15 gives `/Root` the type `dictionary`, so such a file states a
/// catalog it does not hold and this tree's own reader will not open it. RFC 0002 section 11.3
/// is what that costs: "[a] malformed output is this project's defect in a way a misrendered
/// page never was". So the writer refuses instead, and this pins the refusal.
///
/// `CLAUDE.md` principle 3 asks that a crasher become a permanent regression test, and the bytes
/// are here rather than in `fuzz/corpus/` alone because that directory is gitignored.
#[test]
fn a_root_that_reaches_no_dictionary_is_refused_rather_than_written() {
    // The crasher, byte for byte, as ADR 1024 §5 records it; libFuzzer named its artifact
    // `crash-3a47ca5ddd5f24ad7eaa69d33b4fb85321931d51`, in a directory git does not carry.
    let crasher: &[u8] = b"%PDF-1.4\n1 0 obj \n<<\n/Pages 2 0 R\n2 0 obj \n<<\n/Resources \n>>\n\
        /Contents 811 0 R\n811 0 obj \n<<\n/Length 17863\n>>\nstream\nBI\n/W 62\n/H 62\n/D[1\n0]\n\
        /F/CCF\x8a/DP<</K -1\ntrailer\n<<\n/Root 1 0 R\n>>\n";
    assert_eq!(
        crasher.len(),
        184,
        "the case is the one ADR 1024 §5 records"
    );

    let source = open(crasher.to_vec());
    let root = source
        .trailer()
        .get("Root")
        .and_then(Object::as_reference)
        .expect("the trailer states /Root, which is the whole difficulty");
    assert!(
        source.catalog().is_err(),
        "the premise: this document's own /Root reaches no dictionary"
    );

    let mut assembly = Assembly::new(vec![&source]);
    for number in 1..=8 {
        assembly.copy(0, ObjectId::new(number, 0)).unwrap();
    }
    let mapped = assembly.copied(0, root).expect("object 1 was copied");
    assembly.set_root(mapped);

    // Both forms, because the trailer is written twice over: §7.5.5's `trailer` keyword and
    // §7.5.8's cross-reference stream dictionary, which carries the same Table 15 entries.
    for form in [Form::Table, Form::Stream] {
        let mut bytes = Vec::new();
        let error = serialize(
            &assembly,
            Version { major: 1, minor: 7 },
            Options::new(form),
            &mut bytes,
        )
        .expect_err("a file whose /Root reaches null is not a file this project writes");
        assert!(
            matches!(error, SerializeError::RootNotADictionary { id } if id == mapped),
            "{form:?}: {error:?}"
        );
        assert!(
            bytes.is_empty(),
            "{form:?}: the refusal arrives before the sink is written to"
        );
    }
}

/// The other road to the same null: a `/Root` naming a number the output has no slot for.
///
/// §7.3.10 — "[a]n indirect reference to an undefined object shall not be considered an error by
/// a PDF processor; it shall be treated as a reference to the null object" — so a trailer naming
/// object 99 of a three-object file names null just as surely as one naming an object written as
/// null, and the two are one refusal.
#[test]
fn a_root_naming_no_slot_at_all_is_refused() {
    let source = open(one_page());
    let mut assembly = Assembly::new(vec![&source]);
    assembly.copy(0, ObjectId::new(1, 0)).unwrap();
    assembly.set_root(ObjectId::new(99, 0));

    let mut bytes = Vec::new();
    let error = serialize(
        &assembly,
        Version { major: 1, minor: 7 },
        Options::new(Form::Table),
        &mut bytes,
    )
    .expect_err("a /Root past the end of the table reaches nothing");
    assert!(
        matches!(error, SerializeError::RootNotADictionary { id } if id.number == 99),
        "{error:?}"
    );
}

/// Calibration, and the reason the check follows a chain instead of testing one object's kind.
///
/// §7.5.5 wants `/Root` to *be* an indirect reference to the catalog, and §7.3.10 makes a
/// reference to an object that is itself a reference resolve onward — which `Document::resolve`
/// does and `Document::catalog` therefore does too. A file whose `/Root` names an object holding
/// `2 0 R`, where object 2 is the catalog, is one this reader opens, so the writer must not
/// refuse it. Without this, the refusal above would be a stricter rule than the one being
/// protected.
#[test]
fn a_root_that_reaches_its_dictionary_through_a_reference_is_written() {
    let source = open(file_of(
        &[
            "3 0 R",
            "<< /Type /Pages /Kids [] /Count 0 >>",
            "<< /Type /Catalog /Pages 2 0 R >>",
        ],
        "",
    ));
    let mut assembly = Assembly::new(vec![&source]);
    for number in 1..=3 {
        assembly.copy(0, ObjectId::new(number, 0)).unwrap();
    }
    let root = assembly.copied(0, ObjectId::new(1, 0)).unwrap();
    assembly.set_root(root);

    let (bytes, _) = write_out(&assembly, Form::Table);
    let read = open(bytes);
    let catalog = read.catalog().expect("the chain reaches the catalog");
    assert_eq!(
        catalog
            .get("Type")
            .and_then(Object::as_name)
            .map(Name::to_string),
        Some("/Catalog".to_owned()),
        "and it is the catalog rather than the link"
    );
}

/// ISO 32000-2 §14.4: "The first byte string shall be a permanent identifier based on the
/// contents of the PDF file at the time it was originally created and shall not change when the
/// PDF file is updated." An assembly that names the source's permanent identifier — the same
/// document rewritten (ADR 3971) — keeps the source's first element and writes a new second one.
#[test]
fn a_rewritten_files_first_identifier_is_its_sources_and_the_second_is_new() {
    for form in [Form::Table, Form::Stream] {
        let source = open(one_page());
        let permanent = pdf_syntax::serialize::permanent_identifier(&source);
        assert_eq!(
            permanent.as_deref(),
            Some(&[1_u8, 2][..]),
            "the fixture's own /ID[0]"
        );
        let mut assembly = Assembly::new(vec![&source]);
        copy_whole(&mut assembly, &source, 4);
        assembly.set_permanent_identifier(permanent);
        let output = open(write_out(&assembly, form).0);
        assert!(!output.was_recovered(), "both xref encodings must be valid");
        let ids = output
            .trailer()
            .get("ID")
            .and_then(Object::as_array)
            .expect("output ID array");
        let first = ids.first().and_then(Object::as_string);
        let second = ids.get(1).and_then(Object::as_string);
        assert_eq!(
            first,
            Some(&[1_u8, 2][..]),
            "§14.4: the permanent half is kept"
        );
        assert!(
            second.is_some_and(|second| second != [1, 2] && second != [3, 4]),
            "§14.4: the changing half is this file's own, not either of the source's"
        );
    }
}

/// Section14.4: a new file has two equal identifiers, belonging to the derived file.
/// The literal source IDs deliberately differ, so merely carrying either source slot fails.
#[test]
fn a_new_files_identifier_pair_is_equal_and_distinct_from_its_source() {
    for form in [Form::Table, Form::Stream] {
        let source = open(one_page());
        let mut assembly = Assembly::new(vec![&source]);
        copy_whole(&mut assembly, &source, 4);
        let output = open(write_out(&assembly, form).0);
        assert!(!output.was_recovered(), "both xref encodings must be valid");
        let ids = output
            .trailer()
            .get("ID")
            .and_then(Object::as_array)
            .expect("output ID array");
        assert_eq!(ids.len(), 2);
        let first = ids
            .first()
            .and_then(Object::as_string)
            .expect("first byte string");
        let second = ids
            .get(1)
            .and_then(Object::as_string)
            .expect("second byte string");
        assert_ne!(first, []);
        assert_eq!(
            first, second,
            "a newly written file has one initial identifier"
        );
        assert_ne!(
            first,
            &[1, 2],
            "the source's permanent ID belongs to another file"
        );
        assert_ne!(
            second,
            &[3, 4],
            "the source's changing ID is not the new file ID"
        );
    }
}

/// The one-page fixture's tree, page and content copied, under a catalog this test writes whose
/// `/Scale` holds `value`: an assembly whose one written-by-hand object carries the real.
fn with_a_real_in_the_catalog(source: &Document, value: f64) -> (Assembly<'_>, ObjectId) {
    let mut assembly = Assembly::new(vec![source]);
    let tree = assembly
        .copy(0, ObjectId::new(2, 0))
        .expect("source 0 exists");
    let page = assembly
        .copy(0, ObjectId::new(3, 0))
        .expect("source 0 exists");
    assembly
        .copy(0, ObjectId::new(4, 0))
        .expect("source 0 exists");
    let root = assembly.reserve().expect("a number is free");
    let mut catalog = Dictionary::new();
    catalog.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"Catalog"[..])),
    );
    catalog.insert(Name::new(&b"Pages"[..]), Object::Reference(tree));
    catalog.insert(
        Name::new(&b"Scale"[..]),
        Object::Array(vec![Object::Integer(1), Object::Real(value)].into()),
    );
    assembly
        .place(root, Object::Dictionary(catalog))
        .expect("the slot was reserved");
    assembly.set_root(root);
    (assembly, page)
}

/// §7.3.3 writes a real as "one or more decimal digits with an optional sign and a leading,
/// trailing, or embedded PERIOD", which no infinity and no NaN is: an assembly holding one is
/// refused by name, in either cross-reference form and inside an object stream alike, rather
/// than written as a number nobody stated (ADR 6925).
#[test]
fn an_assembly_holding_a_real_section_7_3_3_cannot_spell_is_refused() {
    let source = open(one_page());
    for value in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        for (form, object_streams) in [
            (Form::Table, ObjectStreams::Disable),
            (Form::Stream, ObjectStreams::Disable),
            (Form::Stream, ObjectStreams::DEFAULT),
        ] {
            let (assembly, _) = with_a_real_in_the_catalog(&source, value);
            let options = Options {
                object_streams,
                ..Options::new(form)
            };
            let mut bytes = Vec::new();
            let refused = serialize(
                &assembly,
                Version { major: 1, minor: 7 },
                options,
                &mut bytes,
            )
            .expect_err("§7.3.3 has no spelling for the value");
            assert!(
                matches!(
                    refused,
                    SerializeError::NonFinite(pdf_syntax::write::NonFinite { value: stated })
                        if stated.to_bits() == value.to_bits()
                ),
                "{value} {form:?}: {refused:?}"
            );
        }
    }
}

/// Annex F's writer makes the same refusal: a linearised file is §7.3.3's syntax too (ADR 6925).
#[test]
fn a_linearised_assembly_holding_a_real_section_7_3_3_cannot_spell_is_refused() {
    let source = open(one_page());
    for value in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        for form in [Form::Table, Form::Stream] {
            let (assembly, page) = with_a_real_in_the_catalog(&source, value);
            let plan = Plan {
                pages: vec![page],
                first_page: 0,
            };
            let mut bytes = Vec::new();
            let refused = serialize_linearized(
                &assembly,
                Version { major: 1, minor: 7 },
                Options::new(form),
                &plan,
                &mut bytes,
            )
            .expect_err("§7.3.3 has no spelling for the value");
            assert!(
                matches!(
                    refused,
                    LinearizeError::NonFinite(pdf_syntax::write::NonFinite { value: stated })
                        if stated.to_bits() == value.to_bits()
                ),
                "{value} {form:?}: {refused:?}"
            );
        }
    }
}

/// Table 21's `/EncryptMetadata` "[i]ndicates whether the document-level metadata stream (see
/// 14.3.2, "Metadata streams") shall be encrypted", and a file stating `false` is read so. A
/// linearised file renumbers its objects (§F.3), and the stream left in the clear is still the one
/// its catalog names: a page's own metadata stream is encrypted, and both read back.
#[test]
fn a_linearised_file_leaves_the_document_s_own_metadata_in_the_clear() {
    const DOCUMENT_S: &str = "<x:xmpmeta>the document</x:xmpmeta>";
    const PAGE_S: &str = "<x:xmpmeta>page two</x:xmpmeta>";
    let metadata = |packet: &str| {
        format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{packet}\nendstream",
            packet.len()
        )
    };
    let source = open(file_of(
        &[
            "<< /Type /Catalog /Pages 2 0 R /Metadata 5 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
             /Metadata 6 0 R >>",
            &metadata(DOCUMENT_S),
            &metadata(PAGE_S),
        ],
        "/ID [<0102> <0304>]",
    ));
    for form in [Form::Table, Form::Stream] {
        let mut assembly = Assembly::new(vec![&source]);
        copy_whole(&mut assembly, &source, 6);
        let page = |number| {
            assembly
                .copied(0, ObjectId::new(number, 0))
                .expect("the page was copied")
        };
        let plan = Plan {
            pages: vec![page(3), page(4)],
            first_page: 0,
        };
        let mut bytes = Vec::new();
        serialize_linearized_encrypted(
            &assembly,
            Version { major: 2, minor: 0 },
            Options::new(form),
            &plan,
            &Protection {
                encrypt_metadata: false,
                ..Protection::owner_only("owner")
            },
            &mut SystemEntropy,
            &mut bytes,
        )
        .expect("the assembly writes");
        let states = |packet: &str| {
            bytes
                .windows(packet.len())
                .any(|window| window == packet.as_bytes())
        };
        assert!(states(DOCUMENT_S), "{form:?}: the document's is readable");
        assert!(!states(PAGE_S), "{form:?}: the page's is encrypted");

        let read = open(bytes.clone());
        let catalog = read.catalog().expect("a catalog");
        let stream = read.get_key(&catalog, "Metadata");
        let packet = read
            .decoded_stream_data(stream.as_stream().expect("a metadata stream"))
            .expect("it decodes");
        assert_eq!(&packet[..], DOCUMENT_S.as_bytes(), "{form:?}");
    }
}
