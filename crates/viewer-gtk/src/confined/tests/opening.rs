//! What the confined window opens with, beside the file (ADR 5103): §7.6.4.1's password, asked
//! by the prompt every GTK window puts and crossing inside `Command::Open`, and Annex O's
//! fragment, followed by the worker's viewer.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use gtk4::prelude::*;
use viewer_core::{Answer, Query, Selection};
use viewer_host::answering::Answering;
use viewer_host::trace::Trace;

use super::{ConfinedWindow, Confining, a_text_document, shown, turn_until, written};

/// The password the encrypted fixture is opened with.
const PASSWORD: &str = "confined";

/// `clear` encrypted by §7.6.4's standard security handler under the user password `user`, every
/// object of it copied into the encrypted file — `print-windows`' fixture, built the same way.
pub(super) fn encrypted(clear: &[u8], user: &str) -> Vec<u8> {
    use pdf_syntax::serialize::{Assembly, Form, Options};
    let source =
        pdf_syntax::Document::open_with_limits(clear.to_vec(), pdf_syntax::Limits::DEFAULT)
            .expect("the fixture opens");
    let mut assembly = Assembly::new(vec![&source]);
    for number in 1..=64 {
        let id = pdf_syntax::ObjectId::new(number, 0);
        if matches!(source.get(id), pdf_syntax::Object::Null) {
            break;
        }
        assembly.copy(0, id).expect("the assembly takes it");
    }
    assembly.set_root(pdf_syntax::ObjectId::new(1, 0));
    let mut out = Vec::new();
    pdf_syntax::serialize_encrypted(
        &assembly,
        pdf_syntax::Version { major: 1, minor: 7 },
        Options::new(Form::of(&source)),
        &pdf_syntax::Protection {
            user_password: user,
            owner_password: "the owner's",
            access: pdf_syntax::Access::ALL,
            encrypt_metadata: true,
        },
        &mut pdf_syntax::SystemEntropy,
        &mut out,
    )
    .expect("the fixture is encrypted");
    out
}

/// A confined window on `path` named with `fragment`, nothing restricted, links refused.
fn a_window_with(path: &std::path::Path, fragment: Option<&str>) -> Rc<RefCell<ConfinedWindow>> {
    crate::host::require_the_view_worker();
    let app = crate::host::test_application_registered();
    ConfinedWindow::open(
        &app,
        path,
        Confining {
            reader: viewer_host::ReaderWords::default(),
            restrictions: viewer_core::RestrictionPolicy::uniform(
                viewer_core::RestrictionLevel::Off,
            ),
            links: viewer_host::Links::Refuse,
            remote_documents: viewer_host::RemoteDocuments::Refuse,
            import_data: viewer_host::ImportedData::Refuse,
            launched_documents: viewer_host::LaunchedDocuments::Refuse,
            embedded_documents: viewer_host::EmbeddedDocuments::Refuse,
            submissions: viewer_host::Submissions::Refuse,
            print_losses: viewer_host::printing::PrintLosses::Print,
            media_files: viewer_host::MediaFiles::Refuse,
            fragment: fragment.map(str::to_owned),
        },
        None,
        Trace::off(Instant::now()),
    )
}

/// The one `GtkPasswordEntry` of the prompt the window holds.
pub(super) fn the_entry(window: &ConfinedWindow) -> gtk4::PasswordEntry {
    fn find(widget: &gtk4::Widget) -> Option<gtk4::PasswordEntry> {
        if let Some(entry) = widget.downcast_ref::<gtk4::PasswordEntry>() {
            return Some(entry.clone());
        }
        let mut child = widget.first_child();
        while let Some(widget) = child {
            if let Some(entry) = find(&widget) {
                return Some(entry);
            }
            child = widget.next_sibling();
        }
        None
    }
    let prompt = window.prompt.as_ref().expect("the prompt is up");
    find(prompt.upcast_ref()).expect("the prompt holds a password entry")
}

/// **An encrypted document is prompted for, not refused** (ADR 5103): the worker's viewer says
/// §7.6.4.1's event, the window puts the prompt every GTK window puts, a wrong password is asked
/// again as the next attempt, and the right one opens the document in the same worker — its text
/// reads back through the worker, which only a decrypted page can give.
#[gtk4::test]
fn an_encrypted_document_opens_with_the_password_typed_into_the_prompt() {
    let path = written(
        "encrypted",
        &encrypted(&a_text_document(&["Hello secret"]), PASSWORD),
    );
    let window = a_window_with(&path, None);
    turn_until(&window, "put the prompt", |window| window.prompt.is_some());
    assert!(
        window.borrow().stopped.is_none(),
        "the document was not refused"
    );
    let entry = the_entry(&window.borrow());
    entry.set_text("wrong");
    entry.emit_by_name::<()>("activate", &[]);
    turn_until(&window, "asked again", |window| {
        window.prompt.is_some() && window.asking.attempts() == 2
    });
    let entry = the_entry(&window.borrow());
    entry.set_text(PASSWORD);
    entry.emit_by_name::<()>("activate", &[]);
    turn_until(&window, "showed the decrypted page", |window| {
        window.prompt.is_none() && shown(window, 0)
    });
    window
        .borrow_mut()
        .dispatch(viewer_core::Command::Select(Selection::All));
    turn_until(&window, "read the decrypted text back", |window| {
        matches!(
            window.heard.query(Query::Selection),
            Answer::Selected(selected) if selected.text == "Hello secret"
        )
    });
    assert_eq!(window.borrow().workers, 1, "the same worker opened it");
    let _ = std::fs::remove_file(&path);
}

/// **Closing the prompt declines it, and says so** (ADR 5103): `viewer_host::password`'s
/// sentence, and the window stays.
#[gtk4::test]
fn a_prompt_closed_without_a_password_is_a_decline_said() {
    let path = written(
        "declined",
        &encrypted(&a_text_document(&["Hello secret"]), PASSWORD),
    );
    let window = a_window_with(&path, None);
    turn_until(&window, "put the prompt", |window| window.prompt.is_some());
    let prompt = window.borrow().prompt.clone().expect("the prompt is up");
    prompt.close();
    assert_eq!(
        window.borrow().said.as_deref(),
        Some(viewer_host::password::CANCELLED)
    );
    assert!(window.borrow().prompt.is_none());
    let _ = std::fs::remove_file(&path);
}

/// **Annex O's fragment is followed by the worker's viewer** (ADR 5103): `page=2` opens the
/// document on its second page — ISO 32000-2 Annex O, the `page` parameter: "When used as part of
/// a PDF open parameter, the PDF processor shall open the document to the specified page."
#[gtk4::test]
fn the_fragment_opens_the_page_it_names() {
    let path = written("fragment", &a_text_document(&["Page one", "Page two"]));
    let window = a_window_with(&path, Some("page=2"));
    turn_until(&window, "opened on page two", |window| {
        window.at.as_ref().is_some_and(|at| at.0 == 1) && shown(window, 1)
    });
    let _ = std::fs::remove_file(&path);
}
