//! The sentences: what is said of a document above its page, for a person who knows nothing of PDF.
//!
//! A sentence says what it means for them and stops. The format's own words stand in the longer words,
//! which *Notices* shows. Nothing the document says is a sentence here: its names come as values, cut and
//! made harmless ([`crate::untrusted`]), and the rest is this program's.

use pdf_model::restriction::Operation;
use viewer_core::{Damage, Facts, SignedBy, SignedName, Stands};

use super::{Act, Kind, Reply, Saying, Subject};
use crate::saving::{Landed, SaveTo, Whither};
use crate::untrusted::said;

/// The most bytes of a name a document or a file system gives that a sentence takes in.
const NAME_BYTES: usize = 80;

/// The command that shows what a document asks not to be done, and lets the person decide.
const LEVELS: &str = "What This Document May Do";

/// What is to be said of a document, worst first: nothing for most.
#[must_use]
pub fn document(facts: &Facts) -> Vec<Saying> {
    [
        facts.signatures.as_deref().and_then(signatures),
        damage(facts.damage),
        facts.pages_in_a_guessed_order.then(page_order),
        facts.asks_for_more.then(asks_for_more),
        facts.builds_its_own_pages.then(own_pages),
        withheld(&facts.withheld),
        facts.to_fill_in.then(fields),
        files_inside(facts.files_inside),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// A saying of these parts.
fn saying(
    subject: Subject,
    kind: Kind,
    sentence: impl Into<String>,
    longer: impl Into<String>,
    [first, second]: [Option<Act>; 2],
) -> Saying {
    Saying {
        subject,
        kind,
        sentence: sentence.into(),
        longer: longer.into(),
        acts: [first, second, None],
    }
}

/// The worst of the signatures, by ADR 10900's table. A signature that is confirmed and one whose
/// signer is not are different things to a person, and the word *valid* is about neither.
fn signatures(signed: &[SignedBy]) -> Option<Saying> {
    let worst = signed.iter().max_by_key(|by| by.stands)?;
    let named = worst.name.as_ref().map(|name| match name {
        SignedName::Certificate(name) | SignedName::File(name) => said(name, NAME_BYTES),
    });
    let who = named.clone().unwrap_or_else(|| "the signer".to_owned());
    let details = Some(Act::notices("Details"));
    let why = Some(Act::notices("Why?"));
    let as_signed = Act::command("Show What Was Signed", "Show the Signed Version");
    let (kind, sentence, longer, acts) = match worst.stands {
        Stands::Confirmed => (
            Kind::CanBeDone,
            named.map_or_else(
                || "This is signed. You see what was signed.".to_owned(),
                |name| format!("Signed by {name}. You see what was signed."),
            ),
            "The signature was checked against the authorities you trust, and nothing in the document \
             was changed after it.",
            [details, None],
        ),
        Stands::SignerNotConfirmed => (
            Kind::MayBeWrong,
            match (&worst.name, named) {
                (Some(SignedName::Certificate(_)), Some(name)) => format!(
                    "Unchanged since it was signed. Who signed cannot be confirmed; the certificate \
                     says {name}."
                ),
                (_, Some(name)) => format!(
                    "Unchanged since it was signed. Who signed cannot be confirmed; the file says \
                     {name}."
                ),
                (_, None) => {
                    "Unchanged since it was signed. Who signed cannot be confirmed.".to_owned()
                }
            },
            "What was signed is what you see. A signature says who signed only where an authority you \
             trust vouches for the signer's certificate, and none does here.",
            [why, None],
        ),
        Stands::ChangedSince => (
            Kind::MayBeWrong,
            format!("Something was added or changed after {who} signed this."),
            "The part that was signed is still whole inside the file, and something was written after \
             it. That is usual where a second person signs or a form is filled in, and it may also be \
             a change the signer never saw.",
            [as_signed, details],
        ),
        Stands::Undecided => (
            Kind::MayBeWrong,
            format!("Whether this is still what {who} signed could not be checked."),
            "The signature is made in a way this program does not know, or part of it is missing.",
            [why, None],
        ),
        Stands::Broken => (
            Kind::MayBeWrong,
            format!("Do not rely on this: what {who} signed was altered or damaged."),
            "The signature does not fit the file. Nobody can tell from it what was changed, or where.",
            [details, None],
        ),
    };
    let longer = if signed.len() > 1 {
        format!(
            "{longer} This document has {} signatures, and the line speaks of the worst.",
            signed.len()
        )
    } else {
        longer.to_owned()
    };
    Some(saying(Subject::Signatures, kind, sentence, longer, acts))
}

/// A damaged file. What a rebuild by scanning (Annex C.4) reached is all this program can say of it
/// without reading every object (ADR 11065).
fn damage(damage: Damage) -> Option<Saying> {
    let (sentence, longer) = match damage {
        Damage::None => return None,
        Damage::Mended => (
            "This file is damaged. It was mended for reading, and something may be missing.",
            "The list of where everything in the file stands, its cross-reference table, could not be \
             used. It was made again by looking through the whole file. The file on disk is as it was.",
        ),
        Damage::PartsLost => (
            "This file is damaged, and part of it could not be read.",
            "Some of what the file holds is broken or cut off. What refers to it is shown without it. \
             If you can, get the file again from where it came from. The file on disk is as it was.",
        ),
    };
    Some(saying(
        Subject::Damage,
        Kind::MayBeWrong,
        sentence,
        longer,
        [Some(Act::notices("What Is Missing")), None],
    ))
}

/// §7.7.3's page tree led nowhere.
fn page_order() -> Saying {
    saying(
        Subject::PageOrder,
        Kind::MayBeWrong,
        "The pages of this file may stand in the wrong order.",
        "The file does not say in which order its pages come, so they were looked for one by one and \
         are shown as they were found.",
        [Some(Act::notices("Why?")), None],
    )
}

/// Annex I's warning.
fn asks_for_more() -> Saying {
    saying(
        Subject::AsksForMore,
        Kind::MayBeWrong,
        "This file asks for things this program does not know. Some of it may look wrong or be missing.",
        "The file says what a program must be able to do to show it, or that it was made for a newer \
         edition of the format than this program knows.",
        [Some(Act::notices("Why?")), None],
    )
}

/// Annex K's form whose pages are made from its template.
fn own_pages() -> Saying {
    saying(
        Subject::OwnPages,
        Kind::MayBeWrong,
        "This form was made for another program. What you see may be only a notice.",
        "The form builds its pages itself, by a method called XFA that few programs know. Whoever sent \
         it can save it as an ordinary PDF.",
        [Some(Act::notices("Why?")), None],
    )
}

/// Table 22's flags. They are the author's wish, and what follows from it is the reader's to set
/// (`CLAUDE.md`'s four levels).
fn withheld(operations: &[Operation]) -> Option<Saying> {
    let words: Vec<&str> = operations
        .iter()
        .filter_map(|operation| match operation {
            Operation::Print => Some("printed"),
            Operation::Extract => Some("copied from"),
            Operation::Modify => Some("changed"),
            _ => None,
        })
        .collect();
    let (last, before) = words.split_last()?;
    let listed = if before.is_empty() {
        (*last).to_owned()
    } else {
        format!("{} or {last}", before.join(", "))
    };
    Some(saying(
        Subject::Withheld,
        Kind::CanBeDone,
        format!("Whoever made this file asks that it is not {listed}."),
        "The file carries this wish, and you decide what this program does with it: nothing, a \
         question each time, a word each time, or to keep to it.",
        [Act::command("Decide…", LEVELS), None],
    ))
}

/// §12.7's form.
fn fields() -> Saying {
    saying(
        Subject::Fields,
        Kind::CanBeDone,
        "This document has fields to fill in.",
        "Click a field to write in it. Tab goes to the next one. Save keeps what you wrote.",
        [Act::command("Next Field", "Next Field"), None],
    )
}

/// §7.11.4's embedded files.
fn files_inside(count: usize) -> Option<Saying> {
    let sentence = match count {
        0 => return None,
        1 => "A file is attached to this document.".to_owned(),
        count => format!("{count} files are attached to this document."),
    };
    Some(saying(
        Subject::FilesInside,
        Kind::CanBeDone,
        sentence,
        "They are listed in the panel beside the page, where you can open one or save it.",
        [Act::command("Show Them", "Files"), None],
    ))
}

/// The file called `name` did not open.
#[must_use]
pub fn not_opened(name: &str, reason: &str) -> Saying {
    saying(
        Subject::NotOpened,
        Kind::MayBeWrong,
        format!("{} could not be opened.", said(name, NAME_BYTES)),
        said(reason, crate::untrusted::SENTENCE_BYTES),
        [Some(Act::notices("Why?")), None],
    )
}

/// The document has no pages.
#[must_use]
pub fn no_pages() -> Saying {
    saying(
        Subject::NoPages,
        Kind::MayBeWrong,
        "This file has no pages, so there is nothing to show.",
        "The file was read, and it says itself that it holds no page.",
        [None, None],
    )
}

/// `page`, zero-based, is not drawn in all as the file describes it; `notes` say what.
#[must_use]
pub fn page_differs(page: usize, notes: &[String]) -> Saying {
    saying(
        Subject::PageDiffers,
        Kind::MayBeWrong,
        format!(
            "Something on page {} may not look as it was meant.",
            page.saturating_add(1)
        ),
        said(
            &crate::plain::joined(notes),
            crate::untrusted::SENTENCE_BYTES,
        ),
        [Some(Act::notices("What Is It?")), None],
    )
}

/// Something was refused, since the document forbids it and the reader's level is to obey.
#[must_use]
pub fn not_allowed(notes: &[String]) -> Saying {
    saying(
        Subject::NotAllowed,
        Kind::MayBeWrong,
        "This was not done, because the file asks that it is not.",
        said(
            &crate::plain::joined(notes),
            crate::untrusted::SENTENCE_BYTES,
        ),
        [Act::command("Decide…", LEVELS), Some(Act::notices("Why?"))],
    )
}

/// Something was done at the level that warns.
#[must_use]
pub fn done_anyway(notes: &[String]) -> Saying {
    saying(
        Subject::DoneAnyway,
        Kind::Done,
        "Done, though the file asks that it is not.",
        said(
            &crate::plain::joined(notes),
            crate::untrusted::SENTENCE_BYTES,
        ),
        [Act::command("Decide…", LEVELS), None],
    )
}

/// What became of a save; both are the sentence the window says otherwise.
#[must_use]
pub fn written(outcome: Result<&str, &str>) -> Saying {
    match outcome {
        Ok(longer) => saying(Subject::Saved, Kind::Done, "Saved.", longer, [None, None]),
        Err(longer) => saying(
            Subject::NotSaved,
            Kind::MayBeWrong,
            "This was not saved.",
            longer,
            [
                Act::command("Save a Copy…", "Save a Copy…"),
                Some(Act::notices("Why?")),
            ],
        ),
    }
}

/// A save that is on the disk. Where it did not go into the file although the person has it so, the
/// line stays: they would look for their changes there.
#[must_use]
pub fn landed(landed: &Landed) -> Saying {
    let name = landed.path.file_name().map_or_else(String::new, |name| {
        said(&name.to_string_lossy(), NAME_BYTES)
    });
    let longer = landed.sentence();
    match &landed.whither {
        Whither::Into => written(Ok(&longer)),
        Whither::Beside(None) => saying(
            Subject::Saved,
            Kind::Done,
            format!("Saved beside the file, as {name}."),
            longer,
            [None, None],
        ),
        Whither::Beside(Some(_)) => saying(
            Subject::SavedBeside,
            Kind::MayBeWrong,
            format!("The file itself was left as it is. Your changes are beside it, in {name}."),
            longer,
            [Some(Act::notices("Why?")), None],
        ),
    }
}

/// The first save of a person who has not said where saves go (ADR 11288).
#[must_use]
pub fn where_to_save() -> Saying {
    saying(
        Subject::WhereToSave,
        Kind::Decide,
        "Nothing is saved yet: choose whether Save writes into this file or beside it.",
        "Into this file: the file you opened holds your changes afterwards, behind everything that was \
         in it. Beside it: the file stays as it is, and another one with your changes is written next to \
         it. You are asked once, and Save Goes, in the File menu, changes it.",
        [
            Some(Act::reply(
                "Into This File",
                Reply::SaveTo(SaveTo::IntoTheFile),
            )),
            Some(Act::reply("Beside It", Reply::SaveTo(SaveTo::Beside))),
        ],
    )
}

/// A save after something of the document's own was changed or taken away: §7.5.6's update leaves
/// "its original contents intact" (ADR 10842 point 4). It says that the document was saved too, so a
/// window takes [`Subject::Saved`]'s line down for it: that one would stand in front of this.
#[must_use]
pub fn earlier_text() -> Saying {
    saying(
        Subject::EarlierText,
        Kind::CanBeDone,
        "Saved. What this said before you changed it is still in the file.",
        "A save adds your changes behind what was there and removes nothing, so that signatures hold and \
         nothing is lost. A program that looks for it can show the earlier text. Think of that before you \
         send the file to somebody who should not read it.",
        [
            Act::command(crate::clean::COMMAND, crate::clean::COMMAND),
            Some(Act::reply("Do Not Say This Again", Reply::EarlierTextKnown)),
        ],
    )
}

/// A clean copy is being made (ADR 11330).
#[must_use]
pub fn cleaning() -> Saying {
    saying(
        Subject::CleanCopy,
        Kind::CanBeDone,
        "A clean copy is being made.",
        "It is written whole and then read again, which takes a while for a large file. You can go on \
         working. Nothing is on the disk until it is finished.",
        [Some(Act::reply("Stop", Reply::StopCleanCopy)), None],
    )
}

/// The clean copy was stopped (ADR 11330).
#[must_use]
pub fn cleaning_stopped() -> Saying {
    saying(
        Subject::CleanCopy,
        Kind::Done,
        "No clean copy was made: you stopped it.",
        "Nothing was written, and this document is as it was.",
        [None, None],
    )
}

/// The clean copy is on the disk as `name`: how large it is and how large the document, and what it
/// still says of its past, where it does (ADR 11330).
#[must_use]
pub fn clean_copy(name: &str, made: &crate::clean::Made) -> Saying {
    let size = pdf_transform::smaller::size;
    let sizes = format!(
        "{}, the document is {}",
        size(made.bytes.len()),
        size(made.before)
    );
    let name = said(name, NAME_BYTES);
    let files = match made.files {
        0 => String::new(),
        1 => " One attached file is in it, as it was put there.".to_owned(),
        many => format!(" {many} attached files are in it, as they were put there."),
    };
    if made.left.is_empty() {
        return saying(
            Subject::CleanCopy,
            Kind::Done,
            format!("The clean copy is written: {sizes}."),
            format!(
                "It is called {name}.{files} It was read again after it was written. It has no earlier \
                 state, nothing that no page leads to, and nothing of what you ticked. An attached \
                 file, a picture and the text itself were not searched for names."
            ),
            [None, None],
        );
    }
    saying(
        Subject::CleanCopy,
        Kind::MayBeWrong,
        format!("The copy is written and is not clean: {sizes}."),
        format!(
            "It is called {name}.{files} It was read again after it was written, and this is still in \
             it: {}.",
            made.left.join("; ")
        ),
        [Some(Act::notices("What Is Left")), None],
    )
}

/// No clean copy was made, and `why` (ADR 11330).
#[must_use]
pub fn no_clean_copy(why: &str) -> Saying {
    saying(
        Subject::CleanCopy,
        Kind::MayBeWrong,
        "No clean copy was made. This document is as it was.",
        why,
        [Some(Act::notices("Why?")), None],
    )
}

/// A document with a password was changed (ADR 11292).
#[must_use]
pub fn not_kept() -> Saying {
    saying(
        Subject::NotKept,
        Kind::CanBeDone,
        "If this program stops before you save, your changes to this document are gone.",
        "What you change is otherwise written down every few seconds, so that it can be put back. This \
         document has a password, and what you type would lie on this computer without one, so it is not \
         written down unless you say so.",
        [
            Some(Act::reply("Keep Them Anyway", Reply::KeepAnyway)),
            Some(Act::notices("Why?")),
        ],
    )
}

/// The changes to a document are not written down any more, and `why` (ADR 11291).
#[must_use]
pub fn no_longer_kept(why: &str) -> Saying {
    saying(
        Subject::NotKept,
        Kind::MayBeWrong,
        "If this program stops before you save, your changes to this document are gone.",
        format!(
            "What you change is otherwise written down every few seconds, so that it can be put back. \
             That has ended for this document, because {why}. Save, and nothing is lost."
        ),
        [Some(Act::notices("Why?")), None],
    )
}

/// Changes were put back that lack what was typed into a field that hides it (ADR 11292).
#[must_use]
pub fn type_it_again() -> Saying {
    saying(
        Subject::NotKept,
        Kind::MayBeWrong,
        "Your changes are back, but for what you typed into a field that hides it: type that again.",
        "What is typed into such a field, a password for example, is written down nowhere.",
        [None, None],
    )
}

/// Changes are to be put back into a document that has been changed again (ADR 11293).
#[must_use]
pub fn undo_first() -> Saying {
    left_unsaved(
        "Undo what you changed since you opened this, and what was not saved can be put back.".to_owned(),
        "The changes that were not saved begin where the document was as you opened it. Between them and \
         other changes one would undo the other."
            .to_owned(),
        Some("Put Them Back"),
    )
}

/// What an earlier sitting left unsaved: `sentence` and `longer` are [`crate::left_unsaved`]'s. `put_back`
/// is what putting it back is called, where it fits the document as it is now; otherwise it can only be
/// read (ADR 10983 point 3).
#[must_use]
pub fn left_unsaved(sentence: String, longer: String, put_back: Option<&'static str>) -> Saying {
    let throw_away = Some(Act::reply("Throw Away", Reply::ThrowAway));
    let look = Some(Act::notices("Look First"));
    Saying {
        subject: Subject::LeftUnsaved,
        kind: Kind::Decide,
        sentence,
        longer,
        acts: if let Some(label) = put_back {
            [Some(Act::reply(label, Reply::PutBack)), look, throw_away]
        } else {
            [look, throw_away, None]
        },
    }
}

/// `page`, zero-based, is taking long to draw, or the whole view is.
#[must_use]
pub fn slow(page: Option<usize>) -> Saying {
    saying(
        Subject::SlowPage,
        Kind::Decide,
        page.map_or_else(
            || "This is taking long to draw.".to_owned(),
            |page| format!("Page {} is taking long to draw.", page.saturating_add(1)),
        ),
        crate::status::still_drawing(page),
        [Act::command("Stop Drawing", "Stop Drawing"), None],
    )
}

/// The graphics device declined a page and the processor drew it.
#[must_use]
pub fn slower_way(longer: &str) -> Saying {
    saying(
        Subject::SlowerWay,
        Kind::Done,
        "This page was too much for the graphics card and is drawn more slowly.",
        longer,
        [None, None],
    )
}

/// The view was turned for the first time in this window; `sentence` is
/// [`TurnNote::owed`](crate::TurnNote::owed)'s.
#[must_use]
pub fn only_the_view_is_turned(sentence: &str) -> Saying {
    saying(
        Subject::TurnedView,
        Kind::Done,
        sentence,
        "Rotate View, in the View menu, turns what you see. As in the File brings it back. It is \
         forgotten when the document is closed.",
        [None, None],
    )
}

/// The helper program that plays sound and film was not found, and a clip was asked for.
#[must_use]
pub fn helper_missing(longer: &str) -> Saying {
    saying(
        Subject::HelperMissing,
        Kind::MayBeWrong,
        "A part of this program is missing, so sound and film open in another one. Installing it again \
         helps.",
        longer,
        [Some(Act::notices("What Is Missing")), None],
    )
}
