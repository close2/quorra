//! `Command::Save` into a file keyed on no `/ID` offers a whole copy, and `Command::SaveFreshCopy`
//! writes it under the document's own handler or at revision 6 (ADRs 4172, 4219 and 4331).
//!
//! The fixture is `tools/conformance/test-support/keyed_on_no_id.rs`'s: a revision 2 standard
//! security handler whose trailer states no `/ID`, so §7.6.4.3.2 Algorithm 2 step (e) hashed an
//! empty first identifier.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "the helpers every test here shares stop the test where the fixture is not what it states"
)]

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
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: keyed_on_no_id::document().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let edited: Vec<Event> = viewer
        .handle(Command::Edit(Edit::FreeText {
            from: (300.0, 300.0),
            to: (500.0, 400.0),
            colour: [0.0, 0.0, 0.0],
        }))
        .collect();
    assert!(
        edited
            .iter()
            .any(|event| matches!(event, Event::Dirty { dirty: true, .. })),
        "the drag added an annotation: {edited:?}"
    );

    let refused: Vec<Event> = viewer.handle(Command::Save).collect();
    // ADR 4331: the offer names the cipher the carried copy keeps, read from the document's own
    // handler — revision 2's Algorithm 1 with RC4 under Algorithm 2's 40-bit key.
    assert!(
        refused.iter().any(|event| matches!(
            event,
            Event::FreshCopyOffered { document, refusal, carried }
                if *document == DOCUMENT
                    && refusal.contains("Algorithm 2")
                    && *carried == Some(HandlerCipher::Rc4 { key_bits: 40 })
        )),
        "the refused update offers the copy: {refused:?}"
    );
    assert!(
        !refused
            .iter()
            .any(|event| matches!(event, Event::Saved { .. } | Event::Dirty { .. })),
        "nothing was written and the mark stands: {refused:?}"
    );
    viewer
}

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
    let catalog = copy.catalog().expect("a catalogue");
    let pages = copy.get_key(&catalog, "Pages");
    let kids = copy.get_key(pages.as_dict().expect("a page tree"), "Kids");
    let page = copy.resolve(kids.as_array().and_then(<[Object]>::first).expect("a page"));
    let annotations = copy.get_key(page.as_dict().expect("a page"), "Annots");
    let annotation = annotations
        .as_array()
        .and_then(<[Object]>::first)
        .map(|item| copy.resolve(item))
        .expect("the page carries the edit");
    copy.get_key(annotation.as_dict().expect("an annotation"), "Subtype")
        .as_name()
        .map(|name| name.as_bytes().to_vec())
        .expect("a subtype")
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
