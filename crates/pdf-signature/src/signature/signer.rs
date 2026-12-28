//! Who signed and when, taken from the signature before the dictionary beside it.
//!
//! The dictionary's own entries are what whoever made the file typed, and the standard ranks them
//! behind the signature. Of `/Name`, ISO 32000-2 §12.8.1, Table 255:
//!
//! > This value should be used only when it is not possible to extract the name from the signature.
//!
//! and of `/M`, §12.8.1, Table 255:
//!
//! > This value should be used only when the time of signing is not available in the signature.
//!
//! A name shown from `/Name` over a certificate that names somebody else would let anybody with a
//! certificate of a trusted authority sign under a name of their choice.

use super::Signature;
use crate::cms::{self, SignedData};
use crate::trust::names::{self, NamedAttribute};
use crate::x509::{self, Instant};

/// Where a shown name comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignerName {
    /// The signer's certificate states it.
    Certificate(String),
    /// No certificate yields a name, and the dictionary's `/Name` is what is left.
    Dictionary(String),
}

impl SignerName {
    /// The name itself.
    #[must_use]
    pub fn text(&self) -> &str {
        match self {
            Self::Certificate(name) | Self::Dictionary(name) => name,
        }
    }
}

impl Signature {
    /// The name to show for who signed: the certificate's, and `/Name` only where no certificate
    /// yields one (Table 255). `None` where neither states a name, and for a time stamp, whose
    /// `/Name` "should be ignored by a PDF processor".
    #[must_use]
    pub fn signer_name(&self) -> Option<SignerName> {
        if self.is_a_time_stamp() {
            return None;
        }
        self.certified_name()
            .map(SignerName::Certificate)
            .or_else(|| self.stated_name().map(SignerName::Dictionary))
    }

    /// `/Name` where it states anything.
    #[must_use]
    pub fn stated_name(&self) -> Option<String> {
        self.name
            .as_deref()
            .filter(|name| !name.trim().is_empty())
            .map(str::to_owned)
    }

    /// The instant the signature's own `signing-time` attribute states (RFC 5652 section 11.3),
    /// which Table 255 ranks before `/M`. The signer's own clock, and a claim.
    #[must_use]
    pub fn signing_time(&self) -> Option<Instant> {
        signing_time(&self.signed_data().ok()?)
    }

    /// Whether this is an authority's time stamp over the document and no person's signature
    /// (§12.8.5): Table 255 lets either entry say so.
    #[must_use]
    pub fn is_a_time_stamp(&self) -> bool {
        self.timestamp || self.sub_filter.as_deref() == Some("ETSI.RFC3161")
    }

    /// The name the signer's certificate gives its subject.
    fn certified_name(&self) -> Option<String> {
        let encoded = self.signer_certificate()?;
        let certificate = x509::parse(&encoded).ok()?;
        name_in(&names::attributes_of(certificate.subject).ok()?)
    }
}

/// The signed `signing-time` attribute of `cms`, where it reads.
pub(crate) fn signing_time(cms: &SignedData<'_>) -> Option<Instant> {
    cms.attribute(cms::ID_SIGNING_TIME)
        .filter(|attribute| attribute.signed)
        .and_then(|attribute| attribute.first.as_ref())
        .and_then(x509::read_time)
}

/// The one name a person would be called by, out of a subject's attributes (X.520): its common
/// name; else the pseudonym, or the given name and surname, a certificate may state in its place
/// (RFC 3739 section 3.1.2); else the organisation. A choice, since no clause ranks them.
fn name_in(subject: &[NamedAttribute]) -> Option<String> {
    let stated = |kind: &str| {
        subject
            .iter()
            .filter(|attribute| attribute.kind == kind)
            .filter_map(|attribute| attribute.text.as_deref())
            .find(|text| !text.trim().is_empty())
    };
    let given = || match (stated("2.5.4.42"), stated("2.5.4.4")) {
        (Some(given), Some(surname)) => Some(format!("{given} {surname}")),
        (one, other) => one.or(other).map(str::to_owned),
    };
    stated("2.5.4.3")
        .or_else(|| stated("2.5.4.65"))
        .map(str::to_owned)
        .or_else(given)
        .or_else(|| stated("2.5.4.10").map(str::to_owned))
}

#[cfg(test)]
mod tests {
    use super::{NamedAttribute, name_in};

    fn subject(attributes: &[(&str, &str)]) -> Vec<NamedAttribute> {
        attributes
            .iter()
            .map(|(kind, text)| NamedAttribute {
                kind: (*kind).to_owned(),
                text: Some((*text).to_owned()),
            })
            .collect()
    }

    /// Which attribute is taken for the name, and that an empty one is none.
    #[test]
    fn a_subject_is_called_by_its_common_name_or_what_stands_in_its_place() {
        let named = |attributes: &[(&str, &str)]| name_in(&subject(attributes));
        assert_eq!(
            named(&[("2.5.4.10", "Example Ltd"), ("2.5.4.3", "Anna Berg")]).as_deref(),
            Some("Anna Berg")
        );
        assert_eq!(
            named(&[("2.5.4.3", " "), ("2.5.4.65", "F4")]).as_deref(),
            Some("F4")
        );
        assert_eq!(
            named(&[("2.5.4.4", "Berg"), ("2.5.4.42", "Anna")]).as_deref(),
            Some("Anna Berg")
        );
        assert_eq!(named(&[("2.5.4.4", "Berg")]).as_deref(), Some("Berg"));
        assert_eq!(
            named(&[("2.5.4.10", "Example Ltd")]).as_deref(),
            Some("Example Ltd")
        );
        assert_eq!(named(&[("2.5.4.6", "AT")]), None);
    }
}
