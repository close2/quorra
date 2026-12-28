//! §7.6: the security handler a document reads under and writes under.
//!
//! Authentication against a password, the permissions the handler states, and the cipher applied
//! to an object read from the file or to one written into an update.

use std::collections::{BTreeSet, HashSet};
use std::sync::{Arc, OnceLock, RwLock};
use std::thread::ThreadId;

use super::{Credentials, Document, read, write};
use crate::crypt::{Encryption, Method, Permissions, StreamFilter, UnboundPermissions};
use crate::error::{SyntaxError, SyntaxResult};
use crate::object::{Dictionary, Name, Object, ObjectId, Stream};
use crate::secret::Secret;
use crate::shared_bytes::SharedBytes;
use crate::write::Unexpanded;
use crate::xref::Location;

/// Which document-level metadata stream §7.6.4.2's Table 21 `/EncryptMetadata` exempts (ADR 3718).
#[derive(Clone, Copy)]
enum Metadata {
    /// The one the file's own catalog names, asked only when a stream's `/Type` makes it a
    /// candidate.
    AsRead,
    /// The one the catalog an update writes names, which the update's caller worked out.
    Written(Option<ObjectId>),
}

/// What an object that §7.6.2 leaves out of the cipher holds of the trailer's two entries that the
/// clause names: "\[t]he values for the ID entry in the trailer" and "\[a]ny strings in an Encrypt
/// dictionary".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum InTheClear {
    /// The encryption dictionary.
    Encrypt,
    /// A string of that dictionary, or a crypt filter with such strings, under a number of its own.
    /// §7.6.2 has them be direct objects; one that is not is a string the key was made of.
    OfEncrypt,
    /// The file identifier, or one of its two strings.
    Identifier,
}

/// The strings that Table 21 puts in the encryption dictionary, each read on the way to the key.
const STRINGS_OF_ENCRYPT: [&str; 5] = ["O", "U", "OE", "UE", "Perms"];

/// Whether `object` is a string.
fn is_a_string(object: &Object) -> bool {
    matches!(object, Object::String(_))
}

/// Whether `object` is a dictionary.
fn is_a_dictionary(object: &Object) -> bool {
    matches!(object, Object::Dictionary(_))
}

/// How deep [`same_value`] follows an encryption dictionary: `/CF`, a crypt filter in it, and that
/// filter's `/Recipients` array with its strings (ISO 32000-2 §7.6.6's Tables 20, 25 and 27), and one
/// more.
const NESTED_IN_ENCRYPT: usize = 5;

/// Whether two objects of two documents state one value, their references followed in each.
///
/// A value nested past `depth` is not looked at and answers `false`.
fn same_value(one: (&Document, &Object), other: (&Document, &Object), depth: usize) -> bool {
    let Some(below) = depth.checked_sub(1) else {
        return false;
    };
    let (first, second) = (one.0.resolve(one.1), other.0.resolve(other.1));
    let nested =
        |mine: &Object, theirs: &Object| same_value((one.0, mine), (other.0, theirs), below);
    match (&first, &second) {
        (Object::Dictionary(mine), Object::Dictionary(theirs)) => {
            mine.iter().count() == theirs.iter().count()
                && mine.iter().all(|(key, value)| {
                    theirs
                        .iter()
                        .any(|(named, stated)| named == key && nested(value, stated))
                })
        }
        (Object::Array(mine), Object::Array(theirs)) => {
            mine.len() == theirs.len()
                && mine
                    .iter()
                    .zip(theirs.iter())
                    .all(|(mine, theirs)| nested(mine, theirs))
        }
        (mine, theirs) => mine == theirs,
    }
}

impl Document {
    /// Reads the trailer's `/Encrypt` entry and derives the file encryption key.
    ///
    /// Runs while `self.encryption` is still `None`, which is what keeps §7.6.2's second
    /// exception — "Any strings in an Encrypt dictionary" — true of the dictionary this
    /// reads. Anything else loaded along the way is dropped from the cache afterwards,
    /// because it was read before there was a key.
    ///
    /// A password opens a standard handler's document (§7.6.4) and a recipient a public-key
    /// handler's (§7.6.5); each handler reads the one that is its own. The key of another
    /// revision of the file opens either, where that one is encrypted as this one is.
    pub(super) fn authenticate(&mut self, credentials: Credentials<'_>) -> SyntaxResult<()> {
        let Some(entry) = self.trailer().get("Encrypt").cloned() else {
            return Ok(());
        };
        let resolved = self.resolve_in_the_clear(&entry, InTheClear::Encrypt, is_a_dictionary);
        let Some(dict) = resolved.as_dict().cloned() else {
            // A trailer naming an `/Encrypt` that is not a dictionary tells us the file is
            // encrypted and refuses to say how. Treating it as plaintext would draw a page
            // of noise while reporting nothing, and §7.6.2 is what forbids reading the
            // absence of a *readable* dictionary as the absence of the entry:
            //
            // > Encryption-related information shall be stored in a document's encryption
            // > dictionary, which shall be the value of the Encrypt entry in the do cument's
            // > trailer dictionary (see "Table 15 -Entries in the file trailer dictionary").
            // > The absence of this entry from the trailer dictionary means that a PDF
            // > processor shall consider the document to be not encrypted.
            //
            // The entry is present here, so the second sentence does not apply and the file
            // has said it is encrypted.
            //
            // **The sentence names what arrived**, because the three ways to reach this line
            // are different facts about the file and a refusal that cannot tell them apart is
            // a measurement of nothing: an entry of the wrong type outright, a reference to an
            // object the file does not define — §7.3.10's null object, which is what a trailer
            // pointing at an unparseable `6 0 obj` yields — and a stream where a dictionary
            // belongs. `PDFBOX-4352-0.pdf` is the corpus's witness of the middle one, and
            // until this sentence carried the type nothing distinguished it from the first.
            let named = entry.as_reference().map_or_else(String::new, |id| {
                format!(" ({} {} R)", id.number, id.generation)
            });
            return Err(SyntaxError::UnsupportedEncryption {
                detail: format!(
                    "the trailer states /Encrypt{named} and it resolves to {}, where \
                     §7.6.2 puts the encryption dictionary",
                    resolved.type_name()
                ),
            });
        };

        self.keep_the_dictionarys_strings(&dict);

        // §7.6.4.3.2 step (e) wants "the first element of the file's file identifier array",
        // which §7.6.2 also names as the one string the trailer never encrypts.
        let stated = self.trailer().get("ID").cloned();
        // not a repair: a trailer that states no `/ID` leads nowhere, and `ENCRYPTION_ID_MISSING`
        // below says so.
        let stated = stated.map_or(Object::Null, |entry| {
            self.resolve_in_the_clear(&entry, InTheClear::Identifier, |object| {
                matches!(
                    object.as_array(),
                    Some([
                        Object::String(_) | Object::Reference(_),
                        Object::String(_) | Object::Reference(_),
                        ..
                    ])
                )
            })
        });
        for item in stated.as_array().unwrap_or_default().iter().take(2) {
            self.resolve_in_the_clear(item, InTheClear::Identifier, is_a_string);
        }
        let stated_id_first = crate::serialize::permanent_identifier(self);
        let id_unstated = stated_id_first.is_none();
        let id_first = stated_id_first.unwrap_or_else(|| {
            self.record_repair(
                &crate::repair::ENCRYPTION_ID_MISSING,
                crate::repair::Site::WholeFile,
            );
            Vec::new()
        });

        // Table 21 makes `/R`, `/O`, `/U` and `/P` required of the standard handler, an integer,
        // two strings and an integer; `Encryption::new` reads one that is absent or of another
        // type as its zero, which is a repair — `/P` read as 0 states permissions (2194-T06).
        // Table 20 makes `/V` required of every handler, an integer, and `Encryption::new` reads
        // one that is absent or of another type as 0, the undocumented algorithm.
        let integer = |key| self.get_key(&dict, key).as_integer().is_some();
        let string = |key| self.get_key(&dict, key).as_string().is_some();
        let standard =
            self.get_key(&dict, "Filter").as_name().map(Name::as_bytes) == Some(&b"Standard"[..]);
        if !integer("V")
            || (standard && !(integer("R") && integer("P") && string("O") && string("U")))
        {
            self.record_repair(
                &crate::repair::ENCRYPTION_ENTRY,
                crate::repair::Site::WholeFile,
            );
        }
        let mut passwords = vec![""];
        let mut recipient = None;
        match credentials {
            Credentials::Password(password) => passwords = vec![password],
            // The empty password stays the first, which §7.6.4.1 has tried before any other.
            Credentials::AnyOf(list) => passwords.extend(list.iter().map(Secret::reveal)),
            Credentials::Recipient(key) => recipient = Some(key),
            Credentials::KeyOf(_) => {}
        }
        let encryption = match credentials {
            Credentials::KeyOf(open) => open.key_for(self, &dict, &id_first),
            _ => None,
        };
        let encryption = match encryption {
            Some(encryption) => encryption,
            None => Encryption::new(&dict, &id_first, &passwords, recipient, &|object| {
                self.resolve(object)
            })?,
        };
        if matches!(credentials, Credentials::AnyOf(_)) {
            // One place on: the empty password was put before the list's own.
            self.opened_by_entry = encryption.opened_by().and_then(|at| at.checked_sub(1));
        }
        // Tables 20 and 21: a `/V` and `/R` the tables do not pair, read by the revision's own
        // rule (ADR 3985).
        if encryption.pairing_repaired() {
            self.record_repair(
                &crate::repair::ENCRYPTION_VERSION_REVISION,
                crate::repair::Site::WholeFile,
            );
        }
        // Step (e) is Algorithm 2's, which only revisions 2, 3 and 4 of the standard handler run:
        // revision 6's Algorithm 2.A and §7.6.5's public-key seed read no identifier.
        let revision = self.get_key(&dict, "R").as_integer();
        self.key_hashed_no_identifier = id_unstated && standard && matches!(revision, Some(2..=4));
        // Everything read on the way to the key, the line above included, was read from ciphertext,
        // and what was decoded is a filter chain's opinion of bytes that were never plaintext.
        self.forget_what_was_read();
        write(&self.decoded).clear();
        self.encryption = Some(encryption);
        Ok(())
    }

    /// The value `stated` leads to, the object that holds it kept out of the cipher as `held` where
    /// it `is_one`.
    ///
    /// For the trailer's `/Encrypt` and `/ID`, before there is a key: ISO 32000-2 §7.6.2 encrypts
    /// neither "\[t]he values for the ID entry in the trailer" nor "\[a]ny strings in an Encrypt
    /// dictionary". Table 15 has an encrypted file state its identifier directly, and one stated
    /// through a reference is read as the clear strings it is: decrypted, it would be another
    /// identifier than the key was made of, and an update stating that one could not be opened
    /// (ADR 10531).
    ///
    /// The clause names values and strings, not whatever stands where one was expected. So an entry
    /// that leads to a page's content or to a field exempts neither, and the object is decrypted
    /// and written as any other is.
    fn resolve_in_the_clear(
        &mut self,
        stated: &Object,
        held: InTheClear,
        is_one: impl Fn(&Object) -> bool,
    ) -> Object {
        let Some(named) = stated.as_reference() else {
            return stated.clone();
        };
        let (place, value) = self.place_of(named);
        if is_one(&value) {
            self.in_the_clear.entry(place.number).or_insert(held);
        }
        value
    }

    /// Keeps out of the cipher what the encryption dictionary `dict` states through references: its
    /// strings ([`STRINGS_OF_ENCRYPT`]), and the `/Recipients` of a public-key handler (Table 23)
    /// and of its crypt filters (Table 27).
    ///
    /// ISO 32000-2 §7.6.2 has a string there be a direct object. The key is made of one stated
    /// otherwise as it is written, so a copy of the file that states it decrypted is one no
    /// password opens (ADR 10531).
    fn keep_the_dictionarys_strings(&mut self, dict: &Dictionary) {
        for key in STRINGS_OF_ENCRYPT {
            if let Some(stated) = dict.get(key) {
                self.resolve_in_the_clear(stated, InTheClear::OfEncrypt, is_a_string);
            }
        }
        let mut holders = vec![dict.clone()];
        let filters = dict.get("CF").map(|filters| self.resolve(filters));
        if let Some(Object::Dictionary(filters)) = filters {
            for (_, filter) in filters.iter() {
                let states_recipients = |filter: &Object| {
                    filter
                        .as_dict()
                        .is_some_and(|filter| filter.get("Recipients").is_some())
                };
                let filter =
                    self.resolve_in_the_clear(filter, InTheClear::OfEncrypt, states_recipients);
                holders.extend(filter.as_dict().cloned());
            }
        }
        for holder in holders {
            let Some(stated) = holder.get("Recipients") else {
                continue;
            };
            let recipients = self.resolve_in_the_clear(stated, InTheClear::OfEncrypt, |object| {
                is_a_string(object) || object.as_array().is_some()
            });
            // not a repair: a value that is no array holds no element to read; a crypt filter's one
            //   string was read by the line above.
            for recipient in recipients.as_array().unwrap_or_default() {
                self.resolve_in_the_clear(recipient, InTheClear::OfEncrypt, is_a_string);
            }
        }
    }

    /// This document's key and filters for `revision`, another state of the file whose
    /// encryption dictionary is `dict` and whose first identifier is `id_first`, or `None` where it
    /// is not encrypted as this one is.
    ///
    /// The two dictionaries are compared with what their references name in each state, since an
    /// update may write a crypt filter again under the number the dictionary gives.
    fn key_for(&self, revision: &Self, dict: &Dictionary, id_first: &[u8]) -> Option<Encryption> {
        let encryption = self.encryption.as_ref()?;
        let entry = self.resolve(self.trailer().get("Encrypt")?);
        // not a repair: a file that states no identifier is hashed with none, as `authenticate`
        // hashes it and logs it.
        let same_identifier =
            crate::serialize::permanent_identifier(self).unwrap_or_default() == id_first;
        let same = |(mine, theirs): (&Object, &Object)| {
            same_value((self, mine), (revision, theirs), NESTED_IN_ENCRYPT)
        };
        (same_identifier && same((&entry, &Object::Dictionary(dict.clone()))))
            .then(|| encryption.clone())
    }

    /// Table 22's access permissions, or `None` when the document is not encrypted.
    ///
    /// Nothing here enforces them; see [`Permissions`] for why that is the clause's own
    /// arrangement rather than an omission.
    #[must_use]
    pub fn permissions(&self) -> Option<Permissions> {
        self.encryption.as_ref().map(Encryption::permissions)
    }

    /// Why a revision 6 document's permissions are the plaintext `/P` rather than the `/Perms`
    /// block §7.6.4.3.3 step (f) verifies under the file encryption key, or `None` where the
    /// block verified, the handler writes none, or the document is not encrypted.
    ///
    /// The document opens either way (A953, ADR 3309); this is what a reader is told so that
    /// the step's failure is never silent.
    #[must_use]
    pub fn unbound_permissions(&self) -> Option<UnboundPermissions> {
        self.encryption
            .as_ref()
            .and_then(Encryption::unbound_permissions)
    }

    /// The credential this document was opened without, where it opened with no file encryption
    /// key: `None` where it is not encrypted or its key was authorized at the open.
    ///
    /// ISO 32000-2 §7.6.6 Table 25's `/AuthEvent` decides when a key is asked for:
    ///
    /// > The event that shall be used to trigger the authorization that is required to access file
    /// > encryption keys used by this filter. If authorization fails, the event shall fail.
    ///
    /// A document whose only encrypted content is reached through a filter stating `EFOpen` opens
    /// when the default password authenticates nothing, and every stream that filter protects
    /// refuses as [`crate::StreamRefusal::DecryptionFailed`]. The event that wants the key is then
    /// the embedded file's access, and this is what a viewer asks so that it can obtain the
    /// authorization there — opening the same bytes again with what a person supplied — rather
    /// than reporting a stream that did not decode.
    #[must_use]
    pub fn key_withheld(&self) -> Option<crate::Credential> {
        self.encryption.as_ref().and_then(Encryption::withheld)
    }

    /// Which password of the list [`Self::open_with_passwords`] was given opened the document, by
    /// its place in the list, or `None` where none was asked for: the document is not encrypted, or
    /// the empty password opened it.
    #[must_use]
    pub const fn opened_by_entry(&self) -> Option<usize> {
        self.opened_by_entry
    }

    /// Returns `true` if the document carries an `/Encrypt` dictionary.
    #[must_use]
    pub fn is_encrypted(&self) -> bool {
        self.encryption.is_some()
    }

    /// The weakest cipher the document's own handler encrypts anything under, or `None` where it
    /// carries no `/Encrypt` dictionary or every filter is `Identity` — what a whole copy kept
    /// under that handler is protected by, for a host to name (ADR 4331).
    #[must_use]
    pub fn handler_cipher(&self) -> Option<crate::HandlerCipher> {
        self.encryption
            .as_ref()
            .and_then(Encryption::handler_cipher)
    }

    /// Resolves `object` as a stream reached in `role`: [`Self::resolve`], told where the
    /// reference came from.
    ///
    /// ISO 32000-2 §7.6.6 Table 20's `/EFF` governs "embedded file streams that do not have
    /// their own crypt filter specifier", and Table 44 makes such a stream's `/Type`
    /// "(Optional)", so an untyped stream is an embedded file stream only if a file
    /// specification's `/EF` or `/RF` names it (Table 43). Answering that for a stream reached by
    /// number alone takes a pass over every indirect object (ADR 3234). A stream reached in one
    /// of [`StreamRole`]'s roles is not one Table 43 names, so in a document whose `/EFF` departs
    /// from `/StmF` it takes `/StmF` without the pass, and page one is decided without reading
    /// the rest of the file (ADR 3241).
    ///
    /// The role is recorded before the stream is loaded, and it decides only where the stream is
    /// not already in the cache. A file naming one stream in a role and from `/EF` both has
    /// written one ciphertext for two filters, so one of the two readings is noise whichever is
    /// taken; ADR 3241 states the choice.
    ///
    /// Every role answers the same; the caller names its role so that the claim can be checked
    /// against Table 43 where it is made.
    #[must_use]
    pub fn resolve_as(&self, object: &Object, role: StreamRole) -> Object {
        self.reached_as(object, role);
        self.resolve(object)
    }

    /// Records that `object`, where it is a reference, was reached in `role`, for a caller that
    /// resolves it later; see [`Self::resolve_as`].
    ///
    /// Nothing is recorded where the answer cannot depend on it: a document that is not
    /// encrypted, or whose `/EFF` names `/StmF`'s method.
    pub fn reached_as(&self, object: &Object, _role: StreamRole) {
        if let Object::Reference(id) = object
            && self.encryption.as_ref().is_some_and(|encryption| {
                encryption.embedded_file_method() != encryption.stream_method()
            })
        {
            write(&self.embedded_files.reached_in_role).insert(id.number);
        }
    }

    /// [`Self::get_key`] for a value reached in `role`; see [`Self::resolve_as`].
    #[must_use]
    pub fn get_key_as(&self, dict: &Dictionary, key: &str, role: StreamRole) -> Object {
        dict.get(key)
            .map_or(Object::Null, |object| self.resolve_as(object, role))
    }

    /// Whether the pass over every indirect object that finds the embedded file streams (ADR
    /// 3234) has run on this document.
    ///
    /// The pass is the one cost of §7.6.6's `/EFF` that grows with the file, so it is a report:
    /// page one reaches its streams in roles that decide their filter without it (ADR 3241),
    /// and this is what a test of that asks.
    #[must_use]
    pub fn embedded_file_streams_collected(&self) -> bool {
        self.embedded_files.found.get().is_some()
    }

    /// Applies §7.6.2 to one freshly parsed indirect object.
    pub(super) fn decrypt_object(&self, id: ObjectId, object: Object) -> Object {
        let Some(encryption) = self.encryption.as_ref() else {
            return self.undecryptable_in_the_clear(object);
        };
        // "Any strings in an Encrypt dictionary" are exempt. The dictionary is reached
        // through the trailer, as the other exempt entry's values are, "\[t]he values for the ID
        // entry in the trailer", so the objects those entries lead to are the whole of both.
        if self.in_the_clear.contains_key(&id.number) {
            return object;
        }
        self.decrypt_value(encryption, id, object)
    }

    /// A stream of a document with no encryption dictionary whose `/Crypt` filter names a crypt
    /// filter, marked `decryption_failed` as an encrypted document marks it (ADR 3283).
    ///
    /// §7.4.10, Table 14's `/Name`:
    ///
    /// > The name shall correspond to an entry in the CF entry of the encryption dictionary
    ///
    /// or one of Table 26's standard names. A document with no encryption dictionary has no `/CF`,
    /// so every name but Table 26's `Identity` names a filter this document does not define —
    /// the name an encrypted document lacking it refuses through `Encryption::named_method`
    /// (ADR 3233). Passing the bytes through would hand a stream's ciphertext over as its data
    /// (trap 5). A missing `/Name` is §7.6.6's Identity and passes, as it does there.
    fn undecryptable_in_the_clear(&self, object: Object) -> Object {
        let Object::Stream(stream) = &object else {
            return object;
        };
        if !self.names_an_undefined_crypt_filter(&stream.dict) {
            return object;
        }
        Object::Stream(Arc::new(Stream {
            dict: stream.dict.clone(),
            data: SharedBytes::default(),
            decryption_failed: true,
        }))
    }

    /// Whether `dict`'s chain has a `/Crypt` stage whose `/Name` is not Table 26's, read in a
    /// document with no `/CF` to define it. See [`Self::undecryptable_in_the_clear`].
    fn names_an_undefined_crypt_filter(&self, dict: &Dictionary) -> bool {
        // Every stream of an unencrypted document passes here, so a `/Filter` that states no
        // `/Crypt` where it stands is answered without resolving the chain.
        let crypt = |object: &Object| {
            object
                .as_name()
                .is_some_and(|name| name.as_bytes() == b"Crypt")
        };
        let may_name_crypt = match dict.get("Filter") {
            None => false,
            Some(Object::Array(items)) => items
                .iter()
                .any(|item| crypt(item) || matches!(item, Object::Reference(_))),
            Some(Object::Reference(_)) => true,
            Some(other) => crypt(other),
        };
        if !may_name_crypt {
            return false;
        }
        // A chain Table 5 does not admit is refused by every decode by name (ADR 3274).
        let Ok(chain) = self.stated_chain(dict) else {
            return false;
        };
        chain
            .iter()
            .filter(|(name, _)| name == b"Crypt")
            .filter_map(|(_, parms)| parms.as_ref())
            .any(|parms| {
                self.get_key(parms, "Name")
                    .as_name()
                    .is_some_and(|name| !crate::crypt::is_standard_filter_name(name))
            })
    }

    /// Decrypts every string and stream inside one indirect object.
    ///
    /// Recursion is bounded by the parser: an object graph deeper than [`crate::parser::Limits::max_depth`]
    /// never reaches here, because it was refused at parse time.
    fn decrypt_value(&self, encryption: &Encryption, id: ObjectId, object: Object) -> Object {
        match object {
            Object::String(bytes) => Object::String(
                encryption
                    .decrypt_string(id, &bytes)
                    // A string whose ciphertext is malformed has no recoverable value, and
                    // handing back the ciphertext would put binary noise into text
                    // extraction — a wrong answer dressed as a right one.
                    .unwrap_or_else(|| {
                        self.record_repair(
                            &crate::repair::DECRYPTION_FAILED,
                            crate::repair::Site::Object(id),
                        );
                        Vec::new()
                    })
                    .into(),
            ),
            Object::Array(items) => Object::Array(
                items
                    .iter()
                    .map(|item| self.decrypt_value(encryption, id, item.clone()))
                    .collect(),
            ),
            Object::Dictionary(dict) => {
                Object::Dictionary(self.decrypt_dict(encryption, id, &dict))
            }
            Object::Stream(stream) => {
                let dict = if self.is_cross_reference_stream(&stream.dict) {
                    // §7.5.8.2 exempts the strings of the cross-reference stream dictionary
                    // that Tables 5, 15 and 17 define (Issue #784, published on
                    // pdf-issues.pdfa.org), and only those. That dictionary is the trailer, so
                    // its `/ID` is also §7.6.2's first exception.
                    let mut out = Dictionary::new();
                    for (key, value) in stream.dict.iter() {
                        let value = if is_defined_cross_reference_key(key.as_bytes()) {
                            value.clone()
                        } else {
                            self.decrypt_value(encryption, id, value.clone())
                        };
                        out.insert(key.clone(), value);
                    }
                    out
                } else {
                    self.decrypt_dict(encryption, id, &stream.dict)
                };
                let filter = self.stream_filter(encryption, id, &stream.dict, Metadata::AsRead);
                let decrypted = encryption.decrypt_stream(&filter, id, &stream.data);
                let decryption_failed = decrypted.is_none();
                if decryption_failed {
                    self.record_repair(
                        &crate::repair::DECRYPTION_FAILED,
                        crate::repair::Site::Object(id),
                    );
                }
                let data = decrypted.map_or_else(SharedBytes::default, SharedBytes::from);
                Object::Stream(Arc::new(Stream {
                    dict,
                    data,
                    decryption_failed,
                }))
            }
            other => other,
        }
    }

    /// Decrypts a dictionary's values, honouring §7.6.2's signature exception.
    fn decrypt_dict(&self, encryption: &Encryption, id: ObjectId, dict: &Dictionary) -> Dictionary {
        let signature = is_signature_dictionary(dict);
        let mut out = Dictionary::new();
        for (key, value) in dict.iter() {
            let decrypted = if signature && key.as_bytes() == b"Contents" {
                value.clone()
            } else {
                self.decrypt_value(encryption, id, value.clone())
            };
            out.insert(key.clone(), decrypted);
        }
        out
    }

    /// Whether this file's key hashed a first file identifier its trailer does not state, which
    /// §7.5.6's update cannot keep (`write::UpdateError::UnstatedIdentifier`).
    pub(crate) const fn key_hashed_no_identifier(&self) -> bool {
        self.key_hashed_no_identifier
    }

    /// This document's security handler for a whole copy whose first file identifier is
    /// `id_first`, and the encryption dictionary that copy states (ADR 4219).
    ///
    /// The dictionary is the document's own, every value direct, with `/U` restated where
    /// Algorithm 2 step (e) made the key depend on the identifier
    /// ([`Encryption::for_identifier`]). Table 20's values "shall not be encrypted", so it is
    /// carried as the reader holds it. `Ok(None)` for a document with no encryption dictionary,
    /// and for one whose handler cannot be carried: opened without a key, or a public-key crypt
    /// filter with a key of its own.
    ///
    /// # Errors
    ///
    /// [`Unexpanded`] where the dictionary cannot be made direct within [`Expansion`]'s bounds: a
    /// reference cycle, a nest deeper than [`MAX_EXPANSION_DEPTH`], or more than
    /// [`MAX_EXPANSION_NODES`] values (ADR 8413).
    pub(crate) fn fresh_handler(
        &self,
        id_first: &[u8],
    ) -> Result<Option<(Encryption, Dictionary)>, Unexpanded> {
        let Some(encryption) = self.encryption.as_ref() else {
            return Ok(None);
        };
        let Some((rekeyed, user_entry)) = encryption.for_identifier(id_first) else {
            return Ok(None);
        };
        let Some(stated) = self.trailer().get("Encrypt") else {
            return Ok(None);
        };
        let Object::Dictionary(mut dictionary) = Expansion::new(self).direct(stated, 0)? else {
            return Ok(None);
        };
        if let Some(user_entry) = user_entry {
            dictionary.insert(Name::new(&b"U"[..]), Object::String(user_entry.into()));
        }
        Ok(Some((rekeyed, dictionary)))
    }

    /// Applies §7.6.2 to one indirect object on the way *out*, for §7.5.6's writer.
    ///
    /// The mirror of [`Self::decrypt_object`], and deliberately the same three decisions:
    /// which strings the clause exempts, which method a stream's own dictionary selects, and
    /// which object number is the encryption dictionary's. Writing those rules a second time
    /// beside the writer would be two statements of one clause, and the one place they can
    /// disagree is the one place a file becomes unreadable by its own producer.
    ///
    /// `metadata` is the document-level metadata stream as the *update* names it — its catalog
    /// may be one the update rewrites to name a packet the source did not have — because Table
    /// 21's `/EncryptMetadata` exempts the stream a reader of the updated file finds there, and
    /// that reader decides from the catalog it reads (ADR 3718).
    ///
    /// Returns `None` when the cipher refuses — a document opened without a key, or a key
    /// length no method accepts — and when the object is a string the key was made of. The caller turns that into a named error rather than
    /// writing plaintext into an encrypted file, which would produce objects every reader
    /// including this one decrypts into noise.
    pub(crate) fn encrypt_for_update(
        &self,
        id: ObjectId,
        object: &Object,
        metadata: Option<ObjectId>,
    ) -> Option<Object> {
        let Some(encryption) = self.encryption.as_ref() else {
            return Some(object.clone());
        };
        match self.in_the_clear.get(&id.number) {
            // §7.6.2's "Any strings in an Encrypt dictionary", which is why an update may
            // rewrite one — it goes out exactly as it came in.
            Some(InTheClear::Encrypt) if is_a_dictionary(object) => return Some(object.clone()),
            // The key is made of it as the file has it: a reader of the update finds no key in
            // another, encrypted or not.
            Some(InTheClear::OfEncrypt) => {
                return (self.get(id) == *object).then(|| object.clone());
            }
            // The update's trailer states the identifier directly, so what is written here is a
            // value like any other, and its reader decrypts it.
            Some(InTheClear::Encrypt | InTheClear::Identifier) | None => {}
        }
        self.encrypt_value(encryption, id, object, Metadata::Written(metadata))
    }

    /// Encrypts every string and stream inside one indirect object.
    fn encrypt_value(
        &self,
        encryption: &Encryption,
        id: ObjectId,
        object: &Object,
        metadata: Metadata,
    ) -> Option<Object> {
        match object {
            Object::String(bytes) => {
                Some(Object::String(encryption.encrypt_string(id, bytes)?.into()))
            }
            Object::Array(items) => items
                .iter()
                .map(|item| self.encrypt_value(encryption, id, item, metadata))
                .collect::<Option<Arc<[_]>>>()
                .map(Object::Array),
            Object::Dictionary(dict) => self
                .encrypt_dict(encryption, id, dict, metadata)
                .map(Object::Dictionary),
            Object::Stream(stream) => {
                let mut dict = if self.is_cross_reference_stream(&stream.dict) {
                    // The same exemption as `decrypt_value`'s, Issue #784's three tables.
                    let mut out = Dictionary::new();
                    for (key, value) in stream.dict.iter() {
                        let value = if is_defined_cross_reference_key(key.as_bytes()) {
                            value.clone()
                        } else {
                            self.encrypt_value(encryption, id, value, metadata)?
                        };
                        out.insert(key.clone(), value);
                    }
                    out
                } else {
                    self.encrypt_dict(encryption, id, &stream.dict, metadata)?
                };
                let filter = self.stream_filter(encryption, id, &stream.dict, metadata);
                let data = encryption.encrypt_stream(&filter, id, &stream.data)?;
                // §7.3.8.2's `/Length` is "[t]he number of bytes from the beginning of the
                // line following the keyword stream to the last byte just before the keyword
                // endstream" — the encoded form as it sits in the file — and AES makes that
                // longer than the plaintext by an initialisation vector and a pad. A file
                // whose `/Length` still described the plaintext would end the stream inside
                // its own ciphertext.
                dict.insert(
                    Name::new(&b"Length"[..]),
                    // not a repair: the length of this reader's own decrypted bytes, not a value
                    // the file states.
                    Object::Integer(i64::try_from(data.len()).unwrap_or(i64::MAX)),
                );
                Some(Object::Stream(Arc::new(Stream {
                    dict,
                    data: SharedBytes::from(data),
                    decryption_failed: false,
                })))
            }
            other => Some(other.clone()),
        }
    }

    /// Encrypts a dictionary's values, honouring §7.6.2's signature exception.
    fn encrypt_dict(
        &self,
        encryption: &Encryption,
        id: ObjectId,
        dict: &Dictionary,
        metadata: Metadata,
    ) -> Option<Dictionary> {
        let signature = is_signature_dictionary(dict);
        let mut out = Dictionary::new();
        for (key, value) in dict.iter() {
            let encrypted = if signature && key.as_bytes() == b"Contents" {
                value.clone()
            } else {
                self.encrypt_value(encryption, id, value, metadata)?
            };
            out.insert(key.clone(), encrypted);
        }
        Some(out)
    }

    /// Chooses the crypt filter for the data of the stream `id`.
    ///
    /// §7.6.6 states the `/Crypt` override; the two exclusions are Table 20's, in §7.6.2:
    ///
    /// > All streams in the document, except for cross-reference streams … or streams that
    /// > have a Crypt entry in their Filter array …, shall be decrypted by the security
    /// > handler, using this crypt filter.
    ///
    /// Two kinds of stream are decided by *which* stream they are rather than by what their
    /// dictionary says, because the clause names them that way:
    ///
    /// - **The document-level metadata stream**, the one Table 21's `/EncryptMetadata` leaves in
    ///   the clear. Algorithm 2's NOTE 1: "This provision pertains only to document-level XMP
    ///   metadata." A page's or an image's `/Type /Metadata` stream is encrypted like every
    ///   other, so the exemption asks whether `id` is the catalog's `/Metadata`.
    /// - **An embedded file stream** (§7.11.4), the one kind with a default of its own, Table
    ///   20's `/EFF`. Its `/Type` is "(Optional)" in Table 44, so what makes a stream one is the
    ///   file specification's `/EF` naming it, and an untyped stream is looked up in
    ///   [`Self::embedded_file_streams`] unless a caller reached it in a [`StreamRole`], which
    ///   Table 43 never gives an embedded file (ADR 3241). The order is the entry's own: it applies to embedded
    ///   file streams "that do not have their own crypt filter specifier", so the `/Crypt`
    ///   filter is asked first and `/EFF` decides what is left. §7.6.6's "related files ( RF )
    ///   shall use the same crypt filter as the embedded file ( EF )" holds because `/RF`'s
    ///   streams are found by the same lookup. ADR 3234.
    ///
    /// A `/Crypt` filter is returned by its name rather than its method, because under a
    /// public-key handler it may hold a key of its own (Table 27, [`StreamFilter`]).
    fn stream_filter(
        &self,
        encryption: &Encryption,
        id: ObjectId,
        dict: &Dictionary,
        metadata: Metadata,
    ) -> StreamFilter {
        let stream_type = self
            .get_key(dict, "Type")
            .as_name()
            .map(|name| name.as_bytes().to_vec());
        match stream_type.as_deref() {
            // A cross-reference stream has to be readable before any key exists, so it is
            // never encrypted.
            Some(b"XRef") => return StreamFilter::Method(Method::Identity),
            // Table 21's `/EncryptMetadata`, whose subject is §14.3.2's document-level
            // metadata stream and no other: the catalog's `/Metadata`, as the file is read or as
            // an update writes it.
            Some(b"Metadata")
                if !encryption.encrypt_metadata()
                    && self
                        .metadata_stream(metadata, id)
                        .is_some_and(|metadata| metadata.number == id.number) =>
            {
                return StreamFilter::Method(Method::Identity);
            }
            _ => {}
        }

        // §7.6.6: the `/Crypt` filter's own `/DecodeParms` names the filter to use, "if
        // missing, Identity is used".
        //
        // A chain Table 5 or §7.4.10 does not admit names no `/Crypt` stage here, and every decode
        // of the stream refuses it by name (`StreamRefusal::Chain`, ADRs 3274 and 3987), so which
        // method the bytes are decrypted under decides nothing a reader is given.
        // not a repair: a chain Table 5 does not admit is refused, and recorded as
        // `STREAM_DATA_UNDECODABLE`, by `stated_chain` itself (ADR 3477).
        let chain = self.stated_chain(dict).unwrap_or_default();
        if let Some((_, parms)) = chain.first().filter(|(name, _)| name == b"Crypt") {
            let named = parms
                .as_ref()
                .and_then(|parms| self.get_key(parms, "Name").as_name().cloned());
            return named.map_or(StreamFilter::Method(Method::Identity), StreamFilter::Named);
        }

        let embedded_file = match stream_type.as_deref() {
            Some(b"EmbeddedFile") => true,
            // Table 44: if present, the entry "shall be EmbeddedFile for an embedded file
            // stream", so a stream that states another type is taken at its word.
            Some(_) => false,
            // The lookup is a pass over the file, and it decides nothing where `/EFF` and
            // `/StmF` agree — which is every document that states no `/EFF`.
            // A stream reached in a role Table 43 does not give an embedded file is decided by
            // that role, and the pass is left for a stream reached in none (ADR 3241).
            None => {
                encryption.embedded_file_method() != encryption.stream_method()
                    && !read(&self.embedded_files.reached_in_role).contains(&id.number)
                    && self.embedded_file_streams(id)
            }
        };
        if embedded_file {
            return StreamFilter::Method(encryption.embedded_file_method());
        }

        StreamFilter::Method(encryption.stream_method())
    }

    /// Whether `dict` is a cross-reference stream's (§7.5.8), by Table 17's required `/Type`.
    fn is_cross_reference_stream(&self, dict: &Dictionary) -> bool {
        self.get_key(dict, "Type")
            .as_name()
            .is_some_and(|name| name.as_bytes() == b"XRef")
    }

    /// The document-level metadata stream `metadata` says to ask about, of the stream `asked`.
    fn metadata_stream(&self, metadata: Metadata, asked: ObjectId) -> Option<ObjectId> {
        match metadata {
            Metadata::AsRead => self.document_metadata(asked),
            Metadata::Written(written) => written,
        }
    }

    /// §14.3.2's document-level metadata stream: the one the catalog's `/Metadata` names
    /// (Table 29), as far as the question is whether it is `asked`.
    ///
    /// Both the trailer's `/Root` and the catalog's entry are followed through references (ISO
    /// 32000-2 §7.3.10), and the second no further than `asked`: that is the object being decrypted,
    /// which its own reading may not wait for.
    ///
    /// The catalog is a dictionary and is read through [`Document::get`]; a file whose `/Root`
    /// is the metadata stream itself meets `get`'s own guard against a load that reaches itself,
    /// reads null, and has no document-level metadata stream.
    fn document_metadata(&self, asked: ObjectId) -> Option<ObjectId> {
        let root = self.trailer().get("Root").and_then(Object::as_reference)?;
        let (_, catalog) = self.place_of(root);
        let mut named = catalog.as_dict()?.get("Metadata")?.as_reference()?;
        for _ in 1..super::MAX_REFERENCE_DEPTH {
            if named.number == asked.number {
                break;
            }
            let Object::Reference(next) = self.get(named) else {
                break;
            };
            named = next;
        }
        Some(named)
    }

    /// Whether the stream `id` is an embedded file stream: one a file specification's `/EF` or
    /// `/RF` names (§7.11.3 Table 43, §7.11.4).
    ///
    /// Decryption is one object at a time, and an embedded file stream is defined by the
    /// reference to it rather than by anything it says about itself, so the references are
    /// collected once, by [`Self::scan_embedded_file_streams`], the first time an untyped stream
    /// in a document whose `/EFF` departs from `/StmF` asks. ADR 3234 argues the design and
    /// prices it.
    ///
    /// A stream this question is asked of *while the scan runs on this thread* — one the scan
    /// itself has to read, such as an object stream with no `/Type` — is answered `false`, as
    /// before the scan existed: waiting would wait for itself.
    fn embedded_file_streams(&self, id: ObjectId) -> bool {
        let streams = &self.embedded_files;
        if let Some(found) = streams.found.get() {
            return found.contains(&id.number);
        }
        let me = std::thread::current().id();
        if !write(&streams.scanning).insert(me) {
            return false;
        }
        let found = streams
            .found
            .get_or_init(|| self.scan_embedded_file_streams());
        write(&streams.scanning).remove(&me);
        found.contains(&id.number)
    }

    /// Every object number a file specification's `/EF` or `/RF` names.
    ///
    /// Table 43's `/EF`: "If this entry is present, the Type entry is required and the file
    /// specification dictionary shall be indirectly referenced", so the file specifications are
    /// among the file's indirect objects and no deeper. Each is read as the file holds it,
    /// without decryption ([`Self::parse_plain_at`]): only names and references are wanted, which
    /// §7.6.2 never encrypts, and decrypting would ask the question this answers. `/EF`'s values
    /// are the embedded file streams; `/RF`'s are §7.11.4.2's related files arrays, whose second
    /// element of each pair "shall be an embedded file stream".
    fn scan_embedded_file_streams(&self) -> BTreeSet<u32> {
        let mut found = BTreeSet::new();
        let mut take = |value: &Object| {
            if let Object::Reference(stream) = value {
                found.insert(stream.number);
            }
        };
        // Each offset is read once, however many entries name it: a cross-reference stream of a
        // few kilobytes can name one offset 2^23 times (review 2490's N04, ADR 5606). The object
        // there is the one the table names at it — the entry for its own number — or none.
        let mut offsets_read = BTreeSet::new();
        for number in self.xref.object_numbers() {
            let object = match self.xref.location(number) {
                Some(Location::Offset(offset)) => {
                    if !offsets_read.insert(offset) {
                        continue;
                    }
                    self.parse_plain_dictionary_at(offset)
                        .filter(|(found, _)| {
                            self.xref.location(found.number) == Some(Location::Offset(offset))
                        })
                        .map(|(_, object)| object)
                }
                _ => self.plain_object(number),
            };
            let Some(Object::Dictionary(dict)) = object else {
                continue;
            };
            if let Some(Object::Dictionary(files)) = dict.get("EF").map(|ef| self.plain(ef)) {
                files.iter().for_each(|(_, value)| take(value));
            }
            if let Some(Object::Dictionary(related)) = dict.get("RF").map(|rf| self.plain(rf)) {
                for (_, value) in related.iter() {
                    if let Object::Array(pairs) = self.plain(value) {
                        pairs.iter().for_each(&mut take);
                    }
                }
            }
        }
        found
    }

    /// One indirect object as the file holds it, unless it is a stream at an offset: at an offset
    /// without decryption, or out of its object stream, whose members §7.6.2 already leaves
    /// alone. A stream is no file specification nor a value of one this pass reads, so its data is
    /// left unread (ADR 5606).
    fn plain_object(&self, number: u32) -> Option<Object> {
        match self.xref.location(number)? {
            Location::Offset(offset) => self
                .parse_plain_dictionary_at(offset)
                .filter(|(found, _)| found.number == number)
                .map(|(_, object)| object),
            Location::InStream { stream, .. } => {
                self.expand_object_stream(stream)?.get(&number).cloned()
            }
            Location::Supplied => self.supplied(number).map(|(_, object)| object),
        }
    }

    /// `value`, or the object it refers to as [`Self::plain_object`] reads it.
    fn plain(&self, value: &Object) -> Object {
        match value {
            // not a repair: §7.3.10 makes a reference to an object the table does not name null;
            // one that does not read here only goes unconsidered as an embedded file, and the
            // object itself is `Document::get`'s to recover or to record.
            Object::Reference(id) => self.plain_object(id.number).unwrap_or(Object::Null),
            other => other.clone(),
        }
    }
}

/// Where a caller reached a stream, in the roles that decide it is not an embedded file stream.
///
/// ISO 32000-2 Table 43 names the one route to an embedded file stream: a file specification's
/// `/EF`, and `/RF`'s related files arrays. Every variant here is another route, by the clause
/// that defines it, and a stream reached through one is decrypted under `/StmF` without the pass
/// over the file that finds `/EF`'s streams (`Document::resolve_as`, ADR 3241).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamRole {
    /// A page's `/Contents`, or an element of its array: §7.7.3.3 Table 31's content stream.
    PageContents,
    /// A resource dictionary's `/XObject`, `/Pattern` or `/Shading` entry (§7.8.3 Table 34): a
    /// form or image `XObject` (§8.10, §8.9.5), a tiling pattern (§8.7.3.1) or a stream shading
    /// (§8.7.4.5).
    Resource,
    /// A font descriptor's `/FontFile`, `/FontFile2` or `/FontFile3` (§9.8.1 Table 120): an
    /// embedded font program (§9.9).
    FontProgram,
    /// An appearance dictionary's `/N`, `/R` or `/D`, or a state of one (§12.5.5 Table 170): an
    /// appearance stream, which is a form `XObject`.
    Appearance,
    /// The stream a cross-reference entry of type 2 names (§7.5.8.3 Table 18): an object stream
    /// (§7.5.7).
    Objects,
}

/// The embedded file streams of one document, found once (see
/// `Document::embedded_file_streams`).
#[derive(Default)]
pub(super) struct EmbeddedFileStreams {
    /// Every object number a file specification's `/EF` or `/RF` names.
    found: OnceLock<BTreeSet<u32>>,
    /// The streams a caller reached in a role that is not an embedded file's, before they were
    /// loaded (`Document::resolve_as`).
    reached_in_role: RwLock<HashSet<u32>>,
    /// The threads running the scan now, so that a stream the scan reads does not wait for it.
    scanning: RwLock<HashSet<ThreadId>>,
}

/// Whether §7.6.2's fourth exception applies to this dictionary's `/Contents`.
///
/// > Any hexadecimal strings representing the value of the Contents key in a Signature
/// > dictionary
///
/// §12.8.1's Table 255 requires a signature's `/Contents` to be a hexadecimal string, so
/// the qualifier describes the value rather than narrowing the exception, and what has to
/// be recognised is the dictionary. A signature dictionary has no key of its own — both it
/// and a document time-stamp are reached from a form field's `/V` — so it is recognised by
/// what it says about itself.
///
/// **`/Type` is not the only thing that identifies one, and reading it as though it were cost
/// `issue17069.pdf` its signature value for as long as this predicate existed.** Table 255
/// makes the entry "(Optional if Sig; Required if `DocTimeStamp`)" and states "\[t]he default
/// value is: Sig ." — so a dictionary that omits it *is* a signature dictionary, and that
/// document is one: encrypted, with a `/ByteRange`, a `/Contents` and no `/Type` at all. The
/// exception did not apply, the 33 680-byte signature value went through the cipher, and what
/// came back was empty.
///
/// What identifies one with no `/Type` is what Table 255 requires of every signature carrying
/// a byte range digest: `/ByteRange`, "\[a]n array of pairs of integers", and `/Contents`, the
/// signature value. Nothing else in ISO 32000-2 has a `/ByteRange`.
pub(crate) fn is_signature_dictionary(dict: &Dictionary) -> bool {
    match dict
        .get("Type")
        .and_then(Object::as_name)
        .map(Name::as_bytes)
    {
        Some(b"Sig" | b"DocTimeStamp") => true,
        // A dictionary that says it is something else is taken at its word.
        Some(_) => false,
        None => {
            matches!(dict.get("ByteRange"), Some(Object::Array(_)))
                && matches!(dict.get("Contents"), Some(Object::String(_)))
        }
    }
}

/// Whether `key` is an entry of a cross-reference stream dictionary that §7.5.8.2 leaves
/// unencrypted: one Table 5 (every stream), Table 15 (the trailer) or Table 17 (the
/// cross-reference stream) defines.
///
/// ISO 32000-2 §7.5.8.2 as pdf-issues #784 corrects it — published on pdf-issues.pdfa.org after
/// the C&P TWG decided it on 2026-10-15, so the corrected text is the standard (ADR 3581, ADR
/// 3602): *all strings appearing in the cross-reference stream dictionary defined in* Table 5
/// (the entries common to all stream dictionaries), Table 15 (the file trailer's) and Table 17
/// (those specific to a cross-reference stream) *shall not be encrypted*. A private entry a
/// producer adds is in none of the three tables, so its strings are encrypted the way every
/// other string in the body is.
fn is_defined_cross_reference_key(key: &[u8]) -> bool {
    matches!(
        key,
        // Table 5.
        b"Length" | b"Filter" | b"DecodeParms" | b"F" | b"FFilter" | b"FDecodeParms" | b"DL"
        // Table 15.
        | b"Size" | b"Prev" | b"Root" | b"Encrypt" | b"Info" | b"ID"
        // Table 17 (its `/Size` and `/Prev` are Table 15's as well).
        | b"Type" | b"Index" | b"W"
    )
}

/// How deep [`Expansion::direct`] follows a value, references and direct nesting together: the
/// parser's own bound on a direct nest (`serialize::unsigning::MAX_FIELD_DEPTH` has the same
/// figure), so that every dictionary the parser admits is carried whole rather than cut.
pub(crate) const MAX_EXPANSION_DEPTH: usize = 256;

/// How many values [`Expansion::direct`] writes before it refuses: Tables 20, 21 and 27 name a few
/// dozen at most, so this bounds only a file that shares one object under itself again and again,
/// whose direct form doubles at every level (ADR 8413).
pub(crate) const MAX_EXPANSION_NODES: usize = 1 << 16;

/// An encryption dictionary made direct for a whole copy, held to a memory and a time budget
/// (`CLAUDE.md` principle 3; review 2471's M01, ADR 8413).
///
/// **A seen-set in two halves.** `on_path` holds the objects whose expansion is under way, so a
/// reference back to one of them is ISO 32000-2 §7.3.10's cycle, refused by name rather than
/// unrolled; `expanded` holds each object already made direct, so an object two keys share is
/// read and expanded once. What a shared object costs the *copy* is counted against
/// [`MAX_EXPANSION_NODES`] each time it is written, because the copy holds it twice.
struct Expansion<'a> {
    document: &'a Document,
    on_path: HashSet<ObjectId>,
    expanded: std::collections::HashMap<ObjectId, (Object, usize)>,
    nodes: usize,
}

impl<'a> Expansion<'a> {
    fn new(document: &'a Document) -> Self {
        Self {
            document,
            on_path: HashSet::new(),
            expanded: std::collections::HashMap::new(),
            nodes: 0,
        }
    }

    /// `value` with every reference inside it replaced by what it names.
    fn direct(&mut self, value: &Object, depth: usize) -> Result<Object, Unexpanded> {
        if depth >= MAX_EXPANSION_DEPTH {
            return Err(Unexpanded::Deeper {
                bound: MAX_EXPANSION_DEPTH,
            });
        }
        let deeper = depth.saturating_add(1);
        match value {
            Object::Reference(id) => self.object(*id, deeper),
            Object::Array(items) => {
                self.count(1)?;
                let mut out = Vec::with_capacity(items.len());
                for item in items.iter() {
                    out.push(self.direct(item, deeper)?);
                }
                Ok(Object::Array(out.into()))
            }
            Object::Dictionary(dict) => {
                self.count(1)?;
                let mut out = Dictionary::new();
                for (key, item) in dict.iter() {
                    out.insert(key.clone(), self.direct(item, deeper)?);
                }
                Ok(Object::Dictionary(out))
            }
            other => {
                self.count(1)?;
                Ok(other.clone())
            }
        }
    }

    /// The object `id` names, made direct once and reused wherever it is named again.
    fn object(&mut self, id: ObjectId, depth: usize) -> Result<Object, Unexpanded> {
        if let Some((done, size)) = self.expanded.get(&id) {
            let (done, size) = (done.clone(), *size);
            self.count(size)?;
            return Ok(done);
        }
        if !self.on_path.insert(id) {
            return Err(Unexpanded::Cycle { object: id });
        }
        let before = self.nodes;
        let resolved = self.document.resolve(&Object::Reference(id));
        let done = self.direct(&resolved, depth);
        self.on_path.remove(&id);
        let done = done?;
        let size = self.nodes.saturating_sub(before);
        self.expanded.insert(id, (done.clone(), size));
        Ok(done)
    }

    fn count(&mut self, nodes: usize) -> Result<(), Unexpanded> {
        self.nodes = self.nodes.saturating_add(nodes);
        if self.nodes > MAX_EXPANSION_NODES {
            return Err(Unexpanded::Larger {
                bound: MAX_EXPANSION_NODES,
            });
        }
        Ok(())
    }
}
