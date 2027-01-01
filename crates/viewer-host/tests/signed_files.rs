//! The first sentence a person reads over each signed file, held to what the file is (ADR 11338).
//!
//! The files are `pdf-signature`'s made ones; `README.md` beside them says what was done to each, and
//! in which order. **The expected sentence is derived from that and from the clause**, named at each,
//! and never from what the program said. The signers' root is trusted here and a certificate whose
//! withdrawal nobody could ask about is accepted, so that what is left to say is the file's own.
#![expect(clippy::expect_used, reason = "made files and a fixed clock")]

use viewer_core::{Command, DocumentId, Outcome, SignedBy};
use viewer_host::message_line::{ActDoes, Reply, Saying, Subject, about, on_paper, told};
use viewer_seat::Seat;

const DOCUMENT: DocumentId = DocumentId(1);
/// 2026-12-28 12:00 UTC, three hours after the files were made.
const NOON: i64 = 1_798_459_200;

/// A made file.
macro_rules! file {
    ($name:literal) => {
        include_bytes!(concat!("../../pdf-signature/tests/fixtures/signed/", $name)).as_slice()
    };
}

/// Whom the reader trusts.
#[derive(Clone, Copy)]
enum Trusts {
    Nobody,
    /// The root the made signers have their certificates from.
    TheRoot,
    /// The same, and nothing that leaves withdrawal open is accepted: the program as delivered.
    TheRootStrictly,
}

fn opened(bytes: &[u8], trusts: Trusts) -> Seat {
    opened_at(bytes, trusts, NOON)
}

/// The same with the reader's clock at `now`.
fn opened_at(bytes: &[u8], trusts: Trusts, now: i64) -> Seat {
    use pdf_signature::verdict::Acceptance;
    let mut viewer = Seat::here(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.to_vec().into(),
            password: None,
            fragment: None,
        })
        .into_iter()
        .for_each(drop);
    if !matches!(trusts, Trusts::Nobody) {
        let acceptance = match trusts {
            Trusts::TheRoot => Acceptance::UnknownRevocationAccepted,
            _ => Acceptance::RevocationMustBeGood,
        };
        viewer
            .handle(Command::Trust(viewer_core::TrustPolicy {
                anchors: pdf_signature::trust::Supply::of(
                    vec![
                        ("root.cer".to_owned(), file!("root.cer").to_vec()),
                        (
                            "other-task-root.cer".to_owned(),
                            file!("other-task-root.cer").to_vec(),
                        ),
                        (
                            "until-2028-root.cer".to_owned(),
                            file!("until-2028-root.cer").to_vec(),
                        ),
                    ],
                    "the made files".to_owned(),
                    pdf_signature::x509::Instant::from_unix_seconds(now),
                ),
                acceptance,
                lists: pdf_signature::trusted_list::Lists::none(),
                suites: pdf_signature::verdict::SuiteConstraint::default(),
            }))
            .into_iter()
            .for_each(drop);
    }
    viewer.handle(Command::Report).into_iter().for_each(drop);
    viewer
}

/// The line on the signatures, and the signatures it speaks of.
fn line(bytes: &[u8], trusts: Trusts) -> (Option<Saying>, Vec<SignedBy>) {
    line_at(bytes, trusts, NOON)
}

/// The same with the reader's clock at `now`.
fn line_at(bytes: &[u8], trusts: Trusts, now: i64) -> (Option<Saying>, Vec<SignedBy>) {
    let viewer = opened_at(bytes, trusts, now);
    let facts = viewer.facts(DOCUMENT).expect("it is open");
    let line = about::document(&facts)
        .into_iter()
        .find(|saying| saying.subject == Subject::Signatures);
    (line, facts.signatures.expect("the report was made"))
}

fn sentence(bytes: &[u8], trusts: Trusts) -> String {
    line(bytes, trusts)
        .0
        .map_or_else(String::new, |line| line.sentence)
}

/// The eighteen files, each with the sentence that follows from how it was made.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one table, a row a file, which is read against the list of the files as a whole"
)]
fn the_first_sentence_over_each_signed_file_is_what_the_file_is() {
    let cases: [(&str, &[u8], &str); 18] = [
        (
            // Three signed one after another, and §12.8.2.2's Table 257 counts signing as no other
            // change. That a later box covers nothing was not looked at, so it is not said.
            "01",
            file!("01-three-valid.pdf"),
            "Signed by Signer One, Signer Two and Signer Three. Only signatures and time stamps were \
             added after the first.",
        ),
        (
            // A letter of the first revision was changed, which all three ranges cover (§12.8.1).
            "02",
            file!("02-three-invalid.pdf"),
            "Do not rely on this: none of the 3 signatures holds.",
        ),
        (
            // The reason of the second was changed, which the second and third cover and the first
            // does not (§7.5.6: it was appended after it).
            "03",
            file!("03-first-valid-second-and-third-broken.pdf"),
            "Do not rely on this: 2 of 3 signatures do not hold, those of Signer Two and Signer Three. \
             What Signer One signed is whole.",
        ),
        (
            // The second's root is not the trusted one (RFC 5280 section 6.1).
            "04",
            file!("04-two-valid-one-unknown-issuer.pdf"),
            "Signer One and Signer Three are confirmed. Who signed as Signer Stranger cannot be \
             confirmed.",
        ),
        (
            // The page's content was replaced by an update; the signer stated no rule about it.
            "05",
            file!("05-valid-then-page-text-replaced.pdf"),
            "The document was changed after Signer One signed it.",
        ),
        (
            // Table 257's level 2 lets fields be filled in and signatures be added.
            "06",
            file!("06-certified-form-filled-then-approved.pdf"),
            "Certified by Signer One, then signed by Signer Two. Only what Signer One allows was \
             changed.",
        ),
        (
            // Table 257's level 1: "any change to the document shall invalidate the signature".
            "07",
            file!("07-certified-no-changes-then-text-replaced.pdf"),
            "Do not rely on this: something was changed that Signer One did not allow.",
        ),
        (
            // Level 3 allows the comment, which lies over the amount: it is told all the same.
            "08",
            file!("08-certified-comments-allowed-comment-covers-the-amount.pdf"),
            "A comment or mark was added, changed or removed after Signer One signed this.",
        ),
        (
            // Issued for 2023 (RFC 5280 section 4.1.2.5), and no time stamp says it was signed then.
            "09",
            file!("09-expired-certificate.pdf"),
            "Unchanged since it was signed. The certificate of Signer Expired ran out on 1 January 2024.",
        ),
        (
            // The list of the withdrawn is inside the file (§12.8.4) and dates it 1 June 2026.
            "10",
            file!("10-revoked-certificate-crl-inside.pdf"),
            "Do not rely on this: the certificate of Signer Revoked was withdrawn on 1 June 2026.",
        ),
        (
            // Table 255's /Name says *The Director*; the certificate says who it is (ADR 11111).
            "11",
            file!("11-name-entry-says-another-person.pdf"),
            "Signed by Signer Two. You see what was signed.",
        ),
        (
            // ETSI TS 119 312 does not list SHA-1.
            "12",
            file!("12-sha1.pdf"),
            "Unchanged since it was signed. The signature is made with a method that is not held to be \
             safe any more.",
        ),
        (
            // The time stamp is inside the signature's own value, so nothing was appended.
            "13",
            file!("13-time-stamped.pdf"),
            "Signed by Signer One. You see what was signed.",
        ),
        (
            // §12.8.4's store, and a document time stamp, which is nobody's signature (§12.8.5).
            "14",
            file!("14-long-term-with-document-time-stamp.pdf"),
            "Signed by Signer One. Only a signature or a time stamp was added since.",
        ),
        (
            // 03, and then the page's content replaced.
            "15",
            file!("15-valid-then-second-broken-then-text-replaced.pdf"),
            "Do not rely on this: 2 of 3 signatures do not hold, those of Signer Two and Signer Three. \
             The document was changed after Signer One signed it.",
        ),
        (
            "16",
            file!("16-valid-then-comment-added.pdf"),
            "A comment or mark was added, changed or removed after Signer One signed this.",
        ),
        (
            // A field without a value (§12.7.5.5) is no signature, and none is spoken of.
            "17",
            file!("17-empty-signature-field.pdf"),
            "",
        ),
        (
            // The update leaves the field out of the form; the bytes it signed are still there.
            "18",
            file!("18-second-signature-taken-out.pdf"),
            "A signature of Signer Two was removed from this document. You see what Signer One signed.",
        ),
    ];
    for (name, bytes, expected) in cases {
        assert_eq!(sentence(bytes, Trusts::TheRoot), expected, "file {name}");
    }
}

/// With nobody named to trust, as the program is delivered, nobody is called confirmed; and what was
/// altered is said as plainly as before.
#[test]
fn nobody_is_confirmed_where_nobody_is_trusted() {
    for (bytes, expected) in [
        (
            file!("13-time-stamped.pdf"),
            "Unchanged since it was signed. Who signed cannot be confirmed; the certificate says Signer \
             One.",
        ),
        (
            file!("01-three-valid.pdf"),
            "The 3 signatures fit the file. Who signed cannot be confirmed; the file says Signer One, \
             Signer Two and Signer Three.",
        ),
        (
            file!("02-three-invalid.pdf"),
            "Do not rely on this: none of the 3 signatures holds.",
        ),
        (
            file!("self-made.pdf"),
            "Unchanged since it was signed. The signer made the certificate themselves.",
        ),
    ] {
        assert_eq!(sentence(bytes, Trusts::Nobody), expected);
        let (_, signed) = line(bytes, Trusts::Nobody);
        assert!(signed.iter().all(|by| by.outcome() != Outcome::Confirmed));
    }
    assert_eq!(
        sentence(file!("13-time-stamped.pdf"), Trusts::TheRootStrictly),
        "Unchanged since it was signed. It was not asked whether the certificate of Signer One was \
         withdrawn."
    );
}

/// What an RSA key of 2048 bits is worth as the years pass (ADR 11615). ETSI TS 119 312 Table 6 lets
/// it count through 2026, and clause 8.4's paragraph under it through 2028 where the signer's certificate
/// was issued by the end of 2026 and ends by the end of 2028. A time stamp of 2026 keeps what it covers
/// (ETSI EN 319 102-1 clause 5.5.4), and SHA-1, which no table lists, never counted.
#[test]
fn a_method_that_ran_out_is_told_from_one_nobody_should_use() {
    const YEAR_2027: i64 = 1_814_400_000; // 2027-07-01 00:00 UTC
    const YEAR_2029: i64 = 1_877_558_400; // 2029-07-01 00:00 UTC
    const RAN_OUT: &str = "Unchanged since it was signed. Nothing proves that it was signed before its \
                           method ran out.";
    const NOT_SAFE: &str = "Unchanged since it was signed. The signature is made with a method that is \
                            not held to be safe any more.";
    let (two, one) = (
        "Signed by Signer Two. You see what was signed.",
        "Signed by Signer One. You see what was signed.",
    );
    let short = "Signed by Signer Shortlived. You see what was signed.";
    for (bytes, expected) in [
        // Its certificate ends with 2034.
        (
            file!("11-name-entry-says-another-person.pdf"),
            [two, RAN_OUT, RAN_OUT],
        ),
        // The same certificates, and a time stamp of 28 December 2026.
        (file!("13-time-stamped.pdf"), [one, one, one]),
        // Its certificate ends with 2028.
        (
            file!("certificate-until-2028.pdf"),
            [
                short,
                short,
                "Unchanged since it was signed. The certificate of Signer Shortlived ran out on 31 \
                 December 2028.",
            ],
        ),
        (file!("12-sha1.pdf"), [NOT_SAFE, NOT_SAFE, NOT_SAFE]),
    ] {
        for (now, expected) in [NOON, YEAR_2027, YEAR_2029].into_iter().zip(expected) {
            let said = line_at(bytes, Trusts::TheRoot, now)
                .0
                .expect("it is signed");
            assert_eq!(said.sentence, expected, "at {now}");
            let has_ended = said.longer.contains(
                "A method to sign with counts only until a set day, and the day of this one is past. \
                 That is no sign that somebody broke it. A time stamp from before that day could have \
                 proved it.",
            );
            assert_eq!(has_ended, expected == RAN_OUT, "{}", said.longer);
            let could_be_forged = said.longer.contains("forge such a signature");
            assert_eq!(could_be_forged, expected == NOT_SAFE, "{}", said.longer);
        }
    }
}

/// The cases ADR 10915 keeps apart and none of the eighteen is: each in its own words.
#[test]
fn a_cut_file_a_gap_and_a_short_range_are_three_things() {
    let whole = file!("13-time-stamped.pdf");
    let alone = file!("self-made.pdf");
    let mut spoiled = alone.to_vec();
    let value = spoiled
        .windows(11)
        .position(|window| window == b"/Contents <")
        .expect("it is signed")
        + 11;
    spoiled[value..value + 40].fill(b'0');
    for (bytes, expected) in [
        (
            whole[..whole.len() - 3].to_vec(),
            "Do not rely on this: the file ends before what Signer One signed does.",
        ),
        (
            alone[..alone.len() - 40].to_vec(),
            "Do not rely on this: the file ends before what Signer Selfmade signed does.",
        ),
        (
            file!("amount-left-out-of-the-range.pdf").to_vec(),
            "Do not rely on this: the signature of Signer Selfmade leaves part of the file out.",
        ),
        (
            file!("range-stops-inside-its-save.pdf").to_vec(),
            "Do not rely on this: the signature of Signer Selfmade stops before the end of what was \
             saved with it.",
        ),
        (
            file!("certificate-for-another-task.pdf").to_vec(),
            "Do not rely on this: the certificate of Signer Othertask was not issued for signing \
             documents.",
        ),
        (
            spoiled,
            "The signature cannot be confirmed: the signature of the signer cannot be read.",
        ),
    ] {
        assert_eq!(sentence(&bytes, Trusts::TheRoot), expected);
    }
}

/// A print waits for a word where the page is no longer what was signed and what was signed can be shown;
/// not where nothing came after, where only what is allowed did, and where nobody knows what was signed.
#[test]
fn a_print_waits_where_the_document_is_not_what_was_signed_any_more() {
    let asked = |bytes| {
        let facts = opened(bytes, Trusts::TheRoot)
            .facts(DOCUMENT)
            .expect("it is open");
        on_paper::before_printing(&facts).map(|saying| saying.sentence)
    };
    assert_eq!(
        asked(file!("05-valid-then-page-text-replaced.pdf")).as_deref(),
        Some("Nothing is printed yet: this is not what Signer One signed any more.")
    );
    for unasked in [
        file!("01-three-valid.pdf"),
        file!("02-three-invalid.pdf"),
        file!("06-certified-form-filled-then-approved.pdf"),
        file!("17-empty-signature-field.pdf"),
    ] {
        assert_eq!(asked(unasked), None);
    }
}

/// Only a signature that fits offers what was signed, and it is the one the sentence says is whole.
#[test]
fn what_was_signed_is_offered_only_where_it_is_known() {
    let shown = |bytes| {
        let (line, signed) = line(bytes, Trusts::TheRoot);
        let place = line?
            .acts
            .into_iter()
            .flatten()
            .find_map(|act| match act.does {
                ActDoes::Reply(Reply::ShowSigned(place)) => Some(place),
                _ => None,
            })?;
        let by = signed.into_iter().find(|by| by.place == place)?;
        assert!(by.fits());
        by.name
    };
    let named = |name: &str| Some(viewer_core::SignedName::Certificate(name.to_owned()));
    let one = named("Signer One");
    assert_eq!(shown(file!("02-three-invalid.pdf")), None);
    assert_eq!(
        shown(file!("03-first-valid-second-and-third-broken.pdf")),
        one
    );
    assert_eq!(shown(file!("05-valid-then-page-text-replaced.pdf")), one);
    assert_eq!(
        shown(file!("18-second-signature-taken-out.pdf")),
        named("Signer Two")
    );
    assert_eq!(shown(file!("amount-left-out-of-the-range.pdf")), None);
}

/// Each signature has its own entry, whose first words are the result and the reason in the line's
/// words, and what else was found stands first among the facts.
#[test]
fn an_entry_gives_the_same_reason_as_the_line() {
    let entries = |bytes, trusts| {
        let viewer = opened(bytes, trusts);
        let report = viewer.report(DOCUMENT).expect("it was made");
        let facts = viewer.facts(DOCUMENT).expect("it is open");
        told::entries("a.pdf", &report, &facts)
    };
    let one = &entries(
        file!("07-certified-no-changes-then-text-replaced.pdf"),
        Trusts::Nobody,
    )[0];
    assert!(
        one.words.starts_with(
            "Do not rely on this: something was changed that Signer One did not allow."
        ),
        "{}",
        one.words
    );
    assert_eq!(
        one.details[0],
        "Cannot be confirmed: nobody you trust vouches for the certificate of Signer One."
    );
    let empty = entries(file!("17-empty-signature-field.pdf"), Trusts::Nobody);
    assert_eq!(
        empty[0].line.as_ref().map(|line| line.sentence.as_str()),
        Some("A place for a signature is still empty.")
    );
}

/// The tab that shows what was signed says so, and one whose signature does not fit does not claim it.
#[test]
fn a_tab_that_shows_what_was_signed_says_so() {
    const SHOWN: DocumentId = DocumentId(2);
    for (bytes, expected) in [
        (
            file!("05-valid-then-page-text-replaced.pdf"),
            "This is what Signer One signed, dated 28 December 2026. It can be read and not changed.",
        ),
        (
            file!("02-three-invalid.pdf"),
            "This is the part of the file the signature of Signer One is for. The two do not fit, so it \
             may not be what was signed.",
        ),
    ] {
        let mut viewer = opened(bytes, Trusts::TheRoot);
        viewer
            .handle(Command::OpenSignedRevision {
                id: SHOWN,
                of: DOCUMENT,
                signature: 0,
            })
            .into_iter()
            .for_each(drop);
        let facts = viewer.facts(SHOWN).expect("it opened");
        assert_eq!(about::document(&facts)[0].sentence, expected);
    }
}

/// A file cut inside its last save opens as the save before it, where nobody had signed (§7.5.6). It says
/// so: that the signature is missing is what its reader has to know.
#[test]
fn a_file_cut_inside_its_last_save_says_so() {
    let first = |bytes: &[u8]| {
        let viewer = opened(bytes, Trusts::TheRoot);
        let facts = viewer.facts(DOCUMENT).expect("it is open");
        about::document(&facts).remove(0)
    };
    let whole = file!("13-time-stamped.pdf");
    for cut in [30, 400, 5_000] {
        let said = first(&whole[..whole.len() - cut]);
        assert_eq!(said.subject, Subject::Damage, "cut by {cut}");
        assert_eq!(
            said.sentence,
            "The end of this file is missing. What was added to it last, such as a signature, is not \
             shown."
        );
    }
    assert_eq!(first(whole).subject, Subject::Signatures);
}

/// What a change does is told by what stands in the file (ADR 10926): what was signed stays whole, under a
/// certifying signature only what Table 257's level allows leaves it standing, and where no signature
/// fits there is none to spoil.
#[test]
fn what_a_change_does_is_told_by_the_signatures() {
    let told = |bytes: &[u8]| {
        let viewer = opened(bytes, Trusts::Nobody);
        let facts = viewer.facts(DOCUMENT).expect("it is open");
        about::changed_after_signing(&facts).map(|saying| saying.sentence)
    };
    for (bytes, expected) in [
        (
            file!("13-time-stamped.pdf"),
            Some(
                "You changed a document Signer One signed. What they signed stays whole, and others \
                 will see that something was changed after it.",
            ),
        ),
        (
            file!("01-three-valid.pdf"),
            Some(
                "You changed a document Signer One, Signer Two and Signer Three signed. What they signed \
                 stays whole, and others will see that something was changed after it.",
            ),
        ),
        // Only the first of these fits the file.
        (
            file!("03-first-valid-second-and-third-broken.pdf"),
            Some(
                "You changed a document Signer One signed. What they signed stays whole, and others \
                 will see that something was changed after it.",
            ),
        ),
        (file!("02-three-invalid.pdf"), None),
        (file!("17-empty-signature-field.pdf"), None),
        (
            file!("07-certified-no-changes-then-text-replaced.pdf"),
            Some(
                "Signer One allows no change to this document. If you save yours, their signature does \
                 not hold any more.",
            ),
        ),
        (
            file!("08-certified-comments-allowed-comment-covers-the-amount.pdf"),
            Some(
                "Signer One allows only filling in, signing and comments. If you save another change, \
                 their signature does not hold any more.",
            ),
        ),
    ] {
        assert_eq!(told(bytes).as_deref(), expected);
    }
}

/// A signature on the page is found under the pointer, each at its own place, and nothing beside it is
/// taken for one (ISO 32000-2 §12.7.5.5).
#[test]
fn a_signature_on_the_page_is_known_by_its_place() {
    use viewer_core::Holding;
    let viewer = opened(file!("01-three-valid.pdf"), Trusts::Nobody);
    let signed = viewer
        .facts(DOCUMENT)
        .and_then(|facts| facts.signatures)
        .expect("the report was made");
    let mut seen = Vec::new();
    for y in 0..400_u16 {
        let found = viewer.signature(Holding::At((120.0, f32::from(y))));
        if let Some(place) = found
            && seen.last() != Some(&place)
        {
            seen.push(place);
        }
    }
    // One, Two and Three stand one below the other.
    let names: Vec<_> = seen
        .iter()
        .filter_map(|place| signed.iter().find(|by| by.place == *place))
        .map(|by| by.name.clone())
        .collect();
    let called = |name: &str| Some(viewer_core::SignedName::Certificate(name.to_owned()));
    assert_eq!(
        names,
        ["Signer One", "Signer Two", "Signer Three"].map(called)
    );
}

/// The clean copy of `bytes`, with nothing ticked.
fn clean_copy(bytes: &[u8]) -> Vec<u8> {
    use pdf_transform::clean::{CleanPlan, Without};
    use pdf_transform::{Budget, MemorySinks, Plan, Policy, Source, apply};
    let sinks = MemorySinks::new();
    apply(
        &Plan::Clean(CleanPlan {
            source: 0,
            names: "copy.pdf".parse().expect("a name"),
            without: Without::default(),
        }),
        &[Source::new(bytes.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the copy is made");
    sinks.into_outputs().pop().expect("one file is written").1
}

/// The clean copy of a signed file has no signature, as the dialogue says beforehand, so nothing is said of
/// one: neither that it holds nor that it is broken, nor that one was taken out (ISO 32000-2 §12.8.1; ADRs
/// 11329, 11338).
#[test]
fn a_clean_copy_of_a_signed_file_says_nothing_of_signatures() {
    for bytes in [
        file!("01-three-valid.pdf"),
        file!("02-three-invalid.pdf"),
        file!("07-certified-no-changes-then-text-replaced.pdf"),
        file!("14-long-term-with-document-time-stamp.pdf"),
        file!("18-second-signature-taken-out.pdf"),
    ] {
        assert!(viewer_host::clean::is_signed(&opened(
            bytes,
            Trusts::Nobody
        )));
        let copy = clean_copy(bytes);
        let viewer = opened(&copy, Trusts::Nobody);
        assert!(!viewer_host::clean::is_signed(&viewer));
        let facts = viewer.facts(DOCUMENT).unwrap_or_default();
        assert_eq!(facts.signatures.as_deref().unwrap_or_default(), []);
        let of_signatures = [Subject::Signatures, Subject::SignedAndChanged];
        assert!(
            about::document(&facts)
                .iter()
                .all(|saying| !of_signatures.contains(&saying.subject))
        );
        assert_eq!(viewer.states_of(DOCUMENT), 1);
        // The fields went with their signatures and the boxes that showed them (ADR 11519).
        assert_eq!(facts.places_to_sign, 0);
    }
}

/// A save's state and a signature's are opened the same way, to be read and not changed (ADRs 10906,
/// 11332). `README.md`: the file was made, signed, and a comment was added, each in a save of its own.
#[test]
fn the_state_a_save_left_is_told_for_what_it_is() {
    let bytes = file!("16-valid-then-comment-added.pdf");
    let once = DocumentId(2);
    let first_line = |command: Command| {
        let mut viewer = opened(bytes, Trusts::TheRoot);
        viewer.handle(command).into_iter().for_each(drop);
        viewer.handle(Command::Report).into_iter().for_each(drop);
        let refused = viewer
            .handle(Command::Save)
            .into_iter()
            .any(|event| matches!(event, viewer_core::Event::Refused { .. }));
        assert!(refused, "it can be read and not changed");
        let facts = viewer.facts(once).expect("it is open");
        about::document(&facts)
            .into_iter()
            .find(|saying| saying.subject == Subject::Signatures)
            .map(|saying| saying.sentence)
    };
    let left_by = |state| {
        first_line(Command::OpenEarlierState {
            id: once,
            of: DOCUMENT,
            state,
        })
    };
    assert_eq!(opened(bytes, Trusts::Nobody).states_of(DOCUMENT), 3);
    assert_eq!(left_by(0), None, "nobody had signed yet");
    assert_eq!(
        left_by(1).as_deref(),
        Some("Signed by Signer One. You see what was signed.")
    );
    assert_eq!(left_by(2), Some(sentence(bytes, Trusts::TheRoot)));
    // The same bytes, asked for as what the signature is for.
    assert_eq!(
        first_line(Command::OpenSignedRevision {
            id: once,
            of: DOCUMENT,
            signature: 0,
        })
        .as_deref(),
        Some(
            "This is what Signer One signed, dated 28 December 2026. It can be read and not changed."
        )
    );
}
