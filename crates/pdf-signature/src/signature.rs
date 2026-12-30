//! ISO 32000-2 §12.8's digital signatures, as far as a program without a trust store can go.
//!
//! # A signature asks three questions and they need three different things
//!
//! §12.8.1 divides the subject for us, in one sentence per part:
//!
//! > To verify the signature, an appropriate signature handler is required. … The signer's
//! > certificate shall be determined and verified by the signature handler to match with any of
//! > the validation parameters and other conditions. If the verification fails, the signature
//! > shall be considered invalid. The digest shall be recomputed and compared with the one stored
//! > in the document. Differences between the two indicates that modifications have been made
//! > since the document was signed and thus the signature shall be considered invalid.
//!
//! 1. **Has the document changed since it was signed?** A digest over §12.8.1's `/ByteRange`,
//!    compared with the digest the signature value records. No certificate, no trust decision and
//!    no network — the file and a hash function. [`Signature::integrity`] **answers this**.
//! 2. **Does the signature verify under the signer's public key?** That needs the key out of an
//!    X.509 certificate ([`crate::x509`]) and the arithmetic of whichever family Table 260 names:
//!    RSA — under both of RFC 8017's paddings, [`crate::pkcs1`] and [`crate::pss`] — DSA
//!    ([`crate::dsa`]), ECDSA ([`crate::ecdsa`]), or the `EdDSA` row ISO/TS 32002 section 5.1.2 adds
//!    to that table ([`crate::eddsa`]). [`Signature::authenticity`] **answers this** for all four.
//!    What is left inside it is a *curve* rather than a family: three of ISO/TS 32002 Table 3's
//!    six and one of ISO/TS 32002 Table 4's two are named by their own identifier and computed by
//!    nothing,
//!    for the reason ADR 0532 records.
//! 3. **Is the signer trusted, and had the certificate been revoked?** [`Signature::trust`]
//!    **answers this under anchors a host supplies**: RFC 5280 section 6.1's certification path
//!    to one of them ([`crate::trust`]), with revocation read from the CRLs and OCSP responses the
//!    document itself carries ([`crate::revocation`]) and no network request for either. Where no
//!    host names an anchor — every host's default — the answer is
//!    [`crate::trust::Trust::NoAnchorSupplied`], and it is reported as that.
//!
//! ADR 0215 separated the three and answered the first; ADR 0229 answered the second for RSA, ADR
//! 0314 for DSA, ADR 0322 for the RSA family's other padding and ADR 0532 for the two
//! elliptic-curve families; ADR 1039 made the third question's anchors a host's input and ADR
//! 1067 its revocation material the document's own. The separation is the point of all of them:
//! questions 1 and 2 need no trust store, so neither waits on the infrastructure question 3 does.
//!
//! # What each answer proves, which is not the same thing
//!
//! **A matching digest proves less than a mismatching one.** The recorded digest sits *beside* the
//! signature: whoever changes the document can change it to match, and what they cannot do is make
//! the signature over it verify. So a difference proves the bytes moved after signing — §12.8.1
//! says exactly that — while agreement alone proves only that nothing changed carelessly.
//!
//! **A verified signature proves the signature and the certificate belong together, and the
//! certificate arrived in the same file.** §12.8.3.3.1 requires the signer's certificate to be in
//! the signature value, so verifying against it is a self-consistency check — a real one, and the
//! thing a forger who edits the document cannot produce, but not a statement that the signer is
//! anybody. No answer in this module is called `Valid`: the one type in this tree that carries
//! the word is [`crate::verdict::Valid`], which has no public constructor and cannot be made
//! without a certification path reaching an anchor a host supplied (ADR 1076).
//!
//! # What is here
//!
//! [`Signature`] is Table 255. [`Permissions`] is §12.8.6's `/Perms` with §12.8.2.2's `/P`
//! level, which is what a document says may be changed without invalidating its author's
//! signature.
//!
//! [`Signature::coverage`] is the check that needs no cryptography *and* no signature value.
//! §12.8.1 says what a byte range digest covers:
//!
//! > This range should be the entire PDF file, including the signature dictionary but excluding
//! > the signature value itself (the Contents entry).
//!
//! A `/ByteRange` that stops short of the end of the file therefore names bytes **nobody signed**
//! — an incremental update appended after signing — and saying so costs one comparison against
//! the file's length. It is not a validity verdict and this module never calls it one: a
//! signature whose range covers everything may still be forged, and one that does not may be a
//! perfectly honest later revision.
//!
//! [`Signature::integrity`] is the digest, over [`crate::cms`]'s reading of §12.8.3.3's signature
//! value; [`Signature::authenticity`] is the verification, over [`crate::x509`]'s reading of the
//! certificate that value carries. [`Signature::pades_departures`] is §12.8.3.4's structural
//! requirements on a `PAdES` signature, which are checkable without cryptography and which no
//! corpus document exercises. [`signing_certificate_bindings`] is §12.8.3.4.5 (a)'s *first*
//! sentence — the signer's certificate against the hash the signer signed over it — which needs
//! RFC 5035 and a hash function and no trust store at all, and which [`Signature::authenticity`]
//! therefore asks before it answers that step's second sentence.

#[path = "signature/security_store.rs"]
mod collateral;
mod legal_information;
pub(crate) mod signer;
mod store_losses;

pub use collateral::{
    MAX_STORE_BYTES, MAX_STORE_ENTRIES, MAX_STORE_REFERENCES, SecurityStore, StoreEntry,
    StoreRefusal, Vri, VriSubject, security_store, security_store_entries, vri_key,
};
pub use legal_information::{Legal, legal};
pub use signer::SignerName;
pub use store_losses::StoreLosses;

use std::borrow::Cow;

use crate::cms::{self, CmsError, Digest, SignatureAlgorithm, SignedData};
use crate::der;
use crate::dsa::{self, DsaError};
use crate::ecdsa::{self, EcdsaError};
use crate::eddsa::{self, EdDsaError};
use crate::ess::{self, EssError};
use crate::pkcs1::{self, Pkcs1Error};
use crate::pss;
use crate::trust::{self, Trust, TrustAnchors};
use crate::x509::{self, Instant, X509Error};
use pdf_syntax::{Dictionary, Document, FileBytes, Lexer, Location, Object, ObjectId, Token};

/// Most signatures read from one document.
///
/// §12.8.1 permits "\[o]ne or more approval signatures" and any number of timestamps, so the
/// bound is on a file built to make a reader work rather than on any real workflow.
const MAX_SIGNATURES: usize = 1024;

/// Most bytes the signatures read from one document hold between them.
///
/// Each of a dictionary's strings may be an object of its own that every other one names too, so
/// [`MAX_SIGNATURES`] alone would let a file ask for a thousand times its size. The first
/// signature is read whatever it holds, and [`signature_walk_was_cut`] says where one was left.
const MAX_SIGNATURE_OCTETS: usize = 1 << 28;

/// How deep §12.7.4.1's `/Kids` hierarchy is walked for signature fields.
///
/// A guard on the call stack; [`signature_walk_was_cut`] says where a form is deeper.
const MAX_FIELD_DEPTH: usize = 32;

/// How much of a signed range is resident while it is digested, in bytes.
///
/// A window rather than the range (ADR 0812): the range of a signed document is the document,
/// and a digest is fed a piece at a time whatever the piece. Sixty-four kibibytes is the size
/// `pdf_syntax` reads a cross-reference section through, and it was measured rather than
/// assumed — `the_window_a_signed_range_is_digested_through_is_priced`, an ignored test below,
/// prints the cost of the whole file's range through four windows against the range held
/// whole, and ADR 0812 records what it printed.
const SIGNED_WINDOW: usize = 64 * 1024;

std::thread_local! {
    /// [`signed_octets_read_here`]'s count.
    static SIGNED_OCTETS_READ: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// How many octets of signed ranges the calling thread has read since it began: each octet is read
/// to be digested, so this counts the work a signature costs the thread it is asked on.
///
/// For a test that holds that work to the thread it belongs on (ADR 10232): a count does not move
/// with a machine's load, as a time does.
#[must_use]
pub fn signed_octets_read_here() -> u64 {
    SIGNED_OCTETS_READ.get()
}

/// Counts `length` more octets for [`signed_octets_read_here`].
fn count_the_read(length: usize) {
    let length = u64::try_from(length).unwrap_or(u64::MAX);
    SIGNED_OCTETS_READ.set(SIGNED_OCTETS_READ.get().saturating_add(length));
}

/// Most `(offset, length)` pairs a `/ByteRange` may state before it stops describing a file.
///
/// §12.8.1 describes two — everything before the signature value and everything after it — and
/// says "\[m]ultiple discontiguous byte ranges shall be used to describe a digest that does not
/// include the signature value" without bounding them. A file stating more than this is refused
/// whole rather than read to the bound, so a truncated range never reaches the arithmetic:
/// [`Signature::coverage`] answers [`Coverage::Malformed`] and a person is told.
const MAX_BYTE_RANGE_PAIRS: usize = 64;

/// Most keys named as stating an indirect value, before the list stops being a report.
///
/// Table 255 has eighteen entries and §12.8.1 permits private ones beside them, so a dictionary
/// naming more than this is a file built to make a reader allocate rather than one a person will
/// read a list of.
const MAX_INDIRECT_VALUES: usize = 64;

/// Most certificates read out of one `/Cert` entry.
///
/// A certification path of more than sixty-four certificates is not one; this bounds an
/// allocation whose size would otherwise come out of the file.
const MAX_CHAIN: usize = 64;

/// One signature dictionary. Table 255.
#[derive(Clone, PartialEq, Eq)]
pub struct Signature {
    /// `/Type`: `Sig`, or `DocTimeStamp` for §12.8.5's document timestamp.
    ///
    /// Table 255 makes the entry optional for a signature and required for a timestamp, and
    /// gives the default as `Sig` — so a dictionary stating nothing is a signature.
    pub timestamp: bool,
    /// `/Filter`, "\[t]he name of the preferred signature handler to use when validating this
    /// signature".
    pub handler: Option<String>,
    /// `/SubFilter`, the encoding of the signature value — `adbe.pkcs7.detached`,
    /// `ETSI.CAdES.detached`, `ETSI.RFC3161`.
    ///
    /// Read because it decides which of §12.8.3's profiles applies, and because two of its
    /// values tighten `/ByteRange` from a *should* into a *shall*: with `ETSI.CAdES.detached` or
    /// `ETSI.RFC3161` it "shall cover the entire PDF file". [`Signature::must_cover_whole_file`]
    /// is that distinction, and it adds a document timestamp whatever its sub-filter.
    pub sub_filter: Option<String>,
    /// `/ByteRange`, "an array of pairs of integers (starting byte offset, length in bytes)".
    pub byte_range: Vec<(u64, u64)>,
    /// `/Contents`, "\[t]he signature value" — the bytes as the file wrote them.
    ///
    /// §7.6.2's fourth exception keeps these out of the encryption, so they are the producer's
    /// own octets even in an encrypted document; `pdf_syntax::Document` already honours that.
    /// [`Signature::integrity`] is what reads them, through [`crate::cms`].
    pub contents: Vec<u8>,
    /// Whether the dictionary states a `/Cert`.
    ///
    /// Table 255 makes it "(Required when `SubFilter` is adbe.x509.rsa\_sha1)" and §12.8.3.4.2
    /// makes it forbidden for a `PAdES` signature — "\[t]he signature dictionary shall not contain a
    /// Cert entry" — so its *presence* is a fact in its own right, separate from what it holds:
    /// a `/Cert` stating an empty array breaks §12.8.3.4.2 and yields no certificate.
    pub certificate_chain: bool,
    /// `/Cert`'s certificates, in the order the entry states them.
    ///
    /// Table 255: "\[a]n array of byte strings that shall represent the X.509 certificate chain
    /// used when signing and verifying signatures that use public-key cryptography, or a byte
    /// string if the chain has only one entry." The first is the signer's — the table says so:
    /// "\[t]he signing certificate shall appear first in the array". This is the only place a
    /// §12.8.3.2 signature's key can come from, because a PKCS #1 value carries no certificate.
    pub chain: Vec<Vec<u8>>,
    /// `/Name`, "\[t]he name of the person or authority signing the document".
    pub name: Option<String>,
    /// `/M`, the time of signing, as the §7.9.4 date string the file wrote.
    ///
    /// The file's own bytes rather than a parse, with [`Self::signed_at_date`] beside it: 2.0% of
    /// the corpus's date strings do not conform to §7.9.4, and a reader that kept only the parse
    /// would show nothing at all for those where the producer's intent is plainly legible.
    pub signed_at: Option<String>,
    /// `/Location`, `/Reason` and `/ContactInfo` — the three text strings a signer states about
    /// *why*, kept in the clause's own order.
    pub location: Option<String>,
    /// The reason for signing.
    pub reason: Option<String>,
    /// How to reach the signer.
    pub contact: Option<String>,
    /// `/Changes`: "an array of three integers … the number of pages altered, the number of
    /// fields altered, and the number of fields filled in".
    pub changes: Option<[i64; 3]>,
    /// Whether `/Reference` names a signature reference dictionary with a `DocMDP` transform.
    ///
    /// §12.8.1 makes this what a *certification* signature is: its dictionary "shall contain a
    /// signature reference dictionary … that has a `DocMDP` transform method".
    pub certification: bool,
    /// `/V`, Table 255's version of the signature dictionary format — and the one sentence of
    /// that entry addressed to whoever *validates* rather than to whoever signs (§12.8.1).
    ///
    /// > The value is 1 if the Reference dictionary shall be considered critical to the
    /// > validation of the signature.
    ///
    /// So a file writing `/V 1` is saying that the transform methods in its `/Reference` array
    /// are part of what makes the signature good, and a validator that ignores them has not
    /// finished. This program does not evaluate a transform method at all — §12.8.2.2.2's
    /// comparison of two revisions is what that would take, and the ledger records it as not
    /// done — so the entry is read in order to be *said*, by [`Self::reference_is_critical`],
    /// rather than to change an answer. Table 255 gives the default as 0.
    ///
    /// Kept as the file's own integer rather than as a `bool`, because the entry is a version
    /// number: 0 and 1 are the two the standard gives meanings to and a third value is a claim
    /// about a format edition nobody here has read.
    pub format_version: Option<i64>,
    /// The keys of this dictionary whose values the file wrote as indirect references.
    ///
    /// §12.8.1 forbids every one of them wherever a byte range digest is present:
    ///
    /// > When a byte range digest is present, all values in the signature dictionary shall be
    /// > direct objects.
    ///
    /// **The condition is the clause's and is applied by whoever reports, not here**: this list
    /// is a fact about the dictionary, and `/ByteRange` being non-empty is what makes a non-empty
    /// list a departure. The rule is worth reading rather than assuming — an indirect `/ByteRange`
    /// or `/Contents` is an object a later incremental update can redefine while the bytes the
    /// digest was taken over do not move, which is the same hole [`Excluded`] closes from the
    /// other side.
    ///
    /// Sorted, so that a report naming them reads the same twice, and bounded by
    /// `MAX_INDIRECT_VALUES` because the count would otherwise come out of the file.
    pub indirect_values: Vec<String>,
    /// What each of `/Reference`'s signature reference dictionaries states as its
    /// `/DigestMethod`, in the order the array states them.
    ///
    /// Table 256: "\[a] name identifying the algorithm that shall be used when computing the
    /// digest if not specified in the certificate." So the entry parameterises §12.8.2's
    /// modification analysis rather than the byte range digest [`Self::integrity`] takes - which
    /// is why reading it changes no answer this program gives today and is still worth doing:
    /// §12.8.2.2.2's comparison of two revisions is not implemented, and a file that names a
    /// digest for a comparison nobody makes has said something a reader should be told rather
    /// than something a reader may drop.
    ///
    /// **The entry is Optional and deprecated in PDF 2.0, which is an erratum's doing rather than
    /// the printed table's**: the cell in `doc/md/` opens "(Required)" and Errata Collection 3's
    /// issue #117 strikes that word out. §12.8.1's ledger row carries the reading.
    pub reference_digests: Vec<ReferenceDigest>,
}

/// What one signature reference dictionary's Table 256 `/DigestMethod` states.
///
/// Three answers rather than an `Option<Digest>`, because a name outside the entry's value list
/// and no name at all are different facts about a file and only one of them is a departure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReferenceDigest {
    /// One of the six names Table 256 admits, as the function this program computes.
    Stated(Digest),
    /// A name the entry's own value list does not admit, carried so a report can say which.
    NotInTheTable(String),
    /// No `/DigestMethod` at all, which Errata Collection 3's issue #117 makes conforming.
    Absent,
}

/// What a signature's `/ByteRange` covers, measured against the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coverage {
    /// The range starts at the beginning of the file and runs to its end, with one gap — which
    /// is where `/Contents` sits, and which §12.8.1 requires to be excluded.
    WholeFile,
    /// The range stops short: this many bytes at the end of the file are outside it.
    ///
    /// An incremental update applied after signing, in the ordinary case (§7.5.6), which
    /// §12.8.1's NOTE 1 describes as the mechanism that keeps a signature meaningful. Whether
    /// those bytes are a permitted change is §12.8.2.2's question and needs the digest.
    Unsigned {
        /// How many bytes at the end of the file the range does not include.
        tail: u64,
    },
    /// The range is not two ascending pairs covering a prefix and a suffix — so what it names
    /// cannot be compared with the file at all.
    Malformed,
}

/// What a signature's `/ByteRange` leaves **out** of the file.
///
/// **[`Coverage`] cannot answer this, and the difference between the two is the classic
/// forgery.** Coverage is arithmetic over the pairs: they start at zero, they ascend, they reach
/// the file's end. What no arithmetic over the pairs can see is *what sits in the region between
/// two of them* — the one place in a signed document where bytes lie that no digest was taken
/// over. §12.8.1 says what belongs there:
///
/// > This range should be the entire PDF file, including the signature dictionary but excluding
/// > the signature value itself (the Contents entry).
///
/// and Table 255's `/ByteRange` entry states the same thing as a `shall`:
///
/// > Multiple discontiguous byte ranges shall be used to describe a digest that does not include
/// > the signature value (the Contents entry) itself.
///
/// So the excluded region is the signature value and nothing besides it. A range that excludes
/// more — a second region, or a first one wider than the string — hides bytes a reader parses
/// and a digest never saw, while every other answer this module gives stays green: the pairs
/// still tile the file, the recomputed digest still matches, and the signature still verifies
/// under the signer's key. That is why every variant but the first is a refusal by name rather
/// than a warning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Excluded {
    /// One region, and it is `/Contents` written as §12.8.3.3.1 requires: the digits with both
    /// of their delimiters.
    ///
    /// > For byte range signatures, Contents shall be a hexadecimal string with "&lt;" and "&gt;"
    /// > delimiters. It shall fit precisely in the space between the ranges specified by
    /// > ByteRange .
    TheSignatureValue,
    /// One region, and it holds the value's digits with a delimiter left inside the signed range.
    ///
    /// **Nothing is hidden and §12.8.3.3.1 is still not met**, which is why this is its own
    /// answer rather than either of its neighbours. The region carries the octets of `/Contents`
    /// and nothing else, so there is no room in it for the unsigned content
    /// [`Self::NotTheSignatureValue`] exists to catch; what fails is the sentence above — the
    /// string does not "fit precisely in the space between the ranges", because one or both of
    /// its delimiters are outside that space and under the digest. `signed_verified.pdf` is the
    /// shape, and a producer that signs its own delimiters has made them unmovable rather than
    /// unchecked, which is why the distinction is reported and not ranked.
    TheDigitsOfTheSignatureValue,
    /// One region, and what it holds is not this signature's value as the file wrote it.
    NotTheSignatureValue {
        /// Where the region starts in the file.
        at: u64,
        /// How many bytes of it there are.
        length: u64,
    },
    /// The pairs leave out more than one region, so something besides the value is unsigned.
    MoreThanOneRegion {
        /// How many regions the pairs leave out.
        regions: usize,
    },
    /// The pairs leave nothing out, so the signature value is inside the digest it records.
    Nothing,
    /// The `/ByteRange` does not describe this file, which is [`Coverage::Malformed`]'s condition.
    RangeNotInThisFile,
    /// The `/ByteRange` names bytes of this file and the file on disk would not give them.
    RangeNotReadable,
}

/// Where the bytes a signature signed stop, measured against §12.8.1's rule for a signed range.
///
/// The clause names both ends of the range in one sentence and [`Coverage`] answers the first
/// half — a range that does not start at zero has not signed the header. This is the second
/// half, and it is what gives [`Coverage::Unsigned`] a meaning: a tail is §12.8.1's NOTE 1's
/// ordinary incremental update only if what precedes it is a *whole* revision. A range that
/// stops in the middle of one has signed a prefix of a revision whose remainder the reader goes
/// on to parse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignedEnd {
    /// The last signed byte ends an `%%EOF` comment, or the EOL marker permitted after one, and
    /// the marker terminates an update: the range ends the file, or a cross-reference section of
    /// the file's chain lies between the signature value and the marker.
    AtAnEndOfFileMarker,
    /// It ends somewhere else, which includes bytes reading `%%EOF` that terminate no update of
    /// the file — inside a string, say (review 2387 Y31).
    Elsewhere,
    /// The `/ByteRange` names bytes this file does not have.
    RangeNotInThisFile,
    /// The file on disk would not give the bytes the range names.
    RangeNotReadable,
}

/// The answer to the first of a signature's three questions: **has the document changed?**
///
/// §12.8.1 states the check and what a difference means:
///
/// > The digest shall be recomputed and compared with the one stored in the document. Differences
/// > between the two indicates that modifications have been made since the document was signed and
/// > thus the signature shall be considered invalid.
///
/// Nothing in this enum is a verdict on the *signature*. [`Self::Changed`] is the one variant that
/// settles anything on its own — the bytes moved — and even [`Self::Unchanged`] leaves questions 2
/// and 3 open, which is why no variant is called `Valid`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Integrity {
    /// The bytes `/ByteRange` names still hash to the digest the signature value records.
    Unchanged {
        /// The algorithm the signature named, and this one recomputed with.
        digest: Digest,
    },
    /// They do not, so the document was modified after it was signed.
    ///
    /// Where the value encapsulates the document's digest (`adbe.pkcs7.sha1`, a document
    /// timestamp's `TSTInfo`) and its signer states signed attributes, the recorded digest is the
    /// one the `message-digest` attribute commits to, so an encapsulated digest that attribute no
    /// longer matches is this answer too: the digest the value now carries was written after the
    /// signature over the attributes was made.
    Changed {
        /// The algorithm the signature named, and this one recomputed with.
        digest: Digest,
    },
    /// The signature value records no digest in the clear, so answering needs the signer's key.
    ///
    /// Two shapes reach this, and in both the signature is over the document's own bytes
    /// ([`Signed::TheDocumentsBytes`]). §12.8.3.2's `adbe.x509.rsa_sha1` is "a DER-encoded PKCS #1
    /// binary data object" — the digest is inside the RSA signature and comes out only with the
    /// public key. And a detached CMS `SignerInfo` with no signed attributes signs the content
    /// directly, which RFC 5652 permits and one corpus document does, so there is no
    /// `message-digest` attribute to compare against.
    UnderTheSignersKey,
    /// The value records no digest of the document and its signature is not over the document's
    /// bytes, so nothing anybody signed says what the document was.
    ///
    /// Two shapes reach this. A `SignerInfo` with no signed attributes under a `/SubFilter` that
    /// does not make the encapsulated content the document's digest signs that content and
    /// nothing else — §12.8.3.3.1 forbids the shape outright for `adbe.pkcs7.detached`: "No data
    /// shall be encapsulated in the CMS `SignedData` field." And a `SignerInfo` whose signed
    /// attributes hold no `message-digest`, which RFC 5652 section 11.2 says "MUST be present
    /// when there are any signed attributes present".
    NoDigestOfTheDocument,
    /// The signature records a digest made with an algorithm this program does not implement.
    ///
    /// All ten those two tables name between them — the base standard's six and ISO/TS 32001
    /// section 5.1.4's four — are implemented, so this is a signature using something neither
    /// document lists, reported rather than guessed at: hashing with the wrong function produces a
    /// mismatch that reads as a modified document.
    UnknownDigest,
    /// The `/ByteRange` does not name bytes of this file, so there is nothing to hash.
    RangeNotInThisFile,
    /// The `/ByteRange` names bytes of this file and the file on disk would not give them.
    ///
    /// The reader's refusal, by name rather than as a mismatch (ADR 0812): the pairs were inside
    /// the file's stated length and a window came back short, because the file shrank under the
    /// reader or a read failed. `pdf_syntax::FileBytes::read_failure` on the document's bytes
    /// says which. Distinct from [`Self::RangeNotInThisFile`], which is a fact about the range,
    /// and from [`Self::Changed`], which this must never be mistaken for: a digest over fewer
    /// bytes than the range names would differ from the recorded one and read as a modified
    /// document.
    RangeNotReadable,
    /// The dictionary states no `/Contents`, which Table 255 makes required.
    NoSignatureValue,
    /// The signature value could not be read as §12.8.3.3's CMS object.
    Unreadable(CmsError),
}

/// Why the bytes `/ByteRange` names could not be read off the file.
///
/// Two facts, kept apart because they are about two different things: the first is about the
/// range and the second about the disk. Both reach a person through
/// [`Integrity::RangeNotInThisFile`] and [`Integrity::RangeNotReadable`], and their
/// [`Authenticity`] twins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeProblem {
    /// A pair names bytes outside the file: the condition [`Coverage::Malformed`] reports.
    NotInThisFile,
    /// A pair is inside the file and the file on disk gave fewer bytes than it names.
    NotReadable,
}

impl From<RangeProblem> for Authenticity {
    fn from(problem: RangeProblem) -> Self {
        match problem {
            RangeProblem::NotInThisFile => Self::RangeNotInThisFile,
            RangeProblem::NotReadable => Self::RangeNotReadable,
        }
    }
}

/// What a signature's bytes were computed over — which decides what verifying one *proves*.
///
/// RFC 5652 section 5.4 makes this a two-way fork and §12.8.3 adds a third case, and the three do not
/// bind the document equally. This is the difference between a signature that answers question 1
/// on its own and one that answers it only through the digest question 1 compares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signed {
    /// The signer's signed attributes, re-encoded as RFC 5652 section 5.4's `SET OF`.
    ///
    /// One of those attributes is `message-digest`, which is the digest
    /// [`Signature::integrity`] compares — so a verified signature puts the *recorded digest*
    /// under the signer's key, and the document follows only if that digest also matches. The two
    /// answers together are what settles anything; either alone does not.
    SignedAttributes,
    /// The encapsulated content, where the signer states no signed attributes and the CMS object
    /// carries one.
    ///
    /// What that proves depends on what the content is. For `adbe.pkcs7.sha1` it *is* the
    /// document's digest — §12.8.3.3.1: "\[t]he SHA-1 digest of the document's byte range shall
    /// be encapsulated in the CMS `SignedData` field" — and for a document timestamp its `TSTInfo`
    /// states the digest, so a verified signature puts that digest under the signer's key and
    /// [`Signature::integrity`] compares it with the document. Under any other `/SubFilter` the
    /// content is not the document's and nothing compares it with the document, so a verified
    /// signature says only that the signer signed those bytes, and
    /// [`Integrity::NoDigestOfTheDocument`] says the document is under no digest at all.
    EncapsulatedContent,
    /// The bytes `/ByteRange` names, directly.
    ///
    /// RFC 5652 signs the content itself when there are no signed attributes, and for a detached
    /// signature that content is the document. **This is the case where question 2 answers
    /// question 1 as well**: nothing sits between the signer's key and the file's bytes, so a
    /// signature that verifies proves the bytes did not move and one that does not proves nothing
    /// about which of the two changed. §12.8.3.2's `adbe.x509.rsa_sha1` reaches it too, by a
    /// different route: its `/Contents` is the PKCS #1 signature over the byte range with no CMS
    /// structure at all.
    TheDocumentsBytes,
}

impl Signed {
    /// Whether verifying a signature over this settles [`Signature::integrity`] as well.
    #[must_use]
    pub fn binds_the_document(self) -> bool {
        matches!(self, Self::TheDocumentsBytes)
    }
}

/// The answer to the second of a signature's three questions: **does it verify under the key in
/// the certificate the file carries?**
///
/// §12.8.3.3.1 states both the requirement and, exactly, what this can be worth:
///
/// > At minimum the CMS object shall include the signer's X.509 signing certificate. This
/// > certificate shall be used to verify the signature value in Contents .
///
/// **That certificate came out of the same file as the signature.** So [`Self::Verified`] says
/// the signature was made by whoever holds the private key matching a certificate the file
/// itself supplied — self-consistency, and a real fact: it is what a forger who edits the
/// document cannot produce. What it is *not* is a statement that the signer is anybody. That is
/// question 3, answered by [`Signature::trust`] only under anchors a host supplies.
///
/// No variant is called `Valid`, for the same reason no variant of [`Integrity`] is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Authenticity {
    /// The signature verifies under the key in the signer's certificate.
    Verified {
        /// The digest algorithm the signature named, and this one recomputed with.
        digest: Digest,
        /// Which of Table 260's algorithm families did the verifying.
        family: Family,
        /// The key's width in bits, which is the number Table 260 puts a ceiling on.
        key_bits: usize,
        /// What the signature was computed over, which decides what this proves.
        over: Signed,
    },
    /// It does not.
    ///
    /// Decisive in one direction only, and the direction is the opposite of [`Integrity`]'s: a
    /// signature that fails to verify says the value, the key or the signed bytes are not the
    /// three that were put together at signing time, and does not say which.
    NotUnderThatKey {
        /// The digest algorithm the signature named.
        digest: Digest,
        /// Which of Table 260's algorithm families was tried.
        family: Family,
        /// The key's width in bits.
        key_bits: usize,
        /// What the signature was computed over.
        over: Signed,
    },
    /// No certificate in the file matches the signer the signature names.
    ///
    /// §12.8.3.3.1's "at minimum" requirement unmet, or met by a certificate for a different
    /// signer. The count is carried because "none at all" and "three, none of them the signer's"
    /// are different statements about a file.
    NoSignerCertificate {
        /// How many certificates the file offered.
        certificates: usize,
    },
    /// The signer's certificate would not parse.
    CertificateUnreadable(X509Error),
    /// The certificate's public key is one this program does not act on, by the identifier it
    /// states.
    ///
    /// Every algorithm ISO/TS 32002 Tables 3 and 4 and Table 260 name is computed, so what arrives
    /// here is an identifier outside them — carried out to a person by its number, because that is
    /// the claim a reader can check. A key `adbe.x509.rsa_sha1` may not carry at all arrives here
    /// too, and that one is Table 260's "No".
    KeyNotVerifiable {
        /// The algorithm's object identifier as dotted decimal, or its octets in hexadecimal
        /// where the encoding is not a well-formed identifier.
        algorithm: String,
    },
    /// The key is `id-ecPublicKey` on a curve this program does not compute on.
    ///
    /// Separate from [`Self::KeyNotVerifiable`] because the identifier that matters is a *second*
    /// one: every certificate in this case states `1.2.840.10045.2.1` and they differ in their
    /// `namedCurve`, so reporting the key algorithm would tell a reader nothing.
    /// Every curve ISO/TS 32002 Table 3 names is computed, so a curve that reaches here is the file
    /// leaving what the Technical Specification admits, and section 5.1.3's last sentence permits
    /// exactly this treatment: "PDF processors may ignore or handle in an implementation-dependent
    /// manner PDF documents which are signed with elliptic curves not listed in Table 3 or Table
    /// 4."
    CurveNotVerifiable {
        /// The curve's object identifier as dotted decimal, with its ISO/TS 32002 Table 3 name
        /// where it has
        /// one, or a sentence where the certificate states no `namedCurve` at all — which ISO/TS
        /// 32002 section 5.1.3 forbids: "The implicitCurve and specifiedCurve options shall not be
        /// used."
        curve: String,
    },
    /// The signature algorithm is none this program verifies, named the same way.
    AlgorithmNotVerifiable {
        /// The algorithm's object identifier as dotted decimal.
        algorithm: String,
    },
    /// The signature states `id-RSASSA-PSS` with parameters this program cannot verify under.
    ///
    /// RFC 8017 Appendix A.2.3 parameterises the scheme inside the `AlgorithmIdentifier` —
    /// `RSASSA-PSS-params`, with a hash, a mask generation function, a salt length and a trailer
    /// field — and [`crate::pss::parameters`] refuses what it cannot act on rather than
    /// defaulting on the file's behalf: a mask generation function other than MGF1, a hash the
    /// scheme does not admit, a trailer field other than 1, or an encoding that is not the
    /// structure at all. A hash this program simply does not *compute* is
    /// [`Self::UnknownDigest`] instead, because that is what that variant says.
    PssParametersNotVerifiable {
        /// What the parameters state, with any object identifier as dotted decimal.
        statement: String,
    },
    /// The signature's algorithm and the signer's key are from two different families.
    ///
    /// A file stating a DSA signature over an RSA key, or the other way round, has not written
    /// something this program should guess at: the two identifiers are both the producer's own
    /// claims about the same signature and they contradict each other. Both are carried, because
    /// which of the pair is wrong is not something a reader here can know.
    KeyDoesNotMatchAlgorithm {
        /// The `SignerInfo`'s `signatureAlgorithm`, as dotted decimal.
        algorithm: String,
        /// The certificate's `subjectPublicKeyInfo` algorithm, as dotted decimal.
        key: String,
    },
    /// The key or the signature is outside [`crate::pkcs1`]'s budgets, or is not shaped like RSA.
    ///
    /// Both RSA paddings report through this variant, because the budgets are the shared
    /// primitive's: [`crate::pss::verify`] refuses with the same [`Pkcs1Error`]s
    /// [`crate::pkcs1::verify`] does.
    Refused(Pkcs1Error),
    /// The same for [`crate::dsa`]'s.
    RefusedDsa(DsaError),
    /// The same for [`crate::ecdsa`]'s: an encoding or a range this module would not act on.
    RefusedEcdsa(EcdsaError),
    /// The same for [`crate::eddsa`]'s.
    RefusedEdDsa(EdDsaError),
    /// The signature states a digest algorithm this program does not compute.
    ///
    /// All six that ISO 32000-2's Table 260 and Table 256 name are implemented, and so are the four
    /// ISO/TS 32001 section 5.1.4 adds to Table 260 — SHA3-256, SHA3-384, SHA3-512 and SHAKE256
    /// (ADR 0390). This is
    /// therefore an identifier outside both documents, and it is carried so that *which* one a file
    /// used is a question a person can answer.
    ///
    /// **No signature in the corpus reaches here.** `digestAlgorithm` is a `SignerInfo`'s third
    /// member, and reading it by shape would find the issuer's `SEQUENCE` instead, which `cms`'s
    /// `the_signers_own_sequence_is_not_mistaken_for_its_digest_algorithm` pins (ADR 0215).
    /// `examples/signature_algorithm_census` shows every one of the corpus's ten signature values
    /// verifying, and none reaching this variant.
    UnknownDigest {
        /// The digest algorithm's object identifier as dotted decimal.
        algorithm: String,
    },
    /// The dictionary states no `/Contents`.
    NoSignatureValue,
    /// The `/ByteRange` does not name bytes of this file, so there was nothing to hash.
    RangeNotInThisFile,
    /// The `/ByteRange` names bytes of this file and the file on disk would not give them.
    ///
    /// See [`Integrity::RangeNotReadable`], which is the same refusal for the same reason.
    RangeNotReadable,
    /// The signer signed a statement naming the certificate it used, and it is not this one.
    ///
    /// §12.8.3.4.5 (a): "\[a] signature handler shall compare the hash value of the signer's
    /// certificate, with the hash value given in the signing-certificate attribute or the
    /// signing-certificate-v2 attribute. If the hashes do not match, then the signature is
    /// considered invalid." RFC 5035 section 5.4.1 puts the same rule on any CMS object carrying
    /// the attribute — "\[i]f the hash of the certificate does not match the certificate used to
    /// verify the signature, the signature MUST be considered invalid" — which is why this is
    /// reached for every CMS `/SubFilter` and not only `ETSI.CAdES.detached`.
    ///
    /// **Decisive, and it is the one answer here that a signature value verifying does not
    /// override.** The `SignerInfo`'s `sid` — what picks the certificate out of the object — is
    /// not covered by the signature (RFC 5035 section 5.4.1.1), so a substituted certificate is
    /// exactly what this attribute exists to catch and the signature value alone cannot.
    SigningCertificateMismatch {
        /// Which of RFC 5035's two attributes stated the hash.
        version: ess::Version,
        /// The function it was stated under.
        digest: Digest,
    },
    /// The signer states such an attribute and this program could not make that comparison.
    ///
    /// A refusal rather than a verdict, and never a pass: the comparison is the only thing binding
    /// the verifying key to what the signer meant to sign with, so skipping it and answering
    /// [`Self::Verified`] would be this program reporting a check it did not make.
    SigningCertificateUnverifiable {
        /// Which of the two attributes could not be acted on.
        version: ess::Version,
        /// What stopped it.
        statement: String,
    },
    /// The signer's signed attributes are not DER encoded, so what they signed is not in the file.
    ///
    /// §12.8.3.3 requires that "\[t]he CMS object shall conform to Internet RFC 5652", and RFC 5652
    /// section 5.3 places one encoding requirement inside a structure it otherwise writes in BER:
    /// "SignedAttributes MUST be DER encoded, even if the rest of the structure is BER encoded."
    /// Section 5.4 is what makes that a verifier's problem rather than a producer's tidiness -
    /// the signature is over "the message digest of the complete DER encoding of the SignedAttrs
    /// value", so where an attribute inside the set departs from any of the distinguished encoding
    /// rules the octets the file holds are not the octets the signer digested.
    ///
    /// **A refusal rather than a verdict, and that is the whole point of the variant.** Digesting
    /// the file's bytes anyway would answer [`Self::NotUnderThatKey`] - *this signature does not
    /// verify* - where the truth is that this program could not construct what the signature was
    /// made over. [`crate::der::is_canonical`] is the question, and it is asked of the
    /// set's *contents*: the `signedAttrs [0] IMPLICIT` header's own length octets are the one
    /// thing section 5.4 replaces - "\[t]he IMPLICIT \[0] tag in the signedAttrs is not used for the
    /// DER encoding, rather an EXPLICIT SET OF tag is used" - so a producer that wrote the wrapper
    /// in the indefinite form has departed from section 5.3 without changing a byte any verifier
    /// digests, and this program can still complete the check.
    ///
    /// **The rule is carried rather than the word "not DER".** ITU-T X.690 clause 10 is nine rules
    /// and they are not equally grave: a length octet spent where none was needed changes every
    /// octet after it, and a `SET OF` out of order changes none of the bytes but changes where they
    /// are. A reader told only that an encoding is not canonical cannot tell those apart, and the
    /// person who has to decide what to do about the file is the one who needs to.
    SignedAttributesNotDer {
        /// Which of ITU-T X.690's distinguished encoding rules the region departs from.
        rule: der::NotCanonical,
    },
    /// The signature value could not be read as §12.8.3.3's CMS object.
    Unreadable(CmsError),
}

/// Which algorithm family a signature was checked with — and, inside a family, which construction.
///
/// Table 260 names three families and ISO/TS 32002 section 5.1.2 adds a fourth row to that table,
/// so there are four here rather than three. RSA has two arms because the table's "RSA Algorithm
/// Support" row states key sizes and no padding, and the sentence a person reads should say which
/// construction did the verifying; ECDSA carries its curve for the same reason, since ISO/TS 32002
/// ISO/TS 32002 Table 3 is a list of curves rather than of key sizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// "RSA Algorithm Support", as RFC 8017's RSASSA-PKCS1-v1_5.
    Rsa,
    /// The same family under RFC 8017's other padding, RSASSA-PSS ([`crate::pss`]), with the hash
    /// its mask generation function MGF1 ran under (RFC 4055 section 3.1's `maskGenAlgorithm`),
    /// which ETSI TS 119 312 Table 4 names its rows by.
    RsaPss {
        /// MGF1's hash.
        mask: Digest,
    },
    /// "DSA Algorithm Support", as FIPS 186-4 section 4.7.
    Dsa,
    /// "ECDSA Algorithm Support", on the curve ISO/TS 32002 Table 3 names ([`crate::ecdsa`]).
    Ecdsa(ecdsa::Curve),
    /// The "`EdDSA` algorithm support" row ISO/TS 32002 section 5.1.2 adds ([`crate::eddsa`]), on
    /// the curve ISO/TS 32002 Table 4 names.
    EdDsa(eddsa::Curve),
}

impl Family {
    /// The family's name, for a sentence a person reads.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Rsa => "RSA (PKCS #1 v1.5)",
            Self::RsaPss { .. } => "RSA (RSASSA-PSS)",
            Self::Dsa => "DSA",
            Self::Ecdsa(ecdsa::Curve::P256) => "ECDSA (P-256)",
            Self::Ecdsa(ecdsa::Curve::P384) => "ECDSA (P-384)",
            Self::Ecdsa(ecdsa::Curve::P521) => "ECDSA (P-521)",
            Self::Ecdsa(ecdsa::Curve::BrainpoolP256r1) => "ECDSA (brainpoolP256r1)",
            Self::Ecdsa(ecdsa::Curve::BrainpoolP384r1) => "ECDSA (brainpoolP384r1)",
            Self::Ecdsa(ecdsa::Curve::BrainpoolP512r1) => "ECDSA (brainpoolP512r1)",
            Self::EdDsa(eddsa::Curve::Ed25519) => "EdDSA (Ed25519)",
            Self::EdDsa(eddsa::Curve::Ed448) => "EdDSA (Ed448)",
        }
    }
}

/// A requirement §12.8.3.4 places on a `PAdES` signature that a file does not meet.
///
/// Every one of these is checkable with no cryptography at all, which is why they are here: a
/// *structural* rule is arithmetic over what the file says, while §12.8.3.4.5's *validation* steps
/// need a digest at least and a trust store for three of the four. A departure is not a verdict —
/// it is a file breaking a `shall`, said out loud, which is what this project does with those.
///
/// The line is where the work is, not where the clause number is: §12.8.3.4.3 (f) is here because
/// the attribute's *presence* is a fact about the file, and the hash inside it is
/// [`signing_certificate_bindings`] because comparing it means hashing a certificate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadesDeparture {
    /// §12.8.3.4.2: "the value of Contents shall be a DER-encoded CMS `SignedData` binary data
    /// object containing the signature".
    ///
    /// **A report and not a refusal, and the difference is RFC 5652 section 2's.** That section
    /// permits BER throughout a CMS object — "each content type permits single pass processing
    /// using indefinite-length Basic Encoding Rules (BER) encoding" — and real producers write it,
    /// so [`crate::der`] reads BER and this tree goes on reading these files (ADR 0215). What this
    /// subclause adds for one `/SubFilter` is stricter than the RFC, and a `shall` a file breaks is
    /// said out loud rather than acted on: the object was read, the signature was checked, and the
    /// producer did not write what the clause asks. The rule is carried because nine of them exist
    /// and they are not equally grave.
    ValueNotDerEncoded(der::NotCanonical),
    /// §12.8.3.4.2: "The `ByteRange` shall cover the entire PDF file, including the signature
    /// dictionary but excluding the Contents entry."
    RangeDoesNotCoverTheFile,
    /// §12.8.3.4.2: "The signature dictionary shall not contain a Cert entry."
    CertEntryPresent,
    /// §12.8.3.4.2: "Either the time of signing may be indicated by the value of the M entry in
    /// the signature dictionary or the signing-time attribute may be used, but not both."
    BothSigningTimesStated,
    /// §12.8.3.4.3 (a): "content-type: shall be present and shall always have the value
    /// \"id-data\"." — the *presence* half: the signed attributes state no content-type.
    ///
    /// RFC 5652 section 11.1 is why it is the signed set that is searched: "\[t]he content-type
    /// attribute MUST be a signed attribute or an authenticated attribute".
    NoContentTypeAttribute,
    /// §12.8.3.4.3 (a)'s *value* half: the content-type attribute is present and does not state
    /// `id-data` as its one value, or the `eContentType` it describes is not `id-data`.
    ContentTypeIsNotData,
    /// §12.8.3.4.3 (d): "exactly one single `SignerInfo` attribute shall be present."
    NotExactlyOneSigner,
    /// §12.8.3.4.3 (e): "message-digest: shall be present and shall be used as defined in CMS
    /// ( Internet RFC 5652 )."
    NoMessageDigest,
    /// §12.8.3.4.3 (f): "signing-certificate or signing-certificate-v2: shall be used as a signed
    /// attribute … The details of the signing certificate attribute are defined in Internet RFC
    /// 5035 ."
    ///
    /// The `shall` this states is ISO 32000-2's own and needs nothing beyond it: *one of the two,
    /// among the signed attributes.* What clause 5.2.2 of ETSI EN 319 122-1 adds about how each is
    /// built is a document this tree does not hold, and is not what is checked here. What RFC 5035
    /// contributes — and it is held — is the pair of object identifiers, and its own rule that
    /// neither may be an unsigned attribute (sections 5.4.1, 5.4.2), which is why an unsigned one
    /// does not satisfy this.
    NoSigningCertificateAttribute,
    /// §12.8.3.4.3 (h): "signer-location … may be present. In such a case, the Location entry in
    /// the signature dictionary shall not be present."
    ///
    /// The `shall` is ISO 32000-2's own and needs nothing else; what comes from elsewhere is the
    /// attribute's *number*, and [`cms::ID_AA_ETS_SIGNER_LOCATION`] says which document that is and
    /// what it costs. Only the signed attributes are searched, because RFC 5126 section 5.11.2
    /// makes that the only place the attribute may be: "\[t]he signer-location attribute shall be a
    /// signed attribute."
    SignerLocationAndLocationEntry,
    /// §12.8.3.4.3 (i): "these attributes shall not be used: counter-signature, content-reference,
    /// content-identifier, and content-hints."
    ///
    /// The PDF sets the last word across a line break, after `content-` and before `hints`, and
    /// writes it nowhere else, so no spelling of it inside a line witnesses the hyphen. It is
    /// read as `content-hints` because the three attributes before it in the same list are
    /// hyphenated compounds: a choice, not a reading the PDF settles.
    ///
    /// One variant per attribute, because they are four separate facts about a file. The
    /// identifiers come from two documents this tree holds: RFC 5652 assigns `counter-signature`
    /// its own, and RFC 5035's Appendix A module assigns the other three — `id-aa-contentReference`,
    /// `id-aa-contentIdentifier` and `id-aa-contentHint`.
    ///
    /// The clause forbids each "attribute", without saying signed or unsigned, so both sets are
    /// searched. RFC 5652 section 5.3 makes `counter-signature` an unsigned attribute and RFC 5035
    /// section 2.7 makes `content-identifier` a signed one, so a rule that looked in one set only
    /// would be a rule that could not see half of its own subject.
    CounterSignature,
    /// §12.8.3.4.3 (i)'s second forbidden attribute — RFC 5035's `id-aa-contentReference`.
    ContentReference,
    /// Its third — RFC 5035's `id-aa-contentIdentifier`.
    ContentIdentifier,
    /// Its fourth, which the clause breaks across a line after `content-` (`content-hints`
    /// above) — RFC 5035's `id-aa-contentHint`.
    ContentHints,
    /// §12.8.3.4.3 (b), through ETSI EN 319 122-1 clause 5.3: the `signature-time-stamp` attribute
    /// is among the *signed* attributes.
    ///
    /// (b) states no shape of its own — it says a timestamp "should be present as a unsigned
    /// attribute" and then that the rules of clause 5.3 in ETSI EN 319 122-1 shall apply — so the
    /// `shall` comes from that clause's semantics, which makes the attribute an unsigned one. The
    /// requirement is not a formality: RFC 3161 Appendix A and clause 5.3 both put the token's
    /// imprint over the `SignerInfo`'s `signature` field, which does not exist until the signature
    /// does, so an attribute inside the signature could not hold a token about it.
    SignatureTimestampIsSigned,
    /// The same clause's syntax: the attribute's `SET OF AttributeValue` does not hold exactly one
    /// component.
    SignatureTimestampNotOneValue,
    /// The same clause again: the token's `messageImprint` is not the digest of the `SignerInfo`'s
    /// `signature` field.
    ///
    /// Two documents state this rule and they agree — RFC 3161 Appendix A, which
    /// [`crate::timestamp::SignatureTimestamp::covers_the_signature`] cites, and clause 5.3, which
    /// adds that the hash is over the field's value with the tag and length left off. It is what
    /// makes the attribute checkable with no certificate at all.
    SignatureTimestampNotOverTheSignature,
    /// §12.8.3.4.3 (h), through ETSI EN 319 122-1 clause 5.2.5: the `signer-location` attribute is
    /// among the *unsigned* attributes.
    ///
    /// (h) says "signer-location, as defined in clause 5.2.5 in ETSI EN 319 122-1", and that
    /// clause's first semantics sentence makes it a signed attribute — which RFC 5126 section
    /// 5.11.2 says in the same words, so this rule has two readings and they agree.
    SignerLocationIsUnsigned,
    /// The same clause's syntax: the attribute's `SET OF AttributeValue` does not hold exactly one
    /// component.
    SignerLocationNotOneValue,
    /// The same clause again: none of the three fields of `SignerLocation` is present.
    ///
    /// The ASN.1 makes all three optional and the clause then requires at least one of
    /// `countryName`, `localityName` and `postalAddress` — so an empty `SignerLocation` is an
    /// address that names no place, which is the one thing the attribute exists to state.
    SignerLocationEmpty,
    /// §12.8.3.4.3 (c), through ETSI EN 319 122-1 clause 5.2.8: the `content-time-stamp` attribute
    /// is among the *unsigned* attributes.
    ///
    /// (c) says the attribute "shall be used in the same way as defined in clause 5.2.8 in ETSI
    /// EN 319 122-1", and that clause's first semantics sentence makes it a signed attribute —
    /// which is the difference between the two timestamps the subclause admits: a content
    /// timestamp is made *before* signing and is therefore inside the signature, and a signature
    /// timestamp is made after and is therefore outside it.
    ContentTimestampIsUnsigned,
    /// The same clause's syntax: the attribute's `SET OF AttributeValue` does not hold exactly one
    /// component.
    ContentTimestampNotOneValue,
    /// The same clause again: the token's `messageImprint` is not the digest of the bytes this
    /// signature is detached from.
    ///
    /// Clause 5.2.8 gives the imprint two subjects and the signature's own shape decides which:
    /// the encapsulated content where the signature is attached, and the external data where it is
    /// detached — over the raw octets in both cases. A `PAdES` signature is detached by
    /// §12.8.3.4.2's own definition, and §12.8.3.4.2 also says what its external data is: the
    /// `/ByteRange`, which "shall cover the entire PDF file". So the counterpart is a digest this
    /// program already computes for question 1.
    ContentTimestampNotOverTheSignedBytes,
    /// The content timestamp is not a token this program will read, so the rule above was not
    /// applied.
    ///
    /// Said rather than passed over, because a rule that goes quiet on input it cannot parse
    /// reports a conforming file and a broken one the same way.
    ContentTimestampUnreadable,
    /// §12.8.3.4.3 (j), through ETSI EN 319 122-1 clause 5.2.6.1: the `signer-attributes-v2`
    /// attribute is among the *unsigned* attributes.
    ///
    /// (j) says the attribute "shall follow the definition given in clause 5.2.6.1 of ETSI
    /// EN 319 122-1", and that clause's first semantics sentence makes it a signed attribute. It
    /// carries the signer's claimed or certified roles, so an unsigned one would be a role nobody
    /// signed for.
    SignerAttributesIsUnsigned,
    /// The same clause's syntax: the attribute's `SET OF AttributeValue` does not hold exactly one
    /// component.
    SignerAttributesNotOneValue,
    /// The same clause again: the attribute states no attributes at all.
    ///
    /// Clause 5.2.6.1 forbids an empty one outright, and separately requires each of the two
    /// certified members — the attribute certificates and the signed assertions — to hold at least
    /// one entry where it is present. All three cases are this variant, because all three are one
    /// fact about a file: it wrote the attribute and put nothing in it.
    SignerAttributesEmpty,
    /// §12.8.3.4.4's own rule about the two profiles: "If a commitment-type-indication attribute
    /// is present, a Reason entry shall not be used".
    ///
    /// The clause states this in its own words for both `PAdES-E-BES` and `PAdES-E-EPES`, so it
    /// needs no other document; what ETSI EN 319 122-1 clause 5.2.3 contributes is the attribute's
    /// number. The clause's NOTE 2 says why the pair is forbidden rather than merged: the
    /// attribute carries an object identifier and the entry carries language-dependent text, so a
    /// file stating both has said two things that cannot be checked against each other.
    CommitmentTypeAndReason,
    /// ETSI EN 319 122-2 Table 1: the signature states both of §12.8.3.4.3 (f)'s attributes.
    ///
    /// The table gives each of the two a presence of *0 or 1* and the service they provide — the
    /// protection of the signing certificate — a cardinality of *1*, so one of the two is what a
    /// signature of either profile carries. RFC 5035 section 5.4 does not forbid the pair and says
    /// what to do with it — "\[i]f both attributes exist in a single message, they are
    /// independently evaluated" — which is why this is a departure said out loud rather than a
    /// refusal, and why [`signing_certificate_bindings`] still evaluates both.
    BothSigningCertificateAttributes,
    /// ETSI EN 319 122-2 Table 1: an attribute the table admits at most once is stated more than
    /// once.
    AttributeStatedMoreThanOnce(ProfileAttribute),
    /// ETSI EN 319 122-2 Table 1's requirement (c): a `signature-policy-store` with no
    /// `signature-policy-identifier` beside it carrying the policy document's digest.
    ///
    /// The requirement admits the store only alongside an identifier whose `sigPolicyHash` holds
    /// that digest, and forbids it otherwise. A zero-hash `sigPolicyHash` is the identifier saying
    /// the digest is not known — ETSI EN 319 122-1 clause 5.2.9.1 defines the convention and
    /// requires a validator to read it that way — so a store beside one of those is a store beside
    /// no digest, and is this departure too.
    PolicyStoreWithoutPolicyDigest,
    /// ETSI EN 319 122-1 clause 5.2.9.1: the `signature-policy-identifier` is the
    /// `signaturePolicyImplied` alternative, which that clause forbids outright.
    ///
    /// The `CHOICE` has two alternatives and the ASN.1 comments one of them out in place; the
    /// clause then says in prose that it shall not be used. `SignaturePolicyImplied ::= NULL`, so
    /// the alternative is visible as a `NULL` where the other is a `SEQUENCE`.
    SignaturePolicyImplied,
    /// The same clause's semantics, and §12.8.3.4.4's own sentence for the `PAdES-E-EPES` profile:
    /// the `signature-policy-identifier` is among the *unsigned* attributes.
    ///
    /// §12.8.3.4.4 says "a signature-policy-identifier shall be present as a signed attribute",
    /// which is the rule; clause 5.2.9.1's first semantics sentence is the same rule stated by the
    /// document §12.8.3.4.4 points at.
    SignaturePolicyIdentifierIsUnsigned,
    /// ETSI EN 319 122-2 Table 1's requirement (a): the `signing-certificate-v2` attribute states
    /// SHA-1.
    ///
    /// The table's requirement (a) reserves SHA-1 for the first spelling of the attribute and (b)
    /// gives every other algorithm to the second, so the two are a partition rather than a
    /// preference. RFC 5035 section 5.4 is why the first half needs no check of its own:
    /// `SigningCertificate` "forces the use of the SHA-1 hash algorithm", so it cannot state
    /// anything else.
    SigningCertificateV2StatesSha1,
}

/// One attribute ETSI EN 319 122-2 Table 1 admits at most once in §12.8.3.4.4's two profiles.
///
/// The table states a cardinality for every attribute of a `CAdES-E-BES` or `CAdES-E-EPES`
/// signature, and for all of these it is *0 or 1* — except `content-type` and `message-digest`,
/// whose cardinality is *1* and whose presence §12.8.3.4.3 (a) and (e) already require, reported
/// as [`PadesDeparture::NoContentTypeAttribute`] and [`PadesDeparture::NoMessageDigest`]. What
/// this enumeration is for is the other half of each: a file that states one of them twice has
/// broken the table whichever of §12.8.3.4.4's profiles it means to follow.
///
/// Three attributes the table also admits at most once are missing here, and deliberately:
/// `content-hints`, `content-reference` and `content-identifier` are forbidden outright by
/// §12.8.3.4.3 (i), which this standard states over the top of the table it points at, so a count
/// of them would be a second sentence about a file already reported once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ProfileAttribute {
    /// `content-type` — cardinality 1.
    ContentType,
    /// `message-digest` — cardinality 1.
    MessageDigest,
    /// `signing-time`.
    SigningTime,
    /// The ESS `signing-certificate` attribute.
    EssSigningCertificate,
    /// The ESS `signing-certificate-v2` attribute.
    EssSigningCertificateV2,
    /// `commitment-type-indication`.
    CommitmentTypeIndication,
    /// `mime-type`.
    MimeType,
    /// `signer-location`.
    SignerLocation,
    /// `signer-attributes-v2`.
    SignerAttributesV2,
    /// `signature-policy-identifier`.
    SignaturePolicyIdentifier,
    /// `signature-policy-store`.
    SignaturePolicyStore,
}

impl ProfileAttribute {
    /// The attribute's name, spelled as ETSI EN 319 122-2 Table 1's first column spells it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::ContentType => "content-type",
            Self::MessageDigest => "message-digest",
            Self::SigningTime => "signing-time",
            Self::EssSigningCertificate => "signing-certificate",
            Self::EssSigningCertificateV2 => "signing-certificate-v2",
            Self::CommitmentTypeIndication => "commitment-type-indication",
            Self::MimeType => "mime-type",
            Self::SignerLocation => "signer-location",
            Self::SignerAttributesV2 => "signer-attributes-v2",
            Self::SignaturePolicyIdentifier => "signature-policy-identifier",
            Self::SignaturePolicyStore => "signature-policy-store",
        }
    }

    /// The object identifier that names it, and the document that assigns the identifier.
    const fn oid(self) -> &'static [u8] {
        match self {
            Self::ContentType => cms::ID_CONTENT_TYPE,
            Self::MessageDigest => cms::ID_MESSAGE_DIGEST,
            Self::SigningTime => cms::ID_SIGNING_TIME,
            Self::EssSigningCertificate => cms::ID_AA_SIGNING_CERTIFICATE,
            Self::EssSigningCertificateV2 => cms::ID_AA_SIGNING_CERTIFICATE_V2,
            Self::CommitmentTypeIndication => cms::ID_AA_ETS_COMMITMENT_TYPE,
            Self::MimeType => cms::ID_AA_ETS_MIME_TYPE,
            Self::SignerLocation => cms::ID_AA_ETS_SIGNER_LOCATION,
            Self::SignerAttributesV2 => cms::ID_AA_ETS_SIGNER_ATTR_V2,
            Self::SignaturePolicyIdentifier => cms::ID_AA_ETS_SIG_POLICY_ID,
            Self::SignaturePolicyStore => cms::ID_AA_ETS_SIG_POLICY_STORE,
        }
    }

    /// Every one of them, which is the population the cardinality rule walks.
    const ALL: [Self; 11] = [
        Self::ContentType,
        Self::MessageDigest,
        Self::SigningTime,
        Self::EssSigningCertificate,
        Self::EssSigningCertificateV2,
        Self::CommitmentTypeIndication,
        Self::MimeType,
        Self::SignerLocation,
        Self::SignerAttributesV2,
        Self::SignaturePolicyIdentifier,
        Self::SignaturePolicyStore,
    ];
}

/// Which of §12.8.3.4.4's two profiles a `PAdES` signature presents itself as.
///
/// §12.8.3.4.4 names them and says what separates them: the signatures "may follow one of two
/// profiles denoted as PAdES-E-BES (Basic Electronic Signature) and PAdES-E-EPES (Explicit Policy
/// Electronic Signature)", defined "to be compatible with the corresponding profiles defined in
/// ETSI EN 319 122-2". That document's clause 4.3 states the difference in one sentence — the
/// explicit-policy profile is the basic one with a `signature-policy-identifier` attribute added —
/// and §12.8.3.4.4 states the same thing from the other side, requiring that attribute as a signed
/// attribute of the `PAdES-E-EPES` profile.
///
/// **This is what a file presents, not a verdict on it.** A signature carrying the attribute is
/// held to the explicit-policy profile's rules because that is what it has claimed; nothing here
/// reads the policy itself, which is a document outside the file and outside this program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PadesProfile {
    /// `PAdES-E-BES`: no `signature-policy-identifier` among the signed attributes.
    BasicElectronicSignature,
    /// `PAdES-E-EPES`: one is present.
    ExplicitPolicyElectronicSignature,
}

/// Everything but the signature value, which is thousands of bytes of certificate.
///
/// Written out rather than derived for one reason: `/Contents` is 33 680 bytes on the corpus's
/// largest, and a derived `Debug` puts every one of them into a test's output as a decimal
/// integer. Its *length* is the fact a reader of a log wants.
impl std::fmt::Debug for Signature {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Signature")
            .field("timestamp", &self.timestamp)
            .field("handler", &self.handler)
            .field("sub_filter", &self.sub_filter)
            .field("byte_range", &self.byte_range)
            .field("contents", &format_args!("{} bytes", self.contents.len()))
            .field("certificate_chain", &self.certificate_chain)
            .field(
                "chain",
                &format_args!("{} certificate(s)", self.chain.len()),
            )
            .field("name", &self.name)
            .field("signed_at", &self.signed_at)
            .field("location", &self.location)
            .field("reason", &self.reason)
            .field("contact", &self.contact)
            .field("changes", &self.changes)
            .field("certification", &self.certification)
            .field("format_version", &self.format_version)
            .field("indirect_values", &self.indirect_values)
            .field("reference_digests", &self.reference_digests)
            .finish()
    }
}

impl Signature {
    /// `/M` parsed as §7.9.4's date, where the producer wrote a conforming one.
    ///
    /// `None` for a signature with no `/M` **and** for one whose `/M` breaks the clause's own
    /// grammar — two different things a caller distinguishes by looking at [`Self::signed_at`].
    /// Table 255 is careful about what this entry is worth, and the caution belongs beside the
    /// value: the time is the *signer's* claim, taken from the signer's clock, and only §12.8.5's
    /// document timestamp puts an authority behind one.
    #[must_use]
    pub fn signed_at_date(&self) -> Option<pdf_syntax::Date> {
        pdf_syntax::Date::parse(self.signed_at.as_deref()?)
    }

    /// Whether the dictionary makes whole-file coverage a requirement rather than a
    /// recommendation.
    ///
    /// Table 255 says that for the sub-filters `ETSI.CAdES.detached` and `ETSI.RFC3161` "the
    /// `ByteRange` shall cover the entire PDF file". A document timestamp (`/Type /DocTimeStamp`)
    /// is held to it whatever its `/SubFilter`: Table 255's `Contents` entry says that "\[f]or
    /// document timestamp signatures ... the `ByteRange` shall specify the complete PDF file
    /// contents", and §12.8.5.2 that "\[t]he `ByteRange` key shall cover the entire PDF file",
    /// both keyed on the dictionary's kind, while `ETSI.RFC3161` is only what such a dictionary
    /// "should" state (ADR 3229). For every other dictionary §12.8.1's "should" stands.
    ///
    /// "The entire PDF file" is the revision the signature's update terminates, which is how
    /// §12.8.1 reads it once a file holds several: see [`Signature::pades_departures`].
    #[must_use]
    pub fn must_cover_whole_file(&self) -> bool {
        self.timestamp
            || matches!(
                self.sub_filter.as_deref(),
                Some("ETSI.CAdES.detached" | "ETSI.RFC3161")
            )
    }

    /// Whether `/Contents` is §12.8.3.2's PKCS #1 value, whose certificate `/Cert` states.
    ///
    /// The `/SubFilter` says so of a signature and never of a document timestamp: what a
    /// `/DocTimeStamp` holds is an RFC 3161 token by its `/Type` (Table 255), and the
    /// `/SubFilter` it states is a name anybody may have written. Verifying a token under the
    /// certificate `/Cert` names would vouch for one instant with another's key (ADR 9955).
    fn is_a_pkcs1_value(&self) -> bool {
        !self.timestamp && self.sub_filter.as_deref() == Some("adbe.x509.rsa_sha1")
    }

    /// Whether `/Contents` encapsulates the document's own digest, as §12.8.3.3.1's
    /// `adbe.pkcs7.sha1` does; never of a document timestamp, for [`Self::is_a_pkcs1_value`]'s
    /// reason.
    fn is_an_encapsulated_sha1(&self) -> bool {
        !self.timestamp && self.sub_filter.as_deref() == Some("adbe.pkcs7.sha1")
    }

    /// Whether the file marks its signature reference dictionary critical to validating this
    /// signature — Table 255's `/V 1`, and the entry's own condition (§12.8.1).
    ///
    /// > The value is 1 if the Reference dictionary shall be considered critical to the
    /// > validation of the signature.
    ///
    /// The condition is the entry's and nothing is added to it: `/V` absent is Table 255's
    /// default of 0, and any other value says nothing about criticality. What the answer is
    /// *for* is a sentence rather than a verdict — this program evaluates no transform method,
    /// so a `true` here names the part of the validation it does not do, on the file's own say-so.
    #[must_use]
    pub fn reference_is_critical(&self) -> bool {
        self.format_version == Some(1)
    }

    /// Whether the range covers "the entire PDF file" in the sense §12.8.1 gives it once a file
    /// holds more than one revision.
    ///
    /// > In case of multiple digital signatures this range shall be the sequence of bytes
    /// > starting from the "%PDF-" comment at the beginning of the PDF document to the end of the
    /// > "%%EOF" comment, possibly followed by an optional EOL marker, terminating the incremental
    /// > update that adds the digital signature dictionary to the document.
    ///
    /// So the range covers its file when it ends at the file's end ([`Coverage::WholeFile`]), and
    /// equally when it leaves a tail but stops at an end-of-file marker
    /// ([`SignedEnd::AtAnEndOfFileMarker`]): that tail is later revisions, which §12.8.4.3 itself
    /// prescribes for a DSS — "the DSS/VRI update shall be done later than the signature update".
    /// A range that stops anywhere else, or describes no range, does not (ADR 3230).
    ///
    /// This is the reading [`Signature::must_cover_whole_file`]'s `shall` is asked against; for
    /// the other sub-filters it answers the same question as a `should`.
    #[must_use]
    pub fn covers_its_revision(&self, file: &FileBytes) -> bool {
        match self.coverage(file.len() as u64) {
            Coverage::WholeFile => true,
            Coverage::Unsigned { .. } => self.signed_end(file) == SignedEnd::AtAnEndOfFileMarker,
            Coverage::Malformed => false,
        }
    }

    /// What this signature's range covers of a file `length` bytes long.
    ///
    /// The arithmetic is the whole of it: the first pair must start at zero, the pairs must
    /// ascend without overlapping, and the last must end at the file's end. Anything else is
    /// [`Coverage::Unsigned`] with the size of the tail, or [`Coverage::Malformed`].
    #[must_use]
    pub fn coverage(&self, length: u64) -> Coverage {
        let [(first_start, first_length), rest @ ..] = self.byte_range.as_slice() else {
            return Coverage::Malformed;
        };
        if *first_start != 0 {
            // §12.8.1: the range starts "from the \"%PDF-\" comment at the beginning of the PDF
            // document". A range that starts anywhere else has not signed the header.
            return Coverage::Malformed;
        }
        let mut end = first_start.saturating_add(*first_length);
        for (start, size) in rest {
            if *start < end {
                return Coverage::Malformed;
            }
            end = start.saturating_add(*size);
        }
        if end > length {
            return Coverage::Malformed;
        }
        if end == length {
            Coverage::WholeFile
        } else {
            Coverage::Unsigned {
                tail: length.saturating_sub(end),
            }
        }
    }

    /// What this signature's `/ByteRange` leaves out of `file`, read off the file itself.
    ///
    /// [`Excluded`] is where the argument for this check is; the mechanics are here. Table 255
    /// fixes how the signature value is written, and that is what makes the comparison exact
    /// rather than a guess: "\[w]hen `ByteRange` is present, the value shall be a hexadecimal
    /// string (see 7.3.4.3, "Hexadecimal strings")". §7.3.4.3's own two rules are applied to the
    /// region — its whitespace "shall be ignored", and a missing final digit "shall be assumed to
    /// be 0" — and the octets it decodes to are compared with `/Contents` as the parser read it.
    ///
    /// **The two angle brackets are read rather than assumed, because producers place them on
    /// both sides of the region.** `160F-2019.pdf` excludes `<`…`>` whole, which is what
    /// §12.8.3.3.1 requires; `signed_verified.pdf` excludes the digits alone and signs the
    /// delimiters, which hides nothing and still departs from that clause's "shall fit precisely".
    /// The two are separate answers — [`Excluded::TheSignatureValue`] and
    /// [`Excluded::TheDigitsOfTheSignatureValue`] — so that the security question and the
    /// conformance question are not made into one. §7.3.4.3's whitespace is admitted anywhere in
    /// the region, because whitespace carries no object wherever it sits; anything else fails.
    ///
    /// Streamed through `SIGNED_WINDOW`, for the reason `Self::each_signed_window` gives: the
    /// region's size comes out of the file, and a range written to be refused can name gigabytes
    /// of it.
    ///
    /// Nothing here is a verdict on the signature — the module comment says why none of these
    /// answers is — but it is the question [`Coverage::WholeFile`] leaves open, and a document
    /// this answers [`Excluded::NotTheSignatureValue`] about is one whose signed digest is worth
    /// less than it looks.
    #[must_use]
    pub fn excluded(&self, file: &FileBytes) -> Excluded {
        let length = u64::try_from(file.len()).unwrap_or(u64::MAX);
        if self.coverage(length) == Coverage::Malformed {
            return Excluded::RangeNotInThisFile;
        }
        let mut regions: Vec<(u64, u64)> = Vec::new();
        let mut end = 0_u64;
        for (index, &(start, size)) in self.byte_range.iter().enumerate() {
            if index > 0 && start > end {
                regions.push((end, start.saturating_sub(end)));
            }
            end = start.saturating_add(size);
        }
        match regions.as_slice() {
            [] => Excluded::Nothing,
            [(at, size)] => self.region_holds_the_value(file, *at, *size),
            _ => Excluded::MoreThanOneRegion {
                regions: regions.len(),
            },
        }
    }

    /// Whether the `size` bytes at `at` are the hexadecimal string holding `/Contents`.
    fn region_holds_the_value(&self, file: &FileBytes, at: u64, size: u64) -> Excluded {
        let (Ok(from), Ok(width)) = (usize::try_from(at), usize::try_from(size)) else {
            return Excluded::RangeNotInThisFile;
        };
        let Some(to) = from.checked_add(width).filter(|end| *end <= file.len()) else {
            return Excluded::RangeNotInThisFile;
        };
        let mut scan = HexScan::new(&self.contents);
        let mut position = from;
        while position < to {
            let stop = position.saturating_add(SIGNED_WINDOW).min(to);
            let bytes = file.read(position..stop);
            if bytes.len() != stop.saturating_sub(position) {
                return Excluded::RangeNotReadable;
            }
            scan.feed(&bytes);
            position = stop;
        }
        match scan.finish() {
            Some(true) => Excluded::TheSignatureValue,
            Some(false) => Excluded::TheDigitsOfTheSignatureValue,
            None => Excluded::NotTheSignatureValue { at, length: size },
        }
    }

    /// Whether `other` is this signature: the same value over the same bytes.
    ///
    /// §12.8.1 makes a signature its value and the range the value was computed over; the other
    /// entries of the dictionary are signed only in the revision that wrote them, and an update
    /// may write the dictionary again with others. Two ranges are the same where they cover the
    /// same bytes, however many pairs state them.
    #[must_use]
    pub fn is_the_same_signature_as(&self, other: &Self) -> bool {
        self.contents == other.contents
            && covered_by(&self.byte_range) == covered_by(&other.byte_range)
    }

    /// How many bytes of the file's own strings this holds.
    fn octets(&self) -> usize {
        let text = [
            &self.name,
            &self.signed_at,
            &self.location,
            &self.reason,
            &self.contact,
        ];
        text.into_iter()
            .flatten()
            .map(String::len)
            .chain(self.chain.iter().map(Vec::len))
            .fold(self.contents.len(), usize::saturating_add)
    }

    /// Where the bytes this signature signed stop, measured against §12.8.1.
    ///
    /// > In case of multiple digital signatures this range shall be the sequence of bytes starting
    /// > from the "%PDF-" comment at the beginning of the PDF document to the end of the "%%EOF"
    /// > comment, possibly followed by an optional EOL marker, terminating the incremental update
    /// > that adds the digital signature dictionary to the document.
    ///
    /// §7.5.5 is what makes the marker a dependable end — "\[t]he last line of the file shall
    /// contain only the end-of-file marker, %%EOF" — and the optional EOL the sentence permits is
    /// §7.2.3's: a CARRIAGE RETURN, a LINE FEED, or the pair. [`Excluded`] says what the *hole* in
    /// a range may hold; this says where the range may stop, and the two together are the whole of
    /// what §12.8.1 asks of a `/ByteRange` without a certificate in hand.
    ///
    /// **The marker's bytes are not enough** where the range leaves a tail: the same five bytes
    /// may sit inside a string of the signed update, so a range stopping short of the file's end
    /// is also asked whether an update of the file's chain ends there
    /// (`Signature::an_update_ends_before`, ADR 9038).
    #[must_use]
    pub fn signed_end(&self, file: &FileBytes) -> SignedEnd {
        /// §7.5.5's end-of-file marker.
        const MARKER: &[u8] = b"%%EOF";
        let Some(&(start, size)) = self.byte_range.last() else {
            return SignedEnd::RangeNotInThisFile;
        };
        let Ok(end) = usize::try_from(start.saturating_add(size)) else {
            return SignedEnd::RangeNotInThisFile;
        };
        if end > file.len() {
            return SignedEnd::RangeNotInThisFile;
        }
        let from = end.saturating_sub(MARKER.len().saturating_add(2));
        let tail = file.read(from..end);
        if tail.len() != end.saturating_sub(from) {
            return SignedEnd::RangeNotReadable;
        }
        let mut bytes: &[u8] = &tail;
        if bytes.ends_with(b"\r\n") {
            bytes = &bytes[..bytes.len().saturating_sub(2)];
        } else if bytes.ends_with(b"\n") || bytes.ends_with(b"\r") {
            bytes = &bytes[..bytes.len().saturating_sub(1)];
        }
        if !bytes.ends_with(MARKER) {
            return SignedEnd::Elsewhere;
        }
        if end == file.len() || self.an_update_ends_before(file, end) {
            SignedEnd::AtAnEndOfFileMarker
        } else {
            SignedEnd::Elsewhere
        }
    }

    /// Whether a cross-reference section of `file`'s chain begins after this signature's value
    /// and before `end`: the half of §12.8.1's "terminating the incremental update that adds the
    /// digital signature dictionary" that the marker's bytes cannot say (review 2387 Y31, ADR
    /// 9038).
    ///
    /// §7.5.6 has an update append "the changed and new objects", then "a cross-reference section"
    /// and "a trailer"; an update's marker therefore follows its section, and the section is one
    /// the chain from the file's last `startxref` through `/Prev` names. Bytes reading `%%EOF`
    /// with no such section between the value and them — inside a string, or anywhere else in the
    /// body of the signed update — terminate nothing. The value is where the last pair of
    /// `/ByteRange` begins; a range of one pair leaves none out, and any section before `end`
    /// answers. A chain this reader cannot walk names no section, so such a file's range is
    /// refused here rather than believed: the one who would gain from the walk failing is whoever
    /// wrote the unsigned bytes.
    fn an_update_ends_before(&self, file: &FileBytes, end: usize) -> bool {
        let after_value = self.byte_range.last().map_or(0, |&(start, _)| {
            usize::try_from(start).unwrap_or(usize::MAX)
        });
        pdf_syntax::xref::sections(file, pdf_syntax::Limits::default())
            .iter()
            .any(|section| section.offset >= after_value && section.offset < end)
    }

    /// Runs `feed` over every byte `/ByteRange` names, in the order the pairs state them, a
    /// window at a time.
    ///
    /// **Nothing here holds more of the file than one window** (ADR 0812). A signed document's
    /// range is every byte of it but the hole where `/Contents` sits, so a reader that took the
    /// ranges as slices of a whole file held the whole file — which on disk is `FileBytes::whole`
    /// and, for the six-gigabyte document ADR 0809 opened at the cost of its trailer, would have
    /// been the whole six gigabytes again. A digest is over every signed byte and cannot avoid
    /// reading them; what it can avoid is keeping them, and [`SIGNED_WINDOW`] is what it keeps.
    ///
    /// Refuses by name what the reader refuses: a pair outside the file is
    /// [`RangeProblem::NotInThisFile`], the condition [`Coverage::Malformed`] reports; and a window
    /// that came back short on disk is [`RangeProblem::NotReadable`] — the file ended early or a
    /// read failed, and `FileBytes::read_failure` says which.
    fn each_signed_window(
        &self,
        file: &FileBytes,
        feed: impl FnMut(&[u8]),
    ) -> Result<(), RangeProblem> {
        self.each_signed_window_of(file, SIGNED_WINDOW, feed)
    }

    /// [`Self::each_signed_window`] with the window stated, for the measurement that chose it.
    fn each_signed_window_of(
        &self,
        file: &FileBytes,
        window: usize,
        mut feed: impl FnMut(&[u8]),
    ) -> Result<(), RangeProblem> {
        let window = window.max(1);
        if self.byte_range.is_empty() {
            return Err(RangeProblem::NotInThisFile);
        }
        for &(start, length) in &self.byte_range {
            // A count past the address space is past this file's end, which the variant says.
            let start = usize::try_from(start).map_err(|_| RangeProblem::NotInThisFile)?;
            let length = usize::try_from(length).map_err(|_| RangeProblem::NotInThisFile)?;
            let end = start
                .checked_add(length)
                .ok_or(RangeProblem::NotInThisFile)?;
            if end > file.len() {
                return Err(RangeProblem::NotInThisFile);
            }
            let mut at = start;
            while at < end {
                let stop = at.saturating_add(window).min(end);
                let bytes = file.read(at..stop);
                // The pair was inside the file's stated length, so a short window is the disk's
                // doing rather than the range's: the file shrank, or a read failed.
                if bytes.len() != stop.saturating_sub(at) {
                    return Err(RangeProblem::NotReadable);
                }
                count_the_read(bytes.len());
                feed(&bytes);
                at = stop;
            }
        }
        Ok(())
    }

    /// The digests of the bytes `/ByteRange` names, one per algorithm asked for, in one pass.
    ///
    /// One pass rather than one per algorithm because §12.8.3.2's signature states no digest
    /// and [`Digest::TRIED_WHEN_UNSTATED`] has to be tried in turn: six reads of a signed
    /// document would be six times its length off the disk for one answer. Every hasher is fed
    /// every window, so the file is read once whatever is asked.
    ///
    /// # Errors
    ///
    /// [`RangeProblem`], as `Self::each_signed_window` refuses.
    pub fn signed_digests(
        &self,
        file: &FileBytes,
        algorithms: &[Digest],
    ) -> Result<Vec<Vec<u8>>, RangeProblem> {
        let mut hashers: Vec<cms::Hasher> =
            algorithms.iter().map(|digest| digest.hasher()).collect();
        self.each_signed_window(file, |window| {
            for hasher in &mut hashers {
                hasher.update(window);
            }
        })?;
        Ok(hashers.into_iter().map(cms::Hasher::finish).collect())
    }

    /// The bytes this signature was made over, resident: the file with `/ByteRange`'s hole in it.
    ///
    /// **The one route that still holds every signed byte at once, and it is for the one
    /// construction that needs the message itself rather than a digest of it**: RFC 8032's
    /// Ed25519 hashes `R ‖ A ‖ M` under SHA-512 inside the verification, and
    /// [`crate::eddsa::verify`] takes the message in parts. Every other arm of
    /// [`Self::authenticity`] and the whole of [`Self::integrity`] go through
    /// [`Self::signed_digests`] and hold one window. Borrowed where the file is in memory, and
    /// read range by range where it is on disk — into memory the process has to find room for,
    /// which is the refusal [`RangeProblem::NotReadable`] carries when it cannot.
    fn signed_bytes<'a>(&self, file: &'a FileBytes) -> Result<Vec<Cow<'a, [u8]>>, RangeProblem> {
        if self.byte_range.is_empty() {
            return Err(RangeProblem::NotInThisFile);
        }
        let mut pieces = Vec::with_capacity(self.byte_range.len());
        for &(start, length) in &self.byte_range {
            // A count past the address space is past this file's end, which the variant says.
            let start = usize::try_from(start).map_err(|_| RangeProblem::NotInThisFile)?;
            let length = usize::try_from(length).map_err(|_| RangeProblem::NotInThisFile)?;
            let end = start
                .checked_add(length)
                .ok_or(RangeProblem::NotInThisFile)?;
            if end > file.len() {
                return Err(RangeProblem::NotInThisFile);
            }
            let piece = file.read(start..end);
            if piece.len() != length {
                return Err(RangeProblem::NotReadable);
            }
            count_the_read(piece.len());
            pieces.push(piece);
        }
        Ok(pieces)
    }

    /// §12.8.3.3's signature value, read as RFC 5652's `SignedData`.
    ///
    /// # Errors
    ///
    /// A [`CmsError`] naming what the value is instead. §12.8.3.2's `adbe.x509.rsa_sha1` is a
    /// PKCS #1 object rather than a CMS one and produces [`CmsError::NotContentInfo`] here; use
    /// [`Self::integrity`], which reads `/SubFilter` first and says the useful thing.
    pub fn signed_data(&self) -> Result<SignedData<'_>, CmsError> {
        cms::signed_data(&self.contents)
    }

    /// **Is the signer anyone the reader has been told to believe?** — §12.8.1's third question.
    ///
    /// The certificate this returns a verdict about is the same one [`Self::authenticity`]
    /// verified under, found the same two ways RFC 5652 permits a `SignerInfo` to name one; the
    /// rest of what the CMS object carries becomes the pool a certification path is built from.
    /// [`crate::trust::validate`] is the algorithm and RFC 5280 section 6.1 is the algorithm's
    /// definition; this method is the clause's end of it.
    ///
    /// **`anchors` and `at` are the caller's, and that is deliberate.** RFC 5280 section 6.1.1
    /// makes both inputs — the trust anchors are input (d) and "the current date/time" is input
    /// (b) — and `CLAUDE.md` principle 3 puts a policy where a host can supply it rather than
    /// inside a crate no host can reach. So this method holds no certificate list, reads no file,
    /// opens no socket and asks no clock, and [`crate::trust::TrustAnchors::none`] — which is
    /// what a host that names no anchor passes, and every host's default — yields
    /// [`Trust::NoAnchorSupplied`]. ADR 1039.
    ///
    /// **`material` is §12.8.4's, and is the one input that does not come from outside.** RFC 5280
    /// section 6.1.3 (a)(3) — revocation — is answered from the CRLs and OCSP responses the
    /// *document* carries, which is what a document security store exists for; [`security_store`]
    /// is what reads them and [`crate::revocation`] what applies them. Nothing here opens a socket.
    ///
    /// **Nothing this returns means *valid*.** A [`crate::revocation::Revocation::Good`] says the
    /// material in this file does not revoke the certificate, and says nothing about whether the
    /// signer is anybody: that is the path's answer, and where no anchor was supplied it is
    /// [`Trust::NoAnchorSupplied`].
    ///
    /// **The signer's key is asked about as a document signer's** ([`trust::Purpose::DocumentSigning`]):
    /// a certificate whose RFC 5280 section 4.2.1.3 `keyUsage` asserts neither `digitalSignature`
    /// nor `nonRepudiation` has said its key is not for this, and the path is refused for it.
    #[must_use]
    pub fn trust(
        &self,
        anchors: &TrustAnchors<'_>,
        material: &crate::revocation::Material<'_>,
        at: Instant,
    ) -> Trust {
        self.trust_for(anchors, material, at, trust::Purpose::DocumentSigning)
    }

    /// [`Self::trust`] with the use this program has for the signer's key stated.
    ///
    /// The fourth input, and the last one RFC 5280 leaves to a caller: section 4.2.1.12's
    /// `extKeyUsage` is a statement about *use*, so only whoever has a use can process it.
    /// §12.8.5's document timestamp is the caller with one — RFC 3161 section 2.3 requires
    /// `id-kp-timeStamping` in a timestamp authority's certificate and requires it critical — and
    /// [`crate::trust::Purpose`] carries the argument.
    #[must_use]
    pub fn trust_for(
        &self,
        anchors: &TrustAnchors<'_>,
        material: &crate::revocation::Material<'_>,
        at: Instant,
        purpose: trust::Purpose,
    ) -> Trust {
        self.trust_under(
            anchors,
            material,
            at,
            purpose,
            &trust::PathInputs::default(),
        )
    }

    /// [`Self::trust_for`] under RFC 5280 section 6.1.1's further inputs, and with the issuance
    /// bounds [`trust::PathInputs::revocation_issuance`] and
    /// [`trust::PathInputs::target_revocation_issuance`] place on the revocation material.
    ///
    /// The caller with inputs of its own is ETSI TS 119 172-4 clause 4.2's validation, whose
    /// REQ-4.2-03 c) constrains the revocation material an EU qualified level rests on
    /// ([`crate::verdict::level`]).
    #[must_use]
    pub fn trust_under(
        &self,
        anchors: &TrustAnchors<'_>,
        material: &crate::revocation::Material<'_>,
        at: Instant,
        purpose: trust::Purpose,
        inputs: &trust::PathInputs,
    ) -> Trust {
        self.trust_beside(
            &StoredCertificates::none(),
            anchors,
            material,
            at,
            purpose,
            inputs,
        )
    }

    /// [`Self::trust_under`], with the certificates §12.8.4's document security store holds
    /// offered beside the signature's own.
    ///
    /// §12.8.4.2 puts them in either place — "certificates, CRLs and OCSP responses, when not
    /// already present in the signature, shall be stored in a document security store (DSS)" — so
    /// a certificate the path needs may be in the store alone, as the store's CRLs and OCSP
    /// responses already are in `material`. The one a listed end-entity signer's revocation is
    /// asked through is such a certificate (ADR 4160). `stored` is the store's `/Certs`, parsed
    /// once for the document ([`StoredCertificates`], ADR 6008).
    #[must_use]
    pub fn trust_beside(
        &self,
        stored: &StoredCertificates<'_>,
        anchors: &TrustAnchors<'_>,
        material: &crate::revocation::Material<'_>,
        at: Instant,
        purpose: trust::Purpose,
        inputs: &trust::PathInputs,
    ) -> Trust {
        self.validated_beside(stored, anchors, material, at, purpose, inputs)
            .0
    }

    /// Where each certificate on the signer's path whose status the material does not answer as
    /// good names more of it: RFC 5280 section 4.2.1.13's distribution points and section
    /// 4.2.2.1's OCSP responders, each responder with RFC 6960 Appendix A.1's GET composed
    /// ([`crate::revocation::wanted`], ADR 4199).
    ///
    /// [`Self::trust_beside`]'s path at `at`, under no further input: a location is a place a
    /// host may fetch from, and what it answers is verified when it is handed back as material,
    /// so nothing here depends on which clause's window a verdict will later apply. Empty where no
    /// path reached an anchor — a status nobody's verdict rests on is not worth a request.
    #[must_use]
    pub fn revocation_wanted(
        &self,
        stored: &StoredCertificates<'_>,
        anchors: &TrustAnchors<'_>,
        material: &crate::revocation::Material<'_>,
        at: Instant,
    ) -> Vec<crate::revocation::wanted::Wanted> {
        self.validated_beside(
            stored,
            anchors,
            material,
            at,
            trust::Purpose::Unstated,
            &trust::PathInputs::default(),
        )
        .1
    }

    /// [`Self::trust_beside`]'s verdict, and [`Self::revocation_wanted`]'s locations from the same
    /// path.
    fn validated_beside(
        &self,
        stored: &StoredCertificates<'_>,
        anchors: &TrustAnchors<'_>,
        material: &crate::revocation::Material<'_>,
        at: Instant,
        purpose: trust::Purpose,
        inputs: &trust::PathInputs,
    ) -> (Trust, Vec<crate::revocation::wanted::Wanted>) {
        if anchors.is_empty() {
            return (Trust::NoAnchorSupplied, Vec::new());
        }
        // **§12.8.3.2's value is not a CMS object and its chain is in the dictionary.** That clause
        // puts it there in as many words — "[t]he certificate chain of the signer shall be stored
        // in the Cert entry" — so a path for an `adbe.x509.rsa_sha1` signature is built from
        // `/Cert` and never from a `SignedData` the value does not contain. §12.8.3.4.2 forbids
        // the entry for a PAdES signature, which is why the two routes cannot be tried in turn:
        // the sub-filter decides which one a file meant.
        if self.is_a_pkcs1_value() {
            return self.chain_trust(stored, anchors, material, at, purpose, inputs);
        }
        let Ok(cms) = self.signed_data() else {
            return (Trust::NoPathToAnyAnchor { examined: 0 }, Vec::new());
        };
        cms_trust_beside(&cms, stored, anchors, material, at, purpose, inputs)
    }

    /// The signer's certificate as DER: `/Cert`'s first entry for §12.8.3.2's value, and for a CMS
    /// value the certificate its `SignerIdentifier` names — the certificate [`Self::trust`] builds
    /// a path from. `None` where neither is there to read.
    #[must_use]
    pub fn signer_certificate(&self) -> Option<Vec<u8>> {
        if self.is_a_pkcs1_value() {
            return self.chain.first().cloned();
        }
        let cms = self.signed_data().ok()?;
        signer_certificate(&cms).map(|value| value.encoding().to_vec())
    }

    /// Whether the signer's certificate was issued under the signer's own name and own key, so that
    /// it proves a key and no person: nobody else vouches for it (RFC 5280 section 3.2, "self-signed").
    ///
    /// `false` as well where the certificate is not there, cannot be read or states a signature this
    /// program does not compute: then nothing is known of who issued it.
    #[must_use]
    pub fn signer_vouches_for_itself(&self) -> bool {
        let Some(der) = self.signer_certificate() else {
            return false;
        };
        x509::parse(&der).is_ok_and(|certificate| {
            certificate.issuer == certificate.subject
                && crate::certificate_signature::verify(
                    certificate.tbs,
                    certificate.signature_algorithm,
                    certificate.signature_parameters,
                    certificate.signature,
                    certificate.public_key,
                )
                .is_ok_and(|holds| holds)
        })
    }

    /// Every certificate the signature carries, as DER: `/Cert`'s entries for §12.8.3.2's value,
    /// and the CMS object's `certificates` otherwise — the pool [`Self::trust`] builds paths over.
    #[must_use]
    pub fn carried_certificates(&self) -> Vec<Vec<u8>> {
        if self.is_a_pkcs1_value() {
            return self.chain.clone();
        }
        self.signed_data().map_or_default(|cms| {
            cms.certificates
                .iter()
                .map(|value| value.encoding().to_vec())
                .collect()
        })
    }

    /// §12.8.3.2's path: the target is `/Cert`'s first entry and the rest of the entry is the pool.
    ///
    /// §12.8.3.2: "The certificate chain of the signer shall be stored in the Cert entry", and
    /// [`Self::pkcs1_authenticity`] already takes the first of them as the signer's — so the two
    /// agree about which certificate the signature was verified under, which is the one thing a
    /// path from it has to be a path *from*.
    ///
    /// No revocation material comes out of the signature here, because there is no CMS object to
    /// carry §12.8.3.3.2's attribute; §12.8.4's store is the only supply, and it is the caller's.
    fn chain_trust(
        &self,
        stored: &StoredCertificates<'_>,
        anchors: &TrustAnchors<'_>,
        material: &crate::revocation::Material<'_>,
        at: Instant,
        purpose: trust::Purpose,
        inputs: &trust::PathInputs,
    ) -> (Trust, Vec<crate::revocation::wanted::Wanted>) {
        let Some(first) = self.chain.first() else {
            return (Trust::NoPathToAnyAnchor { examined: 0 }, Vec::new());
        };
        let Ok(target) = x509::parse(first) else {
            return (Trust::NoPathToAnyAnchor { examined: 0 }, Vec::new());
        };
        let carried = self
            .chain
            .iter()
            .skip(1)
            .filter_map(|entry| x509::parse(entry).ok());
        let others = with_stored(carried, stored, &target);
        let validation =
            trust::validate_constrained(&target, &others, anchors, material, at, purpose, inputs);
        (validation.trust, validation.wanted)
    }

    /// **Has this document changed since it was signed?**, over the bytes of `file`.
    ///
    /// The digest to compare against comes from one of three places, and which one is decided by
    /// the shape §12.8.3 gives each signature format rather than by trying them in turn:
    ///
    /// - a **document timestamp** (`ETSI.RFC3161`) commits to it in RFC 3161's `TSTInfo`, which
    ///   Table 255 states outright: "\[t]he value of the messageImprint field within the
    ///   `TimeStampToken` shall be a hash of the bytes of the document indicated by the `ByteRange`";
    /// - **`adbe.pkcs7.sha1`** encapsulates it — §12.8.3.3.1: "\[t]he SHA-1 digest of the
    ///   document's byte range shall be encapsulated in the CMS `SignedData` field with `ContentInfo`
    ///   of type Data";
    /// - every other CMS format is **detached**, and the digest is the signer's `message-digest`
    ///   signed attribute, which §12.8.3.4.3 (e) requires of a `PAdES` signature and RFC 5652
    ///   defines for all of them.
    ///
    /// **In the first two the digest is two links from the signature, and both are compared.**
    /// Where the signer states signed attributes, RFC 5652 section 5.4 puts the signature over
    /// *them*, and their `message-digest` is what binds the encapsulated content — RFC 5652 section
    /// 5.6: "the message digest value calculated by the recipient MUST be the same as the value of
    /// the messageDigest attribute". An encapsulated digest the attribute does not commit to was
    /// written after the signature, so it is no recorded digest at all.
    ///
    /// Read [`Integrity`] before reading a result: [`Integrity::Unchanged`] is not "valid".
    #[must_use]
    pub fn integrity(&self, file: &FileBytes) -> Integrity {
        // §12.8.3.2: "For signing PDF files using PKCS #1, the only value of SubFilter that should
        // be used is adbe.x509.rsa_sha1". Table 255 says such a `/Contents` "should be either a
        // DER-encoded PKCS #1 binary data object, a DER-encoded CMS binary data object or a
        // DER-encoded CMS SignedData binary data object" — and a PKCS #1 object is the signature
        // itself, with the digest inside it. There is nothing to compare without the public key,
        // and saying so is more use than "not a CMS object".
        if self.is_a_pkcs1_value() {
            return Integrity::UnderTheSignersKey;
        }
        if self.contents.is_empty() {
            return Integrity::NoSignatureValue;
        }
        let cms = match self.signed_data() {
            Ok(cms) => cms,
            Err(error) => return Integrity::Unreadable(error),
        };
        // **The `/SubFilter` decides which of two digests is the document's, and guessing from the
        // encoding would be a wrong answer rather than an unknown one.** For `adbe.pkcs7.sha1` the
        // encapsulated content *is* the document's digest and the `message-digest` attribute is a
        // digest of that — so a reader that fell back to the attribute when it could not read the
        // content would compare the wrong two values and report a modified document.
        let (digest, recorded) = if self.is_an_encapsulated_sha1() {
            // §12.8.3.3.1: "The SHA-1 digest of the document's byte range shall be encapsulated in
            // the CMS SignedData field with ContentInfo of type Data." The clause names the
            // algorithm, so `digestAlgorithm` — which describes the digest *of* that content — is
            // not consulted.
            let Some(encapsulated) = cms
                .encapsulated
                .filter(|_| cms.content_type == cms::ID_DATA)
            else {
                return Integrity::Unreadable(CmsError::MalformedSignedData);
            };
            if let Some(refusal) = content_binding(&cms, encapsulated, Digest::Sha1) {
                return refusal;
            }
            (Digest::Sha1, encapsulated)
        } else if let Some((digest, imprint)) = cms.timestamp_imprint() {
            // The same chain through RFC 3161's `TSTInfo`: the imprint is the document's digest,
            // and the token's `message-digest` is what puts the `TSTInfo` under its signature.
            if let Some(refusal) =
                content_binding(&cms, cms.encapsulated.unwrap_or_default(), digest)
            {
                return refusal;
            }
            (digest, imprint)
        } else if let Some(digest) = cms.message_digest {
            let Some(algorithm) = cms.digest else {
                return Integrity::UnknownDigest;
            };
            (algorithm, digest)
        } else if cms.signed_attributes.is_none() && cms.encapsulated.is_none() {
            // RFC 5652 section 5.4 signs the content directly when there are no signed attributes,
            // and for a detached value that content is the byte range — so nothing records the
            // document's digest in the clear, and the signature over the bytes is the answer.
            return Integrity::UnderTheSignersKey;
        } else {
            // Either the signer signed what the value encapsulates — and for every `/SubFilter`
            // but the two above that is not the document: §12.8.3.3.1's `adbe.pkcs7.detached`,
            // "\[n]o data shall be encapsulated in the CMS SignedData field" — or it signed
            // attributes with no `message-digest` among them. In both the document's bytes are
            // under no digest anybody signed.
            return Integrity::NoDigestOfTheDocument;
        };
        // The one read of a signed document's bytes that nothing can avoid, a window at a time.
        let computed = match self.signed_digests(file, &[digest]) {
            Ok(mut digests) => digests.pop().unwrap_or_default(),
            Err(RangeProblem::NotInThisFile) => return Integrity::RangeNotInThisFile,
            Err(RangeProblem::NotReadable) => return Integrity::RangeNotReadable,
        };
        if computed == recorded {
            Integrity::Unchanged { digest }
        } else {
            Integrity::Changed { digest }
        }
    }

    /// **Does this signature verify under the key in the certificate the file carries?**
    ///
    /// The second of §12.8.1's three questions (ADR 0229). What it does, in order:
    ///
    /// 1. finds the signer's certificate — by RFC 5652's `issuerAndSerialNumber` or its
    ///    `subjectKeyIdentifier`, among the certificates the CMS object carries, or in Table 255's
    ///    `/Cert` for a §12.8.3.2 signature, which carries no CMS object at all;
    /// 2. where the signer signed a statement about *which* certificate that is, checks it —
    ///    §12.8.3.4.5 (a)'s first sentence, over RFC 5035's signing-certificate attributes
    ///    ([`signing_certificate_bindings`]). It is here rather than at the end because the step
    ///    is decisive: a hash that does not match makes the signature invalid whatever the
    ///    arithmetic below would have said, and one this program cannot compute is a refusal;
    /// 3. reads its `subjectPublicKeyInfo` ([`crate::x509`]);
    /// 4. digests whatever RFC 5652 section 5.4 says the signature is over ([`Signed`]);
    /// 5. verifies with the construction the `signatureAlgorithm` states — RFC 8017 section
    ///    8.2.2's encode-and-compare ([`crate::pkcs1`]), its section 9.1.2's `EMSA-PSS-VERIFY`
    ///    ([`crate::pss`]), FIPS 186-4 section 4.7 ([`crate::dsa`]), ANSI X9.62's over the curve
    ///    RFC 5480's `namedCurve` states ([`crate::ecdsa`]), or RFC 8032's over the message itself
    ///    ([`crate::eddsa`]).
    ///
    /// **Step 5 names all five families** (ADR 0532 added the last two). Nothing about a
    /// `/SubFilter` narrows any of this: the pair matched below is the `signatureAlgorithm` and the
    /// certificate's key, so a §12.8.3.4 `PAdES` signature reaches the same five arms as an
    /// `adbe.pkcs7.detached` one, which is what ISO/TS 32002 sections 5.1.2 and 5.1.3 require by
    /// naming `ETSI.CAdES.detached` in the applicability sentence of each of their curve tables.
    ///
    /// Read [`Authenticity`] before reading a result. [`Authenticity::Verified`] is not "valid":
    /// the certificate it verified against arrived in the same file as the signature.
    #[must_use]
    pub fn authenticity(&self, file: &FileBytes) -> Authenticity {
        if self.contents.is_empty() {
            return Authenticity::NoSignatureValue;
        }
        // §12.8.3.2: "For signing PDF files using PKCS #1, the only value of SubFilter that should
        // be used is adbe.x509.rsa_sha1 … The certificate chain of the signer shall be stored in
        // the Cert entry." So there is no CMS object to read: `/Contents` is the signature and
        // `/Cert` is the key.
        if self.is_a_pkcs1_value() {
            return self.pkcs1_authenticity(file);
        }
        let cms = match self.signed_data() {
            Ok(cms) => cms,
            Err(error) => return Authenticity::Unreadable(error),
        };
        authenticity_of(&cms, Detached::Document(self, file))
    }

    /// §12.8.3.2's signature: a PKCS #1 value over the byte range, with `/Cert`'s first entry.
    ///
    /// **The digest algorithm is not stated anywhere a reader can see it.** Table 260 permits all
    /// five of its digests for this `/SubFilter` while §12.8.3.2 names only SHA-1, and the
    /// identifier that settles it is inside the block, under the key. So each of
    /// [`Digest::TRIED_WHEN_UNSTATED`] is tried, which RFC 8017 section 8.2.2's whole-block
    /// comparison makes safe: six comparisons against fixed-length strings admit no forgery one
    /// does not.
    ///
    /// **Six and not ten**, because ISO/TS 32001 section 5.1.4 adds its four to Table 260's Message
    /// Digest entry "for adbe.pkcs7.detached, ETSI.CAdES.detached or ETSI.RFC3161" and this
    /// `/SubFilter` is none of the three. That constant's own documentation carries the reasoning.
    fn pkcs1_authenticity(&self, file: &FileBytes) -> Authenticity {
        let Some(bytes) = self.chain.first() else {
            return Authenticity::NoSignerCertificate {
                certificates: self.chain.len(),
            };
        };
        let certificate = match x509::parse(bytes) {
            Ok(certificate) => certificate,
            Err(error) => return Authenticity::CertificateUnreadable(error),
        };
        // **Table 260 says "No" to DSA for this `/SubFilter`**, in the `adbe.x509.rsa_sha1` column
        // of its "DSA Algorithm Support" row, so a `/Cert` carrying a DSA key is a file departing
        // from the table rather than a case this program owes an implementation. It is named by
        // its identifier like any other key this signature format may not carry.
        let x509::PublicKey::Rsa(key) = certificate.public_key else {
            return Authenticity::KeyNotVerifiable {
                algorithm: key_algorithm_name(&certificate),
            };
        };
        // §12.8.3.3.1 has a producer pad `/Contents` with zeros to fill the space allocated for
        // it, and a PKCS #1 signature is exactly as long as the modulus, so the padding is dropped
        // by taking that many octets rather than by trimming zeros — which would also eat a
        // signature's own trailing zero.
        let length = key.modulus.len().saturating_sub(
            key.modulus
                .iter()
                .take_while(|&&byte| byte == 0)
                .count()
                .min(key.modulus.len()),
        );
        let value = self.contents.get(..length).unwrap_or(&self.contents);
        let key_bits = key.bits();
        // All six in one pass over the signed bytes, because the file is read once for them
        // rather than six times.
        let computed = match self.signed_digests(file, &Digest::TRIED_WHEN_UNSTATED) {
            Ok(computed) => computed,
            Err(problem) => return Authenticity::from(problem),
        };
        let mut refusal = None;
        for (digest, computed) in Digest::TRIED_WHEN_UNSTATED.into_iter().zip(&computed) {
            match pkcs1::verify(key, value, digest, computed) {
                Ok(true) => {
                    return Authenticity::Verified {
                        digest,
                        family: Family::Rsa,
                        key_bits,
                        over: Signed::TheDocumentsBytes,
                    };
                }
                Ok(false) => {}
                Err(error) => refusal = Some(error),
            }
        }
        refusal.map_or(
            // §12.8.3.2 names SHA-1 for this `/SubFilter`, so that is the algorithm to report
            // having failed with when none of the six matched.
            Authenticity::NotUnderThatKey {
                digest: Digest::Sha1,
                family: Family::Rsa,
                key_bits,
                over: Signed::TheDocumentsBytes,
            },
            Authenticity::Refused,
        )
    }

    /// §12.8.3.4's structural requirements on a `PAdES` signature, checked against this file.
    ///
    /// Everything §12.8.3.4 states that is decidable from the file alone: §12.8.3.4.2's three
    /// constraints, the whole of §12.8.3.4.3 except (k), which is a permission, and (g), which is
    /// §12.8.3.4.2's third bullet stated a second time and answered by
    /// [`PadesDeparture::BothSigningTimesStated`] — and §12.8.3.4.4's rules about the two profiles.
    /// What is not here is §12.8.3.4.5's validation, of which the half that needs no trust store is
    /// [`signing_certificate_bindings`] and the rest is certification paths.
    ///
    /// **Three of §12.8.3.4.3's rules state themselves only by reference**, and what they refer to
    /// is ETSI EN 319 122-1: (b) hands the signature timestamp to its clause 5.3, (c) hands the
    /// content timestamp to clause 5.2.8, and (j) hands `signer-attributes-v2` to clause 5.2.6.1.
    /// Each of those clauses states its rules in three parts — which attribute set the attribute
    /// belongs to, that its `SET OF AttributeValue` holds one component, and what the value is —
    /// and all three parts are decidable from the file. §12.8.3.4.4's own reference is ETSI
    /// EN 319 122-2, whose Table 1 gives every attribute of both profiles a cardinality.
    ///
    /// Empty where the signature meets them all, and empty for a signature that is not one:
    /// §12.8.3.4.1 scopes the whole subclause to "\[t]he PDF signatures using the `SubFilter` value
    /// ETSI.CAdES.detached", so applying its rules to an `adbe.pkcs7.*` signature would be this
    /// program inventing a requirement.
    ///
    /// `file` is here for one rule — the content timestamp's imprint is over the bytes
    /// `/ByteRange` names — and it is read a window at a time like every other digest of them.
    #[must_use]
    pub fn pades_departures(&self, cms: &SignedData<'_>, file: &FileBytes) -> Vec<PadesDeparture> {
        if self.sub_filter.as_deref() != Some("ETSI.CAdES.detached") {
            return Vec::new();
        }
        let mut out = Vec::new();
        // The subclause's first sentence, and the only one of its rules that is about the value's
        // *encoding* rather than about the dictionary around it. An unreadable value produces no
        // departure: `Signature::signed_data` has already refused it by name, and a second sentence
        // about the same bytes would be this list reporting a shape rather than a `shall`.
        if let Ok(Some(rule)) = der::is_canonical(&self.contents) {
            out.push(PadesDeparture::ValueNotDerEncoded(rule));
        }
        // §12.8.3.4.2's "entire PDF file" is §12.8.1's revision once later ones follow it: a DSS
        // update appended after the signature is §12.8.4.3's own shape, not a short range.
        if !self.covers_its_revision(file) {
            out.push(PadesDeparture::RangeDoesNotCoverTheFile);
        }
        if self.certificate_chain {
            out.push(PadesDeparture::CertEntryPresent);
        }
        if self.signed_at.is_some() && cms.has_signed_attribute(cms::ID_SIGNING_TIME) {
            out.push(PadesDeparture::BothSigningTimesStated);
        }
        // (a) is about the content-type *attribute*: RFC 5652 section 11.1 makes it a signed
        // attribute stating the eContentType, so the rule is asked of the signed attribute, its
        // one value, and the encapsulated content type it must agree with (ADR 3231).
        match cms
            .attribute(cms::ID_CONTENT_TYPE)
            .filter(|attribute| attribute.signed)
        {
            None => out.push(PadesDeparture::NoContentTypeAttribute),
            Some(attribute) => {
                let states_data = attribute.values == 1
                    && attribute.first.is_some_and(|value| {
                        value.identifier == der::OBJECT_IDENTIFIER && value.contents == cms::ID_DATA
                    });
                if !states_data || cms.content_type != cms::ID_DATA {
                    out.push(PadesDeparture::ContentTypeIsNotData);
                }
            }
        }
        if cms.signers != 1 {
            out.push(PadesDeparture::NotExactlyOneSigner);
        }
        if cms.message_digest.is_none() {
            out.push(PadesDeparture::NoMessageDigest);
        }
        // (f): one of the two, and among the *signed* attributes. `signing_certificate` and
        // `signing_certificate_v2` are populated from `signedAttrs` alone, which is RFC 5035
        // sections 5.4.1 and 5.4.2's own restriction and not an addition to the clause.
        if cms.signing_certificate.is_none() && cms.signing_certificate_v2.is_none() {
            out.push(PadesDeparture::NoSigningCertificateAttribute);
        }
        // (h): the attribute and the entry are each permitted alone, and the pair is not.
        if self.location.is_some() && cms.has_signed_attribute(cms::ID_AA_ETS_SIGNER_LOCATION) {
            out.push(PadesDeparture::SignerLocationAndLocationEntry);
        }
        // (i)'s four, each searched in both sets for the reason `PadesDeparture::CounterSignature`
        // records.
        for (oid, departure) in [
            (cms::ID_COUNTERSIGNATURE, PadesDeparture::CounterSignature),
            (
                cms::ID_AA_CONTENT_REFERENCE,
                PadesDeparture::ContentReference,
            ),
            (
                cms::ID_AA_CONTENT_IDENTIFIER,
                PadesDeparture::ContentIdentifier,
            ),
            (cms::ID_AA_CONTENT_HINT, PadesDeparture::ContentHints),
        ] {
            if cms.has_signed_attribute(oid) || cms.has_unsigned_attribute(oid) {
                out.push(departure);
            }
        }
        self.reference_departures(cms, file, &mut out);
        out
    }

    /// Which of §12.8.3.4.4's two profiles this signature presents itself as.
    ///
    /// `None` for a signature that is not a `PAdES` one, for §12.8.3.4.1's reason: the subclause is
    /// scoped to the `ETSI.CAdES.detached` sub-filter, and naming a profile for anything else would
    /// be this program inventing a claim the file did not make.
    ///
    /// The test is the one both documents state — a `signature-policy-identifier` among the signed
    /// attributes — and it is deliberately the *signed* set alone: §12.8.3.4.4 requires the
    /// attribute "as a signed attribute" for the explicit-policy profile, so an unsigned one is a
    /// departure ([`PadesDeparture::SignaturePolicyIdentifierIsUnsigned`]) rather than a profile.
    #[must_use]
    pub fn pades_profile(&self, cms: &SignedData<'_>) -> Option<PadesProfile> {
        if self.sub_filter.as_deref() != Some("ETSI.CAdES.detached") {
            return None;
        }
        Some(if cms.has_signed_attribute(cms::ID_AA_ETS_SIG_POLICY_ID) {
            PadesProfile::ExplicitPolicyElectronicSignature
        } else {
            PadesProfile::BasicElectronicSignature
        })
    }

    /// The signature policy this signature was made under, where it states one.
    ///
    /// §12.8.3.4.4's explicit-policy profile is the basic one plus this attribute, and the clause
    /// hands its rules to ETSI EN 319 122-1 clause 5.2.9 rather than restating them. What comes
    /// back is which policy, what the signer said about its document's digest, the qualifiers that
    /// clause defines — a URL for the document, a notice meant to be shown, the specification its
    /// syntax is written in — and clause 5.2.10's stored copy where the file carries one;
    /// [`crate::policy::SignaturePolicy::binding`] is what checks the stored copy against the
    /// digest the signer signed over it.
    ///
    /// `Ok(None)` for a signature under no policy, which is the basic profile. Not scoped to the
    /// `ETSI.CAdES.detached` sub-filter: the attribute is a fact about the CMS object wherever it
    /// appears, and [`Self::pades_profile`] is the one that answers about a profile.
    ///
    /// # Errors
    ///
    /// [`crate::policy::PolicyError`], which a caller reports rather than reading as *no policy*:
    /// a signature whose policy attribute will not parse has committed to rules nobody can name.
    pub fn signature_policy<'a>(
        &self,
        cms: &SignedData<'a>,
    ) -> Result<Option<crate::policy::SignaturePolicy<'a>>, crate::policy::PolicyError> {
        crate::policy::SignaturePolicy::read(cms)
    }

    /// The rules §12.8.3.4.3 (b), (c) and (j) and §12.8.3.4.4 state only by reference to ETSI.
    ///
    /// Split out of [`Self::pades_departures`] because the two halves are read against different
    /// documents and each is a page of its own: above is ISO 32000-2 stating a rule in its own
    /// words, here is ISO 32000-2 naming a clause of ETSI EN 319 122-1 or -2 and stating nothing.
    fn reference_departures(
        &self,
        cms: &SignedData<'_>,
        file: &FileBytes,
        out: &mut Vec<PadesDeparture>,
    ) {
        // (b), clause 5.3. The attribute is unsigned, holds one component, and its token's imprint
        // is the digest of the `SignerInfo`'s `signature` field — a rule RFC 3161 Appendix A
        // states in the same words, which is the second reading this identifier has.
        if let Some(stamp) = cms.attribute(cms::ID_AA_TIME_STAMP_TOKEN) {
            if stamp.signed {
                out.push(PadesDeparture::SignatureTimestampIsSigned);
            }
            if stamp.values != 1 {
                out.push(PadesDeparture::SignatureTimestampNotOneValue);
            }
        }
        if let Some(Ok(stamp)) = crate::timestamp::signature_timestamp(cms)
            && !stamp.covers_the_signature
        {
            out.push(PadesDeparture::SignatureTimestampNotOverTheSignature);
        }
        // (h), clause 5.2.5. The rule about the `/Location` entry is §12.8.3.4.3's own and is
        // above; these three are the clause's, and the third is the one that needs its value.
        if let Some(location) = cms.attribute(cms::ID_AA_ETS_SIGNER_LOCATION) {
            if !location.signed {
                out.push(PadesDeparture::SignerLocationIsUnsigned);
            }
            if location.values != 1 {
                out.push(PadesDeparture::SignerLocationNotOneValue);
            }
            if location
                .first
                .is_some_and(|value| value.identifier == der::SEQUENCE && !has_a_member(&value))
            {
                out.push(PadesDeparture::SignerLocationEmpty);
            }
        }
        // (c), clause 5.2.8. The mirror image of (b) in every part: signed rather than unsigned,
        // and over the data rather than over the signature.
        if let Some(stamp) = cms.attribute(cms::ID_AA_ETS_CONTENT_TIMESTAMP) {
            if !stamp.signed {
                out.push(PadesDeparture::ContentTimestampIsUnsigned);
            }
            if stamp.values != 1 {
                out.push(PadesDeparture::ContentTimestampNotOneValue);
            }
            out.extend(self.content_timestamp_departure(stamp, file));
        }
        // (j), clause 5.2.6.1.
        if let Some(attributes) = cms.attribute(cms::ID_AA_ETS_SIGNER_ATTR_V2) {
            if !attributes.signed {
                out.push(PadesDeparture::SignerAttributesIsUnsigned);
            }
            if attributes.values != 1 {
                out.push(PadesDeparture::SignerAttributesNotOneValue);
            }
            if attributes
                .first
                .is_none_or(|value| signer_attributes_are_empty(&value))
            {
                out.push(PadesDeparture::SignerAttributesEmpty);
            }
        }
        // §12.8.3.4.4's own rule, which needs no other document: the attribute and the entry each
        // say why the signer signed, and the clause admits one of the two.
        if self.reason.is_some() && cms.attribute(cms::ID_AA_ETS_COMMITMENT_TYPE).is_some() {
            out.push(PadesDeparture::CommitmentTypeAndReason);
        }
        // ETSI EN 319 122-2 Table 1's cardinalities, one walk over the attributes it bounds.
        if cms.signing_certificate.is_some() && cms.signing_certificate_v2.is_some() {
            out.push(PadesDeparture::BothSigningCertificateAttributes);
        }
        for attribute in ProfileAttribute::ALL {
            if cms.attribute_count(attribute.oid()) > 1 {
                out.push(PadesDeparture::AttributeStatedMoreThanOnce(attribute));
            }
        }
        // Table 1's requirement (c), and clause 5.2.9.1's two rules about the identifier itself.
        let policy = cms.attribute(cms::ID_AA_ETS_SIG_POLICY_ID);
        if let Some(policy) = policy {
            if !policy.signed {
                out.push(PadesDeparture::SignaturePolicyIdentifierIsUnsigned);
            }
            if policy
                .first
                .is_some_and(|value| value.identifier == der::NULL)
            {
                out.push(PadesDeparture::SignaturePolicyImplied);
            }
        }
        if cms.attribute(cms::ID_AA_ETS_SIG_POLICY_STORE).is_some()
            && !policy
                .and_then(|policy| policy.first)
                .is_some_and(|value| policy_states_a_digest(&value))
        {
            out.push(PadesDeparture::PolicyStoreWithoutPolicyDigest);
        }
        // Table 1's requirement (a): SHA-1 belongs to the first spelling of the attribute.
        if let Some(value) = cms.signing_certificate_v2
            && ess::signing_certificate_v2(value).is_ok_and(|hash| hash.digest == Digest::Sha1)
        {
            out.push(PadesDeparture::SigningCertificateV2StatesSha1);
        }
    }

    /// Clause 5.2.8's imprint rule, applied to the bytes this signature is detached from.
    fn content_timestamp_departure(
        &self,
        stamp: &cms::Attribute<'_>,
        file: &FileBytes,
    ) -> Option<PadesDeparture> {
        let unreadable = Some(PadesDeparture::ContentTimestampUnreadable);
        let Some(value) = stamp.first else {
            return unreadable;
        };
        let Ok(token) = cms::signed_data(value.encoding()) else {
            return unreadable;
        };
        let Ok(info) = crate::timestamp::token_of(&token) else {
            return unreadable;
        };
        let Ok(mut computed) = self.signed_digests(file, &[info.imprint_digest]) else {
            return unreadable;
        };
        (computed.pop().unwrap_or_default() != info.imprint)
            .then_some(PadesDeparture::ContentTimestampNotOverTheSignedBytes)
    }
}

/// Whether a constructed value holds at least one member.
fn has_a_member(value: &der::Value<'_>) -> bool {
    value
        .children()
        .is_ok_and(|mut members| matches!(members.next_value(), Ok(Some(_))))
}

/// ETSI EN 319 122-1 clause 5.2.6.1's prohibition on an empty `signer-attributes-v2`, read.
///
/// `SignerAttributeV2 ::= SEQUENCE { claimedAttributes [0] OPTIONAL, certifiedAttributesV2 [1]
/// OPTIONAL, signedAssertions [2] OPTIONAL }`, so an empty one is a `SEQUENCE` with no members.
/// The clause separately requires the second and third members to hold at least one entry where
/// they are present, and an empty one of those is the same fact about the file: the attribute was
/// written and nothing was put in it.
///
/// A value that is not a `SEQUENCE` at all answers `false`: it is a different departure from the
/// one this function is about, and reporting it as emptiness would be a wrong sentence rather than
/// a missing one.
fn signer_attributes_are_empty(value: &der::Value<'_>) -> bool {
    if value.identifier != der::SEQUENCE {
        return false;
    }
    let Ok(mut members) = value.children() else {
        return false;
    };
    let mut any = false;
    while let Ok(Some(member)) = members.next_value() {
        any = true;
        // `[1]` and `[2]` are `SEQUENCE OF`, and the clause requires each to be non-empty. The
        // module is `EXPLICIT TAGS`, so each tag wraps its list.
        if member.identifier == 0xA1 || member.identifier == 0xA2 {
            let list = member
                .children()
                .ok()
                .and_then(|mut wrapped| wrapped.next_value().ok().flatten());
            if list.is_some_and(|list| list.identifier == der::SEQUENCE && !has_a_member(&list)) {
                return true;
            }
        }
    }
    !any
}

/// Whether a `SignaturePolicyIdentifier` carries the policy document's digest.
///
/// ETSI EN 319 122-1 clause 5.2.9.1's `SignaturePolicyId ::= SEQUENCE { sigPolicyId, sigPolicyHash,
/// sigPolicyQualifiers OPTIONAL }`, where `sigPolicyHash` is an `OtherHashAlgAndValue ::= SEQUENCE
/// { hashAlgorithm, hashValue OCTET STRING }`. The clause defines a *zero-hash value* — an octet
/// string of any length whose octets are all zero, including a zero-length one — as the producer
/// saying the digest is not known, and requires a validating application to read it that way. So
/// this answers `false` for one of those as surely as for an absent member, which is what ETSI
/// EN 319 122-2 Table 1's requirement (c) asks about.
fn policy_states_a_digest(value: &der::Value<'_>) -> bool {
    let Ok(mut members) = value.children() else {
        return false;
    };
    // `sigPolicyId` first, `sigPolicyHash` second.
    let Ok(Some(_)) = members.next_value() else {
        return false;
    };
    let Ok(Some(hash)) = members.next_value() else {
        return false;
    };
    let Ok(mut parts) = hash.children() else {
        return false;
    };
    let Ok(Some(_algorithm)) = parts.next_value() else {
        return false;
    };
    let Ok(Some(octets)) = parts.next_value() else {
        return false;
    };
    octets.identifier == der::OCTET_STRING && octets.contents.iter().any(|byte| *byte != 0)
}

/// What one of §12.8.3.4.3 (f)'s attributes says about the certificate a signature verified under.
///
/// §12.8.3.4.5 (a)'s first half, as an answer rather than as a boolean: the step is decisive in one
/// direction — "\[i]f the hashes do not match, then the signature is considered invalid" — and
/// silent in the other, since a matching hash says the signer meant this certificate and says
/// nothing about whether anyone should trust it. That is question 3, which [`Signature::trust`]
/// answers only under anchors a host supplies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SigningCertificateBinding {
    /// The hash of the signer's certificate is the hash the attribute states.
    Matches {
        /// Which of RFC 5035's two attributes stated it.
        version: ess::Version,
        /// The function the comparison was made under.
        digest: Digest,
    },
    /// It is not, which §12.8.3.4.5 (a) and RFC 5035 section 5.4.1 both call invalid.
    Differs {
        /// Which attribute stated it.
        version: ess::Version,
        /// The function the comparison was made under.
        digest: Digest,
    },
    /// The attribute would not read, so no comparison was made.
    Unreadable {
        /// Which attribute.
        version: ess::Version,
        /// What stopped it.
        error: EssError,
    },
    /// The certificate's encoding is not DER, so "the entire DER-encoded certificate" has no
    /// unambiguous octets to hash.
    ///
    /// RFC 5035 section 5.4.1.1 fixes what is hashed — "computed over the entire DER-encoded
    /// certificate (including the signature)" — and X.690 clause 10.1 admits only the definite
    /// length form in DER. [`crate::der`] accepts the indefinite form anyway, because §12.8.3.3
    /// signature values in the corpus use it; a certificate written that way could be re-encoded
    /// here, and re-encoding is choosing octets on the producer's behalf and then hashing the
    /// choice. Refused instead.
    CertificateNotDer {
        /// Which attribute went unchecked because of it.
        version: ess::Version,
    },
    /// No certificate in the object answers to the signer, so there was nothing to hash.
    ///
    /// Separate from [`Authenticity::NoSignerCertificate`] because it is reached by a different
    /// route: [`signing_certificate_bindings`] is answerable on its own, and a caller asking it
    /// directly gets this rather than an empty list that reads as "no attribute".
    NoSignerCertificate {
        /// Which attribute went unchecked because of it.
        version: ess::Version,
    },
}

impl SigningCertificateBinding {
    /// Which attribute this answer is about.
    #[must_use]
    pub fn version(&self) -> ess::Version {
        match *self {
            Self::Matches { version, .. }
            | Self::Differs { version, .. }
            | Self::Unreadable { version, .. }
            | Self::CertificateNotDer { version }
            | Self::NoSignerCertificate { version } => version,
        }
    }

    /// Whether the comparison was made and came out equal — the only answer that is not a problem.
    #[must_use]
    pub fn is_match(&self) -> bool {
        matches!(*self, Self::Matches { .. })
    }
}

/// §12.8.3.4.5 (a)'s first half, for each signing-certificate attribute the signer states.
///
/// **Empty where the signer states neither**, which is a fact about the file rather than a pass:
/// §12.8.3.4.3 (f) requires one on a `PAdES` signature and
/// [`PadesDeparture::NoSigningCertificateAttribute`] is where that requirement is stated. For any
/// other `/SubFilter` ISO 32000-2 asks for no such attribute, so its absence is nothing at all.
///
/// **One entry per attribute present, because RFC 5035 section 5.4 says they are two answers**:
/// "\[i]f both attributes exist in a single message, they are independently evaluated." A caller
/// that wants a verdict wants all of them to be [`SigningCertificateBinding::Matches`].
///
/// Only *signed* attributes are read, which is RFC 5035 section 5.4.1's own rule: "\[i]f present,
/// the SigningCertificateV2 attribute MUST be a signed attribute; it MUST NOT be an unsigned
/// attribute." An unsigned one commits the signer to nothing and acting on it would let whoever
/// appended it decide which certificate a signature is judged against.
#[must_use]
pub fn signing_certificate_bindings(cms: &SignedData<'_>) -> Vec<SigningCertificateBinding> {
    let stated = [
        (ess::Version::One, cms.signing_certificate),
        (ess::Version::Two, cms.signing_certificate_v2),
    ];
    let mut out = Vec::new();
    for (version, value) in stated {
        let Some(value) = value else { continue };
        let stated = match version {
            ess::Version::One => ess::signing_certificate(value),
            ess::Version::Two => ess::signing_certificate_v2(value),
        };
        let stated = match stated {
            Ok(stated) => stated,
            Err(error) => {
                out.push(SigningCertificateBinding::Unreadable { version, error });
                continue;
            }
        };
        let Some(certificate) = signer_certificate(cms) else {
            out.push(SigningCertificateBinding::NoSignerCertificate { version });
            continue;
        };
        if certificate.had_indefinite_length() {
            out.push(SigningCertificateBinding::CertificateNotDer { version });
            continue;
        }
        let computed = stated.digest.compute(&[certificate.encoding()]);
        let digest = stated.digest;
        out.push(if computed == stated.hash {
            SigningCertificateBinding::Matches { version, digest }
        } else {
            SigningCertificateBinding::Differs { version, digest }
        });
    }
    out
}

/// RFC 5280 section 6.1 over the signer of one `SignedData`, whatever carried it.
///
/// [`Signature::trust_for`] is this with §12.8.3's `/SubFilter` read first; the other caller is
/// [`crate::timestamp`], which asks it about the authority that issued a time-stamp token found
/// inside a signature. `anchors` having been checked for emptiness is the caller's, because a
/// caller that has none has a shorter sentence to say than this function does.
pub(crate) fn cms_trust(
    cms: &SignedData<'_>,
    anchors: &TrustAnchors<'_>,
    material: &crate::revocation::Material<'_>,
    at: Instant,
    purpose: trust::Purpose,
    inputs: &trust::PathInputs,
) -> Trust {
    cms_trust_beside(
        cms,
        &StoredCertificates::none(),
        anchors,
        material,
        at,
        purpose,
        inputs,
    )
    .0
}

/// §12.8.4's store's `/Certs`, and whatever a host fetched beside them, each parsed once: the
/// candidate issuers every path validation of one document is offered beside a signature's own.
///
/// Read once per document and lent to every validation, because a validation runs several times
/// for each of up to 1 024 signatures, and re-parsing the store and removing its
/// duplicates pairwise each time made a store of a thousand certificates cost a quadratic number
/// of whole-`tbsCertificate` comparisons per call (review 2499's G04, ADR 6008). Duplicates are
/// removed here through a set of `tbsCertificate` encodings, the identity RFC 5280 section 6.1's
/// "A certificate MUST NOT appear more than once in a prospective certification path" is
/// compared by throughout [`crate::trust`]; an encoding that does not parse is not a candidate.
#[derive(Debug, Clone, Default)]
pub struct StoredCertificates<'c> {
    /// Each distinct certificate, in the order the encodings were given.
    certificates: Vec<x509::Certificate<'c>>,
    /// Where in [`Self::certificates`] each `tbsCertificate` is.
    positions: std::collections::HashMap<&'c [u8], usize>,
}

impl<'c> StoredCertificates<'c> {
    /// No stored certificates: a document without a store, or a caller offering none.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// `encodings` parsed, each distinct certificate once, the first of each kept.
    #[must_use]
    pub fn read(encodings: &[&'c [u8]]) -> Self {
        let mut stored = Self::default();
        for encoding in encodings {
            let Ok(certificate) = x509::parse(encoding) else {
                continue;
            };
            if let std::collections::hash_map::Entry::Vacant(slot) =
                stored.positions.entry(certificate.tbs)
            {
                slot.insert(stored.certificates.len());
                stored.certificates.push(certificate);
            }
        }
        stored
    }

    /// The certificates, each once.
    #[must_use]
    pub fn certificates(&self) -> &[x509::Certificate<'c>] {
        &self.certificates
    }

    /// How many distinct certificates are held.
    #[must_use]
    pub fn len(&self) -> usize {
        self.certificates.len()
    }

    /// Whether none is.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.certificates.is_empty()
    }
}

/// The candidates a path from `target` is built from: the certificates the signature carried, then
/// `stored`, §12.8.4's store's (ADR 4160), each once and none the target itself.
///
/// Linear in the carried certificates' bytes and in the number stored: `stored` removed its own
/// duplicates when it was read, so each carried certificate is looked up there once rather than
/// compared against every one (ADR 6008).
pub(crate) fn with_stored<'c>(
    carried: impl Iterator<Item = x509::Certificate<'c>>,
    stored: &StoredCertificates<'c>,
    target: &x509::Certificate<'_>,
) -> Vec<x509::Certificate<'c>> {
    let mut offered = vec![false; stored.len()];
    let mut hold_back = |tbs: &[u8]| {
        if let Some(&position) = stored.positions.get(tbs)
            && let Some(slot) = offered.get_mut(position)
        {
            *slot = true;
        }
    };
    hold_back(target.tbs);
    let mut seen: std::collections::HashSet<&'c [u8]> = std::collections::HashSet::new();
    let mut others: Vec<x509::Certificate<'c>> = Vec::new();
    for candidate in carried {
        if candidate.tbs == target.tbs || !seen.insert(candidate.tbs) {
            continue;
        }
        hold_back(candidate.tbs);
        others.push(candidate);
    }
    others.extend(
        stored
            .certificates
            .iter()
            .zip(&offered)
            .filter(|(_, offered)| !**offered)
            .map(|(certificate, _)| *certificate),
    );
    others
}

/// [`cms_trust`], with §12.8.4's store's certificates offered beside the `SignedData`'s own
/// ([`Signature::trust_beside`]).
fn cms_trust_beside(
    cms: &SignedData<'_>,
    stored: &StoredCertificates<'_>,
    anchors: &TrustAnchors<'_>,
    material: &crate::revocation::Material<'_>,
    at: Instant,
    purpose: trust::Purpose,
    inputs: &trust::PathInputs,
) -> (Trust, Vec<crate::revocation::wanted::Wanted>) {
    // §12.8.4's store and §12.8.3.3.2's signed attribute are one supply, and §12.8.4.2 is
    // what puts the material in two places rather than one: "Some of this information, i.e.
    // certificates, CRLs and OCSP responses, when not already present in the signature, shall
    // be stored in a document security store (DSS)". So a verifier needs whichever the
    // producer used — the caller supplies the store, and the signature carries its own.
    let mut material = material.clone();
    material.absorb(crate::revocation::archived(cms));
    let Some(signer) = signer_certificate(cms) else {
        return (Trust::NoPathToAnyAnchor { examined: 0 }, Vec::new());
    };
    let Ok(target) = x509::read(signer) else {
        return (Trust::NoPathToAnyAnchor { examined: 0 }, Vec::new());
    };
    // Every certificate the object carries but the signer's own. A path may not hold one
    // certificate twice (RFC 5280 section 6.1) and the target is already in it, so offering it
    // again as a candidate issuer would only make the search reject it a second time.
    let carried = cms
        .certificates
        .iter()
        .filter_map(|entry| x509::read(*entry).ok());
    let others = with_stored(carried, stored, &target);
    let validation =
        trust::validate_constrained(&target, &others, anchors, &material, at, purpose, inputs);
    (validation.trust, validation.wanted)
}

/// Where the bytes a `SignerInfo` signed come from, when the CMS object does not carry them.
///
/// RFC 5652 section 5.4 leaves three cases and [`authenticity_of`] treats all three the same way
/// except this one: with signed attributes the signature is over those, with an encapsulated
/// content and no attributes it is over that content, and with neither it is over something
/// outside the object. What that something is depends on where the object came from.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Detached<'a> {
    /// A document's own bytes — the `/ByteRange`'s halves, read a window at a time.
    Document(&'a Signature, &'a FileBytes),
    /// Nothing at all: a CMS object found *inside* another one, such as the time-stamp token in
    /// §12.8.3.4.3 (b)'s unsigned attribute.
    ///
    /// RFC 3161 section 2.4.2 requires such a token to encapsulate its `TSTInfo`, so a token
    /// reaching this arm is one whose signer states neither attributes nor content and has
    /// therefore signed nothing this reader can name — which is a malformed object rather than a
    /// signature over something unavailable.
    Nothing,
}

impl<'a> Detached<'a> {
    /// The digest of those bytes under `algorithm`.
    fn digest(self, algorithm: Digest) -> Result<Vec<u8>, Authenticity> {
        match self {
            Self::Document(signature, file) => signature
                .signed_digests(file, &[algorithm])
                .map(|mut digests| digests.pop().unwrap_or_default())
                .map_err(Authenticity::from),
            Self::Nothing => Err(Authenticity::Unreadable(CmsError::MalformedSignedData)),
        }
    }

    /// Those bytes themselves, which one construction needs — RFC 8032 signs the message.
    fn bytes(self) -> Result<Vec<Cow<'a, [u8]>>, Authenticity> {
        match self {
            Self::Document(signature, file) => {
                signature.signed_bytes(file).map_err(Authenticity::from)
            }
            Self::Nothing => Err(Authenticity::Unreadable(CmsError::MalformedSignedData)),
        }
    }
}

/// Whether the signer's signed attributes commit to `content`, the encapsulated value that holds
/// the document's digest — `None` where they do, or where there are none to commit.
///
/// RFC 5652 section 5.4 puts the signature over the signed attributes when there are any, and
/// section 11.2 makes their `message-digest` "the message digest of the encapContentInfo eContent
/// OCTET STRING being signed", computed "using the signer's message digest algorithm". So the
/// chain from a document to its signature has two links in the encapsulating formats — the
/// document's digest is the content, and the attribute is the content's digest — and section 5.6
/// requires the second: "the message digest value calculated by the recipient MUST be the same as
/// the value of the messageDigest attribute". Without signed attributes the signature is over the
/// content itself and [`authenticity_of`] answers the link.
///
/// `document_digest` is the algorithm of the *first* link, which is what a
/// [`Integrity::Changed`] reports: the comparison that failed is between the document and the
/// digest the signer committed to.
fn content_binding(
    cms: &SignedData<'_>,
    content: &[u8],
    document_digest: Digest,
) -> Option<Integrity> {
    cms.signed_attributes?;
    let Some(recorded) = cms.message_digest else {
        return Some(Integrity::NoDigestOfTheDocument);
    };
    let Some(algorithm) = cms.digest else {
        return Some(Integrity::UnknownDigest);
    };
    (algorithm.compute(&[content]) != recorded).then_some(Integrity::Changed {
        digest: document_digest,
    })
}

/// §12.8.1's question 2 over one `SignedData`, whatever carried it.
///
/// [`Signature::authenticity`] is this function with §12.8.3's `/SubFilter` read first; the other
/// caller is [`crate::timestamp`], which asks it about a time-stamp token found inside a signature
/// rather than about a document. **One function rather than two**, because the five verifying
/// constructions and the order the steps are taken in are the same question wherever the object
/// came from, and a second copy of them would be a second place for the pair of
/// `signatureAlgorithm` and key to be matched wrongly.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "one arm per verifying construction, each a few lines of the same shape; \
              splitting them apart would scatter the one match that keeps a signature \
              algorithm and a key from being paired wrongly"
)]
pub(crate) fn authenticity_of(cms: &SignedData<'_>, detached: Detached<'_>) -> Authenticity {
    let algorithm = cms.algorithm();
    if let SignatureAlgorithm::Unrecognised(oid) = algorithm {
        return Authenticity::AlgorithmNotVerifiable {
            algorithm: name(oid),
        };
    }
    let Some(certificate) = signer_certificate(cms) else {
        return Authenticity::NoSignerCertificate {
            certificates: cms.certificates.len(),
        };
    };
    // §12.8.3.4.5 (a)'s first half, before the second: the step's two sentences are in this
    // order — compare the certificate against the hash the signer signed, *then* "use the
    // public key contained in the signer's certificate to verify that the document digest
    // found in the signature is correctly signed" — and the order is the point. Verifying
    // first and comparing after would mean a `Verified` existed for a moment over a
    // certificate the signer never named.
    for binding in signing_certificate_bindings(cms) {
        match binding {
            SigningCertificateBinding::Matches { .. } => {}
            SigningCertificateBinding::Differs { version, digest } => {
                return Authenticity::SigningCertificateMismatch { version, digest };
            }
            SigningCertificateBinding::Unreadable { version, error } => {
                return Authenticity::SigningCertificateUnverifiable {
                    version,
                    statement: error.to_string(),
                };
            }
            SigningCertificateBinding::CertificateNotDer { version } => {
                return Authenticity::SigningCertificateUnverifiable {
                    version,
                    statement: "the signer's certificate is not written in DER, so the octets \
                                RFC 5035 section 5.4.1.1 hashes are not the file's own"
                        .to_owned(),
                };
            }
            // Unreachable by construction — `signer_certificate` answered above — and
            // reported rather than ignored, because the two call sites could drift apart.
            SigningCertificateBinding::NoSignerCertificate { .. } => {
                return Authenticity::NoSignerCertificate {
                    certificates: cms.certificates.len(),
                };
            }
        }
    }
    let certificate = match x509::read(certificate) {
        Ok(certificate) => certificate,
        Err(error) => return Authenticity::CertificateUnreadable(error),
    };
    if let x509::PublicKey::Unverifiable { algorithm } = certificate.public_key {
        return Authenticity::KeyNotVerifiable {
            algorithm: name(algorithm),
        };
    }
    if let x509::PublicKey::EcCurveNotVerifiable { curve } = certificate.public_key {
        return Authenticity::CurveNotVerifiable {
            curve: curve_name(curve),
        };
    }
    // RFC 5652 section 5.4 decides what is hashed, and [`Signed`] documents what each one
    // proves. The digest *algorithm* is the one thing the constructions disagree about —
    // PKCS #1 v1.5 and DSA take the `SignerInfo`'s own `digestAlgorithm`, while RSASSA-PSS
    // is parameterised by the hash its `RSASSA-PSS-params` state — so what is signed is
    // settled here and each arm below digests it with the algorithm its scheme names.
    // RFC 5652 section 5.3's one DER region inside a BER structure, checked before it is
    // digested: a departure from any of ITU-T X.690 clause 10's rules among the attributes
    // means the bytes the signer signed are not the bytes this file holds, and the honest
    // answer is a refusal naming the rule rather than a digest over the wrong octets. See
    // [`Authenticity::SignedAttributesNotDer`].
    if let Some(contents) = cms.signed_attributes {
        match der::is_canonical(contents) {
            Ok(None) => {}
            Ok(Some(rule)) => return Authenticity::SignedAttributesNotDer { rule },
            Err(error) => return Authenticity::Unreadable(CmsError::from(error)),
        }
    }
    let attributes = cms.signed_attributes_encoding();
    let over = match (&attributes, cms.encapsulated) {
        (Some(_), _) => Signed::SignedAttributes,
        (None, Some(_)) => Signed::EncapsulatedContent,
        (None, None) => Signed::TheDocumentsBytes,
    };
    // What is in memory is digested in memory, and the document's own bytes are digested
    // off the file a window at a time (ADR 0812): the signed attributes and the encapsulated
    // content are a few hundred bytes of the CMS object already read, and the third case is
    // every signed byte of the document, which is what `signed_digests` exists not to hold.
    let in_memory: Option<&[u8]> = match (&attributes, cms.encapsulated) {
        (Some(attributes), _) => Some(attributes.as_slice()),
        (None, Some(content)) => Some(content),
        (None, None) => None,
    };
    let compute = |algorithm: Digest| -> Result<Vec<u8>, Authenticity> {
        match in_memory {
            Some(bytes) => Ok(algorithm.compute(&[bytes])),
            None => detached.digest(algorithm),
        }
    };
    // The pair rather than either alone: a `SignerInfo` naming DSA over a certificate holding
    // an RSA key is two claims by one producer that contradict each other, and picking the one
    // to believe would be this program inventing a fact.
    let (digest, family, verified) = match (algorithm, certificate.public_key) {
        (SignatureAlgorithm::RsaPkcs1V15, x509::PublicKey::Rsa(key)) => {
            let Some(digest) = cms.digest else {
                return Authenticity::UnknownDigest {
                    algorithm: name(cms.digest_algorithm),
                };
            };
            let computed = match compute(digest) {
                Ok(computed) => computed,
                Err(answer) => return answer,
            };
            (
                digest,
                Family::Rsa,
                pkcs1::verify(key, cms.signature, digest, &computed)
                    .map_err(Authenticity::Refused)
                    .map(|verified| (verified, key.bits())),
            )
        }
        // RFC 4055 section 1.2: an `id-RSASSA-PSS` key is the same RSA key, usable for this
        // scheme only and, where it states parameters, under those (section 3.3).
        (
            SignatureAlgorithm::RsaPss,
            x509::PublicKey::Rsa(key) | x509::PublicKey::RsaPss { key, .. },
        ) => {
            let parameters = match pss::parameters(cms.signature_algorithm_parameters) {
                Ok(parameters) => parameters,
                Err(problem) => return pss_parameter_answer(problem),
            };
            if let Err(problem) =
                pss::admitted_by_key(parameters, certificate.public_key.pss_parameters())
            {
                return pss_key_answer(problem);
            }
            // RFC 8017 section 9.1.2 step 2's `mHash` is computed with the parameters' own
            // hash — RFC 5652's `digestAlgorithm` describes the `message-digest` attribute,
            // which is question 1's comparison, not this one's.
            let computed = match compute(parameters.hash) {
                Ok(computed) => computed,
                Err(answer) => return answer,
            };
            (
                parameters.hash,
                Family::RsaPss {
                    mask: parameters.mgf_hash,
                },
                pss::verify(key, cms.signature, parameters, &computed)
                    .map_err(Authenticity::Refused)
                    .map(|verified| (verified, key.bits())),
            )
        }
        (SignatureAlgorithm::Dsa, x509::PublicKey::Dsa(key)) => {
            let Some(digest) = cms.digest else {
                return Authenticity::UnknownDigest {
                    algorithm: name(cms.digest_algorithm),
                };
            };
            let computed = match compute(digest) {
                Ok(computed) => computed,
                Err(answer) => return answer,
            };
            (
                digest,
                Family::Dsa,
                dsa::verify(key, cms.signature, &computed)
                    .map_err(Authenticity::RefusedDsa)
                    .map(|verified| (verified, key.bits())),
            )
        }
        (SignatureAlgorithm::Ecdsa, x509::PublicKey::Ec(key)) => {
            let Some(digest) = cms.digest else {
                return Authenticity::UnknownDigest {
                    algorithm: name(cms.digest_algorithm),
                };
            };
            let computed = match compute(digest) {
                Ok(computed) => computed,
                Err(answer) => return answer,
            };
            (
                digest,
                Family::Ecdsa(key.curve),
                ecdsa::verify(key, cms.signature, &computed)
                    .map_err(Authenticity::RefusedEcdsa)
                    .map(|verified| (verified, key.curve.bits())),
            )
        }
        // RFC 8419 section 2.4 makes the key's identifier and the signature's the same number, so
        // a `SignerInfo` naming one curve over a key on the other is the mismatch arm below.
        (SignatureAlgorithm::EdDsa(stated), x509::PublicKey::EdDsa(key)) if stated == key.curve => {
            // The digest is reported rather than used: ISO/TS 32002 Table 4 pairs Ed25519 with
            // SHA512 and Ed448 with SHAKE256, which is what question 1's `message-digest`
            // attribute was computed with, and RFC 8032's signature is over the message itself.
            let Some(digest) = cms.digest else {
                return Authenticity::UnknownDigest {
                    algorithm: name(cms.digest_algorithm),
                };
            };
            // The one construction that takes the message rather than a digest of it, so
            // the one place the signed bytes are held whole: RFC 8032 hashes `R ‖ A ‖ M`
            // inside the verification, and a signature over the document's own bytes with
            // no signed attributes puts the whole document in `M`.
            let resident;
            let parts: Vec<&[u8]> = if let Some(bytes) = in_memory {
                vec![bytes]
            } else {
                resident = match detached.bytes() {
                    Ok(pieces) => pieces,
                    Err(answer) => return answer,
                };
                resident.iter().map(AsRef::as_ref).collect()
            };
            (
                digest,
                Family::EdDsa(key.curve),
                eddsa::verify(key, cms.signature, &parts)
                    .map_err(Authenticity::RefusedEdDsa)
                    .map(|verified| (verified, key.curve.bits())),
            )
        }
        _ => {
            return Authenticity::KeyDoesNotMatchAlgorithm {
                algorithm: name(cms.signature_algorithm),
                key: key_algorithm_name(&certificate),
            };
        }
    };
    match verified {
        Ok((true, key_bits)) => Authenticity::Verified {
            digest,
            family,
            key_bits,
            over,
        },
        Ok((false, key_bits)) => Authenticity::NotUnderThatKey {
            digest,
            family,
            key_bits,
            over,
        },
        Err(answer) => answer,
    }
}

/// The certificate a `SignerInfo` names, among the ones the CMS object carries.
///
/// RFC 5652's `SignerIdentifier` is a choice of two, and both are honoured: the issuer-and-serial
/// pair that every corpus signature uses, and the `subjectKeyIdentifier` that a version 3
/// `SignerInfo` may use instead. A signature naming neither, or naming one no certificate answers
/// to, yields `None` — deliberately rather than falling back to "the only certificate present",
/// which would verify against a key the signature never claimed.
#[must_use]
pub fn signer_certificate<'a>(cms: &SignedData<'a>) -> Option<der::Value<'a>> {
    if let Some((issuer, serial)) = cms.signer_issuer_and_serial {
        return cms.certificates.iter().copied().find(|entry| {
            x509::read(*entry).is_ok_and(|certificate| certificate.is_named_by(issuer, serial))
        });
    }
    let wanted = cms.signer_key_identifier?;
    cms.certificates.iter().copied().find(|entry| {
        x509::read(*entry).is_ok_and(|certificate| certificate.key_identifier == Some(wanted))
    })
}

/// An object identifier as a person reads it, falling back to its octets.
///
/// [`x509::dotted`] refuses an encoding that is not a well-formed identifier, and a report that
/// dropped the algorithm entirely would say less than the file does — so the hexadecimal is what
/// is shown then, marked as such.
pub(crate) fn name(oid: &[u8]) -> String {
    use std::fmt::Write as _;
    x509::dotted(oid).unwrap_or_else(|| {
        oid.iter().fold(String::from("0x"), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
    })
}

/// What a person is told about `RSASSA-PSS-params` this program could not verify under.
///
/// Two channels rather than one, on the difference the variants' own documentation states: a
/// hash this program does not *compute* is [`Authenticity::UnknownDigest`], exactly as it would
/// be anywhere else a digest identifier arrives, while a parameter the scheme itself does not
/// admit — MD5 or RIPEMD-160 as the hash, a mask generation function other than MGF1, a trailer
/// field other than 1, or no readable `RSASSA-PSS-params` at all — is
/// [`Authenticity::PssParametersNotVerifiable`] with the file's own numbers in the sentence.
fn pss_parameter_answer(problem: pss::ParameterProblem<'_>) -> Authenticity {
    use pss::ParameterProblem;
    match problem {
        ParameterProblem::HashNotComputed(oid) => Authenticity::UnknownDigest {
            algorithm: name(oid),
        },
        ParameterProblem::HashNotAdmitted(oid) => Authenticity::PssParametersNotVerifiable {
            statement: format!(
                "hash algorithm {}, which RFC 8017's OAEP-PSSDigestAlgorithms set does not admit \
                 for PSS",
                name(oid)
            ),
        },
        ParameterProblem::MaskGenerationNotMgf1(oid) => Authenticity::PssParametersNotVerifiable {
            statement: format!(
                "mask generation function {}, where RFC 8017 defines only MGF1",
                name(oid)
            ),
        },
        ParameterProblem::TrailerFieldNotOne => Authenticity::PssParametersNotVerifiable {
            statement: "a trailer field other than the 1 RFC 8017 requires".to_owned(),
        },
        ParameterProblem::Encoding(cause) => Authenticity::PssParametersNotVerifiable {
            statement: format!(
                "RSASSA-PSS-params whose encoding could not be read ({cause}), which RFC 8017 \
                 Appendix A.2.3 requires of this algorithm identifier"
            ),
        },
        ParameterProblem::Malformed => Authenticity::PssParametersNotVerifiable {
            statement: "no readable RSASSA-PSS-params, which RFC 8017 Appendix A.2.3 requires \
                        of this algorithm identifier"
                .to_owned(),
        },
    }
}

/// RFC 4055 section 3.3's refusal, worded the way [`pss_parameter_answer`] words a signature's.
fn pss_key_answer(problem: pss::KeyParameterProblem<'_>) -> Authenticity {
    let statement = match problem {
        pss::KeyParameterProblem::Key(_) => "parameters checked against the signer's \
            certificate, which restricts its key to RSASSA-PSS-params this program cannot read \
            (RFC 4055 section 3.3)"
            .to_owned(),
        pss::KeyParameterProblem::Differs { key, signature } => format!(
            "hash {:?}, MGF1 over {:?} and a {}-octet salt, where the signer's certificate \
             restricts its key to hash {:?}, MGF1 over {:?} and a salt of at least {} octets \
             (RFC 4055 section 3.3)",
            signature.hash,
            signature.mgf_hash,
            signature.salt_length,
            key.hash,
            key.mgf_hash,
            key.salt_length
        ),
    };
    Authenticity::PssParametersNotVerifiable { statement }
}

/// The identifier of the algorithm a certificate's key is for, as dotted decimal.
///
/// The two families this program reads are named by the identifier the standard that defines them
/// assigns rather than by the octets the certificate happened to write, because [`crate::x509`]
/// keeps the key and not the identifier once it has recognised one. They are the same number.
/// What a person is told about a `namedCurve` this program does not compute on.
///
/// The number, because it is what a reader can check: every curve ISO/TS 32002 Table 3 names is
/// computed, so a curve that reaches here has no name in that table to print beside it.
fn curve_name(curve: Option<&[u8]>) -> String {
    let Some(curve) = curve else {
        // ISO/TS 32002 section 5.1.3: "The implicitCurve and specifiedCurve options shall not be
        // used." There is no identifier to print because the file stated none.
        return "no namedCurve (ISO/TS 32002 5.1.3 requires one)".to_owned();
    };
    name(curve)
}

fn key_algorithm_name(certificate: &x509::Certificate<'_>) -> String {
    match certificate.public_key {
        x509::PublicKey::Rsa(_) => name(x509::RSA_ENCRYPTION),
        x509::PublicKey::RsaPss { .. } => name(x509::ID_RSASSA_PSS),
        x509::PublicKey::Dsa(_) => name(dsa::ID_DSA),
        // Both elliptic-curve arms state the same key algorithm: RFC 5480's `id-ecPublicKey` is
        // what the certificate says, and which curve it is on is a second identifier that
        // `Authenticity::CurveNotVerifiable` is where a reader hears about.
        x509::PublicKey::Ec(_) | x509::PublicKey::EcCurveNotVerifiable { .. } => {
            name(const_oid::db::rfc5912::ID_EC_PUBLIC_KEY.as_bytes())
        }
        x509::PublicKey::EdDsa(key) => name(key.curve.oid().as_bytes()),
        x509::PublicKey::Unverifiable { algorithm } => name(algorithm),
    }
}

/// §12.8.6's permissions dictionary. Table 263.
///
/// > These permissions are similar to those defined by security handlers … but do not require
/// > that the document be encrypted.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Permissions {
    /// `/DocMDP`'s signature, and the `/P` level its transform parameters state.
    pub doc_mdp: Option<Modification>,
    /// `/UR3`'s usage rights signature and what Table 258 says it grants.
    ///
    /// `None` where the permissions dictionary states no `/UR3`. Deprecated in PDF 2.0 — the
    /// clause opens by saying so — and read anyway, because four corpus documents carry one and
    /// §12.8.2.3 puts an obligation on a processor that *writes*.
    pub usage_rights: Option<UsageRights>,
    /// The `/UR3` **signature dictionary itself**, which no signature field points at.
    ///
    /// §12.8.1 is explicit that this one is reached only from here: a usage rights signature's
    /// "signature dictionary shall be referenced from the UR3 ( PDF 1.6 ) entry in the permissions
    /// dictionary, whose entries are listed in "Table 263 -Entries in a permissions dictionary",
    /// (not from a signature field)". So [`signatures`] cannot see it, and until it was kept here
    /// three corpus documents carried a signature this tree read the *rights* of and never the
    /// signature — including its `/ByteRange` and its digest.
    pub usage_rights_signature: Option<Signature>,
    /// The `/DocMDP` signature dictionary, likewise.
    ///
    /// Unlike `/UR3` this one is also the value of a signature field — §12.8.1 says a
    /// certification signature's dictionary "shall be the value of a signature field" and "may
    /// also be referenced from the `DocMDP` entry" — so it is normally the same object [`signatures`]
    /// returns, and it is kept because "normally" is not "always".
    pub doc_mdp_signature: Option<Signature>,
}

/// §12.8.2.3's UR transform parameters. Table 258.
///
/// # What this is for, and it is not for enabling anything
///
/// The clause's own framing is that the parameters "spec\[ify] the additional rights that shall
/// be enabled if the signature is valid", which is a statement about a processor with features
/// behind a gate. This one has none: every operation it can perform, it performs on every
/// document. What it does have is the clause's other sentence, addressed to whoever writes:
///
/// > A PDF processor that modifies a PDF, with a UR signature in excess of the rights that are
/// > granted by that signature, should remove that signature prior to writing the newly
/// > modified PDF.
///
/// So the rights are read to answer one question — whether a save exceeds them — and
/// [`UsageRights::grants`] is that question. ADR 0159.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UsageRights {
    /// `/Document` — Table 258's only defined value is `FullSave`.
    pub document: Vec<String>,
    /// `/Annots` — `Create`, `Delete`, `Modify`, `Copy`, `Import`, `Export`, and PDF 1.6's
    /// `Online` and `SummaryView`.
    pub annots: Vec<String>,
    /// `/Form` — `Add`, `Delete`, `FillIn`, `Import`, `Export`, `SubmitStandalone`,
    /// `SpawnTemplate`, and PDF 1.6's `BarcodePlaintext` and `Online`.
    pub form: Vec<String>,
    /// `/Signature` — Table 258's only defined value is `Modify`.
    pub signature: Vec<String>,
    /// `/EF` — `Create`, `Delete`, `Modify`, `Import` for named embedded files.
    pub embedded_files: Vec<String>,
    /// Whether `/V` is the `2.2` §12.8.2.3's Table 258 requires.
    ///
    /// > The value shall be 2.2 . If an unknown version is present, no rights shall be enabled.
    /// > NOTE This value is a name object, not a number. Default value: 2.2 .
    ///
    /// False means the version was stated and was something else - another name, or a value of
    /// another type such as the number the NOTE warns of - which the clause turns into *no rights
    /// at all* rather than into a parse failure.
    pub version_understood: bool,
    /// Table 258's `/P`: "If false , any possible restriction may be ignored."
    ///
    /// Default `false`, which the table states, and which is why this is the first thing
    /// [`UsageRights::grants`] reads: a document that has not asked for its restrictions to be
    /// honoured has granted everything.
    pub restrictive: bool,
}

/// What this program does to a document, in Table 258's own vocabulary.
///
/// One variant per verb this program has. It is deliberately not the whole table: a right no
/// operation of ours can exceed is a right there is nothing to check against, and inventing an
/// enum arm for it would claim otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Right {
    /// Filling in a form field — `/Form /FillIn`, which Table 258 describes as permitting "the
    /// user to save a document on which form fill-in has been done".
    FillInForm,
    /// §12.7.6.4's import of an FDF file into the form — `/Form /Import`.
    ImportFormData,
    /// Writing the modified file — `/Document /FullSave`.
    FullSave,
}

impl UsageRights {
    /// Whether Table 258 grants this operation.
    ///
    /// Two rules come before the arrays, in this order:
    ///
    /// - `/P` false, which is the table's default, means "any possible restriction may be
    ///   ignored" — so everything is granted and nothing can be in excess.
    /// - a `/V` other than `2.2` means "no rights shall be enabled", so nothing is granted.
    ///
    /// They are read in that order because the second is a rule about the *rights*, and the
    /// first says the rights need not be consulted at all.
    #[must_use]
    pub fn grants(&self, right: Right) -> bool {
        if !self.restrictive {
            return true;
        }
        if !self.version_understood {
            return false;
        }
        let named = |list: &[String], name: &str| list.iter().any(|entry| entry == name);
        match right {
            Right::FillInForm => named(&self.form, "FillIn"),
            Right::ImportFormData => named(&self.form, "Import"),
            // Table 258's implicit-FullSave rule, and the sentence that narrows it: "If the PDF
            // document contains a UR3 dictionary, only rights specified by the Annots entry that
            // permit the document to be modified shall implicitly enable the FullSave right."
            // This *is* a UR3 dictionary, so the narrow reading is the one that applies, and the
            // four modifying annotation rights are the ones the table names.
            Right::FullSave => {
                named(&self.document, "FullSave")
                    || ["Create", "Delete", "Modify", "Import"]
                        .iter()
                        .any(|name| named(&self.annots, name))
            }
        }
    }

    /// Whether Table 258 grants the operation an update is seen to have performed.
    ///
    /// The other direction from [`UsageRights::grants`], and the two are deliberately separate
    /// questions. `grants` is asked of a [`Right`] before *this program* writes, which is what
    /// §12.8.2.3's "should remove that signature prior to writing the newly modified PDF" needs;
    /// this is asked of an [`Operation`] a *file* already carries, which is what the clause's other
    /// sentence needs:
    ///
    /// > Next, a PDF processor shall examine the current version of the document to see whether
    /// > there have been modifications to any objects that are not permitted by the transform
    /// > parameters.
    ///
    /// [`crate::revision::Comparison::against_usage_rights`] is that examination.
    ///
    /// The two rules [`UsageRights::grants`] states come first here for the same reasons and in
    /// the same order: `/P` false means "any possible restriction may be ignored", and a `/V`
    /// other than `2.2` means "no rights shall be enabled".
    #[must_use]
    pub fn permits(&self, operation: Operation) -> bool {
        if !self.restrictive {
            return true;
        }
        if !self.version_understood {
            return false;
        }
        // Three of Table 258's five arrays, because [`Operation`] has a variant for a right in
        // those three alone: `/Document`'s one value is about saving rather than about an object,
        // and `/EF`'s four are operations on named embedded files this comparison does not tell
        // apart. Both are refused by name in [`crate::revision::RIGHTS_NOT_RECOGNISED`].
        let array = match operation {
            Operation::AnnotationCreated
            | Operation::AnnotationDeleted
            | Operation::AnnotationModified => &self.annots,
            Operation::FormFilledIn
            | Operation::FormFieldAdded
            | Operation::FormFieldDeleted
            | Operation::PageTemplateSpawned => &self.form,
            Operation::SignatureModified => &self.signature,
        };
        array.iter().any(|entry| entry == operation.name())
    }
}

/// One of Table 258's rights, named as the operation an update is seen to have performed.
///
/// [`Right`] is what this program is about to *do* and this is what a file was seen to have
/// *done*; [`UsageRights::permits`] is where the second is asked. One variant per right this
/// program's revision comparison can recognise in a changed object — which is eight of the
/// twenty-three Table 258 names, and [`crate::revision::RIGHTS_NOT_RECOGNISED`] is the other
/// fifteen, refused there by name rather than passed over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Operation {
    /// `/Annots` `Create`. Table 258 permits "the user to perform the named operation on
    /// annotations".
    AnnotationCreated,
    /// `/Annots` `Delete`.
    AnnotationDeleted,
    /// `/Annots` `Modify`.
    AnnotationModified,
    /// `/Form` `FillIn` — "\[p]ermits the user to save a document on which form fill-in has been
    /// done".
    FormFilledIn,
    /// `/Form` `Add` — "\[p]ermits the user to add form fields to the document".
    FormFieldAdded,
    /// `/Form` `Delete` — "\[p]ermits the user to delete form fields to the document".
    FormFieldDeleted,
    /// `/Form` `SpawnTemplate` — "\[p]ermits new pages to be instantiated from named page
    /// templates", which is §12.7.7's operation and Table 257's third.
    PageTemplateSpawned,
    /// `/Signature` `Modify` — "permits a user to apply a digital signature to an existing
    /// signature form field or clear a signed signature form field".
    SignatureModified,
}

impl Operation {
    /// Which of Table 258's arrays names this right.
    #[must_use]
    pub fn array(self) -> &'static str {
        match self {
            Self::AnnotationCreated | Self::AnnotationDeleted | Self::AnnotationModified => {
                "Annots"
            }
            Self::FormFilledIn
            | Self::FormFieldAdded
            | Self::FormFieldDeleted
            | Self::PageTemplateSpawned => "Form",
            Self::SignatureModified => "Signature",
        }
    }

    /// The name Table 258 gives it inside that array.
    #[must_use]
    pub fn name(self) -> &'static str {
        // Three of Table 258's arrays use the same name for different operations — `/Annots`
        // `Delete` and `/Form` `Delete`, `/Annots` `Modify` and `/Signature` `Modify` — so a name
        // means nothing without the array [`Operation::array`] gives beside it.
        match self {
            Self::AnnotationCreated => "Create",
            Self::AnnotationDeleted | Self::FormFieldDeleted => "Delete",
            Self::AnnotationModified | Self::SignatureModified => "Modify",
            Self::FormFilledIn => "FillIn",
            Self::FormFieldAdded => "Add",
            Self::PageTemplateSpawned => "SpawnTemplate",
        }
    }
}

/// §12.8.2.2's `/P`: which changes the author's signature survives. Table 257.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modification {
    /// 1 — "the document shall be final; that is, any changes shall invalidate the signature",
    /// with the exception of later DSS and document-timestamp updates.
    None,
    /// 2 — form filling and signing, the first of the two "modifications that are appropriate
    /// for form field or comment workflows".
    FormFilling,
    /// 3 — form filling, signing and annotation.
    FormFillingAndAnnotation,
    /// A `/P` outside 1..=3, which Table 257 does not define.
    Unknown(i64),
}

/// Every signature the document's interactive form holds, in `/Fields` order.
///
/// §12.8.1 puts them there — a certification or approval signature "shall be the value of a
/// signature field" — so this walks `/AcroForm /Fields` rather than the whole object graph, and
/// a signature reachable no other way is one no field claims.
///
/// # The walk is made whatever `/SigFlags` says
///
/// §12.7.3's Table 225 bit 1 is the form's own answer to the question this function asks:
///
/// > If set, the document contains at least one signature field. This flag allows an interactive
/// > PDF processor to enable user interface items (such as menu items or push-buttons) related to
/// > signature processing without having to scan the entire document for the presence of
/// > signature fields.
///
/// The sentence runs one way. A set bit says a signature field exists; a clear or absent one says
/// nothing at all, because the clause states no converse — and §12.8.5.2 says how a document
/// timestamp's existence is determined, by examining the signature fields. So the flag may tell a
/// host that signature menus are worth enabling, and the fields are walked either way: a file
/// that under-describes itself still has the signatures it holds (ADR 2814, superseding ADR
/// 0181's gate).
///
/// **Bit 2, `AppendOnly`, needs nothing from this program and that is not an omission.** It asks a
/// processor to warn a person "requesting a full save that signatures will be invalidated" — a
/// *may*, and one this program cannot reach: `pdf_syntax::write` performs §7.5.6's incremental
/// update and nothing else, so every save this viewer makes is the append the flag exists to
/// steer a person towards (ADR 0121).
///
/// The walk costs what it costs off the first frame: `viewer_core::notes` asks this after the
/// document opens, and the fields live in object streams page one never touches.
///
/// **What this does not gate**: §12.8.6's permissions dictionary. `ViewState::save` reaches
/// §12.8.2.2's `/DocMDP` and §12.8.2.3's `/UR3` through [`permissions`], which reads the
/// catalog's own `/Perms` and never comes through here — so the `shall` in §12.8.2.2.1 about
/// preventing changes does not depend on a flag a file writes about itself.
#[must_use]
pub fn signatures(document: &Document) -> Vec<Signature> {
    collected(document).signatures
}

/// Whether the form holds more fields than [`signatures`] walks, so that a signature it does not
/// list may be there.
#[must_use]
pub fn signature_walk_was_cut(document: &Document) -> bool {
    collected(document).cut
}

/// How many signature fields of the form hold no signature: the places somebody is still to sign at
/// (§12.7.5.5). One whose dictionary was prepared and never filled in is such a place too.
#[must_use]
pub fn places_not_signed(document: &Document) -> usize {
    collected(document).unsigned
}

/// A widget of one of the form's signature fields, and the signature its field holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignatureWidget {
    /// The widget annotation: the field itself where the two are one dictionary (§12.5.6.19).
    pub widget: ObjectId,
    /// The place of its field's signature in what [`signatures`] answers, and `None` for a field with no
    /// signature in it.
    pub signature: Option<usize>,
}

/// The widgets of every signature field of the form, each once, in the order they are met.
///
/// §12.7.5.5 has a signature field state no more than one, and a file that states several has each of
/// them here. A widget written as a direct object has no identity a page could be asked for, and is not.
#[must_use]
pub fn signature_widgets(document: &Document) -> Vec<SignatureWidget> {
    collected(document).widgets
}

/// Whether objects stand behind the last save of the file that says where it ends, so that nothing in
/// the document names them: a save that was cut off or never finished, and with it perhaps a signature.
///
/// §7.5.5 ends a file with a `startxref`, its offset and an end-of-file marker, and §7.5.6 ends every
/// update so. A file cut inside its last update therefore opens as the one before it, whole and
/// without a word. One rebuilt from its objects has read these too, and answers `false`.
#[must_use]
pub fn ends_in_an_unfinished_save(document: &Document) -> bool {
    /// §7.5.5's keyword.
    const KEYWORD: &[u8] = b"startxref";
    if document.was_recovered() {
        return false;
    }
    let bytes = document.bytes();
    let mut window = 1_usize << 12;
    loop {
        // From the end, since the keyword is in the last bytes of nearly every file.
        let tail = bytes.read(bytes.len().saturating_sub(window)..bytes.len());
        let last = tail
            .windows(KEYWORD.len())
            .rposition(|candidate| candidate == KEYWORD);
        match last {
            Some(at) => return holds_an_object(tail.get(at..).unwrap_or_default()),
            None if window >= bytes.len() => return false,
            None => window = window.saturating_mul(4),
        }
    }
}

/// Whether `bytes` hold the beginning of an indirect object: two numbers and `obj` (§7.3.10).
fn holds_an_object(bytes: &[u8]) -> bool {
    bytes
        .split(|byte| matches!(byte, b'\n' | b'\r'))
        .any(|line| {
            let mut words = line
                .split(u8::is_ascii_whitespace)
                .filter(|word| !word.is_empty());
            let mut number = || {
                words
                    .next()
                    .is_some_and(|word| word.iter().all(u8::is_ascii_digit))
            };
            number() && number() && words.next().is_some_and(|word| word.starts_with(b"obj"))
        })
}

/// The walk behind [`signatures`], [`signature_walk_was_cut`], [`places_not_signed`] and
/// [`signature_widgets`].
fn collected(document: &Document) -> Collected {
    let Ok(catalog) = document.catalog() else {
        return Collected::default();
    };
    let form = document.get_key(&catalog, "AcroForm");
    let Some(form) = form.as_dict() else {
        return Collected::default();
    };
    let fields = document.get_key(form, "Fields");
    let Some(fields) = fields.as_array().map(<[Object]>::to_vec) else {
        return Collected::default();
    };
    let mut found = Collected::default();
    for field in &fields {
        collect(document, field, Above::default(), &mut found, 0);
    }
    found
}

/// What the walk of the form's signature fields gathered.
#[derive(Debug, Default)]
struct Collected {
    /// The signatures, in the order their fields are met.
    signatures: Vec<Signature>,
    /// The fields entered, each once.
    seen: std::collections::BTreeSet<ObjectId>,
    /// The `/Kids` arrays of their own entered, each once below a signature field and once below
    /// another: any number of fields may name one.
    arrays: std::collections::BTreeSet<(ObjectId, bool)>,
    /// The widgets of the signature fields.
    widgets: Vec<SignatureWidget>,
    /// How many bytes the file's own strings take in [`Self::signatures`].
    octets: usize,
    /// The signature fields with no signature in them.
    unsigned: usize,
    /// Whether the form holds more than was walked.
    cut: bool,
}

/// What a field takes over from the one above it: Table 226 makes `/FT` and `/V` inheritable
/// (§12.7.4.1).
#[derive(Debug, Clone, Copy, Default)]
struct Above {
    /// Whether it is a signature field.
    signs: bool,
    /// The place of its signature in [`Collected::signatures`].
    signature: Option<usize>,
}

/// One level of the field walk, gathering the `/V` of every signature field.
fn collect(document: &Document, field: &Object, above: Above, found: &mut Collected, depth: usize) {
    if let Some(id) = field.as_reference()
        && found.seen.contains(&id)
    {
        return;
    }
    if found.signatures.len() >= MAX_SIGNATURES || found.octets > MAX_SIGNATURE_OCTETS {
        found.cut = true;
        return;
    }
    found.seen.extend(field.as_reference());
    let resolved = document.resolve(field);
    let Some(dict) = resolved.as_dict() else {
        return;
    };
    let signs = match document.get_key(dict, "FT") {
        Object::Name(kind) => kind.as_bytes() == b"Sig",
        // A field the array names while its parent stands outside the form states its type there.
        _ => {
            above.signs
                || (depth == 0
                    && crate::revision::field_type(document, dict).as_deref() == Some("Sig"))
        }
    };
    let signature = signs
        .then(|| {
            let value = document.get_key(dict, "V");
            read(document, value.as_dict()?)
        })
        .flatten();
    // §12.7.4.1: a kid without a partial name is a widget of the field above and no field.
    if signs && signature.is_none() && (depth == 0 || dict.get("T").is_some()) {
        let names_fields = document
            .get_key(dict, "Kids")
            .as_array()
            .unwrap_or_default()
            .iter()
            .any(|kid| {
                let kid = document.resolve(kid);
                kid.as_dict().is_some_and(|kid| kid.get("T").is_some())
            });
        found.unsigned = found.unsigned.saturating_add(usize::from(!names_fields));
    }
    let mut held = above.signature.filter(|_| dict.get("V").is_none());
    if let Some(signature) = signature {
        // Many dictionaries may name one string, and each signature holds its own copy.
        found.octets = found.octets.saturating_add(signature.octets());
        if found.octets > MAX_SIGNATURE_OCTETS && !found.signatures.is_empty() {
            found.cut = true;
            return;
        }
        held = Some(found.signatures.len());
        found.signatures.push(signature);
    }
    if signs
        && let Some(widget) = field.as_reference()
        && document
            .get_key(dict, "Subtype")
            .as_name()
            .is_some_and(|subtype| subtype.as_bytes() == b"Widget")
    {
        found.widgets.push(SignatureWidget {
            widget,
            signature: held,
        });
    }
    let kids = document.get_key(dict, "Kids");
    if depth >= MAX_FIELD_DEPTH {
        found.cut |= !kids.as_array().unwrap_or_default().is_empty();
        return;
    }
    if let Some(Object::Reference(array)) = dict.get("Kids")
        && !found.arrays.insert((*array, signs))
    {
        return;
    }
    for kid in kids.as_array().unwrap_or_default() {
        let above = Above {
            signs,
            signature: held,
        };
        collect(document, kid, above, found, depth.saturating_add(1));
    }
}

/// Reads one Table 255 signature dictionary.
///
/// `None` where the dictionary states no `/ByteRange` *and* no `/Contents`, which is a field
/// that has been prepared for a signature and not signed — the common shape in an unsigned form.
#[must_use]
pub fn read(document: &Document, dict: &Dictionary) -> Option<Signature> {
    if !states_a_signature(dict) {
        return None;
    }
    let text = |key: &str| match document.get_key(dict, key) {
        Object::String(bytes) => Some(pdf_syntax::text_string(&bytes)),
        _ => None,
    };
    let name = |key: &str| {
        document
            .get_key(dict, key)
            .as_name()
            .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
    };
    Some(Signature {
        timestamp: name("Type").as_deref() == Some("DocTimeStamp"),
        handler: name("Filter"),
        sub_filter: name("SubFilter"),
        byte_range: byte_range(document, dict),
        contents: match document.get_key(dict, "Contents") {
            Object::String(bytes) => bytes.to_vec(),
            _ => Vec::new(),
        },
        certificate_chain: dict.get("Cert").is_some(),
        chain: chain(document, dict),
        name: text("Name"),
        signed_at: text("M"),
        location: text("Location"),
        reason: text("Reason"),
        contact: text("ContactInfo"),
        changes: changes(document, dict),
        certification: has_transform(document, dict, b"DocMDP"),
        format_version: document.get_key(dict, "V").as_integer(),
        indirect_values: indirect_values(dict),
        reference_digests: reference_digests(document, dict),
    })
}

/// Whether [`read`] finds a signature in `dict`, asked without copying its value.
fn states_a_signature(dict: &Dictionary) -> bool {
    dict.get("ByteRange").is_some() || dict.get("Contents").is_some()
}

/// Which form fields an `/Action` and `/Fields` pair names — Table 236's, and Table 259's.
///
/// **One type for two tables, because the standard makes them copies of each other.** §12.8.2.4
/// says so outright about the writer's obligation:
///
/// > The Action and Fields entries in the transform parameters dictionary shall be copied from
/// > the corresponding fields in the signature field lock dictionary.
///
/// So Table 236's signature field lock (§12.7.5.5) and Table 259's `FieldMDP` transform parameters
/// (§12.8.2.4) state the same three actions over the same array of names. What differs is what
/// each *means* — a lock is a prohibition on a reader and a transform is a statement about what
/// invalidates a signature — and that difference lives in `pdf_model::restriction::Restriction`,
/// where a person is told which of the two applies. A second enum with the same three variants
/// would have claimed a distinction the vocabulary does not have.
///
/// **Neither table's action values are in `doc/md/`** — the conversion drops the list inside the
/// `/Action` row's cell, exactly where `doc/HANDOVER.md` says to expect a loss: Table 236 is left
/// with "\[t]he value shall be one of the following:" and nothing following it, and Table 259 with
/// "Valid values shall be: All All form fields." and the other two gone. Both readings below are
/// `pdftotext -layout` over `doc/ISO_32000-2_sponsored_EC3.pdf`, which is the check that file
/// names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldSelection {
    /// `/Action /All`: "All fields in the document" (Table 236), "All form fields" (Table 259).
    All,
    /// `/Action /Include`: "All fields specified in Fields", "Only those form fields specified in
    /// Fields".
    Include(Vec<String>),
    /// `/Action /Exclude`: "All fields except those specified in Fields", "Only those form fields
    /// not specified in Fields".
    Exclude(Vec<String>),
}

impl FieldSelection {
    /// Whether this selection names the field with this fully qualified name (§12.7.4.2).
    ///
    /// Table 236's `/Fields` asks only for an array of text strings containing field names, as
    /// Table 259's printed cell did, and §12.7.4.2's fully qualified name is the only name in the
    /// clause that identifies a field uniquely — a partial name repeats across the tree, and
    /// covering every `Total` in a document because one was named would refuse edits the file
    /// never asked to refuse.
    ///
    /// **For Table 259 that is no longer an argument but the entry's own words, and this tree had
    /// never read the erratum that says so.** Errata Collection 3's Issue #33 inserts "fully
    /// qualified" and a reference to §12.7.4.2 into the `/Fields` row of the `FieldMDP` transform
    /// parameters dictionary, so what §12.8.2.4 requires is an array of text strings containing
    /// fully qualified field names. Table 236's identically worded row in §12.7.5.5 gains no such
    /// insertion, so this reading is *required* for the transform and remains the argument above
    /// for the lock — one function, two footings, and the weaker of them is the one to keep
    /// reasoning from. `spec-errata check` cannot see either caret, both being an insertion with
    /// nothing struck out; `emit` files them under §12.8.3.1, which is the heading at the foot of
    /// Table 259's page.
    ///
    /// **The corpus agrees with the argument**, which it did not have to: the transform in
    /// `xfa_filled_imm1344e.pdf` states `form1[0].SignatureField3[0]`, and `pdf_model::form::fields`
    /// derives exactly that string as the fully qualified name of the document's one field.
    #[must_use]
    pub fn covers(&self, field: &str) -> bool {
        match self {
            Self::All => true,
            Self::Include(names) => names.iter().any(|name| name == field),
            Self::Exclude(names) => !names.iter().any(|name| name == field),
        }
    }
}

/// One §12.8.2.4 transform method, as the two tables that describe it state it.
///
/// Table 259 says *which fields* — [`Self::selection`] — and Table 256 says *which object the
/// analysis runs on*. They are one type because a transform that stated only one of them would be
/// scoped by nothing: §12.8.2.1's sentence is that "\[t]ransform methods, along with transform
/// parameters, shall determine which objects are included and excluded in revision comparison",
/// and it takes both halves to determine anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldMdp {
    /// Table 259's `/Action` with its `/Fields`: which form fields the transform covers.
    pub selection: FieldSelection,
    /// Table 256's `/Data`, as the reference the entry requires it to be. §12.8.1's table:
    ///
    /// > (Required when TransformMethod is FieldMDP, shall be an indirect reference) An indirect
    /// > reference to the object in the document upon which the object modification analysis
    /// > should be performed. For transform methods other than FieldMDP , this object is
    /// > implicitly defined.
    ///
    /// **The last sentence is why this entry belongs to this transform alone.** `UR` and `DocMDP`
    /// have their object "implicitly defined", so there is nothing for a reader to read and no
    /// `/Data` for either to state; `FieldMDP` is the one method whose subject the file names.
    /// `None` where the file stated no `/Data`, or stated it as a direct object the entry's own
    /// "shall be an indirect reference" forbids — the difference between the two is not kept,
    /// because neither names an object and [`crate::revision::Comparison::against_field_mdp`]
    /// refuses on the absence rather than on its shape.
    pub data: Option<ObjectId>,
}

/// Every §12.7.5.5 lock a *signed* signature field in this document asserts.
///
/// The clause states the prohibition in prose rather than in Table 236, and the difference
/// matters: the table's own column says the fields "should be locked", while the sentence under
/// it is a `shall` about the lock dictionary, which —
///
/// > contains the names of form fields whose values shall no longer be changed after this
/// > signature has been signed.
///
/// **"\[A]fter this signature has been signed" is the condition, and it is the whole of why this
/// is read off a `/V` rather than off a `/Lock`.** An unsigned signature field carrying a `/Lock`
/// is an instruction to whatever will do the signing (§12.7.5.5's NOTE 1 — "information needed
/// later when the actual signing takes place"), and locks nothing in the meantime.
///
/// Table 236's `/P` is the same dictionary's other statement and is read by
/// [`field_lock_permissions`], because it is about the *document* rather than about the fields
/// this selection names — "\[t]he access permissions granted for this document".
///
/// Empty for a document with no form, no signature, or none whose signature field states a
/// `/Lock` — which is every one of the documents in the pdf.js corpus and the four under
/// `doc/corpora/`, counted by `signatures.rs::the_corpus_states_the_fields_one_signature_covers`.
/// §12.8.2.4's transform is the copy of this that a real producer *does* write.
#[must_use]
pub fn field_locks(document: &Document) -> Vec<FieldSelection> {
    let mut out = Vec::new();
    for_each_signed_field(document, |field, _signature| {
        if let Some(lock) = document.get_key(field, "Lock").as_dict()
            && let Some(lock) = read_selection(document, lock)
        {
            out.push(lock);
        }
    });
    out
}

/// §12.7.5.5's Table 236 `/P`: the permissions the signed signature fields of this document leave
/// in effect.
///
/// **The entry is a permission a reader owes, and it took reading the whole of it to see that.**
/// §12.7.5.5's own first sentence of the entry is what it is about —
///
/// > The access permissions granted for this document.
///
/// — and three of its later ones address a processor that *changes the file* rather than one
/// validating a signature: "The new permission applies to any incremental changes to the document
/// following the signature of which this key is part", "That is, permissions can be denied but not
/// added", and "If the document does not have an author signature, the initial permissions in
/// effect are those based on the number 3". This program makes exactly those incremental changes
/// (§7.5.6), so the entry binds it. The sentence that used to dispose of it — "absence of this key
/// shall result in no effect on signature validation rules" — says what an *absent* `/P` does not
/// do, and a sentence about absence does not describe what a present one states. ADR 1156, on
/// ADR 0502's measurement.
///
/// **What it is not is a refusal.** It reaches a reader as one `pdf_model::restriction::Restriction`
/// among six, so `CLAUDE.md`'s four levels decide what happens about it and the level every face
/// opens at is *off*. That is what makes reading an entry the standard states twice-facing safe to
/// do: nothing is withheld from anybody who did not ask for it to be.
///
/// **The values are Table 257's**, word for word bar two verbs, so [`Modification`] is the type
/// for both and `pdf_model::restriction` asks one question of either.
///
/// # How several are composed
///
/// §12.7.5.5, in the same entry:
///
/// > If MDP permission is already in effect from an earlier incremental save section or the
/// > original part of the document, the number shall specify permissions less than or equal to the
/// > permissions already in effect based on signatures earlier in the document.
///
/// — with "\[i]f the number specifies greater permissions than an MDP value already in effect, the
/// new number is ignored" saying what happens when it does not. A sequence in which each term is
/// taken only where it is no greater than what stands is a running minimum, and a running minimum
/// over a set is that set's minimum whatever order it was read in — so the document's own order,
/// which this walk does not promise, cannot change the answer. §12.8.2.2's `/DocMDP` is the other
/// MDP permission the sentence speaks of and it is asked separately, in
/// `pdf_model::restriction::asserted`, where the two compose the way §12.8.6 composes permissions:
/// each restriction refuses on its own.
///
/// A value outside 1..=3 states no level and is passed over rather than treated as the strictest,
/// which is the reading [`Modification::Unknown`] already gets one clause over: refusing on a
/// number the table does not define would let a malformed integer lock a document a person is
/// entitled to change.
///
/// `None` where no signed signature field states a `/Lock` with a `/P` in it — the condition is
/// [`field_locks`]'s, for its reason: the dictionary belongs to "the signature of which this key
/// is part", so an unsigned field's `/Lock` states a permission nobody has yet granted.
#[must_use]
pub fn field_lock_permissions(document: &Document) -> Option<Modification> {
    let mut least: Option<i64> = None;
    for_each_signed_field(document, |field, _signature| {
        if let Some(level) = lock_level(document, field) {
            least = Some(least.map_or(level, |standing: i64| standing.min(level)));
        }
    });
    match least? {
        1 => Some(Modification::None),
        2 => Some(Modification::FormFilling),
        // The range above is what leaves three values, and 3 is the third of them.
        _ => Some(Modification::FormFillingAndAnnotation),
    }
}

/// §12.7.5.5's Table 236 `/P` that binds `signature` itself: the level its own field's `/Lock`
/// states, where §12.7.5.5 does not have it ignored (review 2387 Y30, ADR 5669).
///
/// [`field_lock_permissions`] answers for the document, which is what this reader may change; this
/// answers for one signature, because the entry's values are about *that* signature's validity —
///
/// > 1 No changes to the document are permitted; any change to the document shall invalidate the
/// > signature.
///
/// — and "\[t]he new permission applies to any incremental changes to the document following the
/// signature of which this key is part".
///
/// **A level greater than one already in effect is `None`.** The same entry:
///
/// > If MDP permission is already in effect from an earlier incremental save section or the
/// > original part of the document, the number shall specify permissions less than or equal to the
/// > permissions already in effect based on signatures earlier in the document.
///
/// and "\[i]f the number specifies greater permissions than an MDP value already in effect, the
/// new number is ignored". Asked of the revision `signature` signed, every other signed field and
/// the `/DocMDP` certification there are earlier in the document than this one, so what is in
/// effect is the least of their levels; an ignored number states nothing about this signature,
/// and the earlier signature that set the stricter level is judged by its own.
///
/// `None` as well where the field states no `/Lock`, no `/P`, or a `/P` outside 1..=3 — the reading
/// [`field_lock_permissions`] gives such a value, for its reason — and Table 236's own "absence of
/// this key shall result in no effect on signature validation rules".
#[must_use]
pub fn field_lock_of(document: &Document, signature: &Signature) -> Option<Modification> {
    let mut own: Option<i64> = None;
    let mut in_effect: Option<i64> = permissions(document).doc_mdp.and_then(|level| match level {
        Modification::None => Some(1),
        Modification::FormFilling => Some(2),
        Modification::FormFillingAndAnnotation => Some(3),
        Modification::Unknown(_) => None,
    });
    for_each_signed_field(document, |field, dict| {
        let Some(level) = lock_level(document, field) else {
            return;
        };
        if is_the_dictionary_of(document, dict, signature) {
            // Two fields holding one signature each lock it, and the stricter lock binds.
            own = Some(own.map_or(level, |other: i64| other.min(level)));
        } else {
            in_effect = Some(in_effect.map_or(level, |standing| standing.min(level)));
        }
    });
    let own = own?;
    if in_effect.is_some_and(|standing| own > standing) {
        return None;
    }
    match own {
        1 => Some(Modification::None),
        2 => Some(Modification::FormFilling),
        // `lock_level` answers only 1..=3, and 3 is the third of them.
        _ => Some(Modification::FormFillingAndAnnotation),
    }
}

/// Table 236's `/P` of `field`'s `/Lock`, where it is one of the entry's three values.
fn lock_level(document: &Document, field: &Dictionary) -> Option<i64> {
    let lock = document.get_key(field, "Lock");
    let level = document.get_key(lock.as_dict()?, "P").as_integer()?;
    (1..=3).contains(&level).then_some(level)
}

/// The Table 256 `/TransformMethod` names this document states, each once, ascending.
///
/// §12.8.1's table gives the entry:
///
/// > (Required) The name of the transform method (see 12.8.2, "Transform methods") that shall
/// > guide the modification analysis that takes place when the signature is validated.
///
/// The names are handed back as the file spells them rather than as an enumeration, because the
/// entry's value list is the standard's and a file may state a fourth: a census that folded an
/// unknown name into "other" would hide the one document worth looking at. The condition is
/// [`field_locks`]'s and for its reason — a `/Reference` on a signature nobody made guides no
/// analysis.
///
/// **A set rather than a list**, because the two routes below reach one signature dictionary
/// twice: §12.8.1 requires a certification signature's dictionary to "be the value of a signature
/// field", and §12.8.6's `/DocMDP` then points at that same object. What a caller can ask of this
/// is which methods a document names, which is the question either route answers the same way.
///
/// **§12.8.6's two entries are walked beside the form tree, and leaving them out made this
/// instrument blind to a whole transform method.** A usage rights signature is the one "referred
/// to from the UR3 entry in the permissions dictionary", and in every document that states one it
/// is reached from there rather than from a signature field — so a walk over the form alone
/// counted `UR` at zero over ninety thousand documents and the zero was the walk's, not the
/// world's (trap 13).
#[must_use]
pub fn transform_methods(document: &Document) -> Vec<String> {
    let mut out = std::collections::BTreeSet::new();
    let mut read_methods = |signature: &Dictionary| {
        let references = document.get_key(signature, "Reference");
        let Some(references) = references.as_array().map(<[Object]>::to_vec) else {
            return;
        };
        for reference in references.iter().take(MAX_INDIRECT_VALUES) {
            let resolved = document.resolve(reference);
            let Some(reference) = resolved.as_dict() else {
                continue;
            };
            if let Some(method) = document.get_key(reference, "TransformMethod").as_name() {
                out.insert(String::from_utf8_lossy(method.as_bytes()).into_owned());
            }
        }
    };
    for_each_signed_field(document, |_field, signature| read_methods(signature));
    if let Ok(catalog) = document.catalog() {
        let perms = document.get_key(&catalog, "Perms");
        if let Some(perms) = perms.as_dict() {
            for key in ["DocMDP", "UR3", "UR"] {
                if let Some(signature) = document.get_key(perms, key).as_dict() {
                    read_methods(signature);
                }
            }
        }
    }
    out.into_iter().collect()
}

/// Every §12.8.2.4 `FieldMDP` transform a *signed* signature field's signature states.
///
/// > The FieldMDP transform method shall be used to detect changes to the values of a list of
/// > form fields.
///
/// **The same fields as [`field_locks`], stated in the other of the two places the standard puts
/// them**, and a document can state either without the other. §12.8.2.4 makes the transform a
/// copy of the field lock when a writer creates the signature, but the lock lives in the *field*
/// dictionary while the transform lives inside the signature — which the clause's NOTE says is
/// why the copy exists at all:
///
/// > This copying is done because all objects in a signature dictionary are direct objects if the
/// > dictionary contains a byte range signature. Therefore, the transform parameters dictionary
/// > cannot reference the signature field lock dictionary indirectly.
///
/// So a reader that consulted only §12.7.5.5's `/Lock` would miss what a signature says about
/// itself — and the transform is the copy inside the signed byte range, where a later incremental
/// update cannot quietly drop it.
///
/// **§12.8.2.2.2's comparison is `pdf_signature::revision`'s**, which "`FieldMDP` signatures shall
/// be validated in a similar manner to", and Table 256's `/Data` is what scopes it — "\[a]n
/// indirect reference to the object in the document upon which the object modification analysis
/// should be performed" — so it is carried beside the selection rather than dropped.
/// [`crate::revision::Comparison::against_field_mdp`] is what performs the analysis it names.
///
/// The condition is the same one [`field_locks`] applies — a signature that has been signed —
/// and for the same reason: a `/Reference` on a signature nobody made covers nothing.
///
/// **The whole `/Reference` array is read rather than the first entry of it**, which is what the
/// corpus's one certification signature turns out to need: `xfa_filled_imm1344e.pdf` states two
/// signature reference dictionaries on one signature, a `DocMDP` and a `FieldMDP`, and this tree
/// read only the first for its whole life. §12.8.2.1's plural is the clause behind that —
/// "\[t]ransform methods, along with transform parameters, shall determine which objects are
/// included and excluded in revision comparison".
#[must_use]
pub fn field_mdp(document: &Document) -> Vec<FieldMdp> {
    let mut out = Vec::new();
    for_each_signed_field(document, |_field, signature| {
        field_mdp_stated(document, signature, &mut out);
    });
    out
}

/// The `FieldMDP` transforms one signature dictionary's `/Reference` states, added to `out`.
fn field_mdp_stated(document: &Document, signature: &Dictionary, out: &mut Vec<FieldMdp>) {
    let references = document.get_key(signature, "Reference");
    for reference in references.as_array().unwrap_or_default() {
        let resolved = document.resolve(reference);
        let Some(reference) = resolved.as_dict() else {
            continue;
        };
        let is_field_mdp = document
            .get_key(reference, "TransformMethod")
            .as_name()
            .is_some_and(|method| method.as_bytes() == b"FieldMDP");
        if is_field_mdp
            && let Some(parameters) = document.get_key(reference, "TransformParams").as_dict()
            && let Some(selection) = read_selection(document, parameters)
        {
            out.push(FieldMdp {
                selection,
                data: reference.get("Data").and_then(Object::as_reference),
            });
        }
    }
}

/// The `FieldMDP` transforms `signature` itself states, in the order its `/Reference` array
/// gives them.
///
/// [`field_mdp`] answers for the whole document, which is what stops this reader editing a locked
/// field; detection is per signature, because §12.8.2.4's sentence is about one recipient's:
/// "any modifications to specific form fields shall invalidate that recipient's signature"
/// (review 2319 G02).
#[must_use]
pub fn field_mdp_of(document: &Document, signature: &Signature) -> Vec<FieldMdp> {
    let mut out = Vec::new();
    if let Some(dict) = dictionary_of_signature(document, signature) {
        field_mdp_stated(document, &dict, &mut out);
    }
    out
}

/// §12.8.2.2's level `signature` states in `document`: the `/P` of the `DocMDP` transform in its
/// own `/Reference`, read from the dictionary that is the value of a signature field or that
/// §12.8.6's `/Perms` names in `/DocMDP`.
///
/// What makes a signature a certification is its own transform — §12.8.1 requires the
/// certification signature's dictionary to hold a signature reference dictionary with the
/// `DocMDP` transform method — and the permissions dictionary only adds prevention to it, so a
/// signature that states the transform is ranked whether or not `/Perms` names it. Asked of the
/// **revision the signature signed** (`revision::Comparison::signed_revision`), this is the level
/// the author certified, which no later update can lift or loosen (review 2387 Y02, ADR 4058).
#[must_use]
pub fn certification(document: &Document, signature: &Signature) -> Option<Modification> {
    modification(document, &dictionary_of_signature(document, signature)?)
}

/// Whether `dict` is the dictionary of `signature` ([`Signature::is_the_same_signature_as`]).
fn is_the_dictionary_of(document: &Document, dict: &Dictionary, signature: &Signature) -> bool {
    read(document, dict).is_some_and(|read| read.is_the_same_signature_as(signature))
}

/// The dictionary of `signature` in `document`: a signature field's value, one §12.8.6's
/// permissions dictionary names, or the object whose bytes the range's hole lies in.
///
/// The last is for the revision the signature signed, where the hole is where the signer wrote
/// `/Contents` (§12.8.1): a dictionary no walk of the form reaches is found by where it is.
fn dictionary_of_signature(document: &Document, signature: &Signature) -> Option<Dictionary> {
    let mut found = None;
    for_each_signed_field(document, |_field, dict| {
        if found.is_none() && is_the_dictionary_of(document, dict, signature) {
            found = Some(dict.clone());
        }
    });
    if found.is_some() {
        return found;
    }
    let is_it = |dict: &Dictionary| is_the_dictionary_of(document, dict, signature);
    if let Some((_, dict)) = named_in_permissions(document)
        .into_iter()
        .find(|(_, dict)| is_it(dict))
    {
        return Some(dict);
    }
    let hole = match covered_by(&signature.byte_range).first() {
        Some(&(start, size)) => usize::try_from(start.saturating_add(size)).ok()?,
        None => return None,
    };
    let around = document
        .xref()
        .object_numbers()
        .filter_map(|number| match document.xref().location(number)? {
            Location::Offset(at) if at <= hole => Some((at, number)),
            _ => None,
        })
        .max()?
        .1;
    let object = document.get(document.defined_id(around));
    object.as_dict().filter(|dict| is_it(dict)).cloned()
}

/// `signature` as `document` states it, with the name, the reason, the time and the transforms
/// that state gives it.
///
/// Asked of the revision the signature signed ([`crate::revision::signed_revision`]), this is
/// what the signer wrote: that dictionary lies inside the signed range, and one an update wrote
/// again does not (§12.8.1).
#[must_use]
pub fn as_stated_in(document: &Document, signature: &Signature) -> Option<Signature> {
    read(document, &dictionary_of_signature(document, signature)?)
}

/// The signature dictionaries §12.8.6's `/Perms` names, with the object each is where it is one.
fn named_in_permissions(document: &Document) -> Vec<(Option<u32>, Dictionary)> {
    let Ok(catalog) = document.catalog() else {
        return Vec::new();
    };
    let perms = document.get_key(&catalog, "Perms");
    let Some(perms) = perms.as_dict() else {
        return Vec::new();
    };
    ["DocMDP", "UR3", "UR"]
        .into_iter()
        .filter_map(|key| {
            Some((
                perms.get(key)?.as_reference().map(|id| id.number),
                document.get_key(perms, key).as_dict()?.clone(),
            ))
        })
        .collect()
}

/// What makes a signature that signature and no other ([`Signature::is_the_same_signature_as`]):
/// its octets, and what they were taken over.
///
/// The octets are the document's own and are shared with it, so any number of fields and
/// dictionaries that name one value cost no copy of it.
#[derive(Debug)]
pub(crate) struct Value {
    /// Table 255's `/Contents`, never empty.
    contents: std::sync::Arc<[u8]>,
    /// Table 255's `/ByteRange`, as [`covered_by`] writes it.
    covered: Vec<(u64, u64)>,
    /// Whether the dictionary's `/Type` is §12.8.5's `DocTimeStamp`.
    pub(crate) timestamp: bool,
}

impl Value {
    /// The value a signature dictionary holds; `None` for one with no octets, which is a field
    /// prepared for a signature.
    pub(crate) fn of(document: &Document, dict: &Dictionary) -> Option<Self> {
        let Object::String(contents) = document.get_key(dict, "Contents") else {
            return None;
        };
        (!contents.is_empty()).then(|| Self {
            contents,
            covered: covered_by(&byte_range(document, dict)),
            timestamp: document
                .get_key(dict, "Type")
                .as_name()
                .is_some_and(|kind| kind.as_bytes() == b"DocTimeStamp"),
        })
    }

    /// The octets it covers and the octets it is, which are what [`Self::is`] compares.
    pub(crate) fn identity(&self) -> (&[(u64, u64)], &std::sync::Arc<[u8]>) {
        (&self.covered, &self.contents)
    }

    /// Whether it names the bytes it is over, which Table 255 requires of every signature that is a
    /// field's value.
    pub(crate) fn covers_something(&self) -> bool {
        !self.covered.is_empty()
    }

    /// Whether `other` is this signature.
    pub(crate) fn is(&self, other: &Self) -> bool {
        self.covered == other.covered
            && (std::sync::Arc::ptr_eq(&self.contents, &other.contents)
                || self.contents == other.contents)
    }
}

/// Every signature `document` holds, in a field or in §12.8.6's permissions dictionary, each once,
/// and the objects their dictionaries are where they are objects.
pub(crate) fn held(document: &Document) -> (Vec<Value>, std::collections::BTreeSet<u32>) {
    let mut values: Vec<Value> = Vec::new();
    let mut objects = std::collections::BTreeSet::new();
    let mut keep = |number: Option<u32>, dict: &Dictionary| {
        if let Some(value) = Value::of(document, dict)
            && number.is_none_or(|number| objects.insert(number))
            && !values.iter().any(|held| held.is(&value))
        {
            values.push(value);
        }
    };
    for_each_signed_field(document, |field, dict| {
        let number = field.get("V").and_then(Object::as_reference);
        keep(number.map(|id| id.number), dict);
    });
    for (number, dict) in named_in_permissions(document) {
        keep(number, &dict);
    }
    (values, objects)
}

/// Every signature field in this document that **has been signed**, as its field dictionary and
/// the signature dictionary that signed it.
///
/// The test for "is a signature field" is that its `/V` is a signature dictionary this crate can
/// read, rather than Table 226's `/FT /Sig`: §12.7.4.1 makes `/FT` inheritable, so a kid that
/// states none is not thereby a different kind of field — and the two clauses that call this both
/// condition on the signature existing rather than on the field's type.
///
/// **The walk is not gated on Table 225's `/SigFlags`**, as [`signatures`] is not: a clear bit
/// states nothing about the fields, and a document that under-describes itself would otherwise
/// escape a restriction it wrote down.
fn for_each_signed_field(document: &Document, mut visit: impl FnMut(&Dictionary, &Dictionary)) {
    let Ok(catalog) = document.catalog() else {
        return;
    };
    let form = document.get_key(&catalog, "AcroForm");
    let Some(form) = form.as_dict() else {
        return;
    };
    let fields = document.get_key(form, "Fields");
    let Some(fields) = fields.as_array().map(<[Object]>::to_vec) else {
        return;
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut visited = 0usize;
    for field in &fields {
        walk_signed_fields(document, field, &mut visit, &mut seen, &mut visited, 0);
    }
}

/// One level of [`for_each_signed_field`]'s walk.
fn walk_signed_fields(
    document: &Document,
    field: &Object,
    visit: &mut impl FnMut(&Dictionary, &Dictionary),
    seen: &mut std::collections::BTreeSet<ObjectId>,
    visited: &mut usize,
    depth: usize,
) {
    if *visited >= MAX_SIGNATURES {
        return;
    }
    if let Some(id) = field.as_reference()
        && !seen.insert(id)
    {
        return;
    }
    let resolved = document.resolve(field);
    let Some(dict) = resolved.as_dict() else {
        return;
    };
    if let Some(value) = document.get_key(dict, "V").as_dict()
        && states_a_signature(value)
    {
        *visited = visited.saturating_add(1);
        visit(dict, value);
    }
    if depth >= MAX_FIELD_DEPTH {
        return;
    }
    // An array of its own that any number of fields name is entered for the first of them; an
    // object number names one object, so it is no field entered before.
    if let Some(&Object::Reference(array)) = dict.get("Kids")
        && !seen.insert(array)
    {
        return;
    }
    if let Some(kids) = document
        .get_key(dict, "Kids")
        .as_array()
        .map(<[Object]>::to_vec)
    {
        for kid in &kids {
            walk_signed_fields(document, kid, visit, seen, visited, depth.saturating_add(1));
        }
    }
}

/// An `/Action` and `/Fields` pair, or `None` where the dictionary states neither usefully.
///
/// `/Action` is "(Required)" in both Table 236 and Table 259, and its three values are the whole
/// of either table's vocabulary, so a name that is none of them states nothing the clause defines
/// and is not guessed at: an unrecognised action that fell back to `All` would close a document's
/// every field on a word the standard does not use. `Include` and `Exclude` need `/Fields` — "(Required if the
/// value of Action is Include or Exclude)" — and an `Include` with none names no field, which is
/// a selection over nothing.
fn read_selection(document: &Document, dict: &Dictionary) -> Option<FieldSelection> {
    let action = document.get_key(dict, "Action");
    let action = action.as_name()?;
    let names = || {
        document
            .get_key(dict, "Fields")
            .as_array()
            .map_or_default(|fields| {
                fields
                    .iter()
                    .map(|field| document.resolve(field))
                    .filter_map(|field| match field {
                        Object::String(bytes) => Some(pdf_syntax::text_string(&bytes)),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            })
    };
    match action.as_bytes() {
        b"All" => Some(FieldSelection::All),
        b"Include" => Some(FieldSelection::Include(names())),
        b"Exclude" => Some(FieldSelection::Exclude(names())),
        _ => None,
    }
}

/// §12.8.6's `/Perms`, with the `/P` level behind its `/DocMDP`.
#[must_use]
pub fn permissions(document: &Document) -> Permissions {
    let Ok(catalog) = document.catalog() else {
        return Permissions::default();
    };
    let perms = document.get_key(&catalog, "Perms");
    let Some(perms) = perms.as_dict() else {
        return Permissions::default();
    };
    let doc_mdp = document.get_key(perms, "DocMDP");
    let ur3 = document.get_key(perms, "UR3");
    Permissions {
        doc_mdp: doc_mdp
            .as_dict()
            .and_then(|signature| modification(document, signature)),
        usage_rights: ur3
            .as_dict()
            .and_then(|signature| usage_rights(document, signature)),
        usage_rights_signature: ur3.as_dict().and_then(|dict| read(document, dict)),
        doc_mdp_signature: doc_mdp.as_dict().and_then(|dict| read(document, dict)),
    }
}

/// What earlier revisions of a file hold that its current one does not: the signatures they name, and
/// what a signed one's security store held.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EarlierSignatures {
    /// Each once, the oldest revision's first, as the first revision that names it states it.
    pub signatures: Vec<Signature>,
    /// The usage rights signatures of the revisions that nothing leads back to, which
    /// [`usage_rights_signatures`] does not reach.
    pub usage_rights: Vec<Signature>,
    /// Whether a revision was left unread, so that one more may be there.
    pub cut: bool,
    /// What the security store of a signed revision, or of one after it, held and the current one's does
    /// not (§12.8.4.3).
    pub store: StoreLosses,
}

/// How many fields and signatures [`earlier_signatures`] walks over all of a file's revisions, one
/// signature counted as [`A_SIGNATURE_READ`] fields.
const MAX_EARLIER_FIELDS: usize = 1 << 18;

/// What reading one signature and looking for it among those found counts as, in fields walked.
const A_SIGNATURE_READ: usize = 16;

/// Every signature the form or the `/DocMDP` of an earlier revision of `document` names, and neither
/// its current form nor its current `/Perms` does.
///
/// §7.5.6 leaves the bytes of every revision in the file, so an update that writes the catalog
/// without `/AcroForm` and `/Perms`, or a field with another `/V`, takes nobody's signature out of
/// it: §12.8.2.2.2 compares the document "as signed" with what it is now, and a certification that is
/// not listed is compared with nothing. [`usage_rights_signatures`] is the same for `/UR3`.
///
/// The revisions are those the cross-reference chain leads through and those it does not
/// (`unlinked`): an update whose trailer leaves out `/Prev`, or names an older section than the last,
/// hides a revision from the chain and not from the file (ADR 10439).
///
/// **What it costs is what the file says of itself** ([`states_an_earlier_revision`]): a file of one
/// revision that names no signature is asked nothing but the few kilobytes that function reads,
/// whatever its length (ADR 10466). One with an update costs a walk of the chain
/// (`Document::each_revision`) and the form of each revision, up to a bound over all of them. One that
/// shows a revision its chain does not come to is looked through, once and up to
/// `MAX_LOOKED_THROUGH` ([`EarlierSignatures::cut`]); and so is one that names a signature, whose
/// every octet signed is digested for the same report. Nothing on the launch path asks.
#[must_use]
pub fn earlier_signatures(document: &Document) -> EarlierSignatures {
    let mut named = signatures(document);
    let permissions_now = permissions(document);
    let is_signed = !named.is_empty()
        || permissions_now.doc_mdp_signature.is_some()
        || permissions_now.usage_rights_signature.is_some();
    named.extend(permissions_now.doc_mdp_signature);
    let mut found = EarlierSignatures::default();
    let (mut walked, mut octets) = (0_usize, 0_usize);
    let hidden = if is_signed || passes_a_revision_by(document) {
        unlinked(document)
    } else {
        Unlinked::default()
    };
    found.cut = hidden.cut;
    let mut stores = store_losses::Stores::beside(document);
    // `is_signed` is whether a revision before this one is: what a store lost before anybody signed was
    // never part of a signed document.
    let mut look = |revision: &Document, is_signed: &mut bool, found: &mut EarlierSignatures| {
        if walked > MAX_EARLIER_FIELDS || octets > MAX_SIGNATURE_OCTETS {
            found.cut = true;
            return;
        }
        let held = collected(revision);
        found.cut |= held.cut;
        let read = held.signatures.len().saturating_mul(A_SIGNATURE_READ);
        walked = walked.saturating_add(held.seen.len()).saturating_add(read);
        octets = octets.saturating_add(held.octets);
        let permitted = permissions(revision);
        *is_signed |= !held.signatures.is_empty()
            || permitted.doc_mdp_signature.is_some()
            || permitted.usage_rights_signature.is_some();
        if *is_signed {
            stores.look(revision);
        }
        let certified = permitted.doc_mdp_signature;
        for signature in held.signatures.into_iter().chain(certified) {
            let is_known = named
                .iter()
                .chain(&found.signatures)
                .any(|known| known.is_the_same_signature_as(&signature));
            if is_known {
                continue;
            }
            if found.signatures.len() >= MAX_SIGNATURES {
                found.cut = true;
                return;
            }
            found.signatures.push(signature);
        }
    };
    for revision in hidden
        .ends
        .into_iter()
        .filter_map(|end| opened(document, end))
    {
        let mut is_signed = false;
        revision.each_revision(|revision| {
            look(revision, &mut is_signed, &mut found);
            if let Some(rights) = stated_usage_rights_signature(revision)
                && !found
                    .usage_rights
                    .iter()
                    .any(|kept| kept.is_the_same_signature_as(&rights))
            {
                found.usage_rights.push(rights);
            }
        });
    }
    if leads_to_an_earlier_revision(document) {
        let mut is_signed = false;
        document.each_revision(|revision| look(revision, &mut is_signed, &mut found));
    }
    found.store = stores.losses();
    found
}

/// Every revision's `/UR3` signature: those the cross-reference chain leads to, then those of `earlier`
/// revisions it does not.
#[must_use]
pub fn every_usage_rights_signature(
    earlier: &EarlierSignatures,
    document: &Document,
) -> Vec<Signature> {
    let mut found = usage_rights_signatures(document);
    for hidden in &earlier.usage_rights {
        if !found
            .iter()
            .any(|kept| kept.is_the_same_signature_as(hidden))
        {
            found.push(hidden.clone());
        }
    }
    found
}

/// Every signature `document`'s file holds, each once and in the one order every reader of them
/// counts by: those of the current form, those of `usage_rights`
/// ([`every_usage_rights_signature`]) and of the current `/DocMDP` that no field names, and last those
/// of `earlier` revisions alone.
#[must_use]
pub fn every_signature(
    permissions: &Permissions,
    usage_rights: &[Signature],
    earlier: &EarlierSignatures,
    document: &Document,
) -> Vec<Signature> {
    let mut found = signatures(document);
    for extra in usage_rights
        .iter()
        .chain(permissions.doc_mdp_signature.as_ref())
    {
        if !found
            .iter()
            .any(|listed| listed.is_the_same_signature_as(extra))
        {
            found.push(extra.clone());
        }
    }
    // One that is a usage rights signature as well is among those above.
    found.extend(earlier.signatures.iter().cloned());
    found
}

/// Whether `document`'s file says that it holds an earlier revision, so that [`earlier_signatures`]
/// has more to read than the file as it stands.
///
/// Asked before a report is made where commands are answered: it reads the form, `/Perms` and at most
/// `MAX_BESIDE` times `BESIDE_A_SECTION` octets, next to what opening the file read (ADR 10466).
#[must_use]
pub fn states_an_earlier_revision(document: &Document) -> bool {
    leads_to_an_earlier_revision(document) || passes_a_revision_by(document)
}

/// Whether the cross-reference chain of `document` comes to a revision before its last.
///
/// ISO 32000-2 §7.5.6 has an update's section "appended to the end of the file", so a section that
/// `/Prev` leads to is an earlier revision's where it stands before the one that names it. Of a
/// linearised file's two the one named stands after (§F.3.4), and both are one revision's.
fn leads_to_an_earlier_revision(document: &Document) -> bool {
    let sections = document.xref().section_offsets();
    // One rebuilt by a scan keeps no section, and what is left of its chain may still be walked.
    sections.is_empty()
        || sections
            .windows(2)
            .any(|pair| matches!(pair, [newer, older] if newer > older))
}

/// How many octets are read before the end of the file, its last section and each object that names a
/// signature ([`beside`]) for the end of a revision that the chain does not come to: `pdf_syntax`'s own
/// first look for a `startxref`.
const BESIDE_A_SECTION: usize = 2048;

/// Before how many places in the file that is read.
const MAX_BESIDE: usize = 24;

/// How many of the fields that a form lists itself are asked whether they are for a signature.
const MAX_FIELDS_BESIDE: usize = 1024;

/// Whether `document`'s file shows, where it was read to be opened, that it holds a revision its
/// cross-reference chain does not come to.
///
/// Three things show it (ADR 10466):
///
/// - a departure that the parser met: a chain that names a section and does not reach it, or a table
///   rebuilt by scanning;
/// - a document that says it is signed and names no signature ([`misses_a_signature`]);
/// - what §7.5.5 has at the end of every revision, a `startxref` and an offset, where the chain knows no
///   section at that offset: at the end of the file, just before the newest section, or just before one
///   of the objects by which a document names its signatures. An update that takes a signature out
///   writes one of those.
///
/// **An update made to hide a revision can keep clear of all three**, and is not looked for: telling it
/// from a file of one revision takes reading every octet of every file. A file that shows nothing is
/// not one that was never signed, and no sentence says so.
fn passes_a_revision_by(document: &Document) -> bool {
    let (file, table) = (document.bytes(), document.xref());
    if table.recovered_by_scan() || table.chain_cut() || misses_a_signature(document) {
        return true;
    }
    let sections = table.section_offsets();
    let objects = beside(document).into_iter().filter_map(|number| {
        let stated = match table.location(number)? {
            Location::InStream { stream, .. } => table.location(stream)?,
            stated => stated,
        };
        match stated {
            Location::Offset(at) => Some(at),
            _ => None,
        }
    });
    let ends: std::collections::BTreeSet<usize> = [Some(file.len()), sections.first().copied()]
        .into_iter()
        .flatten()
        .chain(objects)
        .collect();
    // The last of the file first: that is where an update stands.
    ends.into_iter().rev().take(MAX_BESIDE).any(|end| {
        let window = file.read(end.saturating_sub(BESIDE_A_SECTION)..end);
        RevisionEnd::all_in(&window).any(|(_, stated)| {
            let section = stated.section.saturating_add(document.offset_origin());
            !sections.contains(&section) && is_a_section(file, section)
        })
    })
}

/// Whether `document` says that it is signed, by an entry of its permissions dictionary (Table 263) or
/// by Table 225's `AppendOnly`, bit 2 of the form's `/SigFlags`, and no signature is found by either.
///
/// Such an entry is a reference, so an update that writes nothing but the object it names takes the
/// signature out and leaves the catalog as its signer wrote it.
fn misses_a_signature(document: &Document) -> bool {
    /// Table 225: "the document contains signatures that may be invalidated if the PDF file is saved".
    const APPEND_ONLY: i64 = 1 << 1;
    let Ok(catalog) = document.catalog() else {
        return false;
    };
    let named = permissions(document);
    let perms = document.get_key(&catalog, "Perms");
    let states = |key: &str| {
        perms
            .as_dict()
            .and_then(|perms| perms.get(key))
            .is_some_and(|entry| !entry.is_null())
    };
    let form = document.get_key(&catalog, "AcroForm");
    let flags = form
        .as_dict()
        .map_or(Object::Null, |form| document.get_key(form, "SigFlags"));
    states("DocMDP") && named.doc_mdp_signature.is_none()
        || states("UR3") && named.usage_rights_signature.is_none()
        || flags.as_integer().unwrap_or(0) & APPEND_ONLY != 0
            && named.doc_mdp_signature.is_none()
            && signatures(document).is_empty()
}

/// The objects by which `document` names its signatures, or would: its catalog, its permissions
/// dictionary with what that names, its form, and the signature fields that the form lists itself.
fn beside(document: &Document) -> std::collections::BTreeSet<u32> {
    let mut found = std::collections::BTreeSet::new();
    let mut note = |entry: Option<&Object>| {
        found.extend(entry.and_then(Object::as_reference).map(|id| id.number));
    };
    note(document.trailer().get("Root"));
    let Ok(catalog) = document.catalog() else {
        return found;
    };
    for key in ["Perms", "AcroForm"] {
        note(catalog.get(key));
    }
    if let Some(perms) = document.get_key(&catalog, "Perms").as_dict() {
        for key in ["DocMDP", "UR3"] {
            note(perms.get(key));
        }
    }
    let form = document.get_key(&catalog, "AcroForm");
    let fields = form
        .as_dict()
        .map_or(Object::Null, |form| document.get_key(form, "Fields"));
    let is_for_a_signature = |field: &&Object| {
        document.resolve(field).as_dict().is_some_and(|field| {
            matches!(document.get_key(field, "FT"), Object::Name(kind) if kind.as_bytes() == b"Sig")
        })
    };
    for field in fields
        .as_array()
        .unwrap_or_default()
        .iter()
        .take(MAX_FIELDS_BESIDE)
        .filter(is_for_a_signature)
        .take(MAX_BESIDE)
    {
        note(Some(field));
    }
    found
}

/// The revisions of a file that its cross-reference chain does not lead through.
#[derive(Debug, Default)]
struct Unlinked {
    /// Where each ends, the oldest first.
    ends: Vec<usize>,
    /// Whether there is more of the file, or are more ends of revisions in it, than was followed.
    cut: bool,
}

/// How many ends of revisions [`unlinked`] keeps to ask, the last of the file.
const MAX_ENDS: usize = 4096;

/// How many revisions outside the chain are opened. Each may be as long as the file.
const MAX_UNLINKED: usize = 64;

/// How many octets of a file [`unlinked`] looks through, the last of it.
const MAX_LOOKED_THROUGH: usize = 1 << 28;

/// Finds the end of each revision of `document`'s file that the chain of `/Prev` entries from its last
/// section passes by.
///
/// ISO 32000-2 §7.5.6 has an update leave the bytes before it "intact", so a revision that a later one
/// does not lead back to still ends where it ended, with the offset of its section (§7.5.5), and what
/// a signature there covers is as its signer left it. Whatever a later update writes or leaves out,
/// that end is among the octets signed and is not the update's to change (ADR 10467).
///
/// **The keyword `startxref` and an offset at which this file has a section are what end a revision**,
/// and not the end-of-file marker behind them, which readers do not ask for and a file may lack.
/// Offsets count from the header (§7.5.2). A linearised file's first section has a `startxref` that
/// says 0 (§F.3.4), and a PDF file embedded without a filter holds its own; neither states an offset
/// at which this file has a section. A revision whose own section is unreadable is not among these: a
/// signature over it covers a file nobody could open but by a scan, and is compared with nothing
/// ([`crate::revision::NotComparable::RecoveredByScan`]).
fn unlinked(document: &Document) -> Unlinked {
    let (file, limits) = (document.bytes(), document.limits());
    let sections = pdf_syntax::xref::sections(file, limits);
    let mut known: std::collections::BTreeSet<usize> =
        sections.iter().map(|section| section.offset).collect();
    known.extend(document.xref().section_offsets());
    let origin = if document.xref().recovered_by_scan() {
        // A table rebuilt by a scan counted from nowhere, and the revisions before it did not.
        file.read(0..1024)
            .windows(5)
            .position(|start| start == b"%PDF-")
            .unwrap_or(0)
    } else {
        document.offset_origin()
    };
    let ends = RevisionEnds::of(file);
    let mut found = Unlinked {
        ends: Vec::new(),
        cut: ends.cut,
    };
    let mut asked = 0_usize;
    for end in ends.last.iter().rev() {
        let section = end.section.saturating_add(origin);
        if known.contains(&section) || !is_a_section(file, section) {
            continue;
        }
        if asked >= MAX_UNLINKED {
            found.cut = true;
            break;
        }
        asked = asked.saturating_add(1);
        let Ok(prefix) = file.prefix(end.at) else {
            found.cut = true;
            continue;
        };
        let sections = pdf_syntax::xref::sections(&prefix, limits);
        if sections.first().is_none_or(|own| own.offset != section) {
            continue;
        }
        known.extend(sections.iter().map(|section| section.offset));
        found.ends.push(end.at);
    }
    found.ends.reverse();
    found
}

/// The first `end` bytes of `document`'s file as a document, where they are one as they stand.
fn opened(document: &Document, end: usize) -> Option<Document> {
    let revision = document
        .open_revision(document.bytes().prefix(end).ok()?)
        .ok()?;
    (!revision.was_recovered()).then_some(revision)
}

/// Whether the file has something at `offset` that may be a cross-reference section: the keyword of a
/// table or the number of a stream's object (§7.5.4, §7.5.8).
fn is_a_section(file: &FileBytes, offset: usize) -> bool {
    let here = file.read(offset..offset.saturating_add(16));
    let here = here.trim_ascii_start();
    here.starts_with(b"xref") || here.first().is_some_and(u8::is_ascii_digit)
}

/// Where a revision ends by its own word: a `startxref`, its offset, and the end-of-file marker where
/// one follows (§7.5.5).
#[derive(Debug, Clone, Copy)]
struct RevisionEnd {
    /// Where the revision stops, its last end-of-line marker included.
    at: usize,
    /// The offset stated; 0 in a linearised file's first section (§F.3.4).
    section: usize,
}

impl RevisionEnd {
    /// The keyword.
    const KEYWORD: &'static [u8] = b"startxref";
    /// How far past the keyword its offset, the marker and their line ends are looked for.
    const BEHIND: usize = 256;
    /// Both: how far an end reaches.
    const LONGEST: usize = Self::KEYWORD.len() + Self::BEHIND;

    /// Every end `window` holds, each with where its keyword stands in it.
    fn all_in(window: &[u8]) -> impl Iterator<Item = (usize, Self)> {
        let mut from = 0_usize;
        std::iter::from_fn(move || {
            loop {
                let rest = window.get(from..)?;
                let here = from.saturating_add(rest.iter().position(|&byte| byte == b's')?);
                from = here.saturating_add(1);
                if let Some(end) = Self::at(window, here) {
                    return Some((here, end));
                }
            }
        })
    }

    /// The end whose keyword stands at `here`, read as the reader of a file's last one reads it.
    fn at(window: &[u8], here: usize) -> Option<Self> {
        const MARKER: &[u8] = b"%%EOF";
        let behind = window.get(here..)?.strip_prefix(Self::KEYWORD)?;
        let behind = behind.get(..Self::BEHIND).unwrap_or(behind);
        let mut lexer = Lexer::new(behind);
        let Some(Token::Integer(section)) = lexer.next_token() else {
            return None;
        };
        let section = usize::try_from(section).ok()?;
        let stated = lexer.position();
        let next = behind.get(stated..)?;
        // The marker, unless another revision's end comes first.
        let own = next
            .windows(Self::KEYWORD.len())
            .position(|word| word == Self::KEYWORD)
            .and_then(|other| next.get(..other))
            .unwrap_or(next);
        let last = own
            .windows(MARKER.len())
            .position(|word| word == MARKER)
            .map_or(stated, |marker| {
                stated.saturating_add(marker).saturating_add(MARKER.len())
            });
        let line = match behind.get(last..).unwrap_or_default() {
            [b'\r', b'\n', ..] => 2,
            [b'\r' | b'\n', ..] => 1,
            _ => 0,
        };
        Some(Self {
            at: here
                .saturating_add(Self::KEYWORD.len())
                .saturating_add(last)
                .saturating_add(line),
            section,
        })
    }
}

/// The ends of revisions in a file.
#[derive(Debug, Default)]
struct RevisionEnds {
    /// The last [`MAX_ENDS`], in the file's order.
    last: std::collections::VecDeque<RevisionEnd>,
    /// Whether there were more, or the file is longer than was looked through.
    cut: bool,
}

impl RevisionEnds {
    /// Reads the last [`MAX_LOOKED_THROUGH`] octets of `file` once, a window at a time, so that one
    /// held on disk is never held whole.
    fn of(file: &FileBytes) -> Self {
        /// The window read at a time.
        const WINDOW: usize = 1 << 18;
        let mut from = file.len().saturating_sub(MAX_LOOKED_THROUGH);
        let mut found = Self {
            cut: from > 0,
            ..Self::default()
        };
        while from < file.len() {
            // An end belongs to the window its keyword begins in, and is read past it.
            let window = file.read(
                from..from
                    .saturating_add(WINDOW)
                    .saturating_add(RevisionEnd::LONGEST),
            );
            for (_, end) in RevisionEnd::all_in(&window).take_while(|&(here, _)| here < WINDOW) {
                if found.last.len() >= MAX_ENDS {
                    found.last.pop_front();
                    found.cut = true;
                }
                found.last.push_back(RevisionEnd {
                    at: from.saturating_add(end.at),
                    ..end
                });
            }
            from = from.saturating_add(WINDOW);
        }
        found
    }
}

/// Every `/UR3` usage rights signature a revision of `document` names in its permissions
/// dictionary: the current revision's first, then each earlier one's, newest first, each once.
///
/// §12.8.1 puts a usage rights signature's dictionary only in `/Perms` — "(not from a signature
/// field)" — so the current catalog is not enough: an incremental update that writes a catalog
/// without `/UR3` leaves the signature in the revision it signed and nowhere a reader of the
/// current file would look. §12.8.2.3's rights are the signer's, stated in the revision they
/// signed, and an update that drops the entry has changed the document after signing rather than
/// unsigned it (ADR 4063, the `/UR3` half of ADR 4058).
///
/// **What it costs**: each earlier revision is opened as a prefix of the file — its
/// cross-reference chain read, no object resolved but its catalog, `/Perms` and `/UR3` — so a
/// file of *n* updates reads *n*(*n* + 1)/2 sections, bounded by `pdf_syntax`'s section budget.
/// Nothing on the launch path asks: `viewer_core::notes` does, after the first frame.
#[must_use]
pub fn usage_rights_signatures(document: &Document) -> Vec<Signature> {
    let mut found = Vec::new();
    let mut keep = |revision: &Document| {
        let Some(signature) = stated_usage_rights_signature(revision) else {
            return;
        };
        if !found
            .iter()
            .any(|kept: &Signature| kept.is_the_same_signature_as(&signature))
        {
            found.push(signature);
        }
    };
    keep(document);
    if !leads_to_an_earlier_revision(document) {
        return found;
    }
    let file = document.bytes();
    // The newest section is the current revision, read above; a file recovered by scanning
    // states no sections.
    for section in pdf_syntax::xref::sections(file, document.limits())
        .iter()
        .skip(1)
    {
        let Some(end) = revision_end(file, section.offset) else {
            continue;
        };
        let Ok(prefix) = file.prefix(end) else {
            continue;
        };
        if let Ok(revision) = document.open_revision(prefix)
            && !revision.was_recovered()
        {
            keep(&revision);
        }
    }
    found
}

/// The `/UR3` signature `document`'s own `/Perms` names, read as that revision states it.
fn stated_usage_rights_signature(document: &Document) -> Option<Signature> {
    let catalog = document.catalog().ok()?;
    let perms = document.get_key(&catalog, "Perms");
    let ur3 = document.get_key(perms.as_dict()?, "UR3");
    read(document, ur3.as_dict()?)
}

/// §12.8.2.3's rights `signature` states in `document`: Table 258's parameters of the UR transform
/// in its own `/Reference`, where `document`'s `/Perms` names it in `/UR3`.
///
/// Asked of the **revision the signature signed** (`revision::Comparison::signed_revision`), this
/// is the grant the signer made, which no later update can widen, narrow or drop (ADR 4063);
/// [`permissions`] reads the current catalog, which a later update may have rewritten.
#[must_use]
pub fn usage_rights_of(document: &Document, signature: &Signature) -> Option<UsageRights> {
    let catalog = document.catalog().ok()?;
    let perms = document.get_key(&catalog, "Perms");
    let ur3 = document.get_key(perms.as_dict()?, "UR3");
    let ur3 = ur3.as_dict()?;
    is_the_dictionary_of(document, ur3, signature)
        .then(|| usage_rights(document, ur3))
        .flatten()
}

/// Where the revision whose cross-reference section begins at `section` ends: with the first
/// [`RevisionEnd`] after it, its marker included where it has one (§7.5.5, ADR 10467).
///
/// Read a window at a time, as [`Signature::signed_end`] reads, so that a file held on disk is
/// never held whole (ADR 0812). A section is a table or a stream and the trailer follows it, so
/// the first end after it is its own revision's; a stream's bytes that happen to spell one end the
/// prefix early, and a prefix that is no document is skipped by [`usage_rights_signatures`].
pub(crate) fn revision_end(file: &FileBytes, section: usize) -> Option<usize> {
    /// The window read at a time.
    const WINDOW: usize = 64 * 1024;
    let mut from = section;
    while from < file.len() {
        // An end belongs to the window its keyword begins in, and is read past it.
        let window = file.read(
            from..from
                .saturating_add(WINDOW)
                .saturating_add(RevisionEnd::LONGEST),
        );
        if let Some((_, end)) = RevisionEnd::all_in(&window).find(|&(here, _)| here < WINDOW) {
            return Some(from.saturating_add(end.at));
        }
        from = from.saturating_add(WINDOW);
    }
    None
}

/// Table 258's parameters, found through the signature's `/Reference` chain.
///
/// The walk is `modification`'s, one transform method over: §12.8.2.1 makes `/Reference` an
/// array of signature reference dictionaries and the transform method is what says which of them
/// this is. A `/UR3` whose reference chain names no `UR` transform states no rights, which is
/// `None` rather than an empty grant — the difference matters, because an empty [`UsageRights`]
/// with `/P` true would refuse everything.
fn usage_rights(document: &Document, signature: &Dictionary) -> Option<UsageRights> {
    let references = document.get_key(signature, "Reference");
    let references = references.as_array()?.to_vec();
    for reference in &references {
        let resolved = document.resolve(reference);
        let Some(reference) = resolved.as_dict() else {
            continue;
        };
        // "UR" is the transform method's name — Table 256's `/TransformMethod`, "( Deprecated in
        // PDF 2.0 )" — and `/UR3` is Table 263's key in the permissions dictionary for the
        // signature that carries it. The two are not the same string, and a producer that writes
        // the permissions key where the method belongs is read rather than refused.
        let is_ur = document
            .get_key(reference, "TransformMethod")
            .as_name()
            .is_some_and(|method| matches!(method.as_bytes(), b"UR3" | b"UR"));
        if !is_ur {
            continue;
        }
        let parameters = document.get_key(reference, "TransformParams");
        let Some(parameters) = parameters.as_dict() else {
            continue;
        };
        let names = |key: &str| {
            document
                .get_key(parameters, key)
                .as_array()
                .map_or_default(|entries| {
                    entries
                        .iter()
                        .filter_map(|entry| {
                            document
                                .resolve(entry)
                                .as_name()
                                .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
                        })
                        .collect::<Vec<String>>()
                })
        };
        return Some(UsageRights {
            document: names("Document"),
            annots: names("Annots"),
            form: names("Form"),
            signature: names("Signature"),
            embedded_files: names("EF"),
            // Absent (or null, which §7.3.9 makes the same) takes the default; anything else
            // present that is not the name `2.2` - a number included, which the table's NOTE
            // names as the wrong type - is an unknown version (ADR 3229).
            version_understood: match document.get_key(parameters, "V") {
                Object::Null => true,
                Object::Name(version) => version.as_bytes() == b"2.2",
                _ => false,
            },
            restrictive: matches!(document.get_key(parameters, "P"), Object::Boolean(true)),
        });
    }
    None
}

/// Table 257's `/P`, found through the signature's `/Reference` chain.
///
/// The entry is an *integer* — Errata Collection 3 (Issue #152) rewrites Table 257's type cell
/// from `number` to `integer`, which is the type this function has always asked for. A `/P`
/// written as a real is therefore a malformed statement of a level, and it takes the table's
/// default rather than its numeric value: a restriction is obeyed as the file states it, and a
/// value the amended table does not admit restricts no further than an absent one — the same
/// stance as reading a level outside 1..=3 as [`Modification::Unknown`], which permits.
fn modification(document: &Document, signature: &Dictionary) -> Option<Modification> {
    let references = document.get_key(signature, "Reference");
    let references = references.as_array()?.to_vec();
    for reference in &references {
        let resolved = document.resolve(reference);
        let Some(reference) = resolved.as_dict() else {
            continue;
        };
        let is_doc_mdp = document
            .get_key(reference, "TransformMethod")
            .as_name()
            .is_some_and(|method| method.as_bytes() == b"DocMDP");
        if !is_doc_mdp {
            continue;
        }
        let parameters = document.get_key(reference, "TransformParams");
        let level = parameters
            .as_dict()
            .and_then(|parameters| document.get_key(parameters, "P").as_integer())
            // Table 257 gives `/P` a default of 2.
            .unwrap_or(2);
        return Some(match level {
            1 => Modification::None,
            2 => Modification::FormFilling,
            3 => Modification::FormFillingAndAnnotation,
            other => Modification::Unknown(other),
        });
    }
    None
}

/// What each of the signature's `/Reference` dictionaries states as its Table 256 `/DigestMethod`.
///
/// **The whole array, in the file's order**, for [`field_mdp`]'s reason: §12.8.2.1 makes
/// `/Reference` plural - "\[t]ransform methods, along with transform parameters, shall determine
/// which objects are included and excluded in revision comparison" - and the corpus's one
/// certification signature states two of them, a `DocMDP` and a `FieldMDP`. Each may name its own
/// digest, so one answer per dictionary is the only shape that does not lose which named what.
///
/// Bounded by [`MAX_INDIRECT_VALUES`], which is a count of dictionary entries and serves here for
/// the same reason it serves there: the array's length comes out of the file.
fn reference_digests(document: &Document, signature: &Dictionary) -> Vec<ReferenceDigest> {
    let references = document.get_key(signature, "Reference");
    let Some(references) = references.as_array().map(<[Object]>::to_vec) else {
        return Vec::new();
    };
    references
        .iter()
        .take(MAX_INDIRECT_VALUES)
        .filter_map(|reference| {
            let resolved = document.resolve(reference);
            let reference = resolved.as_dict()?;
            Some(
                match document.get_key(reference, "DigestMethod").as_name() {
                    None => ReferenceDigest::Absent,
                    Some(name) => match Digest::from_pdf_name(name.as_bytes()) {
                        Some(digest) => ReferenceDigest::Stated(digest),
                        None => ReferenceDigest::NotInTheTable(
                            String::from_utf8_lossy(name.as_bytes()).into_owned(),
                        ),
                    },
                },
            )
        })
        .collect()
}

/// Whether the signature's `/Reference` names a transform method.
fn has_transform(document: &Document, signature: &Dictionary, method: &[u8]) -> bool {
    let references = document.get_key(signature, "Reference");
    let Some(references) = references.as_array().map(<[Object]>::to_vec) else {
        return false;
    };
    references.iter().any(|reference| {
        document
            .resolve(reference)
            .as_dict()
            .and_then(|reference| {
                document
                    .get_key(reference, "TransformMethod")
                    .as_name()
                    .map(|name| name.as_bytes() == method)
            })
            .unwrap_or(false)
    })
}

/// Reads a region of a file as §7.3.4.3's hexadecimal string, comparing it with a known value.
///
/// A scanner rather than a decode-and-compare, because the region's size comes out of the file:
/// the octets are checked as they are decoded and the state is five fields, so
/// [`Signature::excluded`] holds one window of a region however large the file says it is.
struct HexScan<'a> {
    /// The octets the region has to decode to — `/Contents`, as the parser read it.
    value: &'a [u8],
    /// How many of them have been matched so far.
    matched: usize,
    /// The high nibble of an octet whose low nibble has not arrived.
    pending: Option<u8>,
    /// Whether a LESS-THAN SIGN has been seen. §7.3.4.3 puts it before the first digit.
    opened: bool,
    /// Whether a GREATER-THAN SIGN has been seen, after which only whitespace may follow.
    closed: bool,
    /// Whether the region has already stopped being this value.
    failed: bool,
}

impl<'a> HexScan<'a> {
    /// A scan of a region that should decode to `value`.
    const fn new(value: &'a [u8]) -> Self {
        Self {
            value,
            matched: 0,
            pending: None,
            opened: false,
            closed: false,
            failed: false,
        }
    }

    /// Takes the next window of the region.
    fn feed(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            if self.failed {
                return;
            }
            self.one(byte);
        }
    }

    /// Takes one byte of it.
    fn one(&mut self, byte: u8) {
        // §7.3.4.3: "White-space characters (see ' Table 1 -White-space characters ' ) shall be
        // ignored." Admitted anywhere in the region and not only inside the brackets, because
        // whitespace outside them is a token separator that carries no object either.
        if pdf_syntax::lexer::is_whitespace(byte) {
            return;
        }
        if self.closed {
            self.failed = true;
            return;
        }
        match byte {
            // §7.3.4.3 encloses the digits "within angle brackets"; whether the range excludes
            // them with the digits or signs them is the producer's, and both occur.
            b'<' if !self.opened && self.matched == 0 && self.pending.is_none() => {
                self.opened = true;
            }
            b'>' => self.closed = true,
            _ => match (hex_digit(byte), self.pending.take()) {
                (None, _) => self.failed = true,
                (Some(nibble), None) => self.pending = Some(nibble),
                (Some(nibble), Some(high)) => self.octet((high << 4) | nibble),
            },
        }
    }

    /// Checks one decoded octet against the value.
    fn octet(&mut self, octet: u8) {
        if self.value.get(self.matched) == Some(&octet) {
            self.matched = self.matched.saturating_add(1);
        } else {
            self.failed = true;
        }
    }

    /// Whether the region was the value and nothing else, and whether it carried both delimiters.
    ///
    /// `None` where the region is not the value. `Some(true)` where it is the value written as
    /// §12.8.3.3.1 requires, and `Some(false)` where a delimiter was left inside the signed range.
    fn finish(mut self) -> Option<bool> {
        // §7.3.4.3: "If the final digit of a hexadecimal string is missing -that is, if there is
        // an odd number of digits -the final digit shall be assumed to be 0."
        if let Some(high) = self.pending.take() {
            self.octet(high << 4);
        }
        if self.failed || self.matched != self.value.len() {
            return None;
        }
        Some(self.opened && self.closed)
    }
}

/// One of §7.3.4.3's hexadecimal digits, "0 -9 and A -F or a -f", as its value.
const fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte.wrapping_sub(b'0')),
        b'a'..=b'f' => Some(byte.wrapping_sub(b'a').wrapping_add(10)),
        b'A'..=b'F' => Some(byte.wrapping_sub(b'A').wrapping_add(10)),
        _ => None,
    }
}

/// The keys of a signature dictionary whose values are indirect references (§12.8.1).
///
/// Read from the dictionary rather than through `Document::get_key`, which is the whole point:
/// resolving a reference is exactly what hides the departure. Sorted and bounded, for the reasons
/// [`Signature::indirect_values`] gives.
fn indirect_values(dict: &Dictionary) -> Vec<String> {
    let mut keys: Vec<String> = dict
        .iter()
        .filter(|(_, value)| matches!(value, Object::Reference(_)))
        .map(|(name, _)| String::from_utf8_lossy(name.as_bytes()).into_owned())
        .collect();
    keys.sort();
    keys.truncate(MAX_INDIRECT_VALUES);
    keys
}

/// ISO 32000-2 §12.8.1, Table 255's `/ByteRange`, as the pairs the clause states:
///
/// > An array of pairs of integers (starting byte offset, length in bytes) that shall describe
/// > the exact byte range for the digest calculation.
///
/// An array that is not that is refused whole, and the empty answer reads as
/// [`Coverage::Malformed`]: an odd trailing member, a member that is no non-negative integer, or
/// more than [`MAX_BYTE_RANGE_PAIRS`] pairs. Dropping the offending member and reading the rest
/// would describe a range the file did not state, and answering a question with a silently
/// shortened input is the failure this project keeps finding elsewhere (ADR 3229).
fn byte_range(document: &Document, dict: &Dictionary) -> Vec<(u64, u64)> {
    let range = document.get_key(dict, "ByteRange");
    let Some(range) = range.as_array() else {
        return Vec::new();
    };
    if range.len() > MAX_BYTE_RANGE_PAIRS.saturating_mul(2) {
        return Vec::new();
    }
    let (pairs, odd) = range.as_chunks::<2>();
    if !odd.is_empty() {
        return Vec::new();
    }
    let offset = |member: &Object| u64::try_from(document.resolve(member).as_integer()?).ok();
    pairs
        .iter()
        .map(|[start, length]| Some((offset(start)?, offset(length)?)))
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default()
}

/// A `/ByteRange` with pairs that adjoin written as one and empty pairs left out.
fn covered_by(byte_range: &[(u64, u64)]) -> Vec<(u64, u64)> {
    let mut covered: Vec<(u64, u64)> = Vec::new();
    for &(start, size) in byte_range.iter().filter(|(_, size)| *size > 0) {
        match covered.last_mut() {
            Some((from, length)) if from.saturating_add(*length) == start => {
                *length = length.saturating_add(size);
            }
            _ => covered.push((start, size)),
        }
    }
    covered
}

/// Table 255's `/Cert`, "a byte string if the chain has only one entry" or an array of them.
///
/// Bounded at [`MAX_CHAIN`] rather than by the array's own length, which is the rule everywhere
/// else in this module: an allocation sized by a number in the file is the shape `CLAUDE.md`
/// principle 3 forbids.
fn chain(document: &Document, dict: &Dictionary) -> Vec<Vec<u8>> {
    match document.get_key(dict, "Cert") {
        Object::String(bytes) => vec![bytes.to_vec()],
        Object::Array(entries) => entries
            .iter()
            .take(MAX_CHAIN)
            .filter_map(|entry| match document.resolve(entry) {
                Object::String(bytes) => Some(bytes.to_vec()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Table 255's `/Changes`, "an array of three integers".
fn changes(document: &Document, dict: &Dictionary) -> Option<[i64; 3]> {
    let changes = document.get_key(dict, "Changes");
    let changes = changes.as_array()?;
    let [pages, altered, filled, ..] = changes else {
        return None;
    };
    Some([
        document.resolve(pages).as_integer()?,
        document.resolve(altered).as_integer()?,
        document.resolve(filled).as_integer()?,
    ])
}

#[cfg(test)]
mod earlier_tests;
#[cfg(test)]
#[path = "signature/store_losses_tests.rs"]
mod store_losses_tests;

#[cfg(test)]
mod tests {
    use super::{
        Authenticity, Coverage, Excluded, Family, Integrity, Modification, PadesDeparture,
        PadesProfile, ProfileAttribute, ReferenceDigest, Signature, Signed, SignedEnd,
        SigningCertificateBinding, ess, field_lock_of, legal, permissions, security_store,
        signatures, signing_certificate_bindings,
    };
    use crate::cms::{Digest, fixtures};
    use crate::x509_fixtures::{CERTIFICATE, EC_CERTIFICATE, PKCS1_SIGNATURE, hex};
    use pdf_syntax::{Document, FileBytes};

    /// Builds a document from object bodies numbered from 1.
    fn document(objects: &[&str]) -> Document {
        Document::open(document_bytes(objects)).expect("a valid file")
    }

    /// The same, stopping at the bytes — which is what a signature is over.
    fn document_bytes(objects: &[&str]) -> Vec<u8> {
        use std::fmt::Write as _;
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
        }
        let xref_at = out.len();
        let _ = write!(
            out,
            "xref\n0 {}\n0000000000 65535 f \n",
            objects.len().saturating_add(1)
        );
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
            objects.len().saturating_add(1)
        );
        out.into_bytes()
    }

    /// **A signature on a kid that inherits `/FT` is a signature** (review 3201 T10). Table 226
    /// makes `/FT` inheritable, so the kid is a signature field
    /// by its parent's word.
    #[test]
    fn a_signature_on_a_kid_that_inherits_its_field_type_is_listed() {
        let document = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /SigFlags 3 /Fields [4 0 R] >> >>",
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
            "<< /FT /Sig /T (s) /Kids [5 0 R] >>",
            "<< /Parent 4 0 R /T (a) /V 6 0 R >>",
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
             /ByteRange [0 1 2 3] /Contents <00> >>",
        ]);
        assert_eq!(signatures(&document).len(), 1);
    }

    /// **A signature under more fields than the walk descends is not listed, and the walk says it
    /// was cut**, so that a report can say one may be missing. The control is the same signature
    /// one field down.
    #[test]
    fn a_signature_below_the_walks_bound_is_said_to_be_missing() {
        let nested = |depth: usize| {
            let mut objects = vec![
                "<< /Type /Catalog /Pages 2 0 R /AcroForm << /SigFlags 3 /Fields [5 0 R] >> >>"
                    .to_owned(),
                "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_owned(),
                "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                 /ByteRange [0 1 2 3] /Contents <00> >>"
                    .to_owned(),
            ];
            for level in 0..depth {
                objects.push(format!("<< /T (g) /Kids [{} 0 R] >>", level + 6));
            }
            objects.push("<< /FT /Sig /T (s) /V 4 0 R >>".to_owned());
            let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
            document(&objects)
        };
        let shallow = nested(1);
        assert_eq!(signatures(&shallow).len(), 1);
        assert!(!super::signature_walk_was_cut(&shallow));
        let deep = nested(64);
        assert_eq!(signatures(&deep).len(), 0);
        assert!(super::signature_walk_was_cut(&deep));
    }

    /// §12.7.5.5's Table 236 `/P` binds the signature whose field states it, and a number greater
    /// than one already in effect "is ignored" (review 2387 Y30, ADR 5669). Two signed fields:
    /// the first locks at `first`, the second at `second`; `/Perms` names no certification unless
    /// `doc_mdp` is given.
    #[test]
    fn a_fields_lock_level_binds_its_own_signature_unless_a_stricter_one_is_in_effect() {
        let two_locks = |first: &str, second: &str, doc_mdp: &str| {
            let perms = if doc_mdp.is_empty() {
                String::new()
            } else {
                "/Perms << /DocMDP 9 0 R >>".to_owned()
            };
            let catalog = format!(
                "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R 4 0 R] >> {perms} >>"
            );
            let first_field =
                format!("<< /FT /Sig /T (One) /V 5 0 R /Lock << /Action /All {first} >> >>");
            let second_field =
                format!("<< /FT /Sig /T (Two) /V 6 0 R /Lock << /Action /All {second} >> >>");
            let certification = format!(
                "<< /Type /Sig /ByteRange [0 1 2 3] /Contents <00> /Name (C) /Reference [<< \
                 /TransformMethod /DocMDP /TransformParams << /P {doc_mdp} >> >>] >>"
            );
            let objects = [
                catalog.as_str(),
                "<< /Type /Pages /Count 0 /Kids [] >>",
                first_field.as_str(),
                second_field.as_str(),
                "<< /Type /Sig /ByteRange [0 1 2 3] /Contents <00> /Name (A) >>",
                "<< /Type /Sig /ByteRange [0 1 2 3] /Contents <01> /Name (B) >>",
                "<< /Unused true >>",
                "<< /Unused true >>",
                certification.as_str(),
            ];
            document(&objects)
        };
        let of = |doc: &Document, name: &str| {
            let found = signatures(doc);
            let signature = found
                .iter()
                .find(|signature| signature.name.as_deref() == Some(name))
                .expect("the named signature");
            field_lock_of(doc, signature)
        };

        // Each states its own level, and the other's equal or stricter one does not ignore it.
        let doc = two_locks("/P 2", "/P 2", "");
        assert_eq!(of(&doc, "A"), Some(Modification::FormFilling));
        assert_eq!(of(&doc, "B"), Some(Modification::FormFilling));

        // "If the number specifies greater permissions than an MDP value already in effect, the
        // new number is ignored": B's 3 is greater than A's 1, and A's 1 stands.
        let doc = two_locks("/P 1", "/P 3", "");
        assert_eq!(of(&doc, "A"), Some(Modification::None));
        assert_eq!(of(&doc, "B"), None);

        // A certification at /P 2 is an MDP permission in effect as well.
        let doc = two_locks("/P 3", "", "2");
        assert_eq!(of(&doc, "A"), None);
        let doc = two_locks("/P 1", "", "2");
        assert_eq!(of(&doc, "A"), Some(Modification::None));

        // "There is no default value; absence of this key shall result in no effect on signature
        // validation rules", and a value outside 1..=3 is none of the entry's.
        let doc = two_locks("", "/P 7", "");
        assert_eq!(of(&doc, "A"), None);
        assert_eq!(of(&doc, "B"), None);
    }

    /// A certification signature, its permissions, and what its range covers.
    #[test]
    fn a_certification_signature_states_what_may_change_after_it() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /SigFlags 3 >> \
             /Perms << /DocMDP 5 0 R >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Unused true >>",
            "<< /FT /Sig /T (Signature1) /V 5 0 R /Subtype /Widget >>",
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
             /ByteRange [0 840 960 240] /Name (A. Author) /M (D:20260801120000+02'00') \
             /Reason (I approve) /Location (Zurich) /Contents <00> /Reference [6 0 R] \
             /Changes [1 2 3] >>",
            "<< /Type /SigRef /TransformMethod /DocMDP /TransformParams << /Type /TransformParams /P 2 /V /1.2 >> >>",
        ]);

        let found = signatures(&doc);
        let [signature] = found.as_slice() else {
            panic!("one signature, got {found:?}");
        };
        assert!(!signature.timestamp);
        assert_eq!(signature.handler.as_deref(), Some("Adobe.PPKLite"));
        assert_eq!(signature.name.as_deref(), Some("A. Author"));
        assert_eq!(signature.reason.as_deref(), Some("I approve"));
        assert_eq!(signature.location.as_deref(), Some("Zurich"));
        assert_eq!(signature.changes, Some([1, 2, 3]));
        assert!(
            signature.certification,
            "a /Reference with a DocMDP transform is what makes it a certification signature"
        );
        assert!(
            !signature.must_cover_whole_file(),
            "adbe.pkcs7.detached leaves §12.8.1's \"should\" as a should"
        );

        assert_eq!(
            signature.coverage(1200),
            Coverage::WholeFile,
            "0..840 and 960..1200 leave one gap, which is where /Contents sits"
        );
        assert_eq!(
            signature.coverage(1400),
            Coverage::Unsigned { tail: 200 },
            "two hundred bytes were appended after signing"
        );
        assert_eq!(
            signature.coverage(1000),
            Coverage::Malformed,
            "a range past the end of the file names bytes that are not there"
        );

        assert_eq!(
            permissions(&doc).doc_mdp,
            Some(Modification::FormFilling),
            "/P 2 permits form filling and signing"
        );
        assert!(permissions(&doc).usage_rights.is_none());
    }

    /// A `/P` written as a real takes Table 257's default instead of being read as its value.
    ///
    /// Errata Collection 3 (Issue #152) makes the entry's type *integer* — the published cell
    /// said `number` — so `1.0` is not a level the amended table admits. Reading it numerically
    /// would let a malformed value restrict harder than the default; reading it as absent is the
    /// same stance `Modification::Unknown` takes for an integer outside 1..=3. Only this test
    /// separates `as_integer` from a numeric read: every other fixture writes the level as the
    /// integer it is.
    #[test]
    fn a_docmdp_level_written_as_a_real_takes_the_tables_default() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /SigFlags 3 >> \
             /Perms << /DocMDP 5 0 R >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Unused true >>",
            "<< /FT /Sig /T (Signature1) /V 5 0 R /Subtype /Widget >>",
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
             /ByteRange [0 840 960 240] /Contents <00> /Reference [6 0 R] >>",
            "<< /Type /SigRef /TransformMethod /DocMDP /TransformParams << /Type /TransformParams /P 1.0 >> >>",
        ]);

        assert_eq!(
            permissions(&doc).doc_mdp,
            Some(Modification::FormFilling),
            "a real is not Table 257's integer, so the default level 2 stands"
        );
    }

    /// Table 256's `/DigestMethod`, in each of the three states the entry can be in.
    ///
    /// The table prints its own value list - "Valid values are MD5, SHA1 SHA256, SHA384, SHA512
    /// and RIPEMD160" - so one signature names one of the six, one names something else, and one
    /// names nothing, which Errata Collection 3's issue #117 makes conforming by striking
    /// "(Required)" out. Three answers because the middle case is a departure and the third is
    /// not, and an `Option` could not tell them apart.
    ///
    /// The first signature states **two** reference dictionaries, which is the shape the corpus's
    /// one certification signature has: §12.8.2.1 makes `/Reference` plural and each dictionary
    /// carries its own digest, so a reader taking the first entry would lose the second's.
    #[test]
    fn a_reference_dictionary_says_which_digest_its_modification_analysis_uses() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 6 0 R 9 0 R] \
             /SigFlags 3 >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Unused true >>",
            "<< /FT /Sig /T (Named) /V 5 0 R >>",
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
             /ByteRange [0 10 20 10] /Contents <00> /Reference [8 0 R 11 0 R] >>",
            "<< /FT /Sig /T (Outside) /V 7 0 R >>",
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
             /ByteRange [0 10 20 10] /Contents <00> /Reference [10 0 R] >>",
            "<< /Type /SigRef /TransformMethod /DocMDP /DigestMethod /SHA384 >>",
            "<< /FT /Sig /T (Silent) /V 12 0 R >>",
            "<< /Type /SigRef /TransformMethod /DocMDP /DigestMethod /SHA2 >>",
            "<< /Type /SigRef /TransformMethod /FieldMDP /Data 4 0 R /DigestMethod /RIPEMD160 >>",
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
             /ByteRange [0 10 20 10] /Contents <00> /Reference [13 0 R] >>",
            "<< /Type /SigRef /TransformMethod /DocMDP >>",
        ]);

        let found = signatures(&doc);
        let [named, outside, silent] = found.as_slice() else {
            panic!("three signatures, one per state of the entry: {found:?}");
        };
        assert_eq!(
            named.reference_digests,
            vec![
                ReferenceDigest::Stated(Digest::Sha384),
                ReferenceDigest::Stated(Digest::Ripemd160),
            ],
            "both reference dictionaries, in the order §12.8.2.1's array states them"
        );
        assert_eq!(
            outside.reference_digests,
            vec![ReferenceDigest::NotInTheTable("SHA2".to_owned())],
            "a name the entry's value list does not admit is carried rather than guessed at"
        );
        assert_eq!(
            silent.reference_digests,
            vec![ReferenceDigest::Absent],
            "the control: a reference dictionary stating no /DigestMethod at all"
        );
    }

    /// Table 255's `/V 1` says the reference dictionary is critical, and the field's `/V` does not.
    ///
    /// **Two entries one letter apart, and the outer one is what a signature is reached through.**
    /// Table 226 makes a field's `/V` its value — for a signature field, the signature dictionary
    /// itself — while Table 255 makes the *signature dictionary's* `/V` an integer format version
    /// whose 1 means "the Reference dictionary shall be considered critical to the validation of
    /// the signature" (§12.8.1). Reading the wrong one would answer with a dictionary where an
    /// integer belongs, so this fixture states both: `/V 1` inside a signature that is itself the
    /// `/V` of its field.
    ///
    /// The second field is the control the entry's own default asks for — Table 255 gives `/V` a
    /// default of 0, so a signature stating nothing states nothing about criticality.
    #[test]
    fn a_signature_states_whether_its_reference_dictionary_is_critical() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 6 0 R] /SigFlags 3 >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Unused true >>",
            "<< /FT /Sig /T (Critical) /V 5 0 R >>",
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached /V 1 \
             /ByteRange [0 10 20 10] /Contents <00> /Reference [8 0 R] >>",
            "<< /FT /Sig /T (Silent) /V 7 0 R >>",
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
             /ByteRange [0 10 20 10] /Contents <00> /Reference [8 0 R] >>",
            "<< /Type /SigRef /TransformMethod /FieldMDP /Data 4 0 R \
             /TransformParams << /Type /TransformParams /Action /All /V /1.2 >> >>",
        ]);

        let found = signatures(&doc);
        let [critical, silent] = found.as_slice() else {
            panic!("two signatures, got {found:?}");
        };
        assert_eq!(
            critical.format_version,
            Some(1),
            "the signature dictionary's own /V, not the field's"
        );
        assert!(critical.reference_is_critical());
        assert_eq!(silent.format_version, None);
        assert!(
            !silent.reference_is_critical(),
            "Table 255 defaults /V to 0, which says nothing about criticality"
        );
    }

    /// A prepared but unsigned signature field is not a signature.
    ///
    /// The common shape in a blank form: the field exists so that somebody can sign it, and its
    /// `/V` is absent or empty. Reading it as a signature would report every unsigned form as
    /// carrying one.
    #[test]
    fn an_unsigned_signature_field_holds_no_signature() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R] /SigFlags 3 >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Unused true >>",
            "<< /FT /Sig /T (Empty) /Subtype /Widget >>",
            "<< /FT /Sig /T (AlsoEmpty) /V << /Type /Sig /Filter /Adobe.PPKLite >> >>",
        ]);
        assert_eq!(signatures(&doc), [] as [Signature; 0]);
    }

    /// A form that does not declare its signature fields is walked all the same.
    ///
    /// Table 225 bit 1 says "the document contains at least one signature field" when set, and
    /// states no converse; Table 224 defaults `/SigFlags` to 0, so these objects — the ones
    /// `a_certification_signature_states_what_may_change_after_it` reads a whole signature out
    /// of, with the flag taken away — still yield their signature. ADR 2814.
    #[test]
    fn a_form_declaring_no_signature_fields_is_walked_all_the_same() {
        let objects: [&str; 6] = [
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> \
             /Perms << /DocMDP 5 0 R >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Unused true >>",
            "<< /FT /Sig /T (Signature1) /V 5 0 R /Subtype /Widget >>",
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
             /ByteRange [0 840 960 240] /Name (A. Author) /Contents <00> /Reference [6 0 R] >>",
            "<< /Type /SigRef /TransformMethod /DocMDP \
             /TransformParams << /Type /TransformParams /P 2 /V /1.2 >> >>",
        ];
        let found = signatures(&document(&objects));
        let [signature] = found.as_slice() else {
            panic!("the one signed field is found without the flag: {found:?}");
        };
        assert_eq!(signature.name.as_deref(), Some("A. Author"));

        // And §12.8.6's permissions come from the catalog's own `/Perms`, which no flag
        // touches — §12.8.2.2.1's `shall` about preventing changes reads them directly.
        assert_eq!(
            permissions(&document(&objects)).doc_mdp,
            Some(Modification::FormFilling)
        );
    }

    /// A range that does not start at the beginning of the file has not signed the header.
    #[test]
    fn a_range_that_starts_late_is_malformed() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /SigFlags 3 >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Unused true >>",
            "<< /FT /Sig /T (S) /V << /ByteRange [8 100] /Contents <00> \
             /SubFilter /ETSI.CAdES.detached >> >>",
        ]);
        let found = signatures(&doc);
        let [signature] = found.as_slice() else {
            panic!("one signature");
        };
        assert!(
            signature.must_cover_whole_file(),
            "ETSI.CAdES.detached turns §12.8.1's should into Table 255's shall"
        );
        assert_eq!(signature.coverage(200), Coverage::Malformed);
    }

    /// §12.8.4's store, counted, and §12.8.7's declaration, checked against the document.
    ///
    /// The `/Legal` dictionary states four counts; three of them are wrong on purpose, and the
    /// fourth is the URI action the document actually holds. What comes back is the difference,
    /// which is the only thing a reader can honestly offer: the clause states no counting
    /// algorithm, so a disagreement is a question rather than a verdict.
    #[test]
    fn a_documents_own_declaration_can_be_held_against_it() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /DSS 3 0 R \
             /Legal << /JavaScriptActions 0 /URIActions 1 /LaunchActions 2 /TrueTypeFonts 0 \
             /Attestation (Nothing here moves.) >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Type /DSS /Certs [5 0 R 6 0 R] /OCSPs [6 0 R] \
             /VRI << /ABCDEF << /Cert [5 0 R] >> >> >>",
            "<< /S /URI /URI (http://example.invalid/) >>",
            "<< /Length 0 >>\nstream\n\nendstream",
            "<< /Length 0 >>\nstream\n\nendstream",
        ]);

        let store = security_store(&doc);
        assert_eq!(store.certificates.len(), 2);
        assert_eq!(store.revocation_lists.len(), 0);
        assert_eq!(store.ocsp_responses.len(), 1);
        assert_eq!(store.validation_information.len(), 1);
        assert!(!store.is_empty());

        let legal = legal(&doc).expect("a /Legal dictionary");
        assert_eq!(legal.attestation.as_deref(), Some("Nothing here moves."));
        assert_eq!(
            legal.disagreements(&doc),
            vec![("LaunchActions".to_owned(), 2, 0)],
            "the URI action agrees; the two launch actions the author declared are not there"
        );
    }

    /// A whole document signed the way §12.8.1 says one is, so the digest can be checked.
    ///
    /// This is what a signature handler does, minus the private key: write the dictionary with a
    /// hole where the signature value will go, fill in `/ByteRange` to name everything *but* that
    /// hole, digest what is named, and write a signature value committing to that digest. Every
    /// substitution is length-preserving — ten-digit offsets and a fixed-width hexadecimal string,
    /// which is how real producers do it — so the cross-reference table stays right.
    ///
    /// Returns the file's bytes. `sign` receives the digest of the signed range and returns the
    /// signature value to put in the hole, which is how one builder serves a detached signature, a
    /// document timestamp and a signer with no attributes at all.
    fn signed_document(
        sub_filter: &str,
        extra: &str,
        digest: Digest,
        sign: impl Fn(&[u8]) -> Vec<u8>,
    ) -> Vec<u8> {
        signed_document_with_hole(sub_filter, extra, digest, sign, |value| value)
    }

    /// [`signed_document`] with the hole in `/ByteRange` placed by the caller.
    ///
    /// `hole` is handed the half-open range of the signature value as the writer laid it out —
    /// the LESS-THAN SIGN, the digits, the GREATER-THAN SIGN — and returns the range the
    /// `/ByteRange` is to leave out. Everything downstream follows from what it returns: the pairs
    /// name the rest of the file and the digest is taken over exactly those pairs, so a hole put
    /// anywhere still produces a **self-consistent** signed document. That is what makes it a
    /// planted defect worth having (trap 13): a file whose hole swallows the bytes after the value
    /// answers [`Coverage::WholeFile`] and [`Integrity::Unchanged`] and verifies under its own
    /// key, and the only thing in this module that can see it is [`Signature::excluded`].
    fn signed_document_with_hole(
        sub_filter: &str,
        extra: &str,
        digest: Digest,
        sign: impl Fn(&[u8]) -> Vec<u8>,
        hole: impl Fn(std::ops::Range<usize>) -> std::ops::Range<usize>,
    ) -> Vec<u8> {
        use std::fmt::Write as _;
        /// Hexadecimal characters reserved for the signature value.
        const ROOM: usize = 2048;
        // No `/Type`: Table 255 makes it "(Optional if Sig)" with "[t]he default value is: Sig .",
        // so this is the shape a signature dictionary is permitted to have, and the one
        // `issue17069.pdf` actually has. `extra` is where a document timestamp states its own.
        let signature = format!(
            "<< /Filter /Adobe.PPKLite /SubFilter /{sub_filter} {extra} \
             /ByteRange [0000000000 0000000000 0000000000 0000000000] /Contents <{}> >>",
            "0".repeat(ROOM)
        );
        let mut bytes = document_bytes(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /SigFlags 3 >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Unused true >>",
            "<< /FT /Sig /T (Signature1) /V 5 0 R /Subtype /Widget >>",
            &signature,
        ]);

        let open = bytes
            .windows(11)
            .position(|window| window == b"/Contents <")
            .expect("the /Contents hole")
            .saturating_add(10);
        assert_eq!(bytes[open], b'<');
        assert_eq!(bytes[open.saturating_add(ROOM).saturating_add(1)], b'>');
        // §12.8.1's range: everything up to the hole, and everything after it. Where the hole is
        // belongs to the caller, so that a test can plant one that is not the value.
        let excluded = hole(open..open.saturating_add(ROOM).saturating_add(2));
        let (before, after) = (excluded.start, excluded.end);
        let tail = bytes.len().saturating_sub(after);
        let placeholder = b"[0000000000 0000000000 0000000000 0000000000]";
        let range = format!("[{:010} {before:010} {after:010} {tail:010}]", 0);
        assert_eq!(range.len(), placeholder.len());
        let at = bytes
            .windows(placeholder.len())
            .position(|window| window == placeholder)
            .expect("the /ByteRange hole");
        bytes.splice(at..at.saturating_add(placeholder.len()), range.bytes());

        let value = sign(&digest.compute(&[&bytes[..before], &bytes[after..]]));
        let hex = value.iter().fold(String::new(), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        });
        assert!(hex.len() <= ROOM, "the signature value fits its hole");
        let value_at = open.saturating_add(1);
        bytes.splice(value_at..value_at.saturating_add(hex.len()), hex.bytes());
        bytes
    }

    /// **What a signed range leaves out, and the forgery that makes the question worth asking.**
    ///
    /// §12.8.1 permits one thing in the region a `/ByteRange` skips — "the signature value itself
    /// (the Contents entry)" — and Table 255 repeats it as a `shall`. Three files here, each
    /// signed by the same builder and each internally consistent:
    ///
    /// 1. the ordinary shape, where the excluded region is `<` digits `>`;
    /// 2. `signed_verified.pdf`'s shape, where the delimiters are signed and only the digits are
    ///    skipped — both occur in the corpus, neither hides a byte carrying an object, and the
    ///    second departs from §12.8.3.3.1's "shall fit precisely" while doing so;
    /// 3. **a region that swallows the sixteen bytes after the value**, which close the signature
    ///    dictionary and begin what follows it. A reader parses every one of them and no digest
    ///    was taken over any of them.
    ///
    /// The third is the calibration (trap 13) and the three assertions on it are the whole point
    /// of this round: its pairs still cover the file, its digest still recomputes to what the
    /// signature recorded — so [`Coverage`] and [`Integrity`] both say what they say about an
    /// honest file — and [`Signature::excluded`] is the only thing here that can see the region.
    #[test]
    fn a_signed_range_leaves_out_the_signature_value_and_nothing_else() {
        /// How many bytes past the value the planted region swallows.
        const HIDDEN: usize = 16;
        let honest = signed_document(
            "adbe.pkcs7.detached",
            "",
            Digest::Sha256,
            fixtures::detached,
        );
        let (document, signature) = only_signature(&honest);
        assert_eq!(
            signature.excluded(document.bytes()),
            Excluded::TheSignatureValue,
            "the region between the pairs is the value, brackets and all"
        );

        let digits_only = signed_document_with_hole(
            "adbe.pkcs7.detached",
            "",
            Digest::Sha256,
            fixtures::detached,
            |value| value.start.saturating_add(1)..value.end.saturating_sub(1),
        );
        let (document, signature) = only_signature(&digits_only);
        assert_eq!(
            signature.excluded(document.bytes()),
            Excluded::TheDigitsOfTheSignatureValue,
            "a producer that signs the angle brackets has excluded only the value, and §12.8.3.3.1 \
             still wanted the string to fit precisely between the ranges"
        );

        let wrapped = signed_document_with_hole(
            "adbe.pkcs7.detached",
            "",
            Digest::Sha256,
            fixtures::detached,
            |value| value.start..value.end.saturating_add(HIDDEN),
        );
        let (document, signature) = only_signature(&wrapped);
        let length = u64::try_from(wrapped.len()).expect("a test file");
        assert_eq!(
            signature.coverage(length),
            Coverage::WholeFile,
            "the pairs tile the file, which is all coverage can see"
        );
        assert_eq!(
            signature.integrity(document.bytes()),
            Integrity::Unchanged {
                digest: Digest::Sha256
            },
            "and the digest over those pairs is the one the signature recorded"
        );
        match signature.excluded(document.bytes()) {
            Excluded::NotTheSignatureValue { length, .. } => assert_eq!(
                usize::try_from(length).expect("a test file"),
                signature
                    .contents
                    .len()
                    .saturating_mul(2)
                    .saturating_add(2)
                    .saturating_add(HIDDEN),
                "the region is the value's hexadecimal string and the bytes after it"
            ),
            other => {
                panic!("a region holding {HIDDEN} bytes of the file is not the value: {other:?}")
            }
        }
    }

    /// The other two shapes a region can take: more than one of them, and none at all.
    ///
    /// Both are read off the pairs rather than off the file, so they are planted on a real
    /// signature's `/ByteRange` — which is also what keeps them honest as calibration: the
    /// document underneath is the one the test above calls [`Excluded::TheSignatureValue`].
    #[test]
    fn a_signed_range_leaving_out_two_regions_or_none_is_named() {
        let bytes = signed_document(
            "adbe.pkcs7.detached",
            "",
            Digest::Sha256,
            fixtures::detached,
        );
        let (document, signature) = only_signature(&bytes);
        let length = u64::try_from(bytes.len()).expect("a test file");

        let covered = Signature {
            byte_range: vec![(0, length)],
            ..signature.clone()
        };
        assert_eq!(
            covered.excluded(document.bytes()),
            Excluded::Nothing,
            "a single pair leaves nothing out, so the value is inside its own digest"
        );

        let [(_, before), (start, tail)] = signature.byte_range.as_slice() else {
            panic!("two pairs, got {:?}", signature.byte_range);
        };
        let split = Signature {
            byte_range: vec![
                (0, *before),
                (*start, tail.saturating_sub(8)),
                (start.saturating_add(*tail), 0),
            ],
            ..signature.clone()
        };
        assert_eq!(
            split.excluded(document.bytes()),
            Excluded::MoreThanOneRegion { regions: 2 },
            "eight bytes dropped out of the tail are a second region nobody signed"
        );
    }

    /// **Where a signed range may stop**, which §12.8.1 states in the sentence that starts it.
    ///
    /// > In case of multiple digital signatures this range shall be the sequence of bytes starting
    /// > from the "%PDF-" comment at the beginning of the PDF document to the end of the "%%EOF"
    /// > comment, possibly followed by an optional EOL marker, terminating the incremental update
    /// > that adds the digital signature dictionary to the document.
    ///
    /// [`Signature::coverage`] already refuses a range that does not begin at zero. This is the
    /// other end, and the planted defect is three bytes short of the marker — a range that has
    /// signed a prefix of a revision whose remainder the reader goes on to parse.
    #[test]
    fn a_signed_range_ends_at_an_end_of_file_marker_or_says_where_it_does_end() {
        let bytes = signed_document(
            "adbe.pkcs7.detached",
            "",
            Digest::Sha256,
            fixtures::detached,
        );
        let (document, signature) = only_signature(&bytes);
        assert_eq!(
            signature.signed_end(document.bytes()),
            SignedEnd::AtAnEndOfFileMarker,
            "the builder signs to the end of the file, whose last line is %%EOF"
        );

        let [first, (start, tail)] = signature.byte_range.as_slice() else {
            panic!("two pairs, got {:?}", signature.byte_range);
        };
        let short = Signature {
            byte_range: vec![*first, (*start, tail.saturating_sub(3))],
            ..signature.clone()
        };
        assert_eq!(
            short.signed_end(document.bytes()),
            SignedEnd::Elsewhere,
            "three bytes short of the marker is inside the revision rather than at its end"
        );

        let beyond = Signature {
            byte_range: vec![*first, (*start, tail.saturating_add(1))],
            ..signature.clone()
        };
        assert_eq!(
            beyond.signed_end(document.bytes()),
            SignedEnd::RangeNotInThisFile,
            "a range naming a byte the file does not have is refused rather than measured"
        );
    }

    /// §12.8.1 ends a signed range at the `%%EOF` "terminating the incremental update that adds
    /// the digital signature dictionary" (review 2387 Y31, ADR 9038). The planted defect is a
    /// string after the signature dictionary whose bytes are `%%EOF` and a LINE FEED, with the
    /// range stopping just after them: the bytes read as the marker and terminate nothing, and the
    /// rest of the revision — the string's close, the cross-reference section, the trailer — is
    /// parsed by every reader and under no digest.
    ///
    /// The calibration (trap 13) is the same signed revision with an update appended and the
    /// range at the revision's own marker, which is §12.8.1's shape and stays one.
    #[test]
    fn an_end_of_file_marker_inside_a_string_does_not_end_the_signed_revision() {
        use crate::verdict::binding::{Binding, Unbound};
        /// Hexadecimal characters reserved for the signature value.
        const ROOM: usize = 64;
        let find = |bytes: &[u8], needle: &[u8]| {
            bytes
                .windows(needle.len())
                .position(|window| window == needle)
                .expect("the builder wrote it")
        };
        let signed = |planted: &str, end_of: &dyn Fn(&[u8]) -> usize, appended: &[u8]| {
            let dictionary = format!(
                "<< /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                 /ByteRange [0000000000 0000000000 0000000000 0000000000] /Contents <{}> >>",
                "0".repeat(ROOM)
            );
            let mut bytes = document_bytes(&[
                "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /SigFlags 3 >> >>",
                "<< /Type /Pages /Count 0 /Kids [] >>",
                "<< /Unused true >>",
                "<< /FT /Sig /T (Signature1) /V 5 0 R /Subtype /Widget >>",
                &dictionary,
                planted,
            ]);
            let end = end_of(&bytes);
            bytes.extend_from_slice(appended);
            let open = find(&bytes, b"/Contents <").saturating_add(10);
            let close = open.saturating_add(ROOM).saturating_add(2);
            let range = format!(
                "[{:010} {open:010} {close:010} {:010}]",
                0,
                end.saturating_sub(close)
            );
            let placeholder = b"[0000000000 0000000000 0000000000 0000000000]";
            let at = find(&bytes, placeholder);
            bytes.splice(at..at.saturating_add(placeholder.len()), range.bytes());
            bytes
        };

        let planted = signed(
            "(%%EOF\n)",
            &|bytes| find(bytes, b"(%%EOF\n").saturating_add(b"(%%EOF\n".len()),
            b"",
        );
        let (document, signature) = only_signature(&planted);
        assert!(matches!(
            signature.coverage(document.bytes().len() as u64),
            Coverage::Unsigned { .. }
        ));
        assert_eq!(
            signature.signed_end(document.bytes()),
            SignedEnd::Elsewhere,
            "the marker's bytes inside a string terminate no update"
        );
        assert!(!signature.covers_its_revision(document.bytes()));
        assert_eq!(
            Binding::of_range(&signature, document.bytes()).range(),
            Some(&Unbound::StopsInsideARevision),
            "the verdict withholds the word over the unsigned rest of the revision"
        );

        // The calibration: an incremental update after the signed revision's own `%%EOF`.
        let first_section = |bytes: &[u8]| find(bytes, b"xref\n0 7");
        let honest_end = |bytes: &[u8]| bytes.len();
        let unappended = signed("(nothing)", &honest_end, b"");
        let section = first_section(&unappended);
        let update_at = unappended.len();
        let update = format!(
            "3 0 obj\n<< /Later true >>\nendobj\nxref\n3 1\n{update_at:010} 00000 n \ntrailer\n\
             << /Size 7 /Root 1 0 R /Prev {section} >>\nstartxref\n{}\n%%EOF\n",
            update_at.saturating_add("3 0 obj\n<< /Later true >>\nendobj\n".len())
        );
        let honest = signed("(nothing)", &honest_end, update.as_bytes());
        let (document, signature) = only_signature(&honest);
        assert!(matches!(
            signature.coverage(document.bytes().len() as u64),
            Coverage::Unsigned { .. }
        ));
        assert_eq!(
            signature.signed_end(document.bytes()),
            SignedEnd::AtAnEndOfFileMarker,
            "the signed revision's own marker, with a later update after it"
        );
        assert_eq!(
            Binding::of_range(&signature, document.bytes()).range(),
            None
        );
    }

    /// **§12.8.1's other rule about a byte range digest, and it is about the dictionary.**
    ///
    /// > When a byte range digest is present, all values in the signature dictionary shall be
    /// > direct objects.
    ///
    /// Worth reading rather than assuming, because resolving a reference is what hides it:
    /// `Document::get_key` gives a `/ByteRange` written as `6 0 R` and one written out in the
    /// dictionary the same way, and the first is an object a later incremental update can redefine
    /// while every byte the digest was taken over stays where it is. Both directions are asserted,
    /// because a list that is always empty has not been shown to look at anything.
    #[test]
    fn a_signature_dictionary_names_the_values_its_file_wrote_indirectly() {
        let indirect = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /SigFlags 3 >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Unused true >>",
            "<< /FT /Sig /T (Signature1) /V 5 0 R /Subtype /Widget >>",
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
             /ByteRange 6 0 R /Contents <00> /M 7 0 R >>",
            "[0 840 960 240]",
            "(D:20260801120000+02'00')",
        ]);
        let found = signatures(&indirect);
        let [signature] = found.as_slice() else {
            panic!("one signature, got {found:?}");
        };
        assert_eq!(
            signature.indirect_values,
            vec!["ByteRange".to_owned(), "M".to_owned()],
            "both values the file wrote as references, in the order a report prints them"
        );
        assert_eq!(
            signature.byte_range,
            vec![(0, 840), (960, 240)],
            "and the reference is still followed, which is why the departure needs saying"
        );

        let direct = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /SigFlags 3 >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Unused true >>",
            "<< /FT /Sig /T (Signature1) /V 5 0 R /Subtype /Widget >>",
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
             /ByteRange [0 840 960 240] /Contents <00> /M (D:20260801120000+02'00') >>",
        ]);
        let found = signatures(&direct);
        let [signature] = found.as_slice() else {
            panic!("one signature, got {found:?}");
        };
        assert!(
            signature.indirect_values.is_empty(),
            "the same dictionary written directly names nothing: {:?}",
            signature.indirect_values
        );
    }

    /// **Question 1 under each of ISO/TS 32001's four digests**, which no real document states.
    ///
    /// Section 5.1.4 adds SHA3-256, SHA3-384, SHA3-512 and SHAKE256 to Table 260's Message Digest
    /// entry for `adbe.pkcs7.detached` among others, so a signature may now record its byte-range
    /// digest with any of them — and `signature_algorithm_census` finds not one that does in 67 460
    /// documents. That is trap 8 exactly: the corpus cannot rank a requirement it does not
    /// exercise, so the witness is built here, one file per algorithm, and it is checked in both
    /// directions rather than only the agreeing one. ADR 0390.
    ///
    /// **Before this round each of these four reported [`Integrity::UnknownDigest`]**, which is
    /// what makes the test worth its lines: the assertion is that a report became an answer.
    #[test]
    fn a_signature_stating_one_of_iso_ts_32001s_digests_is_recomputed() {
        for digest in [
            Digest::Sha3_256,
            Digest::Sha3_384,
            Digest::Sha3_512,
            Digest::Shake256,
        ] {
            let bytes = signed_document("adbe.pkcs7.detached", "", digest, |recorded| {
                fixtures::detached_stating(digest, recorded)
            });
            let (document, signature) = only_signature(&bytes);
            assert_eq!(
                signature.integrity(document.bytes()),
                Integrity::Unchanged { digest },
                "{} recomputes to what the signature recorded",
                digest.name()
            );

            let mut altered = bytes.clone();
            let at = altered
                .windows(9)
                .position(|nine| nine == b"Signature")
                .expect("a byte inside the signed range");
            altered[at] = b'X';
            let (altered_document, altered_signature) = only_signature(&altered);
            assert_eq!(
                altered_signature.integrity(altered_document.bytes()),
                Integrity::Changed { digest },
                "{} notices one byte of the signed range moving",
                digest.name()
            );
        }
    }

    /// An identifier neither document names is still reported by its number, not skipped.
    ///
    /// The four arriving does not change what happens to a fifth, and this is the assertion that
    /// says so. `2.16.840.1.101.3.4.2.11` is the SHAKE**128** slot in the same arc — the nearest
    /// neighbour of one this program now computes, which is the identifier a widening mistake would
    /// most likely swallow.
    #[test]
    fn a_digest_outside_both_documents_still_reports_its_number() {
        let shake128 = [0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x0B];
        assert_eq!(Digest::from_oid(&shake128), None);
        assert_eq!(
            crate::x509::dotted(&shake128).as_deref(),
            Some("2.16.840.1.101.3.4.2.11"),
            "and the number a person would be shown is that one"
        );
    }

    /// The signature of the document, and the file it came from.
    fn only_signature(bytes: &[u8]) -> (Document, Signature) {
        let document = Document::open(bytes.to_vec()).expect("a valid file");
        let found = signatures(&document);
        let [signature] = found.as_slice() else {
            panic!("one signature, got {found:?}");
        };
        (document, signature.clone())
    }

    /// **Question 1, both ways round**: a document that has not changed, and one byte that did.
    ///
    /// §12.8.1: "The digest shall be recomputed and compared with the one stored in the document.
    /// Differences between the two indicates that modifications have been made since the document
    /// was signed". The second half of this test is the one worth having — a check that only ever
    /// says "unchanged" has not been shown to check anything — and the byte it moves is inside the
    /// signed range, not in the tail an incremental update is allowed to add.
    #[test]
    fn a_signed_document_says_whether_its_signed_bytes_moved() {
        let bytes = signed_document(
            "adbe.pkcs7.detached",
            "",
            Digest::Sha256,
            fixtures::detached,
        );
        let (document, signature) = only_signature(&bytes);
        assert_eq!(
            signature.coverage(bytes.len() as u64),
            Coverage::WholeFile,
            "the range names everything but the value"
        );
        assert_eq!(
            signature.integrity(document.bytes()),
            Integrity::Unchanged {
                digest: Digest::Sha256
            }
        );

        let mut altered = bytes.clone();
        let at = altered
            .windows(9)
            .position(|nine| nine == b"Signature")
            .expect("a byte inside the signed range");
        altered[at] = b'X';
        let (altered_document, altered_signature) = only_signature(&altered);
        assert_eq!(
            altered_signature.integrity(altered_document.bytes()),
            Integrity::Changed {
                digest: Digest::Sha256
            },
            "one byte of the signed range, and the recomputed digest no longer matches"
        );

        // And a byte *after* the signed range is §12.8.1's NOTE 1 — an incremental update — which
        // the digest is not entitled to notice and `Coverage` is.
        let mut appended = bytes.clone();
        appended.extend_from_slice(b"% a later revision would go here\n");
        let (appended_document, appended_signature) = only_signature(&appended);
        assert_eq!(
            appended_signature.integrity(appended_document.bytes()),
            Integrity::Unchanged {
                digest: Digest::Sha256
            }
        );
        assert_eq!(
            appended_signature.coverage(appended.len() as u64),
            Coverage::Unsigned { tail: 33 }
        );
    }

    /// A signed document answers the same through a file on disk as through its bytes.
    ///
    /// The digest is fed a window at a time off the disk (ADR 0812), and this pins that the
    /// windows add up to the range: the same `Integrity` and `Authenticity`, exact, on a range
    /// wider than one window — the fixture is padded past several of them — and after a byte
    /// inside the range moves. The corpus's real signatures do the same in
    /// `tests/signatures.rs::every_corpus_signature_answers_the_same_on_disk`.
    #[test]
    fn a_signed_document_answers_the_same_on_disk_as_in_memory() {
        let bytes = signed_document(
            "adbe.pkcs7.detached",
            &"% padding so the range spans several windows\n".repeat(8000),
            Digest::Sha256,
            fixtures::detached,
        );
        assert!(bytes.len() > 3 * super::SIGNED_WINDOW);
        // A directory of this run's own, removed when dropped: a name from the process id alone
        // would be a dead run's directory once the kernel hands its id to this one (record 2618).
        let directory = tempfile::Builder::new()
            .prefix("pdf-signature-on-disk-")
            .tempdir()
            .expect("a temporary directory");
        let path = directory.path().join("signed.pdf");
        std::fs::write(&path, &bytes).expect("the fixture is written");

        let (in_memory, signature) = only_signature(&bytes);
        let on_disk = Document::open(FileBytes::on_disk(&path).expect("opens")).expect("opens");
        let expected = signature.integrity(in_memory.bytes());
        assert_eq!(
            expected,
            Integrity::Unchanged {
                digest: Digest::Sha256
            }
        );
        assert_eq!(signature.integrity(on_disk.bytes()), expected);
        assert_eq!(
            signature.authenticity(on_disk.bytes()),
            signature.authenticity(in_memory.bytes())
        );
        assert_eq!(
            signature
                .signed_digests(on_disk.bytes(), &Digest::ALL)
                .expect("in the file"),
            signature
                .signed_digests(in_memory.bytes(), &Digest::ALL)
                .expect("in the file"),
            "every algorithm agrees between the two routes"
        );

        // One byte of the range, deep in the padding: both routes see it move.
        let mut altered = bytes.clone();
        let at = altered.len() / 2;
        altered[at] = altered[at].wrapping_add(1);
        std::fs::write(&path, &altered).expect("the altered fixture is written");
        let (altered_memory, altered_signature) = only_signature(&altered);
        let altered_disk =
            Document::open(FileBytes::on_disk(&path).expect("opens")).expect("opens");
        assert_eq!(
            altered_signature.integrity(altered_disk.bytes()),
            Integrity::Changed {
                digest: Digest::Sha256
            }
        );
        assert_eq!(
            altered_signature.integrity(altered_disk.bytes()),
            altered_signature.integrity(altered_memory.bytes())
        );

        // A file that shrinks under the reader is refused by name, never reported as changed:
        // the document was opened at the full length and the file is then cut inside the range.
        let shrunk = Document::open(FileBytes::on_disk(&path).expect("opens")).expect("opens");
        std::fs::write(&path, &altered[..altered.len() / 2]).expect("the file is cut");
        assert_eq!(
            altered_signature.integrity(shrunk.bytes()),
            Integrity::RangeNotReadable
        );
        // This fixture's signature is over its signed attributes, so `authenticity` never reads
        // the range and answers as it did before the cut; the same refusal on the path that does
        // read it — §12.8.3.2's, and a signer with no signed attributes — is `From<RangeProblem>`.
        assert_eq!(
            altered_signature.authenticity(shrunk.bytes()),
            altered_signature.authenticity(altered_memory.bytes())
        );
        assert_eq!(
            altered_signature.signed_digests(shrunk.bytes(), &[Digest::Sha1]),
            Err(super::RangeProblem::NotReadable)
        );
    }

    /// What the digest window costs, printed: the committed 19 MB document's whole extent as a
    /// range, through four windows and held whole.
    ///
    /// ```sh
    /// cargo test --release -p pdf-model --lib -- --ignored --nocapture the_window_a_signed_range
    /// ```
    ///
    /// Ignored because it is a measurement and not a check, and a wall clock in a test is a
    /// coin toss under load; what it pins is written in ADR 0812 beside [`super::SIGNED_WINDOW`].
    #[test]
    // not a gate: a measurement of the digest window, printed, not a check (ADR 0812)
    #[ignore = "a measurement, printed: run with --ignored --nocapture"]
    fn the_window_a_signed_range_is_digested_through_is_priced() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../doc/ISO_32000-2_sponsored_EC3.pdf");
        let on_disk = FileBytes::on_disk(&path).expect("the committed document opens");
        let length = u64::try_from(on_disk.len()).expect("a length");
        let (_, base) = only_signature(&signed_document(
            "adbe.pkcs7.detached",
            "",
            Digest::Sha256,
            fixtures::detached,
        ));
        let signature = Signature {
            byte_range: vec![(0, length / 2), (length / 2, length - length / 2)],
            ..base
        };
        let time = |window: usize| {
            let started = std::time::Instant::now();
            let mut hasher = Digest::Sha256.hasher();
            signature
                .each_signed_window_of(&on_disk, window, |bytes| hasher.update(bytes))
                .expect("in the file");
            (hasher.finish(), started.elapsed())
        };
        let (whole, whole_took) = time(on_disk.len());
        for window in [4 * 1024, 64 * 1024, 1024 * 1024, 16 * 1024 * 1024] {
            let (digest, took) = time(window);
            assert_eq!(digest, whole);
            println!(
                "window {:>9} B: {:>7.2} ms  (whole range held at once: {:.2} ms)",
                window,
                took.as_secs_f64() * 1e3,
                whole_took.as_secs_f64() * 1e3
            );
        }
    }

    /// A signer with no signed attributes records no digest, and the program says which it is.
    ///
    /// RFC 5652 then signs the encapsulated content directly, so question 1 has no answer that
    /// does not come through question 2's public key. `bug854315.pdf` is this shape, which is why
    /// the corpus gate holds the count at one rather than at zero.
    #[test]
    fn a_signature_with_no_message_digest_says_the_answer_is_under_the_key() {
        let bytes = signed_document("adbe.pkcs7.detached", "", Digest::Sha256, |_| {
            fixtures::without_signed_attributes()
        });
        let (document, signature) = only_signature(&bytes);
        assert_eq!(
            signature.integrity(document.bytes()),
            Integrity::UnderTheSignersKey
        );
    }

    /// §12.8.3.3.1's `adbe.pkcs7.sha1` commits to the digest in its *content*, and its attribute
    /// commits to the content.
    ///
    /// The clause puts "\[t]he SHA-1 digest of the document's byte range" in the encapsulated
    /// content and makes the `message-digest` attribute a digest of *that* (RFC 5652 section 11.2),
    /// so the two are different values and comparing the attribute with the document would report
    /// a document that never changed as one that did. **Both links are compared**: the second
    /// case keeps the content right and the attribute wrong, which is a content written after the
    /// signature over the attributes was made, and RFC 5652 section 5.6 makes the attribute's
    /// match a condition of the signature's validity. The corpus's only witness is a fuzzed file,
    /// so this is the shape the clause states rather than the shape one document happens to have
    /// (trap 8).
    #[test]
    fn an_encapsulating_signature_is_checked_against_its_content_and_its_attribute() {
        let bytes = signed_document("adbe.pkcs7.sha1", "", Digest::Sha1, fixtures::encapsulating);
        let (document, signature) = only_signature(&bytes);
        assert_eq!(
            signature.integrity(document.bytes()),
            Integrity::Unchanged {
                digest: Digest::Sha1
            }
        );

        // The content is the document's digest and the attribute commits to something else.
        let unbound = signed_document("adbe.pkcs7.sha1", "", Digest::Sha1, |digest| {
            fixtures::encapsulating_attesting(digest, &[0xFF; 32])
        });
        let (unbound_document, unbound_signature) = only_signature(&unbound);
        assert_eq!(
            unbound_signature.integrity(unbound_document.bytes()),
            Integrity::Changed {
                digest: Digest::Sha1
            },
            "a digest the signed attributes do not commit to is no recorded digest"
        );

        // And a value that states that sub-filter without encapsulating anything is unreadable
        // rather than silently compared against the attribute.
        let detached = signed_document("adbe.pkcs7.sha1", "", Digest::Sha1, fixtures::detached);
        let (detached_document, detached_signature) = only_signature(&detached);
        assert_eq!(
            detached_signature.integrity(detached_document.bytes()),
            Integrity::Unreadable(crate::cms::CmsError::MalformedSignedData)
        );
    }

    /// §12.8.3.3.1's `adbe.pkcs7.detached`: "No data shall be encapsulated in the CMS `SignedData`
    /// field." A value that does, with no signed attributes, signs what it encapsulates and nothing
    /// of the document — and a detached value whose attributes hold no `message-digest` binds the
    /// document no better. Neither is [`Integrity::UnderTheSignersKey`], which a verified signature
    /// would settle; the value without attributes *and* without content still is.
    #[test]
    fn a_detached_value_with_no_digest_of_the_document_says_so() {
        let encapsulating = signed_document("adbe.pkcs7.detached", "", Digest::Sha256, |_| {
            fixtures::encapsulating_without_signed_attributes(b"not this document")
        });
        let (document, signature) = only_signature(&encapsulating);
        assert_eq!(
            signature.integrity(document.bytes()),
            Integrity::NoDigestOfTheDocument
        );

        let attributes_without_digest =
            signed_document("adbe.pkcs7.detached", "", Digest::Sha256, |_| {
                fixtures::detached_without_message_digest()
            });
        let (document, signature) = only_signature(&attributes_without_digest);
        assert_eq!(
            signature.integrity(document.bytes()),
            Integrity::NoDigestOfTheDocument
        );
    }

    /// §12.8.3.2's PKCS #1 signature is refused before its value is even looked at.
    ///
    /// The clause makes `adbe.x509.rsa_sha1` "the only value of `SubFilter` that should be used" for
    /// PKCS #1, and such a value is the RSA signature itself with the digest inside it. Reading it
    /// as a CMS object would report "not a CMS `ContentInfo`", which is true and useless; what a
    /// person needs to hear is that the answer is behind the signer's key.
    #[test]
    fn a_pkcs1_signature_names_the_key_rather_than_the_encoding() {
        let bytes = signed_document("adbe.x509.rsa_sha1", "", Digest::Sha1, |_| {
            vec![0x01, 0x02, 0x03]
        });
        let (document, signature) = only_signature(&bytes);
        assert_eq!(
            signature.integrity(document.bytes()),
            Integrity::UnderTheSignersKey
        );
    }

    /// The whole of question 2, on the one signature format no corpus document uses.
    ///
    /// §12.8.3.2's `adbe.x509.rsa_sha1` has no CMS object at all: `/Contents` is the PKCS #1
    /// signature over the byte range and `/Cert` is where the certificate lives. So this is the
    /// one case a [`Signature`] can be assembled for directly, over bytes chosen here — which is
    /// also the one place a *positive* verification is testable without a private key in the
    /// tree. The key, the certificate and the signature are `pkcs1`'s and `x509`'s test vector.
    #[test]
    fn a_pkcs1_signature_verifies_against_the_certificate_in_its_cert_entry() {
        let file = b"the signed bytes";
        let signature = pkcs1_signature(file.len() as u64, hex(CERTIFICATE));
        assert_eq!(
            signature.authenticity(&FileBytes::from(file)),
            Authenticity::Verified {
                digest: Digest::Sha256,
                family: Family::Rsa,
                key_bits: 2048,
                over: Signed::TheDocumentsBytes,
            },
            "and the digest is found by trying the six, because nothing states it"
        );
        // §12.8.3.2's signature is over the document's own bytes, so question 2 settles question
        // 1 here: change one byte of the file and the same signature stops verifying.
        assert_eq!(
            signature.authenticity(&FileBytes::from(b"the signed byteS")),
            Authenticity::NotUnderThatKey {
                digest: Digest::Sha1,
                family: Family::Rsa,
                key_bits: 2048,
                over: Signed::TheDocumentsBytes,
            }
        );
        assert!(
            Signed::TheDocumentsBytes.binds_the_document(),
            "which is what this variant is for"
        );
    }

    /// A key this `/SubFilter` may not carry is named by its number, not skipped and not verified.
    ///
    /// **Table 260 says "No" to ECDSA in its `adbe.x509.rsa_sha1` column**, exactly as it does to
    /// DSA there, so a `/Cert` holding a P-256 key is a file departing from the table rather than
    /// a case this program owes a verification — even now that it verifies that family through
    /// CMS. What is exercised is that `pkcs1_authenticity` reports such a key by its identifier
    /// instead of reaching for the curve, on a real P-256 certificate rather than a hand-made
    /// shape.
    #[test]
    fn a_key_this_program_cannot_verify_is_named_by_its_object_identifier() {
        let file = b"the signed bytes";
        let signature = pkcs1_signature(file.len() as u64, hex(EC_CERTIFICATE));
        assert_eq!(
            signature.authenticity(&FileBytes::from(file)),
            Authenticity::KeyNotVerifiable {
                algorithm: "1.2.840.10045.2.1".to_owned(),
            },
            "id-ecPublicKey, printed rather than named"
        );
    }

    /// A `/Cert` with nothing in it is §12.8.3.2's requirement unmet, and says so.
    #[test]
    fn a_pkcs1_signature_with_no_certificate_has_no_key_to_verify_against() {
        let file = b"the signed bytes";
        let mut signature = pkcs1_signature(file.len() as u64, Vec::new());
        signature.chain = Vec::new();
        assert_eq!(
            signature.authenticity(&FileBytes::from(file)),
            Authenticity::NoSignerCertificate { certificates: 0 }
        );
    }

    /// A signature algorithm outside RFC 8017's PKCS #1 v1.5 identifiers is named, not attempted.
    ///
    /// The fixture's `signatureAlgorithm` is SHA-256's own identifier, which is not a public-key
    /// algorithm at all — so this is the shape a producer writing `id-RSASSA-PSS`, DSA or ECDSA
    /// would reach, and what a person is told is the number the file states.
    #[test]
    fn a_signature_algorithm_this_program_does_not_verify_is_named() {
        let bytes = signed_document("adbe.pkcs7.detached", "", Digest::Sha256, |digest| {
            fixtures::detached(digest)
        });
        let (document, signature) = only_signature(&bytes);
        assert_eq!(
            signature.authenticity(document.bytes()),
            Authenticity::AlgorithmNotVerifiable {
                algorithm: "2.16.840.1.101.3.4.2.1".to_owned(),
            }
        );
    }

    /// **§12.8.3.2 puts the chain in the dictionary, so a path is built from there or from nowhere.**
    ///
    /// The clause states it outright — "[t]he certificate chain of the signer shall be stored in
    /// the Cert entry" — and this `/SubFilter`'s `/Contents` is a PKCS #1 signature with no CMS
    /// object in it at all, so the route every other signature format takes finds nothing (ADR
    /// 1076). Answering `NoPathToAnyAnchor` with nothing examined would read as *this file
    /// carries too few certificates* about a file carrying exactly the one the clause asks for.
    ///
    /// The certificate here is self-signed, so supplying it is supplying the root of a one-long
    /// chain — which is what the negative beside it calibrates: a different root reaches nothing.
    #[test]
    fn a_pkcs1_signatures_path_is_built_from_its_cert_entry() {
        let file = b"the signed bytes";
        let signature = pkcs1_signature(file.len() as u64, hex(CERTIFICATE));
        let anchor = hex(CERTIFICATE);
        let anchor = crate::x509::parse(&anchor).expect("the fixture certificate parses");
        let at = anchor
            .validity
            .expect("the fixture certificate states a validity period")
            .not_before;
        let anchors = crate::trust::TrustAnchors::of(std::slice::from_ref(&anchor));
        assert!(
            matches!(
                signature.trust(&anchors, &crate::revocation::Material::none(), at),
                crate::trust::Trust::Anchored {
                    length: 1,
                    revocation: crate::revocation::Revocation::NotChecked,
                    ..
                }
            ),
            "the chain the clause puts in /Cert is the pool the path is built from"
        );
        // And the calibration: a root that issued nothing here reaches nothing, so the assertion
        // above is about the path and not about the certificate happening to parse (trap 13).
        let other = hex(crate::trust::tests::fixtures::ROOT);
        let other = crate::x509::parse(&other).expect("the other fixture root parses");
        let others = crate::trust::TrustAnchors::of(std::slice::from_ref(&other));
        assert!(
            matches!(
                signature.trust(&others, &crate::revocation::Material::none(), at),
                crate::trust::Trust::NoPathToAnyAnchor { .. }
            ),
            "somebody else's root ends nothing"
        );
        // And with no anchor it is this program's own answer, unchanged (ADR 1039).
        assert_eq!(
            signature.trust(
                &crate::trust::TrustAnchors::none(),
                &crate::revocation::Material::none(),
                at
            ),
            crate::trust::Trust::NoAnchorSupplied
        );
    }

    /// A §12.8.3.2 signature over the whole of `file`, with `certificate` in its `/Cert`.
    fn pkcs1_signature(length: u64, certificate: Vec<u8>) -> Signature {
        Signature {
            timestamp: false,
            handler: Some("Adobe.PPKLite".to_owned()),
            sub_filter: Some("adbe.x509.rsa_sha1".to_owned()),
            byte_range: vec![(0, length)],
            contents: hex(PKCS1_SIGNATURE),
            certificate_chain: true,
            chain: vec![certificate],
            name: None,
            signed_at: None,
            location: None,
            reason: None,
            contact: None,
            changes: None,
            certification: false,
            format_version: None,
            indirect_values: Vec::new(),
            reference_digests: Vec::new(),
        }
    }

    /// **Table 260's second algorithm family, all the way through.**
    ///
    /// The `dsa` module's own tests exercise FIPS 186-4 section 4.7 on a key and a signature; this
    /// exercises everything between a signature dictionary and that call — the `SignerInfo`'s
    /// `signatureAlgorithm` being recognised as DSA, the signer's certificate being found among
    /// the ones the value carries by RFC 5652's issuer and serial number, `x509` reading a
    /// `Dss-Parms` key out of it, and the answer naming the family rather than assuming RSA.
    ///
    /// **No corpus document could stand in.** 67 460 were read for this round — `doc/pdf.js`'s
    /// 974, `doc/corpora`'s 275 and the `SafeDocs` crawl's 66 211 — and their 811 signature
    /// dictionaries name RSA and, once, ECDSA. Not one names DSA, which `CLAUDE.md`'s trap 8 says
    /// is a fact about documents rather than about the standard.
    #[test]
    fn a_dsa_signature_verifies_through_the_whole_path_a_document_takes() {
        let file = b"the signed bytes";
        let certificate = hex(crate::dsa::fixtures::CERTIFICATE);
        let parsed = crate::x509::parse(&certificate).expect("a certificate");
        let signature = Signature {
            timestamp: false,
            handler: Some("Adobe.PPKLite".to_owned()),
            sub_filter: Some("adbe.pkcs7.detached".to_owned()),
            byte_range: vec![(0, file.len() as u64)],
            contents: fixtures::detached_dsa(
                &certificate,
                parsed.issuer,
                parsed.serial_number,
                &hex(crate::dsa::fixtures::SIGNATURE),
            ),
            certificate_chain: false,
            chain: Vec::new(),
            name: None,
            signed_at: None,
            location: None,
            reason: None,
            contact: None,
            changes: None,
            certification: false,
            format_version: None,
            indirect_values: Vec::new(),
            reference_digests: Vec::new(),
        };
        assert_eq!(
            signature.authenticity(&FileBytes::from(file)),
            Authenticity::Verified {
                digest: Digest::Sha256,
                family: Family::Dsa,
                key_bits: 2048,
                over: Signed::TheDocumentsBytes,
            },
            "the signer states no signed attributes, so RFC 5652 signs the byte range itself"
        );
        // And question 2 settles question 1 in this shape, which is what `Signed` records.
        assert_eq!(
            signature.authenticity(&FileBytes::from(b"the signed byteS")),
            Authenticity::NotUnderThatKey {
                digest: Digest::Sha256,
                family: Family::Dsa,
                key_bits: 2048,
                over: Signed::TheDocumentsBytes,
            }
        );
    }

    /// **Table 260's third algorithm family, all the way through, on the NIST three and on
    /// brainpoolP512r1.**
    ///
    /// The `ecdsa` module's own tests exercise the arithmetic on a key and a signature; this
    /// exercises everything between a signature dictionary and that call — the `SignerInfo`'s
    /// `signatureAlgorithm` recognised as one of RFC 5758 section 3.2's `ecdsa-with-SHA*`, the
    /// signer's certificate found among the ones the value carries, `x509` reading RFC 5480's
    /// `namedCurve` and SEC1 point out of it, and the answer naming the curve rather than a key
    /// width alone.
    ///
    /// **The corpus has one witness and it cannot stand in for this.** One signature of 811 in
    /// 67 460 documents is `ecdsa-with-SHA256` over a DER `ECDSA-Sig-Value`, and it verifies —
    /// that is the demand-side evidence, taken by `examples/signature_algorithm_census`. What it
    /// cannot give is a *positive* verification over bytes this test chose, because nobody here
    /// holds that signer's private key, and it exercises one curve of three.
    #[test]
    fn an_ecdsa_signature_verifies_through_the_whole_path_a_document_takes() {
        use crate::ecdsa::fixtures as ec;
        let file = b"the signed bytes";
        // RFC 5758 section 3.2's `ecdsa-with-SHA256`, `-SHA384` and `-SHA512`, as `const_oid`
        // reads them out of the registry rather than as digits written here.
        for (certificate, value, digest, curve, algorithm) in [
            (
                ec::P256_CERTIFICATE,
                ec::P256_SIGNATURE,
                Digest::Sha256,
                crate::ecdsa::Curve::P256,
                const_oid::db::rfc5912::ECDSA_WITH_SHA_256,
            ),
            (
                ec::P384_CERTIFICATE,
                ec::P384_SIGNATURE,
                Digest::Sha384,
                crate::ecdsa::Curve::P384,
                const_oid::db::rfc5912::ECDSA_WITH_SHA_384,
            ),
            (
                ec::P521_CERTIFICATE,
                ec::P521_SIGNATURE,
                Digest::Sha512,
                crate::ecdsa::Curve::P521,
                const_oid::db::rfc5912::ECDSA_WITH_SHA_512,
            ),
            // The curve whose constants are this tree's own (ADR 1385), on the same path.
            (
                ec::BP512_CERTIFICATE,
                ec::BP512_SIGNATURE,
                Digest::Sha512,
                crate::ecdsa::Curve::BrainpoolP512r1,
                const_oid::db::rfc5912::ECDSA_WITH_SHA_512,
            ),
        ] {
            let certificate = ec::hex(certificate);
            let parsed = crate::x509::parse(&certificate).expect("a certificate");
            let signature = curve_signature(fixtures::detached_curve(
                &certificate,
                parsed.issuer,
                parsed.serial_number,
                digest,
                algorithm.as_bytes(),
                &ec::hex(value),
            ));
            assert_eq!(
                signature.authenticity(&FileBytes::from(file)),
                Authenticity::Verified {
                    digest,
                    family: Family::Ecdsa(curve),
                    key_bits: curve.bits(),
                    over: Signed::TheDocumentsBytes,
                },
                "{}",
                curve.name()
            );
            assert_eq!(
                signature.authenticity(&FileBytes::from(b"the signed byteS")),
                Authenticity::NotUnderThatKey {
                    digest,
                    family: Family::Ecdsa(curve),
                    key_bits: curve.bits(),
                    over: Signed::TheDocumentsBytes,
                },
                "{}",
                curve.name()
            );
        }
    }

    /// **The row ISO/TS 32002 section 5.1.2 adds to Table 260, all the way through.**
    ///
    /// The difference from every other family, and the reason this test exists beside `eddsa`'s
    /// own: RFC 8032's Ed25519 signs the *message*, so what `authenticity` hands the verifier is
    /// the byte range's parts rather than a digest of them. A path that computed a digest and
    /// passed that instead would fail here and nowhere else.
    ///
    /// **No corpus document could stand in.** Not one of the 811 signature dictionaries in 67 460
    /// documents states an `EdDSA` algorithm or an Edwards key, which `CLAUDE.md`'s trap 8 says is a
    /// fact about documents rather than about the standard — the same footing DSA is on.
    #[test]
    fn an_ed25519_signature_verifies_through_the_whole_path_a_document_takes() {
        let file = b"the signed bytes";
        let certificate = crate::ecdsa::fixtures::hex(crate::eddsa::fixtures::ED25519_CERTIFICATE);
        let parsed = crate::x509::parse(&certificate).expect("a certificate");
        let signature = curve_signature(fixtures::detached_curve(
            &certificate,
            parsed.issuer,
            parsed.serial_number,
            // ISO/TS 32002 Table 4 pairs Ed25519 with SHA512, and that is what a conforming
            // `SignerInfo` states — it describes the content digest, not a parameter of RFC
            // 8032's signature.
            Digest::Sha512,
            crate::eddsa::ID_ED25519.as_bytes(),
            &crate::ecdsa::fixtures::hex(crate::eddsa::fixtures::ED25519_SIGNATURE),
        ));
        assert_eq!(
            signature.authenticity(&FileBytes::from(file)),
            Authenticity::Verified {
                digest: Digest::Sha512,
                family: Family::EdDsa(crate::eddsa::Curve::Ed25519),
                key_bits: 256,
                over: Signed::TheDocumentsBytes,
            }
        );
        assert_eq!(
            signature.authenticity(&FileBytes::from(b"the signed byteS")),
            Authenticity::NotUnderThatKey {
                digest: Digest::Sha512,
                family: Family::EdDsa(crate::eddsa::Curve::Ed25519),
                key_bits: 256,
                over: Signed::TheDocumentsBytes,
            }
        );
    }

    /// **ISO/TS 32002 Table 4's second curve, all the way through**, on the arithmetic that is this
    /// tree's own (ADR 1386): a `SignerInfo` with no signed attributes, so RFC 8032's `M` is the
    /// byte range itself, and — RFC 8419 section 3.2 — `id-shake256` as its `digestAlgorithm`.
    #[test]
    fn an_ed448_signature_verifies_through_the_whole_path_a_document_takes() {
        use crate::eddsa::{Curve, fixtures};
        let certificate = crate::ecdsa::fixtures::hex(fixtures::ED448_CERTIFICATE);
        let parsed = crate::x509::parse(&certificate).expect("a certificate");
        let signature = curve_signature(self::fixtures::detached_curve(
            &certificate,
            parsed.issuer,
            parsed.serial_number,
            Digest::Shake256,
            crate::eddsa::ID_ED448.as_bytes(),
            &crate::ecdsa::fixtures::hex(fixtures::ED448_SIGNATURE),
        ));
        assert_eq!(
            signature.authenticity(&FileBytes::from(b"the signed bytes")),
            Authenticity::Verified {
                digest: Digest::Shake256,
                family: Family::EdDsa(Curve::Ed448),
                key_bits: 456,
                over: Signed::TheDocumentsBytes,
            }
        );
        assert_eq!(
            signature.authenticity(&FileBytes::from(b"the signed byteS")),
            Authenticity::NotUnderThatKey {
                digest: Digest::Shake256,
                family: Family::EdDsa(Curve::Ed448),
                key_bits: 456,
                over: Signed::TheDocumentsBytes,
            }
        );
        // RFC 8419 section 2.4: the signature's identifier is the key's. `id-Ed25519` over an
        // Ed448 key is two claims that cannot both hold, and neither is chosen.
        let crossed = curve_signature(self::fixtures::detached_curve(
            &certificate,
            parsed.issuer,
            parsed.serial_number,
            Digest::Shake256,
            crate::eddsa::ID_ED25519.as_bytes(),
            &crate::ecdsa::fixtures::hex(fixtures::ED448_SIGNATURE),
        ));
        assert!(matches!(
            crossed.authenticity(&FileBytes::from(b"the signed bytes")),
            Authenticity::KeyDoesNotMatchAlgorithm { .. }
        ));
    }

    /// The two curves whose arithmetic is this tree's own, through a CMS value a second
    /// implementation wrote **with signed attributes** — RFC 8419 section 3.1's preferred form and
    /// RFC 5652 section 5.4's other input, so the signature is over the DER `signedAttrs` and the
    /// document is reached through question 1's `message-digest`.
    ///
    /// Each was made once, detached, over `b"the signed bytes"`:
    ///
    /// ```sh
    /// openssl cms -sign -binary -in msg.bin -signer cert.pem -inkey key.pem -md shake256 \
    ///     -outform der -out ed448.p7          # -md sha512 for brainpoolP512r1
    /// ```
    ///
    /// OpenSSL states `id-shake256` for the Ed448 value where RFC 8419 section 3.1 asks for
    /// `id-shake256-len` — evidence about that implementation, and a value RFC 8702 section 3.1
    /// admits at 64 octets, which is what [`Digest::Shake256`] computes.
    #[test]
    fn signed_attributes_over_the_two_curves_of_this_trees_own_verify() {
        const ED448_CMS: &str = "\
        308203af06092a864886f70d010702a08203a03082039c020101310d300b060960864801650304020c300b06\
        092a864886f70d010701a08201a4308201a030820120a00302010202144b99d2b6ca489f6be3db3dc7555f21\
        2c08b3e7ed300506032b65713020311e301c06035504030c157064662d766965776572206564343438207465\
        7374301e170d3236303932383232303032315a170d3336303932353232303032315a3020311e301c06035504\
        030c157064662d76696577657220656434343820746573743043300506032b6571033a008497a6a716b7c7d8\
        bdeb1091ec6e7578598ebf9cd8ba5cf363c2ca212b6304024f223a3091aebd8c3bab77ddfff11c64a28e0c83\
        24480e9e00a3533051301d0603551d0e04160414f9f056b240f995f8c0501e1df3e5852f73c9226b301f0603\
        551d23041830168014f9f056b240f995f8c0501e1df3e5852f73c9226b300f0603551d130101ff0405300301\
        01ff300506032b6571037300e3c7b7cb8e36db066261be3830121c624f800238e683844535e0441eef348941\
        8245bca24ec6e645f3a0de8d0e965229f7437e012edb60840006efe2af7d3dbbcc6895e3ac883fea5b4c5ae3\
        79f947ed609a9de5ce953a8afe9a7b9e1ea46672f27e813eb08d679c4a3c65a409be33173600318201d13082\
        01cd02010130383020311e301c06035504030c157064662d766965776572206564343438207465737402144b\
        99d2b6ca489f6be3db3dc7555f212c08b3e7ed300b060960864801650304020ca0820104301806092a864886\
        f70d010903310b06092a864886f70d010701301c06092a864886f70d010905310f170d323630393238323230\
        3032355a304f06092a864886f70d01090431420440017da80e80fdae44e84f9ac1d358ddac1d44a45acfd25a\
        fbfa42d0718fd3cd99bc8a3fec0df2dfd0afc22acd99a7d2f76d732d0f7fc05bbf5d44a3d7393ff997307906\
        092a864886f70d01090f316c306a300b060960864801650304012a300b0609608648016503040116300b0609\
        608648016503040102300a06082a864886f70d0307300e06082a864886f70d030202020080300d06082a8648\
        86f70d0302020140300706052b0e030207300d06082a864886f70d0302020128300506032b65710472c22450\
        ddbe5782ae7439b8e5c27fb091bcf28408e9e9639f6b5eae077ff803e6df6338be039181e88abd59770c0fe1\
        308afcd640e099d28200dcbdfb914192f4d22379929cd5e6581d8df7cce164c0cb3356f3c95bc7937d14f2af\
        8004e835a6b172f19c2119ea7c55dae829c87cd14b2400";
        const BP512_CMS: &str = "\
        3082044406092a864886f70d010702a082043530820431020101310d300b0609608648016503040203300b06\
        092a864886f70d010701a082021e3082021a3082017ea003020102021415a9c91c3d098038d2741f633d2f0e\
        735a090f5a300a06082a8648ce3d0403043020311e301c06035504030c157064662d76696577657220627035\
        31322074657374301e170d3236303932383232303335325a170d3336303932353232303335325a3020311e30\
        1c06035504030c157064662d766965776572206270353132207465737430819b301406072a8648ce3d020106\
        092b240303020801010d0381820004726eab70a8443062d788273f96684838b15004289b9cf8c4edbd81b80c\
        f3dc920b3221c5757b68948fd19b5677ec11621f27490f2178a8b77909bd5d6b1a084f092b49028057e4c153\
        be0a0b539c5fcfd19ded10c09aec1c7291c9362eabb240ed10bb570a30b6c1933d762d7b3a5e05a81d8cc7f6\
        70677d8233ccc65bb4dfc5a3533051301d0603551d0e04160414ffa60b10ca438e9e75da37bd260e83c4a82f\
        18af301f0603551d23041830168014ffa60b10ca438e9e75da37bd260e83c4a82f18af300f0603551d130101\
        ff040530030101ff300a06082a8648ce3d0403040381890030818502410095dce7c799c19c63f7b4be9a4df1\
        fdfb4e9c0ff01cd7363bfd94f136774072dcb1b4663d3c78857b50045b5ba46baabd3647a5dcb1fd5fb1a7be\
        13f9fc1e6dc4024000efdc1303d76c262214346e63747bbd2ea5eac5b2e51a0f1414cfba436fd32f94ed15bd\
        47b6359ff3bde280cccf820b138c73704508c3cfc89505a2693caea8318201ec308201e80201013038302031\
        1e301c06035504030c157064662d7669657765722062703531322074657374021415a9c91c3d098038d2741f\
        633d2f0e735a090f5a300b0609608648016503040203a0820104301806092a864886f70d010903310b06092a\
        864886f70d010701301c06092a864886f70d010905310f170d3236303932383232303335325a304f06092a86\
        4886f70d01090431420440dea339b10b3f0bf1c1a04ace6fd86110b4862c92c586a01ab7f2c99d370a3883e3\
        86da0f5f477542be65a2b901788770e24ec021a16f5eead4e560c05fb78bae307906092a864886f70d01090f\
        316c306a300b060960864801650304012a300b0609608648016503040116300b060960864801650304010230\
        0a06082a864886f70d0307300e06082a864886f70d030202020080300d06082a864886f70d03020201403007\
        06052b0e030207300d06082a864886f70d0302020128300a06082a8648ce3d0403040481873081840240712c\
        32e28dd9c517f60701a0d3ae7f63426b25b859838a9cd12f38bba78923c189b62ef6c6bc9087957438c15ece\
        27f60b7283f19b8494bd040eb98c3bb95b33024050183f692002e57ecc9e7d24db7ed96c3a2a4cb220659bd5\
        b03b4fab1d681755fe8482401ba67b5b17963b52721699f9a27aee342f27551df9bfe5b60be84d3a";
        for (value, digest, family, key_bits) in [
            (
                ED448_CMS,
                Digest::Shake256,
                Family::EdDsa(crate::eddsa::Curve::Ed448),
                456,
            ),
            (
                BP512_CMS,
                Digest::Sha512,
                Family::Ecdsa(crate::ecdsa::Curve::BrainpoolP512r1),
                512,
            ),
        ] {
            let signature = curve_signature(hex(value));
            let file = FileBytes::from(b"the signed bytes");
            assert_eq!(
                signature.integrity(&file),
                Integrity::Unchanged { digest },
                "{}",
                family.name()
            );
            assert_eq!(
                signature.authenticity(&file),
                Authenticity::Verified {
                    digest,
                    family,
                    key_bits,
                    over: Signed::SignedAttributes,
                },
                "{}",
                family.name()
            );
            // The document changed: question 1 says so, and question 2 still verifies, because
            // what the signer signed was the attributes — which is exactly why §12.8.1 asks both.
            let changed = FileBytes::from(b"the signed byteS");
            assert_eq!(
                signature.integrity(&changed),
                Integrity::Changed { digest },
                "{}",
                family.name()
            );
        }
    }

    /// RFC 5652's one DER region, planted and controlled, one rule at a time.
    ///
    /// Seven pairs of CMS values, each differing by exactly one thing: whether the signer's one
    /// signed attribute obeys the ITU-T X.690 rule the case names. RFC 5652 section 5.3 requires
    /// signed attributes in DER "even if the rest of the structure is BER encoded", and section
    /// 5.4 digests "the complete DER encoding of the SignedAttrs value" - so the planted one
    /// cannot be digested into what the signer signed, and is refused *naming the rule*.
    ///
    /// **The control is what makes this a test rather than an assertion** (trap 13). The same
    /// attribute written in DER reaches the arithmetic and answers
    /// [`Authenticity::NotUnderThatKey`]: this DSA signature was made over the byte range, and
    /// adding any signed attribute makes RFC 5652 sign the attributes instead, so a failure to
    /// verify is what a correct reader answers there. If the refusal fired on both, it would be
    /// firing on the attributes rather than on their encoding.
    ///
    /// Two of the nine rules are calibrated one level down, in `crate::der`, and
    /// [`fixtures::NotDer`] says why: no attribute RFC 5652, RFC 5035 or ETSI EN 319 122-1 defines
    /// is a `BOOLEAN` or a `BIT STRING`, so a CMS fixture carrying one would have to invent the
    /// attribute it lived in.
    #[test]
    fn signed_attributes_that_are_not_der_are_refused_rather_than_digested() {
        use fixtures::NotDer;
        let file = b"the signed bytes";
        let certificate = hex(crate::dsa::fixtures::CERTIFICATE);
        let parsed = crate::x509::parse(&certificate).expect("a certificate");
        let value = |case, planted| {
            fixtures::detached_dsa_whose_attribute_is(
                &certificate,
                parsed.issuer,
                parsed.serial_number,
                &hex(crate::dsa::fixtures::SIGNATURE),
                case,
                planted,
            )
        };
        let cases = [
            (
                NotDer::IndefiniteLength,
                crate::der::NotCanonical::IndefiniteLength,
            ),
            (
                NotDer::LengthNotMinimal,
                crate::der::NotCanonical::LengthNotMinimal {
                    length: 28,
                    stated: 2,
                    needed: 1,
                },
            ),
            (
                NotDer::ConstructedString,
                crate::der::NotCanonical::ConstructedString { tag: 4 },
            ),
            (
                NotDer::SetOutOfOrder,
                crate::der::NotCanonical::SetOutOfOrder,
            ),
            (
                NotDer::IntegerNotMinimal,
                crate::der::NotCanonical::IntegerNotMinimal,
            ),
            (
                NotDer::ObjectIdentifierNotMinimal,
                crate::der::NotCanonical::ObjectIdentifierNotMinimal,
            ),
            (
                NotDer::TimeNotCanonical,
                crate::der::NotCanonical::TimeNotCanonical {
                    because: "it is shorter than a terminated encoding with its seconds element",
                },
            ),
        ];
        for (case, rule) in cases {
            assert_eq!(
                curve_signature(value(case, true)).authenticity(&FileBytes::from(file)),
                Authenticity::SignedAttributesNotDer { rule },
                "RFC 5652 section 5.3 requires the set in DER, and {case:?} is not"
            );
            assert_eq!(
                curve_signature(value(case, false)).authenticity(&FileBytes::from(file)),
                Authenticity::NotUnderThatKey {
                    digest: Digest::Sha256,
                    family: Family::Dsa,
                    key_bits: 2048,
                    over: Signed::SignedAttributes,
                },
                "the control for {case:?} is DER and is digested; the answer is arithmetic's"
            );
        }
    }

    /// A curve outside ISO/TS 32002 Table 3, named by its own identifier.
    ///
    /// What a reader is owed is the *curve*, not the key algorithm: every certificate in this case
    /// states `1.2.840.10045.2.1`, so a report naming that would say nothing about which curve the
    /// file used. The fixture is the brainpoolP512r1 certificate with one octet of its
    /// `namedCurve` moved — `…1.1.13` to `…1.1.14`, RFC 5639 section 4.1's brainpoolP512t1, the
    /// twisted curve Table 3 does not list — so everything else about it is a real certificate
    /// carrying a real signature, and what stops this is the curve. Section 5.1.3's last sentence
    /// permits exactly this handling.
    #[test]
    fn a_curve_this_program_does_not_compute_on_is_named_by_its_own_identifier() {
        use crate::ecdsa::fixtures as ec;
        let file = b"the signed bytes";
        let mut certificate = ec::hex(ec::BP512_CERTIFICATE);
        let named = crate::ecdsa::Curve::BrainpoolP512r1.oid();
        let at = certificate
            .windows(named.as_bytes().len())
            .position(|window| window == named.as_bytes())
            .expect("the certificate states brainpoolP512r1");
        certificate[at + named.as_bytes().len() - 1] = 0x0E;
        let parsed = crate::x509::parse(&certificate).expect("a certificate");
        let signature = curve_signature(fixtures::detached_curve(
            &certificate,
            parsed.issuer,
            parsed.serial_number,
            Digest::Sha512,
            const_oid::db::rfc5912::ECDSA_WITH_SHA_512.as_bytes(),
            &ec::hex(ec::BP512_SIGNATURE),
        ));
        assert_eq!(
            signature.authenticity(&FileBytes::from(file)),
            Authenticity::CurveNotVerifiable {
                curve: "1.3.36.3.3.2.8.1.1.14".to_owned(),
            }
        );
    }

    /// The same path, on a Brainpool curve a package computes (ADR 1063).
    ///
    /// The pair matters: the test above proves a refusal is by name, and this one proves the
    /// refusal is about that curve rather than about everything Brainpool. RFC 5639 section 3.4
    /// states brainpoolP256r1's parameters and `bp256` is the arithmetic over them.
    #[test]
    fn a_brainpool_signature_verifies_through_the_whole_path_a_document_takes() {
        use crate::ecdsa::fixtures as ec;
        let file = b"the signed bytes";
        let certificate = ec::hex(ec::BP256_CERTIFICATE);
        let parsed = crate::x509::parse(&certificate).expect("a certificate");
        let signature = curve_signature(fixtures::detached_curve(
            &certificate,
            parsed.issuer,
            parsed.serial_number,
            Digest::Sha256,
            const_oid::db::rfc5912::ECDSA_WITH_SHA_256.as_bytes(),
            &ec::hex(ec::BP256_SIGNATURE),
        ));
        assert_eq!(
            signature.authenticity(&FileBytes::from(file)),
            Authenticity::Verified {
                digest: Digest::Sha256,
                family: Family::Ecdsa(crate::ecdsa::Curve::BrainpoolP256r1),
                key_bits: 256,
                over: Signed::TheDocumentsBytes,
            }
        );
        assert_eq!(
            signature.authenticity(&FileBytes::from(b"the signed byteS")),
            Authenticity::NotUnderThatKey {
                digest: Digest::Sha256,
                family: Family::Ecdsa(crate::ecdsa::Curve::BrainpoolP256r1),
                key_bits: 256,
                over: Signed::TheDocumentsBytes,
            }
        );
    }

    /// A detached `adbe.pkcs7.detached` signature over the whole of `b"the signed bytes"`.
    fn curve_signature(contents: Vec<u8>) -> Signature {
        Signature {
            timestamp: false,
            handler: Some("Adobe.PPKLite".to_owned()),
            sub_filter: Some("adbe.pkcs7.detached".to_owned()),
            byte_range: vec![(0, 16)],
            contents,
            certificate_chain: false,
            chain: Vec::new(),
            name: None,
            signed_at: None,
            location: None,
            reason: None,
            contact: None,
            changes: None,
            certification: false,
            format_version: None,
            indirect_values: Vec::new(),
            reference_digests: Vec::new(),
        }
    }

    /// **The RSA family's other padding, all the way through.**
    ///
    /// The `pss` module's own tests exercise RFC 8017 sections 8.1.2 and 9.1.2 on a key and a
    /// signature; this exercises everything between a signature dictionary and that call — the
    /// `SignerInfo`'s `signatureAlgorithm` recognised as `id-RSASSA-PSS` rather than folded into
    /// PKCS #1 v1.5's arc, the `RSASSA-PSS-params` read out of that identifier's own parameters,
    /// the certificate lookup, and the answer naming the padding. The six real PSS signatures in
    /// the `SafeDocs` population are the demand witness; a fixture is still needed for the
    /// *positive* path over bytes this test chose, because nobody here holds those signers'
    /// private keys.
    #[test]
    fn a_pss_signature_verifies_through_the_whole_path_a_document_takes() {
        let file = b"the signed bytes";
        let certificate = crate::pss::fixtures::hex(crate::pss::fixtures::CERTIFICATE);
        let parsed = crate::x509::parse(&certificate).expect("a certificate");
        let signature = Signature {
            timestamp: false,
            handler: Some("Adobe.PPKLite".to_owned()),
            sub_filter: Some("ETSI.CAdES.detached".to_owned()),
            byte_range: vec![(0, file.len() as u64)],
            contents: fixtures::detached_pss(
                &certificate,
                parsed.issuer,
                parsed.serial_number,
                &crate::pss::fixtures::hex(crate::pss::fixtures::SIGNATURE_SHA256_SALT32),
            ),
            certificate_chain: false,
            chain: Vec::new(),
            name: None,
            signed_at: None,
            location: None,
            reason: None,
            contact: None,
            changes: None,
            certification: false,
            format_version: None,
            indirect_values: Vec::new(),
            reference_digests: Vec::new(),
        };
        assert_eq!(
            signature.authenticity(&FileBytes::from(file)),
            Authenticity::Verified {
                digest: Digest::Sha256,
                family: Family::RsaPss {
                    mask: Digest::Sha256
                },
                key_bits: 2048,
                over: Signed::TheDocumentsBytes,
            },
            "the signer states no signed attributes, so RFC 5652 signs the byte range itself"
        );
        assert_eq!(
            signature.authenticity(&FileBytes::from(b"the signed byteS")),
            Authenticity::NotUnderThatKey {
                digest: Digest::Sha256,
                family: Family::RsaPss {
                    mask: Digest::Sha256
                },
                key_bits: 2048,
                over: Signed::TheDocumentsBytes,
            }
        );
    }

    /// A DSA signature over an RSA key is two claims by one producer that disagree.
    ///
    /// Neither is believed and neither is guessed at: with two families the question can arise
    /// (ADR 0314).
    #[test]
    fn a_signature_algorithm_and_a_key_from_different_families_are_both_reported() {
        let file = b"the signed bytes";
        let certificate = hex(CERTIFICATE);
        let parsed = crate::x509::parse(&certificate).expect("a certificate");
        let signature = Signature {
            timestamp: false,
            handler: Some("Adobe.PPKLite".to_owned()),
            sub_filter: Some("adbe.pkcs7.detached".to_owned()),
            byte_range: vec![(0, file.len() as u64)],
            // A DSA `signatureAlgorithm` over the *RSA* certificate and its signature.
            contents: fixtures::detached_dsa(
                &certificate,
                parsed.issuer,
                parsed.serial_number,
                &hex(PKCS1_SIGNATURE),
            ),
            certificate_chain: false,
            chain: Vec::new(),
            name: None,
            signed_at: None,
            location: None,
            reason: None,
            contact: None,
            changes: None,
            certification: false,
            format_version: None,
            indirect_values: Vec::new(),
            reference_digests: Vec::new(),
        };
        assert_eq!(
            signature.authenticity(&FileBytes::from(file)),
            Authenticity::KeyDoesNotMatchAlgorithm {
                algorithm: "2.16.840.1.101.3.4.3.2".to_owned(),
                key: "1.2.840.113549.1.1.1".to_owned(),
            }
        );
    }

    /// §12.8.5's document timestamp commits to the same digest in RFC 3161's `TSTInfo`.
    ///
    /// Table 255 says so of a `DocTimeStamp`'s `/Contents`: "[t]he value of the messageImprint
    /// field within the `TimeStampToken` shall be a hash of the bytes of the document indicated by
    /// the `ByteRange` and the `ByteRange` shall specify the complete PDF file contents (excepting the
    /// Contents value)." **No corpus document carries one**, so this fixture is the only thing
    /// that exercises the path.
    #[test]
    fn a_document_timestamp_is_checked_against_its_message_imprint() {
        let bytes = signed_document(
            "ETSI.RFC3161",
            "/Type /DocTimeStamp",
            Digest::Sha256,
            fixtures::timestamp_token,
        );
        let document = Document::open(bytes.clone()).expect("a valid file");
        let found = signatures(&document);
        let [timestamp] = found.as_slice() else {
            panic!("one timestamp, got {found:?}");
        };
        assert!(timestamp.timestamp, "/Type DocTimeStamp");
        assert!(
            timestamp.must_cover_whole_file(),
            "ETSI.RFC3161 makes the whole-file range a shall"
        );
        assert_eq!(
            timestamp.integrity(document.bytes()),
            Integrity::Unchanged {
                digest: Digest::Sha256
            }
        );
        // Table 255's `/Contents` row states the requirement twice for a timestamp and the second
        // half is the one `Coverage` cannot see: "the ByteRange shall specify the complete PDF
        // file contents (excepting the Contents value)". `must_cover_whole_file` above is the
        // *complete* half; this is the *excepting* half.
        assert_eq!(
            timestamp.coverage(u64::try_from(bytes.len()).expect("a test file")),
            Coverage::WholeFile
        );
        assert_eq!(
            timestamp.excluded(document.bytes()),
            Excluded::TheSignatureValue,
            "the complete file excepting the /Contents value, and nothing else excepted"
        );
        assert_eq!(
            timestamp.signed_end(document.bytes()),
            SignedEnd::AtAnEndOfFileMarker
        );
    }

    /// §12.8.3.4.3's attribute rules, each fired by its own defect and silenced by its absence.
    ///
    /// The clause states eleven lettered rules and five of them are decidable from the file with no
    /// cryptography: (a) content-type, (d) one `SignerInfo`, (e) message-digest, (f) a
    /// signing-certificate attribute, and (i)'s four forbidden ones. This is (f) and (i) — the two
    /// this tree could not state until RFC 5035 was held, since that RFC is what §12.8.3.4.3 (f)
    /// names for the first and what assigns three of the second's four identifiers.
    ///
    /// **Calibrated in both directions** (trap 13): one fixture carries all four forbidden
    /// attributes and no signing-certificate, the other carries a signing-certificate-v2 and none
    /// of the four, and each rule is asserted present in the first and absent from the second.
    #[test]
    fn a_pades_signature_is_held_to_every_attribute_rule_that_needs_no_certificate() {
        let departing = signed_document(
            "ETSI.CAdES.detached",
            "",
            Digest::Sha256,
            fixtures::pades_departing,
        );
        let (document, signature) = only_signature(&departing);
        let cms = signature.signed_data().expect("a SignedData");
        assert_eq!(
            signature.pades_departures(&cms, document.bytes()),
            vec![
                // (f), and then (i)'s four in the clause's own order — two stated among the
                // signed attributes and two among the unsigned.
                PadesDeparture::NoSigningCertificateAttribute,
                PadesDeparture::CounterSignature,
                PadesDeparture::ContentReference,
                PadesDeparture::ContentIdentifier,
                PadesDeparture::ContentHints,
            ]
        );

        // The same shape with the defects removed: a signing-certificate-v2 among the signed
        // attributes, and not one of (i)'s four in either set.
        let conforming = signed_document("ETSI.CAdES.detached", "", Digest::Sha256, |digest| {
            fixtures::pades_conforming(digest, &[0xAA; 32])
        });
        let (document, signature) = only_signature(&conforming);
        let cms = signature.signed_data().expect("a SignedData");
        assert_eq!(
            signature.pades_departures(&cms, document.bytes()),
            Vec::new(),
            "every rule this fixture meets has to be silent, or the four above prove nothing"
        );
    }

    /// One case per rule §12.8.3.4.3 (b), (c), (h) and (j) and §12.8.3.4.4 state by reference, and
    /// the departure each has to produce.
    ///
    /// A table rather than a body, so that adding a rule is a line here, and so that the list can
    /// be read beside the clauses it comes from: ETSI EN 319 122-1's 5.2.5, 5.2.6.1, 5.2.8, 5.2.9.1
    /// and 5.3, and ETSI EN 319 122-2's Table 1.
    const REFERENCE_RULES: &[(fixtures::Referring, PadesDeparture)] = &[
        (
            fixtures::Referring::TimestampSigned,
            PadesDeparture::SignatureTimestampIsSigned,
        ),
        (
            fixtures::Referring::TimestampTwoValues,
            PadesDeparture::SignatureTimestampNotOneValue,
        ),
        (
            fixtures::Referring::TimestampOverSomethingElse,
            PadesDeparture::SignatureTimestampNotOverTheSignature,
        ),
        (
            fixtures::Referring::SignerLocationUnsigned,
            PadesDeparture::SignerLocationIsUnsigned,
        ),
        (
            fixtures::Referring::SignerLocationTwoValues,
            PadesDeparture::SignerLocationNotOneValue,
        ),
        (
            fixtures::Referring::SignerLocationEmpty,
            PadesDeparture::SignerLocationEmpty,
        ),
        (
            fixtures::Referring::ContentTimestampUnsigned,
            PadesDeparture::ContentTimestampIsUnsigned,
        ),
        (
            fixtures::Referring::ContentTimestampTwoValues,
            PadesDeparture::ContentTimestampNotOneValue,
        ),
        (
            fixtures::Referring::ContentTimestampOverSomethingElse,
            PadesDeparture::ContentTimestampNotOverTheSignedBytes,
        ),
        (
            fixtures::Referring::ContentTimestampUnreadable,
            PadesDeparture::ContentTimestampUnreadable,
        ),
        (
            fixtures::Referring::SignerAttributesUnsigned,
            PadesDeparture::SignerAttributesIsUnsigned,
        ),
        (
            fixtures::Referring::SignerAttributesTwoValues,
            PadesDeparture::SignerAttributesNotOneValue,
        ),
        (
            fixtures::Referring::SignerAttributesEmpty,
            PadesDeparture::SignerAttributesEmpty,
        ),
        (
            fixtures::Referring::SignerAttributesEmptyCertified,
            PadesDeparture::SignerAttributesEmpty,
        ),
        (
            fixtures::Referring::SigningTimeTwice,
            PadesDeparture::AttributeStatedMoreThanOnce(ProfileAttribute::SigningTime),
        ),
        (
            fixtures::Referring::BothSigningCertificates,
            PadesDeparture::BothSigningCertificateAttributes,
        ),
        (
            fixtures::Referring::SigningCertificateV2StatesSha1,
            PadesDeparture::SigningCertificateV2StatesSha1,
        ),
        (
            fixtures::Referring::PolicyStoreAlone,
            PadesDeparture::PolicyStoreWithoutPolicyDigest,
        ),
        (
            fixtures::Referring::PolicyStoreWithZeroHash,
            PadesDeparture::PolicyStoreWithoutPolicyDigest,
        ),
        (
            fixtures::Referring::PolicyImplied,
            PadesDeparture::SignaturePolicyImplied,
        ),
        (
            fixtures::Referring::PolicyUnsigned,
            PadesDeparture::SignaturePolicyIdentifierIsUnsigned,
        ),
    ];

    /// **§12.8.3.4.3 (b), (c) and (j), and §12.8.3.4.4 — the rules this standard states only by
    /// naming a clause of somebody else's.**
    ///
    /// Each of the three says what attribute it is about and then hands the rule over: (b) to ETSI
    /// EN 319 122-1 clause 5.3, (c) to its clause 5.2.8, (j) to its clause 5.2.6.1; §12.8.3.4.4
    /// defines its two profiles "to be compatible with the corresponding profiles defined in ETSI
    /// EN 319 122-2", whose Table 1 is where each attribute's cardinality is. Those clauses state
    /// their rules in the same three parts every time — which attribute set the attribute belongs
    /// in, that its `SET OF AttributeValue` holds one component, and what its value has to be — and
    /// every part is decidable from the file.
    ///
    /// **One case per rule, and one fixture that meets all of them** (trap 13). The conforming
    /// fixture states every attribute the cases deform — a signature timestamp, a content
    /// timestamp, `signer-attributes-v2`, a policy identifier and a policy store — so a rule that
    /// went quiet could not hide behind an attribute the fixture does not carry.
    #[test]
    fn a_pades_signature_is_held_to_the_rules_its_clause_states_by_reference() {
        use fixtures::Referring as R;
        let departures = |case: R, extra: &str| {
            let bytes = signed_document("ETSI.CAdES.detached", extra, Digest::Sha256, |digest| {
                fixtures::pades_referring(digest, &[0xAA; 32], case)
            });
            let (document, signature) = only_signature(&bytes);
            let cms = signature.signed_data().expect("a SignedData");
            signature.pades_departures(&cms, document.bytes())
        };
        assert_eq!(
            departures(R::Conforming, ""),
            Vec::new(),
            "the calibration: every rule below has to be silent here, or none of them proves \
             anything about the cases that follow"
        );
        for (case, expected) in REFERENCE_RULES.iter().copied() {
            let found = departures(case, "");
            assert!(
                found.contains(&expected),
                "{case:?} has to produce {expected:?}, and produced {found:?}"
            );
        }
        // §12.8.3.4.4's own rule, which is the one in this test that needs no other document: the
        // attribute and the entry each say why the signer signed, and the clause admits one.
        assert!(
            departures(R::Conforming, "/Reason (because)")
                .contains(&PadesDeparture::CommitmentTypeAndReason),
            "a commitment-type-indication beside a /Reason entry is what §12.8.3.4.4 forbids"
        );
    }

    /// §12.8.3.4.4's two profiles, told apart the way both documents say they are told apart.
    ///
    /// ETSI EN 319 122-2 clause 4.3: the explicit-policy profile is the basic one with one
    /// `signature-policy-identifier` attribute added. §12.8.3.4.4 states the same thing from the
    /// other side, requiring that attribute "as a signed attribute" of the `PAdES-E-EPES` profile —
    /// so the unsigned case is a departure rather than a profile, and this asserts both halves.
    #[test]
    fn a_pades_signature_states_which_of_the_two_profiles_it_follows() {
        use fixtures::Referring as R;
        let profile = |case: R| {
            let bytes = signed_document("ETSI.CAdES.detached", "", Digest::Sha256, |digest| {
                fixtures::pades_referring(digest, &[0xAA; 32], case)
            });
            let (_, signature) = only_signature(&bytes);
            let cms = signature.signed_data().expect("a SignedData");
            signature.pades_profile(&cms)
        };
        assert_eq!(
            profile(R::Conforming),
            Some(PadesProfile::ExplicitPolicyElectronicSignature)
        );
        assert_eq!(
            profile(R::PolicyStoreAlone),
            Some(PadesProfile::BasicElectronicSignature),
            "no policy identifier at all is the basic profile"
        );
        assert_eq!(
            profile(R::PolicyUnsigned),
            Some(PadesProfile::BasicElectronicSignature),
            "an unsigned one does not make the explicit-policy profile — §12.8.3.4.4 asks for a \
             signed attribute, and the unsigned one is reported as a departure instead"
        );
        // §12.8.3.4.1 scopes the whole subclause to one sub-filter, so nothing else has a profile.
        let other = signed_document("adbe.pkcs7.detached", "", Digest::Sha256, |digest| {
            fixtures::pades_referring(digest, &[0xAA; 32], R::Conforming)
        });
        let (_, signature) = only_signature(&other);
        let cms = signature.signed_data().expect("a SignedData");
        assert_eq!(signature.pades_profile(&cms), None);
    }

    /// §12.8.3.4.3 (h): the attribute and the entry are permitted apart and not together.
    ///
    /// > signer-location … may be present. In such a case, the Location entry in the signature
    /// > dictionary shall not be present.
    ///
    /// Two permissions and one prohibition, so three cases: the pair, which departs, and each of
    /// the two alone, which does not. A rule written as "the attribute is present" or as "the
    /// entry is present" would pass the first case and fail one of the other two, which is what
    /// makes them part of the test rather than decoration.
    #[test]
    fn a_pades_signature_states_a_signer_location_or_a_location_entry_and_not_both() {
        let departures = |extra: &str, locate: bool| {
            let bytes = signed_document("ETSI.CAdES.detached", extra, Digest::Sha256, |digest| {
                if locate {
                    fixtures::pades_locating(digest, &[0xAA; 32])
                } else {
                    fixtures::pades_conforming(digest, &[0xAA; 32])
                }
            });
            let (document, signature) = only_signature(&bytes);
            let cms = signature.signed_data().expect("a SignedData");
            signature.pades_departures(&cms, document.bytes())
        };
        assert_eq!(
            departures("/Location (Zurich)", true),
            vec![PadesDeparture::SignerLocationAndLocationEntry]
        );
        assert_eq!(
            departures("", true),
            Vec::new(),
            "the attribute alone is a may"
        );
        assert_eq!(
            departures("/Location (Zurich)", false),
            Vec::new(),
            "and Table 255 makes the entry alone optional, not forbidden"
        );
    }

    /// **§12.8.3.4.5 (a)'s first sentence, both ways round**, over a real certificate.
    ///
    /// > A signature handler shall compare the hash value of the signer's certificate, with the
    /// > hash value given in the signing-certificate attribute or the signing-certificate-v2
    /// > attribute. If the hashes do not match, then the signature is considered invalid.
    ///
    /// The certificate is `dsa::fixtures::CERTIFICATE`, the one real certificate this crate holds
    /// that is not tied to a precomputed signature over signed attributes; what is hashed is its
    /// whole DER encoding, which RFC 5035 section 5.4.1.1 fixes — "computed over the entire
    /// DER-encoded certificate (including the signature)".
    ///
    /// **Adding the attribute stops the DSA signature verifying, and that is the calibration
    /// rather than a defect**: the signature was made over the content, RFC 5652 section 5.4 makes
    /// a signer with signed attributes sign those instead, so the *most* a correct hash can leave
    /// behind is `NotUnderThatKey` over `SignedAttributes`. Which is the point — it is how this
    /// test tells "the comparison was made and passed" from "no comparison happened".
    #[test]
    fn a_signature_naming_a_certificate_it_did_not_use_is_refused_before_any_arithmetic() {
        let file = b"the signed bytes";
        let certificate = hex(crate::dsa::fixtures::CERTIFICATE);
        let parsed = crate::x509::parse(&certificate).expect("a certificate");
        let of = |hash: &[u8]| Signature {
            timestamp: false,
            handler: Some("Adobe.PPKLite".to_owned()),
            sub_filter: Some("adbe.pkcs7.detached".to_owned()),
            byte_range: vec![(0, file.len() as u64)],
            contents: fixtures::detached_dsa_stating_certificate_hash(
                &certificate,
                parsed.issuer,
                parsed.serial_number,
                &hex(crate::dsa::fixtures::SIGNATURE),
                hash,
            ),
            certificate_chain: false,
            chain: Vec::new(),
            name: None,
            signed_at: None,
            location: None,
            reason: None,
            contact: None,
            changes: None,
            certification: false,
            format_version: None,
            indirect_values: Vec::new(),
            reference_digests: Vec::new(),
        };

        // The hash the attribute would carry if the signer meant this certificate.
        let correct = Digest::Sha256.compute(&[&certificate]);
        let named = of(&correct);
        let cms = named.signed_data().expect("a SignedData");
        assert_eq!(
            signing_certificate_bindings(&cms),
            vec![SigningCertificateBinding::Matches {
                version: ess::Version::Two,
                digest: Digest::Sha256,
            }]
        );
        assert_eq!(
            named.authenticity(&FileBytes::from(file)),
            Authenticity::NotUnderThatKey {
                digest: Digest::Sha256,
                family: Family::Dsa,
                key_bits: 2048,
                over: Signed::SignedAttributes,
            },
            "the comparison passed, so the answer is the verification's own"
        );

        // One bit of that hash turned over: a different certificate, by RFC 5035's construction.
        let mut wrong = correct.clone();
        wrong[0] ^= 0x01;
        let substituted = of(&wrong);
        let cms = substituted.signed_data().expect("a SignedData");
        assert_eq!(
            signing_certificate_bindings(&cms),
            vec![SigningCertificateBinding::Differs {
                version: ess::Version::Two,
                digest: Digest::Sha256,
            }]
        );
        assert_eq!(
            substituted.authenticity(&FileBytes::from(file)),
            Authenticity::SigningCertificateMismatch {
                version: ess::Version::Two,
                digest: Digest::Sha256,
            },
            "\u{a7}12.8.3.4.5 (a) is decisive, and it is answered before the arithmetic"
        );
    }

    /// §12.8.3.4's structural requirements on a `PAdES` signature, which no corpus document has.
    ///
    /// The fixture breaks two of them at once and meets the rest: it states a `/Cert`
    /// (§12.8.3.4.2), and it states both an `/M` and a `signing-time` attribute (§12.8.3.4.2
    /// again, which permits "but not both"). Content type, signer count and message digest are
    /// all as §12.8.3.4.3 requires, and its range stops at the `%%EOF` ending its revision with a
    /// byte after it unsigned, which §12.8.1 reads as covering the file; their absence from the
    /// answer is as much of the test as what is there.
    /// `a_pades_range_that_stops_inside_its_revision_is_a_departure` is the range's other side.
    ///
    /// §12.8.3.4.3 (f) is here too, and it is why the fixture's departures are three rather than
    /// two: `cms::fixtures::detached` carries no signing-certificate attribute, and the clause
    /// requires one. `a_pades_signature_is_held_to_every_attribute_rule_that_needs_no_certificate`
    /// is the calibration — the same fixture with one, and the departure gone.
    #[test]
    fn a_pades_signature_is_held_to_the_rules_that_need_no_certificate() {
        // One byte past the end of what `/ByteRange` names — a LINE FEED after the `%%EOF` line.
        // The range ends at "the end of the \"%%EOF\" comment, possibly followed by an optional
        // EOL marker" (§12.8.1), so the byte it leaves unsigned is not a short range.
        let mut bytes = signed_document(
            "ETSI.CAdES.detached",
            "/M (D:20260807000000Z) /Cert <00>",
            Digest::Sha256,
            fixtures::detached,
        );
        bytes.push(b'\n');
        let (document, signature) = only_signature(&bytes);
        let cms = signature.signed_data().expect("a SignedData");
        assert_eq!(
            signature.integrity(document.bytes()),
            Integrity::Unchanged {
                digest: Digest::Sha256
            },
            "the digest is right; what follows is about the structure around it"
        );
        assert_eq!(
            signature.pades_departures(&cms, document.bytes()),
            vec![
                PadesDeparture::CertEntryPresent,
                PadesDeparture::BothSigningTimesStated,
                PadesDeparture::NoSigningCertificateAttribute,
            ]
        );

        // §12.8.3.4.2's first sentence, planted and controlled: the same value with one length
        // octet more than ITU-T X.690 clause 10.1 admits, which BER permits (clause 8.1.3.5's
        // NOTE 2) and this subclause does not. The control is the assertion above, whose value
        // differs by that octet and by nothing else and which reports no such departure.
        let mut padded = signed_document(
            "ETSI.CAdES.detached",
            "/M (D:20260807000000Z) /Cert <00>",
            Digest::Sha256,
            fixtures::detached_with_a_padded_length,
        );
        padded.push(b'\n');
        let (padded_document, padded_signature) = only_signature(&padded);
        let padded_cms = padded_signature.signed_data().expect("a SignedData");
        assert_eq!(
            padded_signature
                .pades_departures(&padded_cms, padded_document.bytes())
                .first(),
            Some(&PadesDeparture::ValueNotDerEncoded(
                crate::der::NotCanonical::LengthNotMinimal {
                    length: 207,
                    stated: 3,
                    needed: 2,
                }
            )),
            "the clause's first sentence is about the value's encoding, and this value is BER"
        );

        // And an `adbe.pkcs7.detached` signature with the same faults has none of these
        // departures, because §12.8.3.4.1 scopes the whole subclause to ETSI.CAdES.detached.
        let mut other = signed_document(
            "adbe.pkcs7.detached",
            "/M (D:20260807000000Z) /Cert <00>",
            Digest::Sha256,
            fixtures::detached,
        );
        other.push(b'\n');
        let (other_document, other_signature) = only_signature(&other);
        let other_cms = other_signature.signed_data().expect("a SignedData");
        assert_eq!(
            other_signature.pades_departures(&other_cms, other_document.bytes()),
            [] as [PadesDeparture; 0]
        );
    }

    /// §12.8.3.4.2's "\[t]he `ByteRange` shall cover the entire PDF file", on the side where it is
    /// broken: a range that stops inside its own revision, two bytes short of the `%%EOF` line's
    /// end, has signed a prefix of a revision rather than the file §12.8.1 describes, and a later
    /// revision appended to the same file does not mend it. The other side, a range ending at its
    /// revision's `%%EOF` with a later revision after it, is
    /// `signature_value_spec_audit::a_revision_appended_after_a_pades_signature_is_not_a_short_range_spec_audit`.
    #[test]
    fn a_pades_range_that_stops_inside_its_revision_is_a_departure() {
        let mut bytes = signed_document(
            "ETSI.CAdES.detached",
            "",
            Digest::Sha256,
            fixtures::detached,
        );
        let placeholder_tail = bytes
            .windows(b"] /Contents <".len())
            .position(|window| window == b"] /Contents <")
            .expect("the /ByteRange closes before /Contents");
        let digits = placeholder_tail.saturating_sub(10)..placeholder_tail;
        let stated: u64 = std::str::from_utf8(&bytes[digits.clone()])
            .expect("ten ASCII digits")
            .parse()
            .expect("a length");
        let shorter = format!("{:010}", stated.saturating_sub(2));
        bytes.splice(digits, shorter.bytes());
        let (document, signature) = only_signature(&bytes);
        assert_eq!(
            signature.coverage(document.bytes().len() as u64),
            Coverage::Unsigned { tail: 2 }
        );
        assert_eq!(signature.signed_end(document.bytes()), SignedEnd::Elsewhere);
        assert!(!signature.covers_its_revision(document.bytes()));
        let cms = signature.signed_data().expect("a SignedData");
        assert!(
            signature
                .pades_departures(&cms, document.bytes())
                .contains(&PadesDeparture::RangeDoesNotCoverTheFile)
        );
    }

    /// **§12.8.3.4.5 step (a)'s second half, under the `/SubFilter` that subclause is scoped to.**
    ///
    /// The step requires a handler to "use the public key contained in the signer's certificate to
    /// verify that the document digest found in the signature is correctly signed", and
    /// [`Signature::authenticity`] matches the `signatureAlgorithm` against the certificate's key
    /// rather than against `/SubFilter` — so every family reaches a `PAdES` signature the same way
    /// it reaches an `adbe.pkcs7.detached` one. **By construction is exactly what a test is for
    /// here**: §12.8.3.4's row and §12.8.3.4.5's both recorded that half of the step as answered
    /// for RSA and DSA alone, four rounds after ADR 0532 added the two elliptic-curve families,
    /// and nothing in this tree contradicted them.
    ///
    /// The curves are this subclause's by the standard's own words rather than by inference: the
    /// applicability sentence above ISO/TS 32002 Table 3, in section 5.1.3, and the one above
    /// ISO/TS 32002 Table 4, in section 5.1.2, each name `ETSI.CAdES.detached` among the `/SubFilter` values they cover.
    /// One curve is enough for that question — `an_ecdsa_signature_verifies_through_the_whole_path_a_document_takes`
    /// is where all three are exercised, and what this adds is the `/SubFilter` around them.
    #[test]
    fn a_pades_signature_verifies_under_an_elliptic_curve_key() {
        use crate::ecdsa::fixtures as ec;
        let file = b"the signed bytes";
        let certificate = ec::hex(ec::P256_CERTIFICATE);
        let parsed = crate::x509::parse(&certificate).expect("a certificate");
        let mut signature = curve_signature(fixtures::detached_curve(
            &certificate,
            parsed.issuer,
            parsed.serial_number,
            Digest::Sha256,
            const_oid::db::rfc5912::ECDSA_WITH_SHA_256.as_bytes(),
            &ec::hex(ec::P256_SIGNATURE),
        ));
        signature.sub_filter = Some("ETSI.CAdES.detached".to_owned());
        assert_eq!(
            signature.authenticity(&FileBytes::from(file)),
            Authenticity::Verified {
                digest: Digest::Sha256,
                family: Family::Ecdsa(crate::ecdsa::Curve::P256),
                key_bits: crate::ecdsa::Curve::P256.bits(),
                over: Signed::TheDocumentsBytes,
            },
            "ISO/TS 32002 Table 3 covers ETSI.CAdES.detached by name"
        );
        assert_eq!(
            signature.authenticity(&FileBytes::from(b"the signed byteS")),
            Authenticity::NotUnderThatKey {
                digest: Digest::Sha256,
                family: Family::Ecdsa(crate::ecdsa::Curve::P256),
                key_bits: crate::ecdsa::Curve::P256.bits(),
                over: Signed::TheDocumentsBytes,
            },
            "and the step's verdict is decisive in the other direction too"
        );
    }

    /// §12.8.4.2's store is a second place a path's certificates may be (ADR 4160): its `/Certs`
    /// are offered after the signature's own, each certificate once, the target never, and bytes
    /// that are not a certificate not at all.
    #[test]
    fn the_stores_certificates_are_candidates_beside_the_signatures_own() {
        use crate::revocation::tests::fixtures as hierarchy;
        let ca = hex(hierarchy::CA);
        let leaf = hex(hierarchy::GOOD_LEAF);
        let target = crate::x509::parse(&leaf).expect("the fixture leaf");
        let carried = [crate::x509::parse(&ca).expect("the fixture CA")];
        let stored = super::StoredCertificates::read(&[&ca, &leaf, b"not a certificate", &ca]);
        assert_eq!(stored.len(), 2, "the CA and the leaf, each once");
        let others = super::with_stored(carried.iter().copied(), &stored, &target);
        assert_eq!(others.len(), 1, "the CA once, from either place");

        let others = super::with_stored(std::iter::empty(), &stored, &target);
        assert_eq!(others.len(), 1, "the store alone supplies it");
        assert_eq!(
            others.first().map(|found| found.tbs),
            carried.first().map(|ca| ca.tbs)
        );
    }

    /// A thousand and twenty-four stored certificates of 64 KiB whose `tbsCertificate`s differ
    /// only in their last two octets (review 2499's G04): each is parsed once for the document,
    /// and the four validations a signature's report asks for each offer the candidates in time
    /// linear in their number, where removing duplicates pairwise compared every pair to its end.
    #[test]
    fn a_thousand_stored_certificates_are_read_once_and_offered_in_linear_time() {
        let mut padding = vec![0u8; 64 * 1024];
        let encodings: Vec<Vec<u8>> = (0..1024u16)
            .map(|index| {
                let [high, low] = index.to_be_bytes();
                if let [.., second, last] = padding.as_mut_slice() {
                    (*second, *last) = (high, low);
                }
                crate::x509_built::certificate(&[0x01], "issuer", "subject", &padding)
            })
            .collect();
        let target = crate::x509_built::certificate(&[0x02], "subject", "target", &[]);
        let target = crate::x509::parse(&target).expect("the target parses");
        let slices: Vec<&[u8]> = encodings.iter().map(Vec::as_slice).collect();
        let started = std::time::Instant::now();
        let stored = super::StoredCertificates::read(&slices);
        assert_eq!(
            stored.len(),
            1024,
            "every certificate is distinct and parses"
        );
        for _ in 0..4 {
            let others = super::with_stored(std::iter::empty(), &stored, &target);
            assert_eq!(others.len(), 1024);
        }
        let spent = started.elapsed();
        assert!(
            spent < std::time::Duration::from_secs(2),
            "one read and four offers took {spent:?}"
        );
    }
}
