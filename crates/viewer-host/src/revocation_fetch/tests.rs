use super::{
    MOST_REVOCATION_FETCHES, RevocationLocations, may_fetch_revocation, revocation_fetched,
};
use crate::policy::{Sending, Submissions};
use pdf_signature::revocation::wanted::Wanted;

fn locations() -> RevocationLocations {
    RevocationLocations {
        urls: vec![
            "http://crl.example.test/root.crl".to_owned(),
            "http://ocsp.example.test/responder/MEMw".to_owned(),
        ],
        beyond: 0,
        from_unverified_lists: 0,
    }
}

/// A certificate at `position` naming `crls` and one responder.
fn wanted(position: usize, crls: &[&str]) -> Wanted {
    Wanted {
        position,
        serial_number: vec![1],
        crls: crls.iter().map(|&url| url.to_owned()).collect(),
        ocsp: vec!["http://ocsp.example.test/responder/MEMw".to_owned()],
        certificates: Vec::new(),
    }
}

/// Review 2468's S04: a location several certificates name is fetched once, and no request
/// fetches more than [`MOST_REVOCATION_FETCHES`] — principle 3's budget, ADR 8367 — the rest
/// counted and said, in the question and beside the fetch. Planted: with the bound taken out of
/// `RevocationLocations::of`, forty locations are asked about at once.
#[test]
fn every_location_is_fetched_once_and_at_most_sixteen_at_a_time() {
    let shared = "http://crl.example.test/root.crl";
    let twice = RevocationLocations::of(&[wanted(0, &[shared]), wanted(0, &[shared])]);
    assert_eq!(
        twice,
        locations(),
        "two signatures under one authority ask it once"
    );
    assert_eq!(twice.left_out(), None);

    let many: Vec<String> = (0..40)
        .map(|index| format!("http://crl{index}.example.test/list.crl"))
        .collect();
    let named: Vec<&str> = many.iter().map(String::as_str).collect();
    let bounded = RevocationLocations::of(&[wanted(0, &named)]);
    assert_eq!(bounded.urls.len(), MOST_REVOCATION_FETCHES);
    assert_eq!(bounded.urls.first().map(String::as_str), Some(named[0]));
    assert_eq!(
        bounded.beyond,
        40 + 1 - MOST_REVOCATION_FETCHES,
        "the responder is one more"
    );
    assert!(
        bounded
            .left_out()
            .is_some_and(|said| said.contains("25 more"))
    );
    let Sending::Ask(question) = may_fetch_revocation(&bounded, Submissions::Ask) else {
        panic!("ask puts the question");
    };
    assert!(
        question.reasons.contains("25 more past the 16"),
        "{}",
        question.reasons
    );
    assert!(
        !question.reasons.contains(named[16]),
        "{}",
        question.reasons
    );
}

/// Review 2468's S05: a location an indirect list's `authorityInfoAccess` names (RFC 5280 section
/// 5.2.7) is fetched, but no certificate named it and nothing has verified the list, so the
/// question does not say the certificates name it. Planted: with `from_unverified_lists` left at
/// zero, the question credits the certificates with the list's location.
#[test]
fn a_location_only_an_unverified_list_names_is_not_credited_to_the_certificates() {
    let signer = "http://ca.example.test/list-signer.cer";
    let mut carried = wanted(0, &["http://crl.example.test/root.crl"]);
    carried.certificates = vec![signer.to_owned()];
    let both = RevocationLocations::of(&[carried]);
    assert_eq!(both.urls.len(), 3);
    assert_eq!(both.from_unverified_lists, 1);
    let Sending::Ask(question) = may_fetch_revocation(&both, Submissions::Ask) else {
        panic!("ask puts the question");
    };
    assert!(
        question
            .reasons
            .contains("and revocation lists it carries, name 3 location(s)")
            && question.reasons.contains(
                "1 of them no certificate names: each is named by a revocation list whose signer \
                 nothing has verified"
            ),
        "{}",
        question.reasons
    );

    let Sending::Ask(plain) = may_fetch_revocation(&locations(), Submissions::Ask) else {
        panic!("ask puts the question");
    };
    assert!(
        plain
            .reasons
            .starts_with("The certificates of this document's signers name 2 location(s)")
            && !plain.reasons.contains("no certificate names"),
        "{}",
        plain.reasons
    );
}

/// The four levels, `ask` naming every URL, and nothing to fetch refused before any of them.
#[test]
fn the_submissions_level_decides_and_ask_names_every_location() {
    let Sending::Ask(question) = may_fetch_revocation(&locations(), Submissions::Ask) else {
        panic!("ask puts the question");
    };
    for url in locations().urls {
        assert!(question.reasons.contains(&url), "{}", question.reasons);
    }
    assert!(matches!(
        may_fetch_revocation(&locations(), Submissions::Refuse),
        Sending::Refuse(_)
    ));
    assert!(matches!(
        may_fetch_revocation(&locations(), Submissions::Warn),
        Sending::Warn(_)
    ));
    assert!(matches!(
        may_fetch_revocation(&locations(), Submissions::Send),
        Sending::Send
    ));
    assert!(matches!(
        may_fetch_revocation(&RevocationLocations::default(), Submissions::Send),
        Sending::Refuse(_)
    ));
}

/// The default level is `ask` (`doc/questions/A98`), so a reader who changed nothing is asked.
#[test]
fn a_reader_who_set_nothing_is_asked() {
    assert!(matches!(
        may_fetch_revocation(&locations(), Submissions::default()),
        Sending::Ask(_)
    ));
}

/// A server's refusal is said and reads nothing.
#[test]
fn an_answer_that_is_not_a_success_is_said_and_not_read() {
    let said = revocation_fetched(
        "http://crl.example.test/root.crl",
        &Ok(crate::submit::Response {
            status: 404,
            media_type: None,
            location: None,
            body: Vec::new(),
        }),
        None,
    );
    assert!(said.to_string().contains("nothing was read"), "{said}");
}
