//! §12.8.4.3's document security store **extended** by §7.5.6's incremental update, with material a
//! reader's host fetched for the document's signatures (ADR 4215).
//!
//! [`crate::signature::security_store`] is the store read; this is the one writer of it. A
//! signature's collateral is what a later validation needs, and §12.8.4.2 is why it belongs in the
//! file rather than beside it:
//!
//! > A PDF signature may not be successfully verified unless its collateral validation components
//! > are preserved, e.g., certificates, CRLs, timestamp tokens, revocation lists, and OCSP
//! > responses.
//!
//! **Appended, never rewritten.** §7.5.6 says how a file is changed without disturbing what was
//! signed — "changes shall be appended to the end of the file, leaving its original contents
//! intact" — and §12.8.4.3 asks the same of the store's own place in the file when a VRI is
//! present: "\[i]f the signature dictionary to which a VRI dictionary applies is itself in an
//! incremental update section, the DSS/VRI update shall be done later than the signature update."
//! So every object here is new or a replacement in one update section after the producer's bytes,
//! through [`pdf_syntax::write::incremental_update`], the path a filled field is saved by.
//!
//! **Extended, never replaced.** What the store already holds stays, entry for entry and in its
//! order, `/VRI` and every other key with it; Table 261's three arrays each gain the supplied
//! encodings they do not already hold, byte for byte, each as "an indirect reference to streams,
//! each containing one DER-encoded" certificate, CRL or OCSP response. Nothing is written where
//! nothing is new, because an update that changes nothing is a revision a person cannot tell from
//! one that did.
//!
//! **No `/VRI` is added.** The clause makes them optional — "\[t]he inclusion of VRI dictionary
//! entries is optional" — and a VRI records what "a given signature handler or PDF processor has
//! used to successfully validate the given signature", which a store of fetched material does not
//! by itself establish. A VRI the producer wrote is kept, and the clause's "\[a]ll validation
//! material referenced in VRI entries is included in DSS entries too" stays true because nothing
//! is taken out.

use std::collections::BTreeMap;
use std::sync::Arc;

use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId, Stream};

/// What a reader's host supplied for the store, each entry one DER encoding.
#[derive(Debug, Clone, Copy, Default)]
pub struct Supplied<'a> {
    /// X.509 certificates, for Table 261's `/Certs`.
    pub certificates: &'a [&'a [u8]],
    /// RFC 5280 CRLs, for `/CRLs`.
    pub revocation_lists: &'a [&'a [u8]],
    /// RFC 6960 `OCSPResponse`s, for `/OCSPs`.
    pub ocsp_responses: &'a [&'a [u8]],
}

/// How many entries of each of Table 261's arrays the update added.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Added {
    /// New `/Certs` entries.
    pub certificates: usize,
    /// New `/CRLs` entries.
    pub revocation_lists: usize,
    /// New `/OCSPs` entries.
    pub ocsp_responses: usize,
}

/// The file with the store extended: the document's own bytes and the update after them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extended {
    /// The whole file.
    pub bytes: Vec<u8>,
    /// What the update added.
    pub added: Added,
}

/// Why the store was not extended.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Refusal {
    /// Every supplied encoding is already in the store, so there is nothing to write.
    #[error("the document security store already holds all of it")]
    NothingNew,
    /// The catalog's `/DSS` is neither a dictionary nor a reference to one; §12.8.4.3 says it
    /// "shall be a dictionary", and writing another in its place would discard what it held.
    #[error("the catalog's /DSS is not a dictionary (ISO 32000-2 §12.8.4.3)")]
    NotADictionary,
    /// The document's catalog could not be read.
    #[error("the document's catalog could not be read: {0}")]
    Catalog(String),
    /// §7.5.6's update could not be written.
    #[error(transparent)]
    Update(#[from] pdf_syntax::write::UpdateError),
}

/// Table 261's three arrays, each with the key it is stored under and what was supplied for it.
const ARRAYS: [&str; 3] = ["Certs", "CRLs", "OCSPs"];

/// The document with `supplied` added to its security store by one incremental update.
///
/// # Errors
///
/// [`Refusal`]: nothing new to write, a `/DSS` that is not a dictionary, an unreadable catalog,
/// or an update `pdf_syntax` would not write.
pub fn extended(document: &Document, supplied: &Supplied<'_>) -> Result<Extended, Refusal> {
    let catalog = document
        .catalog()
        .map_err(|error| Refusal::Catalog(error.to_string()))?;
    // §7.5.5 makes `/Root` "an indirect reference"; the catalog is replaced only where the store
    // is new or written in it directly.
    let Some(Object::Reference(root_id)) = document.trailer().get("Root").cloned() else {
        return Err(Refusal::Update(pdf_syntax::write::UpdateError::NoRoot));
    };
    let (held_at, mut store) = match catalog.get("DSS") {
        None => {
            let mut store = Dictionary::new();
            store.insert(
                Name::new(&b"Type"[..]),
                Object::Name(Name::new(&b"DSS"[..])),
            );
            (None, store)
        }
        // Written back at the object that holds it, whatever chain leads there (§7.3.10).
        Some(Object::Reference(id)) => match document.place_of(*id) {
            (place, Object::Dictionary(store)) => (Some(place), store),
            _ => return Err(Refusal::NotADictionary),
        },
        Some(Object::Dictionary(store)) => (None, store.clone()),
        Some(_) => return Err(Refusal::NotADictionary),
    };

    let held = crate::signature::security_store(document);
    let already: [&[Arc<[u8]>]; 3] = [
        &held.certificates,
        &held.revocation_lists,
        &held.ocsp_responses,
    ];
    let wanted: [&[&[u8]]; 3] = [
        supplied.certificates,
        supplied.revocation_lists,
        supplied.ocsp_responses,
    ];

    let mut next = document.next_object_number();
    let mut fresh = || {
        let id = ObjectId {
            number: next,
            generation: 0,
        };
        next = next.saturating_add(1);
        id
    };
    let mut replacements: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut counts = [0_usize; 3];
    for (((key, already), wanted), count) in
        ARRAYS.into_iter().zip(already).zip(wanted).zip(&mut counts)
    {
        let mut entries = document
            .get_key(&store, key)
            .as_array()
            .map_or_else(Vec::new, <[Object]>::to_vec);
        let mut written: Vec<&[u8]> = Vec::new();
        for encoding in wanted {
            let known =
                already.iter().any(|held| &**held == *encoding) || written.contains(encoding);
            if known {
                continue;
            }
            let id = fresh();
            replacements.insert(id, der_stream(encoding));
            entries.push(Object::Reference(id));
            written.push(encoding);
        }
        *count = written.len();
        if !written.is_empty() {
            store.insert(Name::new(key.as_bytes()), Object::Array(entries.into()));
        }
    }
    if counts.iter().all(|count| *count == 0) {
        return Err(Refusal::NothingNew);
    }

    if let Some(id) = held_at {
        replacements.insert(id, Object::Dictionary(store));
    } else {
        let store_id = fresh();
        replacements.insert(store_id, Object::Dictionary(store));
        let mut catalog = catalog;
        catalog.insert(Name::new(&b"DSS"[..]), Object::Reference(store_id));
        replacements.insert(document.place_of(root_id).0, Object::Dictionary(catalog));
    }
    let bytes = pdf_syntax::write::incremental_update(document, &replacements)?;
    let [certificates, revocation_lists, ocsp_responses] = counts;
    Ok(Extended {
        bytes,
        added: Added {
            certificates,
            revocation_lists,
            ocsp_responses,
        },
    })
}

/// One of Table 261's streams: one DER encoding, unfiltered, since a DER encoding is already as
/// short as its content allows and a filter would be one more thing a later reader must undo.
fn der_stream(encoding: &[u8]) -> Object {
    let mut dict = Dictionary::new();
    dict.insert(
        Name::new(&b"Length"[..]),
        // not a repair: a length of bytes this program holds, widened to the integer a dictionary
        // holds.
        Object::Integer(i64::try_from(encoding.len()).unwrap_or(i64::MAX)),
    );
    Object::Stream(Arc::new(Stream {
        dict,
        data: encoding.into(),
        decryption_failed: false,
    }))
}

#[cfg(test)]
mod tests;
