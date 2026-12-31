//! A bounded reader for the ASN.1 encoding a signature value is written in.
//!
//! ISO 32000-2 §12.8.3.3.1 says what a CMS signature value is: "the value of Contents shall be a
//! DER-encoded CMS binary data object containing the signature". Reading one therefore needs a
//! reader for ITU-T X.690's distinguished encoding rules, and this is it — the smallest one that
//! answers §12.8's questions, and no more.
//!
//! # Why a reader lives here rather than a dependency
//!
//! ADR 0215 argues it. The short form: this parses **untrusted input** — a byte string out of a
//! PDF a stranger wrote — and everything the clause needs is a tag, a length and a slice. There is
//! no arithmetic on the values, no allocation driven by anything the file states, and nothing is
//! decoded into an owned type: every accessor hands back a sub-slice of the caller's buffer. That
//! is a hundred and fifty lines that this crate's `#![forbid(unsafe_code)]` covers, against a
//! dependency tree for a general-purpose ASN.1 compiler.
//!
//! # DER is what the clause says and BER is what producers write
//!
//! **This reader accepts indefinite lengths, which DER forbids, and the tolerance is deliberate.**
//! X.690 clause 8.1.3.6 lets a *constructed* value state length octet `80` and close itself with an
//! end-of-contents marker instead of counting its bytes; X.690 clause 10.1 forbids that in DER. Four of the
//! ten signature values the corpus's nine signed documents hold are written that way — Adobe's
//! own signature handler emits `30 80` for the outer `ContentInfo` — so a reader that took the
//! clause's word for it would answer "unreadable" for the commonest real signature there is. The
//! cost is written down in ADR 0215: this reader cannot be used to *check* that a producer wrote
//! DER, and nothing here claims to.
//!
//! **That "four" is a count and now has a command**, which it lacked for as long as it has been
//! written here: [`Value::had_indefinite_length`] with
//! `cargo run --release -p pdf-model --example signature_algorithm_census`. It re-derives to four,
//! one value in each of four documents, so this sentence and §12.8.3.4.2's ledger row agree
//! despite counting different things.
//!
//! **And the tolerance has a boundary the RFC draws rather than this reader**, which
//! [`every_length_is_definite`] is: RFC 5652 section 2 permits the indefinite form throughout a
//! CMS object and then names the one exception - "Signed attributes and authenticated attributes
//! are the only data types used in the CMS that require DER encoding." A caller about to digest a
//! region the RFC requires in DER asks that function first, and refuses by name where the answer
//! is no. So this module accepts BER where RFC 5652 writes BER and lets a caller refuse where RFC
//! 5652 writes DER, which is a narrower statement than either "this reader checks DER" or "this
//! reader cannot tell".
//!
//! # The bounds, and where each comes from
//!
//! Untrusted input reaches this module first, so every loop is bounded by something that is not
//! the file's own arithmetic:
//!
//! - [`MAX_DEPTH`] caps nesting. A file can nest constructed values without limit and a reader
//!   that followed would recurse until the stack ended.
//! - [`MAX_VALUE`] caps the whole input. Finding where an indefinite-length value ends means
//!   scanning its contents, and a value nested `MAX_DEPTH` deep is scanned that many times, so the
//!   work is bounded only when the input is.
//! - A length is read from at most four octets, which is [`u32::MAX`] and already more than
//!   [`MAX_VALUE`] permits; a longer one is refused rather than truncated.
//!
//! Nothing here allocates at all.

/// How deeply constructed values may nest.
///
/// RFC 5652's `SignedData` reaches nine levels at the deepest thing this module looks at — a
/// signed attribute's value inside a `SET OF` inside `[0] IMPLICIT` inside a `SignerInfo` inside a
/// `SET OF` inside `SignedData` inside `[0] EXPLICIT` inside `ContentInfo` — so sixteen is that
/// with room, and it is not a number any real encoding approaches.
pub const MAX_DEPTH: u8 = 16;

/// The largest signature value this reader will look at, in bytes.
///
/// §12.8.3.3.2's NOTE says why the bound is not smaller: "CRLs can be large and therefore require
/// more pre-allocated space in the value of the Contents key". The largest in the 974-document
/// corpus is 33 680 bytes, so this is three orders of magnitude of room, and it exists to keep the
/// indefinite-length scan's work bounded rather than to express an opinion about signatures.
pub const MAX_VALUE: usize = 2 * 1024 * 1024;

/// What stopped a value from being read.
///
/// Every one of these is a statement about the *file*, which is why the type is public and why
/// `pdf_signature::signature::Integrity` carries one rather than flattening them all into "unreadable".
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum DerError {
    /// A tag-length-value header, or the value it introduces, runs past the end of the input.
    #[error("an ASN.1 value runs past the end of the signature")]
    Truncated,
    /// The input is longer than [`MAX_VALUE`].
    #[error("the signature value is larger than {MAX_VALUE} bytes")]
    TooLarge,
    /// A length is stated in more than four octets, which is more than [`MAX_VALUE`] can need.
    #[error("an ASN.1 length is stated in more than four octets")]
    LengthTooLong,
    /// A *primitive* value states the indefinite length X.690 clause 8.1.3.6 permits only to a
    /// constructed one.
    #[error("a primitive ASN.1 value states an indefinite length")]
    IndefinitePrimitive,
    /// An indefinite-length value is never closed by an end-of-contents marker.
    #[error("an indefinite-length ASN.1 value is not closed")]
    Unterminated,
    /// Values nest more than [`MAX_DEPTH`] deep.
    #[error("ASN.1 values nest more than {MAX_DEPTH} deep")]
    TooDeep,
    /// An identifier octet whose tag-number bits are all ones, which X.690 clause 8.1.2.4 makes
    /// the first of several identifier octets. No structure of RFC 5652, 5280, 6960 or 3161 has a
    /// tag number above 30, so the form is refused by name rather than read: reading its second
    /// octet as the length misframed the value and every sibling after it.
    #[error("an ASN.1 identifier uses the high-tag-number form, which no structure read here has")]
    HighTagNumber,
}

/// The tag-number bits of an identifier octet when they are all ones: X.690 clause 8.1.2.4's
/// high-tag-number form, whose tag number continues in the octets after the first.
const HIGH_TAG_NUMBER: u8 = 0x1F;

/// X.690's tag class, in the two high-order bits of an identifier octet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// The types X.680 defines: `SEQUENCE`, `SET`, `OBJECT IDENTIFIER` and the rest.
    Universal,
    /// A field of a module's own, written `[0]`, `[1]` — how RFC 5652 spells its optional
    /// members.
    ContextSpecific,
    /// X.690's `APPLICATION` class, which nothing this module reads uses.
    Application,
    /// X.690's `PRIVATE` class, likewise.
    Private,
}

/// `SEQUENCE`, constructed and universal — X.690's identifier octet for it.
pub const SEQUENCE: u8 = 0x30;
/// `SET` and `SET OF`, likewise.
pub const SET: u8 = 0x31;
/// `OBJECT IDENTIFIER`, primitive and universal.
pub const OBJECT_IDENTIFIER: u8 = 0x06;
/// `OCTET STRING`, primitive and universal.
pub const OCTET_STRING: u8 = 0x04;
/// `INTEGER`, primitive and universal.
pub const INTEGER: u8 = 0x02;
/// `NULL`, primitive and universal — the encoding of ETSI EN 319 122-1 clause 5.2.9.1's
/// `SignaturePolicyImplied ::= NULL`, which is the one alternative of that `CHOICE` the clause
/// forbids.
pub const NULL: u8 = 0x05;

/// One tag-length-value: what it is, and the bytes between its header and its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Value<'a> {
    /// The identifier octet, whole — class, the constructed bit, and the tag number.
    pub identifier: u8,
    /// The value's contents, which for a constructed value is the encoding of its children.
    pub contents: &'a [u8],
    /// The whole tag-length-value as the file wrote it, header included.
    encoding: &'a [u8],
    /// How many constructed values enclose this one.
    depth: u8,
    /// Whether this value's own length octets were X.690 clause 8.1.3.6's indefinite form.
    indefinite: bool,
}

impl<'a> Value<'a> {
    /// The tag's class.
    #[must_use]
    pub fn class(&self) -> Class {
        match self.identifier & 0xC0 {
            0x40 => Class::Application,
            0x80 => Class::ContextSpecific,
            0xC0 => Class::Private,
            _ => Class::Universal,
        }
    }

    /// Whether the value's contents are further values rather than an unstructured string.
    #[must_use]
    pub fn is_constructed(&self) -> bool {
        self.identifier & 0x20 != 0
    }

    /// The tag number, for the low-tag-number form this module is limited to.
    ///
    /// X.690 clause 8.1.2.4 spells a number of 31 or more across several octets; RFC 5652 uses
    /// none, and [`Reader::next_value`] refuses one as [`DerError::HighTagNumber`] rather than read
    /// its further octets as a length, so every value handed out has a number of 30 or less.
    #[must_use]
    pub fn tag_number(&self) -> u8 {
        self.identifier & 0x1F
    }

    /// Whether this is a context-specific tag with the given number, constructed or not.
    ///
    /// The two spellings matter because RFC 5652 writes its optional members `[0] IMPLICIT` — so
    /// `certificates` is `A0` where a `SET OF` would be `31`, and `eContent` is `A0` holding an
    /// `OCTET STRING`.
    #[must_use]
    pub fn is_context(&self, number: u8) -> bool {
        self.class() == Class::ContextSpecific && self.tag_number() == number
    }

    /// The values inside a constructed one.
    ///
    /// # Errors
    ///
    /// [`DerError::TooDeep`] where this value already sits [`MAX_DEPTH`] levels down. A primitive
    /// value yields an empty reader rather than an error: its contents are bytes, and asking for
    /// children is the caller saying it expected otherwise.
    pub fn children(&self) -> Result<Reader<'a>, DerError> {
        let depth = self.depth.saturating_add(1);
        if depth >= MAX_DEPTH {
            return Err(DerError::TooDeep);
        }
        Ok(Reader {
            set: self.class() == Class::Universal
                && self.is_constructed()
                && self.tag_number() == SET & 0x1F,
            rest: if self.is_constructed() {
                self.contents
            } else {
                &[]
            },
            depth,
        })
    }

    /// Whether this value's length was written in X.690 clause 8.1.3.6's indefinite form.
    ///
    /// DER forbids it and this reader accepts it anyway, for the reason the module comment gives.
    /// **What that tolerance costs is a claim about the world**, not about the standard — how many
    /// files would stop being readable if it were withdrawn — and §12.8.3.4.2's ledger row states
    /// such a number. Nothing in the tree could produce it until this accessor existed, which is
    /// `CLAUDE.md`'s rule about a counted fact applied to a decision's stated cost.
    #[must_use]
    pub const fn had_indefinite_length(&self) -> bool {
        self.indefinite
    }

    /// This value's whole encoding — identifier, length octets and contents — as the file wrote it.
    ///
    /// [`Self::contents`] is what a *reader* of a structure wants; this is what a *hasher* of one
    /// wants, and RFC 5035 section 5.4.1.1 is why the distinction is load-bearing here: an
    /// `ESSCertIDv2`'s `certHash` "is computed over the entire DER-encoded certificate (including
    /// the signature)", so the octets committed to are the ones this returns and not the SEQUENCE's
    /// contents. Reconstructing the header instead would be this program choosing a length
    /// encoding on the producer's behalf, and a producer that wrote a non-minimal one would then
    /// fail a comparison it should pass.
    ///
    /// For a value whose length was written in the indefinite form the slice ends after the
    /// end-of-contents marker, so it is still the file's own bytes — see
    /// [`Self::had_indefinite_length`], which is what a caller that needs *DER* asks first.
    #[must_use]
    pub const fn encoding(&self) -> &'a [u8] {
        self.encoding
    }

    /// This value's contents where it is an `OBJECT IDENTIFIER`, and `None` otherwise.
    ///
    /// The octets are handed back as they are encoded. Nothing in §12.8 needs an OID's *numbers* —
    /// every use is a comparison against a constant — so decoding one would be inventing a
    /// requirement, and the encoding is unique for a given identifier.
    #[must_use]
    pub fn object_identifier(&self) -> Option<&'a [u8]> {
        (self.identifier == OBJECT_IDENTIFIER).then_some(self.contents)
    }
}

/// A sequence of values, read one at a time from a slice.
#[derive(Debug, Clone)]
pub struct Reader<'a> {
    rest: &'a [u8],
    depth: u8,
    /// Whether these values are the members of a `SET` or `SET OF`.
    ///
    /// X.690 clause 11.6 orders the members of a set-of value and clause 10.3 orders the components
    /// of a set value, and both are statements about a *sequence* of encodings rather than about
    /// any one of them — so the reader that hands them out is what can see the order, and this is
    /// how it knows it is looking at a set. The two clauses are checked as one: a set value's
    /// components have distinct tags, the identifier octet is the first octet of each encoding, and
    /// for the low-tag-number form RFC 5652 uses throughout, X.680's canonical tag order and
    /// clause 11.6's octet-string order put the same encoding first.
    set: bool,
}

impl<'a> Reader<'a> {
    /// A reader over a whole signature value.
    ///
    /// # Errors
    ///
    /// [`DerError::TooLarge`] where the input exceeds [`MAX_VALUE`]. That is refused here, once,
    /// rather than in each of the loops below.
    pub fn new(bytes: &'a [u8]) -> Result<Self, DerError> {
        if bytes.len() > MAX_VALUE {
            return Err(DerError::TooLarge);
        }
        Ok(Self {
            rest: bytes,
            depth: 0,
            set: false,
        })
    }

    /// The next value, or `None` at the end of the input or at an end-of-contents marker.
    ///
    /// # Errors
    ///
    /// Any [`DerError`] the encoding produces. A reader that has returned an error is not reset
    /// and should not be asked again; the callers here stop at the first one.
    pub fn next_value(&mut self) -> Result<Option<Value<'a>>, DerError> {
        // Kept before anything is consumed so that each value can carry the bytes it was written
        // as: what is left afterwards says how many of these the value took, and the difference is
        // its whole tag-length-value. See [`Value::encoding`] for why reconstructing it instead
        // would be wrong.
        let whole = self.rest;
        let Some((&identifier, after_identifier)) = self.rest.split_first() else {
            return Ok(None);
        };
        // X.690 clause 8.1.5: two zero octets end an indefinite-length value's contents. Reaching one
        // here means the enclosing value is finished, which is the same answer as running out.
        if identifier == 0x00 && after_identifier.first() == Some(&0x00) {
            self.rest = &[];
            return Ok(None);
        }
        if identifier & HIGH_TAG_NUMBER == HIGH_TAG_NUMBER {
            return Err(DerError::HighTagNumber);
        }
        let Some((&first_length, after_length)) = after_identifier.split_first() else {
            return Err(DerError::Truncated);
        };
        if first_length == 0x80 {
            if identifier & 0x20 == 0 {
                return Err(DerError::IndefinitePrimitive);
            }
            let end = end_of_contents(after_length, self.depth)?;
            let (contents, rest) = after_length.split_at(end);
            // Two octets for the marker itself; `end` is where it starts and `end_of_contents`
            // has already established that both are there.
            self.rest = rest.get(2..).unwrap_or(&[]);
            return Ok(Some(Value {
                identifier,
                contents,
                encoding: consumed(whole, self.rest),
                depth: self.depth,
                indefinite: true,
            }));
        }
        let (length, body) = if first_length & 0x80 == 0 {
            (usize::from(first_length), after_length)
        } else {
            let count = usize::from(first_length & 0x7F);
            if count == 0 || count > 4 {
                return Err(DerError::LengthTooLong);
            }
            let Some(octets) = after_length.get(..count) else {
                return Err(DerError::Truncated);
            };
            let mut length = 0usize;
            for &octet in octets {
                // Four octets of a `usize` that is at least 32 bits wide, so neither the shift
                // nor the sum can wrap; `MAX_VALUE` is checked against the result below.
                length = (length << 8) | usize::from(octet);
            }
            (length, after_length.get(count..).unwrap_or(&[]))
        };
        let Some(contents) = body.get(..length) else {
            return Err(DerError::Truncated);
        };
        self.rest = body.get(length..).unwrap_or(&[]);
        Ok(Some(Value {
            identifier,
            contents,
            encoding: consumed(whole, self.rest),
            depth: self.depth,
            indefinite: false,
        }))
    }
}

/// The prefix of `whole` that reading one value consumed, given what is left of it.
///
/// Both slices come from the same buffer and `rest` is always a suffix of `whole`, so the
/// difference in lengths is the number of octets the value occupied. Written as a length rather
/// than as pointer arithmetic because that keeps it inside `#![forbid(unsafe_code)]`, and the
/// saturating subtraction and `unwrap_or` are the two ways an impossible pair is made to yield the
/// whole slice rather than to panic.
fn consumed<'a>(whole: &'a [u8], rest: &[u8]) -> &'a [u8] {
    let taken = whole.len().saturating_sub(rest.len());
    whole.get(..taken).unwrap_or(whole)
}

/// Which of the distinguished encoding rules a region departs from.
///
/// One variant per rule, because a caller that refuses a region owes a reader the rule rather than
/// the word *malformed*: RFC 5652 section 5.4 makes the signature over "the message digest of the
/// complete DER encoding of the SignedAttrs value", and *which* restriction the producer broke is
/// the difference between a file a signer could still have signed and one it could not.
///
/// The clause numbers are ITU-T X.690's, and they are not all in clause 10. Clause 10's own
/// opening sentence pulls the rest in: DER is clause 8's basic encoding together with clause 10's
/// restrictions and those listed in clause 11. So a non-minimal `INTEGER` is a departure from
/// clause 8.3.2, which binds DER by that sentence, and a `SET OF` out of order is a departure from
/// clause 11.6 — neither is a clause 10 subclause and both are DER's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum NotCanonical {
    /// A value states X.690 clause 8.1.3.6's indefinite length, which clause 10.1 forbids.
    #[error(
        "a value states an indefinite length, and X.690 clause 10.1 requires the definite form"
    )]
    IndefiniteLength,
    /// A definite length is not written in the fewest octets — X.690 clause 10.1.
    #[error(
        "a length of {length} is written in {stated} octets where X.690 clause 10.1 needs {needed}"
    )]
    LengthNotMinimal {
        /// The number of contents octets the length states.
        length: usize,
        /// How many length octets the file spent on it.
        stated: usize,
        /// How many the minimum form needs.
        needed: usize,
    },
    /// A bit string, octet string or restricted character string is constructed — clause 10.2.
    #[error("a string value with tag {tag} is constructed, which X.690 clause 10.2 forbids")]
    ConstructedString {
        /// The universal tag number of the string type.
        tag: u8,
    },
    /// A `SET`'s or `SET OF`'s members are not in ascending order — clause 11.6, and clause 10.3.
    #[error("a SET's members are not in the ascending order X.690 clause 11.6 requires")]
    SetOutOfOrder,
    /// A `BOOLEAN` states a contents octet that is neither zero nor all ones — clause 11.1.
    #[error("a BOOLEAN states {octet:#04X}, and X.690 clause 11.1 admits only 0x00 and 0xFF")]
    BooleanNotZeroOrAllOnes {
        /// The contents octet the file states.
        octet: u8,
    },
    /// A bit string leaves a bit set in the unused tail of its final octet — clause 11.2.1.
    #[error("a BIT STRING leaves a bit set that X.690 clause 11.2.1 requires to be zero")]
    BitStringUnusedBitSet,
    /// An `INTEGER` is written in more octets than its value needs — clause 8.3.2.
    #[error("an INTEGER is not written in the fewest octets X.690 clause 8.3.2 allows")]
    IntegerNotMinimal,
    /// An `OBJECT IDENTIFIER` writes a subidentifier with a leading `80` octet — clause 8.19.2.
    #[error(
        "an OBJECT IDENTIFIER subidentifier is not in the fewest octets X.690 clause 8.19.2 allows"
    )]
    ObjectIdentifierNotMinimal,
    /// A `UTCTime` or `GeneralizedTime` is not in the form clause 11.7 or 11.8 requires.
    #[error("a time value departs from X.690 clause 11.7 or 11.8: {because}")]
    TimeNotCanonical {
        /// Which of the clause's requirements the value misses.
        because: &'static str,
    },
}

/// Whether a region is written in the distinguished encoding rules, throughout and at every depth.
///
/// # The question this reader's tolerance makes a caller ask
///
/// RFC 5652 encodes a CMS object in BER and says so in its section 2: "each content type permits
/// single pass processing using indefinite-length Basic Encoding Rules (BER) encoding". So the
/// indefinite lengths this reader accepts are the RFC's own, and a reader that refused them would
/// be refusing conforming objects. The same paragraph then names the exception, and it is the
/// whole of it: "Signed attributes and authenticated attributes are the only data types used in
/// the CMS that require DER encoding." Section 5.3 states it as a requirement — "SignedAttributes
/// MUST be DER encoded, even if the rest of the structure is BER encoded" — and section 5.4 says
/// why it is load-bearing rather than tidy: what a signature over signed attributes is verified
/// against is "the message digest of the complete DER encoding of the SignedAttrs value".
///
/// A caller holding a region the RFC requires in DER asks this before digesting it. A
/// [`NotCanonical`] means the octets the producer wrote are not the octets a conforming signer
/// signed, and the caller owes a refusal *naming the rule* rather than a digest over the wrong
/// bytes — which would come back as *this signature does not verify*, a sentence about the
/// signature where the truth is a sentence about the encoding.
///
/// # What is checked, and what a walk over octets cannot reach
///
/// Every restriction below is decidable from the encoding alone. Three of clause 11's are not, and
/// they are absent for that reason rather than by oversight:
///
/// - **Clause 11.5**, which forbids encoding a component equal to its `DEFAULT`, needs the ASN.1
///   module: nothing in the octets says a component had a default.
/// - **Clause 11.2.2**, which removes a named bit list's trailing zero bits, needs X.680's 22.7 to
///   have been applied, which is again the module's.
/// - **Clause 11.3** and **11.4**, for `REAL` and `GeneralString`, describe types no structure
///   under RFC 5652 that this crate reads carries at all.
///
/// One structural limit is worth stating rather than discovering: the universal-type rules are
/// applied to universal-class values only. RFC 5652 spells its optional members `[0] IMPLICIT`, so
/// an octet string carried under a context tag states no universal tag and this walk cannot know
/// what type it is. That is a gap in coverage, not a tolerance — such a value is still checked for
/// everything the class does not hide, which is clause 10.1's two rules and clause 11.6's.
///
/// # Errors
///
/// Any [`DerError`] the region's encoding produces. An unreadable region is not a departure: the
/// question was never answered, and the two are different things for a caller to say.
pub fn is_canonical(bytes: &[u8]) -> Result<Option<NotCanonical>, DerError> {
    canonical_throughout(&mut Reader::new(bytes)?)
}

/// Whether every value in a region states a definite length, at every depth.
///
/// [`is_canonical`] answers this and eight more rules; what keeps this one its own function is
/// that it is the only DER restriction *this reader* relaxes, and so the only one whose answer
/// changes which octets exist to be digested. [`Value::had_indefinite_length`] is the same
/// question about a single value.
///
/// # Errors
///
/// Any [`DerError`] the region's encoding produces, on [`is_canonical`]'s reasoning.
pub fn every_length_is_definite(bytes: &[u8]) -> Result<bool, DerError> {
    definite_throughout(&mut Reader::new(bytes)?)
}

/// [`every_length_is_definite`], once the region is a reader.
///
/// Recursion is bounded by [`MAX_DEPTH`], which [`Value::children`] enforces by returning
/// [`DerError::TooDeep`] rather than by descending.
fn definite_throughout(reader: &mut Reader<'_>) -> Result<bool, DerError> {
    while let Some(value) = reader.next_value()? {
        if value.had_indefinite_length() {
            return Ok(false);
        }
        if value.is_constructed() && !definite_throughout(&mut value.children()?)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// [`is_canonical`], once the region is a reader: the first departure, or `None`.
///
/// Recursion is bounded by [`MAX_DEPTH`], which [`Value::children`] enforces by returning
/// [`DerError::TooDeep`] rather than by descending.
fn canonical_throughout(reader: &mut Reader<'_>) -> Result<Option<NotCanonical>, DerError> {
    let mut previous: Option<&[u8]> = None;
    let sorted = reader.set;
    while let Some(value) = reader.next_value()? {
        if let Some(departure) = value.departure() {
            return Ok(Some(departure));
        }
        // Clause 11.6 compares whole encodings, so the ordering is decided by the enclosing
        // reader rather than inside any child: what is compared is what the file wrote for each
        // member, header included.
        if sorted {
            if previous.is_some_and(|before| precedes(value.encoding, before)) {
                return Ok(Some(NotCanonical::SetOutOfOrder));
            }
            previous = Some(value.encoding);
        }
        if value.is_constructed()
            && let Some(departure) = canonical_throughout(&mut value.children()?)?
        {
            return Ok(Some(departure));
        }
    }
    Ok(None)
}

/// Whether `later` sorts before `earlier` under X.690 clause 11.6's comparison.
///
/// The clause compares the encodings as octet strings "with the shorter components being padded at
/// their trailing end with 0-octets", and the NOTE beside it says those octets are for the
/// comparison only. So a common prefix decides nothing, and what settles a pair of different
/// lengths is whether the longer one's tail is all zeros — equal under the padding — or not.
fn precedes(later: &[u8], earlier: &[u8]) -> bool {
    for index in 0..later.len().max(earlier.len()) {
        let left = later.get(index).copied().unwrap_or(0);
        let right = earlier.get(index).copied().unwrap_or(0);
        if left != right {
            return left < right;
        }
    }
    false
}

/// The universal tag numbers X.690 clause 10.2 forbids the constructed form to.
///
/// Clause 10.2 names "bitstring, octetstring and restricted character string types". The restricted
/// ones are X.680's, and the eleven numbers below are their universal tags; `CHARACTER STRING`
/// (tag 29) is the unrestricted type and is deliberately absent, the clause not naming it.
const STRING_TAGS: [u8; 13] = [
    3,  // BIT STRING
    4,  // OCTET STRING
    12, // UTF8String
    18, // NumericString
    19, // PrintableString
    20, // T61String
    21, // VideotexString
    22, // IA5String
    25, // GraphicString
    26, // VisibleString
    27, // GeneralString
    28, // UniversalString
    30, // BMPString
];

/// `UTCTime`, primitive and universal — the type X.690 clause 11.8 restricts.
const UTC_TIME: u8 = 23;
/// `GeneralizedTime`, likewise, for clause 11.7.
const GENERALIZED_TIME: u8 = 24;
/// `BOOLEAN`, for clause 11.1.
const BOOLEAN: u8 = 1;
/// `BIT STRING`, for clause 11.2.1.
const BIT_STRING: u8 = 3;

impl Value<'_> {
    /// The first distinguished-encoding rule this one value departs from, if any.
    ///
    /// Only this value: a constructed one's children are walked by [`canonical_throughout`], and
    /// clause 11.6's ordering belongs to the enclosing reader rather than to any member of it.
    fn departure(&self) -> Option<NotCanonical> {
        if self.indefinite {
            return Some(NotCanonical::IndefiniteLength);
        }
        // The identifier is one octet for every tag this reader reads (see `tag_number`), so what
        // the header spent beyond it is the length octets, and the minimum form is arithmetic on
        // the contents length.
        let header = self.encoding.len().saturating_sub(self.contents.len());
        let stated = header.saturating_sub(1);
        let needed = minimum_length_octets(self.contents.len());
        if stated != needed {
            return Some(NotCanonical::LengthNotMinimal {
                length: self.contents.len(),
                stated,
                needed,
            });
        }
        if self.class() != Class::Universal {
            return None;
        }
        let tag = self.tag_number();
        if self.is_constructed() {
            return STRING_TAGS
                .contains(&tag)
                .then_some(NotCanonical::ConstructedString { tag });
        }
        match tag {
            BOOLEAN => match self.contents {
                [octet] if *octet != 0x00 && *octet != 0xFF => {
                    Some(NotCanonical::BooleanNotZeroOrAllOnes { octet: *octet })
                }
                _ => None,
            },
            BIT_STRING => bit_string_departure(self.contents),
            // `INTEGER` and `ENUMERATED`, clause 8.4 making the second the encoding of the first.
            INTEGER | 10 => integer_departure(self.contents),
            OBJECT_IDENTIFIER | 13 => object_identifier_departure(self.contents),
            UTC_TIME => time_departure(self.contents, 13),
            GENERALIZED_TIME => time_departure(self.contents, 15),
            _ => None,
        }
    }
}

/// How many length octets X.690 clause 10.1's minimum form spends on a given contents length.
///
/// Clause 8.1.3.4's short form is one octet for 127 or fewer; clause 8.1.3.5's long form is a
/// count octet followed by the length as an unsigned binary integer, which the minimum form writes
/// in the fewest octets that hold it.
fn minimum_length_octets(length: usize) -> usize {
    if length < 0x80 {
        return 1;
    }
    let mut octets = 0usize;
    let mut remaining = length;
    while remaining > 0 {
        octets = octets.saturating_add(1);
        remaining >>= 8;
    }
    octets.saturating_add(1)
}

/// X.690 clause 11.2.1 for one bit string's contents, plus clause 8.6.2.2's range on the count.
///
/// The initial octet counts the unused bits in the final octet and clause 8.6.2.2 puts it in the
/// range zero to seven; clause 8.6.2.3 makes an empty bit string a lone zero octet. A count
/// outside the range is a departure from BER, which DER inherits whole.
pub(crate) fn bit_string_departure(contents: &[u8]) -> Option<NotCanonical> {
    let (&unused, rest) = contents.split_first()?;
    if unused > 7 || (unused != 0 && rest.is_empty()) {
        return Some(NotCanonical::BitStringUnusedBitSet);
    }
    if unused == 0 {
        return None;
    }
    // The unused bits are the low `unused` bits of the final octet; clause 11.2.1 requires each of
    // them to be zero. `unused` is now between one and seven — clause 8.6.2.2's range, with zero
    // returned above — so the shift stays inside a `u8`.
    let mask = 0xFFu8 >> (8u8.saturating_sub(unused));
    (rest.last().copied().unwrap_or(0) & mask != 0).then_some(NotCanonical::BitStringUnusedBitSet)
}

/// X.690 clause 8.3.2 for one integer's contents.
///
/// Where the contents are more than one octet, the first octet and bit 8 of the second may be
/// neither all ones nor all zero — which is the clause's way of saying a redundant leading `00` or
/// `FF` is not written, and its NOTE says as much: "\[t]hese rules ensure that an integer value is
/// always encoded in the smallest possible number of octets". Clause 8.3.1 requires at least one
/// octet, so an empty `INTEGER` is a departure too.
fn integer_departure(contents: &[u8]) -> Option<NotCanonical> {
    match contents {
        [] => Some(NotCanonical::IntegerNotMinimal),
        [first, second, ..]
            if (*first == 0x00 && *second & 0x80 == 0)
                || (*first == 0xFF && *second & 0x80 != 0) =>
        {
            Some(NotCanonical::IntegerNotMinimal)
        }
        _ => None,
    }
}

/// X.690 clause 8.19.2 for one object identifier's contents.
///
/// Each subidentifier is a base-128 number whose octets carry bit 8 set except the last, and the
/// clause requires the fewest: "the leading octet of the subidentifier shall not have the value
/// 8016". A series that never ends is a truncated encoding rather than a non-minimal one, and is
/// reported under the same rule because the contents are not an object identifier either way.
fn object_identifier_departure(contents: &[u8]) -> Option<NotCanonical> {
    let mut leading = true;
    for &octet in contents {
        if leading && octet == 0x80 {
            return Some(NotCanonical::ObjectIdentifierNotMinimal);
        }
        leading = octet & 0x80 == 0;
    }
    // `leading` is true exactly when the last octet ended a subidentifier.
    (!leading).then_some(NotCanonical::ObjectIdentifierNotMinimal)
}

/// X.690 clauses 11.7 and 11.8 for one time value's contents.
///
/// `digits` is how many the type's fixed part has — ten for `UTCTime`'s two-digit year through its
/// seconds, twelve for `GeneralizedTime`'s four-digit year — so `digits + 1` is the whole encoding
/// with its terminating "Z" and nothing optional. Both clauses require that terminator and require
/// the seconds element to be present; clause 11.7.3 and 11.7.4 restrict `GeneralizedTime`'s
/// fraction, which `UTCTime` does not have at all. The midnight rule (clause 11.7.5, clause 11.8.3)
/// is what rejects an hours element of 24.
fn time_departure(contents: &[u8], length: usize) -> Option<NotCanonical> {
    let fixed = length.saturating_sub(1);
    if contents.len() < length {
        return Some(NotCanonical::TimeNotCanonical {
            because: "it is shorter than a terminated encoding with its seconds element",
        });
    }
    if contents.last() != Some(&b'Z') {
        return Some(NotCanonical::TimeNotCanonical {
            because: "it does not terminate with Z",
        });
    }
    if !contents.get(..fixed)?.iter().all(u8::is_ascii_digit) {
        return Some(NotCanonical::TimeNotCanonical {
            because: "its date and time elements are not all digits",
        });
    }
    // The hours element is the two digits before the minutes and seconds, so it starts four
    // octets from the end of the fixed part.
    if contents.get(fixed.saturating_sub(6)..fixed.saturating_sub(4)) == Some(b"24") {
        return Some(NotCanonical::TimeNotCanonical {
            because: "midnight is written as hour 24 rather than as the following day",
        });
    }
    let fraction = contents.get(fixed..contents.len().saturating_sub(1))?;
    if fraction.is_empty() {
        return None;
    }
    match fraction.split_first() {
        Some((b'.', digits))
            if !digits.is_empty()
                && digits.iter().all(u8::is_ascii_digit)
                && digits.last() != Some(&b'0') => {}
        _ => {
            return Some(NotCanonical::TimeNotCanonical {
                because: "its fractional-seconds element is not a point followed by digits \
                          without trailing zeros",
            });
        }
    }
    None
}

/// Where an indefinite-length value's contents stop: the offset of its end-of-contents marker.
///
/// The scan walks the children, because a marker is only this value's if it is not inside one of
/// them, and skipping a definite-length child costs its length rather than a walk. The depth bound
/// is what stops a file from nesting indefinite lengths until the stack ends.
fn end_of_contents(bytes: &[u8], depth: u8) -> Result<usize, DerError> {
    if depth.saturating_add(1) >= MAX_DEPTH {
        return Err(DerError::TooDeep);
    }
    let mut at = 0usize;
    loop {
        let Some(rest) = bytes.get(at..) else {
            return Err(DerError::Unterminated);
        };
        let [identifier, first_length, ..] = *rest else {
            return Err(DerError::Unterminated);
        };
        if identifier == 0x00 && first_length == 0x00 {
            return Ok(at);
        }
        if identifier & HIGH_TAG_NUMBER == HIGH_TAG_NUMBER {
            return Err(DerError::HighTagNumber);
        }
        // Every step below moves `at` forward by at least the two header octets just read, so the
        // loop is bounded by the input's length.
        let header = at.saturating_add(2);
        if first_length == 0x80 {
            if identifier & 0x20 == 0 {
                return Err(DerError::IndefinitePrimitive);
            }
            let Some(inner) = bytes.get(header..) else {
                return Err(DerError::Unterminated);
            };
            let inner_end = end_of_contents(inner, depth.saturating_add(1))?;
            at = header.saturating_add(inner_end).saturating_add(2);
            continue;
        }
        let (length, header) = if first_length & 0x80 == 0 {
            (usize::from(first_length), header)
        } else {
            let count = usize::from(first_length & 0x7F);
            if count == 0 || count > 4 {
                return Err(DerError::LengthTooLong);
            }
            let Some(octets) = bytes.get(header..header.saturating_add(count)) else {
                return Err(DerError::Unterminated);
            };
            let mut length = 0usize;
            for &octet in octets {
                length = (length << 8) | usize::from(octet);
            }
            (length, header.saturating_add(count))
        };
        at = header.saturating_add(length);
        if at > bytes.len() {
            return Err(DerError::Unterminated);
        }
    }
}

/// One DER value: `identifier`, X.690 clause 10.1's definite length in the fewest octets, and
/// `contents`.
pub(crate) fn tlv(identifier: u8, contents: &[u8]) -> Vec<u8> {
    let mut out = vec![identifier];
    let length = contents.len();
    if length < 0x80 {
        // Below 0x80, so it fits in the one octet of the short form.
        out.push(u8::try_from(length).unwrap_or(0));
    } else {
        let octets = length.to_be_bytes();
        let skip = octets.iter().take_while(|&&octet| octet == 0).count();
        let significant = &octets[skip..];
        // At most eight octets follow, so the count fits in the initial octet's seven bits.
        out.push(0x80 | u8::try_from(significant.len()).unwrap_or(0));
        out.extend_from_slice(significant);
    }
    out.extend_from_slice(contents);
    out
}

#[cfg(test)]
mod tests {
    use super::{
        Class, DerError, INTEGER, MAX_VALUE, NotCanonical, OBJECT_IDENTIFIER, Reader, SEQUENCE, SET,
    };

    /// One value, with the given identifier and contents, in the shortest length form.
    fn value(identifier: u8, contents: &[u8]) -> Vec<u8> {
        let mut out = vec![identifier];
        assert!(contents.len() < 128, "the fixtures here are all short");
        out.push(u8::try_from(contents.len()).unwrap_or(0));
        out.extend_from_slice(contents);
        out
    }

    /// A `SEQUENCE` around already-encoded children — a region for [`super::is_canonical`] to walk.
    fn region(children: &[Vec<u8>]) -> Vec<u8> {
        value(SEQUENCE, &children.concat())
    }

    /// Every rule [`super::is_canonical`] states, planted one at a time beside a conforming twin.
    ///
    /// **Each row is a pair that differs by exactly one thing** (trap 13): a value violating one
    /// rule and the same value written as DER requires. A checker that only ever refused would be
    /// trivially correct and would say nothing about whether any rule is load-bearing; a checker
    /// whose conforming twin also failed would be firing on the shape rather than on the defect.
    /// Both halves of every pair are asserted, and the walk is one level down inside a `SEQUENCE`
    /// so that a check reading only a region's top-level values would miss every one of them.
    #[test]
    fn every_rule_is_planted_beside_the_encoding_that_obeys_it() {
        // X.690 clause 10.1: the definite form, in the minimum number of octets.
        let indefinite = {
            let mut out = vec![SEQUENCE, 0x80];
            out.extend_from_slice(&value(INTEGER, &[0x07]));
            out.extend_from_slice(&[0x00, 0x00]);
            out
        };
        // The same `SEQUENCE { INTEGER 7 }`, with the length written in two octets.
        let padded = vec![SEQUENCE, 0x81, 0x03, INTEGER, 0x01, 0x07];
        let rows: [(Vec<u8>, NotCanonical, Vec<u8>); 9] = [
            (
                indefinite,
                NotCanonical::IndefiniteLength,
                value(SEQUENCE, &value(INTEGER, &[0x07])),
            ),
            (
                padded,
                NotCanonical::LengthNotMinimal {
                    length: 3,
                    stated: 2,
                    needed: 1,
                },
                value(SEQUENCE, &value(INTEGER, &[0x07])),
            ),
            // Clause 10.2: a constructed `OCTET STRING`, against the primitive one.
            (
                value(0x24, &value(0x04, b"abc")),
                NotCanonical::ConstructedString { tag: 4 },
                value(0x04, b"abc"),
            ),
            // Clause 11.6: two members of a `SET` in descending order.
            (
                value(
                    SET,
                    &[value(INTEGER, &[0x02]), value(INTEGER, &[0x01])].concat(),
                ),
                NotCanonical::SetOutOfOrder,
                value(
                    SET,
                    &[value(INTEGER, &[0x01]), value(INTEGER, &[0x02])].concat(),
                ),
            ),
            // Clause 11.1: a `BOOLEAN` TRUE written as 1 rather than with all eight bits set.
            (
                value(0x01, &[0x01]),
                NotCanonical::BooleanNotZeroOrAllOnes { octet: 0x01 },
                value(0x01, &[0xFF]),
            ),
            // Clause 11.2.1: three unused bits, one of which is set.
            (
                value(0x03, &[0x03, 0xF8 | 0x04]),
                NotCanonical::BitStringUnusedBitSet,
                value(0x03, &[0x03, 0xF8]),
            ),
            // Clause 8.3.2: a redundant leading zero octet, which DER inherits from BER.
            (
                value(INTEGER, &[0x00, 0x07]),
                NotCanonical::IntegerNotMinimal,
                value(INTEGER, &[0x07]),
            ),
            // Clause 8.19.2: `1.2.840.113549` with its third subidentifier padded by a `80` octet.
            (
                value(OBJECT_IDENTIFIER, &[0x2A, 0x80, 0x86, 0x48]),
                NotCanonical::ObjectIdentifierNotMinimal,
                value(OBJECT_IDENTIFIER, &[0x2A, 0x86, 0x48]),
            ),
            // Clause 11.8.2: a `UTCTime` with its seconds element omitted.
            (
                value(0x17, b"2608070000Z"),
                NotCanonical::TimeNotCanonical {
                    because: "it is shorter than a terminated encoding with its seconds element",
                },
                value(0x17, b"260807000000Z"),
            ),
        ];
        for (planted, rule, conforming) in rows {
            assert_eq!(
                super::is_canonical(&region(std::slice::from_ref(&planted))),
                Ok(Some(rule)),
                "the planted {rule:?} was not named"
            );
            assert_eq!(
                super::is_canonical(&region(&[conforming])),
                Ok(None),
                "the control for {rule:?} is DER and must not be refused"
            );
        }
    }

    /// The three comparisons that a reversed pair of members would not reach.
    ///
    /// Clause 11.6 compares the members of a set as octet strings, which means the *length* octets
    /// are compared before any contents are — so what decides an ordering is usually the shorter
    /// encoding rather than the smaller value, and a test that only reversed two equal-length
    /// members would never see the difference. Clause 11.7.3 forbids a fractional-seconds
    /// element's trailing zeros and clause 11.8.3 writes midnight as the following day's
    /// `000000`; both clauses print the invalid forms as examples, and both are asserted below
    /// against the valid ones printed beside them.
    #[test]
    fn the_comparisons_are_the_clauses_own() {
        // `SET { OCTET STRING "a", OCTET STRING "ab" }`: the length octet decides, and the
        // shorter member comes first however the contents compare.
        assert_eq!(
            super::is_canonical(&region(&[value(
                SET,
                &[value(0x04, b"a"), value(0x04, b"ab")].concat()
            )])),
            Ok(None)
        );
        assert_eq!(
            super::is_canonical(&region(&[value(
                SET,
                &[value(0x04, b"ab"), value(0x04, b"a")].concat()
            )])),
            Ok(Some(NotCanonical::SetOutOfOrder))
        );
        // The padding the clause states is for the comparison only, and between two well-formed
        // members it decides nothing: encodings of different lengths differ in their length octets
        // before the shorter one runs out. It is implemented because the clause states it, and
        // asserted here directly because no pair of members can reach it.
        assert!(!super::precedes(
            &[0x04, 0x01, 0x61, 0x00],
            &[0x04, 0x01, 0x61]
        ));
        assert!(!super::precedes(
            &[0x04, 0x01, 0x61],
            &[0x04, 0x01, 0x61, 0x00]
        ));
        assert!(super::precedes(
            &[0x04, 0x01, 0x61],
            &[0x04, 0x01, 0x61, 0x01]
        ));
        // Clause 8.6.2.2 admits a count of zero and clause 8.6.2.3 makes an empty bit string a
        // lone zero octet, so both are DER and neither may be read as a bit left set. Every real
        // certificate's signature is the first of the two, which is how this was found.
        assert_eq!(
            super::is_canonical(&region(&[value(0x03, &[0x00, 0xFF, 0xFF])])),
            Ok(None)
        );
        assert_eq!(
            super::is_canonical(&region(&[value(0x03, &[0x00])])),
            Ok(None)
        );
        // Clause 11.7.3's spurious trailing zeros, which the clause's own example names.
        assert!(matches!(
            super::is_canonical(&region(&[value(0x18, b"19920622123421.0Z")])),
            Ok(Some(NotCanonical::TimeNotCanonical { .. }))
        ));
        assert_eq!(
            super::is_canonical(&region(&[value(0x18, b"19920722132100.3Z")])),
            Ok(None)
        );
        // Clause 11.8.3's midnight, which the clause's own example names as invalid.
        assert!(matches!(
            super::is_canonical(&region(&[value(0x17, b"920520240000Z")])),
            Ok(Some(NotCanonical::TimeNotCanonical { .. }))
        ));
        assert_eq!(
            super::is_canonical(&region(&[value(0x17, b"920521000000Z")])),
            Ok(None)
        );
    }

    /// Each value hands back the octets the file wrote, header and all.
    ///
    /// What needs it is RFC 5035 section 5.4.1.1's `certHash`, "computed over the entire
    /// DER-encoded certificate (including the signature)": a hash over [`super::Value::contents`]
    /// would be a hash over the wrong message, and the two differ by exactly the header this
    /// asserts is there. Both length forms are checked, and the long one with a length octet count
    /// of its own, because a reconstructed header would agree with the short form and diverge on
    /// the others.
    #[test]
    fn a_value_carries_the_octets_it_was_written_as() {
        for bytes in [
            // Short form: SEQUENCE of one INTEGER.
            vec![SEQUENCE, 0x03, 0x02, 0x01, 0x07],
            // Long form, one length octet: the same SEQUENCE with 130 octets of contents.
            {
                let mut out = vec![SEQUENCE, 0x81, 0x82, 0x04, 0x80];
                out.extend(std::iter::repeat_n(0xAA, 128));
                out
            },
        ] {
            // A trailing value, so that a reader taking too much would be visible as a length.
            let mut input = bytes.clone();
            input.extend_from_slice(&[0x02, 0x01, 0x09]);
            let mut reader = Reader::new(&input).expect("under the ceiling");
            let value = reader.next_value().expect("parses").expect("holds a value");
            assert_eq!(value.encoding(), bytes.as_slice());
            assert!(
                value.encoding().ends_with(value.contents)
                    && value.encoding().len() > value.contents.len(),
                "the contents with the file's own header in front of them"
            );
            let next = reader
                .next_value()
                .expect("parses")
                .expect("holds a second value");
            assert_eq!(next.encoding(), &[0x02, 0x01, 0x09]);
        }
    }

    /// Every value in a definite-length sequence, with its contents.
    #[test]
    fn a_definite_length_sequence_yields_its_members() {
        // SEQUENCE { OBJECT IDENTIFIER 1.2.840.113549.1.7.2, INTEGER 1 }
        let bytes = [
            SEQUENCE,
            0x0E,
            OBJECT_IDENTIFIER,
            0x09,
            0x2A,
            0x86,
            0x48,
            0x86,
            0xF7,
            0x0D,
            0x01,
            0x07,
            0x02,
            0x02,
            0x01,
            0x01,
        ];
        let mut reader = Reader::new(&bytes).expect("within MAX_VALUE");
        let outer = reader
            .next_value()
            .expect("a well-formed sequence")
            .expect("one value");
        assert_eq!(outer.class(), Class::Universal);
        assert!(outer.is_constructed());
        let mut inner = outer.children().expect("depth 1");
        let oid = inner.next_value().expect("well formed").expect("an oid");
        assert_eq!(
            oid.object_identifier(),
            Some([0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x07, 0x02].as_slice())
        );
        let integer = inner
            .next_value()
            .expect("well formed")
            .expect("an integer");
        assert_eq!(integer.contents, [0x01]);
        assert_eq!(inner.next_value().expect("well formed"), None);
    }

    /// X.690 clause 8.1.3.6's indefinite length, which DER forbids and Adobe's handler writes.
    ///
    /// The outer sequence states length octet `80` and is closed by `00 00`; the inner one counts
    /// its bytes. Both spellings have to come out as the same three values, or the tolerance this
    /// module documents would be a different reading of the same file.
    #[test]
    fn an_indefinite_length_value_ends_at_its_marker() {
        let bytes = [
            SEQUENCE, 0x80, // outer, indefinite
            0x02, 0x01, 0x07, // INTEGER 7
            SEQUENCE, 0x03, 0x02, 0x01, 0x09, // SEQUENCE { INTEGER 9 }
            0x00, 0x00, // end of contents
            0x04, 0x01, 0x2A, // an OCTET STRING after it, which must still be read
        ];
        let mut reader = Reader::new(&bytes).expect("within MAX_VALUE");
        let outer = reader.next_value().expect("well formed").expect("a value");
        assert_eq!(outer.contents.len(), 8, "everything before the marker");
        let mut inner = outer.children().expect("depth 1");
        assert_eq!(
            inner
                .next_value()
                .expect("well formed")
                .expect("an integer")
                .contents,
            [0x07]
        );
        assert!(
            inner
                .next_value()
                .expect("well formed")
                .expect("a sequence")
                .is_constructed()
        );
        assert_eq!(inner.next_value().expect("well formed"), None);
        let after = reader.next_value().expect("well formed").expect("a value");
        assert_eq!(after.contents, [0x2A], "the marker is consumed, not left");
    }

    /// The zero padding §12.8.3.3.1 requires is not a value and does not become one.
    ///
    /// That clause tells a producer to pad `/Contents` with zeros up to the space allocated for it,
    /// because a CMS object's length cannot be predicted before it is built. A pair of zero octets
    /// is also X.690's end-of-contents marker, so a reader that stripped the padding before parsing
    /// would cut that marker off an indefinite-length encoding — which is exactly how this test came
    /// to exist, on the first draft of this module.
    #[test]
    fn trailing_padding_is_not_read_as_a_value() {
        let bytes = [SEQUENCE, 0x03, 0x02, 0x01, 0x05, 0x00, 0x00, 0x00, 0x00];
        let mut reader = Reader::new(&bytes).expect("within MAX_VALUE");
        assert!(reader.next_value().expect("well formed").is_some());
        assert_eq!(
            reader.next_value().expect("well formed"),
            None,
            "the padding ends the reader rather than becoming a value"
        );
    }

    /// A length that runs past the end of the input is refused rather than clamped.
    #[test]
    fn a_length_past_the_end_is_truncated_rather_than_clamped() {
        let bytes = [SEQUENCE, 0x7F, 0x02, 0x01, 0x05];
        let mut reader = Reader::new(&bytes).expect("within MAX_VALUE");
        assert_eq!(reader.next_value(), Err(DerError::Truncated));
    }

    /// X.690 clause 8.1.2.4's high-tag-number form is refused by name, both where a value is read
    /// and inside an indefinite-length value whose end is being found, rather than its second
    /// identifier octet being read as a length.
    #[test]
    fn a_high_tag_number_is_refused_by_name() {
        // Context-specific and primitive, its tag number continued into a second octet.
        let mut reader = Reader::new(&[0x9F, 0x1F, 0x01, 0x00]).expect("small");
        assert_eq!(reader.next_value(), Err(DerError::HighTagNumber));

        // The same identifier as a child of an indefinite-length sequence.
        let mut reader =
            Reader::new(&[SEQUENCE, 0x80, 0x9F, 0x1F, 0x01, 0x00, 0x00, 0x00]).expect("small");
        assert_eq!(reader.next_value(), Err(DerError::HighTagNumber));

        // Tag number 30, the largest the low form holds, still reads.
        let mut reader = Reader::new(&[0x9E, 0x01, 0x00]).expect("small");
        let value = reader.next_value().expect("well formed").expect("a value");
        assert_eq!(value.tag_number(), 30);
    }

    /// The bounds, each checked on the shape that would otherwise run away.
    #[test]
    fn the_bounds_hold() {
        // An indefinite length with no marker anywhere.
        let mut reader = Reader::new(&[SEQUENCE, 0x80, 0x02, 0x01, 0x05]).expect("small");
        assert_eq!(reader.next_value(), Err(DerError::Unterminated));

        // A primitive value may not state one at all (X.690 clause 8.1.3.6 applies to constructed).
        let mut reader = Reader::new(&[0x04, 0x80, 0x00, 0x00]).expect("small");
        assert_eq!(reader.next_value(), Err(DerError::IndefinitePrimitive));

        // Five length octets is more than MAX_VALUE could ever need.
        let mut reader = Reader::new(&[SEQUENCE, 0x85, 0, 0, 0, 0, 1, 0]).expect("small");
        assert_eq!(reader.next_value(), Err(DerError::LengthTooLong));

        // Nesting past MAX_DEPTH, built as sequences one inside the next.
        let mut nested = vec![0x02, 0x01, 0x00];
        for _ in 0..super::MAX_DEPTH {
            let mut wrapper = vec![SEQUENCE, u8::try_from(nested.len()).unwrap_or(0)];
            wrapper.append(&mut nested);
            nested = wrapper;
        }
        let mut reader = Reader::new(&nested).expect("small");
        let mut value = reader.next_value().expect("well formed").expect("a value");
        let deepest = loop {
            match value.children() {
                Err(error) => break error,
                Ok(mut inner) => match inner.next_value() {
                    Ok(Some(next)) => value = next,
                    Ok(None) | Err(_) => panic!("the nesting should end at MAX_DEPTH"),
                },
            }
        };
        assert_eq!(deepest, DerError::TooDeep);

        // And a value larger than MAX_VALUE is refused before any of that.
        assert_eq!(
            Reader::new(&vec![0u8; MAX_VALUE.saturating_add(1)]).map(|_| ()),
            Err(DerError::TooLarge)
        );
    }
}
