//! What a file's own report is in *Notices*: one entry for each thing, a short answer first and the facts
//! it rests on beneath it (ADR 11307).
//!
//! The report comes in the order a terminal prints it, with every fact in it
//! ([`viewer_core::Viewer::report`]). A person who opens the list looks for one thing, and wants to know
//! what it means before why. So each entry has a sentence that names the thing, a few words of what it
//! means for them, and the facts, each a sentence of its own.
//!
//! **No short answer says more than the facts found.** A signature's is worded from
//! [`viewer_core::Stands`] alone, whose every value is made by the check; the name and the date are given
//! as somebody's words, because that is all they are until an authority is named.

use std::time::SystemTime;

use pdf_syntax::Date;
use viewer_core::{DocumentId, Facts, SignedBy, SignedName, Stands, Told, Topic, Viewer, Word};

use super::about::{self, facts_of, signer};
use super::kept::{self, Line, Notice};
use super::{Kind, Saying, Subject};

/// The months, as a date is written out.
const MONTHS: [&str; 12] = [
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
pub fn keep(viewer: &Viewer, document: DocumentId, name: &str, notes: &[String]) {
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
    if !rest.is_empty() {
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
    let mut worst = about::worst(people);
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
                let mut entry = signature(name, by, *word);
                if *word == Word::Signer && worst == Some(by) {
                    worst = None;
                    entry.stood = line_of(Subject::Signatures).map(|line| line.sentence.clone());
                }
                entry
            }
            Topic::AllSignatures { authority_named } => {
                all_signatures(name, signatures, *authority_named)
            }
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
        Topic::Structure | Topic::Signature { .. } | Topic::AllSignatures { .. } => (
            None,
            "A screen reader may not say everything about this document.",
            "Some of its parts are named in a way that cannot be told in full.",
        ),
    }
}

/// One signature: whose name it is in and its date, whether it fits the file, and what that means.
fn signature(name: &str, by: &SignedBy, word: Word) -> Notice {
    let (kind, answer, means) = match by.stands {
        Stands::Confirmed => (
            Kind::CanBeDone,
            "It fits the file.",
            "What you see is what was signed, and an authority you trust vouches for the signer.",
        ),
        Stands::SignerNotConfirmed => (
            Kind::MayBeWrong,
            "It fits the file.",
            "What you see is what was signed.",
        ),
        Stands::ChangedSince => (
            Kind::MayBeWrong,
            "It was made, and later something was added to the file.",
            "What was signed is still whole inside the file. The addition may be a second signature or a \
             form filled in, and it may be a change the signer never saw.",
        ),
        Stands::Undecided => (
            Kind::MayBeWrong,
            "Whether it fits the file cannot be told.",
            "This program does not know the way it was made, or part of it is missing or cannot be read. \
             Take it as if it were not there.",
        ),
        Stands::Broken => (
            Kind::MayBeWrong,
            "It does not fit the file.",
            "Do not rely on it. What was signed was changed or damaged, or the signature is not the \
             signer's, or it leaves part of the file out.",
        ),
    };
    let whose = match (word, by.stands, &by.name) {
        (Word::TimeStamp, ..) => {
            "It is an authority's word about when the document existed, and nobody's signature under what \
             it says."
        }
        (Word::Rights, ..) => {
            "It lets certain programs do more with the file, and is nobody's signature under what it says."
        }
        (Word::Signer, Stands::Confirmed, _) => "",
        (Word::Signer, _, Some(SignedName::Certificate(_))) => {
            "The name is the one in the certificate that came with the file. Whether it is that person's \
             is not confirmed."
        }
        (Word::Signer, _, Some(SignedName::File(_))) => {
            "The name was typed into the file, and nothing here bears it out."
        }
        (Word::Signer, _, None) => "Who signed is not confirmed.",
    };
    let words = [answer, means, whose];
    let words: Vec<&str> = words.into_iter().filter(|part| !part.is_empty()).collect();
    entry(name, kind, heading(by, word), words.join(" "))
}

/// Whose name a signature is in, and the date it states.
fn heading(by: &SignedBy, word: Word) -> String {
    let named = signer(by);
    let mut heading = match (word, named, by.stands) {
        (Word::Signer, Some(named), Stands::Confirmed) => format!("Signed by {named}"),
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

/// `at` as a person writes it, in the time of the place it states; `None` for a month there is not.
fn written(at: Date) -> Option<String> {
    let month = MONTHS.get(usize::from(at.month).checked_sub(1)?)?;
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
    Some(format!(
        "{} {month} {} at {:02}:{:02}{zone}",
        at.day, at.year, at.hour, at.minute
    ))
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
