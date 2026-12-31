//! What ADR 11307 asks of the entries, held: one for each thing, the short answer no stronger than the
//! facts, and every fact there.

use pdf_syntax::Date;
use viewer_core::{
    Command, DocumentId, Facts, Finding, Outcome, SignedBy, SignedName, Since, Told, Topic, Word,
};
use viewer_seat::Seat;

use super::super::kept::{self, Notice};
use super::super::{Messages, about};
use super::{entries, keep, of_a_page, written};

const ONE: DocumentId = DocumentId(1);

fn by(name: &str, findings: &[Finding]) -> SignedBy {
    SignedBy {
        place: 0,
        name: Some(SignedName::Certificate(name.to_owned())),
        typed: None,
        certificate: None,
        at: Date::parse("D:20210303140500Z"),
        allows: None,
        since: Since::Nothing,
        vouched_for: findings.is_empty(),
        findings: findings.to_vec(),
    }
}

fn told(topic: Topic, notes: &[&str]) -> Told {
    Told {
        topic,
        notes: notes.iter().map(|note| (*note).to_owned()).collect(),
    }
}

fn signed(by: SignedBy) -> Told {
    told(
        Topic::Signature {
            by,
            word: Word::Signer,
        },
        &["that signature is so (ISO 32000-2 §12.8.1)"],
    )
}

fn sentence(notice: &Notice) -> &str {
    notice
        .line
        .as_ref()
        .map_or("", |line| line.sentence.as_str())
}

/// Two signatures are two entries, what is said of both stands once behind them, and the entry of the one
/// the line above the page speaks of is where that line's button leads.
#[test]
fn a_signature_is_one_entry() {
    let people = [by("Ada", &[]), by("Ben", &[Finding::Altered])];
    let facts = Facts {
        signatures: Some(people.to_vec()),
        ..Facts::default()
    };
    let common = |authority_named| Topic::AllSignatures { authority_named };
    let report = [
        told(common(false), &["one may be missing"]),
        signed(people[0].clone()),
        signed(people[1].clone()),
        told(common(true), &["all were asked"]),
    ];
    let entries = entries("a.pdf", &report, &facts);
    let sentences: Vec<&str> = entries.iter().map(sentence).collect();
    assert_eq!(
        sentences,
        [
            "Signed by Ada, dated 3 March 2021 at 14:05 UTC.",
            "Signed in the name of Ben, dated 3 March 2021 at 14:05 UTC.",
            "What can be known of these 2 signatures.",
        ]
    );
    assert_eq!(entries[1].details, ["That signature is so."]);
    assert_eq!(
        entries[2].details,
        ["One may be missing.", "All were asked."]
    );
    let line = about::document(&facts).remove(0).sentence;
    let led_to: Vec<bool> = entries.iter().map(|entry| entry.is_about(&line)).collect();
    assert_eq!(led_to, [false, true, false]);
}

/// The short part says the result every finding has, says that a signature is confirmed only where
/// nothing was found, and never calls one valid.
#[test]
fn no_short_answer_is_stronger_than_the_facts() {
    let mut every: Vec<Vec<Finding>> = Finding::EVERY.iter().map(|one| vec![*one]).collect();
    every.push(Vec::new());
    for findings in every {
        for word in [Word::Signer, Word::TimeStamp, Word::Rights] {
            let by = by("Ada", &findings);
            let (outcome, fits) = (by.outcome(), by.fits());
            let topic = Topic::Signature { by, word };
            let entry = entries("a.pdf", &[told(topic, &["a fact"])], &Facts::default()).remove(0);
            let short = format!("{} {}", sentence(&entry), entry.words);
            let of_a_person = word == Word::Signer;
            if of_a_person {
                let result = match outcome {
                    Outcome::Confirmed => "Confirmed.",
                    Outcome::CannotBeConfirmed => "Cannot be confirmed: ",
                    Outcome::DoNotRely => "Do not rely on this: ",
                };
                assert!(entry.words.starts_with(result), "{short}");
            }
            if !fits {
                assert!(!short.contains("It fits the file"), "{short}");
                assert!(!short.contains("Unchanged"), "{short}");
            }
            assert_eq!(
                short.contains("Signed by"),
                outcome == Outcome::Confirmed && of_a_person,
                "{short}"
            );
            assert_eq!(short.contains("nobody's signature"), !of_a_person);
            assert!(!short.to_lowercase().contains("valid"), "{short}");
        }
    }
}

/// A date is written in the time of the place it states, and one with no such month not at all.
#[test]
fn a_date_is_written_as_a_person_writes_it() {
    let date = |text| Date::parse(text).and_then(written);
    assert_eq!(
        date("D:20211224093007+02'30").as_deref(),
        Some("24 December 2021 at 09:30 (UTC+02:30)")
    );
    assert_eq!(
        date("D:20210101120000-01'00").as_deref(),
        Some("1 January 2021 at 12:00 (UTC-01:00)")
    );
    assert_eq!(date("D:2021").as_deref(), Some("1 January 2021 at 00:00"));
    let none = Date {
        month: 0,
        ..Date::parse("D:2021").expect("a date")
    };
    assert_eq!(written(none), None);
}

/// The report of a signed file whole: every fact the terminal prints is in one entry, in the words of a
/// window, and no two entries are the same.
#[test]
fn every_fact_of_a_report_is_kept() {
    let bytes =
        include_bytes!("../../../../viewer-core/tests/fixtures/current_crl_report/current.pdf");
    let mut viewer = Seat::here(400, 400, 1.0);
    let opened = viewer.handle(Command::Open {
        id: ONE,
        bytes: bytes.to_vec().into(),
        password: None,
        fragment: None,
    });
    drop(opened);
    let notes: Vec<String> = viewer
        .handle(Command::Report)
        .into_iter()
        .filter_map(|event| match event {
            viewer_core::Event::Reported {
                page: None, notes, ..
            } => Some(notes),
            _ => None,
        })
        .flatten()
        .collect();
    let report = viewer.report(ONE).expect("it was made");
    let cut: Vec<&String> = report.iter().flat_map(|told| &told.notes).collect();
    assert_eq!(cut, notes.iter().collect::<Vec<_>>());
    keep(&viewer, ONE, "every-fact.pdf", &notes);
    let kept = kept::so_far();
    let mine: Vec<&Notice> = kept
        .newest_first()
        .filter(|notice| {
            notice
                .line
                .as_ref()
                .is_some_and(|line| line.document == "every-fact.pdf")
        })
        .collect();
    assert!(sentence(mine[0]).starts_with("Signed in the name of "));
    assert!(sentence(mine[1]).starts_with("What can be known of this"));
    for fact in crate::plain::sentences(&notes) {
        assert_eq!(
            mine.iter()
                .filter(|entry| entry.details.contains(&fact))
                .count(),
            1,
            "{fact}"
        );
    }
    // The line above the page that speaks of the signature is no second entry.
    let facts = viewer.facts(ONE).expect("it is open");
    let mut messages = Messages::default();
    for saying in about::document(&facts) {
        messages.raise(Some(ONE), "every-fact.pdf", saying);
    }
    let lines = kept::so_far()
        .newest_first()
        .filter(|notice| sentence(notice).starts_with("Unchanged since it was signed"))
        .filter(|notice| {
            let line = notice.line.as_ref();
            line.is_some_and(|line| line.document == "every-fact.pdf")
        })
        .count();
    assert_eq!(lines, 0);
}

/// A page's line has its facts beneath it, and what was only mended warns nobody and is kept.
#[test]
fn a_page_is_one_entry_and_a_repair_another() {
    let repair = "a number was wrong and is shown as this reader repaired it".to_owned();
    assert!(viewer_core::is_a_repair(&repair));
    assert_eq!(
        of_a_page("mended.pdf", 4, std::slice::from_ref(&repair)),
        None
    );
    let saying = of_a_page(
        "mended.pdf",
        4,
        &[repair, "a picture was left out".to_owned()],
    );
    assert_eq!(
        saying.map(|saying| saying.details),
        Some(vec!["A picture was left out.".to_owned()])
    );
    let kept = kept::so_far();
    let mended: Vec<&Notice> = kept
        .newest_first()
        .filter(|notice| sentence(notice).starts_with("Page 5 is not written"))
        .collect();
    assert_eq!(mended.len(), 1, "the same report made anew is one entry");
    assert_eq!(mended[0].times, 1);
}
