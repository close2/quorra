//! A signer's revocation locations asked of the focused document, and what a host fetched from
//! them handed back (ADR 4201).
//!
//! The fixture (`fixtures/fetched_revocation/`, made by its `generate.sh`) is a `PAdES` document
//! with no DSS whose signer's certificate names RFC 5280 section 4.2.1.13's distribution point
//! `http://crl.example.test/root.crl` and section 4.2.2.1's responder
//! `http://ocsp.example.test/responder`, beside the CRL and the OCSP response the root issued for
//! it. No server is involved: the bytes a host would fetch are handed in as they would be.
#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that does not read must fail loudly"
)]

use pdf_signature::revocation::wanted::Wanted;
use viewer_core::{Answer, Command, DocumentId, Event, Query, Viewer};

const DOCUMENT: DocumentId = DocumentId(1);
const SIGNED: &[u8] = include_bytes!("fixtures/fetched_revocation/signed.pdf");
const ROOT: &[u8] = include_bytes!("fixtures/fetched_revocation/root.der");
const CRL: &[u8] = include_bytes!("fixtures/fetched_revocation/crl.der");
const OCSP: &[u8] = include_bytes!("fixtures/fetched_revocation/ocsp-response.der");
const HOST_TIME: &str = include_str!("fixtures/fetched_revocation/host-time-unix.txt");
const DISTRIBUTION_POINT: &str = "http://crl.example.test/root.crl";
const RESPONDER: &str = "http://ocsp.example.test/responder/";

/// A viewer with the fixture open and its root named as the anchor at the fixture's instant.
fn viewer() -> Viewer {
    viewer_of(SIGNED)
}

/// A viewer with `bytes` open and the fixture's root named as the anchor at its instant.
fn viewer_of(bytes: &[u8]) -> Viewer {
    let at = HOST_TIME.trim().parse::<i64>().expect("a Unix instant");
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
                vec![("fetched-revocation-root.der".to_owned(), ROOT.to_vec())],
                "offline fetched-revocation fixture".to_owned(),
                pdf_signature::x509::Instant::from_unix_seconds(at),
            ),
            acceptance: pdf_signature::verdict::Acceptance::RevocationMustBeGood,
            lists: pdf_signature::trusted_list::Lists::none(),
            suites: pdf_signature::verdict::SuiteConstraint::default(),
        }))
        .for_each(drop);
    viewer
}

fn locations(viewer: &Viewer) -> Vec<Wanted> {
    match viewer.query(Query::RevocationLocations) {
        Answer::RevocationLocations(wanted) => Some(wanted.to_vec()),
        _ => None,
    }
    .expect("a focused document answers with its locations")
}

/// The new sentences a hand-in produced.
fn hand_in(viewer: &mut Viewer, url: &str, material: &[u8]) -> Vec<String> {
    viewer
        .handle(Command::RevocationMaterial {
            document: DOCUMENT,
            url: url.to_owned(),
            material: material.to_vec(),
        })
        .filter_map(|event| match event {
            Event::Reported {
                page: None, notes, ..
            } => Some(notes),
            _ => None,
        })
        .flatten()
        .collect()
}

/// With no material in the file, the signer's status is wanted at both locations its certificate
/// names; once the root's CRL is handed back, it is wanted nowhere, and the report says where the
/// material came from.
#[test]
fn a_fetched_crl_answers_the_status_the_document_left_unknown() {
    let mut viewer = viewer();
    let [wanted] = locations(&viewer)
        .try_into()
        .expect("one certificate wanted");
    assert_eq!(wanted.position, 0, "the signer's own certificate");
    assert_eq!(wanted.crls, [DISTRIBUTION_POINT]);
    let [ocsp] = wanted.ocsp.as_slice() else {
        panic!("one responder: {:?}", wanted.ocsp);
    };
    assert!(ocsp.starts_with(RESPONDER), "Appendix A.1's GET: {ocsp}");

    let said = hand_in(&mut viewer, DISTRIBUTION_POINT, CRL);
    assert!(
        said.iter()
            .any(|note| note.contains("kept beside the document and not written into it")),
        "{said:?}"
    );
    assert!(
        locations(&viewer).is_empty(),
        "the CRL is current and the root signed it, so the status is good"
    );
}

/// The OCSP route: the root's response, handed back from the responder's URL, answers the status.
#[test]
fn a_fetched_ocsp_response_answers_it_too() {
    let mut viewer = viewer();
    let [wanted] = locations(&viewer)
        .try_into()
        .expect("one certificate wanted");
    let url = wanted.ocsp.first().expect("a responder").clone();
    hand_in(&mut viewer, &url, OCSP);
    assert!(
        locations(&viewer).is_empty(),
        "the root signed the response and it is current, so the status is good"
    );
}

/// Material from a location no certificate names is said and not read, and a CRL handed in under
/// the responder's URL is not taken as a response.
#[test]
fn material_from_a_location_nobody_named_is_not_read() {
    let mut viewer = viewer();
    let said = hand_in(&mut viewer, "http://elsewhere.example.test/x.crl", CRL);
    assert!(
        said.iter().any(|note| note.contains("so it was not read")),
        "{said:?}"
    );
    assert_eq!(locations(&viewer).len(), 1, "still wanted");
    let url = locations(&viewer)[0].ocsp[0].clone();
    hand_in(&mut viewer, &url, CRL);
    assert_eq!(
        locations(&viewer).len(),
        1,
        "a CRL is not an OCSPResponse, so the status is still not good"
    );
}

/// Review 2468's S03: a 2xx body that does not read as the kind its location names is said and
/// not kept, so a save has nothing to write into the store from it — Table 261's `/CRLs` holds
/// "a DER-encoded Certificate Revocation List (CRL)" and `/OCSPs` "a DER-encoded Online
/// Certificate Status Protocol (OCSP) response" — and an answer that reads, kept before it, stays
/// (ADR 8366). Planted: with `RevocationKind::reads` answering `Ok` for every body, the page of
/// HTML is kept unsaid.
#[test]
fn a_fetched_body_that_does_not_read_as_its_kind_is_not_kept() {
    let page: &[u8] = b"<!doctype html><title>Moved</title><p>The list has moved.</p>";
    let mut viewer = viewer();
    let said = hand_in(&mut viewer, DISTRIBUTION_POINT, page);
    assert!(
        said.iter()
            .any(|note| note.contains("does not read as a CRL") && note.contains("Table 261")),
        "{said:?}"
    );
    let (saved, said) = save_revocation(&mut viewer);
    assert!(
        saved.is_none(),
        "nothing was kept, so nothing is written: {said:?}"
    );
    let url = locations(&viewer)[0].ocsp[0].clone();
    let said = hand_in(&mut viewer, &url, CRL);
    assert!(
        said.iter()
            .any(|note| note.contains("does not read as an OCSP response")),
        "{said:?}"
    );

    hand_in(&mut viewer, DISTRIBUTION_POINT, CRL);
    assert!(locations(&viewer).is_empty(), "the CRL that reads is kept");
    hand_in(&mut viewer, DISTRIBUTION_POINT, page);
    assert!(
        locations(&viewer).is_empty(),
        "a later body that does not read leaves the CRL kept from the same location"
    );
}

/// What [`Command::SaveRevocation`] answered: the file it wrote, and what it said.
fn save_revocation(viewer: &mut Viewer) -> (Option<Vec<u8>>, Vec<String>) {
    let mut saved = None;
    let mut said = Vec::new();
    for event in viewer.handle(Command::SaveRevocation) {
        match event {
            Event::Saved { bytes, .. } => saved = Some(bytes),
            Event::Reported { notes, .. } | Event::Refused { notes, .. } => said.extend(notes),
            _ => {}
        }
    }
    (saved, said)
}

/// The fetched CRL saved into §12.8.4.3's DSS by §7.5.6's incremental update: the producer's
/// bytes are the file's first bytes unchanged, and the file reopened answers the status from its
/// own store, with nothing handed in (ADR 4215).
#[test]
fn the_fetched_material_saved_into_the_store_answers_the_status_on_reopening() {
    let mut viewer = viewer();
    let (nothing, said) = save_revocation(&mut viewer);
    assert!(
        nothing.is_none(),
        "nothing was fetched, so nothing is written"
    );
    assert!(
        said.iter()
            .any(|note| note.contains("nothing has been fetched")),
        "{said:?}"
    );

    hand_in(&mut viewer, DISTRIBUTION_POINT, CRL);
    let (saved, said) = save_revocation(&mut viewer);
    let saved = saved.expect("the store's update is written");
    assert!(
        saved.starts_with(SIGNED),
        "§7.5.6: the update is appended and the producer's bytes are left intact"
    );
    assert!(
        said.iter()
            .any(|note| note.contains("document security store")),
        "{said:?}"
    );

    let mut reopened = viewer_of(&saved);
    assert!(
        locations(&reopened).is_empty(),
        "the store now holds the CRL, so the status is good with nothing fetched"
    );
    let report: Vec<String> = reopened
        .handle(Command::Report)
        .filter_map(|event| match event {
            Event::Reported { notes, .. } => Some(notes),
            _ => None,
        })
        .flatten()
        .collect();
    assert!(
        report
            .iter()
            .any(|note| note.contains("validation material or a document timestamp")),
        "§12.8.4.3's update is read as the store's, not as a change to what was signed: {report:?}"
    );
    assert!(
        report.iter().any(|note| note.contains("is locally valid")),
        "{report:?}"
    );
    let store = pdf_signature::signature::security_store(
        &pdf_syntax::Document::open(saved.clone()).expect("the saved file reads"),
    );
    assert_eq!(store.revocation_lists.len(), 1);
    assert_eq!(&*store.revocation_lists[0], CRL);
    assert!(
        store.ocsp_responses.is_empty(),
        "only what was fetched is written"
    );
}
