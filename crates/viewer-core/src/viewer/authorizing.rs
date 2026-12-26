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

use super::allowance::KeptBack;
use super::media::{Handed, hand_over, undecodable};
use super::{DocumentId, Viewer};
use crate::event::{Event, Extraction};
use crate::open::{Open, Withheld};

/// Hands the embedded files one act of a person reached to the host, in order, within the one
/// budget of the command (`super::allowance`), and says how many were kept back past it.
pub(super) fn deliver(
    id: DocumentId,
    open: &mut Open,
    files: &[pdf_model::attachment::Attachment],
    reached: &(Extraction, Option<String>),
    carried_by: Option<pdf_syntax::ObjectId>,
    events: &mut Vec<Event>,
) {
    let mut kept = KeptBack::default();
    for file in files {
        let handed = deliver_one(id, open, file, reached.clone(), carried_by, events);
        kept.count(handed == Handed::Past, || shown(file));
    }
    kept.said(id, ASKED_FOR, &open.allowance, events);
}

/// What the sentence about files kept back calls them.
const ASKED_FOR: &str = "embedded files asked for";

/// The name a person knows `file` by.
fn shown(file: &pdf_model::attachment::Attachment) -> String {
    file.file_name.clone().unwrap_or_else(|| file.name.clone())
}

/// Hands one embedded file to the host, or holds it for the credential its crypt filter wants and
/// asks for that credential. [`Handed::Past`] is the caller's to say.
///
/// A file from the document's list decodes under the container's security handler where the list
/// is a collection's around the document shown (ADR 3040), and a file an annotation carries under
/// the handler of the document the annotation is in. It is held only where that is this
/// document's own: the container's bytes are not what a retry under this name supplies, so such a
/// file is said as a stream that did not decode.
fn deliver_one(
    id: DocumentId,
    open: &mut Open,
    file: &pdf_model::attachment::Attachment,
    (asked, fragment): (Extraction, Option<String>),
    carried_by: Option<pdf_syntax::ObjectId>,
    events: &mut Vec<Event>,
) -> Handed {
    // Lent out while the document it is kept beside is read.
    let mut allowance = std::mem::take(&mut open.allowance);
    let frame = match carried_by {
        Some(_) => None,
        None => super::answers::collection_frame(open),
    };
    let holder = frame.unwrap_or(&open.document);
    let handed = hand_over(
        id,
        (asked, fragment.clone()),
        (holder, &mut allowance),
        file,
        events,
    );
    let in_frame = frame.is_some();
    open.allowance = allowance;
    let Handed::Withheld(credential) = handed else {
        return handed;
    };
    if in_frame {
        events.push(undecodable(
            id,
            file,
            &pdf_syntax::StreamRefusal::DecryptionFailed,
        ));
        return handed;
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
    handed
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
        open.opened = Arc::clone(&open.document);
        open.earlier = Arc::default();
        open.stood = None;
        open.restand();
        // What was read of the document before the credential is read again from the one it
        // opened: the threads' strings may be under the key that was withheld.
        open.articles = std::sync::OnceLock::new();
        let mut kept = KeptBack::default();
        let mut listed = None;
        for held in std::mem::take(&mut open.authorizing) {
            let name = held.name.clone();
            let handed = replay(id, open, held, &mut listed, events);
            kept.count(handed == Handed::Past, || name);
        }
        kept.said(id, ASKED_FOR, &open.allowance, events);
    }
}

/// The files one route reaches: the annotation they are carried by, or the document's list.
type Listed = (
    Option<pdf_syntax::ObjectId>,
    Vec<pdf_model::attachment::Attachment>,
);

/// One held file, found again in the authorized document by the route that reached it. `listed`
/// keeps the files of the last route asked, since one click may have held every file of a long
/// `/AF` and the list is the same for each.
fn replay(
    id: DocumentId,
    open: &mut Open,
    held: Withheld,
    listed: &mut Option<Listed>,
    events: &mut Vec<Event>,
) -> Handed {
    if listed
        .as_ref()
        .is_none_or(|(route, _)| *route != held.carried_by)
    {
        let files = match held.carried_by {
            Some(annotation) => super::pointer::carried_files(open, annotation),
            None => super::answers::attachments_in_view(open),
        };
        *listed = Some((held.carried_by, files));
    }
    let found = listed
        .as_ref()
        .and_then(|(_, files)| files.iter().find(|file| file.name == held.name));
    let Some(file) = found else {
        events.push(reported(
            id,
            format!(
                "the embedded file {:?} is no longer where it was reached, so it was not handed \
                 over",
                held.name
            ),
        ));
        return Handed::Done;
    };
    deliver_one(
        id,
        open,
        file,
        (held.asked, held.fragment),
        held.carried_by,
        events,
    )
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
