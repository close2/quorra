//! What the program has to say to a person, one line at a time above the page (ADRs 10759, 11213).
//!
//! A sentence of the terminal is never seen by somebody who clicked a file. The few that person needs
//! stand here, worded for somebody who knows nothing of the format: one line, one sentence, at most two
//! things to do. A window asks three things:
//!
//! 1. [`Messages::front`] for the line that stands, and how many more there are;
//! 2. [`Messages::all`] for the rest, when the person opens them;
//! 3. [`Messages::look`] whenever its clock says so, since a line about something done goes after
//!    [`STANDS_FOR`].
//!
//! **Nothing stands before page one is seen** ([`Messages::page_seen`]): what arrives earlier waits.
//! **Nothing is lost**: every line is in the list of [`kept`] with its time and its longer words, and so
//! is every line the program prints.
//! **Nothing is said twice for one document**, except what a person did twice.
//!
//! Where the line stands beside the page without moving it is [`room`]'s.
//!
//! A message is a number, two small enumerations and strings, so that a C interface can carry it.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use viewer_core::DocumentId;

use crate::menu::ENTRIES;
use crate::saving::SaveTo;

pub mod about;
mod issuers;
pub mod kept;
pub mod on_paper;
pub mod room;
pub(crate) mod signed;
pub(crate) mod taken_out;
pub mod told;

#[cfg(test)]
mod tests;

/// How long a line about something done stands.
pub const STANDS_FOR: Duration = Duration::from_secs(8);

/// How long the signatures of a document may be under check before the line says so. A person waits this
/// long without wondering what they wait for, and a check that takes less would only make a line blink.
pub const A_MOMENT: Duration = Duration::from_secs(1);

/// What a line is about, in the order lines stand in: what needs an answer first.
///
/// [`Self::Done`] stands second though it matters least. It answers what the person did a moment
/// ago and goes by itself after [`STANDS_FOR`], so the line behind it is back in eight seconds; put
/// last, *Saved.* would wait unseen behind a hint about the form until somebody hid the hint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// The person has something to decide.
    Decide,
    /// Something was done. The line goes by itself.
    Done,
    /// Something may be wrong with what they see.
    MayBeWrong,
    /// Something can be done with this document.
    CanBeDone,
}

impl Kind {
    /// Every kind, in the order lines stand in.
    pub const ALL: [Self; 4] = [Self::Decide, Self::Done, Self::MayBeWrong, Self::CanBeDone];

    /// The word a window that shows no picture puts beside the sentence, and a screen reader says
    /// before it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Decide => "Question",
            Self::MayBeWrong => "Warning",
            Self::CanBeDone => "Hint",
            Self::Done => "Done",
        }
    }

    /// The name of its picture in [`crate::picture`].
    #[must_use]
    pub const fn picture(self) -> &'static str {
        match self {
            Self::Decide => "a question",
            Self::MayBeWrong => "a warning",
            Self::CanBeDone => "a hint",
            Self::Done => "a thing done",
        }
    }
}

/// What a message is about: what makes two of them the same one. Within a [`Kind`] they stand in this
/// order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Subject {
    /// A page that takes long to draw.
    SlowPage,
    /// Where a save is to go, which nobody has said yet.
    WhereToSave,
    /// Whether a document that was changed after it was signed goes to paper as it is.
    OnPaper,
    /// Changes of an earlier sitting that no file holds.
    LeftUnsaved,
    /// A document that is no longer read, the process that read it being gone.
    NoLongerRead,
    /// A file that did not open.
    NotOpened,
    /// Whether a save is made although the text under the marks is in what it writes (ADR 11411).
    SaveWithMarks,
    /// Where a word stands in the whole document, to be blacked out there (ADR 11412).
    EveryPlace,
    /// A copy is being made in the worker, was made, or could not be: the answer to what a person asked,
    /// before what stood already.
    CleanCopy,
    /// Places are marked to be blacked out, and nothing is removed yet (ADR 11411).
    Marks,
    /// What a change does to the document's signatures.
    SignedAndChanged,
    /// What came of asking the issuers whether a certificate was withdrawn.
    Issuers,
    /// The document's signatures are being checked.
    Checking,
    /// How the document's signatures stand.
    Signatures,
    /// The file is damaged.
    Damage,
    /// Its pages may stand in the wrong order.
    PageOrder,
    /// It has no pages.
    NoPages,
    /// It asks for more than this program does.
    AsksForMore,
    /// Its form was made for a program that builds its pages.
    OwnPages,
    /// Part of a page could not be drawn as it is described.
    PageDiffers,
    /// Something was not written.
    NotSaved,
    /// Something was saved, and not into the file itself.
    SavedBeside,
    /// Something was not done, since the document forbids it.
    NotAllowed,
    /// A helper program of ours is not there.
    HelperMissing,
    /// What the author does not want done with it.
    Withheld,
    /// What is changed in it is not kept against a crash.
    NotKept,
    /// The earlier text is still in the file that was saved.
    EarlierText,
    /// The page the person stopped at the last time.
    StoppedAt,
    /// It has fields.
    Fields,
    /// It carries files.
    FilesInside,
    /// Something was written.
    Saved,
    /// Why a button of a line can do nothing yet.
    NotYet,
    /// Something was done though the document asks that it is not.
    DoneAnyway,
    /// The view was turned, and not the file.
    TurnedView,
    /// A page was drawn the slower way.
    SlowerWay,
    /// Whether files are remembered, asked or answered, and what became of one that was forgotten. The
    /// last of all: it hides no word about the document.
    RememberFiles,
    /// What led to pages that are deleted.
    LedThere,
}

impl Subject {
    /// Whether it is said again when it happens again: the answer to something a person did, which
    /// they would otherwise wait for in vain, or a page of its own that is slow.
    const fn comes_again(self) -> bool {
        matches!(
            self,
            Self::SlowPage
                | Self::WhereToSave
                | Self::OnPaper
                | Self::LeftUnsaved
                | Self::NotKept
                | Self::SavedBeside
                | Self::NotOpened
                | Self::SaveWithMarks
                | Self::EveryPlace
                | Self::Marks
                | Self::NotSaved
                | Self::NotAllowed
                | Self::HelperMissing
                | Self::Saved
                | Self::NotYet
                | Self::CleanCopy
                | Self::Issuers
                | Self::DoneAnyway
                | Self::LedThere
                | Self::RememberFiles
        )
    }
}

/// Something a line offers to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Act {
    /// What its button says.
    pub label: &'static str,
    /// What it does.
    pub does: ActDoes,
}

/// What a button of a line does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActDoes {
    /// The command at this place in [`ENTRIES`], as from a menu.
    Command(usize),
    /// *Notices* opens, where the longer words are.
    Notices,
    /// It answers what the line asks.
    Reply(Reply),
}

/// An answer to a line that asks something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    /// Saves go here from now on, and the one that asked is made (ADR 11288).
    SaveTo(SaveTo),
    /// That the earlier text is still in a file is not said again (ADR 11290).
    EarlierTextKnown,
    /// The clean copy being made is stopped, and nothing is written of it (ADR 11330).
    StopCleanCopy,
    /// What was not saved is done again (ADR 11293).
    PutBack,
    /// What was not saved is thrown away.
    ThrowAway,
    /// The document opens as it was signed, beside the one in front, by the signature at this place
    /// ([`viewer_core::SignedBy::place`]).
    ShowSigned(usize),
    /// The document is printed as it is now, though that is not what was signed (ADR 11491).
    PrintAsItIs,
    /// What is changed in this document is kept against a crash although it has a password (ADR
    /// 11292).
    KeepAnyway,
    /// Whether the save that waited is made with the marked text in it (ADR 11411).
    SaveMarked(bool),
    /// The file that was written is opened, beside the document it was made of (ADRs 11452, 11658).
    OpenTheNewFile,
    /// It is shown where it lies.
    ShowInFolder,
    /// It goes to the program for mail, or to whatever the system shares a file by.
    SendTheFile,
    /// The short list of what makes sense with it next ([`crate::errand::ending::Made::next`]).
    NextErrand,
    /// The command line that makes this copy again, onto the clipboard (ADR 11522).
    CopyTheCommand,
    /// Whether every place that was found is marked, or none (ADR 11412).
    MarkFound(bool),
    /// Whether the files the person opens are remembered (ADR 11402).
    RememberFiles(bool),
    /// The page they stopped at, from zero, is shown (ADR 11404).
    GoToPage(usize),
}

impl Act {
    /// The command called `entry` in the one table, under a button that says `label`. `None` where no
    /// command is called so, which `every_line_offers_what_there_is` holds never to be.
    #[must_use]
    pub fn command(label: &'static str, entry: &str) -> Option<Self> {
        ENTRIES
            .iter()
            .position(|known| known.label == entry)
            .map(|place| Self {
                label,
                does: ActDoes::Command(place),
            })
    }

    /// An answer, under a button that says `label`.
    #[must_use]
    pub const fn reply(label: &'static str, reply: Reply) -> Self {
        Self {
            label,
            does: ActDoes::Reply(reply),
        }
    }

    /// The longer words, under a button that says `label`.
    #[must_use]
    pub const fn notices(label: &'static str) -> Self {
        Self {
            label,
            does: ActDoes::Notices,
        }
    }
}

/// Something to say, before it is a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saying {
    /// What it is about.
    pub subject: Subject,
    /// What kind of line it makes.
    pub kind: Kind,
    /// The one sentence.
    pub sentence: String,
    /// The longer words, for *Notices*.
    pub longer: String,
    /// What is known beside them, one sentence each, folded beneath them there.
    pub details: Vec<String>,
    /// What it offers to do, the first of them the likelier. A file that was written has the most: four of its
    /// own, and one of what made it.
    pub acts: [Option<Act>; 5],
}

/// A line that stands or waits to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// Its number, which no other line of this window has.
    pub number: u64,
    /// What it says.
    pub saying: Saying,
    /// The document it is about, or `None` where it is about none.
    document: Option<DocumentId>,
    /// When it goes, once it was looked at in front.
    goes: Option<Instant>,
}

impl Saying {
    /// Whether one of its buttons gives `reply`.
    #[must_use]
    pub fn offers(&self, reply: Reply) -> bool {
        self.acts
            .iter()
            .flatten()
            .any(|act| act.does == ActDoes::Reply(reply))
    }

    /// Whether the line goes once it was there long enough to be read. What says that a file is written stays
    /// until it is put away: it is what the person waited for, and has the file's buttons.
    pub(crate) fn goes_by_itself(&self) -> bool {
        self.subject == Subject::NotYet
            || (self.kind == Kind::Done && !self.offers(Reply::OpenTheNewFile))
    }
}

impl Saying {
    /// Whether a line that was hidden can stand again later: it is about how the document is, and is said
    /// once. What is said each time it happens, a save that failed or a question, was of that moment.
    const fn can_come_back(&self) -> bool {
        !self.subject.comes_again() && !matches!(self.subject, Subject::Checking)
    }
}

impl Message {
    /// What a screen reader is told when the line comes.
    #[must_use]
    pub fn aloud(&self) -> String {
        format!("{}: {}", self.saying.kind.word(), self.saying.sentence)
    }

    /// What its buttons do.
    pub fn acts(&self) -> impl Iterator<Item = Act> + '_ {
        self.saying.acts.iter().flatten().copied()
    }
}

/// The line that stands, and how many wait behind it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Front<'a> {
    /// The line.
    pub message: &'a Message,
    /// How many more there are.
    pub more: usize,
}

impl Front<'_> {
    /// What the button that opens the rest says; nothing where there is no rest.
    #[must_use]
    pub fn more_words(&self) -> Option<String> {
        (self.more > 0).then(|| format!("{} more", self.more))
    }
}

/// What a look at the clock came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    /// Whether another line stands now, or none.
    pub changed: bool,
    /// When to look again; never where nothing goes by itself.
    pub again: Option<Duration>,
}

/// The lines of one window, of all its documents.
#[derive(Debug, Default)]
pub struct Messages {
    /// How many there have been.
    numbered: u64,
    /// How often what stands has changed.
    changes: u64,
    /// Those not yet gone, in the order they came.
    standing: Vec<Message>,
    /// What was said of which document, so that it is not said again.
    said: BTreeSet<(Option<DocumentId>, Subject)>,
    /// The documents a page of which was seen.
    seen: BTreeSet<DocumentId>,
    /// The documents something is still to be said of, by what opening them read.
    expected: BTreeSet<DocumentId>,
    /// The documents of whose signatures a warning was hidden.
    warned: BTreeSet<DocumentId>,
    /// The documents whose signatures are being checked and what each is called, with the moment the
    /// window first waited for it; until [`A_MOMENT`] after that nothing is said (ADR 11528).
    checking: BTreeMap<DocumentId, (String, Option<Instant>)>,
    /// The lines a person hid that still hold and are said once only, for *Show Hidden Notices*.
    hidden: Vec<Message>,
    /// While the document is looked at as somebody signed it, the line that says so, and whether it was put
    /// away. It stands alone: what the others say is of the document as it is (ADR 11509).
    looked: Option<(Message, bool)>,
    /// Whether the pointer or the keyboard is on the line, which keeps it.
    held: bool,
}

impl Messages {
    /// Says `saying` of `document`, or of no document. Whether it makes a line: not where it was said
    /// before.
    ///
    /// A line of the same subject that still stands is replaced by this one, which is the newer word.
    ///
    /// Its words are made a window's here ([`crate::plain`]), whoever wrote them.
    pub fn raise(&mut self, document: Option<DocumentId>, name: &str, mut saying: Saying) -> bool {
        saying.sentence = crate::plain::plain(&saying.sentence).into_owned();
        saying.longer = crate::plain::plain(&saying.longer).into_owned();
        let new = self.said.insert((document, saying.subject));
        if !new && !saying.subject.comes_again() {
            if !saying.details.is_empty() {
                kept::keep_a_line(name, &saying);
            }
            return false;
        }
        // *Notices* has it already, by the sentence the check began with.
        if saying.subject != Subject::Checking {
            kept::keep_a_line(name, &saying);
        }
        let another = |message: &Message| {
            message.document != document || message.saying.subject != saying.subject
        };
        self.standing.retain(another);
        self.hidden.retain(another);
        self.numbered = self.numbered.saturating_add(1);
        self.changes = self.changes.saturating_add(1);
        self.standing.push(Message {
            number: self.numbered,
            saying,
            document,
            goes: None,
        });
        true
    }

    /// Says `saying` of `document` in place of what was said before of the same subject: the comparison
    /// with what was signed knows more than the first look did. A line the person hid comes back only
    /// where it is a warning and the one they hid was none. Whether anything is another.
    pub fn say_better(&mut self, document: DocumentId, name: &str, mut saying: Saying) -> bool {
        saying.sentence = crate::plain::plain(&saying.sentence).into_owned();
        saying.longer = crate::plain::plain(&saying.longer).into_owned();
        let subject = saying.subject;
        let standing = self.standing.iter_mut().find(|message| {
            message.document == Some(document) && message.saying.subject == subject
        });
        if let Some(message) = standing {
            if message.saying == saying {
                return false;
            }
            kept::keep_a_line(name, &saying);
            // Another number, so that a screen reader is told of it.
            self.numbered = self.numbered.saturating_add(1);
            self.changes = self.changes.saturating_add(1);
            message.number = self.numbered;
            message.saying = saying;
            return true;
        }
        let warned = self.warned.contains(&document);
        if self.said.contains(&(Some(document), subject))
            && (saying.kind != Kind::MayBeWrong || warned)
        {
            // Brought back, it says what is known by then.
            let hidden = self.hidden.iter_mut().find(|message| {
                message.document == Some(document) && message.saying.subject == subject
            });
            if let Some(message) = hidden {
                message.saying = saying;
            }
            return false;
        }
        self.said.remove(&(Some(document), subject));
        self.raise(Some(document), name, saying)
    }

    /// [`Self::say_better`] for a line that answers what the person just did, an issuer they had asked or
    /// a list they had read again: one they hid comes back.
    pub fn raise_anew(&mut self, document: DocumentId, name: &str, saying: Saying) {
        let subject = saying.subject;
        let stands = self
            .standing
            .iter()
            .any(|message| message.document == Some(document) && message.saying.subject == subject);
        if !stands {
            self.said.remove(&(Some(document), subject));
        }
        self.say_better(document, name, saying);
    }

    /// [`Self::raise`] for a line that counts something and stands as long as there is any: where one of
    /// its subject stands it says this now, which is no other line and is not listed once more.
    pub fn restate(&mut self, document: Option<DocumentId>, name: &str, saying: Saying) {
        let standing = self.standing.iter_mut().find(|message| {
            message.document == document && message.saying.subject == saying.subject
        });
        if let Some(message) = standing {
            message.saying = saying;
            self.changes = self.changes.saturating_add(1);
        } else {
            self.raise(document, name, saying);
        }
    }

    /// `document`'s page one is on the screen, so what is to be said of it may stand.
    pub fn page_seen(&mut self, document: DocumentId) {
        if self.seen.insert(document) {
            self.changes = self.changes.saturating_add(1);
        }
    }

    /// Whether something is still to be said of `document`: known from opening it, until its facts were
    /// asked for.
    pub fn expect(&mut self, document: DocumentId, expected: bool) {
        if expected {
            self.expected.insert(document);
        } else {
            self.expected.remove(&document);
            self.checking.remove(&document);
            self.withdraw(Some(document), Subject::Checking);
        }
    }

    /// `notes` were told of `document`, called `name`: where they say that its signatures are being
    /// checked, the line says so too once that has taken [`A_MOMENT`], and until
    /// [`Self::expect`] is told that nothing more is to come.
    pub fn told(&mut self, document: DocumentId, name: &str, notes: &[String]) {
        if self.expects(document) && notes == [viewer_core::SIGNATURES_BEING_CHECKED] {
            self.checking.insert(document, (name.to_owned(), None));
            // For the window to look at the clock.
            self.changes = self.changes.saturating_add(1);
        }
    }

    /// Says that the signatures of `document` are being checked, where that takes long. When to look
    /// again, where that is not known yet, and whether it was said now.
    fn say_that_it_checks(
        &mut self,
        document: DocumentId,
        now: Instant,
    ) -> (Option<Duration>, bool) {
        let Some((name, since)) = self.checking.get_mut(&document) else {
            return (None, false);
        };
        let due = since
            .get_or_insert(now)
            .checked_add(A_MOMENT)
            .unwrap_or(now);
        let left = due.saturating_duration_since(now);
        if !left.is_zero() {
            return (Some(left), false);
        }
        let name = std::mem::take(name);
        self.checking.remove(&document);
        (None, self.raise(Some(document), &name, about::checking()))
    }

    /// Whether something is still expected to be said of `document`.
    #[must_use]
    pub fn expects(&self, document: DocumentId) -> bool {
        self.expected.contains(&document)
    }

    /// Whether a row is to be kept for the line while `document` is in front.
    #[must_use]
    pub fn wants_room(&self, document: DocumentId) -> bool {
        self.expects(document) || self.front(document).is_some()
    }

    /// `document` is shown as somebody signed it, and `sentence` says so in place of every other line until
    /// [`Self::looked_enough`].
    pub fn looks(&mut self, document: DocumentId, sentence: &str) {
        self.numbered = self.numbered.saturating_add(1);
        self.changes = self.changes.saturating_add(1);
        let message = Message {
            number: self.numbered,
            saying: about::looked_at(&crate::plain::plain(sentence)),
            document: Some(document),
            goes: None,
        };
        self.looked = Some((message, false));
    }

    /// The document is shown as it is again: the lines stand as they stood.
    pub fn looked_enough(&mut self) {
        if self.looked.take().is_some() {
            self.changes = self.changes.saturating_add(1);
        }
    }

    /// Everything that stands while `document` is in front, first line first.
    #[must_use]
    pub fn all(&self, document: DocumentId) -> Vec<&Message> {
        if let Some((message, put_away)) = &self.looked
            && message.document == Some(document)
        {
            return if *put_away { Vec::new() } else { vec![message] };
        }
        let mut shown: Vec<&Message> = self
            .standing
            .iter()
            .filter(|message| match message.document {
                None => true,
                Some(of) => of == document && self.seen.contains(&of),
            })
            .collect();
        shown.sort_by_key(|message| {
            // Why a button does nothing answers the press on it: behind another line it would be no
            // answer, and it goes by itself.
            let answers = message.saying.subject == Subject::NotYet;
            // That an issuer is being asked stands where the answer will.
            let kind = if message.saying == about::issuers_asked() {
                Kind::Done
            } else {
                message.saying.kind
            };
            (!answers, kind, message.saying.subject, message.number)
        });
        shown
    }

    /// The line that stands while `document` is in front.
    #[must_use]
    pub fn front(&self, document: DocumentId) -> Option<Front<'_>> {
        let all = self.all(document);
        let message = all.first().copied()?;
        Some(Front {
            message,
            more: all.len().saturating_sub(1),
        })
    }

    /// *Hide It*, for the line of this number.
    pub fn hide(&mut self, number: u64) {
        if let Some((message, put_away)) = &mut self.looked
            && message.number == number
        {
            *put_away = true;
            self.changes = self.changes.saturating_add(1);
            return;
        }
        let hidden = self
            .standing
            .iter()
            .find(|message| message.number == number);
        if let Some(message) = hidden
            && message.saying.subject == Subject::Signatures
            && message.saying.kind == Kind::MayBeWrong
            && let Some(document) = message.document
        {
            self.warned.insert(document);
        }
        let comes_back = hidden
            .filter(|message| message.document.is_some() && message.saying.can_come_back())
            .cloned();
        self.take_away(|message| message.number == number);
        self.hidden.extend(comes_back);
    }

    /// *Show Hidden Notices*: the lines about `document` a person hid stand again. Whether there were any.
    pub fn bring_back(&mut self, document: DocumentId) -> bool {
        let (back, rest) = std::mem::take(&mut self.hidden)
            .into_iter()
            .partition::<Vec<_>, _>(|message| message.document == Some(document));
        self.hidden = rest;
        let any = !back.is_empty();
        for message in back {
            self.numbered = self.numbered.saturating_add(1);
            self.changes = self.changes.saturating_add(1);
            // Another number, so that a screen reader is told of it.
            self.standing.push(Message {
                number: self.numbered,
                ..message
            });
        }
        any
    }

    /// What was to be said of `subject` holds no longer: a slow page that is there after all.
    pub fn withdraw(&mut self, document: Option<DocumentId>, subject: Subject) {
        self.take_away(|message| message.document == document && message.saying.subject == subject);
        self.hidden
            .retain(|message| message.document != document || message.saying.subject != subject);
    }

    /// `document` was closed, or another file stands under its number.
    pub fn forget(&mut self, document: DocumentId) {
        self.take_away(|message| message.document == Some(document));
        self.hidden
            .retain(|message| message.document != Some(document));
        self.checking.remove(&document);
        self.said.retain(|(of, _)| *of != Some(document));
        self.seen.remove(&document);
        self.expected.remove(&document);
        self.warned.remove(&document);
    }

    /// The pointer or the keyboard came to the line, or left it. A line that goes by itself has its
    /// whole time again from the moment it is left.
    pub fn hold(&mut self, held: bool) {
        self.held = held;
        for message in &mut self.standing {
            message.goes = None;
        }
    }

    /// Looks at the clock while `document` is in front: a line about something done goes once it has
    /// stood in front for [`STANDS_FOR`], and one that waits behind another has not begun to.
    pub fn look(&mut self, document: DocumentId, now: Instant) -> Look {
        let (soon, mut changed) = self.say_that_it_checks(document, now);
        loop {
            let front = self.front(document).map(|front| {
                let message = front.message;
                (message.number, message.saying.goes_by_itself())
            });
            let Some((number, true)) = front.filter(|_| !self.held) else {
                return Look {
                    changed,
                    again: soon,
                };
            };
            let Some(message) = self
                .standing
                .iter_mut()
                .find(|message| message.number == number)
            else {
                return Look {
                    changed,
                    again: soon,
                };
            };
            let goes = *message
                .goes
                .get_or_insert(now.checked_add(STANDS_FOR).unwrap_or(now));
            let left = goes.saturating_duration_since(now);
            if !left.is_zero() {
                return Look {
                    changed,
                    again: Some(soon.map_or(left, |soon| soon.min(left))),
                };
            }
            self.hide(number);
            changed = true;
        }
    }

    /// Another number whenever something may stand differently, for a window that draws its line only
    /// then.
    #[must_use]
    pub const fn changes(&self) -> u64 {
        self.changes
    }

    /// Takes the lines `gone` names away.
    fn take_away(&mut self, gone: impl Fn(&Message) -> bool) {
        let before = self.standing.len();
        self.standing.retain(|message| !gone(message));
        if self.standing.len() != before {
            self.changes = self.changes.saturating_add(1);
        }
    }
}
