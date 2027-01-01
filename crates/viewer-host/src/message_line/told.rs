//! What a file's own report is in *Notices*: one entry for each thing, a short answer first and the facts
//! it rests on beneath it (ADR 11307).
//!
//! The report comes in the order a terminal prints it, with every fact in it
//! ([`viewer_seat::Seat::report`]). A person who opens the list looks for one thing, and wants to know
//! what it means before why. So each entry has a sentence that names the thing, a few words of what it
//! means for them, and the facts, each a sentence of its own.
//!
//! **No short answer says more than the facts found.** A signature's is worded from its
//! [`viewer_core::Finding`]s alone, each made by one check (`message_line::signed`); the name and the date are
//! given as somebody's words, because that is all they are until an authority is named.

use std::time::SystemTime;

use pdf_syntax::Date;
use viewer_core::{DocumentId, Facts, SignedBy, Told, Topic, Word};
use viewer_seat::Seat;

use super::about::{self, facts_of, named};
use super::kept::{self, Line, Notice};
use super::{Kind, Saying, Subject, signed};

/// The months, as a date is written out.
pub(super) const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Keeps `notes`, which `viewer` reported of `document`, called `name`: as the entries of its report
/// where they are that, and as a few sentences otherwise. The caller prints them.
pub fn keep(viewer: &Seat, document: DocumentId, name: &str, notes: &[String]) {
    let report = viewer.report(document).unwrap_or_default();
    let told = report.iter().flat_map(|told| &told.notes);
    let made = told.clone().count();
    let is_the_report = made > 0 && made <= notes.len() && told.eq(notes.iter().take(made));
    let (entries, rest) = match viewer.facts(document) {
        Some(facts) if is_the_report => (
            entries(name, &report, &facts),
            notes.get(made..).unwrap_or_default(),
        ),
        _ => (Vec::new(), notes),
    };
    kept::keep_a_report(entries);
    // A window with a status line has said this one there, without the name of the document.
    if rest == [viewer_core::SIGNATURES_BEING_CHECKED] {
        kept::of_a_document(name, viewer_core::SIGNATURES_BEING_CHECKED);
    } else if !rest.is_empty() {
        kept::keep_a_report(vec![Notice {
            line: None,
            ..entry(
                name,
                Kind::MayBeWrong,
                String::new(),
                facts_of(rest).join("\n"),
            )
        }]);
    }
}

/// What is said above the page of `notes` on `page`, zero-based, of the document called `name`: nothing
/// where all of them tell of what was only mended, which is kept here and warns nobody.
#[must_use]
pub fn of_a_page(name: &str, page: usize, notes: &[String]) -> Option<Saying> {
    let (mended, differs): (Vec<String>, Vec<String>) = notes
        .iter()
        .cloned()
        .partition(|note| viewer_core::is_a_repair(note));
    if !mended.is_empty() {
        let number = page.saturating_add(1);
        kept::keep_a_report(vec![Notice {
            details: facts_of(&mended),
            ..entry(
                name,
                Kind::Done,
                format!(
                    "Page {number} is not written quite as it should be, and was mended for reading."
                ),
                "Nothing is lost by it. The file on disk is as it was.".to_owned(),
            )
        }]);
    }
    (!differs.is_empty()).then(|| about::page_differs(page, &differs))
}

/// The entries of `report`, on the document called `name` of which `facts` are true, in its order.
#[must_use]
pub fn entries(name: &str, report: &[Told], facts: &Facts) -> Vec<Notice> {
    let lines = about::document(facts);
    let line_of = |subject| lines.iter().find(|line: &&Saying| line.subject == subject);
    let people = facts.signatures.as_deref().unwrap_or_default();
    let mut worst = signed::worst(people);
    let signatures = report
        .iter()
        .filter(|told| matches!(told.topic, Topic::Signature { .. }))
        .count();
    let mut entries: Vec<(&Topic, Notice)> = Vec::new();
    for told in report {
        // What is said once for all the signatures stands after the last of them, whatever of it came
        // first; and a thing the report comes back to is one thing.
        let earlier = entries
            .iter()
            .position(|(topic, _)| same_thing(topic, &told.topic));
        let mut before = Vec::new();
        if let Some(at) = earlier {
            if matches!(told.topic, Topic::AllSignatures { .. }) {
                before = entries.remove(at).1.details;
            } else if let Some((_, entry)) = entries.get_mut(at) {
                entry.details.extend(facts_of(&told.notes));
                continue;
            }
        }
        let mut entry = match &told.topic {
            Topic::Signature { by, word } => {
                let (mut entry, more) = signature(name, by, *word);
                before = more;
                if *word == Word::Signer && worst == Some(by) {
                    worst = None;
                    entry.stood = line_of(Subject::Signatures).map(|line| line.sentence.clone());
                }
                entry
            }
            Topic::AllSignatures { authority_named } => {
                all_signatures(name, signatures, *authority_named)
            }
            Topic::PlacesToSign { count } => entry(
                name,
                Kind::CanBeDone,
                signed::places(*count).unwrap_or_default(),
                "What a page may show there is only a picture. The document is no less good for it.".to_owned(),
            ),
            topic => {
                let (subject, heading, words) = thing(topic);
                match subject.and_then(line_of) {
                    Some(line) => {
                        entry(name, line.kind, line.sentence.clone(), line.longer.clone())
                    }
                    None => entry(name, Kind::CanBeDone, heading.to_owned(), words.to_owned()),
                }
            }
        };
        before.extend(facts_of(&told.notes));
        entry.details = before;
        entries.push((&told.topic, entry));
    }
    entries.into_iter().map(|(_, entry)| entry).collect()
}

/// Whether two topics of one report are the same entry. Every signature has its own.
fn same_thing(one: &Topic, other: &Topic) -> bool {
    !matches!(one, Topic::Signature { .. })
        && std::mem::discriminant(one) == std::mem::discriminant(other)
}

/// An entry with no facts yet.
fn entry(name: &str, kind: Kind, sentence: String, words: String) -> Notice {
    Notice {
        at: SystemTime::now(),
        line: Some(Line {
            kind,
            sentence,
            document: name.to_owned(),
        }),
        words,
        details: Vec::new(),
        stood: None,
        times: 1,
    }
}

/// The line above the page that speaks of a topic, and what names it where no such line stands.
const fn thing(topic: &Topic) -> (Option<Subject>, &'static str, &'static str) {
    match topic {
        Topic::Damage => (
            Some(Subject::Damage),
            "This file is not written quite as it should be.",
            "It was read as far as that was possible. The file on disk is as it was.",
        ),
        Topic::Permissions => (
            None,
            "What this file asks not to be done could not be checked.",
            "It is taken as it is written, and you decide what this program does with it.",
        ),
        Topic::PageOrder => (
            Some(Subject::PageOrder),
            "The pages of this file may stand in the wrong order.",
            "",
        ),
        Topic::Asks => (
            Some(Subject::AsksForMore),
            "This file asks for things this program does not know.",
            "Some of it may look wrong or be missing.",
        ),
        Topic::Files => (
            Some(Subject::FilesInside),
            "Other files belong to this document.",
            "They are not inside it, so nothing of them is shown.",
        ),
        Topic::Form => (
            Some(Subject::OwnPages),
            "This document has a second form inside it, of a kind few programs know.",
            "The form you see and fill in is the ordinary one. What only the second one does is not done \
             here.",
        ),
        Topic::Structure
        | Topic::Signature { .. }
        | Topic::AllSignatures { .. }
        | Topic::PlacesToSign { .. } => (
            None,
            "A screen reader may not say everything about this document.",
            "Some of its parts are named in a way that cannot be told in full.",
        ),
    }
}

/// One signature: whose name it is in and its date, what its check came to, and what that means. Beside
/// it, whatever else was found, which stands first among its facts.
fn signature(name: &str, by: &SignedBy, word: Word) -> (Notice, Vec<String>) {
    let (kind, words, more) = signed::entry(by, word);
    (entry(name, kind, heading(by, word), words), more)
}

/// Whose name a signature is in, and the date it states.
pub(crate) fn heading(by: &SignedBy, word: Word) -> String {
    let named = by.name.as_ref().map(named);
    let mut heading = match (word, named, by.vouched_for) {
        // Whoever vouches for the certificate does not vouch for bytes it does not fit.
        (Word::Signer, Some(named), true) if by.fits() => format!("Signed by {named}"),
        (Word::Signer, Some(named), _) => format!("Signed in the name of {named}"),
        (Word::Signer, None, _) => "Signed without a name".to_owned(),
        (Word::TimeStamp, Some(named), _) => format!("Time stamp in the name of {named}"),
        (Word::TimeStamp, None, _) => "Time stamp without a name".to_owned(),
        (Word::Rights, Some(named), _) => format!("Extra rights in the name of {named}"),
        (Word::Rights, None, _) => "Extra rights without a name".to_owned(),
    };
    if let Some(at) = by.at.and_then(written) {
        heading.push_str(", dated ");
        heading.push_str(&at);
    }
    heading.push('.');
    heading
}

/// The day of `at` as a person writes it; `None` for a month there is not.
pub(crate) fn on_the_day(at: Date) -> Option<String> {
    let month = MONTHS.get(usize::from(at.month).checked_sub(1)?)?;
    Some(format!("{} {month} {}", at.day, at.year))
}

/// `at` as a person writes it, in the time of the place it states; `None` for a month there is not.
fn written(at: Date) -> Option<String> {
    let day = on_the_day(at)?;
    let zone = match at.offset {
        None => String::new(),
        Some(0) => " UTC".to_owned(),
        Some(minutes) => format!(
            " (UTC{}{:02}:{:02})",
            if minutes < 0 { '-' } else { '+' },
            minutes.unsigned_abs() / 60,
            minutes.unsigned_abs() % 60
        ),
    };
    Some(format!("{day} at {:02}:{:02}{zone}", at.hour, at.minute))
}

/// What is said once for all the signatures: what this program can know of a signer.
fn all_signatures(name: &str, count: usize, authority_named: bool) -> Notice {
    let heading = match count {
        0 => "There may be signatures that were not found.".to_owned(),
        1 => "What can be known of this signature.".to_owned(),
        count => format!("What can be known of these {count} signatures."),
    };
    let words = match (count, authority_named) {
        (0, _) => "This file is larger than this program looks through for them.",
        (_, false) => {
            "This program sees whether a signature fits the file. Who a signer is, it could tell only \
             through an authority you trust, and none was named. The dates are the signers' own word."
        }
        (_, true) => {
            "This program sees whether a signature fits the file. Who a signer is, it knows only through \
             the authorities you named. The dates are the signers' own word."
        }
    };
    entry(name, Kind::CanBeDone, heading, words.to_owned())
}

#[cfg(test)]
mod tests;
