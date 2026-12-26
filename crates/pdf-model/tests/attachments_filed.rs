//! §7.11.4's embedded files attached and detached through `ViewState`, and written by §7.5.6's
//! update — the viewer's half of the writer `pdf-transform attachments` consumes (ADR 0814).
//!
//! Every expected value is the standard's: §7.7.4's tree filed by key, Table 45's `/Size` and
//! `/CheckSum` from the bytes, §12.5.6.15's annotation carrying its `/FS` and its `/Contents`,
//! §7.5.6's "leaving its original contents intact" as the prefix property and its "marked as
//! deleted by means of their cross-reference entries" as a freed number answering `null`. What is
//! read back is read by this tree's own reader (`pdf_model::attachment`), which is what the
//! writer mirrors and what every host lists with.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]
#![expect(
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture's object numbers are counted from a slice of six"
)]

use std::fmt::Write as _;

use pdf_model::attachment::filing::Payload;
use pdf_model::view::{AttachRefusal, Detached, Filing, FilingHome, ViewState};
use pdf_syntax::{Document, Object, ObjectId};

/// A file built from its objects, numbered from 1, with `/Root 1 0 R`.
fn document(objects: &[&str]) -> Document {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index + 1);
    }
    let xref_at = out.len();
    let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
        objects.len() + 1
    );
    Document::open(out.into_bytes()).expect("a valid file")
}

/// One page, and one file already in §7.7.4's tree — object 5 the specification, 6 the stream.
fn with_one_embedded_file() -> Document {
    document(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 4 0 R >> >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] >>",
        "<< /Names [(old.txt) 5 0 R] >>",
        "<< /Type /Filespec /F (old.txt) /UF (old.txt) /EF << /F 6 0 R >> >>",
        "<< /Type /EmbeddedFile /Length 3 /Params << /Size 3 >> >>\nstream\nold\nendstream",
    ])
}

/// The one page's object, which is what a page home is filed against.
fn page_of(doc: &Document) -> ObjectId {
    pdf_model::Pages::new(doc)
        .get(0)
        .and_then(|page| page.id)
        .expect("the page has a number")
}

fn filing(name: &str, bytes: &[u8], home: FilingHome) -> Filing {
    Filing {
        bytes: Payload::new(bytes.to_vec()),
        name: name.to_owned(),
        description: Some(format!("about {name}")),
        media_type: Some("text/plain".to_owned()),
        home,
    }
}

/// §7.7.4: a file attached to the document is in the list at once, and in the tree after a
/// save — read back by the same reader, bytes and Table 45's checksum agreeing, with the
/// producer's bytes byte-for-byte a prefix of what was written (§7.5.6).
#[test]
fn a_file_attached_to_the_document_is_listed_now_and_in_the_tree_after_a_save() {
    let doc = with_one_embedded_file();
    let mut view = ViewState::of(&doc);
    view.attach(&doc, filing("new.txt", b"fresh", FilingHome::Document))
        .expect("a free name");

    let listed = view.attachments(&doc);
    assert_eq!(
        listed
            .iter()
            .map(|file| file.name.as_str())
            .collect::<Vec<_>>(),
        ["old.txt", "new.txt"],
        "the document's own entry and then the one attached"
    );
    let new = &listed[1];
    assert_eq!(new.size, Some(5));
    assert_eq!(new.media_type.as_deref(), Some("text/plain"));
    assert_eq!(new.description.as_deref(), Some("about new.txt"));
    assert_eq!(
        doc.decoded_stream_data(&new.stream).as_deref(),
        Some(&b"fresh"[..]),
        "the stream the list carries is the one an extraction decodes"
    );
    assert_eq!(new.checksum_matches(b"fresh"), Some(true));

    let written = view.save(&doc).expect("the fixture can be updated");
    assert_eq!(written.still_reached, [] as [(String, String); 0]);
    assert!(
        written
            .bytes
            .starts_with(doc.bytes().whole().expect("the fixture is held in memory")),
        "§7.5.6: the original contents are intact under the update"
    );
    let reopened = Document::open(written.bytes).expect("what was written is a PDF");
    let files = pdf_model::attachment::attachments(&reopened);
    assert_eq!(
        files
            .iter()
            .map(|file| file.name.as_str())
            .collect::<Vec<_>>(),
        ["new.txt", "old.txt"],
        "§7.9.6: the tree's keys in lexical order"
    );
    let new = &files[0];
    assert_eq!(new.file_name.as_deref(), Some("new.txt"), "Table 43's /UF");
    assert_eq!(new.size, Some(5), "Table 45's /Size");
    assert_eq!(
        reopened.decoded_stream_data(&new.stream).as_deref(),
        Some(&b"fresh"[..])
    );
    assert_eq!(
        new.checksum_matches(b"fresh"),
        Some(true),
        "Table 45's /CheckSum"
    );
    assert_eq!(
        reopened.decoded_stream_data(&files[1].stream).as_deref(),
        Some(&b"old"[..]),
        "the entry that was there is still reachable through the rewritten tree"
    );
}

/// §12.5.6.15: a file attached to a page is an annotation among the additions at once — so the
/// page draws its icon before any save — and not in the document-wide list; after a save the
/// page's `/Annots` reaches it and `of_annotation` reads the file with the annotation's own
/// `/Contents` as its description.
#[test]
fn a_file_attached_to_a_page_is_an_annotation_now_and_on_the_page_after_a_save() {
    let doc = with_one_embedded_file();
    let page = page_of(&doc);
    let mut view = ViewState::of(&doc);
    view.attach(
        &doc,
        filing(
            "figures.csv",
            b"1,2,3",
            FilingHome::Page {
                page,
                rect: [40.0, 40.0, 60.0, 60.0],
            },
        ),
    )
    .expect("a free name");

    let added: Vec<_> = view.added_on(Some(page)).collect();
    let [annotation] = added.as_slice() else {
        panic!("one annotation added: {added:?}");
    };
    assert_eq!(
        annotation
            .dict
            .get("Subtype")
            .and_then(Object::as_name)
            .map(pdf_syntax::Name::as_bytes),
        Some(&b"FileAttachment"[..])
    );
    assert_eq!(
        annotation
            .dict
            .get("Name")
            .and_then(Object::as_name)
            .map(pdf_syntax::Name::as_bytes),
        Some(&b"PushPin"[..]),
        "Table 187's default, always written"
    );
    assert_eq!(
        view.attachments(&doc)
            .iter()
            .map(|file| file.name.as_str())
            .collect::<Vec<_>>(),
        ["old.txt"],
        "the list is the tree's home, and a page's file is on the page"
    );

    let written = view.save(&doc).expect("the fixture can be updated");
    let reopened = Document::open(written.bytes).expect("a PDF");
    let page = pdf_model::Pages::new(&reopened).get(0).expect("the page");
    let annotations = pdf_model::retrieval::annotations(&reopened, &page);
    let file = annotations
        .iter()
        .find_map(|annotation| pdf_model::attachment::of_annotation(&reopened, annotation))
        .expect("the page's annotation names an embedded file");
    assert_eq!(file.name, "figures.csv");
    assert_eq!(
        file.description.as_deref(),
        Some("about figures.csv"),
        "§12.5.6.15: the annotation's /Contents is the description"
    );
    assert_eq!(
        reopened.decoded_stream_data(&file.stream).as_deref(),
        Some(&b"1,2,3"[..])
    );
    assert!(
        pdf_model::attachment::attachments(&reopened)
            .iter()
            .all(|file| file.name == "old.txt"),
        "nothing was filed in the tree"
    );
}

/// §7.5.6: a detached entry of the document's own tree leaves the list at once and the tree at
/// the save, and what it alone reached is "marked as deleted by means of their cross-reference
/// entries" — the numbers answer `null` to the reader while the bytes stay under the update.
#[test]
fn a_detached_entry_leaves_the_tree_and_its_objects_are_marked_free() {
    let doc = with_one_embedded_file();
    let mut view = ViewState::of(&doc);
    assert_eq!(view.detach(&doc, "old.txt"), Detached::Unfiled);
    assert!(view.attachments(&doc).is_empty());
    assert_eq!(
        view.detach(&doc, "old.txt"),
        Detached::Nothing,
        "detached once is detached"
    );
    assert_eq!(view.detached().collect::<Vec<_>>(), ["old.txt"]);

    let written = view.save(&doc).expect("the fixture can be updated");
    assert!(
        written
            .bytes
            .starts_with(doc.bytes().whole().expect("the fixture is held in memory"))
    );
    let reopened = Document::open(written.bytes).expect("a PDF");
    assert!(pdf_model::attachment::attachments(&reopened).is_empty());
    for number in [5, 6] {
        assert!(
            matches!(reopened.get(ObjectId::new(number, 0)), Object::Null),
            "object {number} is marked free"
        );
    }
    assert!(
        matches!(reopened.get(ObjectId::new(4, 0)), Object::Dictionary(_)),
        "the old root's number carries the rewritten tree, so it is replaced and not freed"
    );
}

/// §7.11.4.1: a stream another home still reaches is not deleted by the tree letting go of it.
/// The entry leaves the tree, the objects stay in use, and `Written::still_reached` names the home.
#[test]
fn a_detached_entry_another_home_reaches_is_kept_in_use_and_said() {
    let doc = document(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 4 0 R >> /AF [5 0 R] >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] >>",
        "<< /Names [(source.xml) 5 0 R] >>",
        "<< /Type /Filespec /F (source.xml) /AFRelationship /Source /EF << /F 6 0 R >> >>",
        "<< /Type /EmbeddedFile /Length 3 >>\nstream\nxml\nendstream",
    ]);
    let mut view = ViewState::of(&doc);
    assert_eq!(view.detach(&doc, "source.xml"), Detached::Unfiled);
    let written = view.save(&doc).expect("the fixture can be updated");
    assert_eq!(
        written.still_reached,
        vec![("source.xml".to_owned(), "the catalog's /AF".to_owned())]
    );
    let reopened = Document::open(written.bytes).expect("a PDF");
    assert!(
        matches!(reopened.get(ObjectId::new(6, 0)), Object::Stream(_)),
        "the stream is still in use"
    );
    let files = pdf_model::attachment::attachments(&reopened);
    assert_eq!(
        files.len(),
        1,
        "the catalog's /AF still lists it, under its own name: {files:?}"
    );
    assert_eq!(
        files[0].relationship,
        pdf_model::attachment::Relationship::Source
    );
}

/// §7.9.6: one namespace, no overlap — with the document's tree, with this session, and across
/// both homes; and a name nothing files detaches nothing.
#[test]
fn a_name_is_filed_once_across_both_homes_and_an_unknown_name_detaches_nothing() {
    let doc = with_one_embedded_file();
    let page = page_of(&doc);
    let mut view = ViewState::of(&doc);
    assert_eq!(
        view.attach(&doc, filing("old.txt", b"x", FilingHome::Document)),
        Err(AttachRefusal::NameTaken),
        "the tree already files it"
    );
    view.attach(
        &doc,
        filing(
            "notes.txt",
            b"x",
            FilingHome::Page {
                page,
                rect: [0.0, 0.0, 20.0, 20.0],
            },
        ),
    )
    .expect("a free name");
    assert_eq!(
        view.attach(&doc, filing("notes.txt", b"y", FilingHome::Document)),
        Err(AttachRefusal::NameTaken),
        "a page's file and the tree's share the namespace"
    );
    assert_eq!(view.detach(&doc, "nowhere.txt"), Detached::Nothing);
    // A detached document entry frees its name for this session.
    assert_eq!(view.detach(&doc, "old.txt"), Detached::Unfiled);
    view.attach(&doc, filing("old.txt", b"again", FilingHome::Document))
        .expect("the name was released by the detach");
    let written = view.save(&doc).expect("the fixture can be updated");
    let reopened = Document::open(written.bytes).expect("a PDF");
    let files = pdf_model::attachment::attachments(&reopened);
    assert_eq!(files.len(), 1);
    assert_eq!(
        reopened.decoded_stream_data(&files[0].stream).as_deref(),
        Some(&b"again"[..]),
        "the tree's old.txt is the new one"
    );
}

/// A number handed out is never handed out again in one sitting: a file detached again does not
/// give its numbers to the next annotation, which the log names by number.
#[test]
fn object_numbers_are_never_reused_while_anything_allocated_is_held() {
    let doc = with_one_embedded_file();
    let page = page_of(&doc);
    let mut view = ViewState::of(&doc);
    view.attach(
        &doc,
        filing(
            "a.txt",
            b"a",
            FilingHome::Page {
                page,
                rect: [0.0, 0.0, 20.0, 20.0],
            },
        ),
    )
    .expect("a free name");
    let first_annotation = view.attached()[0].annotation.expect("a page home has one");
    let note = view
        .add_free_text(&doc, page, [10.0, 10.0, 90.0, 40.0], "", [0.0, 0.0, 0.0])
        .expect("a free text annotation");
    assert_eq!(view.detach(&doc, "a.txt"), Detached::Filed);
    assert!(
        view.added_on(Some(page)).all(|added| added.id == note),
        "the file's annotation went with it"
    );
    view.attach(&doc, filing("c.txt", b"c", FilingHome::Document))
        .expect("a free name");
    let again = &view.attached()[0];
    assert!(
        again.stream.number > note.number && again.specification.number > note.number,
        "fresh numbers past the note's ({}): {again:?}",
        note.number
    );
    assert_ne!(again.stream, first_annotation);
    assert_ne!(again.specification, first_annotation);

    // And the whole state cleared starts the numbering again, which a replay depends on.
    view.clear_all_additions();
    view.clear_all_free_text();
    view.clear_all_attachments();
    view.attach(&doc, filing("d.txt", b"d", FilingHome::Document))
        .expect("a free name");
    assert_eq!(
        view.attached()[0].stream.number,
        7,
        "the first number past the fixture's six objects"
    );
}

/// ADR 9894: a tree with more in it than this program reads is not written back short. The keys
/// pass `pdf_syntax::tree::MAX_TREE_KEY_BYTES` — 1 025 of them naming one 64 KiB string — so a
/// save after an edit would hold the files before the bound and no other; both edits of the tree
/// are refused, and a file put on a page, which leaves the tree as it is, is taken.
#[test]
fn a_tree_read_short_is_neither_added_to_nor_taken_from() {
    let names = "5 0 R 6 0 R ".repeat(1025);
    let key = "k".repeat(1 << 16);
    let doc = document(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 4 0 R >> >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] >>",
        &format!("<< /Names [(old.txt) 6 0 R {names}] >>"),
        &format!("({key})"),
        "<< /Type /Filespec /F (old.txt) /UF (old.txt) /EF << /F 7 0 R >> >>",
        "<< /Type /EmbeddedFile /Length 3 /Params << /Size 3 >> >>\nstream\nold\nendstream",
    ]);
    let mut view = ViewState::of(&doc);
    let refused = view.attach(&doc, filing("new.txt", b"new", FilingHome::Document));
    assert!(
        matches!(refused, Err(AttachRefusal::TreeCut(_))),
        "{refused:?}"
    );
    let detached = view.detach(&doc, "old.txt");
    assert!(matches!(detached, Detached::TreeCut(_)), "{detached:?}");
    assert!(view.attached().is_empty() && view.detached().next().is_none());

    let page = page_of(&doc);
    let rect = [0.0, 0.0, 20.0, 20.0];
    view.attach(
        &doc,
        filing("new.txt", b"new", FilingHome::Page { page, rect }),
    )
    .expect("a page's file does not touch the tree");
    let written = view.save(&doc).expect("the fixture can be updated");
    let reopened = Document::open(written.bytes).expect("a PDF");
    let catalog = reopened.catalog().expect("a catalog");
    let names = reopened.get_key(&catalog, "Names");
    assert_eq!(
        names.as_dict().and_then(|names| names.get("EmbeddedFiles")),
        Some(&Object::Reference(ObjectId {
            number: 4,
            generation: 0
        })),
        "the producer's tree is still the document's"
    );
}

/// One page, a tagged formula and the file `source.xml`, object 5 its specification and 6 its
/// stream: `catalog`, `tree`, `page` and `element` are what each of those states besides.
fn with_a_formula(catalog: &str, tree: &str, page: &str, element: &str) -> Document {
    document(&[
        &format!(
            "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 4 0 R >> \
             /StructTreeRoot 7 0 R {catalog} >>"
        ),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        &format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] {page} >>"),
        &format!("<< /Names [{tree}] >>"),
        "<< /Type /Filespec /F (source.xml) /AFRelationship /Supplement /EF << /F 6 0 R >> >>",
        "<< /Type /EmbeddedFile /Length 3 >>\nstream\nxml\nendstream",
        "<< /Type /StructTreeRoot /K 8 0 R >>",
        &format!("<< /Type /StructElem /S /Formula /P 7 0 R /Pg 3 0 R {element} >>"),
        // Another specification of the same stream.
        "<< /Type /Filespec /F (other.xml) /EF << /F 6 0 R >> >>",
        // Named by nothing: what an earlier save took out of the document and did not mark free.
        "<< /Type /Annot /Subtype /FileAttachment /Rect [0 0 9 9] /FS 5 0 R >>",
    ])
}

/// §14.13.3 to §14.13.9 let a catalog, a page, a structure element, an `XObject`, a document part
/// and an annotation each name a file, and §7.9.6 lets a tree name it under two keys. A file taken out
/// of the tree stays an object as long as any of them does, and the save says which.
#[test]
fn a_file_anything_else_names_stays_and_the_save_says_what_names_it() {
    let xobject = "/Resources << /XObject << /Fm << /Subtype /Form /AF 5 0 R >> >> >>";
    let form = "/Resources << /Properties << /MF << /MCAF [5 0 R] >> >> >>";
    let one = "(source.xml) 5 0 R";
    for (catalog, tree, page, element, named) in [
        ("/AF [5 0 R]", one, "", "", "the catalog's /AF"),
        ("", one, "/AF [5 0 R]", "", "page 1's /AF"),
        (
            "",
            one,
            "",
            "/AF [5 0 R]",
            "a Formula element's /AF on page 1",
        ),
        (
            "",
            one,
            "",
            "/AF 5 0 R",
            "a Formula element's /AF on page 1",
        ),
        (
            "",
            one,
            "",
            "/AF [9 0 R]",
            "a Formula element's /AF on page 1",
        ),
        ("", one, xobject, "", "a form XObject's /AF"),
        ("", one, form, "", "page 1's /MCAF"),
        (
            "",
            one,
            "/Annots [<< /Type /Annot /Subtype /FileAttachment /Rect [0 0 9 9] /FS 5 0 R >>]",
            "",
            "page 1's annotation",
        ),
        (
            "/DPartRoot << /Type /DPartRoot /DPartRootNode << /Type /DPart /AF [5 0 R] >> >>",
            one,
            "",
            "",
            "a document part's /AF",
        ),
        (
            "",
            "(copy.xml) 5 0 R (source.xml) 5 0 R",
            "",
            "",
            "the name \"copy.xml\" in the same tree",
        ),
        // A dictionary written in the tree itself, of the same stream.
        (
            "",
            "(copy.xml) << /F (copy.xml) /EF << /F 6 0 R >> >> (source.xml) 5 0 R",
            "",
            "",
            "the name \"copy.xml\" in the same tree",
        ),
    ] {
        let doc = with_a_formula(catalog, tree, page, element);
        let mut view = ViewState::of(&doc);
        assert_eq!(view.detach(&doc, "source.xml"), Detached::Unfiled);
        let written = view.save(&doc).expect("the fixture can be updated");
        assert_eq!(
            written.still_reached,
            [("source.xml".to_owned(), named.to_owned())]
        );
        let reopened = Document::open(written.bytes).expect("a PDF");
        assert!(
            matches!(reopened.get(ObjectId::new(6, 0)), Object::Stream(_)),
            "{named}: the file is still there"
        );
        assert_eq!(
            pdf_model::attachment::named(&reopened, b"source.xml").map(|file| file.name),
            None,
            "{named}"
        );
        if tree != one {
            let copy = pdf_model::attachment::named(&reopened, b"copy.xml").expect("the other key");
            let bytes = reopened.decoded_stream_data(&copy.stream);
            assert_eq!(bytes.as_deref(), Some(&b"xml"[..]));
        }
    }
}

/// What nothing in the document leads to names nothing: a file only such an object names goes, and so
/// does the one of two specifications no other object names.
#[test]
fn a_file_only_an_object_nothing_leads_to_names_is_marked_free() {
    let doc = with_a_formula("", "(source.xml) 5 0 R", "", "");
    let mut view = ViewState::of(&doc);
    assert_eq!(view.detach(&doc, "source.xml"), Detached::Unfiled);
    let written = view.save(&doc).expect("the fixture can be updated");
    assert!(written.still_reached.is_empty(), "{written:?}");
    let reopened = Document::open(written.bytes).expect("a PDF");
    for number in [5, 6] {
        assert_eq!(reopened.get(ObjectId::new(number, 0)), Object::Null);
    }

    let doc = with_a_formula("", "(source.xml) 5 0 R", "", "/AF [9 0 R]");
    let mut view = ViewState::of(&doc);
    assert_eq!(view.detach(&doc, "source.xml"), Detached::Unfiled);
    let written = view.save(&doc).expect("the fixture can be updated");
    let reopened = Document::open(written.bytes).expect("a PDF");
    assert_eq!(reopened.get(ObjectId::new(5, 0)), Object::Null);
}

/// The two edits of one save are asked about together: a file whose other holder the person deleted
/// as well is held by nothing.
#[test]
fn a_file_goes_with_the_annotation_that_also_named_it() {
    let doc = with_a_formula("", "(source.xml) 5 0 R", "/Annots [10 0 R]", "");
    let mut view = ViewState::of(&doc);
    assert_eq!(view.detach(&doc, "source.xml"), Detached::Unfiled);
    view.remove_annotation(&doc, ObjectId::new(10, 0))
        .expect("the page's own annotation");
    let written = view.save(&doc).expect("the fixture can be updated");
    assert!(written.still_reached.is_empty(), "{written:?}");
    let reopened = Document::open(written.bytes).expect("a PDF");
    for number in [5, 6, 10] {
        assert_eq!(reopened.get(ObjectId::new(number, 0)), Object::Null);
    }
}

/// A file the catalog's `/AF` names beside the tree is still in the document when the tree has let go
/// of it, and the list says so before the save as it does after.
#[test]
fn the_list_shows_a_file_the_catalog_still_names() {
    let doc = with_a_formula("/AF [5 0 R]", "(source.xml) 5 0 R", "", "");
    let mut view = ViewState::of(&doc);
    assert_eq!(view.attachments(&doc).len(), 1);
    assert_eq!(view.detach(&doc, "source.xml"), Detached::Unfiled);
    let names = |files: Vec<pdf_model::attachment::Attachment>| {
        files.into_iter().map(|file| file.name).collect::<Vec<_>>()
    };
    let before = names(view.attachments(&doc));
    let written = view.save(&doc).expect("the fixture can be updated");
    let reopened = Document::open(written.bytes).expect("a PDF");
    assert_eq!(before, names(pdf_model::attachment::attachments(&reopened)));
    assert_eq!(before, ["source.xml"]);
}

/// The name of a file as the list shows it is a text string, which §7.9.2.2 lets a producer write in
/// `PDFDocEncoding` or UTF-16BE; whichever it is, the file is found, refused a second time and
/// taken out, and the file in the document stated by the bytes the tree has.
#[test]
fn a_file_is_found_by_its_name_however_the_tree_encodes_it() {
    let utf_16 = "<FEFF006F006C0064002E007400780074>";
    let doc = document(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 4 0 R >> >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] >>",
        &format!("<< /Names [{utf_16} 5 0 R] >>"),
        "<< /Type /Filespec /F (old.txt) /UF (old.txt) /EF << /F 6 0 R >> >>",
        "<< /Type /EmbeddedFile /Length 3 >>\nstream\nold\nendstream",
    ]);
    let mut view = ViewState::of(&doc);
    assert_eq!(view.attachments(&doc)[0].name, "old.txt");
    assert!(view.attachment_named(&doc, "old.txt"));
    assert_eq!(
        view.attach(&doc, filing("old.txt", b"x", FilingHome::Document)),
        Err(AttachRefusal::NameTaken)
    );
    assert_eq!(view.detach(&doc, "old.txt"), Detached::Unfiled);
    assert_eq!(view.detached().collect::<Vec<_>>(), ["old.txt"]);
    assert!(view.attachments(&doc).is_empty());
    assert!(!view.attachment_named(&doc, "old.txt"));
    assert_eq!(view.detach(&doc, "old.txt"), Detached::Nothing);
    view.attach(&doc, filing("old.txt", b"again", FilingHome::Document))
        .expect("the name was released");
    let written = view.save(&doc).expect("the fixture can be updated");
    let reopened = Document::open(written.bytes).expect("a PDF");
    let files = pdf_model::attachment::attachments(&reopened);
    assert_eq!(files.len(), 1, "{files:?}");
    assert_eq!(files[0].checksum_matches(b"again"), Some(true));
}

/// Two entries of one name, whether under one key — which §7.9.6 forbids a tree and a damaged file
/// may state — or under two keys that read alike: they are two files in the list, one removal takes
/// the first out, and the other stays in the list and in the file until it is taken out as well.
#[test]
fn of_two_files_under_one_name_one_removal_takes_one() {
    for second in ["(a.txt)", "<FEFF0061002E007400780074>"] {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 4 0 R >> >>",
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] >>",
            &format!("<< /Names [(a.txt) 5 0 R {second} 7 0 R] >>"),
            "<< /Type /Filespec /F (a.txt) /EF << /F 6 0 R >> >>",
            "<< /Type /EmbeddedFile /Length 3 >>\nstream\none\nendstream",
            "<< /Type /Filespec /F (a.txt) /EF << /F 8 0 R >> >>",
            "<< /Type /EmbeddedFile /Length 3 >>\nstream\ntwo\nendstream",
        ]);
        let left = |document: &Document, files: Vec<pdf_model::attachment::Attachment>| {
            files
                .iter()
                .map(|file| document.decoded_stream_data(&file.stream).expect("decodes"))
                .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                .collect::<Vec<_>>()
        };
        let mut view = ViewState::of(&doc);
        assert_eq!(left(&doc, view.attachments(&doc)), ["one", "two"]);

        assert_eq!(view.detach(&doc, "a.txt"), Detached::Unfiled);
        assert_eq!(left(&doc, view.attachments(&doc)), ["two"], "{second}");
        assert!(view.attachment_named(&doc, "a.txt"));
        let written = view.save(&doc).expect("one entry is taken out");
        let reopened = Document::open(written.bytes).expect("a PDF");
        let files = pdf_model::attachment::attachments(&reopened);
        assert_eq!(left(&reopened, files), ["two"], "{second}");
        assert_eq!(reopened.get(ObjectId::new(5, 0)), Object::Null);

        assert_eq!(view.detach(&doc, "a.txt"), Detached::Unfiled);
        assert!(view.attachments(&doc).is_empty());
        assert_eq!(view.detach(&doc, "a.txt"), Detached::Nothing);
        let written = view.save(&doc).expect("both entries are taken out");
        let reopened = Document::open(written.bytes).expect("a PDF");
        assert!(pdf_model::attachment::attachments(&reopened).is_empty());
    }
}
