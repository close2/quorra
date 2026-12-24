//! Collateral validation material and object locations from the document security store.

use std::collections::HashMap;
use std::sync::Arc;

use pdf_syntax::{Dictionary, Document, Object, ObjectId, Stream, StreamRefusal};

use crate::der;

/// §12.8.4.3's document security store: the material a later validation needs. Table 261.
///
/// §12.8.4.2 says what it is for, and the sentence is the reason this type holds bytes rather than
/// counts:
///
/// > A PDF signature may not be successfully verified unless its collateral validation components
/// > are preserved, e.g., certificates, CRLs, timestamp tokens, revocation lists, and OCSP
/// > responses.
///
/// Table 261's three arrays are "indirect references to streams", each holding one DER encoding —
/// an X.509 certificate, a CRL, or an OCSP response — and `/VRI` maps a signature to the subset of
/// them that validated it. What this type does with them is nothing: it decodes each stream and
/// names what it could not, and [`crate::revocation`] is what reads the material itself.
///
/// **These are the values rather than counts**, because the certification path is validated
/// ([`crate::trust`], ADR 1039) and revocation read (ADR 1067) from them. The counts are still
/// available, as lengths.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SecurityStore {
    /// `/Certs`, each entry's decoded stream — "one DER-encoded X.509 certificate".
    pub certificates: Vec<Arc<[u8]>>,
    /// `/CRLs`, each entry's decoded stream — "a DER-encoded Certificate Revocation List (CRL)".
    pub revocation_lists: Vec<Arc<[u8]>>,
    /// `/OCSPs`, each entry's decoded stream — "a DER-encoded Online Certificate Status Protocol
    /// (OCSP) response".
    pub ocsp_responses: Vec<Arc<[u8]>>,
    /// `/VRI`, one entry per signature somebody has already validated.
    ///
    /// The clause is explicit that a VRI records only successes: "\[a] signature VRI dictionary
    /// shall not be used to record the information used in an unsuccessful validation attempt."
    pub validation_information: Vec<Vri>,
    /// What this reader would not take, by name and by where it was.
    ///
    /// Kept rather than dropped because a store this program could only half read is a fact about
    /// the document that a person checking a signature is owed: a missing CRL is the difference
    /// between an answer and [`crate::revocation::Revocation::Unknown`].
    pub refused: Vec<StoreRefusal>,
}

/// How many entries of one Table 261 array are read.
///
/// Neither §12.8.4.3 nor Table 262 states a ceiling, so this is a bound on work over a stranger's
/// file rather than a reading of the standard. A path is at most [`crate::trust::MAX_PATH_LENGTH`]
/// certificates and each needs one CRL or one response, so a store an order of magnitude past
/// [`crate::trust::MAX_CANDIDATES`] is past anything a validation can consume.
pub const MAX_STORE_ENTRIES: usize = 1024;

/// How many references the whole store is read through: the three Table 261 arrays, and every
/// `/VRI` entry's `/Cert`, `/CRL`, `/OCSP` and `/TS`, together.
///
/// [`MAX_STORE_ENTRIES`] bounds each array and each dictionary, and a thousand VRIs naming a
/// thousand streams each is a million references from one array's bound (review 2499's G02,
/// ADR 6006). Table 262 makes a VRI's arrays a selection of the store's own, so a real store names
/// each stream a handful of times; sixty-four references for each entry one array may hold is past
/// anything a producer writes, and past it the rest is refused by name rather than read.
pub const MAX_STORE_REFERENCES: usize = 64 * MAX_STORE_ENTRIES;

/// How many decoded bytes the whole store may hold.
///
/// Each stream is "one DER-encoded" value (Table 261) and is refused past [`der::MAX_VALUE`],
/// the most this program's DER reader takes; this is the total across them, because 3 072
/// streams at that figure are six gibibytes held before anything reads them (review 2499's G03,
/// ADR 6007). A store holds a path's certificates and their revocation answers, tens of
/// kilobytes each in practice; a quarter of a gibibyte is a hundred and twenty-eight values at
/// the reader's own ceiling. Neither §12.8.4.3 nor Table 261 states a figure, so this is a bound
/// on work over a stranger's file rather than a reading of the standard.
pub const MAX_STORE_BYTES: usize = 256 * 1024 * 1024;

/// What a document security store held that this reader would not take.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum StoreRefusal {
    /// An array entry is not a stream. Table 261 says each is "an indirect reference to streams".
    #[error("{key}[{index}] of this document's security store is not a stream")]
    NotAStream {
        /// The Table 261 or Table 262 key whose array it was in.
        key: &'static str,
        /// Which entry of that array.
        index: usize,
    },
    /// An array entry is a stream whose filters would not decode.
    #[error("{key}[{index}] of this document's security store is a stream that will not decode")]
    StreamNotDecodable {
        /// The Table 261 or Table 262 key whose array it was in.
        key: &'static str,
        /// Which entry of that array.
        index: usize,
    },
    /// An array states more than [`MAX_STORE_ENTRIES`] entries, or the store as a whole names
    /// more than [`MAX_STORE_REFERENCES`], so some were not read.
    #[error("{key} of this document's security store states more entries than this reader takes")]
    MoreEntriesThanRead {
        /// The Table 261 or Table 262 key whose array it was.
        key: &'static str,
    },
    /// An array entry decodes past [`der::MAX_VALUE`], the most one DER value this reader takes,
    /// so it was not decoded further.
    #[error(
        "{key}[{index}] of this document's security store decodes past the {} bytes one DER \
         value may hold here",
        der::MAX_VALUE
    )]
    PastTheValueBound {
        /// The Table 261 or Table 262 key whose array it was in.
        key: &'static str,
        /// Which entry of that array.
        index: usize,
    },
    /// The store's decoded streams reached [`MAX_STORE_BYTES`] before this array's entries, so
    /// the rest of the array was not decoded.
    #[error(
        "{key} of this document's security store was not read past the store's {} bytes",
        MAX_STORE_BYTES
    )]
    PastTheStoreBound {
        /// The Table 261 or Table 262 key whose array it was.
        key: &'static str,
    },
}

/// One signature's validation-related information — Table 262's VRI dictionary.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Vri {
    /// The key this dictionary sat under, as the file spells it.
    ///
    /// Table 261: "the base-16-encoded (uppercase) SHA-1 digest of the signature to which it
    /// applies". Kept as the file's own characters and never re-cased, so that a producer writing
    /// it in lower case is visible rather than silently accepted.
    pub signature_digest: String,
    /// `/Cert`, "certificates that were used in the validation of this signature".
    pub certificates: Vec<Arc<[u8]>>,
    /// `/CRL`, "all CRLs used to determine the validity of the certificates in the chains related
    /// to this signature".
    pub revocation_lists: Vec<Arc<[u8]>>,
    /// `/OCSP`, the same for OCSP responses.
    pub ocsp_responses: Vec<Arc<[u8]>>,
    /// `/TU`, "\[t]he date/time at which this signature VRI dictionary was created", as the date
    /// string the file states.
    pub created: Option<String>,
    /// `/TS`, a timestamp token over the same moment, as its decoded stream.
    pub timestamp: Option<Arc<[u8]>>,
}

/// Table 261's key for one signature's VRI: "the base-16-encoded (uppercase) SHA-1 digest of the
/// signature to which it applies".
///
/// What is hashed is the table's footnote a, which `doc/md`'s conversion of the standard dropped
/// and the printed page states: for a document signature or a document timestamp, the bytes of the
/// complete hexadecimal string in the signature dictionary's `/Contents`, zero padding included.
/// [`crate::signature::Signature::contents`] holds exactly those bytes, as the file wrote them.
#[must_use]
pub fn vri_key(contents: &[u8]) -> String {
    use sha1::Digest as _;
    use std::fmt::Write as _;

    sha1::Sha1::digest(contents)
        .iter()
        .fold(String::with_capacity(40), |mut key, byte| {
            let _ = write!(key, "{byte:02X}");
            key
        })
}

/// Which signature a VRI's key names, as [`Vri::names`] reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VriSubject {
    /// The key is the digest of the signature at this index, exactly as Table 261 spells it.
    Signature(usize),
    /// The key is the digest of the signature at this index with some of its letters in lower
    /// case, where Table 261 states upper case.
    WrongCase(usize),
    /// The key is the digest of no signature the caller passed.
    Unmatched,
}

impl Vri {
    /// Which of `keys` — each signature's [`vri_key`], in the caller's order — this VRI's key is.
    ///
    /// The caller hashes each signature once for all of a store's VRIs, since both counts are the
    /// file's to choose and a digest reads the whole of a signature.
    ///
    /// Computed rather than assumed: the key is a claim the file makes, and a key naming no
    /// signature of the file, or one spelled in the wrong case, is a fact about the store a person
    /// is owed rather than a VRI to attribute to whichever signature was nearest.
    #[must_use]
    pub fn names(&self, keys: &[String]) -> VriSubject {
        let mut lower = None;
        for (index, key) in keys.iter().enumerate() {
            if *key == self.signature_digest {
                return VriSubject::Signature(index);
            }
            if lower.is_none() && key.eq_ignore_ascii_case(&self.signature_digest) {
                lower = Some(index);
            }
        }
        lower.map_or(VriSubject::Unmatched, VriSubject::WrongCase)
    }
}

impl SecurityStore {
    /// Whether the document carries any validation material at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.certificates.is_empty()
            && self.revocation_lists.is_empty()
            && self.ocsp_responses.is_empty()
            && self.validation_information.is_empty()
    }

    /// The revocation material this store holds, read as RFC 5280 and RFC 6960 structures.
    ///
    /// Everything in `/CRLs` and `/OCSPs`, and not a `/VRI`'s selection of them: Table 262 says a
    /// VRI's arrays are a subset — "\[e]ach stream shall reference a CRL that is an entry in the
    /// CRLs array in the DSS dictionary" — and §12.8.4.3 says the selection exists "for
    /// optimisation or to remove ambiguity" rather than to narrow what is applicable. Applying the
    /// whole store can only widen what is covered, and every answer is still checked against the
    /// path's own keys.
    #[must_use]
    pub fn material(&self) -> crate::revocation::Material<'_> {
        let crls: Vec<&[u8]> = self.revocation_lists.iter().map(AsRef::as_ref).collect();
        let ocsps: Vec<&[u8]> = self.ocsp_responses.iter().map(AsRef::as_ref).collect();
        crate::revocation::Material::read(&crls, &ocsps)
    }
}

/// §12.8.4.3's `/DSS`, read.
///
/// Each stream object is decoded once however many arrays name it, and every reference to it
/// shares that one decode (review 2499's G02, ADR 6006): Table 262 makes a VRI's arrays "an entry
/// in the" store's own, so naming one stream many times is the shape the clause describes, and it
/// may not cost a decode per name. Each decode stops at [`der::MAX_VALUE`] and the store's total
/// at [`MAX_STORE_BYTES`] (G03, ADR 6007); what either bound stopped is named in
/// [`SecurityStore::refused`].
#[must_use]
pub fn security_store(document: &Document) -> SecurityStore {
    let Ok(catalog) = document.catalog() else {
        return SecurityStore::default();
    };
    let dss = document.get_key(&catalog, "DSS");
    let Some(dss) = dss.as_dict() else {
        return SecurityStore::default();
    };
    let mut reading = Reading::new(document);
    let mut store = SecurityStore {
        certificates: reading.streams(dss, "Certs"),
        revocation_lists: reading.streams(dss, "CRLs"),
        ocsp_responses: reading.streams(dss, "OCSPs"),
        ..SecurityStore::default()
    };
    if let Some(vri) = document.get_key(dss, "VRI").as_dict() {
        for (key, value) in vri.iter() {
            if key.as_bytes() == b"Type" {
                continue;
            }
            if store.validation_information.len() >= MAX_STORE_ENTRIES {
                reading
                    .refused
                    .push(StoreRefusal::MoreEntriesThanRead { key: "VRI" });
                break;
            }
            let Some(entry) = document.resolve(value).as_dict().cloned() else {
                continue;
            };
            let certificates = reading.streams(&entry, "Cert");
            let revocation_lists = reading.streams(&entry, "CRL");
            let ocsp_responses = reading.streams(&entry, "OCSP");
            let timestamp = reading.timestamp(&entry);
            store.validation_information.push(Vri {
                signature_digest: String::from_utf8_lossy(key.as_bytes()).into_owned(),
                certificates,
                revocation_lists,
                ocsp_responses,
                created: document
                    .get_key(&entry, "TU")
                    .as_string()
                    .map(|bytes| String::from_utf8_lossy(bytes).into_owned()),
                timestamp,
            });
        }
    }
    store.refused = reading.refused;
    store
}

/// Why one stream of the store was not taken, remembered per object so a second reference to it
/// costs no second decode.
#[derive(Debug, Clone, Copy)]
enum Declined {
    /// [`StoreRefusal::StreamNotDecodable`].
    NotDecodable,
    /// [`StoreRefusal::PastTheValueBound`].
    PastTheValueBound,
}

impl Declined {
    /// The refusal this is, at `key[index]`.
    const fn at(self, key: &'static str, index: usize) -> StoreRefusal {
        match self {
            Self::NotDecodable => StoreRefusal::StreamNotDecodable { key, index },
            Self::PastTheValueBound => StoreRefusal::PastTheValueBound { key, index },
        }
    }
}

/// One read of the store: each object's decode, the bytes and references spent, and what was
/// refused.
struct Reading<'d> {
    document: &'d Document,
    /// Each referenced stream object's decode, or why there is none, by object.
    decoded: HashMap<ObjectId, Result<Arc<[u8]>, Declined>>,
    /// Decoded bytes held, against [`MAX_STORE_BYTES`].
    held: usize,
    /// References read, against [`MAX_STORE_REFERENCES`].
    references: usize,
    refused: Vec<StoreRefusal>,
}

impl<'d> Reading<'d> {
    fn new(document: &'d Document) -> Self {
        Self {
            document,
            decoded: HashMap::new(),
            held: 0,
            references: 0,
            refused: Vec::new(),
        }
    }

    /// One Table 261 or Table 262 array of streams, decoded, with what would not decode named.
    fn streams(&mut self, dict: &Dictionary, key: &'static str) -> Vec<Arc<[u8]>> {
        let document = self.document;
        let entries = document.get_key(dict, key);
        let Some(entries) = entries.as_array() else {
            return Vec::new();
        };
        if entries.len() > MAX_STORE_ENTRIES {
            self.refused.push(StoreRefusal::MoreEntriesThanRead { key });
        }
        let mut read = Vec::new();
        for (index, entry) in entries.iter().take(MAX_STORE_ENTRIES).enumerate() {
            if self.references >= MAX_STORE_REFERENCES {
                self.refused.push(StoreRefusal::MoreEntriesThanRead { key });
                break;
            }
            self.references = self.references.saturating_add(1);
            let resolved = document.resolve(entry);
            let Some(stream) = resolved.as_stream() else {
                self.refused.push(StoreRefusal::NotAStream { key, index });
                continue;
            };
            let object = match entry {
                Object::Reference(object) => Some(*object),
                _ => None,
            };
            match self.decode(object, stream) {
                Some(Ok(bytes)) => read.push(bytes),
                Some(Err(declined)) => self.refused.push(declined.at(key, index)),
                None => {
                    self.refused.push(StoreRefusal::PastTheStoreBound { key });
                    break;
                }
            }
        }
        read
    }

    /// A VRI's `/TS`, "a stream containing" a timestamp token (Table 262), under the same memo
    /// and bounds as the arrays; `None` where it is absent or was not taken, which is named.
    fn timestamp(&mut self, entry: &Dictionary) -> Option<Arc<[u8]>> {
        let value = entry.get("TS")?;
        if self.references >= MAX_STORE_REFERENCES {
            self.refused
                .push(StoreRefusal::MoreEntriesThanRead { key: "TS" });
            return None;
        }
        self.references = self.references.saturating_add(1);
        let resolved = self.document.resolve(value);
        let stream = resolved.as_stream()?;
        let object = match value {
            Object::Reference(object) => Some(*object),
            _ => None,
        };
        match self.decode(object, stream) {
            Some(Ok(bytes)) => Some(bytes),
            Some(Err(declined)) => {
                self.refused.push(declined.at("TS", 0));
                None
            }
            None => {
                self.refused
                    .push(StoreRefusal::PastTheStoreBound { key: "TS" });
                None
            }
        }
    }

    /// `stream`'s decode, once per `object`: the remembered answer where this read already has
    /// one, and otherwise a decode under [`der::MAX_VALUE`] charged to [`MAX_STORE_BYTES`].
    /// `None` where the store's total is spent, without decoding.
    fn decode(
        &mut self,
        object: Option<ObjectId>,
        stream: &Stream,
    ) -> Option<Result<Arc<[u8]>, Declined>> {
        if let Some(known) = object.and_then(|object| self.decoded.get(&object)) {
            return Some(known.clone());
        }
        if self.held >= MAX_STORE_BYTES {
            return None;
        }
        let answer = match self.document.decoded_within(stream, der::MAX_VALUE) {
            // The document's memo may hand back a decode it already held whatever its length,
            // so the bound is checked here too.
            Ok(decoded) if decoded.data.len() > der::MAX_VALUE => Err(Declined::PastTheValueBound),
            Ok(decoded) => Ok(decoded.data),
            Err(StreamRefusal::Filter {
                why: pdf_syntax::filter::FilterRefusal::TooLarge { .. },
                ..
            }) => Err(Declined::PastTheValueBound),
            Err(_) => Err(Declined::NotDecodable),
        };
        if let Ok(bytes) = &answer {
            self.held = self.held.saturating_add(bytes.len());
        }
        if let Some(object) = object {
            self.decoded.insert(object, answer.clone());
        }
        Some(answer)
    }
}

/// Where one of §12.8.4's material streams is, as the object the store names.
///
/// §12.8.5.3 is what makes a *location* worth reading beside the bytes: a later timestamp has to
/// cover the material proving the earlier authority's path, and covering something is a statement
/// about where in the file it sits. [`crate::timestamp::chain`] is the reader, and
/// [`security_store_entries`] is how it asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoreEntry {
    /// The Table 261 key whose array the entry was in.
    pub key: &'static str,
    /// Which entry of that array.
    pub index: usize,
    /// The object the array names.
    ///
    /// Table 261 makes each entry "an indirect reference to streams", so an entry written as a
    /// direct object names no object at all and is not here.
    pub object: ObjectId,
}

impl StoreEntry {
    /// The object number, which is what a cross-reference table is keyed by.
    #[must_use]
    pub const fn number(&self) -> u32 {
        self.object.number
    }
}

/// The objects §12.8.4.3's three material arrays name, in the order they name them.
///
/// The counterpart of [`security_store`] for a caller that needs *where* rather than *what*. It
/// reads no stream and decodes nothing, so a document whose store will not decode still answers
/// here — which is the point: §12.8.5.3's coverage question is about the file's layout and is
/// answerable whether or not the material inside reads.
#[must_use]
pub fn security_store_entries(document: &Document) -> Vec<StoreEntry> {
    let Ok(catalog) = document.catalog() else {
        return Vec::new();
    };
    let dss = document.get_key(&catalog, "DSS");
    let Some(dss) = dss.as_dict() else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    for key in ["Certs", "CRLs", "OCSPs"] {
        let array = document.get_key(dss, key);
        let Some(array) = array.as_array() else {
            continue;
        };
        for (index, entry) in array.iter().take(MAX_STORE_ENTRIES).enumerate() {
            if let Object::Reference(object) = entry {
                entries.push(StoreEntry {
                    key,
                    index,
                    object: *object,
                });
            }
        }
    }
    entries
}
