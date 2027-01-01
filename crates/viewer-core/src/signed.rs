//! What a person may make of a signature, as values: who signed, what came after, and each thing the
//! check found against it (ADRs 10901, 10902, 10915 and 11337).
//!
//! The checks are `pdf_signature`'s and the report in the standard's words is `notes`'. Here is what
//! of them a window words for a person who knows neither. **Each [`Finding`] is one thing one check
//! found**, so that a window's sentence for it can say that and nothing beside it; where several
//! hold, they stand the gravest first and none is left out.

use pdf_signature::revision::Brought;
use pdf_signature::signature::{Authenticity, Integrity, Signature};
use pdf_signature::verdict::binding::{Later, Transform, Unbound};
use pdf_signature::verdict::{Binding, Reservation};
use pdf_signature::x509::{self, Instant};

/// One signature: whose it is, and what may be made of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedBy {
    /// Its place among the document's signatures, as [`crate::Command::OpenSignedRevision`] counts
    /// them.
    pub place: usize,
    /// The name, where there is one.
    pub name: Option<SignedName>,
    /// The name typed into the file, Table 255's `/Name`, where the certificate states another: whoever
    /// signed chose it, and nobody vouches for it.
    pub typed: Option<String>,
    /// The signer's certificate as DER, where the signature brings one: what a copy for the signer would be
    /// encrypted for.
    pub certificate: Option<Vec<u8>>,
    /// When, by the signer's own clock: what the signature states, or else what the file does. Nobody
    /// vouches for either (ISO 32000-2 Table 255's `/M`).
    pub at: Option<pdf_syntax::Date>,
    /// What may be changed after it by its own word, where it says so and thereby certifies the document
    /// (§12.8.2.2).
    pub allows: Option<Allows>,
    /// What is in the file behind what was signed, where that is no finding.
    pub since: Since,
    /// Whether an authority the reader trusts vouches for the signer (§12.8.1's third question). It
    /// says nothing of what was added to the file afterwards.
    pub vouched_for: bool,
    /// What was found against it, the gravest first; nothing where all was asked and nothing found.
    pub findings: Vec<Finding>,
}

/// A signer's name and where it is from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignedName {
    /// The signer's certificate states it.
    Certificate(String),
    /// Only the file does, in Table 255's `/Name`, which is whatever was typed there.
    File(String),
}

/// A day, in the time of Greenwich, as a certificate states its days.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Day {
    /// The year.
    pub year: i32,
    /// The month, from 1.
    pub month: u8,
    /// The day of the month, from 1.
    pub day: u8,
}

impl Day {
    /// The day `at` falls on; `None` for one past the years a date is written with.
    fn of(at: Instant) -> Option<Self> {
        pdf_signature::policy_rules::duration::date(at).map(|date| Self {
            year: date.year,
            month: date.month,
            day: date.day,
        })
    }
}

/// What a certifying signature allows to be changed: Table 257's `/P`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Allows {
    /// Nothing.
    Nothing,
    /// Filling in forms, making pages from templates, and signing.
    FillingIn,
    /// Those, and making, deleting and changing annotations.
    Comments,
}

/// What is in the file behind what was signed, where nothing of it speaks against the signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Since {
    /// Nothing that counts as a change, so what is shown is what was signed.
    #[default]
    Nothing,
    /// Signatures and time stamps alone.
    Signatures,
    /// Changes, each of which the signer said may be made (§12.8.2.2, Table 257).
    WhatIsAllowed,
    /// Something a [`Finding`] names, or something nobody could look at.
    Found,
}

/// What a check comes to (ADR 10902): ETSI EN 319 102-1 clause 5.1.3's passed, undecided and failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Outcome {
    /// All was asked and nothing was found.
    Confirmed,
    /// Something could not be answered, or the document is not the one that was signed any more.
    CannotBeConfirmed,
    /// The signature does not hold.
    DoNotRely,
}

/// One thing found against a signature. In the order of their weight, the gravest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Finding {
    /// The bytes that were signed have another digest than the signature records (§12.8.1).
    Altered,
    /// The signature is not under the key of the certificate that came with it (§12.8.3.3.1).
    NotUnderTheKey,
    /// The signer named another certificate than the one that came with the signature (§12.8.3.4.5).
    AnotherCertificate,
    /// What was signed goes on after the file ends.
    CutOff,
    /// The signature does not say which bytes of the file it is for.
    NamesNoPart,
    /// The range leaves out something besides the signature's own value, which no digest covers.
    PartLeftOut,
    /// The range ends inside the save that added the signature, so the rest of it is under no digest.
    StopsShort,
    /// Something was changed that the signer's own statement does not allow (§12.8.2.2 to §12.8.2.4),
    /// which "shall invalidate the signature".
    ChangedAgainstTheRule,
    /// A certificate was withdrawn from the day on, the signer's own or one that vouches for it.
    Withdrawn {
        /// From when, by whoever issued it.
        from: Option<Day>,
        /// Whether it is the signer's own.
        own: bool,
    },
    /// The signer's certificate states other uses than signing documents.
    NotForSigning,
    /// The signature, its certificate or the bytes it is for could not be read.
    Unreadable,
    /// The certificate of the signer is not in the file.
    NoCertificate,
    /// The signature records nothing that says what the document was.
    SaysNotWhatWasSigned,
    /// It is made in a way this program does not know.
    UnknownKind,
    /// A later save took the signature out of the document (§7.5.6).
    TakenOut,
    /// The document was changed after it was signed.
    Changed,
    /// Something was added to the file after it was signed, and the two could not be compared.
    NotCompared,
    /// Annotations were made, changed or taken away after it was signed, and nothing else that counts.
    Marked,
    /// Fields were filled in after it was signed, which the signer neither allowed nor forbade.
    FilledIn,
    /// The signer's certificate was issued by nobody but its holder.
    SelfMade,
    /// The signer's certificate had run out, and nothing proves that the signature is older.
    RanOut {
        /// When.
        on: Option<Day>,
    },
    /// The signer's certificate does not hold yet, or one that vouches for it does not hold now.
    NotInForce,
    /// It is made with a method that is not held to be safe any more.
    OldMethod,
    /// Its method counted until a day that is past, and nothing proves that the signature is older
    /// (ADR 11615).
    MethodRanOut,
    /// A rule the signature was made under is broken.
    PolicyBroken,
    /// Nobody asked whether the certificate was withdrawn.
    WithdrawalNotAsked,
    /// Whether the certificate was withdrawn could not be found out.
    WithdrawalUnknown,
    /// The document has a time stamp that proves no time.
    TimeNotProven,
    /// A certificate between the signer's and an authority does not hold.
    ChainRefused,
    /// Nobody the reader trusts vouches for the certificate.
    NobodyVouches,
    /// No authority to trust was named, so nobody was asked.
    NobodyNamed,
    /// Who signed was not asked, or the question came to no answer.
    NotAsked,
}

impl Finding {
    /// Every one, the gravest first; a day is left out where one belongs.
    pub const EVERY: [Self; 32] = [
        Self::Altered,
        Self::NotUnderTheKey,
        Self::AnotherCertificate,
        Self::CutOff,
        Self::NamesNoPart,
        Self::PartLeftOut,
        Self::StopsShort,
        Self::ChangedAgainstTheRule,
        Self::Withdrawn {
            from: None,
            own: true,
        },
        Self::NotForSigning,
        Self::Unreadable,
        Self::NoCertificate,
        Self::SaysNotWhatWasSigned,
        Self::UnknownKind,
        Self::TakenOut,
        Self::Changed,
        Self::NotCompared,
        Self::Marked,
        Self::FilledIn,
        Self::SelfMade,
        Self::RanOut { on: None },
        Self::NotInForce,
        Self::OldMethod,
        Self::MethodRanOut,
        Self::PolicyBroken,
        Self::WithdrawalNotAsked,
        Self::WithdrawalUnknown,
        Self::TimeNotProven,
        Self::ChainRefused,
        Self::NobodyVouches,
        Self::NobodyNamed,
        Self::NotAsked,
    ];

    /// What a signature with this against it comes to.
    #[must_use]
    pub const fn outcome(self) -> Outcome {
        match self {
            Self::Altered
            | Self::NotUnderTheKey
            | Self::AnotherCertificate
            | Self::CutOff
            | Self::NamesNoPart
            | Self::PartLeftOut
            | Self::StopsShort
            | Self::ChangedAgainstTheRule
            | Self::Withdrawn { .. }
            | Self::NotForSigning => Outcome::DoNotRely,
            _ => Outcome::CannotBeConfirmed,
        }
    }

    /// Which question it answers.
    #[must_use]
    pub const fn about(self) -> About {
        match self {
            Self::Altered
            | Self::NotUnderTheKey
            | Self::AnotherCertificate
            | Self::CutOff
            | Self::NamesNoPart
            | Self::PartLeftOut
            | Self::StopsShort
            | Self::Unreadable
            | Self::NoCertificate
            | Self::SaysNotWhatWasSigned
            | Self::UnknownKind => About::WhatWasSigned,
            Self::ChangedAgainstTheRule
            | Self::TakenOut
            | Self::Changed
            | Self::NotCompared
            | Self::Marked
            | Self::FilledIn => About::WhatCameAfter,
            Self::Withdrawn { .. }
            | Self::NotForSigning
            | Self::SelfMade
            | Self::RanOut { .. }
            | Self::NotInForce
            | Self::OldMethod
            | Self::MethodRanOut
            | Self::PolicyBroken
            | Self::WithdrawalNotAsked
            | Self::WithdrawalUnknown
            | Self::TimeNotProven
            | Self::ChainRefused
            | Self::NobodyVouches
            | Self::NobodyNamed
            | Self::NotAsked => About::WhoSigned,
        }
    }
}

/// The question a finding answers: §12.8.1's first two, §12.8.2's, and §12.8.1's third.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum About {
    /// Whether the signature fits what it is for.
    WhatWasSigned,
    /// What became of the document afterwards.
    WhatCameAfter,
    /// Whether the signer is who the certificate says.
    WhoSigned,
}

impl SignedBy {
    /// What the gravest finding makes of it.
    #[must_use]
    pub fn outcome(&self) -> Outcome {
        self.gravest().map_or(Outcome::Confirmed, Finding::outcome)
    }

    /// The gravest finding, where there is one.
    #[must_use]
    pub fn gravest(&self) -> Option<Finding> {
        self.findings.first().copied()
    }

    /// Whether the signature fits the bytes it is for, all of them: the digest is theirs, the signature
    /// is under its key, and the range leaves nothing out.
    #[must_use]
    pub fn fits(&self) -> bool {
        !self
            .findings
            .iter()
            .any(|finding| finding.about() == About::WhatWasSigned)
    }
}

/// What a signature that states `level` allows; `None` for a level Table 257 does not define, which
/// gives nobody leave.
pub(crate) const fn allows(level: pdf_signature::signature::Modification) -> Option<Allows> {
    use pdf_signature::signature::Modification;
    match level {
        Modification::None => Some(Allows::Nothing),
        Modification::FormFilling => Some(Allows::FillingIn),
        Modification::FormFillingAndAnnotation => Some(Allows::Comments),
        Modification::Unknown(_) => None,
    }
}

/// The signer's name as `stated` has it, and where it is from (ADR 11111).
pub(crate) fn name(stated: &Signature) -> Option<SignedName> {
    use pdf_signature::signature::SignerName;
    stated.signer_name().map(|name| match name {
        SignerName::Certificate(name) => SignedName::Certificate(name),
        SignerName::Dictionary(name) => SignedName::File(name),
    })
}

/// Table 255's `/Name` of `stated`, where its certificate states another name (ADR 11466). A name with
/// other spaces or other capitals is the same one.
pub(crate) fn typed(stated: &Signature) -> Option<String> {
    let Some(SignedName::Certificate(certificate)) = name(stated) else {
        return None;
    };
    let plain = |name: &str| {
        name.split_whitespace()
            .map(str::to_lowercase)
            .collect::<Vec<_>>()
    };
    let typed = stated.name.as_deref()?;
    let is_another = !plain(typed).is_empty() && plain(typed) != plain(&certificate);
    is_another.then(|| typed.to_owned())
}

/// When `stated` says it was made.
pub(crate) fn date(stated: &Signature) -> Option<pdf_syntax::Date> {
    match stated.signing_time() {
        Some(at) => pdf_signature::policy_rules::duration::date(at),
        None => stated.signed_at_date(),
    }
}

/// What speaks against the signature itself: whether the bytes it is for are the ones that were signed,
/// by the key that came with it, and what its range leaves out (§12.8.1's first two questions).
pub(crate) fn against_the_signature(
    integrity: Integrity,
    binding: &Binding,
    authenticity: &Authenticity,
) -> Vec<Finding> {
    let mut found = Vec::new();
    match integrity {
        // What a range is that fits no file is the binding's to say, below.
        Integrity::Unchanged { .. } | Integrity::RangeNotInThisFile => {}
        // Then the signature is over the document's own bytes, and only its key can answer. One that
        // verifies over anything else leaves the question open (`Verdict::reached` reads it so too).
        Integrity::UnderTheSignersKey => {
            if matches!(authenticity, Authenticity::Verified { over, .. } if !over.binds_the_document())
            {
                found.push(Finding::SaysNotWhatWasSigned);
            }
        }
        Integrity::Changed { .. } => found.push(Finding::Altered),
        Integrity::NoDigestOfTheDocument => found.push(Finding::SaysNotWhatWasSigned),
        Integrity::UnknownDigest => found.push(Finding::UnknownKind),
        // An answer a later build gives is one this one cannot read.
        _ => found.push(Finding::Unreadable),
    }
    match authenticity {
        Authenticity::Verified { .. } | Authenticity::RangeNotInThisFile => {}
        Authenticity::NotUnderThatKey { .. } => found.push(Finding::NotUnderTheKey),
        Authenticity::SigningCertificateMismatch { .. } => found.push(Finding::AnotherCertificate),
        Authenticity::NoSignerCertificate { .. } => found.push(Finding::NoCertificate),
        Authenticity::KeyNotVerifiable { .. }
        | Authenticity::CurveNotVerifiable { .. }
        | Authenticity::AlgorithmNotVerifiable { .. }
        | Authenticity::PssParametersNotVerifiable { .. }
        | Authenticity::UnknownDigest { .. }
        | Authenticity::SigningCertificateUnverifiable { .. } => found.push(Finding::UnknownKind),
        _ => found.push(Finding::Unreadable),
    }
    match binding.range() {
        None => {
            if integrity == Integrity::RangeNotInThisFile {
                found.push(Finding::NamesNoPart);
            }
        }
        Some(Unbound::EndsPastTheFile { .. }) => found.push(Finding::CutOff),
        Some(Unbound::StopsInsideARevision) => found.push(Finding::StopsShort),
        Some(Unbound::NotTheSignatureValue { .. } | Unbound::MoreThanOneRegion { .. }) => {
            found.push(Finding::PartLeftOut);
        }
        // `NotThisFile`, and what a later build finds a range to be: none of it is a whole one.
        Some(_) => found.push(Finding::NamesNoPart),
    }
    found
}

/// What became of the document after it was signed: `brought` where the two states were compared,
/// `later` what stops the signer's own rules, and `allowed` whether the signer stated what may change
/// and each change is that.
pub(crate) fn against_what_came_after(
    brought: Option<Brought>,
    later: Option<Later>,
    allowed: bool,
) -> (Since, Vec<Finding>) {
    match later {
        Some(Later::NotPermitted {
            transform:
                Transform::DocMdp | Transform::FieldLock | Transform::FieldMdp | Transform::UsageRights,
            ..
        }) => return (Since::Found, vec![Finding::ChangedAgainstTheRule]),
        // It could not be ranked, so it is a change nobody can call allowed.
        Some(Later::NotRanked { .. }) => return (Since::Found, vec![Finding::Changed]),
        Some(_) => return (Since::Found, vec![Finding::NotCompared]),
        None => {}
    }
    match brought {
        Some(Brought::Nothing) => (Since::Nothing, Vec::new()),
        Some(Brought::Signatures) => (Since::Signatures, Vec::new()),
        Some(Brought::FilledIn) if allowed => (Since::WhatIsAllowed, Vec::new()),
        Some(Brought::FilledIn) => (Since::Found, vec![Finding::FilledIn]),
        // Allowed or not: a mark may lie over what was signed (ADR 10907 point 4).
        Some(Brought::Marks) => (Since::Found, vec![Finding::Marked]),
        Some(Brought::More) => (Since::Found, vec![Finding::Changed]),
        None => (Since::Found, vec![Finding::NotCompared]),
    }
}

/// Why nobody can say who signed, from what stopped the word: `None` where that was no question of
/// the certificate. `at` is the moment the certificates were asked about.
pub(crate) fn against_the_signer(
    reservation: &Reservation,
    signature: &Signature,
    at: Instant,
) -> Option<Finding> {
    use pdf_signature::revocation::Undetermined;
    use pdf_signature::trust::PathRefusal;
    Some(match reservation {
        Reservation::NoAnchorSupplied | Reservation::NoPathToAnyAnchor { .. }
            if signature.signer_vouches_for_itself() =>
        {
            Finding::SelfMade
        }
        Reservation::NoAnchorSupplied => Finding::NobodyNamed,
        Reservation::NoPathToAnyAnchor { .. } => Finding::NobodyVouches,
        Reservation::PathRefused { refusal } => match refusal {
            PathRefusal::KeyUsageForbidsDocumentSigning
            | PathRefusal::ExtendedKeyUsageForbidsDocumentSigning => Finding::NotForSigning,
            PathRefusal::NotCurrent => {
                let own = signature.signer_certificate();
                let ends = own
                    .as_deref()
                    .and_then(|der| x509::parse(der).ok()?.validity)
                    .map(|validity| validity.not_after);
                match ends {
                    Some(ends) if ends.unix_seconds() < at.unix_seconds() => {
                        Finding::RanOut { on: Day::of(ends) }
                    }
                    _ => Finding::NotInForce,
                }
            }
            _ => Finding::ChainRefused,
        },
        Reservation::Revoked { position, from } => Finding::Withdrawn {
            from: Day::of(*from),
            own: *position == 0,
        },
        Reservation::RevocationNotChecked
        | Reservation::RevocationUndetermined {
            why: Undetermined::NoMaterial,
        } => Finding::WithdrawalNotAsked,
        Reservation::RevocationUndetermined { .. } => Finding::WithdrawalUnknown,
        Reservation::TimestampNotEstablished => Finding::TimeNotProven,
        Reservation::PolicyConstraintBroken { .. } => Finding::PolicyBroken,
        Reservation::SuiteNotAdmitted { issue } if issue.has_only_run_out() => {
            Finding::MethodRanOut
        }
        Reservation::SuiteNotAdmitted { .. } => Finding::OldMethod,
        // Questions one and two, and §12.8.2's: said from the answers themselves.
        Reservation::TheDocumentChanged
        | Reservation::RangeLeavesBytesUnsigned { .. }
        | Reservation::ChangedAfterSigning { .. }
        | Reservation::ChangeNotDecided
        | Reservation::TheSignatureDoesNotVerify
        | Reservation::VerificationNotDecided => return None,
        _ => Finding::NotAsked,
    })
}

#[cfg(test)]
mod tests {
    use pdf_signature::cms::Digest;
    use pdf_signature::revision::Brought;
    use pdf_signature::signature::{
        Authenticity, Family, Integrity, Signature, Signed, signatures,
    };
    use pdf_signature::verdict::Binding;
    use pdf_signature::verdict::binding::{Later, Transform};
    use pdf_syntax::Document;

    use super::{Finding, Outcome, Since, against_the_signature, against_what_came_after};

    /// A made file whose one signature covers all of it.
    const WHOLE: &[u8] = include_bytes!("../../pdf-signature/tests/fixtures/signed/self-made.pdf");

    fn whole() -> (Document, Signature) {
        let document = Document::open(WHOLE.to_vec()).expect("the file opens");
        let signature = signatures(&document).remove(0);
        (document, signature)
    }

    const DIGEST: Digest = Digest::Sha256;

    fn verified(over: Signed) -> Authenticity {
        Authenticity::Verified {
            digest: DIGEST,
            family: Family::Rsa,
            key_bits: 2048,
            over,
        }
    }

    /// The list goes from the gravest down, and every finding that makes a signature one not to rely on
    /// stands before every one that leaves it open.
    #[test]
    fn the_gravest_stands_first() {
        assert!(Finding::EVERY.is_sorted_by(|one, other| one < other));
        assert!(
            Finding::EVERY.is_sorted_by(|one, other| one.outcome() >= other.outcome()),
            "{:?}",
            Finding::EVERY
        );
        assert!(
            Finding::EVERY
                .iter()
                .all(|finding| finding.outcome() != Outcome::Confirmed)
        );
    }

    /// Nothing is found against a signature only where the digest is that of the bytes, it verifies under
    /// its key, and the range leaves nothing out (ISO 32000-2 §12.8.1); every other pair is told.
    #[test]
    fn each_thing_a_check_finds_is_told_apart() {
        let (document, signature) = whole();
        let binding = Binding::of_range(&signature, document.bytes());
        let of = |integrity, authenticity: &Authenticity| {
            against_the_signature(integrity, &binding, authenticity)
        };
        let good = verified(Signed::SignedAttributes);
        let fits = Integrity::Unchanged { digest: DIGEST };
        let altered = Integrity::Changed { digest: DIGEST };
        assert_eq!(of(fits, &good), []);
        assert_eq!(of(altered, &good), [Finding::Altered]);
        let not_its_key = Authenticity::NotUnderThatKey {
            digest: DIGEST,
            family: Family::Rsa,
            key_bits: 2048,
            over: Signed::SignedAttributes,
        };
        assert_eq!(of(fits, &not_its_key), [Finding::NotUnderTheKey]);
        // Both are told: neither hides the other.
        assert_eq!(
            of(altered, &not_its_key),
            [Finding::Altered, Finding::NotUnderTheKey]
        );
        // "If the hashes do not match, then the signature is considered invalid" (§12.8.3.4.5).
        let mismatch = Authenticity::SigningCertificateMismatch {
            version: pdf_signature::ess::Version::Two,
            digest: DIGEST,
        };
        assert_eq!(of(fits, &mismatch), [Finding::AnotherCertificate]);
        assert_eq!(
            of(fits, &Authenticity::NoSignerCertificate { certificates: 0 }),
            [Finding::NoCertificate]
        );
        assert_eq!(of(Integrity::UnknownDigest, &good), [Finding::UnknownKind]);
        // The key answers for the bytes only where the signature is over them.
        let by_key = Integrity::UnderTheSignersKey;
        assert_eq!(of(by_key, &verified(Signed::TheDocumentsBytes)), []);
        assert_eq!(of(by_key, &good), [Finding::SaysNotWhatWasSigned]);
    }

    /// A range that leaves something out is told even where the digest fits, which is when it matters.
    #[test]
    fn a_range_that_leaves_bytes_out_is_told_beside_a_digest_that_fits() {
        let (document, signature) = whole();
        let found = |range: Vec<(u64, u64)>| {
            let mut stated = signature.clone();
            stated.byte_range = range;
            against_the_signature(
                Integrity::Unchanged { digest: DIGEST },
                &Binding::of_range(&stated, document.bytes()),
                &verified(Signed::SignedAttributes),
            )
        };
        let length = document.bytes().len() as u64;
        let [(_, before), (behind, _)] = signature.byte_range[..] else {
            panic!("two pairs");
        };
        let rest = length - behind;
        assert_eq!(found(vec![(0, before), (behind, rest)]), []);
        assert_eq!(
            found(vec![(0, before), (behind, rest + 1)]),
            [Finding::CutOff]
        );
        assert_eq!(
            found(vec![(0, before), (behind, rest - 9)]),
            [Finding::StopsShort]
        );
        assert_eq!(
            found(vec![(0, 100), (103, before - 103), (behind, rest)]),
            [Finding::PartLeftOut]
        );
        assert_eq!(found(vec![(1, before)]), [Finding::NamesNoPart]);
    }

    /// What came after is no finding only where it was compared, and is nothing, signatures, or what the
    /// signer said may be changed (§12.8.2.2's Table 257).
    #[test]
    fn what_came_after_is_never_softer_than_the_comparison() {
        let after = |brought, later, allowed| against_what_came_after(brought, later, allowed);
        assert_eq!(
            after(Some(Brought::Nothing), None, false),
            (Since::Nothing, vec![])
        );
        assert_eq!(
            after(Some(Brought::FilledIn), None, true),
            (Since::WhatIsAllowed, vec![])
        );
        for (brought, allowed, finding) in [
            (Brought::FilledIn, false, Finding::FilledIn),
            (Brought::Marks, false, Finding::Marked),
            (Brought::Marks, true, Finding::Marked),
            (Brought::More, true, Finding::Changed),
        ] {
            assert_eq!(
                after(Some(brought), None, allowed),
                (Since::Found, vec![finding])
            );
        }
        assert_eq!(
            after(None, None, true),
            (Since::Found, vec![Finding::NotCompared])
        );
        let transform = Transform::DocMdp;
        for (later, finding) in [
            (
                Later::NotPermitted {
                    transform,
                    objects: 1,
                },
                Finding::ChangedAgainstTheRule,
            ),
            (
                Later::NotRanked {
                    transform,
                    objects: 1,
                },
                Finding::Changed,
            ),
            (Later::NotCompared { transform }, Finding::NotCompared),
            (Later::NotExamined, Finding::NotCompared),
        ] {
            assert_eq!(
                after(Some(Brought::Nothing), Some(later), true),
                (Since::Found, vec![finding])
            );
        }
    }
}
