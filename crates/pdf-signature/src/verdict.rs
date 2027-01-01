//! The one type in this program that can say *valid*, and the proof it cannot be made without.
//!
//! ISO 32000-2 §12.8.1 divides a signature into three questions — has the document changed, does
//! the signature verify, is the signer anyone to believe — and this project answers the first two
//! (ADR 0215, ADR 0229). The third needs an anchor, RFC 5280 section 6.1.1 makes an anchor input
//! (d), and ADR 1039 made it a host's to supply. [`crate::trust::Supply`] is the supplying; this is
//! what a host may be told once it has supplied.
//!
//! # Why a type and not a function
//!
//! Every module in this crate has spent its life refusing the word. [`crate::signature::
//! Authenticity::Verified`] means *this signature was made with the key in a certificate the file
//! itself carried*; [`crate::revision::Judgement::WithinWhatIsPermitted`] is a statement about
//! objects; [`crate::trust::Trust::Anchored`] is a path that reached somebody's anchor. None of
//! them is a verdict, and the discipline that kept them apart was a convention — a rule written in
//! doc comments and kept by every round that read them.
//!
//! A convention is the wrong instrument for the sentence a reader acts on. So the rule is a type
//! here: [`Valid`] has no public constructor and no public field, [`Verdict::reached`] is the only
//! function in this tree that makes one, and it takes an [`Anchored`] — which in turn can only be
//! made from a [`Trust::Anchored`]. A caller with no anchor cannot reach the word by any path,
//! including a wrong one. ADR 1076.
//!
//! # What *valid* is being claimed to mean
//!
//! All of the following, and nothing beyond them:
//!
//! - the bytes `/ByteRange` names still hash to the digest the signature records (§12.8.1's
//!   question 1, [`Integrity::Unchanged`]), and those bytes are the whole of the revision it
//!   signed but the signature value ([`Binding`]);
//! - no change made after it is one its `/DocMDP`, `/UR3` or `FieldMDP` transform does not
//!   permit, or one this program could not rank (§12.8.2.2 to §12.8.2.4, [`Binding`]);
//! - the signature verifies under the key in the signer's certificate (question 2,
//!   [`Authenticity::Verified`]);
//! - a certification path from that certificate reaches an anchor **this host supplied**, and every
//!   check RFC 5280 section 6.1 states over it passed (question 3, [`Anchored`]);
//! - §12.8.4's material in this document says that path is not revoked, or says nothing and the
//!   host's [`Acceptance`] admits that (ADR 1067's rule is untouched: an absence is never a
//!   [`Revocation::Good`], and admitting one is a *host's* decision made in the open);
//! - where the document carries §12.8.5's document timestamps, the chain is established (ADR 1071).
//!
//! **Every one of those is asserted *as of an instant*, and [`BestSignatureTime`] is which one.**
//! §12.8.3.3.1 leaves what to do with a verified token's time to the signature handler; this tree
//! is the handler and the treatment it defines is ETSI EN 319 102-1 clause 5.5.4's
//! best-signature-time, paraphrased there. A verdict never says *valid now* — it says valid as of
//! the earliest moment this signature is proven to have existed, which is the reader's clock unless
//! a token proved an earlier one, and [`Valid::when`] is what a report owes a reader alongside the
//! word.
//!
//! It is not a claim that the anchor is a good anchor, that the signer is who the certificate says,
//! or that the document means what it appears to. Those are the host's, the authority's and the
//! reader's respectively, and this program has nothing to add to any of them.

use crate::revocation::{Revocation, Undetermined};
use crate::signature::{Authenticity, Integrity};
use crate::trust::{CertifiedKey, PathRefusal, Responder, SearchBound, Trust};
use crate::x509::Instant;

/// A certification path that reached an anchor a host supplied.
///
/// **The proof, and the only way to one is [`Self::of`].** A [`Trust::NoAnchorSupplied`], a
/// [`Trust::NoPathToAnyAnchor`] and a [`Trust::Refused`] all answer `None`, so a caller holding one
/// of these is a caller for whom RFC 5280 section 6.1 ran to the end over a chain somebody outside
/// this program vouched for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anchored {
    length: usize,
    revocation: Revocation,
    each: Vec<Revocation>,
    revocation_issued: Option<Instant>,
    revocation_issuer: Option<CertifiedKey>,
    keys: Vec<CertifiedKey>,
    responders: Vec<Responder>,
    standing: Standing,
}

/// Whose anchor ended the path — the reader's own setting, or a trusted list.
///
/// **The distinction is the owner's** (`doc/questions/A800` item 3): a company's own certificate,
/// which its people sign with every day, is valid *locally* — to whoever has chosen to trust that
/// company's authority — and a report that called it invalid, or that called it valid in the same
/// words as a signature a Member State's supervisory body stands behind, would tell the reader
/// something false either way. So a [`Valid`] always carries one of the two, and a report says
/// which (ADR 2834).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Standing {
    /// **Locally valid**: the path ended at an anchor the reader's own trust setting names —
    /// certificates a host, a person or an organisation chose (RFC 5280 section 6.1.1 input (d),
    /// [`crate::trust::Supply`]) — and at no service a trusted list publishes.
    Local,
    /// The path ended at a service digital identity a trusted list publishes, which is the set of
    /// anchors ETSI TS 119 172-4 REQ-4.2-03 a) prescribes for an EU qualified signature.
    ///
    /// Boxed because a listing carries the signing certificate's statements as well as the
    /// list's names, and a `Standing` is held by every valid verdict whether listed or not.
    Listed(Box<Listing>),
}

/// The listed service whose digital identity ended a path, as ETSI TS 119 615 clause 4.3 returned
/// it.
///
/// **Not an eIDAS qualification level.** Whether a signature is a qualified one is TS 119 615
/// clauses 4.4 and 4.5's determination, over the certificate's QC statements and the service's
/// qualifications extension at the best signature time, and ETSI TS 119 172-4 REQ-4.4.2-06 joins
/// them; this records what that determination starts from (ADR 2835).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    /// TS 119 612 clause 5.3.10's scheme territory of the list.
    pub territory: String,
    /// Clause 5.3.2's sequence number of the list.
    pub sequence_number: u64,
    /// Clause 5.4.1's TSP name.
    pub provider: String,
    /// Clause 5.5.2's service name.
    pub service: String,
    /// Clause 5.5.1's service type identifier.
    pub service_type: String,
    /// The service's status at the signing certificate's `notBefore` (TS 119 615 clause 4.3's
    /// `SI-at-Date-time`), a TS 119 612 clause 5.5.4 URI; `None` where it had none yet.
    pub status_at_issue: Option<String>,
    /// How far the list's own authenticity was established.
    pub authentication: crate::trusted_list::Authentication,
    /// What the signing certificate's own `qcStatements` say, in ETSI EN 319 412-5 clause 4.2's
    /// terms — the issuer's claims that TS 119 615 clause 4.4 starts from, carried unweighed.
    pub statements: crate::qc_statement::Stated,
    /// ETSI TS 119 615 clause 4.4's determination for the signing certificate at the best
    /// signature time (ETSI TS 119 172-4 REQ-4.4.2-01): an indication about the certificate, never
    /// the signature's level, which clause 4.5 and REQ-4.4.2-06 decide (ADR 2864).
    pub qualification: crate::trusted_list::determination::Qualification,
}

impl Anchored {
    /// The proof a [`Trust::Anchored`] is, and `None` for every other answer.
    #[must_use]
    pub fn of(trust: &Trust) -> Option<Self> {
        match trust {
            Trust::Anchored {
                length,
                revocation,
                each,
                keys,
                responders,
                revocation_issued,
                revocation_issuer,
            } => Some(Self {
                length: *length,
                revocation: revocation.clone(),
                each: each.clone(),
                revocation_issued: *revocation_issued,
                revocation_issuer: *revocation_issuer,
                keys: keys.clone(),
                responders: responders.clone(),
                standing: Standing::Local,
            }),
            _ => None,
        }
    }

    /// The proof a [`Trust::Anchored`] is, where the anchors were the digital identity of the
    /// service `listing` names, and `None` for every other answer.
    #[must_use]
    pub fn listed(trust: &Trust, listing: Listing) -> Option<Self> {
        Self::of(trust).map(|anchored| Self {
            standing: Standing::Listed(Box::new(listing)),
            ..anchored
        })
    }

    /// Whose anchor ended the path.
    #[must_use]
    pub const fn standing(&self) -> &Standing {
        &self.standing
    }

    /// RFC 5280 section 6.1's `n`: how many certificates the path holds, the anchor excluded.
    #[must_use]
    pub const fn path_length(&self) -> usize {
        self.length
    }

    /// What §12.8.4's material in the document said about that path.
    #[must_use]
    pub const fn revocation(&self) -> &Revocation {
        &self.revocation
    }

    /// The key and validity of each certificate on the path, target first and the anchor
    /// excluded.
    #[must_use]
    pub fn keys(&self) -> &[CertifiedKey] {
        &self.keys
    }

    /// The delegated OCSP responders the material named about the path's certificates.
    #[must_use]
    pub fn responders(&self) -> &[Responder] {
        &self.responders
    }

    /// The issue instant of the revocation information that decided the signing certificate's
    /// status, where any did ([`Trust::Anchored::revocation_issued`]).
    #[must_use]
    pub const fn revocation_issued(&self) -> Option<Instant> {
        self.revocation_issued
    }

    /// The certificate the document carries that an end-entity anchor's revocation was asked
    /// through ([`Trust::Anchored::revocation_issuer`], ADR 4160).
    #[must_use]
    pub const fn revocation_issuer(&self) -> Option<&CertifiedKey> {
        self.revocation_issuer.as_ref()
    }
}

/// What proved the signature already existed at [`BestSignatureTime::at`].
///
/// Three answers, and the first is the absence of the other two: with nothing proving an earlier
/// moment the instant is the reader's clock, which is not a proof of anything and is named as such.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Proof {
    /// Nothing proved the signature existed before now, so the instant is the reader's own clock.
    ///
    /// The overwhelming majority of signed documents, and every one of them where no host named an
    /// anchor: a token's instant is established only through a path to somebody's anchor
    /// (ADR 1039, ADR 1071).
    NothingButTheReadersClock,
    /// §12.8.5's document timestamp over this signature established the instant.
    ADocumentTimestamp,
    /// §12.8.3.3.1's timestamp attribute on this signature established it.
    ThisSignaturesTimestampAttribute,
}

/// The earliest instant at which the existence of a signature is proven — the instant its
/// certification path is validated at.
///
/// **The concept is ETSI EN 319 102-1 clause 5.5.4's best-signature-time**, and the two rules that
/// make it are that clause's steps 1 and 3 b) paraphrased: it starts as the reader's current time,
/// and a time-stamp token whose own validation passed lowers it to that token's generation time
/// where that is *earlier*. It never moves later than the clock it started from, which is why a
/// token stating a `genTime` in the future proves nothing and is ignored rather than believed.
///
/// What it is *for* is the question §12.8.3.3.1 hands to a handler — "The specific treatment of
/// this timestamp tokens and its processing is left to the particular signature handlers to
/// define." This tree is the handler, and the treatment is this: the instant is RFC 5280 section
/// 6.1.1's input (b) for the signing certificate's path, so a certificate that has since expired
/// still validates a signature made while it was current, and it is the validation time for
/// revocation, so a revocation that took effect after it does not reach the signature
/// (clause 5.5.4 step 4) a)).
///
/// **A proof is what distinguishes the two.** Where the instant is only the reader's clock nothing
/// is proven about the past, so neither carve-out applies; [`Self::is_proven`] is that distinction
/// and [`Proof`] says which token supplied it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BestSignatureTime {
    at: Instant,
    proof: Proof,
}

impl BestSignatureTime {
    /// The instant with nothing proving an earlier one: the reader's clock.
    #[must_use]
    pub const fn now(at: Instant) -> Self {
        Self {
            at,
            proof: Proof::NothingButTheReadersClock,
        }
    }

    /// A token's established instant, taken where it is earlier than what is held.
    ///
    /// Earlier and not merely different: the value is the earliest moment the signature is *proven*
    /// to have existed, so a later token says nothing this one does not already say, and a token
    /// ahead of the reader's clock would move the question into a future nobody has evidence
    /// about. Ties keep what is held, which leaves §12.8.4.2's document timestamp ahead of
    /// §12.8.3.4.8's attribute where both name the same second (ADR 1085 put them in that order).
    #[must_use]
    pub const fn proven_at(self, at: Instant, proof: Proof) -> Self {
        if at.unix_seconds() < self.at.unix_seconds() {
            Self { at, proof }
        } else {
            self
        }
    }

    /// RFC 5280 section 6.1.1's input (b), as this signature's evidence fixes it.
    #[must_use]
    pub const fn at(&self) -> Instant {
        self.at
    }

    /// What proved it, or that nothing did.
    #[must_use]
    pub const fn proof(&self) -> Proof {
        self.proof
    }

    /// Whether a token established the instant, rather than the reader's clock supplying it.
    #[must_use]
    pub const fn is_proven(&self) -> bool {
        !matches!(self.proof, Proof::NothingButTheReadersClock)
    }
}

/// What a host will accept where §12.8.4's material answers nothing.
///
/// **A policy, asked once, where a host can supply it** — `CLAUDE.md` principle 3's shape, and the
/// same shape ADR 1039 gave the anchors themselves. The alternative is a refusal hard-coded at the
/// point of the operation, which that principle names as the thing to avoid.
///
/// ADR 1067's rule is not what this relaxes and cannot be: [`Revocation::Good`] stays "only ever
/// the output of arithmetic this program performed", and an absence of material stays
/// [`Revocation::Unknown`] with its reason kept. What this decides is what the *host* does with an
/// `Unknown` — and the two answers are different sentences to a reader rather than the same
/// sentence with a different threshold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Acceptance {
    /// Nothing short of a [`Revocation::Good`] this program computed will do.
    ///
    /// The default, because a host that has not said is a host that has not decided, and deciding
    /// on its behalf in the permissive direction is how an unchecked certificate comes to look
    /// checked.
    #[default]
    RevocationMustBeGood,
    /// An [`Undetermined`] status is admitted, and the reason travels into the verdict.
    ///
    /// The honest case for this is §12.8.4's own: a document whose store carries nothing says
    /// nothing about revocation, and RFC 5280 section 6.3.3's remedy — fetch a newer list — is the
    /// one branch a document cannot supply and `CLAUDE.md` principle 3 gives this program no
    /// network for. A host that knows its anchors and its documents may reasonably decide that the
    /// other four answers are enough; [`Valid::revocation`] is what keeps that visible afterwards.
    UnknownRevocationAccepted,
}

/// What a host accepts of a cryptographic suite ETSI TS 119 312 no longer admits.
///
/// ETSI EN 319 102-1 clause 5.1.4.3 makes cryptographic constraints an input to validation, and the
/// owner chose its default (`doc/questions/A1172`, ADR 4011): a signature whose own suite TS 119 312
/// does not admit at the best signature time ([`applicability::ts_119_312::Assessment::withholding`]) is
/// not called valid, so MD5, SHA-1 and a short RSA modulus never reach the word. A host may relax
/// it, once and in the place it supplies every other validation input (`CLAUDE.md` principle 3);
/// the assessment is said beside the verdict either way, so relaxing it changes the word and never
/// what the reader is told about the suite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum SuiteConstraint {
    /// A suite TS 119 312 does not admit at the best signature time withholds the word.
    #[default]
    PhasedOutWithheld,
    /// Such a suite is reported and does not withhold the word.
    PhasedOutAccepted,
}

/// What §12.8.5's chain of document timestamps contributes to a verdict.
///
/// §12.8.5 is optional, so a document carrying no timestamp reserves nothing: [`Self::None`] is the
/// ordinary case and the overwhelming majority of signed documents. Where a document *does* carry
/// one, ADR 1071's four steps decide whether an instant was established, and a chain this program
/// could not establish is a statement the document makes that this program could not check — which
/// is a reservation rather than a detail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Timestamps {
    /// The document carries no `/Type /DocTimeStamp` dictionary.
    None,
    /// The outermost token's instant, established under ADR 1071's four steps.
    Established(Instant),
    /// The document carries at least one and this program established no instant from it.
    NotEstablished,
}

/// Why the word was not said.
///
/// One variant per thing that can stop it, each carrying what it was told, because which of them
/// stopped it decides what a person can do about it: a document that moved is a fact about the
/// file, an anchor nobody named is a fact about this program's inputs, and an unknown revocation is
/// a fact about what the document preserved.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Reservation {
    /// Nobody supplied an anchor, so §12.8.1's third question was never asked.
    ///
    /// This program's own default answer, and not a defect in the document (ADR 1039).
    #[error("nobody has named a certification authority to end this signature's chain at")]
    NoAnchorSupplied,
    /// No path from the signer's certificate reached any anchor the host supplied.
    #[error(
        "no certification path from the signer's certificate reaches any anchor supplied ({examined} certificate(s) examined)"
    )]
    NoPathToAnyAnchor {
        /// How many certificates the search looked at.
        examined: usize,
    },
    /// The path search reached one of its bounds before any path to an anchor validated, so
    /// whether one exists is not known (review 2499's G10, ADR 6054).
    #[error(
        "the search for a certification path stopped at its bound before reaching an anchor: {bound} ({examined} certificate(s) examined)"
    )]
    PathSearchCut {
        /// The bound that was reached.
        bound: SearchBound,
        /// How many certificates the search looked at.
        examined: usize,
    },
    /// Every path the search found was refused by RFC 5280 section 6.1.
    #[error("every certification path to a supplied anchor was refused: {refusal}")]
    PathRefused {
        /// The first refusal any prospective path produced.
        refusal: PathRefusal,
    },
    /// The bytes `/ByteRange` names no longer hash to the digest the signature records.
    #[error("the bytes that signature covers were modified after it was signed (§12.8.1)")]
    TheDocumentChanged,
    /// The digest matches and the `/ByteRange` leaves bytes besides the signature value outside
    /// it — bytes a reader parses and no digest was taken over (§12.8.1, ADR 3937).
    #[error(
        "a part of the file is not under that signature, so part of what is shown could be \
         changed without the signature noticing (ISO 32000-2 §12.8.1: its /ByteRange: {why})"
    )]
    RangeLeavesBytesUnsigned {
        /// What the range leaves out.
        why: binding::Unbound,
    },
    /// A change made after the signature is one its transform does not permit, or one this
    /// program could not rank or compare against it (§12.8.2.2 to §12.8.2.4, ADR 3937).
    #[error("{why}")]
    ChangedAfterSigning {
        /// What the comparison with the signed revision came to.
        why: binding::Later,
    },
    /// §12.8.1's question 1 was not answered at all: every [`Integrity`] but `Unchanged`,
    /// `Changed` and `UnderTheSignersKey` — an unreadable range or one outside this file, an
    /// unknown digest, no signature value, a value that is not a CMS object, or one that records
    /// no digest of the document and signs something other than its bytes.
    #[error("whether the document changed since it was signed could not be decided")]
    ChangeNotDecided,
    /// The signature does not verify under the key in the signer's certificate.
    #[error(
        "the signature does not verify under the key in the signer's certificate (§12.8.3.3.1)"
    )]
    TheSignatureDoesNotVerify,
    /// §12.8.1's question 2 was not answered at all — no signer certificate, a key this program
    /// does not compute on, a certificate that would not parse.
    #[error("whether the signature verifies under the signer's key could not be decided")]
    VerificationNotDecided,
    /// §12.8.4's material revokes a certificate on the path, at or before the instant asked about.
    ///
    /// A revocation dated *after* a [`BestSignatureTime`] a token proved is not this: ETSI
    /// EN 319 102-1 clause 5.5.4 step 4) a) lets such a signature go on, because the token is
    /// evidence that it existed before the certificate was revoked.
    #[error(
        "a certificate on the certification path is revoked (certificate {position} of the path)"
    )]
    Revoked {
        /// How far down the path the revoked certificate is, the target being 0.
        position: usize,
        /// From when, by its issuer: the revocation date, or RFC 5280 section 5.3.2's invalidity
        /// date where that is earlier.
        from: Instant,
    },
    /// No revocation status could be determined, and this host's [`Acceptance`] does not admit one.
    #[error("the revocation status of a certificate on the path is undetermined: {why}")]
    RevocationUndetermined {
        /// RFC 5280 section 6.3.3's `UNDETERMINED` with its reason kept.
        why: Undetermined,
    },
    /// Revocation was not asked at all, because the caller supplied no §12.8.4 material.
    #[error("revocation was not checked, because no §12.8.4 material was supplied")]
    RevocationNotChecked,
    /// The document carries §12.8.5 timestamps and this program established no instant from them.
    #[error("this document's §12.8.5 timestamp chain establishes no instant")]
    TimestampNotEstablished,
    /// A constraint of the signature policy the signature is bound to is broken.
    ///
    /// ISO 32000-2 §12.8.3.4.4 makes enforcing those constraints a validator's duty, so a broken one
    /// withholds the word whatever the other answers were (ADR 2560).
    #[error(
        "the signature breaks a constraint of the signature policy it was made under: {constraint}"
    )]
    PolicyConstraintBroken {
        /// The broken constraint, as its finding says it.
        constraint: String,
    },
    /// ETSI TS 119 312 does not admit the signature's own suite at its best signature time, and
    /// the host kept the default [`SuiteConstraint`] (ADR 4011).
    #[error(
        "{} does not admit this signature's cryptographic suite at its best signature time: {}",
        applicability::ts_119_312::SOURCE,
        withheld(.issue)
    )]
    SuiteNotAdmitted {
        /// The issue that withholds the word, the gravest where there are several.
        issue: applicability::ts_119_312::Issue,
    },
    /// The path validation answered something this build has no sentence for.
    ///
    /// Unreachable today and here for the reason [`Verdict::of`]'s last arm states: [`Trust`] is
    /// `#[non_exhaustive]`, and a verdict is the wrong place to discover that by guessing.
    #[error("the certification path answered something this build does not recognise")]
    PathAnswerNotRecognised,
}

/// A signature this program is prepared to call valid, and what that rests on.
///
/// **No public constructor and no public field.** [`Verdict::reached`] is the only function that
/// makes one and it requires an [`Anchored`]; the accessors below are how a report says what the
/// word was based on. That is the whole mechanism, and it is a type rather than a rule in a comment
/// because a rule in a comment is kept by whoever reads it (ADR 1076).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Valid {
    path_length: usize,
    revocation: Revocation,
    revocation_issued: Option<Instant>,
    revocation_issuer: Option<CertifiedKey>,
    keys: Vec<CertifiedKey>,
    responders: Vec<Responder>,
    when: BestSignatureTime,
    timestamps: Timestamps,
    standing: Standing,
}

impl Valid {
    /// RFC 5280 section 6.1's `n`: how many certificates the path to the anchor holds.
    #[must_use]
    pub const fn path_length(&self) -> usize {
        self.path_length
    }

    /// The key and validity of each certificate on that path, target first and the anchor
    /// excluded: what ETSI TS 119 312 clause 9.5 asks of the authorities' keys
    /// ([`applicability::Asked::path`]).
    #[must_use]
    pub fn keys(&self) -> &[CertifiedKey] {
        &self.keys
    }

    /// The delegated OCSP responders the material named about that path's certificates, each by
    /// the position of the certificate it answered about ([`applicability::Asked::responders`]).
    #[must_use]
    pub fn responders(&self) -> &[Responder] {
        &self.responders
    }

    /// What §12.8.4's material said about that path — a [`Revocation::Good`] this program computed,
    /// or an [`Revocation::Unknown`] the host's [`Acceptance::UnknownRevocationAccepted`] admitted.
    #[must_use]
    pub const fn revocation(&self) -> &Revocation {
        &self.revocation
    }

    /// The issue instant of the revocation information that decided the signing certificate's
    /// status — ETSI EN 319 102-1 clause 5.2.6.4 step 4)'s latest issued instance — or `None`
    /// where none answered about it ([`applicability::Asked::revocation_issued`], ADR 4013).
    #[must_use]
    pub const fn revocation_issued(&self) -> Option<Instant> {
        self.revocation_issued
    }

    /// Where the signer's certificate is itself the anchor, the certificate the document carries
    /// that its revocation was asked through ([`Trust::Anchored::revocation_issuer`], ADR 4160);
    /// `None` on a path of one or more certificates, whose issuers are the path's.
    #[must_use]
    pub const fn revocation_issuer(&self) -> Option<&CertifiedKey> {
        self.revocation_issuer.as_ref()
    }

    /// RFC 5280 section 6.1.1's input (b): the instant the path was validated at.
    #[must_use]
    pub const fn at(&self) -> Instant {
        self.when.at()
    }

    /// That instant with what fixed it — the reader's clock, or the token that proved an earlier
    /// one.
    #[must_use]
    pub const fn when(&self) -> BestSignatureTime {
        self.when
    }

    /// What §12.8.5's chain contributed.
    #[must_use]
    pub const fn timestamps(&self) -> Timestamps {
        self.timestamps
    }

    /// Whose anchor the path ended at: [`Standing::Local`] is *locally valid*, and a report says
    /// so in those words.
    #[must_use]
    pub const fn standing(&self) -> &Standing {
        &self.standing
    }
}

impl Reservation {
    /// The reservation a certification path that ended at no anchor is.
    #[must_use]
    pub fn of_path(trust: &Trust) -> Self {
        match trust {
            Trust::NoAnchorSupplied => Self::NoAnchorSupplied,
            Trust::NoPathToAnyAnchor { examined } => Self::NoPathToAnyAnchor {
                examined: *examined,
            },
            Trust::Refused { refusal, .. } => Self::PathRefused {
                refusal: refusal.clone(),
            },
            Trust::Cut {
                bound, examined, ..
            } => Self::PathSearchCut {
                bound: *bound,
                examined: *examined,
            },
            // Unreachable while `Anchored::of` answers `Some` for exactly `Trust::Anchored`,
            // and named rather than folded into one of the three above: [`Trust`] is
            // `#[non_exhaustive]`, and a variant added later must arrive as a reservation of
            // its own rather than as somebody else's sentence.
            _ => Self::PathAnswerNotRecognised,
        }
    }
}

/// §12.8.1's three questions answered together, for one signature.
///
/// **Two variants, closed, and closed on purpose**: a verdict either says the word or says why it
/// does not, and a third state would be a way of saying it partly. [`Reservation`] is where the
/// reasons live and it is the enumeration that grows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Every one of them is answered and every answer is the one that permits the word.
    Valid(Valid),
    /// It is not, and this is the first thing that stopped it.
    Reserved(Reservation),
}

impl Verdict {
    /// The verdict, from every answer §12.8.1 divides the work into.
    ///
    /// `trust` decides whether [`Self::reached`] is reachable at all: an [`Anchored`] is made from
    /// it or the verdict is the reservation that answer names.
    #[must_use]
    pub fn of(
        integrity: &Integrity,
        binding: &Binding,
        authenticity: &Authenticity,
        trust: &Trust,
        acceptance: Acceptance,
        timestamps: Timestamps,
        when: BestSignatureTime,
    ) -> Self {
        match Anchored::of(trust) {
            Some(anchored) => Self::reached(
                integrity,
                binding,
                authenticity,
                &anchored,
                acceptance,
                timestamps,
                when,
            ),
            None => Self::Reserved(Reservation::of_path(trust)),
        }
    }

    /// The verdict where a path reached a supplied anchor — **the only route to [`Valid`]**.
    ///
    /// The order of the checks is §12.8.1's own division of the work, so that the reservation a
    /// caller gets names the earliest thing that stopped the word rather than the last.
    #[must_use]
    pub fn reached(
        integrity: &Integrity,
        binding: &Binding,
        authenticity: &Authenticity,
        anchored: &Anchored,
        acceptance: Acceptance,
        timestamps: Timestamps,
        when: BestSignatureTime,
    ) -> Self {
        // Question 1. `UnderTheSignersKey` is not a failure: §12.8.3.2's value and a detached
        // `SignerInfo` with no signed attributes record no digest in the open, and question 2's
        // answer *is* question 1's for those two because their signature is over the document's
        // own bytes (`viewer_core::notes` words the same case). Question 2 checks that premise.
        match integrity {
            Integrity::Unchanged { .. } | Integrity::UnderTheSignersKey => {}
            Integrity::Changed { .. } => return Self::Reserved(Reservation::TheDocumentChanged),
            _ => return Self::Reserved(Reservation::ChangeNotDecided),
        }
        // Question 1's other half, which the digest cannot answer: what the range leaves out, and
        // what was changed after it (ADR 3937). A matching digest over a range that hides bytes
        // is a statement about the bytes it names and not about the document a reader is shown.
        if let Some(why) = binding.range() {
            return Self::Reserved(Reservation::RangeLeavesBytesUnsigned { why: *why });
        }
        if let Some(why) = binding.later() {
            return Self::Reserved(Reservation::ChangedAfterSigning { why: *why });
        }
        // Question 2.
        match authenticity {
            // A verification over anything but the document's bytes — attributes, or an
            // encapsulated content — says nothing about those bytes, so it cannot stand in for
            // question 1's missing comparison.
            Authenticity::Verified { over, .. }
                if *integrity == Integrity::UnderTheSignersKey && !over.binds_the_document() =>
            {
                return Self::Reserved(Reservation::ChangeNotDecided);
            }
            Authenticity::Verified { .. } => {}
            Authenticity::NotUnderThatKey { .. } => {
                return Self::Reserved(Reservation::TheSignatureDoesNotVerify);
            }
            _ => return Self::Reserved(Reservation::VerificationNotDecided),
        }
        // Question 3's remaining half: the path reached an anchor, and this is what the document's
        // own material said about it (ADR 1067). Each certificate is held to the signature's time
        // by itself, because the worst answer is one certificate's: an authority revoked after
        // that time does not excuse a signer revoked before it (ADR 9704).
        if let Some(reservation) = std::iter::once(anchored.revocation())
            .chain(&anchored.each)
            .find_map(|answer| revocation_reserves(answer, acceptance, when))
        {
            return Self::Reserved(reservation);
        }
        if timestamps == Timestamps::NotEstablished {
            return Self::Reserved(Reservation::TimestampNotEstablished);
        }
        Self::Valid(Valid {
            path_length: anchored.path_length(),
            revocation: anchored.revocation().clone(),
            revocation_issued: anchored.revocation_issued(),
            revocation_issuer: anchored.revocation_issuer().copied(),
            keys: anchored.keys().to_vec(),
            responders: anchored.responders().to_vec(),
            when,
            timestamps,
            standing: anchored.standing().clone(),
        })
    }

    /// The verdict once §12.8.3.4.4's policy constraints are enforced: a [`Valid`] becomes
    /// [`Reservation::PolicyConstraintBroken`] naming the first broken one, and nothing else
    /// changes — a policy can withhold the word and never grant it.
    #[must_use]
    pub fn under_policy(self, findings: &[crate::policy_rules::Finding]) -> Self {
        let broken = findings
            .iter()
            .find(|finding| finding.verdict == crate::policy_rules::Verdict::Broken);
        match (self, broken) {
            (Self::Valid(_), Some(finding)) => {
                Self::Reserved(Reservation::PolicyConstraintBroken {
                    constraint: finding.to_string(),
                })
            }
            (verdict, _) => verdict,
        }
    }

    /// The verdict once ETSI TS 119 312 is asked about the signature's suite: under
    /// [`SuiteConstraint::PhasedOutWithheld`] a [`Valid`] whose `assessment` holds an issue that
    /// withholds becomes [`Reservation::SuiteNotAdmitted`] naming the gravest one; under
    /// [`SuiteConstraint::PhasedOutAccepted`], or with no such issue, nothing changes. Like
    /// [`Self::under_policy`] it can withhold the word and never grant it.
    #[must_use]
    pub fn under_suites(
        self,
        assessment: Option<&applicability::ts_119_312::Assessment>,
        constraint: SuiteConstraint,
    ) -> Self {
        let withholding = match constraint {
            SuiteConstraint::PhasedOutWithheld => {
                assessment.and_then(applicability::ts_119_312::Assessment::withholding)
            }
            SuiteConstraint::PhasedOutAccepted => None,
        };
        match (self, withholding) {
            (Self::Valid(_), Some(issue)) => {
                Self::Reserved(Reservation::SuiteNotAdmitted { issue: *issue })
            }
            (verdict, _) => verdict,
        }
    }

    /// The [`Valid`] where there is one.
    #[must_use]
    pub const fn valid(&self) -> Option<&Valid> {
        match self {
            Self::Valid(valid) => Some(valid),
            Self::Reserved(_) => None,
        }
    }

    /// Why the word was not said, where it was not.
    #[must_use]
    pub const fn reservation(&self) -> Option<&Reservation> {
        match self {
            Self::Valid(_) => None,
            Self::Reserved(reservation) => Some(reservation),
        }
    }
}

/// What one certificate's revocation answer withholds the word for at `when`, or `None` where it
/// withholds nothing.
fn revocation_reserves(
    answer: &Revocation,
    acceptance: Acceptance,
    when: BestSignatureTime,
) -> Option<Reservation> {
    match answer {
        Revocation::Good { .. } => {}
        Revocation::Revoked {
            position,
            at: took_effect,
            invalid_from,
            ..
        } => {
            // **ETSI EN 319 102-1 clause 5.5.4 step 4) a): a revocation that took effect after
            // the signature is proven to have existed does not reach it.** The clause's own
            // condition is what the second half of this test is: the carve-out needs a proof of
            // existence, and the reader's clock is not one — without a token the process has no
            // evidence that the signature predates the revocation, and the answer stays what it
            // was. RFC 5280 section 6.3.3 states no such rule and could not: its steps (i)–(k)
            // never look at `revocationDate` at all, which is why holding the clause's
            // document was what this took.
            //
            // **And the instant compared against is the earlier of the two the issuer states.**
            // Section 5.3.2's `invalidityDate` is when the certificate is known or suspected to
            // have become invalid and "may be earlier than the revocation date in the CRL
            // entry", which is only when the CA processed it — so a carve-out measured from the
            // processing date would excuse a signature made with a key the issuer says was
            // already compromised.
            let from = invalid_from
                .filter(|from| from.unix_seconds() < took_effect.unix_seconds())
                .unwrap_or(*took_effect);
            if !(when.is_proven() && from.unix_seconds() > when.at().unix_seconds()) {
                return Some(Reservation::Revoked {
                    position: *position,
                    from,
                });
            }
        }
        Revocation::Unknown { why, .. } => {
            // A hold is the material answering, not the material missing: [`Acceptance`] is
            // what a host takes where §12.8.4's material answers nothing, and a suspension the
            // issuer stated is not that. EN 319 102-1 clause 5.2.6.4 step 4) c) makes it
            // INDETERMINATE/TRY_LATER whatever the host accepts (ADR 3939).
            if acceptance == Acceptance::RevocationMustBeGood
                || matches!(why, Undetermined::OnHold { .. })
            {
                return Some(Reservation::RevocationUndetermined { why: why.clone() });
            }
        }
        Revocation::NotChecked => {
            // A path of no certificates is no exception: its target's revocation was never
            // asked, and a host that requires a good status has not been given one. Where
            // ETSI TS 119 172-4 REQ-4.2-03 d) holds such a target to no constraint, the
            // caller that runs that validation says so in the acceptance it passes
            // (`level::determine`, ADR 4059).
            if acceptance == Acceptance::RevocationMustBeGood {
                return Some(Reservation::RevocationNotChecked);
            }
        }
    }
    None
}

/// [`Reservation::SuiteNotAdmitted`]'s clause: which table, and what it said.
fn withheld(issue: &applicability::ts_119_312::Issue) -> String {
    use applicability::ts_119_312::{Class, Issue};
    match *issue {
        Issue::NotListed(rule) => format!("{} lists no row for it", rule.citation()),
        Issue::PhasedOut {
            rule,
            entry,
            class: Class::Legacy { year, .. },
            ..
        } => format!(
            "{} lists {entry} as legacy, phased out at the end of {year}",
            rule.citation()
        ),
        // `withholds` admits no other issue; this arm keeps a sentence for one if it ever does.
        _ => "an issue it raises about the suite".to_owned(),
    }
}

pub mod applicability;
pub mod binding;
pub mod level;

pub use binding::Binding;

pub use level::Level;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod path_answers_tests;
