//! What ADR 10759 asks of the lines, held: the order, the once, nothing before page one, and that
//! nothing is lost.

use std::time::{Duration, Instant, SystemTime};

use pdf_model::restriction::Operation;
use pdf_transform::redact::{Account, Obstacle, Still, Taken, Where};
use viewer_core::{
    Allows, Command, Damage, Day, DocumentId, Facts, Finding, IssuersAnswered, Outcome, RotateView,
    ShownAsSigned, SignedBy, SignedName, Since,
};

use super::kept::{Kept, Line, MOST_KEPT, Notice, ago, so_far};
use super::room::{Change, Room, moves_the_page, scrolls};
use crate::clean::Copying;
use crate::errand::ending::{Made as MadeBy, Written};
use crate::saving::{Landed, Whither};

use super::{A_MOMENT, ActDoes, Kind, Messages, STANDS_FOR, Saying, Subject, about};

const ONE: DocumentId = DocumentId(1);
const TWO: DocumentId = DocumentId(2);

/// Lines of a document whose page one was seen.
fn seen() -> Messages {
    let mut messages = Messages::default();
    messages.page_seen(ONE);
    messages
}

fn raise(messages: &mut Messages, saying: Saying) -> bool {
    messages.raise(Some(ONE), "letter.pdf", saying)
}

fn subjects(messages: &Messages, document: DocumentId) -> Vec<Subject> {
    messages
        .all(document)
        .iter()
        .map(|message| message.saying.subject)
        .collect()
}

/// A signature that says `name`, with `findings` against it.
fn by(name: Option<SignedName>, findings: Vec<Finding>) -> SignedBy {
    SignedBy {
        place: 0,
        name,
        typed: None,
        certificate: None,
        at: None,
        allows: None,
        since: if findings.contains(&Finding::Changed) {
            Since::Found
        } else {
            Since::Nothing
        },
        vouched_for: findings.is_empty(),
        findings,
    }
}

fn certified(name: &str, findings: Vec<Finding>) -> SignedBy {
    by(Some(SignedName::Certificate(name.to_owned())), findings)
}

fn with(signatures: Vec<SignedBy>) -> Facts {
    Facts {
        signatures: Some(signatures),
        ..Facts::default()
    }
}

/// Every finding there is, those with a day also with one, and none.
fn all_findings() -> Vec<Vec<Finding>> {
    let day = Some(Day {
        year: 2026,
        month: 6,
        day: 1,
    });
    let mut all: Vec<Vec<Finding>> = Finding::EVERY.iter().map(|one| vec![*one]).collect();
    all.extend([
        vec![Finding::Withdrawn {
            from: day,
            own: false,
        }],
        vec![Finding::RanOut { on: day }],
        Vec::new(),
    ]);
    all
}

/// What is said when a signed file is changed for the first time, for everything a signer may allow.
fn every_word_at_the_first_change() -> Vec<Saying> {
    let mut all = Vec::new();
    for allows in [
        None,
        Some(Allows::Nothing),
        Some(Allows::FillingIn),
        Some(Allows::Comments),
    ] {
        for one in [certified("Anna Berg", Vec::new()), by(None, Vec::new())] {
            all.extend(about::changed_after_signing(&with(vec![SignedBy {
                allows,
                ..one
            }])));
        }
    }
    all
}

/// A finished clean copy with `left` still in it.
fn clean() -> Copying {
    Copying::Clean(crate::clean::Without::default())
}

fn made(left: &[&str]) -> crate::clean::Made {
    crate::clean::Made {
        bytes: vec![0; 1200],
        before: 5_200_000,
        left: left.iter().map(|&left| left.to_owned()).collect(),
        stay: Vec::new(),
        files: left.len(),
        signatures: left.len(),
    }
}

/// When an issuer's answer is of, 1 December 2026, and when its next one comes, 30 January 2027.
const LISTED: i64 = 1_796_132_292;
const NEXT_LIST: i64 = 1_801_316_352;

/// What is said of asking the issuers of certificates.
fn everything_of_the_issuers() -> Vec<Saying> {
    let mut all = vec![
        about::issuers_asked(),
        about::issuers_not_asked(true),
        about::issuers_not_asked(false),
    ];
    for findings in all_findings() {
        for (answered, silent, issued) in [(1, 0, 1), (1, 0, 0), (0, 1, 0), (1, 1, 1), (1, 1, 0)] {
            for kept_until in [None, Some(NEXT_LIST)] {
                let reached = crate::issuers::Reached {
                    answered,
                    silent,
                    issued,
                    kept_until,
                };
                for issuers_answered in
                    [None, Some((LISTED, None)), Some((LISTED, Some(NEXT_LIST)))]
                {
                    let facts = Facts {
                        issuers_answered: issuers_answered
                            .map(|(from, until)| IssuersAnswered { from, until }),
                        ..with(vec![by(None, findings.clone())])
                    };
                    let said = [
                        about::signatures(&facts),
                        about::issuers_reached(&facts, reached),
                    ];
                    for saying in said.into_iter().flatten() {
                        if !all.contains(&saying) {
                            all.push(saying);
                        }
                    }
                }
            }
        }
    }
    all
}

/// What is said of the copies the worker makes, and of the new file without what was marked.
fn of_the_copies() -> Vec<Saying> {
    let plain = Account::default();
    let taken: Vec<_> = (1..=1200)
        .map(|page| Taken {
            page,
            places: 3,
            ..Taken::default()
        })
        .collect();
    let elsewhere = |place| Still {
        place,
        words: vec!["Miller".to_owned()],
    };
    let still = Account {
        taken: taken.clone(),
        sought: Some(1),
        still: vec![elsewhere(Where::ScreenReader), elsewhere(Where::Files)],
        ..Account::default()
    };
    let unread = Account {
        taken,
        sought: Some(1),
        unread: 12,
        ..Account::default()
    };
    let refused = Account {
        kept: vec![(1204, Obstacle::Part)],
        ..Account::default()
    };
    let file = |name: &str, made| Written {
        path: std::path::PathBuf::from("/home/a").join(name),
        bytes: 1_200_000,
        before: None,
        made,
    };
    vec![
        about::copy_begun(&clean()),
        about::copy_stopped(&clean()),
        about::copy_made(
            &clean(),
            &file("letter.clean.pdf", MadeBy::Plain),
            &made(&[]),
            &plain,
        ),
        about::copy_made(
            &clean(),
            &file("letter.clean.pdf", MadeBy::Plain),
            &made(&["2 note(s)"]),
            &plain,
        ),
        about::copy_made(
            &clean(),
            &file("letter.clean.pdf", MadeBy::Plain),
            &crate::clean::Made {
                stay: vec!["3 that the file holds no picture of".to_owned()],
                ..made(&[])
            },
            &plain,
        ),
        about::copy_made(
            &Copying::Unlocked,
            &file("letter.pdf", MadeBy::Plain),
            &made(&[]),
            &plain,
        ),
        about::copy_made(
            &Copying::BlackedOut,
            &file("letter.pdf", MadeBy::BlackedOut),
            &made(&[]),
            &plain,
        ),
        about::copy_made(
            &Copying::BlackedOut,
            &file("letter.pdf", MadeBy::BlackedOut),
            &made(&[]),
            &still,
        ),
        about::copy_made(
            &Copying::BlackedOut,
            &file("letter.pdf", MadeBy::BlackedOut),
            &made(&[]),
            &unread,
        ),
        super::taken_out::not_done(&refused),
        about::no_copy(&clean(), "the disk is full"),
    ]
}

/// Every saying there is, each once or in its several wordings.
fn every_saying() -> Vec<Saying> {
    let mut facts: Vec<Facts> = Vec::new();
    for findings in all_findings() {
        for name in [
            Some(SignedName::Certificate("Anna Berg".to_owned())),
            Some(SignedName::File("Anna Berg".to_owned())),
            None,
        ] {
            let one = by(name, findings.clone());
            facts.push(with(vec![one.clone()]));
            facts.push(with(vec![certified("Carl Dahl", Vec::new()), one.clone()]));
            facts.push(with(vec![one.clone(), one]));
        }
    }
    facts.push(Facts {
        places_to_sign: 2,
        ..with(vec![certified("Anna Berg", Vec::new())])
    });
    facts.extend([true, false].map(|holds| Facts {
        shown_as_signed: Some(ShownAsSigned {
            name: None,
            at: None,
            holds,
        }),
        ..Facts::default()
    }));
    facts.extend([1, 3].map(|files_inside| Facts {
        files_inside,
        ..Facts::default()
    }));
    facts.push(Facts {
        damage: Damage::Mended,
        withheld: vec![Operation::Print],
        ..Facts::default()
    });
    facts.push(Facts {
        damage: Damage::PartsLost,
        pages_in_a_guessed_order: true,
        asks_for_more: true,
        builds_its_own_pages: true,
        withheld: vec![Operation::Print, Operation::Extract, Operation::Modify],
        to_fill_in: true,
        ..Facts::default()
    });
    let notes = ["§9.6.5.4: a long word about it".to_owned()];
    let mut all: Vec<Saying> = facts.iter().flat_map(about::document).collect();
    all.extend(every_word_at_the_first_change());
    all.extend(everything_of_the_issuers());
    all.push(about::checking());
    all.extend(of_the_copies());
    all.extend([
        about::not_opened("letter.pdf", "no header"),
        about::no_pages(),
        about::page_differs(2, &notes),
        about::not_allowed(&notes),
        about::done_anyway(&notes),
        about::written(Ok("saved as letter.edited.pdf")),
        about::written(Err("the disk is full")),
        about::slow(Some(2)),
        about::slow(None),
        about::slow_to_read(true),
        about::slower_way("page 3 on the processor"),
        about::only_the_view_is_turned("Only the view is turned, and the file stays as it is."),
        about::helper_missing("the sound helper was not found"),
        about::where_to_save(),
        about::earlier_text(),
        about::not_kept(),
        about::left_unsaved(
            "Two changes made an hour ago were not saved.".to_owned(),
            "words".to_owned(),
            Some("Put Them Back"),
        ),
        about::left_unsaved(
            "Two changes made an hour ago were not saved.".to_owned(),
            "words".to_owned(),
            None,
        ),
    ]);
    all.extend(
        [
            Whither::Into,
            Whither::Beside(None),
            Whither::Beside(Some("it has another name".to_owned())),
        ]
        .map(|whither| {
            about::landed(&Landed {
                path: "letter.pdf".into(),
                length: 7,
                whither,
                stands: None,
            })
        }),
    );
    all
}

/// The line that needs an answer stands first, then what was just done, then what may be wrong, then
/// what can be done, whatever order they came in.
#[test]
fn what_needs_an_answer_stands_first() {
    let mut messages = seen();
    let mut sayings = every_saying();
    sayings.reverse();
    for saying in sayings {
        raise(&mut messages, saying);
    }
    let shown = messages.all(ONE);
    let kinds: Vec<Kind> = shown
        .iter()
        // It has a place of its own; see `that_an_issuer_is_asked_stands_before_the_warning_it_was_asked_from`.
        .filter(|message| message.saying != about::issuers_asked())
        .map(|message| message.saying.kind)
        .collect();
    assert!(kinds.is_sorted(), "{kinds:?}");
    for kind in Kind::ALL {
        assert!(kinds.contains(&kind), "no line of the kind {kind:?}");
    }
    let front = messages.front(ONE).expect("a line stands");
    assert_eq!(front.message.saying.subject, Subject::SlowPage);
    assert_eq!(front.more, shown.len() - 1);
    assert_eq!(front.more_words(), Some(format!("{} more", front.more)));
}

/// A damaged file, a signature and a form are said once for each document, hidden or not; a second
/// document has its own.
#[test]
fn a_sentence_is_said_once_for_a_document() {
    let facts = Facts {
        damage: Damage::Mended,
        to_fill_in: true,
        ..Facts::default()
    };
    let mut messages = seen();
    messages.page_seen(TWO);
    for saying in about::document(&facts) {
        assert!(raise(&mut messages, saying));
    }
    let number = messages.front(ONE).expect("a line stands").message.number;
    messages.hide(number);
    for saying in about::document(&facts) {
        assert!(!raise(&mut messages, saying), "it was said before");
    }
    assert_eq!(subjects(&messages, ONE), [Subject::Fields]);
    assert_eq!(messages.all(TWO), Vec::<&super::Message>::new());
    assert!(messages.raise(Some(TWO), "other.pdf", about::document(&facts).remove(0)));
    // Another file under the same number is another document.
    messages.forget(ONE);
    messages.page_seen(ONE);
    for saying in about::document(&facts) {
        assert!(raise(&mut messages, saying));
    }
    assert_eq!(subjects(&messages, ONE), [Subject::Damage, Subject::Fields]);
}

/// The answer to something a person did comes each time they do it, one line at a time.
#[test]
fn a_second_save_is_answered_too() {
    let mut messages = seen();
    assert!(raise(&mut messages, about::written(Ok("saved"))));
    assert!(raise(&mut messages, about::written(Ok("saved again"))));
    assert_eq!(subjects(&messages, ONE), [Subject::Saved]);
}

/// Nothing stands before page one is seen, and it stands then.
#[test]
fn nothing_stands_before_page_one_is_seen() {
    let mut messages = Messages::default();
    messages.expect(ONE, true);
    raise(&mut messages, about::page_differs(0, &[]));
    assert!(messages.front(ONE).is_none());
    assert!(messages.wants_room(ONE), "but its row is kept");
    messages.page_seen(ONE);
    assert!(messages.front(ONE).is_some());
}

/// A file that does not open has no page one, so its line waits for none.
#[test]
fn a_file_that_did_not_open_is_said_at_once() {
    let mut messages = Messages::default();
    messages.raise(None, "", about::not_opened("letter.pdf", "no header"));
    assert!(messages.front(ONE).is_some());
}

/// A line for something done goes after eight seconds in front, is kept while the pointer or the
/// keyboard is on it, and then has its time again.
#[test]
fn a_line_for_something_done_goes_after_eight_seconds() {
    let mut messages = seen();
    let start = Instant::now();
    raise(&mut messages, about::written(Ok("saved")));
    let look = messages.look(ONE, start);
    assert_eq!((look.changed, look.again), (false, Some(STANDS_FOR)));
    let almost = start + Duration::from_millis(7999);
    assert_eq!(
        messages.look(ONE, almost).again,
        Some(Duration::from_millis(1))
    );
    messages.hold(true);
    let long_after = start + STANDS_FOR * 10;
    assert_eq!(messages.look(ONE, long_after).again, None);
    assert!(messages.front(ONE).is_some(), "it is held");
    messages.hold(false);
    assert_eq!(messages.look(ONE, long_after).again, Some(STANDS_FOR));
    let look = messages.look(ONE, long_after + STANDS_FOR);
    assert_eq!((look.changed, look.again), (true, None));
    assert!(messages.front(ONE).is_none());
}

/// *Saved.* is seen though the form's line stood there before it, and that line is back afterwards.
#[test]
fn what_was_just_done_is_seen_before_a_hint() {
    let mut messages = seen();
    let start = Instant::now();
    let form = Facts {
        to_fill_in: true,
        ..Facts::default()
    };
    for saying in about::document(&form) {
        raise(&mut messages, saying);
    }
    raise(&mut messages, about::written(Ok("saved")));
    let subject = |messages: &Messages| {
        messages
            .front(ONE)
            .map(|front| front.message.saying.subject)
    };
    assert_eq!(subject(&messages), Some(Subject::Saved));
    messages.look(ONE, start);
    messages.look(ONE, start + STANDS_FOR);
    assert_eq!(subject(&messages), Some(Subject::Fields));
}

/// A line for something done that waits behind another has not been read, so its time has not begun.
#[test]
fn a_line_nobody_saw_does_not_go() {
    let mut messages = seen();
    let start = Instant::now();
    raise(&mut messages, about::written(Ok("saved")));
    raise(&mut messages, about::slow(None));
    assert_eq!(messages.look(ONE, start).again, None);
    let later = start + STANDS_FOR * 2;
    assert_eq!(messages.look(ONE, later).again, None);
    let number = messages.front(ONE).expect("a line stands").message.number;
    messages.hide(number);
    assert_eq!(messages.look(ONE, later).again, Some(STANDS_FOR));
}

/// Lines of the other kinds stand until they are hidden.
#[test]
fn a_warning_does_not_go_by_itself() {
    for saying in every_saying() {
        if saying.kind == Kind::Done {
            continue;
        }
        let mut messages = seen();
        raise(&mut messages, saying);
        assert_eq!(messages.look(ONE, Instant::now()).again, None);
    }
}

/// A page that is there after all is no question any more.
#[test]
fn a_slow_page_that_came_is_withdrawn() {
    let mut messages = seen();
    raise(&mut messages, about::slow(Some(4)));
    let before = messages.changes();
    messages.withdraw(Some(ONE), Subject::SlowPage);
    assert!(messages.front(ONE).is_none());
    assert_ne!(before, messages.changes());
    assert!(
        raise(&mut messages, about::slow(Some(5))),
        "the next one is said"
    );
}

/// Every line is in *Notices* with its sentence, its document, its time and its longer words, also
/// where it was hidden and where it never stood; and so is a line of the terminal.
#[test]
fn nothing_is_lost() {
    let mut messages = Messages::default();
    let begun = SystemTime::now();
    // That signatures are being checked is there by the sentence the check began with (`told::keep`).
    let sayings: Vec<Saying> = every_saying()
        .into_iter()
        .filter(|saying| saying.subject != Subject::Checking)
        .collect();
    for (at, saying) in sayings.iter().enumerate() {
        // Each of a document of its own, so that each is new.
        let document = DocumentId(100 + at as u64);
        messages.raise(Some(document), "kept.pdf", saying.clone());
        messages.forget(document);
    }
    super::kept::printed("note: nothing_is_lost on the terminal");
    let kept = so_far();
    for saying in &sayings {
        assert!(
            !saying.longer.is_empty(),
            "{} has no longer words",
            saying.sentence
        );
        assert!(
            kept.newest_first().any(|notice| {
                notice.words == saying.longer
                    && notice.at >= begun
                    && notice.line.as_ref().is_some_and(|line| {
                        line.sentence == saying.sentence && line.document == "kept.pdf"
                    })
            }),
            "{} is lost",
            saying.sentence
        );
    }
    assert!(
        kept.newest_first()
            .any(|notice| notice.words == "nothing_is_lost on the terminal"),
        "without the mark for whoever reads the terminal"
    );
}

/// The list is bounded, says what the bound cost, and counts a sentence said several times in a row.
#[test]
fn the_list_is_bounded_and_says_so() {
    let mut kept = Kept::default();
    let notice = |words: String| Notice {
        at: SystemTime::now(),
        line: None,
        words,
        details: Vec::new(),
        stood: None,
        times: 1,
    };
    kept.keep(notice("the same".to_owned()));
    kept.keep(notice("the same".to_owned()));
    assert_eq!(kept.newest_first().next().map(|last| last.times), Some(2));
    assert_eq!(kept.missing(), None);
    for at in 0..MOST_KEPT + 4 {
        kept.keep(notice(format!("number {at}")));
    }
    assert_eq!(kept.newest_first().count(), MOST_KEPT);
    assert_eq!(
        kept.missing().as_deref(),
        Some("5 earlier notices are no longer kept.")
    );
    kept.keep(Notice {
        line: Some(Line {
            kind: Kind::Done,
            sentence: String::new(),
            document: String::new(),
        }),
        ..notice("x".repeat(1 << 21))
    });
    assert_eq!(
        kept.newest_first().count(),
        0,
        "one past the bound of bytes"
    );
}

/// That a document's signatures are still being checked is one entry for that document, also where something
/// else was said between the status line and the report; another document has its own, and a later check of
/// the first is the newest again (ADR 11390).
#[test]
fn a_wait_is_one_entry_for_each_document() {
    let mut kept = Kept::default();
    let notice = |words: &str| Notice {
        at: SystemTime::now(),
        line: None,
        words: words.to_owned(),
        details: Vec::new(),
        stood: None,
        times: 1,
    };
    let wait = "the signatures are still being checked";
    let said_of = |kept: &mut Kept, document: &str| {
        kept.keep(notice(wait));
        kept.keep(notice("something else"));
        kept.keep_whole(super::kept::about(document, notice(wait)), false);
    };
    let waits = |kept: &Kept| {
        kept.newest_first()
            .filter(|notice| notice.whole() == wait)
            .map(|notice| {
                let document = notice.line.as_ref().map(|line| line.document.clone());
                (document.unwrap_or_default(), notice.times)
            })
            .collect::<Vec<_>>()
    };
    let one = |document: &str| (document.to_owned(), 1);
    said_of(&mut kept, "deed.pdf");
    assert_eq!(waits(&kept), [one("deed.pdf")]);
    said_of(&mut kept, "will.pdf");
    assert_eq!(waits(&kept), [one("will.pdf"), one("deed.pdf")]);
    said_of(&mut kept, "deed.pdf");
    assert_eq!(waits(&kept), [one("deed.pdf"), one("will.pdf")]);
}

/// Every line offers only what there is: a button for a command finds it in the one table.
#[test]
fn every_line_offers_what_there_is() {
    let decide = about::not_allowed(&[]);
    let labels = |saying: &Saying| -> Vec<&'static str> {
        saying.acts.iter().flatten().map(|act| act.label).collect()
    };
    assert_eq!(labels(&decide), ["Decide…", "Why?"]);
    assert_eq!(labels(&about::slow(None)), ["Stop Drawing"]);
    let facts = Facts {
        withheld: vec![Operation::Print],
        to_fill_in: true,
        files_inside: 1,
        signatures: Some(vec![by(None, vec![Finding::Changed])]),
        ..Facts::default()
    };
    let offered: Vec<_> = about::document(&facts).iter().flat_map(labels).collect();
    assert_eq!(
        offered,
        [
            "Show What Was Signed",
            "Why?",
            "Decide…",
            "Next Field",
            "Show Them"
        ]
    );
    // What a damaged file or a refusal offers beside a command is the longer words.
    assert_eq!(decide.acts[1].map(|act| act.does), Some(ActDoes::Notices));
}

/// A line is one short sentence or two for a person who knows nothing of the format: no clause, no key
/// of a dictionary, no word only the standard has.
#[test]
fn every_line_is_for_a_person_who_knows_nothing_of_pdf() {
    for saying in every_saying() {
        let sentence = &saying.sentence;
        // What still goes on ends in three dots.
        let end = if saying.subject == Subject::Checking {
            '…'
        } else {
            '.'
        };
        assert!(sentence.ends_with(end), "{sentence}");
        let longest = sentence.split(". ").map(|one| one.chars().count()).max();
        assert!(longest <= Some(110), "too long: {sentence}");
        assert!(sentence.matches(". ").count() <= 2, "too many: {sentence}");
        let lower = sentence.to_lowercase();
        for word in [
            "§",
            "/",
            "xref",
            "cross-reference",
            "stream",
            "object",
            "dictionary",
            "acroform",
            "xfa",
            "iso ",
            "adr",
            "valid",
            "swapchain",
            "gpu",
            "worker",
            "permission",
            "--",
        ] {
            assert!(!lower.contains(word), "{sentence} says {word:?}");
        }
    }
}

/// A name out of a file is cut and made harmless before it stands in this program's own sentence.
#[test]
fn a_signers_name_cannot_write_the_line() {
    let name = SignedName::File(format!("\u{202e}Anna\nBerg{}", "g".repeat(500)));
    let facts = with(vec![by(Some(name), vec![Finding::Altered])]);
    let saying = about::document(&facts).remove(0);
    assert!(
        !saying.sentence.contains(['\u{202e}', '\n']),
        "{}",
        saying.sentence
    );
    assert!(saying.sentence.ends_with("signed was altered or damaged."));
    assert!(saying.sentence.len() < 250);
}

/// Of several signatures the line speaks of the one that is the trouble, wherever it stands.
#[test]
fn the_worst_signature_is_the_one_said() {
    let mut people = vec![
        certified("Anna Berg", Vec::new()),
        certified("Carl Dahl", vec![Finding::Altered]),
        certified("Eva Falk", vec![Finding::NobodyVouches]),
    ];
    for _ in 0..people.len() {
        people.rotate_left(1);
        let saying = about::document(&with(people.clone())).remove(0);
        assert!(
            saying.sentence.starts_with(
                "Do not rely on this: what Carl Dahl signed was altered or damaged. What "
            ),
            "{}",
            saying.sentence
        );
        assert!(saying.longer.contains("3 signatures"), "{}", saying.longer);
    }
}

/// One rule for every finding there is and may come to be, alone and beside others: a signature that
/// must not be relied on is said to be so in the first words, and only one with nothing against it has
/// its signer named as the one who signed.
#[test]
fn no_line_is_softer_or_harder_than_the_findings() {
    let good = || certified("Carl Dahl", Vec::new());
    for findings in all_findings() {
        let one = certified("Anna Berg", findings);
        for people in [
            vec![one.clone()],
            vec![good(), one.clone()],
            vec![one.clone(), good()],
            vec![one.clone(), one.clone()],
        ] {
            let saying = about::document(&with(people)).remove(0);
            let sentence = &saying.sentence;
            let outcome = one.outcome();
            assert_eq!(
                sentence.starts_with("Do not rely on this: "),
                outcome == Outcome::DoNotRely,
                "{sentence}"
            );
            assert_eq!(
                saying.kind == Kind::CanBeDone,
                outcome == Outcome::Confirmed,
                "{sentence}"
            );
            assert_eq!(
                sentence.contains("Signed by"),
                outcome == Outcome::Confirmed,
                "{sentence}"
            );
            if !one.fits() {
                assert!(!sentence.contains("Unchanged"), "{sentence}");
                assert!(
                    !sentence.contains("Anna Berg signed is whole"),
                    "{sentence}"
                );
            }
        }
    }
}

/// The row is given and taken back when the page moves and at no other time, and the page scrolls on
/// by its height so that it stays under the hand.
#[test]
fn the_row_changes_only_when_it_is_asked() {
    let mut room = Room::default();
    assert_eq!(room.settle(0), None);
    assert_eq!(room.settle(40), Some(Change { row: 40, by: 40 }));
    assert_eq!(room.row(), 40);
    assert_eq!(room.settle(40), None);
    assert_eq!(room.settle(60), Some(Change { row: 60, by: 20 }));
    assert_eq!(room.settle(0), Some(Change { row: 0, by: -60 }));
}

/// A turned view moves the page and begins where it begins, so the line gets its row with it.
#[test]
fn a_turned_view_gives_the_line_its_row() {
    let turn = Command::RotateView(RotateView::Left);
    assert!(moves_the_page(&turn) && !scrolls(&turn));
}

/// The words for a time in a window that has none of its system's.
#[test]
fn a_time_is_said_from_now() {
    let now = SystemTime::now();
    let said = |seconds| ago(now - Duration::from_secs(seconds), now);
    assert_eq!(said(20), "just now");
    assert_eq!(said(60), "1 minute ago");
    assert_eq!(said(3000), "50 minutes ago");
    assert_eq!(said(3600), "1 hour ago");
    assert_eq!(said(7200), "2 hours ago");
}

/// A line on the signatures that is said again takes the place of the one that stands. One the person hid
/// comes back where it answers what they did, and not because a comparison ended (ADR 11527).
#[test]
fn a_line_said_again_stands_once_and_comes_back_only_as_an_answer() {
    let line = |sentence: &str| {
        about::saying(
            Subject::Signatures,
            Kind::MayBeWrong,
            sentence,
            "Longer.",
            [None, None],
        )
    };
    let stands = |messages: &Messages| -> Vec<String> {
        messages
            .all(ONE)
            .into_iter()
            .map(|message| message.saying.sentence.clone())
            .collect()
    };
    let mut messages = Messages::default();
    messages.page_seen(ONE);
    messages.raise(Some(ONE), "a.pdf", line("First."));
    assert!(messages.say_better(ONE, "a.pdf", line("Compared.")));
    messages.raise_anew(ONE, "a.pdf", line("Answered."));
    assert_eq!(stands(&messages), ["Answered."]);
    assert!(!messages.say_better(ONE, "a.pdf", line("Answered.")));

    let number = messages.all(ONE)[0].number;
    messages.hide(number);
    assert!(!messages.say_better(ONE, "a.pdf", line("Compared again.")));
    assert_eq!(stands(&messages), Vec::<String>::new());
    messages.raise_anew(ONE, "a.pdf", line("Withdrawn."));
    assert_eq!(stands(&messages), ["Withdrawn."]);
}

/// The check of signatures is said once it takes longer than a moment, and no longer than until it is over;
/// a quick one makes no line at all (ADR 11528).
#[test]
fn a_long_check_of_signatures_is_said_while_it_lasts() {
    let notes = [viewer_core::SIGNATURES_BEING_CHECKED.to_owned()];
    let start = Instant::now();
    let soon = start + A_MOMENT / 2;
    let late = start + A_MOMENT;
    for is_long in [false, true] {
        let mut messages = Messages::default();
        messages.expect(ONE, true);
        messages.told(ONE, "a.pdf", &notes);
        messages.page_seen(ONE);
        assert_eq!(messages.look(ONE, start).again, Some(A_MOMENT));
        assert_eq!(messages.look(ONE, soon).again, Some(A_MOMENT / 2));
        assert_eq!(messages.front(ONE), None);
        if is_long {
            assert!(messages.look(ONE, late).changed);
            let front = messages.front(ONE).expect("it is said");
            assert_eq!(front.message.saying.subject, Subject::Checking);
            assert_eq!(messages.look(ONE, late + STANDS_FOR * 2).again, None);
            assert!(messages.front(ONE).is_some(), "it does not go by itself");
        }
        messages.expect(ONE, false);
        assert_eq!(messages.look(ONE, late + A_MOMENT).again, None);
        assert_eq!(messages.front(ONE), None, "{is_long}");
    }
    let mut messages = Messages::default();
    messages.told(ONE, "a.pdf", &notes);
    assert_eq!(messages.look(ONE, start).again, None, "nothing is awaited");
}

/// *Show Hidden Notices* brings back what is said once and still holds, with what became known since; not
/// what was of its moment, nor what another document had (ADR 11528).
#[test]
fn a_hidden_line_comes_back_when_it_is_asked_for() {
    let line = |subject, sentence: &str| {
        about::saying(subject, Kind::MayBeWrong, sentence, "Longer.", [None, None])
    };
    let mut messages = Messages::default();
    messages.page_seen(ONE);
    messages.page_seen(TWO);
    assert!(!messages.bring_back(ONE));
    messages.raise(Some(ONE), "a.pdf", line(Subject::Signatures, "First."));
    messages.raise(Some(ONE), "a.pdf", line(Subject::NotSaved, "Not saved."));
    let numbers: Vec<u64> = messages.all(ONE).iter().map(|line| line.number).collect();
    assert_eq!(numbers.len(), 2);
    for number in numbers {
        messages.hide(number);
    }
    assert!(!messages.say_better(ONE, "a.pdf", line(Subject::Signatures, "Compared.")));
    assert!(!messages.bring_back(TWO));
    assert!(messages.bring_back(ONE));
    let sentences: Vec<&str> = messages
        .all(ONE)
        .iter()
        .map(|line| line.saying.sentence.as_str())
        .collect();
    assert_eq!(sentences, ["Compared."]);
    assert!(!messages.bring_back(ONE), "once");
}

/// A person who sent the question to an issuer sees at once that it is under way: before the warning they
/// pressed the button on, without a tick, and until the answer comes (ADR 11528).
#[test]
fn that_an_issuer_is_asked_stands_before_the_warning_it_was_asked_from() {
    let start = Instant::now();
    let mut messages = seen();
    let warning = about::saying(
        Subject::Signatures,
        Kind::MayBeWrong,
        "Not asked.",
        "Longer.",
        [None, None],
    );
    messages.raise(Some(ONE), "a.pdf", warning);
    messages.raise(Some(ONE), "a.pdf", about::issuers_asked());
    let _ = messages.look(ONE, start);
    let _ = messages.look(ONE, start + Duration::from_secs(600));
    let front = messages.front(ONE).expect("a line stands").message;
    assert_eq!(front.saying, about::issuers_asked());
    assert_ne!(front.saying.kind, Kind::Done, "nothing is done yet");
}

/// While a document is looked at as somebody signed it, one line says that and none of the others stands,
/// for theirs is the document as it is; afterwards they stand as they stood (ADR 11509).
#[test]
fn the_line_says_what_is_looked_at_and_then_what_it_said_before() {
    let mut messages = seen();
    let changed = about::saying(
        Subject::SignedAndChanged,
        Kind::MayBeWrong,
        "This is not what Anna Berg signed.",
        "Longer.",
        [None, None],
    );
    messages.raise(Some(ONE), "a.pdf", changed);
    messages.raise(Some(ONE), "a.pdf", about::remember_files());
    let before: Vec<_> = messages.all(ONE).into_iter().cloned().collect();
    messages.looks(ONE, "This is what Anna Berg signed.");
    let at = messages.changes();
    let shown = messages.all(ONE);
    assert_eq!(shown.len(), 1);
    assert_eq!(
        shown[0].saying.sentence, "This is what Anna Berg signed.",
        "and nothing of the present document"
    );
    let number = shown[0].number;
    messages.hide(number);
    assert!(messages.all(ONE).is_empty(), "put away, it uncovers none");
    messages.looked_enough();
    assert_ne!(messages.changes(), at, "a window draws its line again");
    let after: Vec<_> = messages.all(ONE).into_iter().cloned().collect();
    assert_eq!(before, after);
    let still = messages.changes();
    messages.looked_enough();
    assert_eq!(messages.changes(), still, "nothing was looked at");
}
