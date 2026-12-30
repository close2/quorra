//! `Command::Save` into a file keyed on no `/ID` offers a whole copy, and `Command::SaveFreshCopy`
//! writes it under the document's own handler or at revision 6 (ADRs 4172, 4219 and 4331); and so
//! into a file whose cross-reference table was rebuilt (`doc/questions/A2805`, ADR 10241).
//!
//! The fixture is `tools/conformance/test-support/keyed_on_no_id.rs`'s: a revision 2 standard
//! security handler whose trailer states no `/ID`, so §7.6.4.3.2 Algorithm 2 step (e) hashed an
//! empty first identifier.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "the helpers every test here shares stop the test where the fixture is not what it states"
)]

use std::fmt::Write as _;

use pdf_syntax::{Document, Limits, Object};
use viewer_core::{
    Command, CopyProtection, DocumentId, Edit, Event, HandlerCipher, Secret, Viewer,
};

#[path = "../../../tools/conformance/test-support/keyed_on_no_id.rs"]
mod keyed_on_no_id;

const DOCUMENT: DocumentId = DocumentId(1);

/// The fixture opened, a free-text annotation dragged onto it, and `Command::Save` refused with
/// the copy offered: the window's state at the moment the save-a-copy question is put up.
fn refused_with_an_edit() -> Viewer {
    // ADR 4331: the offer names the cipher the carried copy keeps, read from the document's own
    // handler — revision 2's Algorithm 1 with RC4 under Algorithm 2's 40-bit key.
    refused_with_an_edit_to(
        keyed_on_no_id::document(),
        "Algorithm 2",
        Some(HandlerCipher::Rc4 { key_bits: 40 }),
    )
}

/// [`refused_with_an_edit`] of any file: `because` is in the refusal, and `cipher` is the offer's.
fn refused_with_an_edit_to(bytes: Vec<u8>, because: &str, cipher: Option<HandlerCipher>) -> Viewer {
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    annotate(&mut viewer, (300.0, 300.0));
    offered_a_copy(&mut viewer, because, cipher);
    viewer
}

/// Drags a free-text annotation onto page one from `from`.
fn annotate(viewer: &mut Viewer, from: (f32, f32)) {
    let edited: Vec<Event> = viewer
        .handle(Command::Edit(Edit::FreeText {
            from,
            to: (from.0 + 200.0, from.1 + 100.0),
            colour: [0.0, 0.0, 0.0],
        }))
        .collect();
    assert!(
        edited
            .iter()
            .any(|event| matches!(event, Event::Dirty { dirty: true, .. })),
        "the drag added an annotation: {edited:?}"
    );
}

/// `Command::Save`, answered with the offer and with no byte handed over.
fn offered_a_copy(viewer: &mut Viewer, because: &str, cipher: Option<HandlerCipher>) {
    let refused: Vec<Event> = viewer.handle(Command::Save).collect();
    assert!(
        refused.iter().any(|event| matches!(
            event,
            Event::FreshCopyOffered { document, refusal, carried }
                if *document == DOCUMENT && refusal.contains(because) && *carried == cipher
        )),
        "the refused update offers the copy: {refused:?}"
    );
    assert!(
        !refused.iter().any(|event| matches!(
            event,
            Event::Saved { .. }
                | Event::Appended { .. }
                | Event::FreshCopy { .. }
                | Event::Dirty { .. }
        )),
        "nothing was written and the mark stands: {refused:?}"
    );
}

/// `bytes` with the keyword of its cross-reference table spelled wrong, so that §7.5.4's table is
/// not there to read and its objects are found by searching.
fn without_its_table(mut bytes: Vec<u8>) -> Vec<u8> {
    let keyword = bytes
        .windows(6)
        .rposition(|window| window == b"\nxref\n")
        .expect("a table");
    for (at, wrong) in bytes.iter_mut().skip(keyword).zip(b"\nxerf\n") {
        *at = *wrong;
    }
    let read = Document::open(bytes.clone()).expect("it opens by searching");
    assert!(read.xref().recovered_by_scan(), "the table is rebuilt");
    bytes
}

/// A one-page file whose page draws `(a producer's words)`.
fn plain() -> Vec<u8> {
    let content = "BT /F1 12 Tf 72 700 Td (a producer's words) Tj ET";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources \
         << /Font << /F1 5 0 R >> >> >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(&objects) {
        offsets.push(out.len());
        writeln!(out, "{number} 0 obj\n{object}\nendobj").expect("a string takes it");
    }
    let table = out.len();
    out.push_str("xref\n0 6\n0000000000 65535 f \n");
    for offset in offsets {
        writeln!(out, "{offset:010} 00000 n ").expect("a string takes it");
    }
    writeln!(
        out,
        "trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{table}\n%%EOF"
    )
    .expect("a string takes it");
    out.into_bytes()
}

/// [`plain`] encrypted at revision 6 under a user and an owner password, with an `/ID`.
fn encrypted() -> Vec<u8> {
    use pdf_syntax::serialize::{Assembly, Form, Options};
    let source = Document::open(plain()).expect("it opens");
    let mut assembly = Assembly::new(vec![&source]);
    let id = |number| pdf_syntax::object::ObjectId {
        number,
        generation: 0,
    };
    let root = assembly.copy(0, id(1)).expect("it copies");
    for number in 2..=5 {
        assembly.copy(0, id(number)).expect("it copies");
    }
    assembly.set_root(root);
    let mut protection = pdf_syntax::Protection::owner_only("keeper");
    protection.user_password = "";
    let mut out = Vec::new();
    pdf_syntax::serialize_encrypted(
        &assembly,
        pdf_syntax::Version { major: 2, minor: 0 },
        Options::new(Form::Table),
        &protection,
        &mut pdf_syntax::SystemEntropy,
        &mut out,
    )
    .expect("it is encrypted");
    out
}

/// The words the refusal of a rebuilt table's update is offered with.
const REBUILT: &str = "found by searching the file";

/// The copy's bytes, from the `Event::FreshCopy` a `Command::SaveFreshCopy` answers with.
fn copied(viewer: &mut Viewer, protection: CopyProtection) -> Vec<u8> {
    let copied: Vec<Event> = viewer
        .handle(Command::SaveFreshCopy {
            document: DOCUMENT,
            protection,
        })
        .collect();
    copied
        .iter()
        .find_map(|event| match event {
            Event::FreshCopy {
                document, bytes, ..
            } if *document == DOCUMENT => Some(bytes.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the copy is handed over: {copied:?}"))
}

/// The subtype of the first annotation on the copy's page: the edit, where the copy holds it.
fn first_annotation(copy: &Document) -> Vec<u8> {
    annotations(copy).into_iter().next().expect("an annotation")
}

/// The subtype of every annotation on the copy's page.
fn annotations(copy: &Document) -> Vec<Vec<u8>> {
    let page = first_page(copy);
    let annotations = copy.get_key(page.as_dict().expect("a page"), "Annots");
    annotations
        .as_array()
        .expect("the page carries the edit")
        .iter()
        .map(|item| {
            let annotation = copy.resolve(item);
            copy.get_key(annotation.as_dict().expect("an annotation"), "Subtype")
                .as_name()
                .map(|name| name.as_bytes().to_vec())
                .expect("a subtype")
        })
        .collect()
}

/// The first page of a document whose page tree is one level deep.
fn first_page(copy: &Document) -> Object {
    let catalog = copy.catalog().expect("a catalogue");
    let pages = copy.get_key(&catalog, "Pages");
    let kids = copy.get_key(pages.as_dict().expect("a page tree"), "Kids");
    copy.resolve(kids.as_array().and_then(<[Object]>::first).expect("a page"))
}

/// The page's content stream, decoded.
fn content(copy: &Document) -> Vec<u8> {
    let page = first_page(copy);
    let stream = copy.get_key(page.as_dict().expect("a page"), "Contents");
    copy.decoded_stream_data(stream.as_stream().expect("a stream"))
        .expect("it decodes")
        .to_vec()
}

#[test]
fn a_refused_save_offers_a_copy_and_the_copy_is_written_with_the_edit() {
    let mut viewer = refused_with_an_edit();
    let bytes = copied(&mut viewer, CopyProtection::Carried);
    let copy = Document::open_with_password(bytes, Limits::DEFAULT, "")
        .expect("the copy opens with the password the document opened with");
    assert_eq!(first_annotation(&copy), b"FreeText");
}

/// ADR 4331, the owner's `doc/questions/A1635`: the same question's other answer writes the copy
/// at §7.6.4's revision 6 under the two passwords typed for it. §7.6.4.3.3's Algorithm 2.A
/// retrieves the key from each, and the empty password the document opened with opens nothing.
#[test]
fn a_copy_asked_for_at_revision_6_opens_with_each_typed_password_and_no_other() {
    let mut viewer = refused_with_an_edit();
    let bytes = copied(
        &mut viewer,
        CopyProtection::Revision6 {
            user_password: Secret::from("reader".to_owned()),
            owner_password: Secret::from("keeper".to_owned()),
        },
    );
    for password in ["reader", "keeper"] {
        let copy = Document::open_with_password(bytes.clone(), Limits::DEFAULT, password)
            .unwrap_or_else(|error| panic!("the copy opens with {password}: {error}"));
        assert_eq!(first_annotation(&copy), b"FreeText");
        assert_eq!(copy.handler_cipher(), Some(HandlerCipher::Aes256));
        let handler = copy.get_key(copy.trailer(), "Encrypt");
        let handler = handler.as_dict().expect("the copy is encrypted");
        assert_eq!(copy.get_key(handler, "R").as_integer(), Some(6));
    }
    for wrong in ["", "reader!"] {
        assert!(
            Document::open_with_password(bytes.clone(), Limits::DEFAULT, wrong).is_err(),
            "{wrong:?} opens nothing"
        );
    }
}

/// Review 2470's V05 (ADR 8417): the reader turned to another document before answering, and the
/// copy is still made of the document the offer named — never of the one in front by then.
#[test]
fn the_copy_is_of_the_document_the_offer_named() {
    const OTHER: DocumentId = DocumentId(2);
    let mut viewer = refused_with_an_edit();
    viewer
        .handle(Command::Open {
            id: OTHER,
            bytes: keyed_on_no_id::document().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer.handle(Command::Focus(OTHER)).for_each(drop);
    let copied: Vec<Event> = viewer
        .handle(Command::SaveFreshCopy {
            document: DOCUMENT,
            protection: CopyProtection::Carried,
        })
        .collect();
    assert!(
        copied.iter().any(
            |event| matches!(event, Event::FreshCopy { document, .. } if *document == DOCUMENT)
        ),
        "the offered document is copied: {copied:?}"
    );
    assert!(
        !copied.iter().any(|event| matches!(
            event,
            Event::FreshCopy { document, .. } | Event::Saved { document, .. } if *document == OTHER
        )),
        "the document in front is not: {copied:?}"
    );
}

/// Review 2470's V01 (ADR 8415): the bytes handed over leave the unsaved mark on, because the host
/// may still fail to write them; the mark comes off at `Command::Written`, the host's word that
/// they are on disk.
#[test]
fn the_unsaved_mark_comes_off_when_the_host_says_the_bytes_are_written() {
    let mut viewer = refused_with_an_edit();
    let handed: Vec<Event> = viewer
        .handle(Command::SaveFreshCopy {
            document: DOCUMENT,
            protection: CopyProtection::Carried,
        })
        .collect();
    assert!(
        handed
            .iter()
            .any(|event| matches!(event, Event::FreshCopy { .. })),
        "{handed:?}"
    );
    assert!(
        !handed
            .iter()
            .any(|event| matches!(event, Event::Dirty { .. })),
        "handed over is not written: {handed:?}"
    );
    let word = || Command::Written {
        document: DOCUMENT,
        save: handed
            .iter()
            .find_map(Event::save)
            .expect("the copy is numbered"),
    };
    let written: Vec<Event> = viewer.handle(word()).collect();
    assert!(
        written.iter().any(|event| matches!(
            event,
            Event::Dirty { document, dirty: false } if *document == DOCUMENT
        )),
        "{written:?}"
    );
    let again: Vec<Event> = viewer.handle(word()).collect();
    assert!(again.is_empty(), "a second word changes nothing: {again:?}");
}

/// `doc/questions/A2805`: a file whose table was rebuilt is offered a copy, which states a sound
/// table of its own (§7.5.4), a file identifier (Table 15), the page as its producer wrote it and
/// the change; the words of the offer say what a copy of such a file holds.
#[test]
fn a_rebuilt_table_is_offered_a_copy_with_a_sound_one() {
    let mut viewer = refused_with_an_edit_to(without_its_table(plain()), REBUILT, None);
    let bytes = copied(&mut viewer, CopyProtection::Carried);
    let copy = Document::open(bytes).expect("the copy opens");
    assert!(!copy.xref().recovered_by_scan(), "its table is its own");
    assert!(copy.repairs().is_empty(), "{:?}", copy.repairs());
    assert!(!copy.is_encrypted(), "as the document is not");
    assert!(copy.trailer().get("ID").is_some());
    assert_eq!(first_annotation(&copy), b"FreeText");
    let source = Document::open(plain()).expect("it opens");
    assert_eq!(content(&copy), content(&source));
}

/// The document in the window is the file that was opened, whatever copy was written of it: the
/// next save is offered a copy again, and that copy holds both changes.
#[test]
fn a_second_save_after_the_copy_is_offered_a_copy_of_both_changes() {
    let mut viewer = refused_with_an_edit_to(without_its_table(plain()), REBUILT, None);
    let save = viewer
        .handle(Command::SaveFreshCopy {
            document: DOCUMENT,
            protection: CopyProtection::Carried,
        })
        .find_map(|event| event.save())
        .expect("the copy is numbered");
    viewer
        .handle(Command::Written {
            document: DOCUMENT,
            save,
        })
        .for_each(drop);
    annotate(&mut viewer, (100.0, 500.0));
    offered_a_copy(&mut viewer, REBUILT, None);
    let bytes = copied(&mut viewer, CopyProtection::Carried);
    let copy = Document::open(bytes).expect("the copy opens");
    assert_eq!(annotations(&copy), [b"FreeText", b"FreeText"]);
}

/// Encrypted without an identifier and rebuilt: the one copy answers both. It keeps the handler,
/// opens with the password the document opened with, and states the identifier the key is now
/// derived from (ADR 4219).
#[test]
fn a_rebuilt_file_keyed_on_no_identifier_is_copied_under_its_own_handler() {
    let mut viewer = refused_with_an_edit_to(
        without_its_table(keyed_on_no_id::document()),
        REBUILT,
        Some(HandlerCipher::Rc4 { key_bits: 40 }),
    );
    let bytes = copied(&mut viewer, CopyProtection::Carried);
    let copy = Document::open(bytes).expect("the empty password opens it");
    assert!(!copy.xref().recovered_by_scan());
    assert_eq!(
        copy.handler_cipher(),
        Some(HandlerCipher::Rc4 { key_bits: 40 })
    );
    assert!(copy.trailer().get("ID").is_some());
    assert_eq!(first_annotation(&copy), b"FreeText");
}

/// Encrypted and rebuilt: the copy stays encrypted under the document's own handler, and both its
/// passwords open it, the owner's as the owner's (§7.6.4.1).
#[test]
fn a_rebuilt_encrypted_file_is_copied_with_its_encryption() {
    let mut viewer = refused_with_an_edit_to(
        without_its_table(encrypted()),
        REBUILT,
        Some(HandlerCipher::Aes256),
    );
    let bytes = copied(&mut viewer, CopyProtection::Carried);
    let source = Document::open(plain()).expect("it opens");
    for (password, owner) in [("", false), ("keeper", true)] {
        let copy = Document::open_with_password(bytes.clone(), Limits::DEFAULT, password)
            .unwrap_or_else(|error| panic!("{password:?} opens the copy: {error}"));
        assert!(!copy.xref().recovered_by_scan());
        assert_eq!(copy.handler_cipher(), Some(HandlerCipher::Aes256));
        assert_eq!(copy.permissions().expect("encrypted").owner, owner);
        assert_eq!(content(&copy), content(&source));
        assert_eq!(first_annotation(&copy), b"FreeText");
    }
}

/// `objects` with no cross-reference table, so that a reader searches for them.
fn untabled(objects: &[(u32, &str)], root: u32) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    for (number, object) in objects {
        writeln!(out, "{number} 0 obj\n{object}\nendobj").expect("a string takes it");
    }
    writeln!(out, "trailer\n<< /Size 20 /Root {root} 0 R >>\n%%EOF").expect("a string takes it");
    out.into_bytes()
}

/// The catalog names a page tree the file does not hold. A node that is still there states what its
/// two pages leave to it.
fn without_its_page_tree() -> Vec<u8> {
    untabled(
        &[
            (1, "<< /Type /Catalog /Pages 9 0 R /Lang (en) >>"),
            (
                2,
                "<< /Type /Pages /Kids [5 0 R 3 0 R] /Count 2 /MediaBox [0 0 300 400] /Rotate 90 >>",
            ),
            (3, "<< /Type /Page /Parent 2 0 R /Resources << >> >>"),
            (
                5,
                "<< /Type /Page /Parent 2 0 R /Rotate 0 /Resources << >> >>",
            ),
        ],
        1,
    )
}

/// The copy taken after the offer, and every note said while it was made.
fn copied_and_said(viewer: &mut Viewer) -> (Option<Vec<u8>>, Vec<String>) {
    let events: Vec<Event> = viewer
        .handle(Command::SaveFreshCopy {
            document: DOCUMENT,
            protection: CopyProtection::Carried,
        })
        .collect();
    let mut copy = None;
    let mut said = Vec::new();
    for event in events {
        match event {
            Event::FreshCopy { bytes, .. } => copy = Some(bytes),
            Event::Reported { notes, .. } => said.extend(notes),
            _ => {}
        }
    }
    (copy, said)
}

/// ISO 32000-2 §7.7.3.1's tree is how a document's pages are reached, and here the catalog leads to
/// none of them: the window shows the pages it found by their own `/Type /Page`. A copy of that
/// catalog would hold no page and no edit, so it states a page tree over the pages shown, in the
/// order shown, each with what §7.7.3.4 had it take from the node it named. Both the offer and the
/// copy say whose order it is (ADR 10326).
#[test]
fn a_copy_of_a_file_whose_catalog_leads_to_no_page_holds_the_pages_shown_and_the_edit() {
    let source = Document::open(without_its_page_tree()).expect("it opens");
    assert_eq!(
        pdf_model::Pages::new(&source).found_by_scanning(),
        Some(2),
        "the pages are found by searching"
    );
    let mut viewer =
        refused_with_an_edit_to(without_its_page_tree(), "leads to no page (§7.7.3)", None);
    let (copy, said) = copied_and_said(&mut viewer);
    let copy = Document::open(copy.expect("a copy is written")).expect("it opens");
    assert!(
        said.iter()
            .any(|note| note.contains("a new list of the 2 page(s)")),
        "{said:?}"
    );
    let pages = pdf_model::Pages::new(&copy);
    assert_eq!(pages.found_by_scanning(), None, "a tree leads to them");
    let of = |pages: &pdf_model::Pages<'_>| -> Vec<([f32; 4], u16)> {
        pages
            .every()
            .into_iter()
            .map(|page| page.expect("a page"))
            .map(|page| (page.media_box, page.rotate))
            .collect()
    };
    assert_eq!(
        of(&pages),
        [
            ([0.0, 0.0, 300.0, 400.0], 90),
            ([0.0, 0.0, 300.0, 400.0], 0)
        ]
    );
    assert_eq!(of(&pages), of(&pdf_model::Pages::new(&source)));
    assert_eq!(annotations(&copy), [b"FreeText"]);
    let catalog = copy.catalog().expect("a catalog");
    assert_eq!(
        copy.get_key(&catalog, "Lang").as_string(),
        Some(&b"en"[..]),
        "the catalog is the producer's but for its page tree"
    );
}

/// The review's own shape (3348-C01): the page names a node that is gone as well.
#[test]
fn a_copy_of_a_file_that_lost_its_page_tree_node_holds_the_page() {
    let bytes = untabled(
        &[
            (1, "<< /Type /Catalog /Pages 2 0 R >>"),
            (3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>"),
        ],
        1,
    );
    let mut viewer = refused_with_an_edit_to(bytes, REBUILT, None);
    let copy = Document::open(copied(&mut viewer, CopyProtection::Carried)).expect("it opens");
    assert_eq!(annotations(&copy), [b"FreeText"]);
}

/// A `/Root` that names no catalog: the page is copied under a catalog of this program's own,
/// which is said (ADR 10326).
#[test]
fn a_copy_of_a_file_whose_root_is_no_catalog_states_one() {
    let bytes = untabled(
        &[
            (3, "<< /Type /Page /MediaBox [0 0 612 792] >>"),
            (5, "<< /Creator (somebody) >>"),
        ],
        5,
    );
    let mut viewer = refused_with_an_edit_to(bytes, REBUILT, None);
    let (copy, said) = copied_and_said(&mut viewer);
    let copy = Document::open(copy.expect("a copy is written")).expect("it opens");
    assert_eq!(annotations(&copy), [b"FreeText"]);
    assert!(
        said.iter().any(|note| note.contains("§7.7.2")),
        "the catalog is said to be this program's: {said:?}"
    );
}

/// An edit the copy cannot hold: a file attached to a document whose `/Root` is no catalog has no
/// name tree to be listed in. The copy is refused by the file's name, nothing is handed over, and
/// the unsaved mark stays (ADR 10327).
#[test]
fn a_copy_that_would_lack_an_edit_is_refused_by_name_and_the_edits_stay_unsaved() {
    let bytes = untabled(
        &[
            (3, "<< /Type /Page /MediaBox [0 0 612 792] >>"),
            (5, "<< /Creator (somebody) >>"),
        ],
        5,
    );
    let mut viewer = refused_with_an_edit_to(bytes, REBUILT, None);
    let attached: Vec<Event> = viewer
        .handle(Command::Edit(Edit::Attach {
            name: "ledger.txt".to_owned(),
            bytes: b"kept".to_vec().into(),
            mime: None,
            description: None,
            home: viewer_core::AttachHome::Document,
        }))
        .collect();
    offered_a_copy(&mut viewer, REBUILT, None);
    let (copy, said) = copied_and_said(&mut viewer);
    assert!(copy.is_none(), "no copy lacks an edit: {attached:?}");
    assert!(
        said.iter().any(|note| note.contains("ledger.txt")),
        "what it would lack is named: {said:?}"
    );
    // No number of a save says that the refused copy is on disk. Another viewer's save has a number
    // past any the refusal could have used, and before it are all that there are.
    let mut another = refused_with_an_edit();
    let past = another
        .handle(Command::SaveFreshCopy {
            document: DOCUMENT,
            protection: CopyProtection::Carried,
        })
        .find_map(|event| event.save())
        .expect("a good copy has a number");
    let mut clears = |save| {
        viewer
            .handle(Command::Written {
                document: DOCUMENT,
                save,
            })
            .any(|event| matches!(event, Event::Dirty { dirty: false, .. }))
    };
    for number in (1..=past.get()).rev() {
        assert!(
            !clears(viewer_core::SaveNumber::new(number)),
            "the mark stays: {number} of {past:?}"
        );
    }
}

/// A page whose dictionary stops part-way is shown as the entries that could be read, and an
/// annotation added to it needs a page that names it: the page is written as those entries, in a
/// copy (ADR 10326) and in an update (ADR 10328), and that is said.
#[test]
fn an_annotation_on_a_page_read_in_part_is_saved() {
    annotated_in_part("");
}

/// The same where the entries that could be read name the page's `/Annots` as an object of its own:
/// the array is written there and the page is written too, as the report says (3350-C03).
#[test]
fn a_page_read_in_part_is_written_where_its_annotations_are_an_object_of_their_own() {
    let saved = annotated_in_part("/Annots 4 0 R ");
    let page = saved.get(pdf_syntax::ObjectId::new(3, 0));
    let page = page.as_dict().expect("the page reads whole");
    assert_eq!(page.get("Rotate").and_then(Object::as_integer), Some(90));
    let array = page.get("Annots").and_then(Object::as_reference);
    assert_eq!(array.map(|id| id.number), Some(4), "where it was");
}

/// Annotates a page whose dictionary stops part-way after `entries`, in a copy and in an update,
/// and answers the update.
fn annotated_in_part(entries: &str) -> Document {
    let page = format!(
        "<< /Type /Page /MediaBox [0 0 612 792] /Rotate 90 {entries}/Metadata (never closed "
    );
    let page = page.as_str();
    let catalog = "<< /Type /Catalog /Pages 2 0 R >>";
    // Object 4 stands before the page, whose open string runs to the end of the file.
    let array = "[]";
    let mut viewer = refused_with_an_edit_to(
        untabled(&[(1, catalog), (4, array), (3, page)], 1),
        REBUILT,
        None,
    );
    let (copy, said) = copied_and_said(&mut viewer);
    let copy = Document::open(copy.expect("a copy is written")).expect("it opens");
    assert_eq!(annotations(&copy), [b"FreeText"]);
    assert!(
        said.iter()
            .any(|note| note.contains("what could be read of it")),
        "{said:?}"
    );

    let mut file = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in [
        (1, catalog),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        (4, array),
        (3, page),
    ] {
        offsets.push(file.len());
        writeln!(file, "{number} 0 obj\n{object}\nendobj").expect("a string takes it");
    }
    let table = file.len();
    offsets.swap(2, 3);
    file.push_str("xref\n0 5\n0000000000 65535 f \n");
    for offset in offsets {
        writeln!(file, "{offset:010} 00000 n ").expect("a string takes it");
    }
    writeln!(
        file,
        "trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{table}\n%%EOF"
    )
    .expect("a string takes it");
    let source = Document::open(file.clone().into_bytes()).expect("it opens");
    assert!(!source.xref().recovered_by_scan(), "its own table is read");
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: file.into_bytes().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    annotate(&mut viewer, (300.0, 300.0));
    let events: Vec<Event> = viewer.handle(Command::Save).collect();
    let saved = events
        .iter()
        .find_map(|event| match event {
            Event::Saved { bytes, .. } => Some(bytes.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("an update is written: {events:?}"));
    let saved = Document::open(saved).expect("it opens");
    assert_eq!(annotations(&saved), [b"FreeText"]);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Reported { notes, .. }
            if notes.iter().any(|note| note.contains("what could be read of it")))),
        "{events:?}"
    );
    saved
}

/// `objects` and no more: the file is cut before its table and trailer.
fn cut_short(objects: &[(u32, &str)]) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    for (number, object) in objects {
        writeln!(out, "{number} 0 obj\n{object}\nendobj").expect("a string takes it");
    }
    out.into_bytes()
}

/// ISO 32000-2 §7.3.10: a reference to an undefined object "shall be treated as a reference to the
/// null object". A file cut short still names the objects it lost, and the first of them has the
/// number after the last one kept; so what a person adds takes a number past every one named, and
/// each lost object stays lost in the copy (3350-C01, ADR 10334).
///
/// Here the page's `/Annots`, a kid of the page tree and the catalog's `/AcroForm` are all object 4.
#[test]
fn what_is_added_to_a_file_cut_short_takes_no_number_the_file_still_names() {
    let bytes = cut_short(&[
        (1, "<< /Type /Catalog /Pages 2 0 R /AcroForm 4 0 R >>"),
        (2, "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>"),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Annots 4 0 R >>",
        ),
    ]);
    let mut viewer = refused_with_an_edit_to(bytes, REBUILT, None);
    let copy = Document::open(copied(&mut viewer, CopyProtection::Carried)).expect("it opens");
    // §12.5.2: `/Annots` is "an array of annotation dictionaries".
    assert_eq!(annotations(&copy), [b"FreeText"]);
    let catalog = copy.catalog().expect("a catalog");
    let pages = copy.get_key(&catalog, "Pages");
    let kids = copy.get_key(pages.as_dict().expect("a page tree"), "Kids");
    let kids: Vec<Object> = kids
        .as_array()
        .expect("an array")
        .iter()
        .map(|kid| copy.resolve(kid))
        .collect();
    assert_eq!(kids.len(), 2);
    assert_eq!(kids[1], Object::Null, "the lost kid is null: {kids:?}");
    // Table 224: the form made for the text box's font is a form, with the required `/Fields`.
    let form = copy.get_key(&catalog, "AcroForm");
    let form = form.as_dict().expect("a form");
    assert!(form.get("Fields").is_some(), "{form:?}");
    assert!(form.get("Subtype").is_none(), "{form:?}");
}

/// The same with `/Contents`, whose lost part has the number the annotation's appearance would take:
/// the page draws nothing its producer did not state (§7.7.3.3, Table 31).
#[test]
fn an_added_appearance_is_not_drawn_as_a_lost_part_of_the_page() {
    let bytes = cut_short(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>"),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents [4 0 R 5 0 R 6 0 R \
             7 0 R] >>",
        ),
        (4, "<< /Length 3 >>\nstream\nq Q\nendstream"),
    ]);
    let mut viewer = refused_with_an_edit_to(bytes, REBUILT, None);
    let copy = Document::open(copied(&mut viewer, CopyProtection::Carried)).expect("it opens");
    assert_eq!(annotations(&copy), [b"FreeText"]);
    let page = first_page(&copy);
    let parts = copy.get_key(page.as_dict().expect("a page"), "Contents");
    let parts: Vec<Object> = parts
        .as_array()
        .expect("an array")
        .iter()
        .map(|part| copy.resolve(part))
        .collect();
    assert!(parts[0].as_stream().is_some());
    assert_eq!(parts[1..], [Object::Null, Object::Null, Object::Null]);
}

/// ISO 32000-2 §12.8.2.3: a processor that modifies a file beyond the rights a usage rights
/// signature grants "should remove that signature", so the save writes the permissions dictionary
/// without its `/UR3`; and a file written whole states no `/Perms` at all (ADR 4236). The one is
/// not an edit the other lost: the copy is written, with the annotation (3350-C02, ADR 10336).
#[test]
fn a_rebuilt_file_with_usage_rights_in_an_object_of_their_own_is_copied() {
    let bytes = untabled(
        &[
            (
                1,
                "<< /Type /Catalog /Pages 2 0 R /Perms 6 0 R /AcroForm << /Fields [8 0 R] \
                 /SigFlags 3 >> >>",
            ),
            (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
            (3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>"),
            (6, "<< /UR3 7 0 R >>"),
            (
                7,
                "<< /Type /Sig /Filter /Adobe.PPKLite /ByteRange [0 0 0 0] /Contents <00> \
                 /Reference [<< /TransformMethod /UR3 /TransformParams << /Type /TransformParams \
                 /V /2.2 /P true /Form [/FillIn] >> >>] >>",
            ),
            (8, "<< /FT /Sig /T (signed) /V 9 0 R >>"),
            (
                9,
                "<< /Type /Sig /Filter /Adobe.PPKLite /ByteRange [0 0 0 0] /Contents <00> >>",
            ),
        ],
        1,
    );
    let mut viewer = refused_with_an_edit_to(bytes, REBUILT, None);
    let copy = Document::open(copied(&mut viewer, CopyProtection::Carried)).expect("it opens");
    assert_eq!(annotations(&copy), [b"FreeText"]);
    let catalog = copy.catalog().expect("a catalog");
    assert_eq!(copy.get_key(&catalog, "Perms"), Object::Null);
}
