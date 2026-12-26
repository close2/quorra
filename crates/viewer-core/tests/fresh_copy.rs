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
            Event::FreshCopy { document, bytes } if *document == DOCUMENT => Some(bytes.clone()),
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
    let written: Vec<Event> = viewer
        .handle(Command::Written { document: DOCUMENT })
        .collect();
    assert!(
        written.iter().any(|event| matches!(
            event,
            Event::Dirty { document, dirty: false } if *document == DOCUMENT
        )),
        "{written:?}"
    );
    let again: Vec<Event> = viewer
        .handle(Command::Written { document: DOCUMENT })
        .collect();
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
    copied(&mut viewer, CopyProtection::Carried);
    viewer
        .handle(Command::Written { document: DOCUMENT })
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
