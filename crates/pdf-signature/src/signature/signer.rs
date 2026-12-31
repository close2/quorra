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
use crate::trust::names;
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
        names::called(certificate.subject)
    }
}

/// The signed `signing-time` attribute of `cms`, where it reads.
pub(crate) fn signing_time(cms: &SignedData<'_>) -> Option<Instant> {
    cms.attribute(cms::ID_SIGNING_TIME)
        .filter(|attribute| attribute.signed)
        .and_then(|attribute| attribute.first.as_ref())
        .and_then(x509::read_time)
}
