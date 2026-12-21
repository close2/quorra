//! ISO 32000-2 §7.6.6's `EFOpen`: an embedded file whose crypt filter's key the document opened
//! without, asked for when a person reaches the file and handed over once the key is authorized.
//!
//! Table 25's `/AuthEvent` names the moment a filter's key is wanted:
//!
//! > The event that shall be used to trigger the authorization that is required to access file
//! > encryption keys used by this filter. If authorization fails, the event shall fail.
//!
//! and §7.6.6 names the second of its two values:
//!
//! > AuthEvent can also be EFOpen , which indicates the presence of an embedded file that is
//! > encrypted with a crypt filter that may be different from the crypt filters used by default
//! > to encrypt strings and streams in the document
//!
//! `pdf_syntax` opens such a document under the default password and leaves every stream that
//! filter protects refused (ADR 1040). The event that wants the key is then the embedded file's
//! access — a person's save, the `ef` of the URI the document came from, a click on an annotation
//! carrying the file — and this module is where that access obtains the authorization rather than
//! failing without having asked. The question goes out as the document-open prompt does,
//! [`Event::PasswordRequired`] or [`Event::RecipientRequired`] about the document's own name, and
//! the answer is the same retry: `Command::Open` under that name with the file's bytes and the
//! credential. ADR 9022 argues the route.
//!
//! **The document is opened again, and replaced.** `pdf_syntax::Document` is immutable, so a key
//! authorized later is a second reading of the same bytes with the credential — the reading a
//! person who typed the password at the open would have had. Everything the first reading derived
//! stays true of the second: the bytes are the same, so every object number and every stream that
//! decoded decodes alike, and only the streams that refused now decode. The view state, the edit
//! log and the page in view are keyed by object number and carry over.

use std::sync::Arc;

use pdf_syntax::{Credential, FileBytes, SyntaxError};

use super::media::{Handed, hand_over, undecodable};
use super::{DocumentId, Viewer};
use crate::event::{Event, Extraction};
use crate::open::{Open, Withheld};

/// Hands one embedded file a person reached to the host, or holds it for the credential its
/// crypt filter wants and asks for that credential.
///
/// A file from the document's list decodes under the container's security handler where the list
/// is a collection's around the document shown (ADR 3040), and a file an annotation carries under
/// the handler of the document the annotation is in. It is held only where that is this
/// document's own: the container's bytes are not what a retry under this name supplies, so such a
/// file is said as a stream that did not decode.
pub(super) fn deliver(
    id: DocumentId,
    open: &mut Open,
    file: &pdf_model::attachment::Attachment,
    reached: (Extraction, Option<String>),
    carried_by: Option<pdf_syntax::ObjectId>,
    events: &mut Vec<Event>,
) {
    let (asked, fragment) = reached;
    let frame = match carried_by {
        Some(_) => None,
        None => super::answers::collection_frame(open),
    };
    let holder = frame.unwrap_or(&open.document);
    let handed = hand_over(id, asked, holder, file, fragment.clone(), events);
    let Handed::Withheld(credential) = handed else {
        return;
    };
    if frame.is_some() {
        events.push(undecodable(
            id,
            file,
            &pdf_syntax::StreamRefusal::DecryptionFailed,
        ));
        return;
    }
    // One prompt for the lot: a second file reached while the first waits joins it.
    if open.authorizing.is_empty() {
        events.push(asked_for(id, credential));
    }
    open.authorizing.push(Withheld {
        name: file.name.clone(),
        asked,
        fragment,
        carried_by,
    });
}

/// The prompt for `credential`, about the document `id`.
fn asked_for(id: DocumentId, credential: Credential) -> Event {
    match credential {
        Credential::Password => Event::PasswordRequired { document: id },
        Credential::Recipient => Event::RecipientRequired { document: id },
    }
}

impl Viewer {
    /// Whether `Command::Open` under `id` answers a held embedded file's prompt rather than
    /// reopening the document.
    ///
    /// A password answers a password prompt; a public-key prompt is answered by
    /// `Command::Recipient` and an `Open` that carries no password. An `Open` without a password
    /// of a document waiting for one is a host reopening the file, which drops the held files
    /// with the document it replaces.
    pub(super) fn answers_authorizing(&self, id: DocumentId, password: bool) -> bool {
        self.documents.get(&id).is_some_and(|open| {
            !open.authorizing.is_empty()
                && (password || open.document.key_withheld() == Some(Credential::Recipient))
        })
    }

    /// The retry of a held embedded file's prompt: the same bytes read with the credential, the
    /// document replaced by that reading where the key is now authorized, and every held file
    /// handed over.
    ///
    /// A credential that still authorizes nothing asks again and keeps the files held, as the
    /// document-open prompt is owed a wrong password (§7.6.4.1: "If this authentication attempt
    /// fails, the interactive PDF processor should prompt for a password"). Bytes that are not the
    /// file open under this name authorize nothing: the key they would yield is another file's.
    pub(super) fn authorize(
        &mut self,
        id: DocumentId,
        bytes: FileBytes,
        password: Option<&crate::Secret>,
        events: &mut Vec<Event>,
    ) {
        let recipient = self.recipient.as_ref();
        let Some(open) = self.documents.get_mut(&id) else {
            return;
        };
        let read = Open::read(bytes, password, recipient, open.document.limits());
        let document = match read {
            Ok(document) if !same_file(document.bytes(), open.document.bytes()) => {
                open.authorizing.clear();
                events.push(reported(
                    id,
                    "the file sent with the credential is not the file open under this name, so \
                     the embedded files waiting for it were not handed over"
                        .to_owned(),
                ));
                return;
            }
            Ok(document) => document,
            Err(SyntaxError::PasswordRequired) => {
                events.push(Event::PasswordRequired { document: id });
                return;
            }
            Err(SyntaxError::RecipientRequired) => {
                events.push(Event::RecipientRequired { document: id });
                return;
            }
            Err(error) => {
                open.authorizing.clear();
                events.push(reported(
                    id,
                    format!(
                        "the embedded files waiting for a credential were not handed over: the \
                         file did not open with it: {error}"
                    ),
                ));
                return;
            }
        };
        if let Some(credential) = document.key_withheld() {
            events.push(asked_for(id, credential));
            return;
        }
        open.document = Arc::new(document);
        // What was read of the document before the credential is read again from the one it
        // opened: the threads' strings may be under the key that was withheld.
        open.articles = std::sync::OnceLock::new();
        for held in std::mem::take(&mut open.authorizing) {
            replay(id, open, held, events);
        }
    }
}

/// One held file, found again in the authorized document by the route that reached it.
fn replay(id: DocumentId, open: &mut Open, held: Withheld, events: &mut Vec<Event>) {
    let files = match held.carried_by {
        Some(annotation) => super::pointer::carried_files(open, annotation),
        None => super::answers::attachments_in_view(open),
    };
    let Some(file) = files.into_iter().find(|file| file.name == held.name) else {
        events.push(reported(
            id,
            format!(
                "the embedded file {:?} is no longer where it was reached, so it was not handed \
                 over",
                held.name
            ),
        ));
        return;
    };
    deliver(
        id,
        open,
        &file,
        (held.asked, held.fragment),
        held.carried_by,
        events,
    );
}

/// Whether two handles hold the same bytes: the same allocation or open file, or equal contents.
fn same_file(this: &FileBytes, that: &FileBytes) -> bool {
    this.same(that)
        || (this.len() == that.len() && this.read(0..this.len()) == that.read(0..that.len()))
}

/// A sentence about the document `id`.
fn reported(id: DocumentId, note: String) -> Event {
    Event::Reported {
        document: id,
        page: None,
        notes: vec![note],
    }
}
