//! The word *valid* binds what was signed and what was permitted after it (review 2319 G01 and
//! G02, ADR 3937), read through the public report over a genuinely signed fixture.
//!
//! The fixture is `pades_audit/pades-valid.pdf`: one `ETSI.CAdES.detached` approval signature made
//! offline under a test certificate, with that certificate supplied as the anchor. Each test
//! appends an incremental update (§7.5.6) after the signed bytes, which leaves the digest and the
//! key untouched, so whatever the report withholds it withholds for what the update did.
#![expect(clippy::expect_used, reason = "exact PDF fixture invariants")]

use viewer_core::{Command, DocumentId, Event, Viewer};

const DOCUMENT: DocumentId = DocumentId(1);
const PADES_VALID: &[u8] = include_bytes!("fixtures/pades_audit/pades-valid.pdf");
const PADES_ANCHOR: &[u8] = include_bytes!("fixtures/pades_audit/pades-test-cert.der");
/// The fixture's own `startxref`, which an update's trailer names as `/Prev`.
const PREVIOUS_XREF: usize = 16_944;

/// A `/P 1` certification signature with `/Perms` naming it, signed offline under
/// `signer-cert.der` (the `docmdp_dts` fixture `pdf-signature`'s own tests read).
const CERTIFIED: &[u8] =
    include_bytes!("../../pdf-signature/tests/fixtures/docmdp_dts/base-signed.pdf");
const CERTIFIED_ANCHOR: &[u8] =
    include_bytes!("../../pdf-signature/tests/fixtures/docmdp_dts/signer-cert.der");
/// The same file with a document time stamp added by an update, and its authority's certificate.
const STAMPED: &[u8] = include_bytes!("../../pdf-signature/tests/fixtures/docmdp_dts/dts-only.pdf");
const STAMP_ANCHOR: &[u8] =
    include_bytes!("../../pdf-signature/tests/fixtures/docmdp_dts/tsa-cert.der");
/// [`CERTIFIED`]'s own `startxref`.
const CERTIFIED_XREF: usize = 17_103;

/// The report's document-level sentences for `bytes`, under the fixture's anchor.
fn report(bytes: &[u8]) -> String {
    report_under(bytes, PADES_ANCHOR)
}

/// The report's document-level sentences for `bytes`, under `anchor`.
fn report_under(bytes: &[u8], anchor: &[u8]) -> String {
    report_under_each(bytes, &[anchor])
}

/// The report's document-level sentences for `bytes`, under every one of `anchors`.
fn report_under_each(bytes: &[u8], anchors: &[&[u8]]) -> String {
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.to_vec().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer
        .handle(Command::Trust(viewer_core::TrustPolicy {
            anchors: pdf_signature::trust::Supply::of(
                anchors
                    .iter()
                    .map(|anchor| ("the-fixture-anchor.der".to_owned(), anchor.to_vec()))
                    .collect(),
                "the PAdES test fixture".to_owned(),
                pdf_signature::x509::Instant::from_unix_seconds(1_800_000_000),
            ),
            acceptance: pdf_signature::verdict::Acceptance::UnknownRevocationAccepted,
            lists: pdf_signature::trusted_list::Lists::none(),
            // The clock is past 2026, when ETSI TS 119 312 Table 6 phases the fixture's 2048-bit
            // modulus out, and what these tests are about is the binding, not the suite
            // (`signature_suites.rs` is about the suite, ADR 4011).
            suites: pdf_signature::verdict::SuiteConstraint::PhasedOutAccepted,
        }))
        .for_each(drop);
    viewer
        .handle(Command::Report)
        .filter_map(|event| match event {
            Event::Reported {
                page: None, notes, ..
            } => Some(notes),
            _ => None,
        })
        .flatten()
        .collect::<Vec<_>>()
        .join("\n")
}

/// The fixture with one incremental update appended: `objects` written after the signed bytes,
/// a cross-reference section naming each, and a trailer pointing back at the fixture's.
fn updated(objects: &[(u32, Vec<u8>)]) -> Vec<u8> {
    updated_over(PADES_VALID, PREVIOUS_XREF, objects)
}

/// `base` with one incremental update appended, its trailer naming `previous` as `/Prev`.
fn updated_over(base: &[u8], previous: usize, objects: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut bytes = base.to_vec();
    let mut offsets = Vec::new();
    for (number, body) in objects {
        offsets.push((*number, bytes.len()));
        bytes.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        bytes.extend_from_slice(body);
        bytes.extend_from_slice(b"\nendobj\n");
    }
    let xref = bytes.len();
    bytes.extend_from_slice(b"xref\n");
    for (number, offset) in &offsets {
        bytes.extend_from_slice(format!("{number} 1\n{offset:010} 00000 n \n").as_bytes());
    }
    let size = objects
        .iter()
        .map(|(number, _)| number.saturating_add(1))
        .max()
        .unwrap_or(6)
        .max(6);
    bytes.extend_from_slice(
        format!(
            "trailer\n<< /Size {size} /Root 1 0 R /Prev {previous} >>\nstartxref\n{xref}\n%%EOF\n"
        )
        .as_bytes(),
    );
    bytes
}

/// The fixture's signature dictionary, object 4, restated with `entries` added after `/Type /Sig`.
fn signature_with(entries: &str) -> Vec<u8> {
    let start = PADES_VALID
        .windows(8)
        .position(|window| window == b"4 0 obj\n")
        .expect("the fixture's signature dictionary")
        .saturating_add(8);
    let end = start.saturating_add(
        PADES_VALID[start..]
            .windows(7)
            .position(|window| window == b"\nendobj")
            .expect("its end"),
    );
    let body = String::from_utf8(PADES_VALID[start..end].to_vec()).expect("ASCII");
    body.replacen("/Type /Sig", &format!("/Type /Sig {entries}"), 1)
        .into_bytes()
}

/// **A certification signature whose `/P 1` a later update breaks is not called valid** (§12.8.2.2.2's
/// Table 257: "No changes to the document shall be permitted; any change to the document shall
/// invalidate the signature"). The update makes the signature the document's certification
/// signature and gives page 1 a content stream; the report names §12.8.2.2 as what stopped the
/// word, and no longer says the signature is valid two sentences before saying the standard makes
/// it invalid.
#[test]
fn a_change_a_certification_does_not_permit_withholds_the_word() {
    let bytes = updated(&[
        (
            1,
            b"<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
              /AcroForm << /Fields [5 0 R] /SigFlags 3 >> >>"
                .to_vec(),
        ),
        (
            3,
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> \
              /Annots [5 0 R] /Contents 6 0 R >>"
                .to_vec(),
        ),
        (
            4,
            signature_with(
                "/Reference [<< /Type /SigRef /TransformMethod /DocMDP \
                 /TransformParams << /Type /TransformParams /P 1 /V /1.2 >> >>]",
            ),
        ),
        (6, b"<< /Length 9 >>\nstream\n0 0 10 10\nendstream".to_vec()),
    ]);
    let notes = report(&bytes);
    assert!(
        notes.contains("so none of those bytes changed after signing"),
        "{notes}"
    );
    assert!(!notes.contains("that signature is valid"), "{notes}");
    assert!(!notes.contains("is locally valid"), "{notes}");
    assert!(
        notes.contains("that signature is not called valid here")
            && notes.contains("§12.8.2.2's Table 257 does not permit"),
        "{notes}"
    );
}

/// The control: an approval signature with an update appended after it, and no transform to rank
/// the update against, is still the word. §12.8.1's NOTE 1 makes such an update the ordinary
/// mechanism, and nothing here states a restriction on it.
#[test]
fn an_update_after_an_approval_signature_with_no_transform_leaves_the_word() {
    let bytes = updated(&[(6, b"<< /Type /Metadata /Note (an update) >>".to_vec())]);
    let notes = report(&bytes);
    assert!(notes.contains("signature is locally valid"), "{notes}");
}

/// **A field a `FieldMDP` transform locks, changed after signing, withholds the word and is named**
/// (§12.8.2.4: "any modifications to specific form fields shall invalidate that recipient's
/// signature", review 2319 G02). The fixture's one field is its signature field, so the update
/// gives the signature a transform locking that field and gives the field a tooltip; the control
/// locks a field the update does not touch.
#[test]
fn a_locked_field_changed_after_signing_withholds_the_word_and_is_named() {
    let locking = |field: &str| {
        updated(&[
            (
                4,
                signature_with(&format!(
                    "/Reference [<< /Type /SigRef /TransformMethod /FieldMDP /Data 5 0 R \
                     /TransformParams << /Type /TransformParams /Action /Include \
                     /Fields [({field})] /V /1.2 >> >>]"
                )),
            ),
            (
                5,
                b"<< /FT /Sig /T (PadesFixture) /TU (a tooltip) /V 4 0 R /Subtype /Widget \
                  /Rect [20 20 180 60] /P 3 0 R >>"
                    .to_vec(),
            ),
        ])
    };
    let notes = report(&locking("PadesFixture"));
    assert!(
        notes.contains("FieldMDP transform locks (PadesFixture)"),
        "{notes}"
    );
    assert!(
        notes.contains("that signature is not called valid here"),
        "{notes}"
    );
    assert!(!notes.contains("is locally valid"), "{notes}");
    let notes = report(&locking("Other"));
    assert!(!notes.contains("FieldMDP transform locks ("), "{notes}");
}

/// **A signed field whose `/Lock` states Table 236's `/P 1` withholds the word from a change after
/// it** (§12.7.5.5: "1 No changes to the document are permitted; any change to the document shall
/// invalidate the signature", review 2387 Y30). The update gives the fixture's signature field a
/// lock dictionary and page 1 a content stream; the control states the same lock without `/P`,
/// whose "absence … shall result in no effect on signature validation rules", and is still the
/// word.
#[test]
fn a_change_a_signed_fields_lock_does_not_permit_withholds_the_word() {
    let locked = |lock: &str| {
        let [page, content] = a_page_drawn_on();
        updated(&[
            page,
            (
                5,
                b"<< /FT /Sig /T (PadesFixture) /V 4 0 R /Subtype /Widget \
                  /Rect [20 20 180 60] /P 3 0 R /Lock 7 0 R >>"
                    .to_vec(),
            ),
            content,
            (7, lock.as_bytes().to_vec()),
        ])
    };
    let notes = report(&locked("<< /Type /SigFieldLock /Action /All /P 1 >>"));
    assert!(!notes.contains("is locally valid"), "{notes}");
    assert!(
        notes.contains("that signature is not called valid here")
            && notes.contains("§12.7.5.5's Table 236 does not permit"),
        "{notes}"
    );
    let notes = report(&locked("<< /Type /SigFieldLock /Action /All >>"));
    assert!(notes.contains("signature is locally valid"), "{notes}");
}

/// The certified fixture's page 1 given a content stream, which Table 257's `/P 1` does not permit.
fn a_page_drawn_on() -> [(u32, Vec<u8>); 2] {
    [
        (
            3,
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> \
              /Annots [5 0 R] /Contents 6 0 R >>"
                .to_vec(),
        ),
        (6, b"<< /Length 9 >>\nstream\n0 0 10 10\nendstream".to_vec()),
    ]
}

/// The control under every test below: the certified fixture as it was signed is the word, so
/// what they withhold they withhold for the update.
#[test]
fn a_certification_nothing_was_appended_to_is_the_word() {
    let notes = report_under(CERTIFIED, CERTIFIED_ANCHOR);
    assert!(notes.contains("signature is locally valid"), "{notes}");
}

/// **A certification is what the signed revision states** (§12.8.2.2.2: the signed range "is known
/// to correspond to the state of the document at the time of signing", and the changes are ranked
/// against "the transform parameters" that state carries; review 2387 Y02). The update writes a
/// catalog without `/Perms` and draws on the page; the `/P 1` the signed revision states still
/// ranks the change, and the report says the later revision dropped it.
#[test]
fn an_update_that_drops_perms_does_not_lift_the_certification() {
    let mut objects = vec![(
        1,
        b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /SigFlags 3 >> >>".to_vec(),
    )];
    objects.extend(a_page_drawn_on());
    let notes = report_under(
        &updated_over(CERTIFIED, CERTIFIED_XREF, &objects),
        CERTIFIED_ANCHOR,
    );
    assert!(!notes.contains("is locally valid"), "{notes}");
    assert!(!notes.contains("that signature is valid"), "{notes}");
    assert!(
        notes.contains("§12.8.2.2's Table 257 does not permit"),
        "{notes}"
    );
    assert!(
        notes.contains("a later revision no longer names it in the permissions dictionary"),
        "{notes}"
    );
}

/// The same with `/Perms` kept: the restriction was always read where the current catalog still
/// states it, and still is.
#[test]
fn an_update_that_keeps_perms_is_ranked_as_before() {
    let notes = report_under(
        &updated_over(CERTIFIED, CERTIFIED_XREF, &a_page_drawn_on()),
        CERTIFIED_ANCHOR,
    );
    assert!(!notes.contains("is locally valid"), "{notes}");
    assert!(
        notes.contains("§12.8.2.2's Table 257 does not permit"),
        "{notes}"
    );
    assert!(!notes.contains("a later revision"), "{notes}");
}

/// **A looser `/P` restated after signing does not loosen the certification** (review 2387 Y02).
/// The update rewrites the signature dictionary with `/P 3` and adds a text annotation, which
/// Table 257's 3 permits and its 1 does not; the signed revision's 1 is what ranks it.
#[test]
fn a_looser_level_restated_after_signing_does_not_loosen_it() {
    let start = CERTIFIED
        .windows(8)
        .position(|window| window == b"4 0 obj\n")
        .expect("the fixture's signature dictionary")
        .saturating_add(8);
    let end = start.saturating_add(
        CERTIFIED[start..]
            .windows(7)
            .position(|window| window == b"\nendobj")
            .expect("its end"),
    );
    let looser = String::from_utf8(CERTIFIED[start..end].to_vec())
        .expect("ASCII")
        .replacen("/P 1 /V", "/P 3 /V", 1);
    let bytes = updated_over(
        CERTIFIED,
        CERTIFIED_XREF,
        &[
            (
                3,
                b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> \
                  /Annots [5 0 R 7 0 R] >>"
                    .to_vec(),
            ),
            (4, looser.into_bytes()),
            (
                7,
                b"<< /Type /Annot /Subtype /Text /Rect [10 10 30 30] /Contents (a note) \
                  /P 3 0 R >>"
                    .to_vec(),
            ),
        ],
    );
    let notes = report_under(&bytes, CERTIFIED_ANCHOR);
    assert!(!notes.contains("is locally valid"), "{notes}");
    assert!(
        notes.contains("§12.8.2.2's Table 257 does not permit"),
        "{notes}"
    );
    assert!(notes.contains("a later revision restates it at"), "{notes}");
}

/// The certified fixture's signature dictionary, object 4, without its `/Reference` and with
/// `entries` in its place.
fn certified_signature_stripped(entries: &str) -> Vec<u8> {
    let start = CERTIFIED
        .windows(8)
        .position(|window| window == b"4 0 obj\n")
        .expect("the fixture's signature dictionary")
        .saturating_add(8);
    let end = start.saturating_add(
        CERTIFIED[start..]
            .windows(7)
            .position(|window| window == b"\nendobj")
            .expect("its end"),
    );
    let body = String::from_utf8(CERTIFIED[start..end].to_vec()).expect("ASCII");
    let from = body
        .find("/Reference")
        .expect("the certification's transform");
    let mut open = 0_usize;
    let mut to = from;
    for (at, byte) in body.bytes().enumerate().skip(from) {
        match byte {
            b'[' => open = open.saturating_add(1),
            b']' => {
                open = open.saturating_sub(1);
                if open == 0 {
                    to = at.saturating_add(1);
                    break;
                }
            }
            _ => {}
        }
    }
    assert!(to > from, "the array closes");
    format!("{}{entries}{}", &body[..from], &body[to..]).into_bytes()
}

/// A catalog that no longer names the certification in `/Perms`.
const CATALOG_WITHOUT_PERMS: &[u8] =
    b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /SigFlags 3 >> >>";

/// **An update that rewrites the signature dictionary without its `/Reference` does not take the
/// certification off** (§12.8.2.2.2, Table 257's 1: "any change to the document shall invalidate
/// the signature"). The dictionary the signer wrote lies in the signed range; the update's copy
/// does not, and what it says of itself is said to be the update's.
#[test]
fn a_signature_dictionary_rewritten_without_its_transforms_keeps_the_certification() {
    let mut objects = vec![
        (1, CATALOG_WITHOUT_PERMS.to_vec()),
        (4, certified_signature_stripped("/Reason (rewritten) ")),
    ];
    objects.extend(a_page_drawn_on());
    let notes = report_under(
        &updated_over(CERTIFIED, CERTIFIED_XREF, &objects),
        CERTIFIED_ANCHOR,
    );
    assert!(!notes.contains("is locally valid"), "{notes}");
    assert!(!notes.contains("that signature is valid"), "{notes}");
    assert!(
        notes.contains("§12.8.2.2's Table 257 does not permit"),
        "{notes}"
    );
    assert!(
        !notes.contains("reason: rewritten"),
        "the reason shown is the signer's: {notes}"
    );
    assert!(
        notes.contains("a later revision rewrote that signature's dictionary"),
        "{notes}"
    );
}

/// **An update whose own cross-reference section cannot be read does not take it off either**:
/// the certification is in the signed bytes, which read alone, and where the two states cannot be
/// put beside each other the report says so and withholds the word.
#[test]
fn an_update_that_cannot_be_compared_withholds_the_word_and_keeps_the_certification() {
    let mut objects = vec![
        (1, CATALOG_WITHOUT_PERMS.to_vec()),
        (4, certified_signature_stripped("")),
    ];
    objects.extend(a_page_drawn_on());
    let whole = updated_over(CERTIFIED, CERTIFIED_XREF, &objects);
    let text = String::from_utf8_lossy(&whole).into_owned();
    let last = text.rfind("startxref\n").expect("the update's own");
    let mut broken = whole[..whole.len() - (text.len() - last)].to_vec();
    broken.extend_from_slice(b"startxref\n7\n%%EOF\n");
    let unchained = String::from_utf8_lossy(&whole)
        .contains(&format!("/Prev {CERTIFIED_XREF}"))
        .then(|| {
            let needle = format!("/Prev {CERTIFIED_XREF}");
            let at = whole
                .windows(needle.len())
                .rposition(|window| window == needle.as_bytes())
                .expect("the update's /Prev");
            let mut bytes = whole.clone();
            bytes[at + "/Prev ".len()..at + needle.len()].fill(b'9');
            bytes
        })
        .expect("the update names the section before it");
    // The section reads and its chain is whole, and the catalog it leads to is not where it says,
    // so the reader has to look for its objects elsewhere.
    let entry = format!("1 1\n{:010} 00000 n", CERTIFIED.len());
    let misplaced = {
        let at = whole
            .windows(entry.len())
            .rposition(|window| window == entry.as_bytes())
            .expect("the update's entry for the catalog");
        let mut bytes = whole.clone();
        bytes[at + 4..at + 14].copy_from_slice(b"0000000007");
        bytes
    };
    // That one is compared all the same, and refused by what it changed.
    let notes = report_under(&misplaced, CERTIFIED_ANCHOR);
    assert!(!notes.contains("is locally valid"), "{notes}");
    assert!(notes.contains("a certification signature"), "{notes}");
    assert!(
        notes.contains("§12.8.2.2's Table 257 does not permit"),
        "{notes}"
    );
    for bytes in [broken, unchained] {
        let notes = report_under(&bytes, CERTIFIED_ANCHOR);
        assert!(!notes.contains("is locally valid"), "{notes}");
        assert!(!notes.contains("that signature is valid"), "{notes}");
        assert!(
            notes.contains("a certification signature"),
            "what was signed is read from the signed bytes: {notes}"
        );
        assert!(
            notes.contains("not compared with the revision it signed"),
            "{notes}"
        );
    }
}

/// RFC 4648 section 4's base64, for a certificate written into a trusted list.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let mut padded = [0_u8; 3];
        for (slot, byte) in padded.iter_mut().zip(chunk) {
            *slot = *byte;
        }
        let [first, second, third] = padded;
        let word = u32::from_be_bytes([0, first, second, third]);
        for (at, shift) in [18_u32, 12, 6, 0].into_iter().enumerate() {
            out.push(if at <= chunk.len() {
                let sextet = word.checked_shr(shift).unwrap_or(0) & 63;
                char::from(ALPHABET[sextet as usize])
            } else {
                '='
            });
        }
    }
    out
}

/// The certified fixture's report under a trusted list that publishes its signer's own
/// end-entity certificate as a granted `CA/QC` service's identity, the reader's clock at `at`,
/// no anchor of the reader's own, and the host accepting `acceptance`.
fn report_under_a_list_naming_the_signer(
    at: i64,
    acceptance: pdf_signature::verdict::Acceptance,
) -> String {
    let list = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <tsl:TrustServiceStatusList xmlns:tsl=\"{}\" TSLTag=\"http://uri.etsi.org/19612/TSLTag\">\
         <tsl:SchemeInformation><tsl:TSLVersionIdentifier>6</tsl:TSLVersionIdentifier>\
         <tsl:TSLSequenceNumber>1</tsl:TSLSequenceNumber><tsl:SchemeTerritory>AT</tsl:SchemeTerritory>\
         <tsl:ListIssueDateTime>2026-11-01T00:00:00Z</tsl:ListIssueDateTime>\
         <tsl:NextUpdate><tsl:dateTime>2040-01-01T00:00:00Z</tsl:dateTime></tsl:NextUpdate>\
         </tsl:SchemeInformation><tsl:TrustServiceProviderList><tsl:TrustServiceProvider>\
         <tsl:TSPInformation><tsl:TSPName><tsl:Name xml:lang=\"en\">A provider</tsl:Name></tsl:TSPName>\
         </tsl:TSPInformation><tsl:TSPServices><tsl:TSPService><tsl:ServiceInformation>\
         <tsl:ServiceTypeIdentifier>{}</tsl:ServiceTypeIdentifier>\
         <tsl:ServiceName><tsl:Name xml:lang=\"en\">Qualified certificates</tsl:Name></tsl:ServiceName>\
         <tsl:ServiceDigitalIdentity><tsl:DigitalId><tsl:X509Certificate>{}</tsl:X509Certificate>\
         </tsl:DigitalId></tsl:ServiceDigitalIdentity><tsl:ServiceStatus>{}</tsl:ServiceStatus>\
         <tsl:StatusStartingTime>2024-01-01T00:00:00Z</tsl:StatusStartingTime>\
         </tsl:ServiceInformation></tsl:TSPService></tsl:TSPServices></tsl:TrustServiceProvider>\
         </tsl:TrustServiceProviderList></tsl:TrustServiceStatusList>",
        pdf_signature::trusted_list::NAMESPACE,
        pdf_signature::trusted_list::CA_QC,
        base64(CERTIFIED_ANCHOR),
        pdf_signature::trusted_list::GRANTED,
    );
    let at = pdf_signature::x509::Instant::from_unix_seconds(at);
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: CERTIFIED.to_vec().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer
        .handle(Command::Trust(viewer_core::TrustPolicy {
            anchors: pdf_signature::trust::Supply::of(Vec::new(), "no directory".to_owned(), at),
            acceptance,
            lists: pdf_signature::trusted_list::Lists::of(
                vec![("tl.xml".to_owned(), list.into_bytes())],
                "the tests".to_owned(),
            ),
            suites: pdf_signature::verdict::SuiteConstraint::PhasedOutAccepted,
        }))
        .for_each(drop);
    viewer
        .handle(Command::Report)
        .filter_map(|event| match event {
            Event::Reported {
                page: None, notes, ..
            } => Some(notes),
            _ => None,
        })
        .flatten()
        .collect::<Vec<_>>()
        .join("\n")
}

/// 2027-01-15, inside the certified fixture's signer's validity (2026-11-16 to 2036-11-13).
const INSIDE_THE_SIGNERS_VALIDITY: i64 = 1_800_000_000;
/// 2037-01-01, after it.
const AFTER_THE_SIGNERS_VALIDITY: i64 = 2_114_380_800;

/// **A listed end-entity certificate is not thereby the signer's anchor for the reader's word**
/// (review 2388 Y11, ADR 4059). ETSI TS 119 172-4 REQ-4.2-03 d) holds such a certificate to no
/// constraint in the EU validation a level is determined from; the reader's own verdict is
/// §12.8.3.4.5 (b)'s RFC 5280 validation, which asks the signer's validity at the best signature
/// time and its revocation. Past its `notAfter` the signer is not current, and the word is not
/// said under either acceptance.
#[test]
fn a_listed_signer_past_its_validity_is_not_called_valid() {
    for acceptance in [
        pdf_signature::verdict::Acceptance::RevocationMustBeGood,
        pdf_signature::verdict::Acceptance::UnknownRevocationAccepted,
    ] {
        let notes = report_under_a_list_naming_the_signer(AFTER_THE_SIGNERS_VALIDITY, acceptance);
        assert!(!notes.contains("that signature is valid"), "{notes}");
        assert!(!notes.contains("is locally valid"), "{notes}");
        assert!(
            notes.contains("that signature is not called valid"),
            "{notes}"
        );
    }
}

/// The same list inside the signer's validity: a host that requires good revocation does not get
/// the word, because nothing on a path of no certificates has its revocation asked; a host that
/// accepts an unknown status does, and the listed path is what it rests on (the control that the
/// list is read at all).
#[test]
fn a_listed_signer_inside_its_validity_is_valid_only_where_the_host_accepts_no_status() {
    let required = report_under_a_list_naming_the_signer(
        INSIDE_THE_SIGNERS_VALIDITY,
        pdf_signature::verdict::Acceptance::RevocationMustBeGood,
    );
    assert!(!required.contains("that signature is valid"), "{required}");
    assert!(
        required.contains("that signature is not called valid"),
        "{required}"
    );
    let accepted = report_under_a_list_naming_the_signer(
        INSIDE_THE_SIGNERS_VALIDITY,
        pdf_signature::verdict::Acceptance::UnknownRevocationAccepted,
    );
    assert!(accepted.contains("that signature is valid"), "{accepted}");
}

/// **The word is about the signed revision, and the sentence that says it says so** (§12.8.1: the
/// digest is over the byte range; finding 3460-F1). The update draws on page 1, which nothing the
/// approval signature states forbids, so the word stands; that *the document* has not changed does
/// not. The control is the same file with nothing appended.
#[test]
fn a_page_changed_after_signing_is_never_called_unchanged() {
    let unchanged = "the document has not changed since it was signed";
    let notes = report(&updated(&a_page_drawn_on()));
    assert!(notes.contains("signature is locally valid"), "{notes}");
    assert!(!notes.contains(unchanged), "{notes}");
    assert!(!notes.contains("nothing changed after signing"), "{notes}");
    assert!(
        notes.contains(
            "it speaks for the document as it was signed and not as it is now, because 2 \
             object(s) changed after the bytes it signed"
        ),
        "{notes}"
    );
    assert!(report(PADES_VALID).contains(unchanged));
}

/// What was appended and changes nothing is told so: an object written again as it was signed, and
/// an update that writes none.
#[test]
fn an_update_that_changes_nothing_is_told_as_no_change() {
    let notes = report(&updated(&[(4, signature_with(""))]));
    assert!(
        notes.contains("nothing that §12.8.2.2's Table 257 counts as a change to the document"),
        "{notes}"
    );
    let notes = report(&updated(&[]));
    assert!(
        notes.contains("neither has any object of the document in what was appended"),
        "{notes}"
    );
}

/// **The signer is the one the certificate names** (Table 255 on `/Name`: "This value should be
/// used only when it is not possible to extract the name from the signature"; finding 3460-F2).
/// The fixture's `/Name` is overwritten in place; where it says what the certificate says, nothing
/// is said to differ.
#[test]
fn the_signer_is_named_by_the_certificate_and_not_by_the_file() {
    let own = b"(Quorra PAdES Fixture Signer)";
    let typed = b"(The Director, Example Ltd..)";
    assert_eq!(own.len(), typed.len());
    let mut bytes = PADES_VALID.to_vec();
    let at = bytes
        .windows(own.len())
        .position(|window| window == own)
        .expect("the fixture's /Name");
    bytes[at..at.saturating_add(own.len())].copy_from_slice(typed);
    let notes = report(&bytes);
    assert!(
        notes.contains("this document is signed by Quorra PAdES Fixture Signer"),
        "{notes}"
    );
    assert!(
        notes.contains("the file calls that signer \"The Director, Example Ltd..\" in /Name"),
        "{notes}"
    );
    assert!(!report(PADES_VALID).contains("the file calls that signer"));
}

/// **A document time stamp is nobody's signature** (§12.8.5; RFC 3161 section 2.3 gives its
/// certificate the one purpose no signer's has; finding 3460-F3). The file is the certified fixture
/// with a time stamp added after it. Under both anchors the certification is the word, and what was
/// appended is what Table 257 does not count as a change.
#[test]
fn a_document_time_stamp_is_not_judged_as_a_persons_signature() {
    let notes = report_under_each(STAMPED, &[CERTIFIED_ANCHOR, STAMP_ANCHOR]);
    assert_eq!(notes.matches("this document is signed by").count(), 1);
    assert!(notes.contains("nobody's signature"), "{notes}");
    assert!(!notes.contains("is not called valid"), "{notes}");
    assert!(notes.contains("signature is locally valid"), "{notes}");
    assert!(
        notes.contains("nothing that §12.8.2.2's Table 257 counts as a change to the document"),
        "{notes}"
    );
    assert!(
        notes.contains("of those timestamps establishes an instant"),
        "{notes}"
    );
}

/// Why a time stamp's instant is not established is the reason there is (finding 3460-F5): an
/// authority was named, and the time stamp's is another. Nobody naming one is the control.
#[test]
fn a_time_stamp_of_an_authority_nobody_named_is_not_said_to_lack_any() {
    let nobody = "nobody has named a certification authority";
    let notes = report_under(STAMPED, CERTIFIED_ANCHOR);
    assert!(!notes.contains(nobody), "{notes}");
    assert!(
        notes.contains("no certification path from its certificate reaches any of them"),
        "{notes}"
    );
    let notes = report_under_each(STAMPED, &[]);
    assert!(notes.contains(nobody), "{notes}");
}

/// The instant a verdict is about is said as a date a person can read (finding 3460-F6).
#[test]
fn the_instant_of_a_verdict_is_a_date() {
    let notes = report(PADES_VALID);
    assert!(notes.contains("(2027-01-15T08:00:00Z)"), "{notes}");
}
