//! What a signature the conversion removed stated of itself stands in the archive (ADR 11653).
//!
//! The expected values are the certificates' own, as `openssl x509 -noout -subject -issuer -serial` prints
//! them from `pdf-signature`'s fixtures `signer-cert.der` and `tsa-cert.der`.

use super::annotation_flags::shipped;
use super::*;

/// A document with one signature, and a document timestamp (ISO 32000-2 §12.8.5) over it.
const SIGNED_AND_TIMESTAMPED: &[u8] =
    include_bytes!("../../../pdf-signature/tests/fixtures/docmdp_dts/dts-only.pdf");

/// The whole text of `bytes`, its white space taken out.
fn text_of(bytes: &[u8]) -> String {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    pdf_model::Pages::new(&document)
        .every()
        .into_iter()
        .flatten()
        .map(|page| pdf_model::interpret(&document, &page).text)
        .collect::<String>()
        .split_whitespace()
        .collect()
}

/// Converts `source` under the profile that states every loss, and finds each of `facts` in the report, in
/// the file's history and on the page of losses.
fn stands_in_the_archive(source: &[u8], target: Target, facts: &[&str]) {
    let plan = shipped("state-every-loss", target);
    let sinks = MemorySinks::new();
    let report = pdf_archive_convert::convert(
        &plan,
        &[&Source::new(source.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("it answers");
    let output = written(&report, sinks.into_outputs().pop().map(|(_, bytes)| bytes));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    for_verapdf(
        &format!(
            "signature-stated-{}.pdf",
            if target.part() == pdf_archive::Part::Four {
                "4"
            } else {
                "2b"
            }
        ),
        &output,
    );
    let page = text_of(&output);
    let history = String::from_utf8_lossy(&output).into_owned();
    let said = report.conversion.render();
    for fact in facts {
        assert!(said.contains(fact), "the report: {said}");
        assert!(history.contains(fact), "the history: {fact}");
        let fact: String = fact.split_whitespace().collect();
        assert!(page.contains(&fact), "the page: {page}");
    }
    assert!(
        page.contains("Signer'scertificatestates,notverifiedhere:"),
        "{page}"
    );
    assert!(
        page.contains("Embeddedtimestampstates,notverifiedhere:2026-"),
        "{page}"
    );
}

#[test]
fn who_signed_who_issued_the_certificate_and_which_time_a_timestamp_states_stand_in_the_archive() {
    stands_in_the_archive(
        SIGNED_AND_TIMESTAMPED,
        Target::Four(Flavour::Plain),
        &[
            "CN=Quorra DocMDP Fixture Signer, O=Quorra Test Only, issued by CN=Quorra DocMDP Fixture \
             Signer, O=Quorra Test Only, serial number 2FB06D9FA3C2179346E769F2C81A8D8EA6050225",
            "CN=Quorra RFC3161 Test TSA, O=Quorra Test Only",
            "2279499C1F5F5FDEFB896806764CE64F4BA09970",
        ],
    );
}

#[test]
fn the_day_of_the_signers_clock_and_the_authority_stand_in_a_part_two_archive() {
    // `openssl pkcs7 -print_certs` and `openssl cms -cmsout -print` say so of the value in
    // `13-time-stamped.pdf`: `signingTime` is 261228085205Z.
    stands_in_the_archive(
        include_bytes!("../../../pdf-signature/tests/fixtures/signed/13-time-stamped.pdf"),
        Target::Two(Level::B),
        &[
            "C=XX, O=Example Test Company, CN=Signer One, issued by C=XX, O=Example Test Company, \
             CN=Example Test Root CA, serial number 3FF8695BDA4C81FA8E1BD797CEB4D8CEB6F9A2EA",
            "2026-12-28T08:52:05Z",
        ],
    );
}
