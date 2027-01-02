//! The sentences: what is said of a document above its page, for a person who knows nothing of PDF.
//!
//! A sentence says what it means for them and stops. The format's own words stand in the longer words,
//! which *Notices* shows. Nothing the document says is a sentence here: its names come as values, cut and
//! made harmless ([`crate::untrusted`]), and the rest is this program's.

use pdf_model::restriction::Operation;
use viewer_core::{Damage, Facts, MOST_PLACES_AT_ONCE, Marks, Matching, SignedName};

use super::{Act, Kind, Reply, Saying, Subject};
use crate::blackout::every_place::Found;
use crate::blackout::{DISCARD, TAKE_OUT};
use crate::clean::Copying;
use crate::errand::ending::Written;
use crate::saving::{Landed, SaveTo, Whither};
use crate::untrusted::said;

/// The most bytes of a name a document or a file system gives that a sentence takes in.
pub(super) const NAME_BYTES: usize = 80;

/// The command that shows what a document asks not to be done, and lets the person decide.
const LEVELS: &str = "What This Document May Do…";

/// What is to be said of a document, worst first: nothing for most.
#[must_use]
pub fn document(facts: &Facts) -> Vec<Saying> {
    [
        super::signed::line(facts),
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

/// How the signatures stand, alone of what [`document()`] says.
#[must_use]
pub fn signatures(facts: &Facts) -> Option<Saying> {
    super::signed::line(facts)
}

pub(crate) use super::issuers::withdrawn as one_is_withdrawn;
pub use super::issuers::{
    asking as issuers_asked, not_asked as issuers_not_asked, reached as issuers_reached,
};

/// `sentence` says that the document is looked at as somebody signed it (ADR 11509).
pub(super) fn looked_at(sentence: &str) -> Saying {
    saying(
        Subject::Signatures,
        Kind::CanBeDone,
        sentence,
        "",
        [None, None],
    )
}

/// The signatures are being checked, and that takes long (ADR 11528).
#[must_use]
pub fn checking() -> Saying {
    saying(
        Subject::Checking,
        Kind::CanBeDone,
        "Signed. Checking the signature…",
        "Everything that was signed is read for it, and a large file takes a while. What comes of it is \
         said in this place.",
        [None, None],
    )
}

/// The line on the signatures once the document was compared with what was signed (ADR 11464).
#[must_use]
pub fn compared(facts: &Facts, report: &pdf_difference::Report) -> Option<Saying> {
    super::signed::line_compared(facts, report)
}

/// What the first change to a signed document does to its signatures (ADR 10926): raised where a document
/// has unsaved changes and its signatures were checked, and said once.
#[must_use]
pub fn changed_after_signing(facts: &Facts) -> Option<Saying> {
    super::signed::before_it_is_changed(facts)
}

/// The question before a change that ends a certification (ADR 11520), of a document `facts` are known of.
#[must_use]
pub fn before_a_certification_breaks(facts: Option<&Facts>) -> crate::Question {
    super::signed::before_a_certification_breaks(facts)
}

/// A saying of these parts.
pub(super) fn saying(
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
        details: Vec::new(),
        acts: [first, second, None, None, None],
    }
}

/// The signer's name, cut and made harmless.
pub(crate) fn named(name: &SignedName) -> String {
    let (SignedName::Certificate(name) | SignedName::File(name)) = name;
    said(name, NAME_BYTES)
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
        Damage::EndMissing => (
            "The end of this file is missing. What was added to it last, such as a signature, is not \
             shown.",
            "You see the file as it was saved before that. The last save was cut off, perhaps on its way \
             to you. Get the file again from where it came from. The file on disk is as it was.",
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

/// The process that reads `name` ended, for `reason`, and none takes its place.
#[must_use]
pub fn no_longer_read(name: &str, reason: &str) -> Saying {
    saying(
        Subject::NoLongerRead,
        Kind::MayBeWrong,
        format!(
            "{} is no longer read: open it again to go on.",
            said(name, NAME_BYTES)
        ),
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

/// `notes` as sentences, each cut and made harmless.
pub(super) fn facts_of(notes: &[String]) -> Vec<String> {
    crate::plain::sentences(notes)
        .iter()
        .map(|sentence| said(sentence, crate::untrusted::SENTENCE_BYTES))
        .collect()
}

/// `page`, zero-based, is not drawn in all as the file describes it; `notes` say what.
#[must_use]
pub fn page_differs(page: usize, notes: &[String]) -> Saying {
    let mut saying = saying(
        Subject::PageDiffers,
        Kind::MayBeWrong,
        format!(
            "Something on page {} may not look as it was meant.",
            page.saturating_add(1)
        ),
        "This is what was met while the page was drawn.",
        [Some(Act::notices("What Is It?")), None],
    );
    saying.details = facts_of(notes);
    saying
}

/// Something was refused, since the document forbids it and the reader's level is to obey.
#[must_use]
pub fn not_allowed(notes: &[String]) -> Saying {
    let mut saying = saying(
        Subject::NotAllowed,
        Kind::MayBeWrong,
        "This was not done, because the file asks that it is not.",
        "What This Document May Do, in the menus, changes what this program does with such a wish.",
        [Act::command("Decide…", LEVELS), Some(Act::notices("Why?"))],
    );
    saying.details = facts_of(notes);
    saying
}

/// Something was done at the level that warns.
#[must_use]
pub fn done_anyway(notes: &[String]) -> Saying {
    let mut saying = saying(
        Subject::DoneAnyway,
        Kind::Done,
        "Done, though the file asks that it is not.",
        "This program was told to say so and not to stop you.",
        [Act::command("Decide…", LEVELS), None],
    );
    saying.details = facts_of(notes);
    saying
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

/// Why a button of the line can do nothing: said for as long as something done is.
#[must_use]
pub fn why_not(why: &str) -> Saying {
    saying(Subject::NotYet, Kind::CanBeDone, why, "", [None, None])
}

/// `count` things of one kind, in words.
pub(crate) fn counted(count: usize, one: &str, more: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {more}")
    }
}

/// What a mark is and is not, for *Notices*.
const A_MARK: &str = "A mark shows where something is to be taken out. The text or the picture beneath it \
                      is still in the file, where anybody can select, copy or find it, also after a save. \
                      Rest the pointer on a mark, or go to it with Tab, and you see what will stand there.";

/// There are `marks`: said for as long as there are any (ADR 11411).
#[must_use]
pub fn marked(marks: Marks) -> Saying {
    let sentence = match (marks.mine, marks.in_file) {
        (0, _) => {
            "This file has places marked to be blacked out. Nothing is removed yet.".to_owned()
        }
        (1, false) => "1 place is marked. Nothing is removed yet.".to_owned(),
        (mine, false) => format!("{mine} places are marked. Nothing is removed yet."),
        (1, true) => {
            "1 place is marked, beside those this file brought. Nothing is removed yet.".to_owned()
        }
        (mine, true) => format!(
            "{mine} places are marked, beside those this file brought. Nothing is removed yet."
        ),
    };
    let discard = (marks.mine > 0)
        .then(|| Act::command("Discard the Marks", DISCARD))
        .flatten();
    saying(
        Subject::Marks,
        Kind::MayBeWrong,
        sentence,
        A_MARK,
        [Act::command("Take Them Out…", TAKE_OUT), discard],
    )
}

/// What is said of a save made while there are marks, in a window that cannot ask.
pub const SAVED_WITH_MARKS: &str =
    "What you save still has the text and the pictures under the marks: nothing is removed yet.";

/// A save was asked for while there are `marks` (ADR 11411).
#[must_use]
pub fn save_with_marks(marks: Marks) -> Saying {
    let places = if marks.mine == 1 && !marks.in_file {
        "place"
    } else {
        "places"
    };
    saying(
        Subject::SaveWithMarks,
        Kind::Decide,
        format!(
            "What is under the marked {places} stays in the file, and anybody can read it. Save it so?"
        ),
        A_MARK,
        [
            Some(Act::reply("Save with the Marks", Reply::SaveMarked(true))),
            Some(Act::reply("Do Not Save", Reply::SaveMarked(false))),
        ],
    )
}

/// The most bytes of a word looked for that a line repeats.
const WORD_BYTES: usize = 48;

/// `word` is looked for on all `pages` pages (ADR 11412).
#[must_use]
pub fn looking_everywhere(word: &str, matching: Matching, pages: usize) -> Saying {
    saying(
        Subject::EveryPlace,
        Kind::Decide,
        format!(
            "Looking for \"{}\"{} on {}…",
            said(word, WORD_BYTES),
            read_as(matching),
            counted(pages, "page", "pages")
        ),
        "Nothing is marked while it looks. You are told first how many places there are.",
        [Some(Act::reply("Stop", Reply::MarkFound(false))), None],
    )
}

/// How the switches of the find bar have a word read, behind the word; nothing where both are off.
const fn read_as(matching: Matching) -> &'static str {
    match (matching.whole_words, matching.same_capitals) {
        (false, false) => "",
        (true, false) => " as a whole word",
        (false, true) => " in these capitals",
        (true, true) => " as a whole word in these capitals",
    }
}

/// What a search for every place counts and what it does not see, for *Notices*.
fn not_looked_at(matching: Matching) -> String {
    let counted = match (matching.whole_words, matching.same_capitals) {
        (false, false) => {
            "A place counts also where the word is part of a longer one, and capitals make no difference."
        }
        (true, false) => {
            "Whole words is on in the find bar, so a place where the word is part of a longer one is not \
             counted. Capitals make no difference."
        }
        (false, true) => {
            "Same capitals is on in the find bar, so the word written in other capitals is not counted. A \
             place counts also where the word is part of a longer one."
        }
        (true, true) => {
            "Whole words and Same capitals are on in the find bar, so neither the word as part of a longer \
             one nor the word in other capitals is counted."
        }
    };
    format!(
        "{counted} Not looked at are words that are part of a picture, as on a scanned page, and what \
         stands in comments, fields, attached files and the document's own details. Look at the pages \
         yourself before you rely on it."
    )
}

/// What the search came to (ADR 11412).
#[must_use]
pub fn found_everywhere(found: &Found) -> Saying {
    let word = said(&found.word, WORD_BYTES);
    let read_as = read_as(found.matching);
    let notices = Some(Act::notices("What Was Not Looked At"));
    if found.places.is_empty() {
        return saying(
            Subject::EveryPlace,
            Kind::Done,
            format!(
                "\"{word}\"{read_as} stands nowhere in the text here. Pictures were not looked at."
            ),
            not_looked_at(found.matching),
            [notices, None],
        );
    }
    if found.too_many {
        return saying(
            Subject::EveryPlace,
            Kind::Decide,
            format!(
                "\"{word}\"{read_as} stands in more than {MOST_PLACES_AT_ONCE} places, too many to mark at once."
            ),
            "Look for a longer word, or for several one after another.",
            [Some(Act::reply("Leave It", Reply::MarkFound(false))), None],
        );
    }
    let (them, places) = (
        if found.places.len() == 1 {
            "Mark It"
        } else {
            "Mark Them"
        },
        counted(found.places.len(), "place", "places"),
    );
    let mut asked = saying(
        Subject::EveryPlace,
        Kind::Decide,
        format!(
            "\"{word}\"{read_as} stands in {places} on {}.",
            counted(found.pages, "page", "pages")
        ),
        not_looked_at(found.matching),
        [
            Some(Act::reply(them, Reply::MarkFound(true))),
            Some(Act::reply("Leave It", Reply::MarkFound(false))),
        ],
    );
    asked.acts[2] = notices;
    asked
}

/// The search for every place did not come to its end, and `why`.
#[must_use]
pub fn could_not_look(why: &str) -> Saying {
    saying(
        Subject::EveryPlace,
        Kind::MayBeWrong,
        "The document could not be looked through, so nothing is marked.",
        why,
        [Some(Act::notices("Why?")), None],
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

/// The first page of a person who has not said whether their files are remembered (ADR 11402).
#[must_use]
pub fn remember_files() -> Saying {
    saying(
        Subject::RememberFiles,
        Kind::CanBeDone,
        "Remember the files you open, and the page you stopped at in each?",
        if cfg!(windows) {
            "Remembered files are listed under Open Recent, in the File menu, and in the menu of this \
             program's button in the taskbar. The list lies on this machine alone, and holds where each \
             file is, the page and the time, and nothing that stands in the file. Nothing is written until \
             you say yes. Remembered Files, in the File menu, changes it later and forgets one file or all."
        } else {
            "Remembered files are listed under Open Recent, in the File menu. The list lies on this machine \
             alone, and holds where each file is, the page and the time, and nothing that stands in the file. \
             If you say yes, the desktop's own list of recent files is told of them too. Nothing is written \
             until you do. Remembered Files, in the File menu, changes it later and forgets one file or all."
        },
        [
            Some(Act::reply("Remember", Reply::RememberFiles(true))),
            Some(Act::reply("Do Not Remember", Reply::RememberFiles(false))),
        ],
    )
}

/// The answer, or the switch moved.
#[must_use]
pub fn remembers(on: bool) -> Saying {
    if on {
        saying(
            Subject::RememberFiles,
            Kind::Done,
            "The files you open are remembered from now on.",
            "Open Recent, in the File menu, lists them.",
            [None, None],
        )
    } else {
        saying(
            Subject::RememberFiles,
            Kind::Done,
            "No more files are remembered.",
            "What was remembered before is still there until Forget All Files, in the File menu, takes it \
             away.",
            [None, None],
        )
    }
}

/// `sentence` about the files that are remembered, or are not.
#[must_use]
pub fn of_the_files(sentence: &str) -> Saying {
    saying(
        Subject::RememberFiles,
        Kind::Done,
        sentence,
        "",
        [None, None],
    )
}

/// The page, from zero, a person stopped at the last time.
#[must_use]
pub fn stopped_at(page: usize) -> Saying {
    saying(
        Subject::StoppedAt,
        Kind::CanBeDone,
        format!("You were on page {}.", page.saturating_add(1)),
        "It is the page you left this file at the last time.",
        [Some(Act::reply("Go There", Reply::GoToPage(page))), None],
    )
}

/// What led to the pages that were deleted, where anything did. Said once, after it.
#[must_use]
pub fn led_there(led: &viewer_core::LedThere) -> Option<Saying> {
    let mut saying = saying(
        Subject::LedThere,
        Kind::Done,
        format!("{}.", led.says()?),
        "The links are still on their pages and lead nowhere now. The bookmarks went with the pages.",
        [
            led.on
                .first()
                .map(|page| Act::reply("Show", Reply::GoToPage(*page))),
            Act::command("Undo", "Undo"),
        ],
    );
    saying.details = led
        .on
        .iter()
        .map(|page| format!("On page {}.", page.saturating_add(1)))
        .collect();
    Some(saying)
}

/// How many of the people a copy is for the line itself names.
const MOST_NAMED: usize = 4;

/// What the archive is called among the copies.
const ARCHIVE_COPY: &str = "archive copy";

/// What a copy is called in the lines about it.
const fn called(copying: &Copying) -> &'static str {
    match copying {
        Copying::Clean(_) => "clean copy",
        Copying::Locked(_) => "copy with a password",
        Copying::Unlocked => "copy without a password",
        Copying::For(_) => "copy for the people you chose",
        Copying::Unsigned => "copy without signatures",
        Copying::BlackedOut => "file without what is marked",
        Copying::Smaller => "smaller copy",
        Copying::Archive(_) => ARCHIVE_COPY,
    }
}

/// A copy is being made in the worker (ADRs 11330, 11375).
#[must_use]
pub fn copy_begun(copying: &Copying) -> Saying {
    saying(
        Subject::CleanCopy,
        Kind::CanBeDone,
        format!("A {} is being made.", called(copying)),
        "It is written whole and then read again, which takes a while for a large file. You can go on \
         working. Nothing is on the disk until it is finished.",
        [Some(Act::reply("Stop", Reply::StopCleanCopy)), None],
    )
}

/// The copy was stopped (ADR 11330).
#[must_use]
pub fn copy_stopped(copying: &Copying) -> Saying {
    stopped(called(copying))
}

fn stopped(called: &str) -> Saying {
    saying(
        Subject::CleanCopy,
        Kind::Done,
        format!("No {called} was made: you stopped it."),
        "Nothing was written, and this document is as it was.",
        [None, None],
    )
}

/// `saying`, with the button that copies the command line for the same.
fn with_the_command(mut saying: Saying) -> Saying {
    if let Some(first) = saying.acts.first_mut() {
        *first = Some(Act::reply("Copy as a Command", Reply::CopyTheCommand));
    }
    saying
}

/// The command line is on the clipboard: `line`, for whoever wants to see what it is (ADR 11522).
#[must_use]
pub fn command_copied(line: &str) -> Saying {
    saying(
        Subject::CleanCopy,
        Kind::Done,
        "The command is copied, without a password.",
        format!(
            "In a terminal it asks for the password, where nobody sees it typed. It takes the file as it is on the disk. It is: {line}"
        ),
        [None, None],
    )
}

/// The copy is on the disk as `name` (ADRs 11330, 11375, 11452).
#[must_use]
pub fn copy_made(
    copying: &Copying,
    written: &Written,
    made: &crate::clean::Made,
    account: &pdf_transform::redact::Account,
) -> Saying {
    let name = &written.name();
    let done = |sentence: &str, longer: &str| {
        let longer = format!(
            "It is called {}. {longer}{}",
            said(name, NAME_BYTES),
            unsigned(made.signatures)
        );
        saying(
            Subject::CleanCopy,
            Kind::Done,
            sentence,
            longer,
            [None, None],
        )
    };
    match copying {
        Copying::Clean(_) => clean_copy(name, made),
        Copying::Locked(_) => with_the_command(done(
            "The copy with a password is written, and opens only with it.",
            "It was opened again with the password, and refused without it. Nobody can open it without \
             the password. We cannot either. This document is as it was.",
        )),
        Copying::Unlocked => with_the_command(done(
            "The copy without a password is written. Anybody can open it.",
            "It was opened again without one. This document keeps its password.",
        )),
        Copying::For(people) => done(
            &format!(
                "Only these people can open this copy: {}.",
                people.names(MOST_NAMED)
            ),
            &format!(
                "It is for {}. It was opened again, and not without a key. Each opens it with the key that \
                 belongs to their certificate. We cannot open it for anybody. {} This document is as it was.",
                people.names(usize::MAX),
                crate::for_people::NOBODY_CHECKED,
            ),
        ),
        Copying::Smaller | Copying::Archive(_) => a_new_file(written, ""),
        Copying::Unsigned => done(
            "The copy without signatures is written. You can change it as you like.",
            "It has no earlier states either. This document and its signatures are as they were.",
        ),
        Copying::BlackedOut => {
            let mut saying = super::taken_out::done(name, account);
            saying.longer.push_str(&unsigned(made.signatures));
            saying
        }
    }
}

/// What is said of a copy that is without `many` signatures and their boxes (ADR 11519).
fn unsigned(many: usize) -> String {
    match many {
        0 => String::new(),
        1 => " The signature is not in it, and its box on the page is not either. This document keeps \
              both."
            .to_owned(),
        many => format!(
            " The {many} signatures are not in it, and their boxes on the pages are not either. This \
             document keeps them all."
        ),
    }
}

/// The clean copy is on the disk as `name`: how large it is and how large the document, and what it
/// still says of its past, where it does (ADR 11330).
fn clean_copy(name: &str, made: &crate::clean::Made) -> Saying {
    let size = pdf_transform::smaller::size;
    let sizes = format!(
        "{}, the document is {}",
        size(made.bytes.len()),
        size(made.before)
    );
    let name = said(name, NAME_BYTES);
    let signed = unsigned(made.signatures);
    let files = match made.files {
        0 => String::new(),
        1 => " One attached file is in it, as it was put there.".to_owned(),
        many => format!(" {many} attached files are in it, as they were put there."),
    };
    if made.left.is_empty() && !made.stay.is_empty() {
        return saying(
            Subject::CleanCopy,
            Kind::MayBeWrong,
            format!(
                "The clean copy is written, and some notes or fields are not part of its pages: {sizes}."
            ),
            format!(
                "It is called {name}.{files}{signed} The pages look the same with every other. These are notes or \
                 fields still: {}.",
                made.stay.join("; ")
            ),
            [None, None],
        );
    }
    if made.left.is_empty() {
        return saying(
            Subject::CleanCopy,
            Kind::Done,
            format!("The clean copy is written: {sizes}."),
            format!(
                "It is called {name}.{files}{signed} It was read again after it was written. It has no earlier \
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
            "It is called {name}.{files}{signed} It was read again after it was written, and this is still in \
             it: {}.",
            made.left.join("; ")
        ),
        [Some(Act::notices("What Is Left")), None],
    )
}

/// A smaller copy or an archive copy is on the disk: its name and how large it is, how large the document was,
/// and `what` is to be said of it (ADRs 11586, 11658).
#[must_use]
pub fn a_new_file(written: &Written, what: &str) -> Saying {
    let as_it_was = "The document it was made of is as it was.";
    let longer = [what, as_it_was]
        .into_iter()
        .filter(|words| !words.is_empty());
    saying(
        Subject::CleanCopy,
        Kind::Done,
        written.sentence(),
        longer.collect::<Vec<_>>().join(" "),
        [None, None],
    )
}

/// No archive copy was made or written, and `why` (ADR 11658).
#[must_use]
pub fn no_archive_copy(why: &str) -> Saying {
    none_was_made(ARCHIVE_COPY, why)
}

/// The person stopped it.
#[must_use]
pub fn archive_copy_stopped() -> Saying {
    stopped(ARCHIVE_COPY)
}

/// No smaller copy was made or written, and `why` (ADR 11586).
#[must_use]
pub fn not_smaller(why: &str) -> Saying {
    no_copy(&Copying::Smaller, why)
}

/// No copy was made, and `why` (ADR 11330).
#[must_use]
pub fn no_copy(copying: &Copying, why: &str) -> Saying {
    none_was_made(called(copying), why)
}

fn none_was_made(called: &str, why: &str) -> Saying {
    saying(
        Subject::CleanCopy,
        Kind::MayBeWrong,
        format!("No {called} was made. This document is as it was."),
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
        details: Vec::new(),
        acts: if let Some(label) = put_back {
            [
                Some(Act::reply(label, Reply::PutBack)),
                look,
                throw_away,
                None,
                None,
            ]
        } else {
            [look, throw_away, None, None, None]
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

/// A worker has long been reading the document in front; `loses` is
/// [`still_reading`](crate::status::still_reading)'s.
#[must_use]
pub fn slow_to_read(loses: bool) -> Saying {
    saying(
        Subject::SlowPage,
        Kind::Decide,
        "This page is taking long to read.",
        crate::status::still_reading(loses),
        [Act::command("Stop Reading", "Stop Drawing"), None],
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
