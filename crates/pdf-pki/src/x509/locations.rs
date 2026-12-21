//! Where a certificate says its status and its issuer can be had: RFC 5280 section 4.2.1.13's
//! `cRLDistributionPoints` and section 4.2.2.1's `authorityInfoAccess` — and the scope a CRL
//! states for itself, section 5.2.5's `issuingDistributionPoint` and section 5.3.3's
//! `certificateIssuer`, which section 6.3.3 compares with the certificate's points.
//!
//! **Read only when asked**, from the encodings [`super::Extensions`] carries undecoded, so that a
//! certificate read for any other reason pays two slices for them and nothing more. Neither decides
//! anything about a path — section 4.2.2.1: "Conforming CAs MUST mark this extension as
//! non-critical", and section 4.2.1.13's extension "SHOULD be non-critical" — so a critical one
//! still lands in [`super::Extensions::unrecognised_critical`], as `extKeyUsage` does where nobody
//! stated a purpose.
//!
//! **A list of places, never a verdict**: what a server at one of them answers is verified under
//! its issuer's key like any material the document holds (`pdf_signature::revocation`), so a
//! location read wrongly costs a fetch that verifies nothing, never a status. Each list stops at
//! [`MAX_LOCATIONS`] for the same reason: the remainder are more places to ask, not a part of an
//! answer, and a certificate naming hundreds of them asks this program for nothing it owes.

use crate::der::{OBJECT_IDENTIFIER, Reader, SEQUENCE, Value, bit_string_departure};

use super::X509Error;

/// How many distribution points, and how many access descriptions, one certificate is read for.
pub const MAX_LOCATIONS: usize = 16;

/// `GeneralName`'s `uniformResourceIdentifier [6] IA5String`, implicitly tagged — RFC 5280
/// section 4.2.1.6.
const URI: u8 = 6;

/// One `DistributionPoint` of section 4.2.1.13, as far as a fetch and section 6.3.3 need it.
///
/// ```text
/// DistributionPoint ::= SEQUENCE {
///      distributionPoint       [0]     DistributionPointName OPTIONAL,
///      reasons                 [1]     ReasonFlags OPTIONAL,
///      cRLIssuer               [2]     GeneralNames OPTIONAL }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DistributionPoint<'a> {
    /// The `uniformResourceIdentifier`s of its `fullName`, in the order written: "each name
    /// describes a different mechanism to obtain the same CRL". Another `GeneralName` form, and a
    /// `nameRelativeToCRLIssuer`, names no URI and is not carried here.
    pub uris: Vec<&'a str>,
    /// `distributionPoint`, every form of it: what section 6.3.3 (b)(2)(i) compares with a CRL's
    /// issuing distribution point.
    pub name: Option<PointName<'a>>,
    /// `reasons`, where written — a CRL that covers only some reasons. Section 4.2.1.13: "If the
    /// `DistributionPoint` omits the reasons field, the CRL MUST include revocation information
    /// for all reasons."
    pub reasons: Option<ReasonFlags>,
    /// `cRLIssuer`, where written — a CRL signed by somebody other than the certificate's issuer:
    /// "If the certificate issuer is not the CRL issuer, then the `cRLIssuer` field MUST be present
    /// and contain the Name of the CRL issuer."
    pub crl_issuer: Option<Vec<GeneralName<'a>>>,
}

/// Section 4.2.1.13's `DistributionPointName`.
///
/// ```text
/// DistributionPointName ::= CHOICE {
///      fullName                [0]     GeneralNames,
///      nameRelativeToCRLIssuer [1]     RelativeDistinguishedName }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PointName<'a> {
    /// `fullName`, every name in the order written.
    Full(Vec<GeneralName<'a>>),
    /// `nameRelativeToCRLIssuer`'s contents — the attributes of one `RelativeDistinguishedName`.
    /// Section 4.2.1.13: "The fragment is appended to the X.500 distinguished name of the CRL
    /// issuer to obtain the distribution point name."
    RelativeToIssuer(&'a [u8]),
}

/// One `GeneralName` of section 4.2.1.6, as far as a name is compared with another.
///
/// Compared by encoding, which section 5.2.5 asks of the two places a distribution point is
/// named: "The identical encoding MUST be used in the distributionPoint fields of the certificate
/// and the CRL", and section 5.3.3 of a certificate issuer's name: "The encoding of the DN MUST be
/// identical to the encoding used in the certificate."
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneralName<'a> {
    /// `directoryName [4] Name`, as the `Name`'s contents — the slice
    /// [`super::Certificate::issuer`] carries for a certificate's issuer, so the two compare.
    Directory(&'a [u8]),
    /// Any other form, as its whole encoding.
    Other(&'a [u8]),
}

/// Section 4.2.1.13's `ReasonFlags`, one bit for each reason a list may be partitioned by.
///
/// ```text
/// ReasonFlags ::= BIT STRING {
///      unused                  (0),
///      keyCompromise           (1),
///      cACompromise            (2),
///      affiliationChanged      (3),
///      superseded              (4),
///      cessationOfOperation    (5),
///      certificateHold         (6),
///      privilegeWithdrawn      (7),
///      aACompromise            (8) }
/// ```
///
/// Bit `n` of the string is bit `n` here; bit 0 is unused and never counted toward
/// [`Self::ALL`], which is section 6.3.3's "special value all-reasons".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReasonFlags(u16);

impl ReasonFlags {
    /// Every reason, keyCompromise (1) to aACompromise (8).
    pub const ALL: Self = Self(0b1_1111_1110);
    /// No reason.
    pub const NONE: Self = Self(0);

    /// The reasons whose bit numbers `bits` sets, bit `n` being reason `n`; bits past
    /// aACompromise (8), and the unused bit 0, are dropped.
    #[must_use]
    pub const fn from_bits(bits: u16) -> Self {
        Self(bits & Self::ALL.0)
    }

    /// The reasons as bits, bit `n` being reason `n`.
    #[must_use]
    pub const fn bits(self) -> u16 {
        self.0
    }

    /// Every reason in either.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Every reason in both.
    #[must_use]
    pub const fn intersection(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    /// Whether reason `number` is set.
    #[must_use]
    pub const fn contains(self, number: u8) -> bool {
        number < 16 && self.0 & (1 << number) != 0
    }

    /// Whether every reason is set.
    #[must_use]
    pub const fn is_all(self) -> bool {
        self.0 & Self::ALL.0 == Self::ALL.0
    }

    /// A `BIT STRING`'s contents — the unused-bit count, then the octets, X.690 clause 8.6.2 —
    /// read as reasons. Bit 0 of the string is the first octet's most significant bit.
    fn read(contents: &[u8]) -> Result<Self, X509Error> {
        let (&unused, octets) = contents
            .split_first()
            .ok_or(X509Error::MalformedLocations)?;
        if unused > 7 || (octets.is_empty() && unused != 0) {
            return Err(X509Error::MalformedLocations);
        }
        // X.690 clause 11.2.1: "Each unused bit in the final octet of the encoding of a bit string
        // value shall be set to zero." Read whole, a set padding bit would count as a reason.
        if let Some(departure) = bit_string_departure(contents) {
            return Err(X509Error::NotDistinguished(departure));
        }
        // The first two octets hold bits 0 to 15, most significant first; reversing the word puts
        // bit `n` of the string at bit `n` of the number. Bits past 15 name no reason.
        let first = octets.first().copied().unwrap_or(0);
        let second = octets.get(1).copied().unwrap_or(0);
        Ok(Self::from_bits(
            u16::from_be_bytes([first, second]).reverse_bits(),
        ))
    }
}

/// Section 5.2.5's `IssuingDistributionPoint` CRL extension: the scope a CRL states for itself.
///
/// ```text
/// IssuingDistributionPoint ::= SEQUENCE {
///      distributionPoint          [0] DistributionPointName OPTIONAL,
///      onlyContainsUserCerts      [1] BOOLEAN DEFAULT FALSE,
///      onlyContainsCACerts        [2] BOOLEAN DEFAULT FALSE,
///      onlySomeReasons            [3] ReasonFlags OPTIONAL,
///      indirectCRL                [4] BOOLEAN DEFAULT FALSE,
///      onlyContainsAttributeCerts [5] BOOLEAN DEFAULT FALSE }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IssuingDistributionPoint<'a> {
    /// `distributionPoint`: "If the distributionPoint field is present, then it MUST include at
    /// least one of names from the corresponding distributionPoint field of the
    /// cRLDistributionPoints extension of every certificate that is within the scope of this CRL."
    pub name: Option<PointName<'a>>,
    /// Which one of `onlyContainsUserCerts`, `onlyContainsCACerts` and
    /// `onlyContainsAttributeCerts` is asserted, where one is: "at most one of
    /// onlyContainsUserCerts, onlyContainsCACerts, and onlyContainsAttributeCerts may be set to
    /// TRUE".
    pub only: Option<OnlyContains>,
    /// `onlySomeReasons`: "The reason codes associated with a distribution point MUST be
    /// specified in onlySomeReasons. If onlySomeReasons does not appear, the distribution point
    /// MUST contain revocations for all reason codes."
    pub only_some_reasons: Option<ReasonFlags>,
    /// `indirectCRL`: the list's scope "includes certificates issued by one or more authorities
    /// other than the CRL issuer", each entry's authority named by section 5.3.3's
    /// `certificateIssuer`.
    pub indirect: bool,
}

/// The one kind of certificate an issuing distribution point confines its list to (section 5.2.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnlyContains {
    /// `onlyContainsUserCerts`: end-entity public-key certificates.
    UserCertificates,
    /// `onlyContainsCACerts`: certification authorities' certificates.
    AuthorityCertificates,
    /// `onlyContainsAttributeCerts`: attribute certificates, which "Conforming CRLs issuers MUST"
    /// never assert.
    AttributeCertificates,
}

/// Which service an `AccessDescription` of section 4.2.2.1 locates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessMethod {
    /// `id-ad-ocsp`: the issuer's RFC 6960 responder.
    Ocsp,
    /// `id-ad-caIssuers`: "certificates that were issued to the CA that issued the certificate
    /// containing this extension".
    CaIssuers,
    /// An access method this profile does not define.
    Other,
}

/// One `AccessDescription` of section 4.2.2.1.
///
/// ```text
/// AccessDescription  ::=  SEQUENCE {
///         accessMethod          OBJECT IDENTIFIER,
///         accessLocation        GeneralName  }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccessDescription<'a> {
    /// What the location offers.
    pub method: AccessMethod,
    /// The location where it is a `uniformResourceIdentifier`; `None` for any other
    /// `GeneralName` form, of which section 4.2.2.1 says "\[t]he semantics of other id-ad-caIssuers
    /// accessLocation name forms are not defined" and which no fetch can use.
    pub uri: Option<&'a str>,
}

/// Section 4.2.1.13's `CRLDistributionPoints`, from the encoding [`super::Extensions::crl_distribution_points`]
/// carries, at most [`MAX_LOCATIONS`] of them.
///
/// # Errors
///
/// [`X509Error::MalformedLocations`] where the value is not a `SEQUENCE OF DistributionPoint`, and
/// [`X509Error::Encoding`] where it is not DER at all.
pub fn distribution_points(encoded: &[u8]) -> Result<Vec<DistributionPoint<'_>>, X509Error> {
    let list = outer_sequence(encoded)?;
    let mut entries = list.children()?;
    let mut points = Vec::new();
    while let Some(entry) = entries.next_value()? {
        if points.len() == MAX_LOCATIONS {
            break;
        }
        if entry.identifier != SEQUENCE {
            return Err(X509Error::MalformedLocations);
        }
        let mut point = DistributionPoint::default();
        let mut fields = entry.children()?;
        while let Some(field) = fields.next_value()? {
            if field.is_context(0) {
                let name = point_name(&field)?;
                if let PointName::Full(_) = name {
                    // Read a second time for the URIs alone, which keeps a URI that is not
                    // ASCII out of `uris` without making the name it sits in unreadable.
                    let mut names = field.children()?;
                    if let Some(full) = names.next_value()? {
                        point.uris = uris(&full)?;
                    }
                }
                point.name = Some(name);
            } else if field.is_context(1) {
                point.reasons = Some(ReasonFlags::read(field.contents)?);
            } else if field.is_context(2) {
                point.crl_issuer = Some(names(&field)?);
            } else {
                return Err(X509Error::MalformedLocations);
            }
        }
        points.push(point);
    }
    Ok(points)
}

/// Section 5.2.5's `IssuingDistributionPoint`, from the `extnValue` octets a CRL carries it in.
///
/// # Errors
///
/// [`X509Error::MalformedLocations`] where the value is not the extension's `SEQUENCE`, and
/// [`X509Error::Encoding`] where it is not DER at all.
pub fn issuing_distribution_point(
    encoded: &[u8],
) -> Result<IssuingDistributionPoint<'_>, X509Error> {
    let scope = outer_sequence(encoded)?;
    let mut fields = scope.children()?;
    let mut read = IssuingDistributionPoint::default();
    while let Some(field) = fields.next_value()? {
        let flag = || -> Result<bool, X509Error> {
            match field.contents {
                [octet] if !field.is_constructed() => Ok(*octet != 0),
                _ => Err(X509Error::MalformedLocations),
            }
        };
        let only = if field.is_context(0) {
            read.name = Some(point_name(&field)?);
            None
        } else if field.is_context(1) {
            flag()?.then_some(OnlyContains::UserCertificates)
        } else if field.is_context(2) {
            flag()?.then_some(OnlyContains::AuthorityCertificates)
        } else if field.is_context(3) {
            read.only_some_reasons = Some(ReasonFlags::read(field.contents)?);
            None
        } else if field.is_context(4) {
            read.indirect = flag()?;
            None
        } else if field.is_context(5) {
            flag()?.then_some(OnlyContains::AttributeCertificates)
        } else {
            return Err(X509Error::MalformedLocations);
        };
        if let Some(only) = only {
            // A second kind asserted is the combination the clause forbids, and which of the two
            // confines the list cannot be told.
            if read.only.replace(only).is_some() {
                return Err(X509Error::MalformedLocations);
            }
        }
    }
    Ok(read)
}

/// A `GeneralNames` from the `extnValue` octets an extension carries it in — section 5.3.3's
/// `certificateIssuer` CRL entry extension.
///
/// # Errors
///
/// [`X509Error::MalformedLocations`] where the value is not a `SEQUENCE OF GeneralName`, or names
/// more than [`MAX_LOCATIONS`]: a list cut short could leave out the one name an entry is
/// attributed by, and an entry attributed to nobody would read as a certificate not listed.
pub fn general_names(encoded: &[u8]) -> Result<Vec<GeneralName<'_>>, X509Error> {
    names(&outer_sequence(encoded)?)
}

/// The `[0]` of a `DistributionPoint` or an `IssuingDistributionPoint`.
///
/// `DistributionPointName` is a CHOICE, so its `[0]` is explicit: inside it sits `fullName [0]
/// GeneralNames` or `nameRelativeToCRLIssuer [1] RelativeDistinguishedName`, each implicitly
/// tagged.
fn point_name<'a>(field: &Value<'a>) -> Result<PointName<'a>, X509Error> {
    let mut inside = field.children()?;
    let chosen = inside.next_value()?.ok_or(X509Error::MalformedLocations)?;
    if inside.next_value()?.is_some() || !chosen.is_constructed() {
        return Err(X509Error::MalformedLocations);
    }
    if chosen.is_context(0) {
        Ok(PointName::Full(names(&chosen)?))
    } else if chosen.is_context(1) {
        Ok(PointName::RelativeToIssuer(chosen.contents))
    } else {
        Err(X509Error::MalformedLocations)
    }
}

/// Every `GeneralName` of a `GeneralNames`, refused past [`MAX_LOCATIONS`] and where there is
/// none (`SIZE (1..MAX)`).
fn names<'a>(list: &Value<'a>) -> Result<Vec<GeneralName<'a>>, X509Error> {
    /// `directoryName [4] Name`, explicitly tagged because `Name` is a CHOICE.
    const DIRECTORY: u8 = 4;
    let mut reader = list.children()?;
    let mut found = Vec::new();
    while let Some(name) = reader.next_value()? {
        if found.len() == MAX_LOCATIONS {
            return Err(X509Error::MalformedLocations);
        }
        if name.is_context(DIRECTORY) {
            let mut inside = name.children()?;
            let directory = inside
                .next_value()?
                .filter(|directory| directory.identifier == SEQUENCE)
                .ok_or(X509Error::MalformedLocations)?;
            if inside.next_value()?.is_some() {
                return Err(X509Error::MalformedLocations);
            }
            found.push(GeneralName::Directory(directory.contents));
        } else {
            found.push(GeneralName::Other(name.encoding()));
        }
    }
    if found.is_empty() {
        return Err(X509Error::MalformedLocations);
    }
    Ok(found)
}

/// Section 4.2.2.1's `AuthorityInfoAccessSyntax`, from the encoding
/// [`super::Extensions::authority_info_access`] carries, at most [`MAX_LOCATIONS`] of them.
///
/// # Errors
///
/// [`X509Error::MalformedLocations`] where the value is not a `SEQUENCE OF AccessDescription`, and
/// [`X509Error::Encoding`] where it is not DER at all.
pub fn access_descriptions(encoded: &[u8]) -> Result<Vec<AccessDescription<'_>>, X509Error> {
    let list = outer_sequence(encoded)?;
    let mut entries = list.children()?;
    let mut descriptions = Vec::new();
    while let Some(entry) = entries.next_value()? {
        if descriptions.len() == MAX_LOCATIONS {
            break;
        }
        if entry.identifier != SEQUENCE {
            return Err(X509Error::MalformedLocations);
        }
        let mut parts = entry.children()?;
        let method = parts
            .next_value()?
            .filter(|value| value.identifier == OBJECT_IDENTIFIER)
            .ok_or(X509Error::MalformedLocations)?;
        let location = parts.next_value()?.ok_or(X509Error::MalformedLocations)?;
        let method = if method.contents == const_oid::db::rfc5280::ID_AD_OCSP.as_bytes() {
            AccessMethod::Ocsp
        } else if method.contents == const_oid::db::rfc5280::ID_AD_CA_ISSUERS.as_bytes() {
            AccessMethod::CaIssuers
        } else {
            AccessMethod::Other
        };
        descriptions.push(AccessDescription {
            method,
            uri: uri(&location),
        });
    }
    Ok(descriptions)
}

/// The one `SEQUENCE` an extension's value is, with nothing after it.
fn outer_sequence(encoded: &[u8]) -> Result<Value<'_>, X509Error> {
    let mut reader = Reader::new(encoded)?;
    let list = reader
        .next_value()?
        .filter(|value| value.identifier == SEQUENCE)
        .ok_or(X509Error::MalformedLocations)?;
    if reader.next_value()?.is_some() {
        return Err(X509Error::MalformedLocations);
    }
    Ok(list)
}

/// The URIs among a `GeneralNames`, at most [`MAX_LOCATIONS`].
fn uris<'a>(names: &Value<'a>) -> Result<Vec<&'a str>, X509Error> {
    let mut reader = names.children()?;
    let mut found = Vec::new();
    while let Some(name) = reader.next_value()? {
        if found.len() == MAX_LOCATIONS {
            break;
        }
        found.extend(uri(&name));
    }
    Ok(found)
}

/// A `GeneralName`'s `uniformResourceIdentifier`, where it is one and is the `IA5String` (ASCII)
/// section 4.2.1.6 types it as.
fn uri<'a>(name: &Value<'a>) -> Option<&'a str> {
    if !name.is_context(URI) || name.is_constructed() {
        return None;
    }
    std::str::from_utf8(name.contents)
        .ok()
        .filter(|text| text.is_ascii())
}

#[cfg(test)]
mod tests;
