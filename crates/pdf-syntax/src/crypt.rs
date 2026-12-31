//! ISO 32000-2 §7.6, encryption: the standard security handler, and the public-key handler
//! `public_key` holds.
//!
//! # What is encrypted
//!
//! §7.6.2 states the rule and its exceptions:
//!
//! > Encryption applies to all strings and streams in the document's PDF file, with
//!
//! where Issue #783 (published on pdf-issues.pdfa.org) strikes `the following` and writes
//! *exceptions including the following ones:*, so the list is not exhaustive:
//!
//! > - The values for the ID entry in the trailer
//! > - Any strings in an Encrypt dictionary
//! > - Any strings that are inside streams such as content streams and compressed object
//! >   streams, which themselves are encrypted
//! > - Any hexadecimal strings representing the value of the Contents key in a Signature
//! >   dictionary
//!
//! All four are enforced in [`crate::document`], which is where an object's identity is
//! known; this module knows only how to turn ciphertext into plaintext given that
//! identity. Two further exclusions come from Table 20 rather than §7.6.2 — a
//! cross-reference stream is never encrypted, and a stream naming its own crypt filter
//! through a `/Crypt` entry in its `/Filter` array overrides `/StmF`.
//!
//! # What this handler does and does not implement
//!
//! Implemented: the standard security handler (`/Filter /Standard`) at revisions 2, 3, 4, 5
//! and 6 — every revision Table 21 lists — over `/V` 1, 2, 4 and 5, with the `V2`, `AESV2`
//! and `AESV3` crypt filter methods of Table 25 and the `Identity` filter of Table 26. And
//! §7.6.5's public-key security handler, `/SubFilter` `adbe.pkcs7.s3`, `s4` and `s5`, over the
//! same ciphers, for a reader whose certificate and private key a host supplied
//! ([`RecipientKey`]); `public_key` says what it reads and what it refuses.
//!
//! # Revision 5, and why reading it is not a departure from principle 5
//!
//! Table 21 says of `/R` 5: "Shall not be used. This value was used by a deprecated
//! proprietary Adobe extension." **That sentence binds a writer**, which is the only party
//! that chooses an `/R` value; a reader meets the value or does not. Two more of the
//! standard's own sentences settle the rest. §7.6.4.1 ends "Use of security handler
//! revisions 1, 2, 3, 4 and 5 is deprecated in PDF 2.0", so revision 5 is deprecated in
//! exactly the company of the three revisions this module has always read. And §7.6.4.1
//! states a requirement *about* revision 5 rather than a silence: "If a security handler of
//! revision 4 or 5 is specified, the standard security handler shall support crypt filters
//! (see 7.6.6, "Crypt filters")."
//!
//! What the standard does not state for revision 5 is the key retrieval, and its authority
//! is named where the code is: the **Adobe Supplement to ISO 32000-1, `BaseVersion` 1.7,
//! `ExtensionLevel` 3**, which is the "deprecated proprietary Adobe extension" Table 21 points
//! at. Its Algorithm 3.2a is ISO 32000-2 §7.6.4.3.3's Algorithm 2.A with §7.6.4.3.4's
//! iterated hash replaced by a single SHA-256; `authenticate_aes256` is that one
//! substitution and nothing else. The data encryption is not the extension's at all —
//! Table 20's `/V` 5 entry sends it to §7.6.3.3's Algorithm 1.A with a 256-bit key, which is
//! what this module already ran for revision 6.
//!
//! **The supplement is read** (ADR 0829), and every step of Algorithm 3.2a agrees with what a
//! reading of §7.6.4.3.3 produces — the three sections
//! of `/O` and `/U`, both validations, both key unwraps, the `/Perms` block — and so does the
//! one step ADR 0820 singled out as resting on a reading alone and as disagreeing with pdf.js
//! and Apache `PDFBox`: the password preparation `utf8_password` does. It rests on the
//! extension's own sentence.
//!
//! ADR 0820 records which steps rest on a normative sentence and which on evidence.
//!
//! Refused, each with a named reason rather than a guess:
//!
//! - **A public-key recipient whose key is transported or agreed by an algorithm RFC 5652's
//!   recipient kinds do not name with a certificate, or by one `pdf_pki::enveloped` does not
//!   implement** — each named there by its object identifier. All seven of §7.6.5.3's ciphers for
//!   the enveloped data, the four deprecated ones included, are opened (ADRs 2809, 3157).
//! - **`/CFM /None`**, which Table 25 defines as "The application shall not decrypt data
//!   but shall direct the input stream to the security handler for decryption": there is
//!   no such handler here.
//! - **A revision 4 password containing a character `PDFDocEncoding` has no code for**, which
//!   §7.6.4.3.2 step (a) requires the password to be converted to. That is the encoding's own
//!   limit rather than this crate's: there are no bytes to hash. Every other character is
//!   converted through the whole of Annex D Table D.3, which [`crate::text_string()`] holds.

use std::collections::BTreeMap;

use aes::cipher::block_padding::Pkcs7;
use aes::cipher::{
    BlockCipherDecrypt, BlockCipherEncrypt, BlockModeDecrypt, BlockModeEncrypt, KeyInit, KeyIvInit,
    StreamCipher,
};
use aes::{Aes128, Aes256};
use sha2::Digest;

use crate::error::{SyntaxError, SyntaxResult};
use crate::object::{Dictionary, Name, Object, ObjectId};

mod public_key;

pub use public_key::RecipientKey;
pub(crate) use public_key::file_key as recipients_file_key;

/// The padding string of §7.6.4.3.2 step (a), reproduced from the clause.
///
/// A password shorter than 32 bytes is extended from the front of this string, and an
/// empty password — the default user password every reader tries first (§7.6.4.1) — is
/// replaced by the whole of it.
const PAD: [u8; 32] = [
    0x28, 0xBF, 0x4E, 0x5E, 0x4E, 0x75, 0x8A, 0x41, 0x64, 0x00, 0x4E, 0x56, 0xFF, 0xFA, 0x01, 0x08,
    0x2E, 0x2E, 0x00, 0xB6, 0xD0, 0x68, 0x3E, 0x80, 0x2F, 0x0C, 0xA9, 0xFE, 0x64, 0x53, 0x69, 0x7A,
];

/// The AES block size, in bytes.
///
/// §7.6.3.1 fixes it at sixteen, and Errata Collection 3 rewrote the sentence that does so —
/// Issue #542, `/State` `Review` `Accepted`, invisible to `doc/md/` because the conversion
/// dropped the sponsored copy's markup (ADR 0252, ADR 0253). The 2020 wording rounded the
/// ciphertext "up to a multiple of the block size, which is fixed to always be 16 bytes"; the
/// amended wording adds the case that decides [`aes_cbc_encrypt`]'s arithmetic — the length is
/// rounded up "except in the case where the length of the data is an exact multiple of the
/// block size, in which case it is increased to the next higher multiple of the block size" —
/// and moves the sixteen into a sentence of its own. That is PKCS#7's whole-extra-block pad,
/// which this file has always written and always stripped: it was derivable before the erratum
/// from the surviving sentence two paragraphs below, "the pad is present when M is evenly
/// divisible by 16; it contains 16 bytes of 0x10".
pub(crate) const AES_BLOCK: usize = 16;

/// The name §7.6.4.1 gives the standard security handler's own crypt filter.
///
/// > The support shall be limited to the Identity crypt filter … and crypt filters named
/// > StdCF whose dictionaries contain an AuthEvent value of DocOpen .
///
/// A reader takes whatever name a file states; a writer has one to choose, and this is the one
/// the clause permits a revision 6 handler to be limited to.
pub(crate) const STANDARD_CRYPT_FILTER: &[u8] = b"StdCF";

/// How one crypt filter transforms data — ISO 32000-2 §7.6.6 Table 25's `/CFM`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Method {
    /// Table 26's `Identity`: "Input data shall be passed through without any processing."
    Identity,
    /// `V2`: Algorithm 1 with RC4.
    Rc4,
    /// `AESV2`: Algorithm 1 with AES-128 in CBC mode.
    AesV2,
    /// `AESV3`: Algorithm 1.A with AES-256 in CBC mode.
    AesV3,
}

/// When a crypt filter's key has to be authorized for — ISO 32000-2 §7.6.6 Table 25's
/// `/AuthEvent`.
///
/// > The event that shall be used to trigger the authorization that is required to access file
/// > encryption keys used by this filter. If authorization fails, the event shall fail.
///
/// Two values, and the second is why this type exists: a filter that encrypts only an attachment
/// can say so, and a document whose own strings and streams need no key then opens without one
/// while the attachment stays locked. §7.6.6's body paragraph names it —
///
/// > AuthEvent can also be EFOpen … which indicates the presence of an embedded file that is
/// > encrypted with a crypt filter that may be different from the crypt filters used by default
/// > to encrypt strings and streams in the document
///
/// — and Table 25 states the other side: for `DocOpen`, which is also the entry's default,
/// authorization shall be required when a document is opened. An entry whose two values produced
/// the same behaviour would be an entry nobody had implemented, which is the argument ADR 1040
/// makes at length.
///
/// # What `doc/md/` lost, and where the rest of the row is
///
/// The conversion cut Table 25's `EFOpen` row down to its last word and dropped the final four
/// words of the sentence about `/StmF` and `/StrF`, so neither can be quoted from `doc/md/` and
/// both are paraphrased here and below rather than quoted. `mutool draw -F text -o -
/// doc/ISO_32000-2_sponsored_EC3.pdf 106` prints the cell whole: the `EFOpen` row says
/// authorization shall be required when accessing embedded files, and the sentence ends by
/// requiring the reader to behave as if the value is `DocOpen`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AuthEvent {
    /// `DocOpen`, and the entry's default: the key is wanted when the document is opened.
    DocOpen,
    /// `EFOpen`: the key is wanted when an embedded file is accessed, and not before.
    EfOpen,
}

impl AuthEvent {
    /// Table 25's `/AuthEvent`, defaulted.
    ///
    /// A name that is neither of the two the table lists takes `DocOpen` along with the absent
    /// entry, for two reasons that agree. It is the entry's stated default, and it is the
    /// conservative direction: the worst a wrongly-assumed `DocOpen` can do is ask for a password
    /// that turns out not to have been needed, where a wrongly-assumed `EFOpen` would open a
    /// document whose key the clause says shall have been obtained first. Table 25 states no
    /// "report that the file is encrypted with an unsupported algorithm" for this entry the way
    /// it does for `/CFM`, so nothing here refuses a file over it.
    fn read(entry: &Dictionary, resolve: &dyn Fn(&Object) -> Object) -> Self {
        let name = entry.get("AuthEvent").map(resolve);
        match name.as_ref().and_then(Object::as_name).map(Name::as_bytes) {
            Some(b"EFOpen") => Self::EfOpen,
            _ => Self::DocOpen,
        }
    }
}

/// Table 22's access permissions, as granted to whoever opened the document.
///
/// Nothing in this crate enforces them — §7.6.4.1 is explicit that "There is nothing
/// inherent in PDF encryption that enforces the document permissions", and that a reader
/// "shall respect the intent of the document creator" instead. That is an obligation on
/// the parts of the application that copy, print and edit, so the flags are carried up to
/// them rather than acted on here.
///
/// **Something up there reads them at last**: `pdf_model::restriction` turns these into what a
/// document asserts about one *operation*, and `viewer_core` decides what its reader does with
/// that. Which is why [`Self::revision`] is here: the flags cannot be read without it.
#[expect(
    clippy::struct_excessive_bools,
    reason = "Table 22 is a flag word of independent permissions, and naming each one is \
              the whole point; a state machine would model a relationship the clause does \
              not have"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Permissions {
    /// The document was opened with the owner password, which §7.6.4.1 says "should allow
    /// full (owner) access". Every other field is then advisory.
    pub owner: bool,
    /// Table 21's `/R`, because Table 22's meanings depend on it. §7.6.4.2:
    ///
    /// > Which bits shall be meaningful, and in some cases how they shall be interpreted,
    /// > shall depend on the security handler's revision number (specified in the encryption
    /// > dictionary's R entry).
    ///
    /// Four of Table 22's positions — 9, 11 and 12, and the finer reading of 3 — are marked
    /// "(Security handlers of revision 3 or greater)", so a consumer that acted on
    /// [`Self::fill_forms`] without this would read a *reserved* bit of a revision 2 word as a
    /// grant: the reserved positions "must be 1", so at revision 2 bit 9 is set in every file
    /// that conforms. The clause's own example says what that costs — "assuming revision 2 of
    /// the security handler, the value -44 permits printing and copying but disallows
    /// modifying the contents and annotations" — and -44 has bit 9 set.
    pub revision: u8,
    /// Bit 3: print the document.
    pub print: bool,
    /// Bit 4: modify the contents.
    pub modify: bool,
    /// Bit 5: copy or extract text and graphics.
    ///
    /// Table 22 adds that "for the limited purpose of providing this content to assistive
    /// technology, a PDF reader should behave as if this bit was set to 1".
    pub copy: bool,
    /// Bit 6: add or modify annotations and fill in form fields.
    pub annotate: bool,
    /// Bit 9: fill in existing form fields even if [`Self::annotate`] is clear.
    pub fill_forms: bool,
    /// Bit 11: assemble the document — insert, rotate or delete pages.
    pub assemble: bool,
    /// Bit 12: print at a quality from which a faithful digital copy could be made.
    pub print_faithfully: bool,
}

impl Permissions {
    /// Reads Table 22's flag word, §7.6.4.2.
    ///
    /// > PDF readers shall ignore all flags other than those at bit positions 3, 4, 5, 6,
    /// > 9, 10, 11, and 12.
    ///
    /// Bit 10 is read and discarded: Table 22 says it "Not used ... PDF readers shall
    /// ignore this bit".
    ///
    /// Every bit is read as the file wrote it, and the revision it has to be read *with* is
    /// kept beside it rather than folded in: what a position means at revision 2 is a
    /// question about the operation being asked about, and `pdf_model::restriction` is where
    /// an operation is named.
    fn from_flags(p: i64, owner: bool, revision: u8) -> Self {
        // Table 22 numbers bits from 1, and the NOTE under Table 21 says the value "is
        // always specified as a negative integer" because the reserved high bits are 1 —
        // so the sign of the PDF integer carries no meaning and the low 32 bits do.
        #[expect(
            clippy::cast_sign_loss,
            clippy::cast_possible_truncation,
            reason = "§7.6.4.2: the P entry 'shall be interpreted as an unsigned 32-bit \
                      quantity', so reinterpreting the low 32 bits is the clause's own \
                      instruction rather than a lossy conversion"
        )]
        let bits = p as u32;
        let bit = |position: u32| {
            position
                .checked_sub(1)
                .is_some_and(|shift| bits >> shift & 1 == 1)
        };
        Self {
            owner,
            revision,
            print: bit(3),
            modify: bit(4),
            copy: bit(5),
            annotate: bit(6),
            fill_forms: bit(9),
            assemble: bit(11),
            print_faithfully: bit(12),
        }
    }
}

/// A document's file encryption key and the crypt filters that use it.
#[derive(Debug, Clone)]
pub(crate) struct Encryption {
    /// The file encryption key: 5 to 16 bytes for §7.6.3.2's Algorithm 1, 32 for
    /// §7.6.3.3's Algorithm 1.A. Empty when [`Self::withheld`] names a credential.
    key: Vec<u8>,
    /// The credential that did not authenticate, where the document opened without its key.
    ///
    /// `Some` only for a document none of whose own strings and streams are encrypted, which
    /// §7.6.6 lets us display without a key; anything that *is* encrypted then refuses until the
    /// credential named here is supplied at the event its crypt filter's `/AuthEvent` names.
    withheld: Option<Credential>,
    /// Which of the passwords [`Self::new`] was given authenticated, by its place among them.
    opened_by: Option<usize>,
    /// Table 20's `/StmF`, resolved to a method.
    stream: Method,
    /// Table 20's `/StrF`, resolved to a method.
    string: Method,
    /// The key the strings are under where it is not [`Self::key`]: a public-key handler's
    /// `/StrF` naming a filter other than `/StmF`'s, with recipient lists of its own (Table 27).
    string_key: Option<Vec<u8>>,
    /// Table 20's `/EFF`, resolved to a method, falling back to `/StmF` where it is absent.
    embedded_file: Method,
    /// Table 20's `/CF`, so that a stream's own `/Crypt` filter can name one.
    filters: BTreeMap<Name, Method>,
    /// Table 27's second case: the crypt filters a public-key handler's document reaches only from
    /// a stream's `/Crypt` decode parameters, each with a recipient list and so a key of its own.
    /// `None` where the reader is not among that filter's recipients, so that each stream it
    /// protects refuses on its own (§7.6.6). Empty under the standard handler.
    own_keys: BTreeMap<Name, Option<Vec<u8>>>,
    /// Table 21's `/EncryptMetadata`.
    encrypt_metadata: bool,
    /// Table 22's flags, and which password opened the document.
    permissions: Permissions,
    /// Why a revision 6 document's flags are its plaintext `/P` rather than its verified
    /// `/Perms` block, or `None` where the block verified or the handler writes none.
    unbound: Option<UnboundPermissions>,
    /// Whether the dictionary's `/V` and `/R` are a pair Tables 20 and 21 do not give, read by
    /// the rule [`version_and_revision`] names for it (ADR 3985).
    pairing_repaired: bool,
    /// Algorithm 2's inputs other than the identifier, where the key is a hash of them: a
    /// standard handler at revision 2, 3 or 4, opened with a password. `None` at revisions 5 and
    /// 6 and under the public-key handler, whose keys read no identifier.
    legacy: Option<Legacy>,
}

/// What §7.6.4.3.2's Algorithm 2 hashed besides step (e)'s identifier, kept so that the same key
/// can be derived again from a different identifier ([`Encryption::for_identifier`], ADR 4219).
///
/// The padded user password is the one input no dictionary entry states. Where the owner
/// password opened the file it is the password Algorithm 7 unwrapped from `/O`, which is what the
/// key was derived from in either case. It is no more than the key it derives is: both open
/// every object of the file.
#[derive(Clone)]
struct Legacy {
    /// Algorithm 2 step (a)'s padded user password.
    padded_user: [u8; 32],
    /// Table 21's `/R`.
    revision: i64,
    /// Algorithm 2's `n`, in bytes.
    length: usize,
    /// Table 21's `/O`, step (c), which no identifier enters (Algorithm 3).
    owner_entry: Vec<u8>,
    /// Table 21's `/P`, step (d).
    flags: i64,
    /// Table 21's `/EncryptMetadata`, step (f).
    encrypt_metadata: bool,
}

impl std::fmt::Debug for Legacy {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The password is left out of every debug print, as the key's holder would want it.
        formatter
            .debug_struct("Legacy")
            .field("revision", &self.revision)
            .field("length", &self.length)
            .finish_non_exhaustive()
    }
}

/// Why a revision 6 document's permissions are not bound to its file encryption key.
///
/// §7.6.4.3.3 step (f) is the one place a revision 6 file's key is checked once it has been
/// unwrapped from `/UE` or `/OE`: the 16-byte `/Perms` string is decrypted under the file
/// encryption key, and the step says to "Verify that bytes 9-11 of the result are the characters
/// "a", "d", "b"." Where that fails the document is still opened, under the `/P`
/// written in the clear beside it (A953, ADR 3309), and this is what a reader is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnboundPermissions {
    /// The encryption dictionary has no `/Perms` string, which Table 21 requires at revision 6.
    Absent,
    /// The `/Perms` string is shorter than the 16-byte block Algorithm 10 writes.
    Short,
    /// The block decrypts without the "adb" marker under the retrieved key.
    Unverified,
}

/// The weakest cipher a document's own handler encrypts anything under, as a reader is told it
/// (ADR 4331): what a whole copy kept under that handler is protected by (`crate::write::fresh_copy`).
///
/// §7.6.6 Table 25's `/CFM` lists the methods a crypt filter may name, and marks two of them:
///
/// > V2 ( Deprecated in PDF 2.0 )
///
/// for RC4, and
///
/// > AESV2 ( PDF 1.6; deprecated in PDF 2.0 )
///
/// for 128-bit AES in CBC mode; Table 20 says the same of the handlers without crypt filters,
/// "Values less than 5 for the V entry are deprecated in PDF 2.0". `AESV3` is the one method left
/// undeprecated. A document whose filters differ is named by its weakest, because that is what a
/// reader of the copy could lose first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandlerCipher {
    /// §7.6.3.2's Algorithm 1 with RC4, under a file encryption key of `key_bits` bits.
    Rc4 {
        /// The file encryption key's length in bits: 40 at revision 2, up to 128 after it.
        key_bits: u16,
    },
    /// §7.6.3.2's Algorithm 1 with AES-128 in CBC mode (`AESV2`).
    Aes128,
    /// §7.6.3.3's Algorithm 1.A with AES-256 in CBC mode (`AESV3`).
    Aes256,
}

/// What a person supplies to authorize a security handler's key — the two handlers of ISO 32000-2
/// §7.6.4 and §7.6.5 ask for different things.
///
/// Named by [`crate::Document::key_withheld`] for a document that opened without its key because
/// no crypt filter wanted one at the document's opening (§7.6.6 Table 25's `EFOpen`), so that the
/// event that does want one — an embedded file's access — can ask for the right credential.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Credential {
    /// §7.6.4.1's user or owner password, for the standard security handler.
    Password,
    /// §7.6.5.1's certificate and private key, for a public-key security handler.
    Recipient,
}

impl HandlerCipher {
    /// Whether ISO 32000-2 marks this cipher "deprecated in PDF 2.0" (Table 25): RC4 and AES-128
    /// are, AES-256 is not.
    #[must_use]
    pub const fn deprecated(self) -> bool {
        !matches!(self, Self::Aes256)
    }
}

impl std::fmt::Display for HandlerCipher {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Rc4 { key_bits } => write!(formatter, "RC4 with a {key_bits}-bit key"),
            Self::Aes128 => formatter.write_str("AES-128"),
            Self::Aes256 => formatter.write_str("AES-256"),
        }
    }
}

/// The crypt filter one stream's data is under (§7.6.6).
///
/// A stream that names no filter of its own takes a default of Table 20's — `/StmF`, or `/EFF`
/// for an embedded file — which is a method under the document's key. One whose `/Crypt` decode
/// parameters name a filter is kept by that name, because under a public-key handler the filter
/// may carry its own recipient list and decrypt under a key of its own (Table 27).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StreamFilter {
    /// A method under the document's file encryption key.
    Method(Method),
    /// The filter a `/Crypt` decode parameters dictionary's `/Name` names.
    Named(Name),
}

impl Encryption {
    /// Authenticates each of `passwords` in turn against an encryption dictionary, up to the first
    /// that does, and derives the file encryption key.
    ///
    /// **The dictionary is read once however many there are**, so what a longer list costs is the
    /// revision's own hashes and no more ([`first_that_authenticates`], ADR 10238).
    ///
    /// `id_first` is the first element of the trailer's `/ID` array, which §7.6.4.3.2 step
    /// (e) feeds to the hash, and which is empty when the file has no `/ID`. `recipient` is
    /// what a public-key handler (§7.6.5) is opened with instead of `passwords`.
    ///
    /// # Errors
    ///
    /// [`SyntaxError::UnsupportedEncryption`] when the dictionary names a handler,
    /// revision or method this reader does not implement, and
    /// [`SyntaxError::PasswordRequired`] when it does but no password is either the user
    /// or the owner password; [`SyntaxError::RecipientRequired`] and
    /// [`SyntaxError::RecipientKey`] are the public-key handler's two.
    pub(crate) fn new(
        dict: &Dictionary,
        id_first: &[u8],
        passwords: &[&str],
        recipient: Option<&RecipientKey>,
        resolve: &dyn Fn(&Object) -> Object,
    ) -> SyntaxResult<Self> {
        let get = |key: &str| dict.get(key).map_or(Object::Null, resolve);
        let unsupported = |detail: String| SyntaxError::UnsupportedEncryption { detail };

        // Table 20: "Standard shall be the name of the built-in password-based security
        // handler." A public-key handler is known by its /SubFilter rather than its /Filter —
        // §7.6.5.2's NOTE names three handlers and "[p]ermitted values of the SubFilter entry"
        // are the three formats — and Table 20 makes /SubFilter the entry that "completely
        // specifies the format". Any other handler cannot be guessed at and is refused by name.
        let filter = get("Filter");
        let handler = filter.as_name().map_or_default(Name::as_bytes);
        if handler != b"Standard" {
            return match public_key::SubFilter::of(&get("SubFilter")) {
                Some(sub_filter) => Self::public_key(&get, sub_filter, recipient, resolve),
                None => Err(reject_non_standard_handler(&filter)),
            };
        }

        // not a repair: Table 20 requires `/V`; one absent or not an integer is read as 0 here and
        // logged as `ENCRYPTION_ENTRY` by `Document::authenticate` before this runs.
        let version = get("V").as_integer().unwrap_or(0);
        // not a repair: an absent or unreadable /R reads as 0, which the match below refuses by
        // name; no default is carried.
        let revision = get("R").as_integer().unwrap_or(0);
        let owner_entry = get("O").as_string().unwrap_or_default().to_vec();
        let user_entry = get("U").as_string().unwrap_or_default().to_vec();
        let mut flags = get("P").as_integer().unwrap_or(0);
        // Table 21: "meaningful only when the value of V is 4 or 5", default true.
        let mut encrypt_metadata = match get("EncryptMetadata") {
            Object::Boolean(value) if version >= 4 => value,
            _ => true,
        };

        // The revision decides everything below it, so a revision this handler does not
        // implement is refused here rather than after its consequences have been read.
        match revision {
            2..=6 => {}
            other => {
                return Err(unsupported(format!(
                    "/R {other} is not a revision §7.6.4 defines"
                )));
            }
        }

        let pairing = version_and_revision(version, revision, flags)?;

        let CryptFilters {
            stream,
            string,
            embedded_file,
            named: filters,
            key_at_open,
            ..
        } = crypt_filters(&get, version, Handler::Standard { revision }, resolve)?;

        let mut legacy = None;
        let length = match revision {
            2..=4 => legacy_key_length(revision, &get, version, resolve)?,
            // Revisions 5 and 6 take no length: §7.6.4.3.3's key is 256 bits.
            _ => 0,
        };
        // not a repair: a decline: an absent `/OE` or `/UE` unwraps to no 32-byte key in
        // `file_key_from`, and the password is refused.
        let unwrapped = |key: &str| get(key).as_string().unwrap_or_default().to_vec();
        let (owner_key, user_key) = (unwrapped("OE"), unwrapped("UE"));
        let hashed = [&owner_entry[..], &user_entry[..], id_first];
        let authenticated = first_that_authenticates(passwords, &hashed, |password| {
            match revision {
                2..=4 => authenticate_legacy(&AuthenticateLegacy {
                    password,
                    revision,
                    length,
                    owner_entry: &owner_entry,
                    user_entry: &user_entry,
                    flags,
                    id_first,
                    encrypt_metadata,
                })
                .map(|(key, owner, kept)| {
                    legacy = Some(kept);
                    (key, owner)
                }),
                // Revisions 5 and 6 share Algorithm 2.A and differ only in the hash it calls,
                // which is the whole of what the ExtensionLevel 3 supplement changed.
                other => authenticate_aes256(
                    Aes256Hash::at(other),
                    password,
                    &owner_entry,
                    &user_entry,
                    &owner_key,
                    &user_key,
                ),
            }
        });

        // A password that authenticates nothing is fatal only if a key is wanted before the
        // document is open, and §7.6.6 Table 25's `/AuthEvent` is the entry that decides which
        // event wants it: "The event that shall be used to trigger the authorization that is
        // required to access file encryption keys used by this filter. If authorization fails,
        // the event shall fail." For the `EFOpen` value the event is the *embedded file's*, so
        // the body displays and the attachment refuses where "PDF readers and security handlers
        // shall treat any attempt to access a stream for which authorization has failed as an
        // error"; for `DocOpen`, which is the default, the event is this one.
        //
        // `auth-event-ef-open.pdf` and `encrypted-attachment.pdf` are the same shape but for that
        // entry — both write `/StmF /Identity /StrF /Identity` with a `StdCF` reaching only their
        // attachment, and neither authenticates against the default user password — and the answer
        // the clause gives is different for each: the first states `EFOpen` and opens, the second
        // states nothing and is a document waiting for a person. ADR 1040 argues it; the two files
        // are pdf.js's own pair for the distinction, which is why they differ in nothing else.
        let (opened_by, key, owner) = match authenticated {
            Ok((at, (key, owner))) => (Some(at), key, owner),
            Err(SyntaxError::PasswordRequired) if !key_at_open => (None, Vec::new(), false),
            Err(error) => return Err(error),
        };

        // §7.6.4.3.3 step (f) and §7.6.4.4.12's Algorithm 13. Only the AES-256 revisions
        // write the block, and where it is readable it outranks the plaintext entries beside
        // it. Revision 5's copy is the ExtensionLevel 3 supplement's Algorithm 3.2a step 7,
        // which the standard's Algorithm 13 restates unchanged, marker bytes and all;
        // `issue21579.pdf` is the witness that it decodes — its block gives back exactly the
        // `/P -1084` and the `/EncryptMetadata true` written in the clear beside it.
        //
        // Where the block does not verify, the document still opens under the plaintext `/P`
        // and `/EncryptMetadata` — the owner's answer to Q953 (A953, ADR 3309) — and at
        // revision 6, where Table 21 makes the entry "(Required if R is 6 (PDF 2.0 ))" and the
        // block is the only thing that checks a key unwrapped from `/UE` or `/OE`, the failure
        // is kept as [`UnboundPermissions`] so that a reader is told the flags are not bound to
        // the key. A document opened without a key has no block to verify and says nothing.
        let (block, unbound) = verified_perms(&key, revision, &get("Perms"));
        if let Some(block) = block {
            flags = i64::from(block.flags);
            encrypt_metadata = block.encrypt_metadata;
        }

        Ok(Self {
            withheld: key.is_empty().then_some(Credential::Password),
            opened_by,
            key,
            stream,
            string,
            embedded_file,
            filters,
            string_key: None,
            own_keys: BTreeMap::new(),
            encrypt_metadata,
            unbound,
            pairing_repaired: pairing == Pairing::Repaired,
            legacy,
            // The match above admits 2 to 6 and refuses everything else, so this conversion
            // cannot fail; `unwrap_or` names an impossible revision rather than panicking on
            // it, and 0 is a revision Table 22 gives no meaningful bit at all.
            permissions: Permissions::from_flags(
                flags,
                owner,
                // not a repair: the conversion cannot fail after the match above, as the comment
                // says; it is a bound, not a value the file states.
                u8::try_from(revision).unwrap_or_default(),
            ),
        })
    }

    /// The method Table 20's `/StmF` selects for a stream that names no filter of its own.
    pub(crate) fn stream_method(&self) -> Method {
        self.stream
    }

    /// The method Table 20's `/EFF` selects for an embedded file stream (§7.11.4).
    ///
    /// §7.6.2, Table 20:
    ///
    /// > If this entry is not present, and the embedded file stream does not contain a crypt
    /// > filter specifier, the stream shall be encrypted using the default stream crypt
    /// > filter specified by StmF .
    ///
    /// The second sentence is why the absent case is [`Self::stream_method`] rather than
    /// `Identity`: `/EFF` names a *departure* from the document's default, and a file that
    /// states none has its attachments encrypted like everything else.
    pub(crate) fn embedded_file_method(&self) -> Method {
        self.embedded_file
    }

    /// The method a `/Crypt` filter's `/Name` selects (§7.6.6, Table 14), or `None` where the
    /// name selects no filter.
    ///
    /// > The stream's DecodeParms entry shall contain a Crypt filter decode parameters
    /// > dictionary … whose Name entry specifies the particular crypt filter that shall be
    /// > used (if missing, Identity is used).
    ///
    /// Identity is the default for a *missing* name, and a missing name never reaches here.
    /// A name that is in neither `/CF` nor Table 26 breaks Table 20's "\[e]very crypt filter
    /// used in the document shall have an entry in this dictionary, except for the standard
    /// crypt filter names", and reading it as Identity would hand the stream's ciphertext out
    /// as its data with nothing said (trap 5) — the outcome [`crypt_filters`] refuses for
    /// `/StmF` by name. So it names no filter, and the stream it governs is refused where it is
    /// read, as §7.6.6's failed authorization is.
    ///
    /// `/V` 5's single method is not inferred for it as it is for `/StmF`: that row states how
    /// the document's default filters encrypt, and a `/Crypt` entry is exactly the stream that
    /// departs from them.
    pub(crate) fn named_method(&self, name: &Name) -> Option<Method> {
        if is_standard_filter_name(name) {
            return Some(Method::Identity);
        }
        self.filters.get(name).copied()
    }

    /// Whether Table 21's `/EncryptMetadata` leaves the document-level metadata stream in
    /// the clear.
    pub(crate) fn encrypt_metadata(&self) -> bool {
        self.encrypt_metadata
    }

    /// The credential that did not authenticate, where the document opened without its key.
    pub(crate) fn withheld(&self) -> Option<Credential> {
        self.withheld
    }

    /// Which of the passwords [`Self::new`] was given authenticated, by its place among them, or
    /// `None` where none did and under a public-key handler.
    pub(crate) fn opened_by(&self) -> Option<usize> {
        self.opened_by
    }

    /// The permissions Table 22 grants whoever opened the document.
    pub(crate) fn permissions(&self) -> Permissions {
        self.permissions
    }

    /// Why the permissions are the plaintext `/P` of a revision 6 document whose `/Perms`
    /// block did not verify, or `None`; see [`UnboundPermissions`].
    pub(crate) fn unbound_permissions(&self) -> Option<UnboundPermissions> {
        self.unbound
    }

    /// The weakest method any of Table 20's defaults or `/CF`'s filters names, as a
    /// [`HandlerCipher`]; `None` where every one is `Identity` and nothing is encrypted (ADR 4331).
    pub(crate) fn handler_cipher(&self) -> Option<HandlerCipher> {
        let strength = |method: Method| match method {
            Method::Identity => None,
            Method::Rc4 => Some(0),
            Method::AesV2 => Some(1),
            Method::AesV3 => Some(2),
        };
        let weakest = [self.stream, self.string, self.embedded_file]
            .into_iter()
            .chain(self.filters.values().copied())
            .filter_map(|method| strength(method).map(|rank| (rank, method)))
            .min_by_key(|(rank, _)| *rank)?
            .1;
        Some(match weakest {
            Method::Rc4 => HandlerCipher::Rc4 {
                // not a repair: Algorithm 2's `n` is at most sixteen bytes (Table 20's `/Length`
                // "shall be a multiple of 8, in the range 40 to 128"), so the product fits; it is
                // a bound, not a value the file states.
                key_bits: u16::try_from(self.key.len().saturating_mul(8)).unwrap_or(u16::MAX),
            },
            Method::AesV2 => HandlerCipher::Aes128,
            Method::AesV3 | Method::Identity => HandlerCipher::Aes256,
        })
    }

    /// Whether the dictionary's `/V` and `/R` were read under a stated repair, because Tables 20
    /// and 21 do not give the pair (ADR 3985).
    pub(crate) fn pairing_repaired(&self) -> bool {
        self.pairing_repaired
    }

    /// Decrypts one string or stream belonging to the indirect object `id`.
    ///
    /// Returns `None` when the data is structurally impossible for the method — an AES
    /// body with no room for its initialisation vector, a length that is not a whole
    /// number of blocks, or padding §7.6.3.1 says can be "unambiguously removed" and
    /// cannot. Handing back the ciphertext instead would put binary noise where the
    /// document's own bytes belong, which is the failure trap 5 exists to prevent.
    pub(crate) fn decrypt(&self, method: Method, id: ObjectId, data: &[u8]) -> Option<Vec<u8>> {
        if method != Method::Identity && self.withheld.is_some() {
            // §7.6.6: "PDF readers and security handlers shall treat any attempt to access
            // a stream for which authorization has failed as an error."
            return None;
        }
        decrypt_under(&self.key, method, id, data)
    }

    /// Decrypts one string belonging to the indirect object `id`, under `/StrF`'s method and
    /// `/StrF`'s key.
    pub(crate) fn decrypt_string(&self, id: ObjectId, data: &[u8]) -> Option<Vec<u8>> {
        match &self.string_key {
            Some(key) => decrypt_under(key, self.string, id, data),
            None => self.decrypt(self.string, id, data),
        }
    }

    /// [`Self::encrypt`] for one string, under the key [`Self::decrypt_string`] reads it with.
    pub(crate) fn encrypt_string(&self, id: ObjectId, data: &[u8]) -> Option<Vec<u8>> {
        match &self.string_key {
            Some(key) => encrypt_under(key, self.string, id, data),
            None => self.encrypt(self.string, id, data),
        }
    }

    /// [`Self::encrypt_with_iv`] for one string, under the key [`Self::decrypt_string`] reads it
    /// with.
    pub(crate) fn encrypt_string_with_iv(
        &self,
        id: ObjectId,
        iv: [u8; AES_BLOCK],
        data: &[u8],
    ) -> Option<Vec<u8>> {
        match &self.string_key {
            Some(key) => encrypt_under_with_iv(key, self.string, id, iv, data),
            None => self.encrypt_with_iv(self.string, id, iv, data),
        }
    }

    /// Decrypts one stream's data under the filter [`StreamFilter`] names: the document's key,
    /// or, for a filter with recipients of its own (Table 27), that filter's key — and where the
    /// reader is not one of them, nothing, which is §7.6.6's "treat any attempt to access a stream
    /// for which authorization has failed as an error". A name that selects no filter
    /// ([`Self::named_method`]) is nothing too.
    ///
    /// Either key goes through Algorithm 1 for `V2` and `AESV2`, which Table 25 has the reader
    /// "implicitly decrypt data with". §7.4.10's "the security handler shall decrypt the stream
    /// using the key as is" is about the handler's own decryption, `/CFM` `None` (ADR 9911).
    pub(crate) fn decrypt_stream(
        &self,
        filter: &StreamFilter,
        id: ObjectId,
        data: &[u8],
    ) -> Option<Vec<u8>> {
        match filter {
            StreamFilter::Method(method) => self.decrypt(*method, id, data),
            StreamFilter::Named(name) => {
                let method = self.named_method(name)?;
                match self.own_keys.get(name) {
                    Some(own) => decrypt_under(own.as_deref()?, method, id, data),
                    None => self.decrypt(method, id, data),
                }
            }
        }
    }

    /// [`Self::encrypt`] for one stream, under the key [`Self::decrypt_stream`] would read it
    /// with, so that a stream §7.5.6's writer re-emits stays readable by the recipients it had.
    pub(crate) fn encrypt_stream(
        &self,
        filter: &StreamFilter,
        id: ObjectId,
        data: &[u8],
    ) -> Option<Vec<u8>> {
        match filter {
            StreamFilter::Method(method) => self.encrypt(*method, id, data),
            StreamFilter::Named(name) => {
                let method = self.named_method(name)?;
                match self.own_keys.get(name) {
                    Some(own) => encrypt_under(own.as_deref()?, method, id, data),
                    None => self.encrypt(method, id, data),
                }
            }
        }
    }

    /// Encrypts one string or stream belonging to the indirect object `id`.
    ///
    /// The exact inverse of [`Self::decrypt`], and for RC4 it is not merely the inverse but
    /// the *same* call — §7.6.3.1: "RC4 is a symmetric stream cipher: the same algorithm
    /// shall be used for both encryption and decryption". AES differs in the two ways the
    /// clause states: RFC 8018's pad is added rather than removed, and §7.6.3.2 step (d)'s
    /// initialisation vector is generated here rather than read off the front of the data.
    ///
    /// Returns `None` when the document holds no key for the method — the same condition
    /// [`Self::decrypt`] refuses on, because a writer that emitted plaintext into an
    /// encrypted file would be producing a file its own reader could not read.
    ///
    /// # What calls this
    ///
    /// [`crate::write::incremental_update`], through [`crate::Document`], which is the only
    /// place in this tree that writes a PDF object. §7.6.2's exceptions are enforced there
    /// for the same reason they are enforced there on the way in: an object's identity is
    /// what decides them, and this module knows only the cipher.
    pub(crate) fn encrypt(&self, method: Method, id: ObjectId, data: &[u8]) -> Option<Vec<u8>> {
        if method != Method::Identity && self.withheld.is_some() {
            return None;
        }
        encrypt_under(&self.key, method, id, data)
    }

    /// [`Self::encrypt`] with §7.6.3.3's initialisation vector supplied rather than generated.
    ///
    /// The vector is an input of a whole-file write rather than something the write reaches for,
    /// so that [`crate::serialize()`]'s output is a function of its assembly, its options and one
    /// [`Entropy`]. `iv` is ignored for every method but AES: §7.6.3.1 gives RC4 none, and
    /// `Identity` passes the data through.
    pub(crate) fn encrypt_with_iv(
        &self,
        method: Method,
        id: ObjectId,
        iv: [u8; AES_BLOCK],
        data: &[u8],
    ) -> Option<Vec<u8>> {
        if method != Method::Identity && self.withheld.is_some() {
            return None;
        }
        encrypt_under_with_iv(&self.key, method, id, iv, data)
    }

    /// The handler a file this program *writes* is encrypted with: Table 20's `/V` 5 over
    /// Table 25's `AESV3`.
    ///
    /// One configuration and no choice of one, which §7.6.4.1 states twice over: "For revision
    /// 6, the filter CFM value shall be AESV3 (AES-256)", and Table 21 makes every revision
    /// below 6 deprecated in PDF 2.0 — "Use of security handler revisions 1, 2, 3, 4 and 5 is
    /// deprecated in PDF 2.0". A writer picks the revision, so a writer picks the one that is
    /// not deprecated; a reader meets whatever it is handed, which is why this crate still
    /// reads all five.
    ///
    /// The three defaults are the ones Table 20 names — `/StmF`, `/StrF` and `/EFF` — and all
    /// three are the same `StdCF`, so a stream, a string and an embedded file are protected
    /// alike. `/EFF` is stated rather than left out because Table 20 says of it that the entry
    /// "shall be provided by the security handler", and this is the security handler.
    ///
    /// [`Self::permissions`] is filled in as the owner's, and nothing reads it: §7.6.4.1 gives
    /// the owner "full (owner) access", and whoever is writing the file is the party choosing
    /// what it grants. The flags are carried so that this handler answers the same questions the
    /// reading one does rather than holding a default nobody chose.
    ///
    /// `filter` is the one name in the output's `/CF`, which §7.6.4.1 has differ between the two
    /// kinds of handler and says nothing is to be read from.
    pub(crate) fn for_output(
        key: [u8; 32],
        filter: &'static [u8],
        flags: i32,
        encrypt_metadata: bool,
    ) -> Self {
        let mut filters = BTreeMap::new();
        filters.insert(Name::new(filter), Method::AesV3);
        Self {
            key: key.to_vec(),
            withheld: None,
            opened_by: None,
            stream: Method::AesV3,
            string: Method::AesV3,
            embedded_file: Method::AesV3,
            filters,
            string_key: None,
            own_keys: BTreeMap::new(),
            encrypt_metadata,
            permissions: Permissions::from_flags(i64::from(flags), true, 6),
            unbound: None,
            pairing_repaired: false,
            legacy: None,
        }
    }

    /// This handler for a file whose first identifier is `id_first`, and the `/U` that file
    /// states where the identifier changed it.
    ///
    /// §7.6.4.3.2's Algorithm 2 step (e) passes "the first element of the file's file identifier
    /// array" to the hash, so at revisions 2, 3 and 4 a new identifier is a new file encryption
    /// key, and Algorithm 4 (revision 2) or Algorithm 5 (revisions 3 and 4) a new `/U`: step (b)
    /// of Algorithm 5 hashes the identifier too. Algorithm 3's `/O` reads no identifier, so it is
    /// kept. Revisions 5 and 6 and the public-key handler derive their keys from nothing the
    /// identifier touches, so the handler is answered as it is with no `/U`. ADR 4219.
    ///
    /// `None` where the document was opened without a key (§7.6.6's `EFOpen`), or where a
    /// public-key crypt filter holds a key of its own (Table 27), which the whole-file writer
    /// does not apply.
    pub(crate) fn for_identifier(&self, id_first: &[u8]) -> Option<(Self, Option<Vec<u8>>)> {
        if self.withheld.is_some() || self.string_key.is_some() || !self.own_keys.is_empty() {
            return None;
        }
        let Some(legacy) = self.legacy.as_ref() else {
            return Some((self.clone(), None));
        };
        let input = AuthenticateLegacy {
            password: "",
            revision: legacy.revision,
            length: legacy.length,
            owner_entry: &legacy.owner_entry,
            user_entry: &[],
            flags: legacy.flags,
            id_first,
            encrypt_metadata: legacy.encrypt_metadata,
        };
        let key = file_key_legacy(&legacy.padded_user, &input);
        let mut user_entry = user_entry_of(&key, legacy.revision, id_first)?;
        if legacy.revision >= 3 {
            // Algorithm 5 step (f): "Append 16 bytes of arbitrary padding to the output from the
            // final invocation of the RC4 function and store the 32-byte result as the value of
            // the U entry". Zeros are this writer's choice of arbitrary, and Algorithm 6 step (b)
            // compares the first sixteen bytes only.
            user_entry.extend_from_slice(&[0; 16]);
        }
        let mut rekeyed = self.clone();
        rekeyed.key = key;
        Some((rekeyed, Some(user_entry)))
    }

    /// [`object_key`] under the document's own file encryption key.
    #[cfg(test)]
    fn object_key(&self, method: Method, id: ObjectId) -> Vec<u8> {
        object_key(&self.key, method, id)
    }
}

/// One string or stream decrypted under `key`, the file encryption key of whichever filter
/// protects it: §7.6.3.2's Algorithm 1 for RC4 and `AESV2`, §7.6.3.3's Algorithm 1.A for `AESV3`.
fn decrypt_under(key: &[u8], method: Method, id: ObjectId, data: &[u8]) -> Option<Vec<u8>> {
    match method {
        Method::Identity => Some(data.to_vec()),
        Method::Rc4 => {
            let mut out = data.to_vec();
            rc4_apply(&object_key(key, method, id), &mut out)?;
            Some(out)
        }
        Method::AesV2 | Method::AesV3 => aes_cbc_decrypt(&object_key(key, method, id), data),
    }
}

/// The inverse of [`decrypt_under`], with §7.6.3.2 step (d)'s initialisation vector generated.
fn encrypt_under(key: &[u8], method: Method, id: ObjectId, data: &[u8]) -> Option<Vec<u8>> {
    match method {
        Method::Identity => Some(data.to_vec()),
        Method::Rc4 => {
            let mut out = data.to_vec();
            rc4_apply(&object_key(key, method, id), &mut out)?;
            Some(out)
        }
        Method::AesV2 | Method::AesV3 => aes_cbc_encrypt(&object_key(key, method, id), data),
    }
}

/// [`encrypt_under`] with the initialisation vector given rather than generated.
fn encrypt_under_with_iv(
    key: &[u8],
    method: Method,
    id: ObjectId,
    iv: [u8; AES_BLOCK],
    data: &[u8],
) -> Option<Vec<u8>> {
    match method {
        Method::Identity => Some(data.to_vec()),
        Method::Rc4 => {
            let mut out = data.to_vec();
            rc4_apply(&object_key(key, method, id), &mut out)?;
            Some(out)
        }
        Method::AesV2 | Method::AesV3 => {
            aes_cbc_encrypt_with_iv(&object_key(key, method, id), iv, data)
        }
    }
}

/// §7.6.3.2 steps (b) to (d), and §7.6.3.3 step (a), under the file encryption key `key`.
///
/// The two algorithms differ in exactly one way, which §7.6.3.1 states: "Algorithm 1.A
/// uses the starting key directly and does not modify the file encryption key at all."
fn object_key(key: &[u8], method: Method, id: ObjectId) -> Vec<u8> {
    if method == Method::AesV3 {
        return key.to_vec();
    }

    // (b) "extend the original n-byte file encryption key to n + 5 bytes by appending
    // the low-order 3 bytes of the object number and the low-order 2 bytes of the
    // generation number in that order, low-order byte first."
    let number = id.number.to_le_bytes();
    let generation = id.generation.to_le_bytes();
    let mut hash = md5::Md5::new();
    hash.update(key);
    // not a repair: the low three bytes of a four-byte array this reader just made, not a value the
    // file states.
    hash.update(number.get(..3).unwrap_or_default());
    hash.update(generation);
    if method == Method::AesV2 {
        // "If using the AES algorithm, extend the file encryption key an additional 4
        // bytes by adding the value 'sAlT'".
        hash.update(b"sAlT");
    }

    // (d) "Use the first (n + 5) bytes, up to a maximum of 16, of the output".
    let take = key.len().saturating_add(5).min(16);
    let digest = hash.finalize();
    // not a repair: `take` is at most 16 by the line above, so the range exists.
    digest.get(..take).unwrap_or(&digest).to_vec()
}

/// The most bytes of `/O`, `/U` and the first file identifier that more than one password is tried
/// against.
///
/// §7.6.4.3.2's Algorithm 2 hashes `/O` and the identifier whole for every password tried, and
/// neither has a length the file must keep to: Table 21 gives `/O` and `/U` 32 or 48 bytes, §14.4
/// an identifier no bound, and a producer writes 16 for one. A file stating megabytes there would
/// have a list of passwords hash them once an entry, so past this a list is not tried and the file
/// is refused by name (`CLAUDE.md` principle 3, ADR 10238). One password is tried whatever they
/// measure, as it costs one hash.
const MOST_HASHED_BYTES: usize = 1 << 12;

/// The first of `passwords` that `authenticate` accepts, with its place among them.
///
/// Every password is tried in the order given, so the empty one §7.6.4.1 has tried before any
/// other is the caller's to put first. A password the revision cannot prepare — a character
/// `PDFDocEncoding` has no code for at revisions 2 to 4, one `SASLprep` prohibits at 5 and 6 — is
/// not this file's, and the next is tried.
///
/// # Errors
///
/// What the only password was refused for, [`SyntaxError::PasswordRequired`] where several were
/// tried, and [`SyntaxError::LimitExceeded`] past [`MOST_HASHED_BYTES`]: a bound of this reader's, and no
/// word about the file's encryption.
fn first_that_authenticates<T>(
    passwords: &[&str],
    hashed: &[&[u8]],
    mut authenticate: impl FnMut(&str) -> SyntaxResult<T>,
) -> SyntaxResult<(usize, T)> {
    let mut refused = SyntaxError::PasswordRequired;
    for (at, password) in passwords.iter().enumerate() {
        if at == 1 {
            let bytes = hashed
                .iter()
                .fold(0_usize, |sum, entry| sum.saturating_add(entry.len()));
            if bytes > MOST_HASHED_BYTES {
                return Err(SyntaxError::LimitExceeded {
                    at: 0,
                    limit: "MOST_HASHED_BYTES, the bytes of /O, /U and the first file identifier a \
                            list of passwords is tried against,",
                });
            }
        }
        match authenticate(password) {
            Ok(opened) => return Ok((at, opened)),
            Err(error) if at == 0 => refused = error,
            Err(_) => refused = SyntaxError::PasswordRequired,
        }
    }
    Err(refused)
}

/// The arguments of §7.6.4.4.5's Algorithm 6 and §7.6.4.4.6's Algorithm 7.
///
/// A struct rather than eight parameters because clippy is right that eight positional
/// arguments of which four are byte slices is a call nobody can read.
struct AuthenticateLegacy<'a> {
    password: &'a str,
    revision: i64,
    length: usize,
    owner_entry: &'a [u8],
    user_entry: &'a [u8],
    flags: i64,
    id_first: &'a [u8],
    encrypt_metadata: bool,
}

/// Authenticates against a revision 2, 3 or 4 dictionary, returning the file encryption
/// key and whether the owner password was the one that matched.
///
/// §7.6.4.1 fixes the order: a reader "shall first try to authenticate the encrypted
/// document using the padding string … (default user password)", and only then treat the
/// input as an owner password. Trying the user password first also matters for a document
/// whose two passwords are the same, where both would succeed and only the user password's
/// permissions are the ones Table 22 describes.
///
/// The third value is what Algorithm 2 hashed besides the identifier ([`Legacy`]), the padded user
/// password the key was derived from among it.
fn authenticate_legacy(input: &AuthenticateLegacy<'_>) -> SyntaxResult<(Vec<u8>, bool, Legacy)> {
    let padded = pad_password(input.password)?;
    let kept = |padded_user: [u8; 32]| Legacy {
        padded_user,
        revision: input.revision,
        length: input.length,
        owner_entry: input.owner_entry.to_vec(),
        flags: input.flags,
        encrypt_metadata: input.encrypt_metadata,
    };

    let as_user = file_key_legacy(&padded, input);
    if user_key_matches(&as_user, input) {
        return Ok((as_user, false, kept(padded)));
    }

    // Algorithm 7: the supplied password is treated as the owner password, which unwraps
    // the `/O` entry into what "purports to be the user password" and is then authenticated
    // as one.
    if let Some(purported) = unwrap_owner_entry(&padded, input) {
        let as_owner = file_key_legacy(&purported, input);
        if user_key_matches(&as_owner, input) {
            return Ok((as_owner, true, kept(purported)));
        }
    }

    Err(SyntaxError::PasswordRequired)
}

/// Algorithm 2's `n` at revisions 2, 3 and 4, in bytes.
///
/// §7.6.4.3.2 Algorithm 2 step (i): "n shall always be 5 for security handlers of revision 2", and
/// §7.6.4.4.2 Algorithm 3 step (d) the same of the owner key, so at revision 2 no `/Length` is read
/// at all.
fn legacy_key_length(
    revision: i64,
    get: &dyn Fn(&str) -> Object,
    version: i64,
    resolve: &dyn Fn(&Object) -> Object,
) -> SyntaxResult<usize> {
    if revision == 2 {
        Ok(5)
    } else {
        key_length(get, version, resolve)
    }
}

/// §7.6.4.3.2, Algorithm 2: computes the file encryption key from a padded password.
fn file_key_legacy(padded: &[u8; 32], input: &AuthenticateLegacy<'_>) -> Vec<u8> {
    let mut hash = md5::Md5::new();
    hash.update(padded); // (b)
    hash.update(input.owner_entry); // (c)
    // (d) "Convert the integer value of the P entry to a 32-bit unsigned binary number and
    // pass these bytes to the MD5 hash function, low-order byte first."
    #[expect(
        clippy::cast_sign_loss,
        clippy::cast_possible_truncation,
        reason = "the clause asks for the low 32 bits as an unsigned number; §7.6.4.2's \
                  NOTE explains that P is written as a negative integer precisely because \
                  its high bits are all ones"
    )]
    hash.update((input.flags as u32).to_le_bytes());
    hash.update(input.id_first); // (e)
    if input.revision >= 4 && !input.encrypt_metadata {
        // (f) "If document metadata is not being encrypted, pass 4 bytes with the value
        // 0xFFFFFFFF to the MD5 hash function."
        hash.update([0xFF; 4]);
    }

    let mut digest = hash.finalize().to_vec(); // (g)
    if input.revision >= 3 {
        // (h) fifty further hashes, each over the first n bytes of the previous output.
        for _ in 0..50 {
            // not a repair: `input.length` is at most 16, which `key_length` enforces, and an MD5
            // digest is 16 bytes, so the slice is always there.
            let head = digest.get(..input.length).unwrap_or(&digest).to_vec();
            digest = md5::Md5::digest(&head).to_vec();
        }
    }
    digest.truncate(input.length); // (i)
    digest
}

/// §7.6.4.4.5, Algorithm 6: does this key reproduce the dictionary's `/U` entry?
///
/// Step (a) is "all but the last step" of Algorithm 4 (revision 2) or Algorithm 5
/// (revisions 3 and 4), and step (b) compares "on the first 16 bytes in the case of
/// security handlers of revision 3 or greater" — because Algorithm 5 step (f) appends
/// sixteen bytes of arbitrary padding, which carry no information.
fn user_key_matches(key: &[u8], input: &AuthenticateLegacy<'_>) -> bool {
    let Some(computed) = user_entry_of(key, input.revision, input.id_first) else {
        return false;
    };
    let compared = if input.revision == 2 { 32 } else { 16 };
    let expected = input.user_entry.get(..compared);
    expected.is_some_and(|expected| computed.get(..compared) == Some(expected))
}

/// Algorithm 4 (revision 2) or Algorithm 5 (revisions 3 and 4) through its RC4 passes: the 32
/// bytes of a revision 2 `/U`, or the first 16 of a later one, under the file encryption key
/// `key`. `None` where RC4 refuses the key.
fn user_entry_of(key: &[u8], revision: i64, id_first: &[u8]) -> Option<Vec<u8>> {
    let mut computed = if revision == 2 {
        // Algorithm 4 step (b): RC4 the padding string itself.
        PAD.to_vec()
    } else {
        // Algorithm 5 steps (b) and (c): MD5 of the padding string and the file identifier.
        let mut hash = md5::Md5::new();
        hash.update(PAD);
        hash.update(id_first);
        hash.finalize().to_vec()
    };

    rc4_apply(key, &mut computed)?;
    if revision >= 3 {
        // Algorithm 5 step (e): nineteen further passes under a key XORed with the counter.
        for counter in 1..=19u8 {
            let stepped = xor_each(key, counter);
            rc4_apply(&stepped, &mut computed)?;
        }
    }
    Some(computed)
}

/// §7.6.4.4.6, Algorithm 7 steps (a) and (b): unwraps `/O` into the user password.
///
/// **Which step of Algorithm 2 does the padding is a question the published standard answers
/// two ways, and Errata Collection 3 settles it.** §7.6.4.4.2's Algorithm 3 — whose steps (a) to
/// (d) this runs — says to pad or truncate the password "as described in step (b)" of
/// §7.6.4.3.2, where step (b) initialises the MD5 hash function and the padding string is
/// printed under step (a). Issue #643, `/State` `Review` `Accepted`, strikes the `b` of that
/// cross-reference and of step (e)'s copy of it, and writes *a*. [`pad_password`], which is what
/// hands this function its `padded` argument, has cited step (a) since it was written: the
/// erratum vindicates the reading rather than changing it.
fn unwrap_owner_entry(padded: &[u8; 32], input: &AuthenticateLegacy<'_>) -> Option<[u8; 32]> {
    // (a) is Algorithm 3 steps (a) to (d): MD5 of the padded owner password, hashed fifty
    // more times at revision 3 or greater, truncated to the key length.
    let mut digest = md5::Md5::digest(padded).to_vec();
    if input.revision >= 3 {
        for _ in 0..50 {
            digest = md5::Md5::digest(&digest).to_vec();
        }
    }
    digest.truncate(input.length);

    // not a repair: a /O too short to test fails authentication; no value stands in.
    let mut purported: [u8; 32] = input.owner_entry.get(..32)?.try_into().ok()?;
    if input.revision == 2 {
        rc4_apply(&digest, &mut purported)?;
    } else {
        // "Do the following 20 times … a different encryption key at each iteration. The
        // key shall be generated by taking the original key … and performing an XOR …
        // between each byte of the key and the single-byte value of the iteration counter
        // (from 19 to 0)."
        for counter in (0..=19u8).rev() {
            let stepped = xor_each(&digest, counter);
            rc4_apply(&stepped, &mut purported)?;
        }
    }
    Some(purported)
}

/// Which hash Algorithm 2.A turns a password and a salt into 32 bytes with.
///
/// This is the *only* difference between the two AES-256 revisions, and naming it as one
/// value is what keeps the two from being two copies of one algorithm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Aes256Hash {
    /// Revision 5: one SHA-256 of the concatenation, and no iteration.
    ///
    /// The Adobe Supplement to ISO 32000-1, `BaseVersion` 1.7, `ExtensionLevel` 3 — the
    /// "deprecated proprietary Adobe extension" ISO 32000-2 §7.6.4.2 Table 21 names — states
    /// Algorithm 3.2a with the SHA-256 hash written into each of its steps. §7.6.4.3.4's
    /// iterated hash was added for revision 6 precisely because a single hash makes the
    /// password cheap to attack, which is the whole reason the extension was superseded.
    UnIterated,
    /// Revision 6: §7.6.4.3.4's Algorithm 2.B.
    Iterated,
}

impl Aes256Hash {
    /// The one a file of this `/R` hashes with, 5 or 6.
    const fn at(revision: i64) -> Self {
        if revision == 5 {
            Self::UnIterated
        } else {
            Self::Iterated
        }
    }

    /// The 32 bytes Algorithm 2.A's steps (c) to (e) compare or use as a key.
    fn of(self, password: &[u8], salt: &[u8], extra: &[u8]) -> Vec<u8> {
        match self {
            Self::UnIterated => sha256_of(password, salt, extra),
            Self::Iterated => hash_2b(password, salt, extra),
        }
    }
}

/// SHA-256 of a password, a salt and — for the owner branch — the 48-byte `/U` string.
///
/// Algorithm 2.B's own first sentence is "\[t]ake the SHA-256 hash of the original input to
/// the algorithm", so this is that hash standing alone as well as [`hash_2b`]'s first step.
fn sha256_of(password: &[u8], salt: &[u8], extra: &[u8]) -> Vec<u8> {
    let mut hash = sha2::Sha256::new();
    hash.update(password);
    hash.update(salt);
    hash.update(extra);
    hash.finalize().to_vec()
}

/// §7.6.4.3.3, Algorithm 2.A: retrieves the file encryption key at revision 5 or 6.
///
/// The clause's own framing of the three 48-byte sections is what the slicing below
/// follows: "The first 32 bytes are a hash value … The next 8 bytes are called the
/// Validation Salt. The final 8 bytes are called the Key Salt."
///
/// **Revision 5 runs the same steps under [`Aes256Hash::UnIterated`]**, which is what the
/// `ExtensionLevel` 3 supplement's Algorithm 3.2a is: the same three sections of `/O` and `/U`,
/// the same two validation tests, the same two `AES-256` unwrappings of `/OE` and `/UE` with
/// a zero initialisation vector and no padding, and the same `/Perms` check afterwards. ADR
/// 0820 says which of those steps rest on a normative sentence and which on evidence.
///
/// **Where the prepared password opens nothing, what was typed is tried as it is**, for a file whose
/// writer left §7.6.4.3.3 step (a) out, and then as the bytes of an older keyboard, one for each letter
/// up to U+00FF, for one that left the conversion to UTF-8 out too: qpdf 12 stores the bytes it was
/// given, whichever they are. The forms differ only outside ASCII, so no other password costs a second
/// try (ADR 11371).
fn authenticate_aes256(
    hash: Aes256Hash,
    password: &str,
    owner_entry: &[u8],
    user_entry: &[u8],
    owner_encryption: &[u8],
    user_encryption: &[u8],
) -> SyntaxResult<(Vec<u8>, bool)> {
    let prepared = utf8_password(password);
    let mut typed = password.as_bytes().to_vec();
    typed.truncate(MOST_PASSWORD_BYTES);
    // not a repair: a password the preparation refuses has no prepared bytes, so what was typed is a
    // form of its own; nothing stands in for it, and a form that opens nothing is a wrong password.
    let as_typed = (prepared.as_deref().ok() != Some(&typed[..])).then_some(typed);
    let one_byte_each = (!password.is_ascii())
        .then(|| password.chars().map(u8::try_from).collect::<Result<_, _>>())
        .and_then(Result::ok)
        .map(|mut bytes: Vec<u8>| {
            bytes.truncate(MOST_PASSWORD_BYTES);
            bytes
        });
    // not a repair: §7.6.4.1's refusal leaves this form out, and the others are still tried.
    prepared
        .ok()
        .into_iter()
        .chain(as_typed)
        .chain(one_byte_each)
        .find_map(|bytes| {
            unlocked_aes256(
                hash,
                &bytes,
                (owner_entry, owner_encryption),
                (user_entry, user_encryption),
            )
        })
        .ok_or(SyntaxError::PasswordRequired)
}

/// Algorithm 2.A over the bytes of one password: the file encryption key, and whether they are the
/// owner's. Each pair is an entry of 48 bytes and the key wrapped under it.
fn unlocked_aes256(
    hash: Aes256Hash,
    password: &[u8],
    (owner_entry, owner_encryption): (&[u8], &[u8]),
    (user_entry, user_encryption): (&[u8], &[u8]),
) -> Option<(Vec<u8>, bool)> {
    // not a repair: a `/U` shorter than 48 bytes is hashed as it stands; the user branch below then
    // finds no validation salt in it and the password is refused, so no value stands in.
    let user48 = user_entry.get(..48).unwrap_or(user_entry);

    // (c) Test the password against the owner key. The owner test comes first here and
    // last at revision 4 because the clause orders it so, and because the two orders cannot
    // disagree: an owner hash here is salted with the whole `/U` string, so a password
    // that satisfies it cannot also satisfy the user hash by accident.
    if let (Some(owner_hash), Some(owner_validation), Some(owner_key_salt)) = (
        owner_entry.get(..32),
        owner_entry.get(32..40),
        owner_entry.get(40..48),
    ) && hash.of(password, owner_validation, user48) == owner_hash
    {
        {
            // (d) the intermediate owner key decrypts `/OE` with a zero initialisation
            // vector and no padding; the 32-byte result is the file encryption key.
            let intermediate = hash.of(password, owner_key_salt, user48);
            if let Some(key) = file_key_from(&intermediate, owner_encryption) {
                return Some((key, true));
            }
        }
    }

    // §7.6.4.4.10, Algorithm 11, then (e).
    if let (Some(user_hash), Some(user_validation), Some(user_key_salt)) = (
        user_entry.get(..32),
        user_entry.get(32..40),
        user_entry.get(40..48),
    ) && hash.of(password, user_validation, &[]) == user_hash
    {
        {
            let intermediate = hash.of(password, user_key_salt, &[]);
            if let Some(key) = file_key_from(&intermediate, user_encryption) {
                return Some((key, false));
            }
        }
    }

    None
}

/// Unwraps `/OE` or `/UE` into the file encryption key — Algorithm 2.A steps (d) and (e).
///
/// The length check is the clause's own arithmetic rather than a tolerance: both steps end
/// "\[t]he 32-byte result is the file encryption key", and §7.6.3.3's Algorithm 1.A takes a
/// 256-bit key. A wrapped entry of any other length yields something that is not a key, and
/// saying so here makes the file a wrong-password refusal instead of a stream that quietly
/// declines to decrypt several layers further down (trap 5).
fn file_key_from(intermediate: &[u8], wrapped: &[u8]) -> Option<Vec<u8>> {
    let key = aes_cbc_decrypt_raw(intermediate, [0; AES_BLOCK], wrapped)?;
    (key.len() == 32).then_some(key)
}

/// §7.6.4.3.4, Algorithm 2.B: the iterated hash of revision 6.
///
/// `extra` is the 48-byte `/U` string, which step (a) includes when checking the owner password
/// or creating the owner key and not otherwise; it is empty for the user password.
///
/// **The step was rewritten and says the same thing.** Errata Collection 3 strikes "Make a new
/// string, K1, consisting of 64 repetitions of the sequence: input password, K, the 48-byte
/// user key. The 48 byte user key is only used when checking the owner password or creating the
/// owner key." and replaces it with a two-case definition of a string `K0` — the input password,
/// `K` and the user key for the owner, the input password and `K` otherwise — with `K1` then 64
/// repetitions of `K0` (Issue #325, `/State` `Review` `Accepted`). The concatenation this
/// function builds is unchanged (ADR 0255).
fn hash_2b(password: &[u8], salt: &[u8], extra: &[u8]) -> Vec<u8> {
    // "Take the SHA-256 hash of the original input to the algorithm and name the resulting
    // 32 bytes, K." That first hash is the whole of revision 5's, which is why it is a
    // function of its own and not four lines here.
    let mut k = sha256_of(password, salt, extra);

    // "Perform the following steps (a)-(d) 64 times", then continue while the last byte of
    // E exceeds the round number less 32. NOTE 3 says the total is "most likely between 65
    // and 80". **The clause bounds itself**, so no ceiling of this reader's is laid over it:
    // the last byte of E is at most 255, so the condition is false once 287 repetitions are
    // done, whatever the file's salt makes E, and no file can ask for more. A ceiling below
    // that would answer a valid password with a key that does not authenticate (ADR 2961).
    let mut round: usize = 0;
    let mut last_of_e = 0u8;
    while round < 64 || usize::from(last_of_e) > round.saturating_sub(32) {
        // (a) K1 is 64 repetitions of password ‖ K ‖ extra.
        let mut k1 = Vec::with_capacity(
            password
                .len()
                .saturating_add(k.len())
                .saturating_add(extra.len())
                .saturating_mul(64),
        );
        for _ in 0..64 {
            k1.extend_from_slice(password);
            k1.extend_from_slice(&k);
            k1.extend_from_slice(extra);
        }

        // (b) AES-128 CBC, no padding, keyed and initialised by the two halves of K.
        let (Some(aes_key), Some(iv)) = (k.get(..16), k.get(16..32)) else {
            break;
        };
        let Some(e) = aes_cbc_decrypt_raw_with(Direction::Encrypt, aes_key, iv, &k1) else {
            break;
        };

        // (c) and (d): the first 16 bytes of E, big-endian, modulo 3 choose the hash.
        // not a repair: the output of this reader's own AES step, which is whole blocks, so the
        // range exists.
        let head = e.get(..16).unwrap_or_default();
        let remainder = head.iter().fold(0u32, |accumulator, byte| {
            // 256 ≡ 1 (mod 3), so the remainder of a big-endian byte string is the
            // remainder of the sum of its bytes. Carrying the whole 128-bit integer
            // would need arithmetic this crate has no other reason to own.
            (accumulator.wrapping_add(u32::from(*byte))) % 3
        });
        k = match remainder {
            0 => sha2::Sha256::digest(&e).to_vec(),
            1 => sha2::Sha384::digest(&e).to_vec(),
            _ => sha2::Sha512::digest(&e).to_vec(),
        };

        // not a repair: the output of this reader's own AES step is never empty, so the default is
        // never taken.
        last_of_e = e.last().copied().unwrap_or(0);
        round = round.saturating_add(1);
    }

    k.truncate(32); // "The first 32 bytes of the final K are the output of the algorithm."
    k
}

/// The refusal for a `/Filter` that is not `/Standard` and a `/SubFilter` that is not one of
/// §7.6.5.2's three public-key formats: a handler this reader does not know and cannot guess at.
fn reject_non_standard_handler(filter: &Object) -> SyntaxError {
    let name = filter
        .as_name()
        .map_or_else(|| "(absent)".to_owned(), ToString::to_string);
    SyntaxError::UnsupportedEncryption {
        detail: format!(
            "/Filter {name} is neither the standard security handler (§7.6.4) nor a public-key \
             security handler (§7.6.5)"
        ),
    }
}

/// Which handler's pairing of `/V` and crypt filter method [`crypt_filters`] holds a file to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Handler {
    /// §7.6.4's, whose `/R` decides the method: AES-256 at revisions 5 and 6, and RC4 or
    /// AES-128 below them.
    Standard {
        /// Table 21's `/R`.
        revision: i64,
    },
    /// §7.6.5's, which states no `/R` of its own: `/V` 5 is Algorithm 1.A's 256-bit key and `/V`
    /// 4 Algorithm 1's (Table 20), and Table 27 limits `/CFM` to `V2`, `AESV2` and `AESV3`.
    PublicKey,
}

/// Table 20's `/StmF`, `/StrF` and `/EFF`, resolved against its `/CF`.
struct CryptFilters {
    /// The default for every stream that names no filter of its own.
    stream: Method,
    /// The filter for every string.
    string: Method,
    /// The filter for an embedded file stream that carries no `/Crypt` specifier.
    embedded_file: Method,
    /// `/CF`'s own entries, so that a stream's `/Crypt` filter can name one.
    named: BTreeMap<Name, Method>,
    /// The `/CF` entries that name a cipher and want their key at `DocOpen` (Table 25's
    /// `/AuthEvent`), so that a public-key handler can tell the document's key from a filter's own.
    named_at_open: Vec<Name>,
    /// Whether a file encryption key has to be obtained before the document is open.
    ///
    /// True when anything the document states needs a key at §7.6.6's `DocOpen` event: either of
    /// the two default filters, or any `/CF` entry that names a cipher and does not defer its
    /// authorization to `EFOpen`. False leaves a failed password survivable — the body is
    /// readable without a key, and whatever is not refuses on its own.
    key_at_open: bool,
}

/// Table 20's `/CF`, `/StmF`, `/StrF` and `/EFF`, resolved to methods.
///
/// Before `/V` 4 there are no crypt filters at all and Algorithm 1's RC4 applies to
/// everything, which is what Table 20's description of `/V` 1 and 2 states.
///
/// **At `/V` 5 they are read too, and the clause as printed says they shall not be.** §7.6.6's
/// first bullet, as printed, makes `/V` 4 the value that enables crypt filters, and every
/// AES-256 file in the corpus is `/V` 5 with a crypt filter naming `AESV3` — because Table 25
/// gives `AESV3` no other home. Issue #74 (published on pdf-issues.pdfa.org) inserts *or 5*
/// after the 4, so the sentence reads *the value of the V entry shall be 4 or 5 to use crypt
/// filters*, which is what this reader does. The insertion strikes nothing, so a check that
/// compares quotations against struck text cannot see it; `spec-errata emit` under §7.6.6
/// lists it.
fn crypt_filters(
    get: &dyn Fn(&str) -> Object,
    version: i64,
    handler: Handler,
    resolve: &dyn Fn(&Object) -> Object,
) -> SyntaxResult<CryptFilters> {
    if version < 4 {
        return Ok(CryptFilters {
            stream: Method::Rc4,
            string: Method::Rc4,
            embedded_file: Method::Rc4,
            named: BTreeMap::new(),
            named_at_open: Vec::new(),
            key_at_open: true,
        });
    }

    let mut filters = BTreeMap::new();
    let mut events = BTreeMap::new();
    if let Some(dict) = get("CF").as_dict() {
        for (name, value) in dict.iter() {
            // Table 20's `/CF`: "Any keys in the CF dictionary that are listed in "Table 26 -
            // Standard crypt filter names" shall be ignored by a PDF processor." Ignored means
            // not read at all, so an `/Identity` entry whose `/CFM` this reader does not know
            // cannot refuse the document; `select` and `named_method` answer the name with the
            // standard filter's own properties.
            if is_standard_filter_name(name) {
                continue;
            }
            let Some(entry) = resolve(value).as_dict().cloned() else {
                continue;
            };
            let method = entry
                .get("CFM")
                .map(resolve)
                .and_then(|object| object.as_name().cloned());
            filters.insert(name.clone(), method_from_cfm(method.as_ref())?);
            events.insert(name.clone(), AuthEvent::read(&entry, resolve));
        }
    }

    // Table 20: "Default value: Identity" for both `/StmF` and `/StrF` — **the default for an
    // entry that is absent**, which is not the same as a default for one that names something
    // `/CF` does not define. The same rows say "[t]he name shall be a key in the CF dictionary
    // or a standard crypt filter name specified in "Table 26 - Standard crypt filter names"",
    // and `/CF`'s own row says "[e]very crypt filter used in the document shall have an entry
    // in this dictionary, except for the standard crypt filter names". A name that is neither
    // breaks both, and reading it as the default is how a document comes to be drawn from its
    // own ciphertext with nothing said (trap 5).
    //
    // **What is left is decided by `/V` rather than guessed.** Table 20's `/V` 5 row states the
    // algorithm outright — the document is encrypted "using 7.6.3.3, "Algorithm 1.A: Encryption
    // of data using the AES algorithms" with a file encryption key length of 256 bits" — and
    // §7.6.4.1 limits this handler to "the Identity crypt filter … and crypt filters named
    // StdCF", so an undefined filter at `/V` 5 leaves exactly one method available. `/V` 4's row
    // says "Algorithm 1 … with a file encryption key length of 128 bits", and Algorithm 1 is RC4
    // *or* AES — Table 25's `V2` and `AESV2` both fit it — so nothing is determined there and the
    // file is refused by name instead of decrypted with a coin toss.
    let select = |key: &str| -> SyntaxResult<Method> {
        let Some(name) = get(key).as_name().cloned() else {
            return Ok(Method::Identity);
        };
        // Table 20's `/CF`: "Any keys in the CF dictionary that are listed in "Table 26 -
        // Standard crypt filter names" shall be ignored by a PDF processor. Instead, the PDF
        // processor shall use properties of the respective standard crypt filters."
        if is_standard_filter_name(&name) {
            return Ok(Method::Identity);
        }
        if let Some(method) = filters.get(&name) {
            return Ok(*method);
        }
        if version == 5 && matches!(handler, Handler::Standard { .. }) {
            return Ok(Method::AesV3);
        }
        Err(SyntaxError::UnsupportedEncryption {
            detail: format!(
                "/{key} names the crypt filter /{}, which /CF does not define and Table 26 does \
                 not list (Table 20)",
                name.as_bytes().escape_ascii()
            ),
        })
    };
    let stream = select("StmF")?;
    let string = select("StrF")?;
    // Table 20's `/EFF`, whose own sentence states both halves of this: it is "[t]he name of
    // the crypt filter that shall be used when encrypting embedded file streams that do not
    // have their own crypt filter specifier", and "[i]f this entry is not present, and the
    // embedded file stream does not contain a crypt filter specifier, the stream shall be
    // encrypted using the default stream crypt filter specified by StmF."
    let embedded_file = match get("EFF").as_name() {
        Some(_) => select("EFF")?,
        None => stream,
    };

    // §7.6.4.1: "For revision 4, the filter CFM value shall be V2 (RC4) or AESV2
    // (AES128). For revision 6, the filter CFM value shall be AESV3 (AES-256)." A file
    // that disagrees is not one this handler can read, because the key it derived has the
    // wrong length for the cipher named.
    //
    // **The sentence names 4 and 6 and skips 5**, so revision 5's side of it is taken from
    // Table 20 instead, which is normative and unambiguous: `/V` 5 uses "7.6.3.3, "Algorithm
    // 1.A: Encryption of data using the AES algorithms" with a file encryption key length of
    // 256 bits", and `AESV3` is the only one of Table 25's methods that is that cipher. So a
    // revision-5 file is held to the same pairing as a revision-6 one, and a revision-5 file
    // naming `V2` or `AESV2` is refused here rather than decrypted with a 32-byte key the
    // cipher cannot take.
    // The public-key handler has no `/R`, and its key width follows `/V`: Table 20 gives `/V` 5
    // Algorithm 1.A's 256-bit key, and §7.6.5.3 derives that key with SHA-256 and every narrower
    // one with SHA-1.
    let aes_256 = match handler {
        Handler::Standard { revision } => revision >= 5,
        Handler::PublicKey => version == 5,
    };
    for method in [stream, string, embedded_file]
        .into_iter()
        .chain(filters.values().copied())
    {
        let ok = match method {
            Method::Identity => true,
            Method::AesV3 => aes_256,
            Method::Rc4 | Method::AesV2 => !aes_256,
        };
        if !ok {
            return Err(SyntaxError::UnsupportedEncryption {
                detail: match handler {
                    Handler::Standard { revision } => format!(
                        "/R {revision} with a crypt filter method §7.6.4.1 does not pair with it"
                    ),
                    Handler::PublicKey => format!(
                        "/V {version} with a crypt filter method whose key Table 20 does not \
                         give that version"
                    ),
                },
            });
        }
    }

    // §7.6.6 Table 25's `/AuthEvent`, which decides whether a failed password is fatal here or
    // only where the ciphertext is. The two default filters are held to `DocOpen` whatever their
    // dictionaries say, because Table 25 says so in as many words — if the filter "is used as the
    // value of StrF or StmF in the encryption dictionary … the PDF reader shall ignore this key"
    // and behave as if it said `DocOpen` — so they are tested by method alone. Every other `/CF`
    // entry is tested by its own event: one that names a cipher and does not say `EFOpen` wants
    // its key at the open, and the clause's consequence for not getting one is that the event
    // fails, which here is a password refusal.
    //
    // A declared filter is taken to be a used filter. Deciding otherwise would mean reading every
    // stream in the document for a `/Crypt` specifier before answering whether the document opens,
    // which is the whole file on the launch path (`CLAUDE.md` principle 2) to decide a question
    // Table 25 already answers by declaration. ADR 1040.
    let named_at_open: Vec<Name> = events
        // not a repair: `filters` and `events` are filled together from `/CF`, one entry each per
        // name, so every name of `events` is in `filters`.
        .iter()
        .filter(|(name, event)| {
            **event == AuthEvent::DocOpen
                && filters.get(*name).copied().unwrap_or(Method::Identity) != Method::Identity
        })
        .map(|(name, _)| name.clone())
        .collect();
    let key_at_open =
        stream != Method::Identity || string != Method::Identity || !named_at_open.is_empty();

    Ok(CryptFilters {
        stream,
        string,
        embedded_file,
        named: filters,
        named_at_open,
        key_at_open,
    })
}

/// Whether `name` is one of Table 26's standard crypt filter names.
///
/// Table 20's `/CF`: "Any keys in the CF dictionary that are listed in "Table 26 - Standard
/// crypt filter names" shall be ignored by a PDF processor. Instead, the PDF processor shall use
/// properties of the respective standard crypt filters." Table 26 lists one name, `Identity`.
/// Every reader of a crypt filter name asks this one question, so that a `/CF` entry under the
/// name is ignored wherever a name is read — the key length, the default filters, a stream's
/// `/Crypt` entry and the public-key handler's recipient lists alike.
pub(crate) fn is_standard_filter_name(name: &Name) -> bool {
    name.as_bytes() == b"Identity"
}

/// Table 25's `/CFM`.
fn method_from_cfm(name: Option<&Name>) -> SyntaxResult<Method> {
    match name.map(Name::as_bytes) {
        Some(b"V2") => Ok(Method::Rc4),
        Some(b"AESV2") => Ok(Method::AesV2),
        Some(b"AESV3") => Ok(Method::AesV3),
        // Table 25 is closed: "Only the values listed here shall be supported.
        // Applications that encounter other values shall report that the file is encrypted
        // with an unsupported algorithm." `None` is one of the listed values and is still
        // unsupported here, because it names a security handler we do not have.
        Some(b"None") => Err(SyntaxError::UnsupportedEncryption {
            detail: "/CFM /None asks the security handler to decrypt (§7.6.6 Table 25)".to_owned(),
        }),
        None => Ok(Method::Identity),
        Some(other) => Err(SyntaxError::UnsupportedEncryption {
            detail: format!(
                "/CFM /{} is not one of Table 25's values",
                String::from_utf8_lossy(other)
            ),
        }),
    }
}

/// The file encryption key's length in bytes, for revisions 2 to 4.
///
/// §7.6.3.2 step (b): "n is 5 unless the value of V in the encryption dictionary is
/// greater than 1, in which case n is the value of Length divided by 8."
///
/// At `/V` 4 the key belongs to a crypt filter, and Table 25's `/Length` is where its size
/// is stated. The entry states its own unit — "The standard security handler expresses the
/// Length entry in bytes (e.g., 32 means a length of 256 bits) and public-key security
/// handlers express it as is" — and the disambiguation below needs no more than that: Table 25
/// bounds the key at 40 to 256 bits, so a value below 40 can only be a byte count and a value
/// of 40 or more can only be a bit count.
///
/// **This comment called the entry "famously ambiguous", and Errata Collection 3 Issue #184
/// removes what ambiguity there was**, `/State` `Review` `Completed`. The two sentences the
/// table closes with were unit-less — "When CFM is AESV2 , the Length key shall have the value
/// of 128", and 256 for `AESV3` — and the erratum appends "for public-key security handlers,
/// and 16 for the standard security handler" to the first and "and 32 for the standard security
/// handler" to the second. So the standard now states the byte reading twice. It is a bare
/// `Caret` with no `StrikeOut`, which is why no automatic check found it; the arithmetic below
/// is unchanged, because 16 and 32 are under 40 and 128 and 256 are over it.
fn key_length(
    get: &dyn Fn(&str) -> Object,
    version: i64,
    resolve: &dyn Fn(&Object) -> Object,
) -> SyntaxResult<usize> {
    if version <= 1 {
        return Ok(5);
    }

    // A bit count is a whole number of bytes or it is no key length at all: Table 20's
    // `/Length` "shall be a multiple of 8, in the range 40 to 128", and Table 25's "shall be a
    // multiple of 8 in the range of 40 to 256". Rounding one down would derive a key the
    // producer did not, so a count that is not a multiple of 8 is refused below rather than
    // read. A negative count is no key length either, and is refused the same way; only an
    // absent entry takes Table 20's default.
    let in_bits = |value: i64| -> Option<Result<usize, i64>> {
        Some(match usize::try_from(value) {
            Ok(bits) if bits % 8 == 0 => Ok(bits / 8),
            _ => Err(value),
        })
    };
    let normalise = |value: i64| -> Option<Result<usize, i64>> {
        if value >= 40 {
            in_bits(value)
        } else {
            // A count: a negative length is the only refusal, and the value itself is carried.
            Some(usize::try_from(value).map_err(|_| value))
        }
    };

    // Table 20's `/CF`: an entry under a Table 26 name "shall be ignored by a PDF processor", so
    // an `/Identity << /Length 40 >>` states nothing about the key. Of the rest, the filter the
    // document's own defaults name is the one whose key this is; `/StmF`'s, then `/StrF`'s, and
    // a `/CF` whose filters reach only streams that name them is read by its first entry.
    let from_filter = get("CF").as_dict().and_then(|filters| {
        let usable = |name: &Name| !is_standard_filter_name(name);
        let named = ["StmF", "StrF"]
            .into_iter()
            .filter_map(|key| get(key).as_name().cloned())
            .filter(|name| usable(name))
            .find_map(|name| filters.get_by_name(&name).cloned());
        named
            .or_else(|| {
                filters
                    .iter()
                    .find(|(name, _)| usable(name))
                    .map(|(_, value)| value.clone())
            })
            .and_then(|value| resolve(&value).as_dict().cloned())
            .and_then(|entry| entry.get("Length").map(resolve))
            .and_then(|object| object.as_integer())
            .and_then(normalise)
    });

    let length = match from_filter.or_else(|| get("Length").as_integer().and_then(in_bits)) {
        Some(Ok(length)) => length,
        Some(Err(bits)) => {
            return Err(SyntaxError::UnsupportedEncryption {
                detail: format!(
                    "a file encryption key of {bits} bits is not the positive multiple of 8 \
                     Table 20 requires"
                ),
            });
        }
        // Table 20's `/Length` is "only if V is 2 or 3", and its "Default value: 40" bits is that
        // row's; the `/V` 4 row fixes "a file encryption key length of 128 bits" itself, and so
        // does every row past it that this function is asked about (ADR 3986).
        None if version >= 4 => 16,
        None => 5,
    };

    // Table 20 bounds `/Length` at "a multiple of 8, in the range 40 to 128", and Algorithm
    // 1 step (d) caps the derived key at 16 bytes in any case.
    if (5..=16).contains(&length) {
        Ok(length)
    } else {
        Err(SyntaxError::UnsupportedEncryption {
            detail: format!("a file encryption key of {length} bytes is outside Table 20's range"),
        })
    }
}

/// How an encryption dictionary's `/V` stands to the standard handler's `/R`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pairing {
    /// A pair Table 21 gives: its `/R` row names the `/V` values each revision is "if the
    /// document is encrypted with".
    Tabled,
    /// A pair Table 21 does not give, or a `/V` Table 20 says shall not be used, read by the rule
    /// the revision's own algorithms give and recorded as a repair.
    Repaired,
}

/// ISO 32000-2 Tables 20 and 21: whether the standard security handler can read `/V` beside
/// `/R`, and if so whether by the tables' own pairing or under a stated repair (ADR 3985).
///
/// Table 21's `/R` row gives revision 2 "a V value less than 2" with none of the revision 3
/// permissions cleared, revision 3 "a V value of 2 or 3" or any of those permissions cleared (so
/// `/V` 1 goes with revision 2 or 3 by `/P` alone, [`clears_a_revision_3_permission`]), revision
/// 4 "a V value of 4" and revision
/// 6 "a V value of 5"; revision 5 "\[s]hall not be used" and is read beside `/V` 5 as the
/// `ExtensionLevel` 3 supplement wrote it. Table 20's `/V` 0 is "undocumented" and `/V` 3
/// "unpublished": neither states an algorithm, so each is read as the revision's handler reads
/// the documented value beside it (Algorithm 1, with `/V` 1's and `/V` 2's keys). The revision
/// decides the key derivation and `/V` the data cipher, so a pair is read wherever both rules
/// give one key the cipher can take, and refused by name where they cannot:
///
/// - revisions 5 and 6 derive a 256-bit key that only Algorithm 1.A takes, so beside a `/V`
///   below 4 — RC4 with no crypt filters — nothing reads the data;
/// - revision 2 fixes a 40-bit key (Algorithm 2 step (i)) where `/V` 4 fixes 128 bits;
/// - revisions 2 to 4 derive at most 16 bytes where `/V` 5 fixes 256 bits;
/// - Table 20 defines no `/V` below 0 or past 5.
///
/// # Errors
///
/// [`SyntaxError::UnsupportedEncryption`], naming the pair, where no rule reads it.
fn version_and_revision(version: i64, revision: i64, flags: i64) -> SyntaxResult<Pairing> {
    let refused = |why: &str| {
        Err(SyntaxError::UnsupportedEncryption {
            detail: format!("/V {version} with /R {revision}: {why} (Tables 20 and 21)"),
        })
    };
    match (version, revision) {
        (..0 | 6.., _) => refused("Table 20 defines no such /V"),
        (0..=3, 5..) => {
            refused("the revision derives a 256-bit key for AES-256, and the /V names RC4 under it")
        }
        (4, 2) => refused("revision 2 fixes a 40-bit key and /V 4 fixes 128 bits"),
        (5, ..=4) => refused("the revision derives at most 128 bits and /V 5 fixes 256"),
        (1, 2) if !clears_a_revision_3_permission(flags) => Ok(Pairing::Tabled),
        (1, 3) if clears_a_revision_3_permission(flags) => Ok(Pairing::Tabled),
        (2, 3) | (4, 4) | (5, 5..) => Ok(Pairing::Tabled),
        _ => Ok(Pairing::Repaired),
    }
}

/// Whether `/P` clears one of the permissions Table 22 designates "Security handlers of revision 3
/// or greater", the condition Table 21's `/R` row puts between revisions 2 and 3 beside a `/V`
/// below 2 (ADR 9280).
///
/// Those are bits 9, 11 and 12. Bit 3 is not among them: the table gives it a meaning under
/// revision 2 as well, so clearing it is a permission revision 2 can state. Bits 13 to 32 are
/// "\[r]eserved. Must be 1." rather than permissions, and the reserved bits are not read here.
const fn clears_a_revision_3_permission(flags: i64) -> bool {
    /// Bits 9, 11 and 12 of Table 22, counted from 1 at the low-order bit.
    const REVISION_3_PERMISSIONS: i64 = (1 << 8) | (1 << 10) | (1 << 11);
    flags & REVISION_3_PERMISSIONS != REVISION_3_PERMISSIONS
}

/// §7.6.4.3.2 step (a): pads or truncates a password to exactly 32 bytes.
fn pad_password(password: &str) -> SyntaxResult<[u8; 32]> {
    let bytes = pdf_doc_encode(password)?;

    // "if it is less than 32 bytes long, pad it by appending the required number of
    // additional bytes **from the beginning of** the following padding string … if the
    // password string is n bytes long, append the **first** 32 − n bytes of the padding
    // string." So the tail is `PAD[0..32 - n]`, not `PAD[n..32]` — a distinction the empty
    // password cannot see, because there the two are the same 32 bytes.
    let mut padded = [0u8; 32];
    let source = bytes.iter().take(32).chain(PAD.iter());
    for (slot, byte) in padded.iter_mut().zip(source) {
        *slot = *byte;
    }
    Ok(padded)
}

/// §7.6.4.3.2 step (a)'s conversion of a password to `PDFDocEncoding`.
///
/// > The password string is generated from host system codepage characters (or system scripts)
/// > by first converting the string to PDFDocEncoding .
///
/// The clause counts in *bytes* of `PDFDocEncoding`, so a password has to be converted before it
/// can be padded, through the whole of Annex D Table D.3 that [`crate::text_string()`] holds for
/// §7.9.2.2's text strings; the two conversions are one operation on strings of the same order
/// of length, and there is one of them.
///
/// `PDFDocEncoding` cannot represent a character Table D.3 has no code for, so there are no bytes to
/// hash, and no writer following the step made a key from that password: the attempt has failed as
/// one with any wrong password has, and §7.6.4.1's "\[i]f this authentication attempt fails, the
/// interactive PDF processor should prompt for a password" is what follows. [`utf8_password`]
/// answers a password it cannot prepare the same way (ADR 10532).
///
/// # Errors
///
/// [`SyntaxError::PasswordRequired`] for a character Table D.3 has no code for. It names neither
/// the character nor its place, which are facts about the secret (ADR 6901).
fn pdf_doc_encode(password: &str) -> SyntaxResult<Vec<u8>> {
    crate::text_string::pdf_doc_encoded(password).ok_or(SyntaxError::PasswordRequired)
}

/// A revision 6 password as bytes — §7.6.4.3.3 steps (a) and (b), stated in §7.6.4.1:
///
/// > Preprocessing of a user-provided password consists first of normalizing its
/// > representation by applying the "SASLPrep" profile … of the "stringprep" algorithm …
/// > to the supplied password using the Normalize and BiDi options. Next, the password
/// > string shall be converted to UTF-8 encoding, and then truncated to the first 127
/// > bytes if the string is longer than 127 bytes
///
/// A password `SASLprep` *rejects* — a prohibited character, or a BiDi-rule violation — cannot be
/// the one that encrypted the document, because a writer applying the same profile could
/// not have produced it. So the refusal is reported as a wrong password rather than as an
/// unsupported file.
///
/// # Revision 5 takes the same two steps, and the extension says so in its own words
///
/// This used to read *and that is a reading rather than a quotation*, because the document
/// that defines revision 5 was not on this machine. It is now, and it settles the question
/// outright — the **Adobe Supplement to ISO 32000-1, `BaseVersion` 1.7, `ExtensionLevel` 3**
/// (June 2008), the "deprecated proprietary Adobe extension" Table 21 points at, states the
/// preparation twice. Its Algorithm 3.2a opens at step 1 with "The password string is
/// generated from Unicode input by processing the input string with the SASLprep (IETF RFC
/// 4013) profile of stringprep (IETF RFC 3454), and then converting to a UTF-8
/// representation", and its *Password Algorithms* preamble names the two options as well:
/// "All passwords for revision 5 are based on Unicode. Preprocessing of a user-entered
/// password consists first of normalizing its representation by applying the “SASLPrep”
/// profile (see RFC 4013) of the “stringprep” algorithm (see RFC 3454) to the supplied
/// password using the Normalize and BIDI options." Those are the supplement's sentences, not
/// ISO 32000-2's, so they are quoted here in prose rather than as a rustdoc blockquote, which
/// the conformance gate resolves against `doc/md/` alone. ADR 0829 has them under their own
/// headings with the provenance of the copy they were read from.
///
/// **So this reader is right and two others are wrong**, which is worth saying only because
/// the disagreement was the reason to look: pdf.js applies `SASLprep` at revision 6 and not at
/// revision 5, and Apache `PDFBox` guards it with `dicRevision == REVISION_6` on both the
/// reading and the writing side. Two implementations agreeing is evidence about a reading and
/// never a target (`CLAUDE.md` principle 5); here the document they are about disagrees with
/// them.
///
/// **What the disagreement can cost is small and now bounded.** `SASLprep` is the identity on
/// every ASCII password and on the empty one, so the three readers can only separate on a
/// password carrying a character the profile normalises away or prohibits — and a writer
/// following the supplement produced the prepared form, so a reader that skips the step
/// cannot authenticate against it at all. The corpus cannot see the difference: its one
/// revision-5 witness with a known password is `issue21579.pdf`, whose `pässwört` is outside
/// ASCII and which `SASLprep` leaves exactly as it is, so pdf.js opens it as this does.
#[expect(
    clippy::doc_markdown,
    reason = "the supplement's two sentences are quoted verbatim, and a quotation with backticks \
              added to please a lint is no longer a quotation"
)]
fn utf8_password(password: &str) -> SyntaxResult<Vec<u8>> {
    // Uniform: `stringprep`'s error names the character the profile prohibits, which is a fact
    // about the secret, and a password that cannot be prepared authenticates nothing (ADR 6901).
    let prepared = stringprep::saslprep(password).map_err(|_| SyntaxError::PasswordRequired)?;
    let mut bytes = prepared.as_bytes().to_vec();
    // Truncating UTF-8 at a fixed byte count can split a character. The clause says bytes,
    // and a writer following it produced bytes, so this follows the bytes.
    bytes.truncate(MOST_PASSWORD_BYTES);
    Ok(bytes)
}

/// The bytes §7.6.4.1 reads of a prepared password: "truncated to the first 127 bytes if the string
/// is longer than 127 bytes".
pub const MOST_PASSWORD_BYTES: usize = 127;

/// Why a password a person chose for a new file cannot be its password (§7.6.4.1's preparation).
///
/// It names neither the character nor its place, which are facts about the secret (ADR 6901).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unusable {
    /// Nothing is left of it: it is empty, or holds only characters the preparation drops.
    Empty,
    /// It holds a character the preparation forbids: a control character, or one Unicode 3.2 did
    /// not have, as a small picture is.
    Character,
    /// It mixes letters written from the right with others, or does not begin and end with one.
    Direction,
}

/// How long `password` is in the bytes the standard reads, once it is prepared as §7.6.4.1 has it;
/// past [`MOST_PASSWORD_BYTES`] the rest counts for nothing.
///
/// # Errors
///
/// [`Unusable`], where a conforming reader could never be given it.
pub fn prepared_length(password: &str) -> Result<usize, Unusable> {
    let prepared = |text: &str| stringprep::saslprep(text).map(|prepared| prepared.len());
    match prepared(password) {
        Ok(0) => Err(Unusable::Empty),
        Ok(length) => Ok(length),
        // The crate keeps its reason to itself. Each character alone passes the rule about
        // direction, so what fails only together fails by that rule.
        Err(_) => {
            let mut buffer = [0; 4];
            let alone = password
                .chars()
                .all(|character| prepared(character.encode_utf8(&mut buffer)).is_ok());
            Err(if alone {
                Unusable::Direction
            } else {
                Unusable::Character
            })
        }
    }
}

/// XORs every byte of `key` with `value` — §7.6.4.4.4 step (e) and §7.6.4.4.6 step (b).
fn xor_each(key: &[u8], value: u8) -> Vec<u8> {
    key.iter().map(|byte| byte ^ value).collect()
}

/// Applies RC4 in place, returning `None` for a key length the cipher does not accept.
fn rc4_apply(key: &[u8], data: &mut [u8]) -> Option<()> {
    // not a repair: the cipher library's refusal is returned as `None` for the caller to report; no
    // value stands in.
    let mut cipher = rc4::Rc4::new_from_slice(key).ok()?;
    cipher.apply_keystream(data);
    Some(())
}

/// §7.6.3.2 step (d) and §7.6.3.3 step (a): AES-CBC with the initialisation vector at the
/// front of the data, and RFC 8018 padding removed.
fn aes_cbc_decrypt(key: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    let (iv, body) = data.split_at_checked(AES_BLOCK)?;
    if !body.len().is_multiple_of(AES_BLOCK) {
        return None;
    }
    if body.is_empty() {
        // "the initialization vector is a 16-byte random number that is stored as the first
        // 16 bytes of the encrypted stream": with nothing after it there are no ciphertext
        // blocks and so no message. A writer following §7.6.3.1's padding rule to the letter
        // would have emitted a further block of sixteen 0x10 bytes — "the pad is present
        // when M is evenly divisible by 16" — and `secHandler.pdf` does not. Reading the
        // absent blocks as an absent message is the clause's own decomposition, not a
        // tolerance: the alternative is to call an empty content stream undecryptable.
        return Some(Vec::new());
    }

    let mut out = vec![0u8; body.len()];
    let plain_len = match key.len() {
        16 => cbc::Decryptor::<Aes128>::new_from_slices(key, iv)
            // not a repair: the cipher library's refusals are returned as `None` for the caller to
            // report; no value stands in.
            .ok()?
            .decrypt_padded_b2b::<Pkcs7>(body, &mut out)
            .ok()?
            .len(),
        // not a repair: the cipher library's refusals are returned as `None` for the caller to
        // report; no value stands in.
        32 => cbc::Decryptor::<Aes256>::new_from_slices(key, iv)
            .ok()?
            .decrypt_padded_b2b::<Pkcs7>(body, &mut out)
            .ok()?
            .len(),
        _ => return None,
    };
    out.truncate(plain_len);
    Some(out)
}

/// The inverse of [`aes_cbc_decrypt`]: RFC 8018's pad added, a fresh initialisation vector
/// in front.
///
/// ISO 32000-2 §7.6.3.2 step (d), which is the one sentence in §7.6.3 that binds a writer and
/// nobody else:
///
/// > If using the AES algorithm, the Cipher Block Chaining (CBC) mode, which requires an
/// > initialization vector, is used. The block size parameter is set to 16 bytes, and the
/// > initialization vector is a 16-byte random number that is stored as the first 16 bytes
/// > of the encrypted stream or string.
///
/// The vector comes from the platform's own cryptographic source rather than from anything
/// this crate derives, because a CBC initialisation vector a reader of the file can predict
/// is a CBC mode without one. A source that refuses is a `None` rather than a weaker vector:
/// there is no second-best answer here, and the caller's refusal is already a named error.
///
/// `Pkcs7` is §7.6.3.1's rule spelled in a library: "For an original message length of M,
/// the pad shall consist of 16 - (M modulo 16) bytes whose value shall also be 16 - (M
/// modulo 16)" — including the whole extra block when M is already a multiple of 16, which
/// is why the output buffer is a block longer than the input rounded down.
fn aes_cbc_encrypt(key: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    let mut iv = [0u8; AES_BLOCK];
    // not a repair: a failed platform entropy read is returned as `None` for the caller to report;
    // no value stands in.
    getrandom::fill(&mut iv).ok()?;
    aes_cbc_encrypt_with_iv(key, iv, data)
}

/// [`aes_cbc_encrypt`] with §7.6.3.3's initialisation vector supplied rather than generated.
///
/// A whole file written by [`crate::serialize()`] takes every unpredictable byte from one
/// [`Entropy`], so that the write is a function of its inputs and a test can state the file it
/// expects. §7.5.6's incremental update has no such seam and reaches the platform directly.
fn aes_cbc_encrypt_with_iv(key: &[u8], iv: [u8; AES_BLOCK], data: &[u8]) -> Option<Vec<u8>> {
    let padded = data
        .len()
        .checked_div(AES_BLOCK)?
        .checked_add(1)?
        .checked_mul(AES_BLOCK)?;
    let mut body = vec![0u8; padded];
    let written = match key.len() {
        16 => cbc::Encryptor::<Aes128>::new_from_slices(key, &iv)
            // not a repair: the cipher library's refusals are returned as `None` for the caller to
            // report; no value stands in.
            .ok()?
            .encrypt_padded_b2b::<Pkcs7>(data, &mut body)
            .ok()?
            .len(),
        // not a repair: the cipher library's refusals are returned as `None` for the caller to
        // report; no value stands in.
        32 => cbc::Encryptor::<Aes256>::new_from_slices(key, &iv)
            .ok()?
            .encrypt_padded_b2b::<Pkcs7>(data, &mut body)
            .ok()?
            .len(),
        _ => return None,
    };
    body.truncate(written);

    let mut out = Vec::with_capacity(AES_BLOCK.saturating_add(body.len()));
    out.extend_from_slice(&iv);
    out.append(&mut body);
    Some(out)
}

/// Which way [`aes_cbc_decrypt_raw_with`] runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Direction {
    /// Algorithm 2.B step (b) under a 128-bit key, and Algorithm 8 step (b) and Algorithm 9
    /// step (b) under a 256-bit one.
    Encrypt,
    /// Algorithm 2.A steps (d) and (e), which unwrap `/OE` and `/UE`.
    Decrypt,
}

/// AES-CBC with an explicit initialisation vector and no padding.
///
/// Algorithm 2.A calls for exactly this — "AES-256 in CBC mode with no padding and an
/// initialization vector of zero" — and so does Algorithm 2.B, in the other direction.
fn aes_cbc_decrypt_raw(key: &[u8], iv: [u8; AES_BLOCK], data: &[u8]) -> Option<Vec<u8>> {
    aes_cbc_decrypt_raw_with(Direction::Decrypt, key, &iv, data)
}

/// [`aes_cbc_decrypt_raw`]'s inverse: the same mode, run forwards.
///
/// §7.6.4.4.7 step (b) and §7.6.4.4.8 step (b) ask for exactly this — AES-256 in CBC mode with
/// no padding and an initialisation vector of zero — over the 32-byte file encryption key,
/// which is two whole blocks and so needs no padding to be a whole number of them.
fn aes_cbc_encrypt_raw(key: &[u8], iv: [u8; AES_BLOCK], data: &[u8]) -> Option<Vec<u8>> {
    aes_cbc_decrypt_raw_with(Direction::Encrypt, key, &iv, data)
}

/// The body of [`aes_cbc_decrypt_raw`], with the direction chosen by the caller.
fn aes_cbc_decrypt_raw_with(
    direction: Direction,
    key: &[u8],
    iv: &[u8],
    data: &[u8],
) -> Option<Vec<u8>> {
    if data.is_empty() || !data.len().is_multiple_of(AES_BLOCK) {
        return None;
    }
    let mut out = data.to_vec();
    let blocks: &mut [[u8; AES_BLOCK]] = as_blocks(&mut out)?;

    match (direction, key.len()) {
        (Direction::Encrypt, 16) => {
            // not a repair: the cipher library's refusal is returned as `None` for the caller to
            // report; no value stands in.
            let mut cipher = cbc::Encryptor::<Aes128>::new_from_slices(key, iv).ok()?;
            for block in blocks {
                cipher.encrypt_block(block.into());
            }
        }
        (Direction::Encrypt, 32) => {
            // not a repair: the cipher library's refusal is returned as `None` for the caller to
            // report; no value stands in.
            let mut cipher = cbc::Encryptor::<Aes256>::new_from_slices(key, iv).ok()?;
            for block in blocks {
                cipher.encrypt_block(block.into());
            }
        }
        (Direction::Decrypt, 32) => {
            // not a repair: the cipher library's refusal is returned as `None` for the caller to
            // report; no value stands in.
            let mut cipher = cbc::Decryptor::<Aes256>::new_from_slices(key, iv).ok()?;
            for block in blocks {
                cipher.decrypt_block(block.into());
            }
        }
        _ => return None,
    }
    Some(out)
}

/// Reinterprets a byte buffer whose length is a multiple of the block size as blocks.
fn as_blocks(data: &mut [u8]) -> Option<&mut [[u8; AES_BLOCK]]> {
    let (blocks, rest) = data.as_chunks_mut::<AES_BLOCK>();
    rest.is_empty().then_some(blocks)
}

/// What §7.6.4.4.9's Algorithm 10 wrote into the 16-byte `/Perms` block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PermsBlock {
    /// Bytes 0 to 3, "treated as a little-endian integer".
    flags: u32,
    /// Byte 8, "the ASCII character 'T' or 'F' according to the `EncryptMetadata` boolean".
    encrypt_metadata: bool,
}

/// The `/Perms` block of an AES-256 revision, where it verifies, and why a revision 6 file's
/// permissions are not bound to its key where it does not (A953, ADR 3309).
///
/// A document opened without a key (`key` empty) has no block to verify and is neither.
fn verified_perms(
    key: &[u8],
    revision: i64,
    perms: &Object,
) -> (Option<PermsBlock>, Option<UnboundPermissions>) {
    if revision < 5 || key.is_empty() {
        return (None, None);
    }
    // not a repair: an absent /Perms reads as no bytes, which `perms_block` cannot decode, and the
    // match below reports it as `UnboundPermissions::Absent`; no value stands in.
    match perms_block(key, perms.as_string().unwrap_or_default()) {
        Some(block) => (Some(block), None),
        None if revision == 6 => (
            None,
            Some(match perms.as_string() {
                None => UnboundPermissions::Absent,
                Some(bytes) if bytes.len() < AES_BLOCK => UnboundPermissions::Short,
                Some(_) => UnboundPermissions::Unverified,
            }),
        ),
        None => (None, None),
    }
}

/// §7.6.4.4.12, Algorithm 13: decrypts and validates the encrypted permissions block.
///
/// The block is the tamper-evident copy of what `/P` and `/EncryptMetadata` say, and
/// §7.6.4.3.3 step (f) — part of retrieving the key rather than a separate check — states
/// flatly that "Bytes 0-3 of the decrypted Perms entry, treated as a little-endian integer,
/// **are** the user permissions", and that "\[t]hey shall match the value in the P key";
/// Algorithm 13 says only that they "should match". A file whose two copies disagree is
/// therefore one the standard does not describe, and **neither clause says which copy then
/// wins**: reading the block that carries the "adb" marker is this reader's recovery policy
/// for that file, chosen because the block is the copy under the key, not a rule the clause
/// states (ADR 2962). A block without the marker is unreadable, and then the plaintext `/P` is
/// all the file offers.
fn perms_block(key: &[u8], perms: &[u8]) -> Option<PermsBlock> {
    // not a repair: a /Perms that is not one block, or that no cipher can read, yields `None` and
    // the caller reports it; no value stands in.
    let mut block = <[u8; AES_BLOCK]>::try_from(perms.get(..AES_BLOCK)?).ok()?;
    // Algorithm 13 step (a): AES-256 in ECB mode over one block, which is one application of
    // the block cipher and so needs no mode at all. The clause used to say "with an
    // initialization vector of zero" here, and Errata Collection 3 struck that phrase out of
    // all three of its ECB occurrences — Issue #24, `/State` `Review` `Completed` — for exactly
    // the reason written on this line before the erratum could be read (ADR 0253). The CBC
    // occurrences in Algorithm 2.A keep it, which is why `key_from_encrypted` still quotes it.
    // not a repair: the cipher library's refusal is returned as `None` for the caller to report; no
    // value stands in.
    let cipher = Aes256::new_from_slice(key).ok()?;
    cipher.decrypt_block((&mut block).into());

    // "Verify that bytes 9-11 of the result are the characters 'a', 'd', 'b'." Without
    // them the key, the block or the file is wrong, and there is nothing to read.
    if block.get(9..12) != Some(b"adb") {
        return None;
    }
    Some(PermsBlock {
        // not a repair: a four-byte range of a sixteen-byte array this reader just decrypted, so
        // the range exists.
        flags: u32::from_le_bytes(<[u8; 4]>::try_from(block.get(..4)?).ok()?),
        encrypt_metadata: block.get(8) == Some(&b'T'),
    })
}

/// Where §7.6.4.4.7 step (a)'s "strong random number generator" bytes come from.
///
/// Three of §7.6.4's writer-side steps need bytes nobody can predict — Algorithm 8 step (a)'s
/// and Algorithm 9 step (a)'s sixteen salt bytes, Algorithm 10 step (e)'s four filler bytes —
/// and §7.6.3.3 needs a fresh initialisation vector in front of every string and stream. None
/// of them is derivable from the document, so they enter the writer from outside it. That is
/// what this trait is: the one seam through which a whole-file write stops being a function of
/// its inputs, named so that a caller can supply it and a test can supply a fixed one.
///
/// A source that refuses is a refusal and never a weaker answer: [`Entropy::fill`] returning
/// `false` aborts the write rather than writing a salt somebody could guess.
pub trait Entropy {
    /// Fills `out` with unpredictable bytes, answering whether it could.
    fn fill(&mut self, out: &mut [u8]) -> bool;
}

/// The platform's own cryptographic source.
///
/// What a host supplies when it has no reason to supply anything else; `getrandom` is the
/// same call `aes_cbc_encrypt` makes for §7.5.6's incremental update.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemEntropy;

impl Entropy for SystemEntropy {
    fn fill(&mut self, out: &mut [u8]) -> bool {
        getrandom::fill(out).is_ok()
    }
}

/// The five entries a revision 6 encryption dictionary states, and the key they protect.
///
/// §7.6.4.4.7's Algorithm 8 computes `/U` and `/UE`, §7.6.4.4.8's Algorithm 9 computes `/O`
/// and `/OE`, and §7.6.4.4.9's Algorithm 10 computes `/Perms`. All three take the file
/// encryption key as an input rather than producing it, which is the difference between this
/// revision and Algorithm 2's: at revision 4 and earlier the key is a hash *of* the password,
/// so there is nothing to choose; here the key is the writer's own 32 bytes and each password
/// gets a wrapping of it.
#[derive(Debug, Clone)]
pub(crate) struct Revision6 {
    /// The file encryption key §7.6.3.3's Algorithm 1.A uses on every string and stream.
    pub(crate) key: [u8; 32],
    /// Table 21's `/U`: Algorithm 8 step (a)'s hash, User Validation Salt and User Key Salt.
    pub(crate) user: [u8; 48],
    /// Table 21's `/UE`: the file encryption key wrapped under the user password.
    pub(crate) user_encryption: [u8; 32],
    /// Table 21's `/O`: Algorithm 9 step (a)'s hash, Owner Validation Salt and Owner Key Salt.
    pub(crate) owner: [u8; 48],
    /// Table 21's `/OE`: the file encryption key wrapped under the owner password.
    pub(crate) owner_encryption: [u8; 32],
    /// Table 21's `/Perms`: Algorithm 10's encrypted copy of `/P` and `/EncryptMetadata`.
    pub(crate) perms: [u8; 16],
}

/// The bytes §7.6.4.4's writer-side algorithms cannot derive from anything.
///
/// Held as one value so that [`revision6`] is a pure function of its arguments: the caller takes
/// these from an [`Entropy`] and names its own refusal, and the algorithms below never reach for
/// a source of their own.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Unpredictable {
    /// The file encryption key §7.6.3.3's Algorithm 1.A will use.
    ///
    /// **Where it comes from is the writer's, and the standard says so by omission.** Algorithms
    /// 8 and 9 both say to "encrypt the file encryption key", taking it as something that already
    /// exists; §7.6.4.3.1 says a security handler's function is "to generate a file encryption
    /// key" and, for revision 6, sends the reader to Algorithm 2.A, which *retrieves* one.
    /// Nothing states how a writer picks it, so it is picked the only way a key nobody can derive
    /// from the file can be picked.
    pub(crate) key: [u8; 32],
    /// Algorithm 8 step (a)'s sixteen bytes then Algorithm 9 step (a)'s, in that order.
    pub(crate) salts: [u8; 32],
    /// Algorithm 10 step (e)'s "4 bytes of random data, which will be ignored".
    pub(crate) filler: [u8; 4],
}

/// Runs §7.6.4.4.7's Algorithm 8, §7.6.4.4.8's Algorithm 9 and §7.6.4.4.9's Algorithm 10.
///
/// `flags` is Table 22's word as `/P` will state it, and `encrypt_metadata` Table 21's entry;
/// both go into the `/Perms` block so that a reader can tell a tampered copy from the file the
/// writer wrote.
///
/// # Errors
///
/// [`SyntaxError::UnsupportedEncryption`] where §7.6.4.1's `SASLprep` preparation refuses a
/// password, whose character it does not name, and where the cipher refuses a key or a block this
/// function built. Never [`SyntaxError::PasswordRequired`], which asks a person for the password
/// of a file: here they have just chosen one (ADR 10532).
pub(crate) fn revision6(
    user_password: &str,
    owner_password: &str,
    flags: i32,
    encrypt_metadata: bool,
    random: &Unpredictable,
) -> SyntaxResult<Revision6> {
    let refused = |detail: &str| SyntaxError::UnsupportedEncryption {
        detail: detail.to_owned(),
    };

    // §7.6.4.1: "All passwords for revision 6 shall be based on Unicode", prepared by SASLprep
    // and truncated to 127 bytes — §7.6.4.3.3 steps (a) and (b), which every "UTF-8 password"
    // below means.
    let prepared = |password: &str, whose: &str| {
        utf8_password(password).map_err(|_| {
            refused(&format!(
                "the {whose} password chosen holds a character that SASLprep prohibits \
                 (§7.6.4.1), so no reader could be given it"
            ))
        })
    };
    let user_bytes = prepared(user_password, "user")?;
    let owner_bytes = prepared(owner_password, "owner")?;
    let key = random.key;

    // Algorithm 8 step (a): "Generate 16 random bytes of data using a strong random number
    // generator. The first 8 bytes are the User Validation Salt. The second 8 bytes are the
    // User Key Salt." Algorithm 9 step (a) says the same of the owner's sixteen, which is why
    // one run of thirty-two bytes is split rather than two of sixteen: the order they are
    // consumed in is then stated here rather than by the number of calls a caller made.
    let (user_salts, owner_salts) = random.salts.split_at(16);
    let (user_validation, user_key_salt) = user_salts.split_at(8);
    let (owner_validation, owner_key_salt) = owner_salts.split_at(8);

    // Algorithm 8 step (a), second half: the 48-byte /U is the hash, then both salts.
    let mut user = [0u8; 48];
    let user_hash = hash_2b(&user_bytes, user_validation, &[]);
    fill_48(&mut user, &user_hash, user_validation, user_key_salt)
        .ok_or_else(|| refused("§7.6.4.4.7 step (a) produced no 32-byte hash"))?;

    // Step (b): the intermediate key wraps the file encryption key with no padding and a zero
    // initialisation vector, which is the exact inverse of Algorithm 2.A step (e).
    let user_encryption = wrap_key(&hash_2b(&user_bytes, user_key_salt, &[]), &key)
        .ok_or_else(|| refused("§7.6.4.4.7 step (b) could not wrap the file encryption key"))?;

    // Algorithm 9 step (a): the owner's hash takes the 48-byte /U as well, which is why /U is
    // computed first and is the reason the two algorithms are one function.
    let mut owner = [0u8; 48];
    let owner_hash = hash_2b(&owner_bytes, owner_validation, &user);
    fill_48(&mut owner, &owner_hash, owner_validation, owner_key_salt)
        .ok_or_else(|| refused("§7.6.4.4.8 step (a) produced no 32-byte hash"))?;

    // Step (b), with the same /U appended.
    let owner_encryption = wrap_key(&hash_2b(&owner_bytes, owner_key_salt, &user), &key)
        .ok_or_else(|| refused("§7.6.4.4.8 step (b) could not wrap the file encryption key"))?;

    let perms = perms_entry(&key, flags, encrypt_metadata, random.filler)
        .ok_or_else(|| refused("§7.6.4.4.9 step (f) could not encrypt the permissions block"))?;

    Ok(Revision6 {
        key,
        user,
        user_encryption,
        owner,
        owner_encryption,
        perms,
    })
}

/// Lays Algorithm 8's and Algorithm 9's three sections into one 48-byte entry.
fn fill_48(out: &mut [u8; 48], hash: &[u8], validation: &[u8], key_salt: &[u8]) -> Option<()> {
    out.get_mut(..32)?.copy_from_slice(hash.get(..32)?);
    out.get_mut(32..40)?.copy_from_slice(validation.get(..8)?);
    out.get_mut(40..48)?.copy_from_slice(key_salt.get(..8)?);
    Some(())
}

/// Algorithm 8 step (b) and Algorithm 9 step (b): "encrypt the file encryption key using
/// AES-256 in CBC mode with no padding and an initialization vector of zero".
///
/// The inverse of [`file_key_from`], and it is written as one function for the same reason that
/// one is: a wrapping and an unwrapping that disagreed about the mode would produce a file this
/// reader could not open, and there is one place to get it right.
fn wrap_key(intermediate: &[u8], key: &[u8; 32]) -> Option<[u8; 32]> {
    let wrapped = aes_cbc_encrypt_raw(intermediate, [0; AES_BLOCK], key)?;
    // not a repair: the length of this reader's own AES output, not a value the file states.
    <[u8; 32]>::try_from(wrapped.as_slice()).ok()
}

/// §7.6.4.4.9, Algorithm 10: the 16-byte `/Perms` block, filled and encrypted.
///
/// The inverse of [`perms_block`], step for step. Step (a) extends "the permissions (contents
/// of the P integer) to 64 bits by setting the upper 32 bits to all 1's", step (b) records
/// "the 8 bytes of permission in the bytes 0-7 of the block, low order byte first", step (c)
/// sets byte 8 "to the ASCII character 'T' or 'F' according to the EncryptMetadata boolean",
/// step (d) sets bytes 9 to 11 to `a`, `d`, `b`, and step (e) sets bytes 12 to 15 "to 4 bytes
/// of random data, which will be ignored".
#[expect(
    clippy::doc_markdown,
    reason = "the clause's five steps are quoted verbatim, and a quotation with backticks added \
              to please a lint is no longer a quotation"
)]
fn perms_entry(
    key: &[u8; 32],
    flags: i32,
    encrypt_metadata: bool,
    filler: [u8; 4],
) -> Option<[u8; 16]> {
    let extended = u64::from(flags.cast_unsigned()) | 0xFFFF_FFFF_0000_0000;
    let mut block = [0u8; AES_BLOCK];
    block.get_mut(..8)?.copy_from_slice(&extended.to_le_bytes());
    *block.get_mut(8)? = if encrypt_metadata { b'T' } else { b'F' };
    block.get_mut(9..12)?.copy_from_slice(b"adb");
    block.get_mut(12..16)?.copy_from_slice(&filler);

    // Step (f): "Encrypt the 16-byte block using AES-256 in ECB mode … using the file
    // encryption key as the key." One block under one key is one application of the block
    // cipher, so there is no mode to configure; Errata Collection 3's Issue #24 struck the
    // initialisation vector out of all three of the clause's ECB sentences for that reason
    // (ADR 0253), and this function is the writing half of what `perms_block` reads.
    // not a repair: the cipher library's refusal is returned as `None` for the caller to report; no
    // value stands in.
    let cipher = Aes256::new_from_slice(key).ok()?;
    cipher.encrypt_block((&mut block).into());
    Some(block)
}

#[cfg(test)]
mod tests {
    use super::*;

    // RFC 4013 section 3 examples plus PDF §7.6.4.3.3 UTF-8 byte limit.
    #[test]
    fn r6_password_preparation_matches_saslprep_vectors_and_byte_limit() {
        assert_eq!(
            utf8_password("I\u{00ad}X").expect("soft hyphen maps away"),
            b"IX"
        );
        assert_eq!(
            utf8_password("\u{00aa}").expect("NFKC maps feminine ordinal"),
            b"a"
        );
        assert!(
            utf8_password("\u{0007}").is_err(),
            "RFC 4013 prohibits this control"
        );

        assert_eq!(utf8_password("USER").expect("case is preserved"), b"USER");
        assert!(
            utf8_password("\u{0627}1").is_err(),
            "RFC 4013 bidirectional check"
        );
        // Normalization must precede the byte limit: U+00AA becomes one ASCII byte.
        let normalizes_first = format!("{}\u{00aa}", "a".repeat(126));
        assert_eq!(
            utf8_password(&normalizes_first).expect("normalize then truncate"),
            vec![b'a'; 127]
        );

        let ascii = "a".repeat(128);
        assert_eq!(
            utf8_password(&ascii).expect("ASCII is SASLprep-stable"),
            vec![b'a'; 127]
        );

        // Truncation is specified in UTF-8 bytes after preparation. 126 ASCII bytes followed by
        // U+00E9 occupies 128 bytes, so byte 127 is the first byte (C3) of the final UTF-8 pair.
        // This checks byte-order/length semantics independently of a character-count truncation.
        let multibyte = format!("{}é", "a".repeat(126));
        let expected = [vec![b'a'; 126], vec![0xC3]].concat();
        assert_eq!(
            utf8_password(&multibyte).expect("prepared string"),
            expected
        );
    }

    /// RFC 4013 section 3's examples, asked as a person who chooses a password asks them.
    #[test]
    fn a_password_that_no_reader_could_be_given_says_which_kind_it_is() {
        assert_eq!(prepared_length("I\u{00ad}X"), Ok(2));
        assert_eq!(prepared_length(&"é".repeat(100)), Ok(200));
        for nothing in ["", "\u{00ad}"] {
            assert_eq!(prepared_length(nothing), Err(Unusable::Empty));
        }
        for refused in ["\u{7}", "sun \u{1f600}"] {
            assert_eq!(prepared_length(refused), Err(Unusable::Character));
        }
        for refused in ["\u{627}1", "\u{5d0}a\u{5d0}"] {
            assert_eq!(prepared_length(refused), Err(Unusable::Direction));
        }
        assert_eq!(prepared_length("\u{5d0} 12 \u{5d1}"), Ok(8));
    }

    /// RC4 against RFC 6229's first test vector.
    ///
    /// The cipher comes from a dependency, so what this pins is the *call*: a key handed
    /// over unchanged and a keystream applied from offset zero. Getting either wrong
    /// produces plausible-looking bytes, which is the failure mode trap 1 describes.
    #[test]
    fn rc4_matches_rfc_6229() {
        let key = [0x01, 0x02, 0x03, 0x04, 0x05];
        let mut data = [0u8; 16];
        rc4_apply(&key, &mut data).expect("a five-byte key is within RC4's range");
        assert_eq!(
            data,
            [
                0xB2, 0x39, 0x63, 0x05, 0xF0, 0x3D, 0xC0, 0x27, 0xCC, 0xC3, 0x52, 0x4A, 0x0A, 0x11,
                0x18, 0xA8
            ]
        );
    }

    /// §7.6.4.3.2 step (a), on the case every reader takes first: the empty password.
    #[test]
    fn an_empty_password_is_the_padding_string() {
        assert_eq!(pad_password("").expect("ASCII"), PAD);
    }

    /// The same step on a password shorter than 32 bytes.
    ///
    /// The assertion that matters is the second: the tail comes from the *beginning* of the
    /// padding string. The first implementation here overlaid the password on `PAD` in
    /// place instead, which is indistinguishable for the empty password — and the empty
    /// password is the one every reader tries first, so all nineteen of the corpus's
    /// password-less encrypted documents opened correctly while every document with a
    /// password was refused.
    #[test]
    fn a_short_password_is_extended_from_the_start_of_the_padding_string() {
        let padded = pad_password("abc").expect("ASCII");
        assert_eq!(padded.get(..3), Some(b"abc".as_slice()));
        assert_eq!(padded.get(3..), PAD.get(..29));
    }

    /// A password longer than 32 bytes keeps "only its first 32 bytes".
    #[test]
    fn a_long_password_is_truncated() {
        let padded = pad_password(&"x".repeat(40)).expect("ASCII");
        assert_eq!(padded, [b'x'; 32]);
    }

    /// The whole of Annex D Table D.3, and the refusal that is the encoding's own limit.
    ///
    /// §7.6.4.3.2 step (a)'s conversion is the whole table `crate::text_string` holds, not the
    /// ranges where `PDFDocEncoding` and Unicode agree by inspection, so a password containing
    /// anything else is converted rather than refused.
    #[test]
    fn a_password_is_converted_by_the_table_rather_than_by_the_ranges_that_agree() {
        assert_eq!(
            pdf_doc_encode("Aé~").expect("in range"),
            vec![0x41, 0xE9, 0x7E]
        );
        // The three codes below 0x20 that are characters rather than controls, and the block
        // from 0x80 to 0x9F, are exactly what the old derivation could not reach.
        assert_eq!(
            pdf_doc_encode("a\u{2014}b").expect("EM DASH is 0x84"),
            vec![0x61, 0x84, 0x62]
        );
        assert_eq!(
            pdf_doc_encode("\u{20AC}").expect("EURO SIGN is 0xA0"),
            vec![0xA0]
        );
        assert_eq!(
            pdf_doc_encode("\u{2020}").expect("DAGGER is 0x81"),
            vec![0x81]
        );

        // And what is still refused is refused by the encoding rather than by this crate:
        // U+00A0 NO-BREAK SPACE has no code at all, because 0xA0 is the euro sign.
        assert!(pdf_doc_encode("\u{00A0}").is_err());
        assert!(pdf_doc_encode("\u{4E2D}").is_err(), "a CJK ideograph");
    }

    /// §7.6.3.2 steps (b) to (d), worked from the clause's own example.
    ///
    /// > For example, for object number 258 and generation number 7, the hexadecimal
    /// > values 0x02 0x01 0x00 0x07 0x00 would be appended to the file encryption key.
    #[test]
    fn an_object_key_appends_the_bytes_the_clause_names() {
        let encryption = Encryption {
            key: vec![1, 2, 3, 4, 5],
            withheld: None,
            opened_by: None,
            stream: Method::Rc4,
            string: Method::Rc4,
            embedded_file: Method::Rc4,
            filters: BTreeMap::new(),
            string_key: None,
            own_keys: BTreeMap::new(),
            encrypt_metadata: true,
            permissions: Permissions::from_flags(-1, false, 4),
            unbound: None,
            pairing_repaired: false,
            legacy: None,
        };
        let id = ObjectId::new(258, 7);

        let mut expected = md5::Md5::new();
        expected.update([1, 2, 3, 4, 5]);
        expected.update([0x02, 0x01, 0x00, 0x07, 0x00]);
        let expected = expected.finalize();

        let key = encryption.object_key(Method::Rc4, id);
        // n + 5 is 10, which is under the 16-byte cap.
        assert_eq!(key.len(), 10);
        assert_eq!(key.as_slice(), expected.get(..10).expect("MD5 is 16 bytes"));
    }

    /// The `sAlT` extension, which applies to AES and to nothing else.
    #[test]
    fn an_aes_object_key_is_salted_and_the_rc4_one_is_not() {
        let encryption = Encryption {
            key: vec![9; 16],
            withheld: None,
            opened_by: None,
            stream: Method::AesV2,
            string: Method::AesV2,
            embedded_file: Method::AesV2,
            filters: BTreeMap::new(),
            string_key: None,
            own_keys: BTreeMap::new(),
            encrypt_metadata: true,
            permissions: Permissions::from_flags(-1, false, 4),
            unbound: None,
            pairing_repaired: false,
            legacy: None,
        };
        let id = ObjectId::new(1, 0);
        // §7.6.3.2 steps (b) to (d) on a 16-byte key of 0x09 and object 1 generation 0: the
        // input is the key, then 0x01 0x00 0x00 and 0x00 0x00, then (AES only) "sAlT", and
        // n + 5 is 21, so the cap of 16 bytes takes the whole digest. The two digests were
        // computed outside the program with MD5.
        assert_eq!(
            encryption.object_key(Method::AesV2, id),
            [
                0x07, 0x1c, 0x5b, 0xf4, 0xfe, 0x19, 0x1b, 0xf1, 0x14, 0xc8, 0x72, 0x5f, 0x38, 0xd4,
                0x58, 0xb8
            ]
        );
        assert_eq!(
            encryption.object_key(Method::Rc4, id),
            [
                0x30, 0x64, 0x7e, 0xc0, 0x8c, 0x09, 0x95, 0x67, 0x58, 0xc5, 0x6c, 0xb6, 0x0b, 0x82,
                0xd1, 0x7d
            ]
        );
        // Algorithm 1.A "does not modify the file encryption key at all".
        assert_eq!(encryption.object_key(Method::AesV3, id), vec![9; 16]);
    }

    /// §7.6.4.4.12's Algorithm 13, against a block laid out by §7.6.4.4.9's Algorithm 10.
    ///
    /// Building the block here means encrypting, which is the one place in this file a test
    /// runs a cipher the reader never does — and that is what makes it a test rather than a
    /// restatement: Algorithm 10 says where each field goes and Algorithm 13 says where to
    /// read it, and only agreeing on both recovers the permissions.
    #[test]
    fn a_perms_block_yields_the_permissions_algorithm_10_stored() {
        use aes::cipher::BlockCipherEncrypt as _;

        let key = [7u8; 32];
        let mut block = [0u8; 16];
        // (b) the permissions in bytes 0 to 7, low order first; (c) byte 8 from
        // EncryptMetadata; (d) the marker; (e) four bytes that "will be ignored".
        block
            .get_mut(..4)
            .expect("a 16-byte block")
            .copy_from_slice(&0xFFFF_F0C0_u32.to_le_bytes());
        block.get_mut(4..8).expect("a 16-byte block").fill(0xFF);
        *block.get_mut(8).expect("a 16-byte block") = b'F';
        block
            .get_mut(9..12)
            .expect("a 16-byte block")
            .copy_from_slice(b"adb");
        block.get_mut(12..).expect("a 16-byte block").fill(0x5A);

        let cipher = Aes256::new_from_slice(&key).expect("a 32-byte key");
        let mut sealed = block;
        cipher.encrypt_block((&mut sealed).into());

        assert_eq!(
            perms_block(&key, &sealed),
            Some(PermsBlock {
                flags: 0xFFFF_F0C0,
                encrypt_metadata: false,
            })
        );

        // Without the marker there is nothing to read, whatever the rest holds.
        let mut spoiled = block;
        *spoiled.get_mut(9).expect("a 16-byte block") = b'x';
        let mut sealed = spoiled;
        cipher.encrypt_block((&mut sealed).into());
        assert_eq!(perms_block(&key, &sealed), None);
    }

    /// Table 22's bit numbering, from 1 rather than 0.
    #[test]
    fn permissions_read_the_bits_table_22_names() {
        // -44 is the clause's own example: "assuming revision 2 of the security handler,
        // the value -44 permits printing and copying but disallows modifying the contents
        // and annotations."
        let permissions = Permissions::from_flags(-44, false, 2);
        assert!(permissions.print);
        assert!(permissions.copy);
        assert!(!permissions.modify);
        assert!(!permissions.annotate);
        // And the half of that example a reader can get wrong: bit 9 is *set* in it, because
        // Table 22 requires positions 13 to 32 to be 1 and revision 2 gives 9 no meaning at
        // all. The revision travels with the flags so that a consumer can tell the two apart.
        assert!(permissions.fill_forms, "bit 9 of -44 is set");
        assert_eq!(
            permissions.revision, 2,
            "and means nothing at this revision"
        );
    }

    /// An AES body must carry its initialisation vector and end on a block boundary.
    #[test]
    fn a_structurally_impossible_aes_body_is_refused() {
        assert!(aes_cbc_decrypt(&[0; 16], &[0; 8]).is_none());
        assert!(aes_cbc_decrypt(&[0; 16], &[0; 20]).is_none());
        // An initialisation vector with nothing after it is an empty message, not a
        // failure; `secHandler.pdf` writes exactly that for an empty content stream.
        assert_eq!(aes_cbc_decrypt(&[0; 16], &[0; 16]), Some(Vec::new()));
    }

    #[test]
    fn a_version_4_key_with_no_length_is_the_rows_128_bits() {
        // Table 20: `/Length` is "only if V is 2 or 3", with "Default value: 40", and the `/V` 4
        // row fixes "a file encryption key length of 128 bits" (2334-P02, ADR 3986).
        let get = |_: &str| Object::Null;
        let resolve = |object: &Object| object.clone();
        assert_eq!(key_length(&get, 2, &resolve), Ok(5));
        assert_eq!(key_length(&get, 3, &resolve), Ok(5));
        assert_eq!(key_length(&get, 4, &resolve), Ok(16));
    }

    #[test]
    fn a_version_and_revision_are_read_as_tables_20_and_21_pair_them() {
        // Table 21's `/R` row names the `/V` each revision goes with (ADR 3985). Every Table 22
        // permission granted, so `/V` 1 is revision 2's.
        let all = -4;
        for (version, revision) in [(1, 2), (2, 3), (4, 4), (5, 5), (5, 6)] {
            assert_eq!(
                version_and_revision(version, revision, all),
                Ok(Pairing::Tabled)
            );
        }
        for (version, revision) in [(0, 2), (3, 3), (2, 2), (4, 3), (1, 4), (4, 6), (1, 3)] {
            assert_eq!(
                version_and_revision(version, revision, all),
                Ok(Pairing::Repaired)
            );
        }
        for (version, revision) in [(2, 6), (0, 5), (4, 2), (5, 4), (6, 4), (-1, 3)] {
            assert!(version_and_revision(version, revision, all).is_err());
        }
    }

    #[test]
    fn a_version_1_goes_with_revision_3_only_where_a_revision_3_permission_is_cleared() {
        // Table 21's `/R` row: revision 2 "if the document is encrypted with a V value less than
        // 2 ... and does not have any of the access permissions set to 0 ... that are designated
        // 'Security handlers of revision 3 or greater'", revision 3 if it "has any" of them set to
        // 0. Table 22 designates bits 9, 11 and 12 (ADR 9280).
        let all: i64 = -4;
        for bit in [9, 11, 12] {
            let cleared = all & !(1 << (bit - 1));
            assert_eq!(version_and_revision(1, 3, cleared), Ok(Pairing::Tabled));
            assert_eq!(version_and_revision(1, 2, cleared), Ok(Pairing::Repaired));
        }
        // Bit 3 means printing under revision 2 as well, so clearing it keeps `/V` 1 revision 2's.
        let no_print = all & !(1 << 2);
        assert_eq!(version_and_revision(1, 2, no_print), Ok(Pairing::Tabled));
        assert_eq!(version_and_revision(1, 3, no_print), Ok(Pairing::Repaired));
    }

    /// **A `/Length` outside Table 20's range is refused before anything is sliced by it.**
    ///
    /// §7.6.3.2 step (b) derives the key length from the encryption dictionary — "n is 5
    /// unless the value of V in the encryption dictionary is greater than 1, in which case n
    /// is the value of Length divided by 8" — and that number then indexes into an MD5
    /// output, which is sixteen bytes and no more. Table 20 bounds the entry, "a multiple of
    /// 8, in the range 40 to 128", and Algorithm 1 step (d) caps the derived key at sixteen
    /// bytes in any case; nothing in the *file* is obliged to respect either.
    ///
    /// The hazard is a `hash[..n]` where `n` came from the document. hayro's issue 1273 is
    /// that slice, in their Algorithm 2, panicking with "range end index 32 out of range for
    /// slice of length 16" on a mutated encryption dictionary. The value that does it is
    /// `/Length 256`, which is a perfectly ordinary thing to write for AES-256 and which
    /// divided by 8 is twice an MD5 digest.
    ///
    /// This is a security-relevant path — the input is a document nobody has authenticated,
    /// and it is read before the password is checked — so the bound is asserted rather than
    /// argued. What is pinned is the *refusal*, a typed error, in place of a length that
    /// would later be used as an index.
    #[test]
    fn a_key_length_outside_table_20s_range_is_refused() {
        let with_length = |value: Option<i64>| {
            let entry = value;
            let get = move |key: &str| match (key, entry) {
                ("Length", Some(value)) => Object::Integer(value),
                _ => Object::Null,
            };
            let resolve = |object: &Object| object.clone();
            key_length(&get, 2, &resolve)
        };

        // Table 20's own range, in bits: 40 to 128 is 5 to 16 bytes.
        assert_eq!(with_length(Some(40)), Ok(5));
        assert_eq!(with_length(Some(128)), Ok(16));
        // "Default value: 40" bits, where the entry is absent.
        assert_eq!(with_length(None), Ok(5));

        // Past the top of the range. 256 is the value an author reaches for when they mean
        // AES-256 and are writing a revision that cannot have it — and it is exactly the one
        // that made hayro slice sixteen bytes at thirty-two. 2048 is a fuzzer's.
        for out_of_range in [136, 256, 2048, 1 << 40, 0] {
            assert!(
                with_length(Some(out_of_range)).is_err(),
                "/Length {out_of_range} is outside Table 20's range and must be refused \
                 rather than used to slice a sixteen-byte digest"
            );
        }

        // Table 20's "a multiple of 8": a bit count that is not a whole number of bytes is
        // refused rather than rounded down to a key the producer did not derive.
        for not_whole_bytes in [44, 129, 135] {
            assert!(
                with_length(Some(not_whole_bytes)).is_err(),
                "/Length {not_whole_bytes} is not a multiple of 8 and must be refused"
            );
        }

        // A negative `/Length` is no key length either: it is refused here, for the `/Length` it
        // wrote, rather than read as an absent entry and refused later as a wrong password.
        assert!(with_length(Some(-8)).is_err());

        // The property, stated as a property rather than as a list: whatever the file says,
        // the answer is an error or a length an MD5 digest can supply.
        for value in [
            i64::MIN,
            -1,
            0,
            1,
            39,
            40,
            41,
            127,
            128,
            129,
            1024,
            i64::MAX,
        ] {
            if let Ok(length) = with_length(Some(value)) {
                assert!(
                    (5..=16).contains(&length),
                    "/Length {value} yielded {length} bytes, which Algorithm 1 step (d) caps \
                     at 16 and which an MD5 output cannot supply"
                );
            }
        }
    }

    /// §7.6.4.4.2's Algorithm 3 steps (a) to (d), against an `/O` its steps (e) to (h) built.
    ///
    /// The reader runs only half of this algorithm, because §7.6.4.4.6's Algorithm 7 begins
    /// "[c]ompute a file encryption key from the supplied password string, as described in
    /// step (a) to step (d)" — so the other half has to exist somewhere for the half that
    /// ships to be checked at all. It is here, which is the trade
    /// `a_perms_block_yields_the_permissions_algorithm_10_stored` makes one algorithm over:
    /// the test encrypts, the reader decrypts, and the padded user password comes back only if
    /// the two agree on the padding, the fifty hashes, the key length and the twenty keys.
    ///
    /// **What it deliberately does not pin is the *order* of those twenty**, and the reason is
    /// the cipher rather than an omission: RC4 is a stream cipher, so twenty applications XOR
    /// twenty keystreams into the data and XOR is commutative. Step (g) counts "from 1 to 19"
    /// and Algorithm 7 step (b) unwinds "from 19 to 0"; reversing either loop leaves this test
    /// green because it leaves the plaintext identical. Reading the clause is the only way to
    /// get that order right, and following it costs nothing — which is why the code does.
    ///
    /// **This is the only thing in the tree that reaches [`unwrap_owner_entry`]**, which checking
    /// the corpus's eight password-protected documents one at a time establishes: three are
    /// revision 3 or 4 and every one of them opens on its *user* password, which returns before
    /// Algorithm 7 is reached, and the one whose known password is the owner's —
    /// `print_protection.pdf` — is revision 6, where §7.6.4.4.11's Algorithm 12 replaces this path
    /// entirely. A file that needs it is one this corpus does not hold.
    #[test]
    fn an_owner_entry_unwraps_to_the_padded_user_password() {
        // Algorithm 3 steps (e) to (h): what a writer stores in `/O`, and what nothing in this
        // crate ever computes.
        let owner_entry = |owner: &str, user: &str, revision: i64, length: usize| -> Vec<u8> {
            // (a) and (b), then (c) "(Security handlers of revision 3 or greater) Do the
            // following 50 times". Unlike §7.6.4.3.2 step (h) this one re-hashes the *whole*
            // previous digest rather than its first n bytes; the difference is the standard's.
            let mut key =
                md5::Md5::digest(pad_password(owner).expect("an ASCII password")).to_vec();
            if revision >= 3 {
                for _ in 0..50 {
                    key = md5::Md5::digest(&key).to_vec();
                }
            }
            key.truncate(length); // (d)

            let mut sealed = pad_password(user).expect("an ASCII password"); // (e)
            rc4_apply(&key, &mut sealed).expect("a key length RC4 accepts"); // (f)
            if revision >= 3 {
                // (g) "Do the following 19 times … the single-byte value of the iteration
                // counter (from 1 to 19)".
                for counter in 1..=19u8 {
                    rc4_apply(&xor_each(&key, counter), &mut sealed)
                        .expect("a key length RC4 accepts");
                }
            }
            sealed.to_vec() // (h)
        };

        // Revision 2 takes neither conditional step, and its key is five bytes whatever
        // `/Length` says; revisions 3 and 4 take both.
        for (revision, length) in [(2_i64, 5_usize), (3, 16), (4, 16)] {
            let sealed = owner_entry("the owner", "the user", revision, length);
            let input = AuthenticateLegacy {
                password: "the owner",
                revision,
                length,
                owner_entry: &sealed,
                // Algorithm 7 stops at step (b) here; step (c)'s authentication of what it
                // recovered is `user_key_matches`, which has its own documents to check against.
                user_entry: &[],
                flags: 0,
                id_first: &[],
                encrypt_metadata: true,
            };

            let padded_owner = pad_password("the owner").expect("an ASCII password");
            assert_eq!(
                unwrap_owner_entry(&padded_owner, &input),
                Some(pad_password("the user").expect("an ASCII password")),
                "revision {revision}: step (c) purports to recover the user password"
            );

            // And the whole point of the entry: another owner password recovers something else.
            let wrong = pad_password("not the owner").expect("an ASCII password");
            assert_ne!(
                unwrap_owner_entry(&wrong, &input),
                Some(pad_password("the user").expect("an ASCII password")),
                "revision {revision}: a wrong owner password must not unwrap `/O`"
            );
        }
    }
}
