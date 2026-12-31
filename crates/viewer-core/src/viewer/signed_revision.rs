//! A signature's signed revision, shown as a read-only document of its own
//! (`doc/questions/A1198`, ADR 3992).
//!
//! ISO 32000-2 §12.8.1 NOTE 1:
//!
//! > if the signature is valid, the state of the document can be recreated as it existed at the
//! > time of signing
//!
//! and §7.5.6 is why that is possible: every update is appended and the bytes before it stay as
//! they were, so the document as it stood when it was signed is still in the file as a prefix.
//! `pdf_signature::revision::Comparison` opens that prefix as an immutable
//! `pdf_syntax::Document` and refuses every case in which the prefix is not a revision; this
//! opens the same bytes as a document of the viewer's own, so it is drawn by the ordinary page
//! path and nothing is written. The NOTE is informative, so this is a capability the standard
//! describes rather than one it requires — the owner's answer to Q1198 took it as what a reader
//! does with an open document.

use pdf_model::restriction::Operation;
use pdf_syntax::{Document, ObjectId};

use super::{Arriving, Route, Viewer};
use crate::open::{EarlierView, Open};
use crate::{DocumentId, Event};

/// The open document's signatures, in the order [`crate::Command::OpenSignedRevision`] counts
/// them: the form's signature fields first, then a usage rights or certification signature
/// §12.8.1 keeps only in the permissions dictionary — the list the signature notes are said from, and
/// so of the file as it was opened.
fn signatures(open: &Open) -> Vec<pdf_signature::signature::Signature> {
    let permissions = pdf_signature::signature::permissions(&open.opened);
    crate::notes::every_signature(&permissions, &open.earlier, &open.opened)
}

/// The file of `open` where somebody signed it and it goes on behind what a signature is for.
///
/// `None` until the document's report was read, which is what finds the signatures and is made after page
/// one is seen; for a document shown as it once was, which ends where a signature does; and once pages of
/// another file came in, for a page's place in the document is then not its place in the file.
pub(super) fn to_compare(open: &Open) -> Option<pdf_syntax::FileBytes> {
    let is_the_file = std::sync::Arc::ptr_eq(&open.opened, &open.document);
    if open.about.get().is_none() || open.signed_view.is_some() || !is_the_file {
        return None;
    }
    let bytes = open.opened.bytes();
    let end = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    signatures(open)
        .iter()
        .filter(|signature| !signature.is_a_time_stamp())
        .filter_map(|signature| signature.byte_range.last())
        .any(|&(start, size)| start.saturating_add(size) < end)
        .then(|| bytes.clone())
}

/// One sentence naming signature `index` (counted from zero): its place, and who signed and when
/// — as the signature states it, and as Table 255's `/Name` and `/M` do only where it does not
/// (ADR 11111). A time stamp is named as one.
fn sentence(index: usize, signature: &pdf_signature::signature::Signature) -> String {
    let mut said = format!("signature {}", index.saturating_add(1));
    if signature.is_a_time_stamp() {
        said.push_str(" (a time stamp)");
        return said;
    }
    if let Some(name) = signature.signer_name() {
        said.push_str(" by ");
        said.push_str(name.text());
    }
    let at = signature
        .signing_time()
        .map(pdf_signature::policy_rules::duration::utc)
        .or_else(|| signature.signed_at.clone())
        .filter(|at| !at.is_empty());
    if let Some(at) = at {
        said.push_str(" at ");
        said.push_str(&at);
    }
    said
}

/// Every signature of the open document, each in [`sentence`]'s words.
pub(super) fn named(open: &Open) -> Vec<String> {
    signatures(open)
        .iter()
        .enumerate()
        .map(|(index, signature)| sentence(index, signature))
        .collect()
}

/// The most fields between a widget and the one that states its value. A form nests two or three deep.
const FIELDS_ABOVE: usize = 32;

/// The place of the signature `widget` shows: the `/V` it states or inherits (§12.7.4.1, Table 226),
/// where that is one of the document's [`signatures`].
pub(super) fn shown_by(open: &Open, widget: ObjectId) -> Option<usize> {
    let document = &open.opened;
    let mut field = document.get(widget);
    if document
        .get_key(field.as_dict()?, "Subtype")
        .as_name()?
        .as_bytes()
        != b"Widget"
    {
        return None;
    }
    for _ in 0..FIELDS_ABOVE {
        let stated = field.as_dict()?;
        let value = document.get_key(stated, "V");
        if let Some(value) = value.as_dict() {
            let shown = pdf_signature::signature::read(document, value)?;
            return signatures(open)
                .iter()
                .position(|signature| signature.is_the_same_signature_as(&shown));
        }
        let above = document.get_key(stated, "Parent");
        field = above;
    }
    None
}

impl Viewer {
    /// [`crate::Command::OpenSignedRevision`]: the prefix signature `signature` of `of` signed,
    /// opened as document `id` and marked read-only.
    pub(super) fn open_signed_revision(
        &mut self,
        id: DocumentId,
        of: DocumentId,
        signature: usize,
        events: &mut Vec<Event>,
    ) {
        let failed = |reason: String| Event::OpenFailed {
            document: id,
            reason,
        };
        let Some(open) = self.documents.get(&of) else {
            events.push(failed(
                "the document whose signature it is is not open".to_owned(),
            ));
            return;
        };
        let all = signatures(open);
        let Some(chosen) = all.get(signature) else {
            events.push(failed(format!(
                "this document carries {} signature(s), so there is no signature {} to show as \
                 signed",
                all.len(),
                signature.saturating_add(1)
            )));
            return;
        };
        let comparison = match pdf_signature::revision::Comparison::of(chosen, &open.document) {
            Ok(comparison) => comparison,
            Err(why) => {
                let named = sentence(signature, chosen);
                events.push(failed(format!(
                    "the revision {named} signed cannot be shown (ISO 32000-2 §12.8.1): {why}"
                )));
                return;
            }
        };
        // Named as that revision names it: a later one may have written the dictionary again.
        let named = sentence(signature, comparison.stated());
        let updates = comparison.updates_after();
        // NOTE 1 has the state recreated "if the signature is valid". Where the signature does not fit
        // the bytes it is for, nobody can say that they are what was signed.
        let holds = crate::signed::against_the_signature(
            chosen.integrity(open.opened.bytes()),
            &pdf_signature::verdict::Binding::of_range(chosen, open.opened.bytes()),
            &chosen.authenticity(open.opened.bytes()),
        )
        .is_empty();
        let what = if holds {
            format!("the document as {named} signed it")
        } else {
            format!(
                "the part of the file {named} is for. That signature does not fit it, so this may \
                 not be what was signed"
            )
        };
        let note = format!(
            "this is {what}. It can be read and not changed; {updates} later save(s) of the file are \
             not shown (ISO 32000-2 §12.8.1 NOTE 1, §7.5.6)"
        );
        let shown = crate::ShownAsSigned {
            name: crate::signed::name(comparison.stated()),
            at: crate::signed::date(comparison.stated()),
            holds,
        };
        let how = format!("as {named} signed it");
        let place = open.viewing();
        self.show_as_it_was(
            id,
            comparison.into_signed_revision(),
            EarlierView {
                how,
                signed: Some(shown),
            },
            place,
            note,
            events,
        );
    }

    /// Opens `document`, a state that the file of an open document was in, as document `id`: to be read
    /// and not changed, at the `place` the person is at in the other, as far as it has the page. `note`
    /// says what it is.
    ///
    /// The one way such a state is opened, whether a signature's ([`Self::open_signed_revision`]) or a
    /// save's ([`Self::open_earlier_state`]).
    ///
    /// It takes the document that was read, and not its bytes for a host to open again: it is open by
    /// the key the other was opened by, so no password is asked and no other bytes can answer for it
    /// (ADR 10043).
    pub(super) fn show_as_it_was(
        &mut self,
        id: DocumentId,
        document: Document,
        what: EarlierView,
        place: crate::Viewing,
        note: String,
        events: &mut Vec<Event>,
    ) {
        // Any open ends a file held for its password, and a question about an earlier file under this
        // name is about nothing now.
        self.locked = None;
        self.arriving.remove(&id);
        let mut view = Open::around(document);
        // Marked before anything is asked about it, so that a view held for §12.11.6's question is as
        // read-only after the `yes` as one opened at once (ADR 10041).
        view.signed_view = Some(what);
        // At the place one was looking at (ADR 10906).
        let last = view.pages().len().saturating_sub(1);
        let place = crate::Viewing {
            page: place.page.min(last),
            ..place
        };
        let mut arriving = Arriving::of(view, None, Route::Host, Some(note));
        arriving.view = Some(place);
        self.take_in(id, arriving, events);
    }

    /// The refusal of an edit or a save on an earlier state of a file, which is read-only, or `None` for
    /// any other document (ADR 3992).
    ///
    /// Asked before the reader's restriction levels, because it is not a restriction a document
    /// asserts and no level turns it off: the view is the file as somebody signed it, and an edit
    /// to it would be a document nobody signed shown under that signature's name.
    pub(super) fn read_only(&self, id: DocumentId, operation: Operation) -> Option<Event> {
        let how = &self.documents.get(&id)?.signed_view.as_ref()?.how;
        Some(Event::Refused {
            document: id,
            operation,
            notes: vec![format!(
                "this view shows the document {how} and is read-only; open the \
                 file itself for {}",
                operation.as_str()
            )],
        })
    }
}
