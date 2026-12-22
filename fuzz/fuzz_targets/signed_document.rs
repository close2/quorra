//! Fuzzes the readers of a signed *document*: ISO 32000-2 §12.8.1's signature dictionaries,
//! §12.8.2's permissions and locks, §12.8.4.3's document security store and the signatures' own
//! CMS objects as a document's `/Contents` carries them (review 2366, Z03).
//!
//! The byte-format targets — `cms`, `x509`, `revocation` and the rest — fuzz each encoding on its
//! own; none of them opens a document, so none reaches what the viewer runs on every signed file it
//! opens: `signature::signatures` over the form's `/Sig` fields, each signature's integrity and
//! authenticity over the file's bytes, the embedded RFC 3161 token and the ESS signing-certificate
//! attributes, and the store's material.
//!
//! The document is opened under `Limits::DEFAULT`, the limits every window opens with. Properties:
//! no panic, no unbounded loop, and every reading that hands back the file's bytes hands back a
//! slice of them. A `/ByteRange` reaching past the file is *not* refused by the reader — it is the
//! file's statement, and [`pdf_signature::signature::Signature::coverage`] and `integrity` are what
//! answer it — so this target asks them rather than asserting it away.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pdf_signature::revision::Comparison;
use pdf_signature::signature::{self, Signature};
use pdf_signature::timestamp;
use pdf_syntax::{Document, Limits};

/// The most signatures one input is read for; a file stating more says nothing new per execution.
const MOST_SIGNATURES: usize = 16;

/// Everything the viewer asks of one signature.
fn ask(document: &Document, signature: &Signature) {
    let file = document.bytes();
    let length = u64::try_from(file.len()).unwrap_or(u64::MAX);
    let _ = signature.coverage(length);
    let _ = signature.covers_its_revision(file);
    let _ = signature.excluded(file);
    let _ = signature.signed_end(file);
    let _ = signature.integrity(file);
    let _ = signature.authenticity(file);
    let _ = signature.signer_certificate();
    let _ = signature.carried_certificates();
    let _ = signature.signed_at_date();
    let _ = signature::field_mdp_of(document, signature);
    let _ = signature::field_lock_of(document, signature);
    // §12.8.2.2's comparison of the signed revision with the file, which opens that revision and
    // reads both states' forms, trees and templates (ADR 9535).
    let _ = Comparison::of(signature, document);
    if let Ok(cms) = signature.signed_data() {
        let _ = timestamp::token_of(&cms);
        let _ = timestamp::signature_timestamp(&cms);
        let _ = signature::signing_certificate_bindings(&cms);
        let _ = signature.pades_departures(&cms, file);
        let _ = signature.pades_profile(&cms);
    }
}

fuzz_target!(|data: &[u8]| {
    let Ok(document) = Document::open_with_limits(data.to_vec(), Limits::DEFAULT) else {
        return;
    };
    for signature in signature::signatures(&document)
        .iter()
        .take(MOST_SIGNATURES)
    {
        ask(&document, signature);
    }
    for signature in signature::usage_rights_signatures(&document)
        .iter()
        .take(MOST_SIGNATURES)
    {
        ask(&document, signature);
    }
    let _ = signature::permissions(&document);
    let _ = signature::field_locks(&document);
    let _ = signature::field_lock_permissions(&document);
    let _ = signature::field_mdp(&document);
    let _ = signature::transform_methods(&document);
    let _ = signature::security_store_entries(&document);
    let store = signature::security_store(&document);
    let _ = store.material();
});
