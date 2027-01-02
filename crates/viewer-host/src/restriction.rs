//! `CLAUDE.md`'s four levels as a person sets them, and the question the *ask* level asks.
//!
//! # Why this is here and not in a window
//!
//! [`crate::keys`]'s argument for the third time, and this round is the one where it was cheapest
//! to ignore: **what a window is obeying is shared, and what a widget looks like is a toolkit's.**
//! A menu of four levels for each operation a policy holds one for is a few dozen decisions about
//! wording, order, which entry is ticked and what each one sends, and three windows writing them
//! separately is three
//! answers to every one of those — with the third copy, as ever, being where two hosts stop
//! agreeing. Here it is one list of [`Row`]s; a `gtk4::MenuButton`, a `QMenuBar` and a card this
//! program draws for itself are what a host supplies.
//!
//! It is also where the *state* is, and that is not tidiness either. A menu has to show what the
//! levels are now, and [`viewer_core::Command::Restrict`] carries a whole policy while a menu
//! entry sets one operation of it — so something has to hold the other five. [`Restrictions`] is
//! that something, and it holds both scopes for the same reason `viewer-ffi`'s session does
//! (ADR 1144, ADR 1145).
//!
//! # The two scopes, and why a window's policy needed a second one
//!
//! ADR 0604's rule is that a host-supplied value is a statement about the *reader*: a window keeps
//! its policy for its whole life and every document it opens answers to it. That is right, and it
//! is exactly what cannot say *for this document, ask before copying* — a level set to catch one
//! suspicious file catches every file the window opens afterwards, and a reader who then set it
//! back has changed the policy for documents they were not thinking about. So a document may
//! depart from the window's levels, in as many operations as it likes and no more, for as long as
//! it is open (ADR 1145).
//!
//! # The third group, which is not a restriction
//!
//! Below the two scopes sit the acts a *document* asks this *machine* to do: sending a form
//! (§12.7.6.2), whose four levels are `crate::policy::Submissions` — `refuse`, `ask`, `warn`,
//! `send`, the direction ADR 1155 spelled for links — and opening a file a URI's fragment names
//! inside the document (§O.2.1's `ef`), whose four are `crate::policy::EmbeddedDocuments`. They
//! are here because the owner put the first on this menu (`doc/questions/Q98`) and the second is
//! the same kind of act: global, like the window's own levels, and a person who opens the menu to
//! see what a document may do to them should find what it may do *with* their machine beside it.
//! Neither sends a command, because the viewer never decides either: each level is read by one
//! function in `crate::policy` and nowhere else (ADRs 1291, 1331).
//!
//! # What a host still owns
//!
//! Every pixel, and one thing without any: **what a dismissed question means**. [`DO_NOT`] is the
//! answer a window sends when a person closes the prompt without pressing anything, because going
//! ahead on a question nobody answered would be the *off* level under another name — the choice
//! `pdf-transform` makes for a pipe with `Refusal::Unanswered` and the one [`crate::unanswerable`]
//! makes for a face with no dialogue at all.

use crate::kept_settings::Name;
use crate::policy::{
    EmbeddedDocuments, LaunchedDocuments, MediaFiles, OPENING_EMBEDDED, RUNNING_SCRIPTS, Scripts,
    Submissions,
};
use crate::settings_dialogue::{called, capital};
use pdf_model::restriction::{Level, Operation};
use viewer_core::{
    Command, RestrictionLevel, RestrictionOverride, RestrictionPolicy, RestrictionScope,
};

/// What a person presses to let an operation the document restricts go ahead, this once.
///
/// One word for three windows, so that what a person reads does not depend on which build they
/// picked up — [`crate::password::EXHAUSTED`]'s rule, applied to the other question this program
/// puts.
pub const GO_AHEAD: &str = "Go ahead";

/// What each question's window is called, by what it is about.
///
/// **One set of words for the windows that title a dialogue**, [`GO_AHEAD`]'s rule again. A
/// submission is not a restriction — it is a document asking this machine to do something (ADR
/// 1291) — and a title saying otherwise would be the one sentence a person reads before the
/// question itself (ADR 1303).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject {
    /// An operation the document restricts, held by the viewer until the answer comes back.
    Restricted,
    /// §12.6.4.8's URI, which would start another program on this machine.
    Link,
    /// A file a document named, which would be read from this machine.
    Document,
    /// §12.7.6.2's submission, which would leave this machine.
    Submission,
    /// Table Annex O.4's `fdf` naming an absolute URI, which would be fetched from a server.
    Fetch,
    /// A signature policy's published copy, which would be fetched from the server the signature
    /// names (ADR 1738).
    Policy,
    /// The European Union's trusted lists, which would be fetched from the servers that publish
    /// them (ADR 2886).
    TrustedLists,
    /// A signer's revocation status, which would be fetched from the locations the certificates
    /// name (ADR 4202).
    Revocation,
    /// §O.2.1's `ef`, which would open a file carried inside the document.
    Embedded,
    /// A document's scripts, which would run in a confined worker (RFC 0008 section 6.3).
    Scripts,
    /// Clause 13's media file, which would be handed to this machine's player (ADR 3201).
    Media,
    /// §12.7.6.4's file beside the document, which would be read into its form (ADR 3991).
    Import,
    /// Table 29's `/PageMode /FullScreen`, which would take the whole screen (ADR 3991).
    FullScreen,
    /// A conversion to ISO 19005 whose confined worker is missing, which would run in this
    /// process, unconfined (ADR 4443).
    Unconfined,
    /// A close over work that is in no file (ADR 10054).
    Close,
    /// A close over places marked to be blacked out in a file that is saved (ADR 11411).
    CloseWithMarks,
    /// A change that somebody who certified the document does not allow (ADR 11520).
    Certified,
    /// A document that has put one question after another, and has one more (ADR 10445).
    InARow,
}

impl Subject {
    /// The window's title.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Restricted => "Restricted",
            Self::Link => "Open this link?",
            Self::Document => "Open this document?",
            Self::Submission => "Send this form?",
            Self::Fetch => "Fetch this form data?",
            Self::Policy => "Fetch this signature policy?",
            Self::TrustedLists => "Update the trusted lists?",
            Self::Revocation => "Ask the issuer?",
            Self::Embedded => "Open this embedded document?",
            Self::Scripts => "Run this document's scripts?",
            Self::Media => "Play this media clip?",
            Self::Import => "Read this file into the form?",
            Self::FullScreen => "Open this document full screen?",
            Self::Unconfined => "Convert in this process, unconfined?",
            Self::Close => "Close without saving?",
            Self::CloseWithMarks => "Close with nothing removed yet?",
            Self::Certified => "Change a certified document?",
            Self::InARow => crate::question_queue::IN_A_ROW_TITLE,
        }
    }

    /// What the two buttons say, or the two keys of a card: what they do, where the question is about
    /// more than letting something go ahead (ADR 11126, sentence 4).
    #[must_use]
    pub const fn answers(self) -> Answers {
        match self {
            Self::Close => Answers {
                yes: "Close Without Saving",
                no: "Keep Open",
                instead: None,
            },
            Self::CloseWithMarks => Answers {
                yes: "Close Anyway",
                no: "Keep Open",
                instead: None,
            },
            Self::Certified => Answers {
                yes: "Go On",
                no: "Leave It as It Is",
                instead: Some("Work on a Copy without Signatures"),
            },
            Self::Revocation => Answers {
                yes: "Ask the Issuer",
                no: "Do Not Ask",
                instead: None,
            },
            _ => Answers::GO_AHEAD_OR_NOT,
        }
    }
}

/// What a person presses to leave it undone, and what a window sends for a prompt that was
/// dismissed rather than answered.
pub const DO_NOT: &str = "Do not";

/// What the buttons under a question say, or the keys of a card: two, or three. A question about more than
/// letting something go ahead names what each does (ADR 11126, sentence 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Answers {
    /// The yes.
    pub yes: &'static str,
    /// The no, which a question closed without an answer has too.
    pub no: &'static str,
    /// What is done in its place, for a question that offers a third way; the operation it is about
    /// is then left undone.
    pub instead: Option<&'static str>,
}

impl Answers {
    /// The two of a question that has none of its own.
    pub const GO_AHEAD_OR_NOT: Self = Self {
        yes: GO_AHEAD,
        no: DO_NOT,
        instead: None,
    };
}

/// The heading a window puts over the levels that apply to every document it opens.
pub const WINDOW: &str = "Restrictions in this window";

/// The heading a window puts over the levels the open document departs to.
pub const DOCUMENT: &str = "Restrictions for this document";

/// What a window says under [`DOCUMENT`]: the departure ends when the document does.
pub const DOCUMENT_NOTE: &str =
    "these last as long as this document is open; the next one opened is back at the window's";

/// The entry that gives one operation back to the window's policy.
///
/// Not a fifth level — `CLAUDE.md` names four — but the absence of one, which is why it appears
/// under [`DOCUMENT`] and nowhere else.
pub const INHERIT: &str = "As in Settings";

/// The four levels as a person reads them, in the settings, in *What This Document May Do* and in every
/// window's menu: what happens where the document forbids the thing.
///
/// Each is right beside the thing's name alone. *Printing: Off* reads as printing switched off, and
/// means that the ban is (ADR 11349). `pdf_model::restriction::Level::as_str`'s words are those of the
/// command line and of the file of settings, where the word before them says what is off.
#[must_use]
pub const fn in_words(level: RestrictionLevel) -> &'static str {
    match level {
        RestrictionLevel::Off => "Allow Anyway",
        RestrictionLevel::On => "Obey the Document",
        RestrictionLevel::Ask => "Ask Me",
        RestrictionLevel::Warn => "Allow with a Warning",
    }
}

/// What a window says when a document asks for §12.2's `/HideMenubar`: the command menus go and
/// a button for the levels stands in their place.
///
/// **A documented choice, and `CLAUDE.md` principle 3 is what decides it.** Table 147's entry is
/// "\[a] flag specifying whether to hide the interactive PDF processor's menu bar when the document
/// is active". The bar of `quorra-gtk` and `quorra-qt` holds two things: the key table's command
/// menus, which the flag hides and whose every command stays on its key (ADR 4140), and the way to
/// the reader's own restriction levels, which it does not — obeying the flag over *that* would
/// let a file take away the control over what that file is allowed to do. "\[A] restriction a
/// reader cannot switch off is a restriction imposed on the reader by somebody else's file, and
/// this program is the reader's." What is kept is not kept in silence, which is trap 5: it is
/// answered with this sentence (ADR 1145; `doc/questions/A2234`, ADR 6189).
pub const NOT_THE_DOCUMENTS_TO_HIDE: &str = "this document asks to hide the menu bar, and the \
     menus are hidden; every command is still on its key. What This Document May Do \
     stays, because that is yours to decide (ISO 32000-2 §12.2's /HideMenubar)";

/// Said where a level of the document's own is picked after another file took the front: the menu showed
/// the levels of the one before (ADR 10348).
pub const OF_ANOTHER: &str = "the level was not set: the menu was of a document that is no longer in \
                              front";

/// The heading a window puts over what a document may ask this machine to do.
pub const MACHINE: &str = "What a document may ask this machine to do";

/// What a window says under [`MACHINE`]: the level is the window's, for every document in it.
///
/// Short, because three windows draw it on one line. That the levels run the other way from the
/// restrictions — the permissive end last — is said by their words, `refuse` to `send`.
pub const MACHINE_NOTE: &str = "for every document in this window";

/// The first act under [`MACHINE`], and the name the sentences about its level use.
///
/// Four requests under one level, and the name says each: §12.7.6.2's form, Table Annex O.4's
/// `fdf` fetched from a server, which tells that server the document was opened here (ADR 1527),
/// the copy of a signature's policy document at the URL ETSI EN 319 122-1 clause 5.2.9.2's
/// qualifier names, which tells that server the document is being validated here (ADRs 1728,
/// 1738), and the European Union's trusted lists, which tells their publishers this reader is
/// checking signatures now (ADR 2882).
pub const SUBMITTING: &str =
    "sending a form, or fetching its data, a signature's policy or the trusted lists";

/// One of the acts under [`MACHINE`].
///
/// Closed, and **not** `#[non_exhaustive]`, for [`Scope`]'s reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// §12.7.6.2's submission, a fetched import and a fetched signature policy — [`SUBMITTING`].
    Submitting,
    /// §O.2.1's `ef` — `crate::policy::OPENING_EMBEDDED`.
    OpeningEmbedded,
    /// A document's scripts — `crate::policy::RUNNING_SCRIPTS` (RFC 0008 section 6.3).
    RunningScripts,
    /// §12.6.4.6's non-PDF document handed to this machine's handler.
    LaunchedDocuments,
    /// Clause 13's media file handed to this machine's player (ADR 3201).
    HandingMedia,
    /// §12.7.6.4's import of a file beside the document into its form (ADR 3991).
    ImportingData,
    /// Table 29's `/PageMode /FullScreen` obeyed when the document opens (ADR 3991).
    EnteringFullScreen,
    /// A print job one of whose pages would leave out a mark the document specifies — ADR 4337
    /// point 5's losses, held before the first page (`crate::printing::PRINT_LOSSES`, ADR 4797).
    PrintingWithLosses,
    /// §12.6.4.8's URI handed to this machine's opener — `crate::policy::LINKS` (ADRs 1155, 6693).
    OpeningLinks,
    /// §12.6.4.3's other PDF file, opened beside the one that names it —
    /// `crate::policy::REMOTE_DOCUMENTS` (ADRs 1227, 6693).
    OpeningRemote,
}

impl Act {
    /// Every act, in the order the menu offers them.
    pub const ALL: [Self; 10] = [
        Self::Submitting,
        Self::OpeningEmbedded,
        Self::RunningScripts,
        Self::LaunchedDocuments,
        Self::HandingMedia,
        Self::ImportingData,
        Self::EnteringFullScreen,
        Self::PrintingWithLosses,
        Self::OpeningLinks,
        Self::OpeningRemote,
    ];

    /// The act's name, which heads its levels and begins the sentence about each.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Submitting => SUBMITTING,
            Self::OpeningEmbedded => OPENING_EMBEDDED,
            Self::RunningScripts => RUNNING_SCRIPTS,
            Self::LaunchedDocuments => "opening a launched document in another program",
            Self::HandingMedia => "handing a media clip to this machine's player",
            Self::ImportingData => "reading a file beside the document into its form",
            Self::EnteringFullScreen => "taking the whole screen when a document opens",
            Self::PrintingWithLosses => "printing a job that would leave out one of its marks",
            Self::OpeningLinks => "handing a link's address to another program",
            Self::OpeningRemote => "opening another document a document names",
        }
    }

    /// The clause, for a person who wants to know what the act is.
    #[must_use]
    pub const fn note(self) -> &'static str {
        match self {
            Self::Submitting => {
                "Sending what you filled in to the address the form names, and reading a form's \
                 values from a server"
            }
            Self::OpeningEmbedded => {
                "Opening a file carried inside the document, where the \
                 address of the document asks for it"
            }
            Self::LaunchedDocuments => {
                "A file the document names is opened by the program this machine has for it. \
                 Programs are never started"
            }
            Self::RunningScripts => {
                "Small programs that come with a document. They reach its form and this window, \
                 and nothing else on this machine"
            }
            Self::HandingMedia => {
                "Sound and film of the document, given to this machine's own player"
            }
            Self::ImportingData => {
                "A file the form names is read into it. Only a file beside the document or below \
                 it is read"
            }
            Self::EnteringFullScreen => {
                "The document may ask to be shown on the whole screen. Escape always leaves it"
            }
            Self::PrintingWithLosses => {
                "What cannot be printed is counted before the first page goes to the printer"
            }
            Self::OpeningLinks => {
                "A link to the web or to a mail address is given to the program this machine has \
                 for it. Other kinds of address are refused"
            }
            Self::OpeningRemote => {
                "Another PDF file a link names. Only a file beside the document or below it is \
                 opened"
            }
        }
    }
}

/// A level of one act under [`MACHINE`].
///
/// Separate policy enumerations preserve each act's words — a form is *sent*, a file is
/// *opened*, a script is turned *on* — and a level of one is never a level of another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActLevel {
    /// A level of [`Act::Submitting`].
    Submissions(Submissions),
    /// A level of [`Act::OpeningEmbedded`].
    EmbeddedDocuments(EmbeddedDocuments),
    /// A level of [`Act::RunningScripts`].
    Scripts(Scripts),
    /// A level of [`Act::LaunchedDocuments`].
    LaunchedDocuments(LaunchedDocuments),
    /// A level of [`Act::HandingMedia`].
    MediaFiles(MediaFiles),
    /// A level of [`Act::ImportingData`].
    ImportedData(crate::ImportedData),
    /// A level of [`Act::EnteringFullScreen`].
    FullScreen(crate::FullScreen),
    /// A level of [`Act::PrintingWithLosses`].
    PrintLosses(crate::printing::PrintLosses),
    /// A level of [`Act::OpeningLinks`].
    Links(crate::Links),
    /// A level of [`Act::OpeningRemote`].
    RemoteDocuments(crate::RemoteDocuments),
}

impl ActLevel {
    /// Which act it is a level of.
    #[must_use]
    pub const fn act(self) -> Act {
        match self {
            Self::Submissions(_) => Act::Submitting,
            Self::EmbeddedDocuments(_) => Act::OpeningEmbedded,
            Self::Scripts(_) => Act::RunningScripts,
            Self::LaunchedDocuments(_) => Act::LaunchedDocuments,
            Self::MediaFiles(_) => Act::HandingMedia,
            Self::ImportedData(_) => Act::ImportingData,
            Self::FullScreen(_) => Act::EnteringFullScreen,
            Self::PrintLosses(_) => Act::PrintingWithLosses,
            Self::Links(_) => Act::OpeningLinks,
            Self::RemoteDocuments(_) => Act::OpeningRemote,
        }
    }

    /// The word a person reads for it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Submissions(level) => level.as_str(),
            Self::EmbeddedDocuments(level) => level.as_str(),
            Self::Scripts(level) => level.as_str(),
            Self::LaunchedDocuments(level) => level.as_str(),
            Self::MediaFiles(level) => level.as_str(),
            Self::ImportedData(level) => level.as_str(),
            Self::FullScreen(level) => level.as_str(),
            Self::PrintLosses(level) => level.as_str(),
            Self::Links(level) => level.as_str(),
            Self::RemoteDocuments(level) => level.as_str(),
        }
    }
}

/// Which of a reader's two policies an entry sets.
///
/// Closed, and **not** `#[non_exhaustive]`, for `doc/ui-boundary.md`'s reason: a host that grew a
/// catch-all arm here is a host where the next scope goes to be ignored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Every document this window has open, and every one it opens afterwards.
    Window,
    /// The document in front of the person, until it closes.
    Document,
}

impl Scope {
    /// Both of them, in the order a menu offers them: the window a person set at launch, then the
    /// document in front of them.
    pub const ALL: [Self; 2] = [Self::Window, Self::Document];

    /// The heading a window puts over this scope's levels.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Window => WINDOW,
            Self::Document => DOCUMENT,
        }
    }

    /// What that scope means, where it is not the obvious one — empty for [`Scope::Window`].
    #[must_use]
    pub const fn note(self) -> &'static str {
        match self {
            Self::Window => "",
            Self::Document => DOCUMENT_NOTE,
        }
    }
}

/// One level a person picked, for one operation, in one scope.
///
/// Copy, and carrying no string, so that a toolkit can hand it to a callback that outlives the
/// menu that produced it — which every one of the three does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chose {
    /// Which policy it sets.
    pub scope: Scope,
    /// Which operation's level.
    pub operation: Operation,
    /// The level, or `None` for [`INHERIT`] — which is only ever [`Scope::Document`]'s.
    pub level: Option<RestrictionLevel>,
}

/// One level a person can pick, with the words and the tick a toolkit draws it from.
///
/// **What a menu is made of, asked one group at a time** ([`Restrictions::entries`]). GTK and Qt
/// build a submenu per scope and a submenu per operation, so they walk the two lists this crate
/// already enumerates and ask for the entries of each; `viewer-ui` draws one card and takes
/// [`Restrictions::rows`] instead. Neither re-derives the nesting from the other's shape, which is
/// what a single flat list would have made both of them do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// [`in_words`]' words, or [`INHERIT`].
    pub label: &'static str,
    /// Whether this is the level that stands now — what a toolkit draws a tick or a radio for.
    pub chosen: bool,
    /// What choosing it means.
    pub chose: Chose,
}

/// One line of the menu, at one of its three depths.
///
/// **One flat list rather than a tree**, because the three windows that draw it need different
/// things from a tree and the same thing from a list: GTK and Qt push a submenu when the depth
/// goes up and pop it when it comes down, and the card `viewer-ui` draws is a list already. A
/// tree would have been a third shape nobody asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    /// A heading naming one of the two scopes.
    Scope {
        /// [`WINDOW`] or [`DOCUMENT`].
        label: &'static str,
        /// What that scope means, where it is not the obvious one. Empty for [`Scope::Window`].
        note: &'static str,
        /// Which scope it heads.
        scope: Scope,
    },
    /// A heading naming one operation, under the scope above it.
    Operation {
        /// The operation's name, as the settings have it.
        label: &'static str,
        /// Which operation it heads.
        operation: Operation,
    },
    /// A level a person can choose, under the operation above it.
    Level(Entry),
    /// The heading over what a document may ask this machine to do — [`MACHINE`].
    Machine {
        /// [`MACHINE`].
        label: &'static str,
        /// [`MACHINE_NOTE`].
        note: &'static str,
    },
    /// One act under [`Row::Machine`] — [`Act::label`] and [`Act::note`].
    Act {
        /// [`Act::label`].
        label: &'static str,
        /// [`Act::note`].
        note: &'static str,
    },
    /// A level of the act above it a person can choose.
    ActLevel(ActEntry),
}

/// One level of an act under [`MACHINE`], with the tick a toolkit draws it from.
///
/// [`Entry`]'s shape, and a type of its own because what choosing it means is not a [`Chose`]: it
/// sets a value the host reads, and sends the viewer nothing (ADRs 1291, 1331).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActEntry {
    /// [`ActLevel::as_str`]'s word.
    pub label: &'static str,
    /// Whether this is the level that stands now.
    pub chosen: bool,
    /// The level choosing it sets.
    pub level: ActLevel,
}

/// The words of one [`viewer_core::Event::Asking`], from [`asked`].
///
/// Two strings rather than one because the hosts draw them differently and none of them may make
/// that up — [`crate::password::Wording`]'s rule, and this is the same question shape one clause
/// over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// What the document asserts, as `viewer-core` worded it, ending in *is waiting on your
    /// answer*.
    pub reasons: String,
    /// What this reader set, and what the two answers do about it.
    pub choice: String,
}

/// What a question says under its first line where what it counts is listed one by one under it, since the
/// list may begin where a person has not scrolled to.
pub const EACH_BELOW: &str = "Every one of them is listed further down, with its page.";

/// The same where the list does not hold every one of them, which its first line says
/// ([`SOME_OF_THEM`]).
pub const SOME_BELOW: &str =
    "They are too many to list. As many as fit are further down, each with its page.";

/// How the first line of a list begins that does not hold all of what it lists.
pub const SOME_OF_THEM: &str = "Not all of them:";

impl Question {
    /// The same question with every one of what it counts below it, for a window that scrolls what a
    /// document wants and so keeps the answers in sight ([`crate::printing::Held::Ask`]'s `each`). The
    /// question itself where nothing is listed.
    #[must_use]
    pub fn with_each(&self, each: &str) -> Self {
        if each.is_empty() {
            return self.clone();
        }
        let (first, rest) = self
            .reasons
            .split_once('\n')
            .unwrap_or((self.reasons.as_str(), ""));
        let below = if each.starts_with(SOME_OF_THEM) {
            SOME_BELOW
        } else {
            EACH_BELOW
        };
        Self {
            reasons: format!("{first}\n{below}\n{rest}\n\n{each}"),
            choice: self.choice.clone(),
        }
    }
}

/// What a window puts in front of a person when [`viewer_core::Event::Asking`] arrives.
///
/// The notes are the document's own reason and the operation's word is in them already; what this
/// adds is the two things only a host can say — that *ask* is a level this reader chose, and that
/// answering does not change it. A person who wanted the question to stop being asked has
/// [`Restrictions`]'s menu for that, and saying so here is what keeps a prompt from being read as
/// a program that has made up its mind.
///
/// The notes reach a confined window through its worker's hands, so they are written as every
/// sentence of a worker's is: escaped, on one line, and cut at one sentence's length, which leaves
/// this program's own words and the two answers in sight below them. No act is read out of them.
#[must_use]
pub fn asked(operation: Operation, notes: &[String]) -> Question {
    Question {
        reasons: crate::untrusted::said(&notes.join("; "), crate::untrusted::SENTENCE_BYTES),
        choice: format!(
            "You have set this reader to ask before {operation}. \"{GO_AHEAD}\" does it this once \
             and leaves the level where it is; \"{DO_NOT}\" leaves it undone. The decision is \
             yours and not the document's.",
            operation = operation.as_str()
        ),
    }
}

/// What a window says after a person declined.
///
/// **`viewer-core` says nothing at all on a `no`, deliberately** — a question declined is neither
/// the document doing something nor this program refusing (ADR 0814) — and that leaves the one
/// fact a person is owed unsaid: the thing they asked for did not happen. It is a host's sentence
/// because it is about what the *person* did, and it is said rather than swallowed because a
/// window that goes quiet is trap 5 wearing a dialogue.
#[must_use]
pub fn declined(operation: Operation) -> String {
    format!(
        "{} was not done, because you answered \"{}\"",
        operation.as_str(),
        answers_about(operation).no
    )
}

/// What a window says after a person let `operation` go ahead. It stands where [`declined`] of an earlier
/// question may still stand, which is then no longer so.
#[must_use]
pub fn went_ahead(operation: Operation) -> String {
    format!(
        "{} goes ahead, because you answered \"{}\"",
        operation.as_str(),
        answers_about(operation).yes
    )
}

/// What the buttons said under the question about `operation`.
const fn answers_about(operation: Operation) -> Answers {
    match operation {
        Operation::BreakCertification => Subject::Certified.answers(),
        _ => Subject::Restricted.answers(),
    }
}

/// What the viewer must be told when a person picks a level of an act under [`MACHINE`], or
/// `None` where the level is the host's alone.
///
/// Sending a form, opening an embedded file, handing a launched document to a handler or a link to
/// an opener, and opening a file a document names beside it are
/// the host's own acts: their levels are read where the host does them (ADRs 1291, 1331, 2185).
/// A script runs inside the view state the viewer holds, so its level reaches it as a runner,
/// and a window sends what this answers right after [`Restrictions::set`] (ADR 1616).
#[must_use]
pub fn told(level: ActLevel) -> Option<Command> {
    match level {
        ActLevel::Submissions(_)
        | ActLevel::EmbeddedDocuments(_)
        | ActLevel::LaunchedDocuments(_)
        | ActLevel::MediaFiles(_)
        | ActLevel::ImportedData(_)
        | ActLevel::FullScreen(_)
        | ActLevel::PrintLosses(_)
        | ActLevel::Links(_)
        | ActLevel::RemoteDocuments(_) => None,
        ActLevel::Scripts(level) => Some(Command::Scripts(crate::policy::scripting(level))),
    }
}

/// What a window says when a person picks a level of an act under [`MACHINE`] out of the menu.
///
/// [`chosen`]'s sentence, for its reason: the level a person just set has no appearance.
#[must_use]
pub fn act_chosen(level: ActLevel) -> String {
    format!(
        "{}: now \"{}\" in this window",
        called(Name::Act(level.act())),
        capital(level.as_str())
    )
}

/// What a window says when a person picks a level out of the menu.
///
/// **Said rather than left to the tick**, for two reasons that are the same reason: a menu closes
/// over the sentence it changed, and the level a person just set is the one thing the window
/// cannot show them afterwards — a policy has no appearance. It also puts the change where the
/// `Xvfb` runs this project checks a window with can read it, which is what every other decision
/// in these hosts is checked by (`crate::policy::refused`'s terminal, one clause over).
///
/// It names the operation as its row does. The word a command line takes for it is not a person's.
#[must_use]
pub fn chosen(chose: Chose) -> String {
    format!(
        "{}: now \"{}\" {}",
        called(Name::Restriction(chose.operation)),
        chose.level.map_or(INHERIT, in_words),
        match chose.scope {
            Scope::Window => "in this window",
            Scope::Document => "for this document",
        }
    )
}

/// The two policies a window holds, and the menu that edits them.
///
/// A host builds one from whatever its command line said and keeps it for the window's life;
/// [`Self::rows`] is what its chrome draws and [`Self::chose`] is what a click comes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Restrictions {
    /// The window's own levels — what `--restrictions=` set and what a document inherits.
    window: RestrictionPolicy,
    /// What the open document departs from them in.
    document: RestrictionOverride,
    /// What §12.7.6.2's submission does on this machine — global, and `ask` until a person picks
    /// another (ADR 1291).
    submissions: Submissions,
    /// What §O.2.1's `ef` does on this machine — global, and `ask` until a person picks another
    /// (ADR 1331).
    embedded: EmbeddedDocuments,
    /// Whether a document's scripts run — global, and `off` until a person picks another (ADR
    /// 1616).
    scripts: Scripts,
    /// What a launch action may hand to another program.
    launched: LaunchedDocuments,
    /// What a media clip may be handed to this machine's player at — `ask` until a person picks
    /// another (ADR 3201).
    media: MediaFiles,
    import_data: crate::ImportedData,
    full_screen: crate::FullScreen,
    print_losses: crate::printing::PrintLosses,
    /// What §12.6.4.8's URI is handed over at — `ask` until a person picks another (ADR 1155).
    links: crate::Links,
    /// What §12.6.4.3's other file is opened at — `ask` until a person picks another (ADR 1227).
    remote_documents: crate::RemoteDocuments,
}

/// The levels `act` can have, the strictest first, in the order every window lists them.
pub(crate) fn levels_of(act: Act) -> [ActLevel; 4] {
    match act {
        Act::Submitting => Submissions::ALL.map(ActLevel::Submissions),
        Act::OpeningEmbedded => EmbeddedDocuments::ALL.map(ActLevel::EmbeddedDocuments),
        Act::RunningScripts => Scripts::ALL.map(ActLevel::Scripts),
        Act::LaunchedDocuments => LaunchedDocuments::ALL.map(ActLevel::LaunchedDocuments),
        Act::HandingMedia => MediaFiles::ALL.map(ActLevel::MediaFiles),
        Act::ImportingData => crate::ImportedData::ALL.map(ActLevel::ImportedData),
        Act::EnteringFullScreen => crate::FullScreen::ALL.map(ActLevel::FullScreen),
        Act::PrintingWithLosses => crate::printing::PrintLosses::ALL.map(ActLevel::PrintLosses),
        Act::OpeningLinks => crate::Links::ALL.map(ActLevel::Links),
        Act::OpeningRemote => crate::RemoteDocuments::ALL.map(ActLevel::RemoteDocuments),
    }
}

impl Restrictions {
    /// The same, with one act's level where the command line named one.
    #[must_use]
    pub const fn with(mut self, level: ActLevel) -> Self {
        self.set(level);
        self
    }

    /// A window at the levels its command line asked for, with no document departing from them.
    #[must_use]
    pub const fn new(window: RestrictionPolicy) -> Self {
        Self {
            window,
            document: RestrictionOverride::NONE,
            submissions: Submissions::Ask,
            embedded: EmbeddedDocuments::Ask,
            scripts: Scripts::Off,
            launched: LaunchedDocuments::Ask,
            media: MediaFiles::Ask,
            import_data: crate::ImportedData::Ask,
            full_screen: crate::FullScreen::Ask,
            print_losses: crate::printing::PrintLosses::Ask,
            links: crate::Links::Ask,
            remote_documents: crate::RemoteDocuments::Ask,
        }
    }

    /// The level `crate::policy::may_submit` is asked at — the one place a window reads it.
    #[must_use]
    pub const fn submissions(self) -> Submissions {
        self.submissions
    }

    /// The level `crate::policy::may_open_extracted` is asked at — the one place a window reads
    /// it.
    #[must_use]
    pub const fn embedded_documents(self) -> EmbeddedDocuments {
        self.embedded
    }

    /// The level `crate::policy::scripting` is asked at — what a window sends the viewer.
    #[must_use]
    pub const fn scripts(self) -> Scripts {
        self.scripts
    }

    /// The level a launch action is asked at, shared with the menu that changes it.
    #[must_use]
    pub const fn launched_documents(self) -> LaunchedDocuments {
        self.launched
    }

    /// The level a media clip is handed over at, shared with the menu that changes it.
    #[must_use]
    pub const fn media_files(self) -> MediaFiles {
        self.media
    }

    /// The level §12.7.6.4's import of a file beside the document is at (ADR 3991).
    #[must_use]
    pub const fn import_data(self) -> crate::ImportedData {
        self.import_data
    }

    /// The level Table 29's `/PageMode /FullScreen` is obeyed at (ADR 3991).
    #[must_use]
    pub const fn full_screen(self) -> crate::FullScreen {
        self.full_screen
    }

    /// The level a print job that would leave out a mark is held at, which every print route's
    /// `crate::printing::hold` reads (ADR 4797).
    #[must_use]
    pub const fn print_losses(self) -> crate::printing::PrintLosses {
        self.print_losses
    }

    /// The level `crate::policy::link` is asked at — the one place a window reads it.
    #[must_use]
    pub const fn links(self) -> crate::Links {
        self.links
    }

    /// The level `crate::policy::remote` is asked at — the one place a window reads it.
    #[must_use]
    pub const fn remote_documents(self) -> crate::RemoteDocuments {
        self.remote_documents
    }

    /// Sets one act's level, which is what a [`Row::ActLevel`] comes to. What the viewer is told
    /// of it, where it is told anything, is [`told`]'s.
    pub const fn set(&mut self, level: ActLevel) {
        match level {
            ActLevel::Submissions(level) => self.submissions = level,
            ActLevel::EmbeddedDocuments(level) => self.embedded = level,
            ActLevel::Scripts(level) => self.scripts = level,
            ActLevel::LaunchedDocuments(level) => self.launched = level,
            ActLevel::MediaFiles(level) => self.media = level,
            ActLevel::ImportedData(level) => self.import_data = level,
            ActLevel::FullScreen(level) => self.full_screen = level,
            ActLevel::PrintLosses(level) => self.print_losses = level,
            ActLevel::Links(level) => self.links = level,
            ActLevel::RemoteDocuments(level) => self.remote_documents = level,
        }
    }

    /// The level `act` stands at.
    #[must_use]
    pub const fn level_of(self, act: Act) -> ActLevel {
        match act {
            Act::Submitting => ActLevel::Submissions(self.submissions),
            Act::OpeningEmbedded => ActLevel::EmbeddedDocuments(self.embedded),
            Act::RunningScripts => ActLevel::Scripts(self.scripts),
            Act::LaunchedDocuments => ActLevel::LaunchedDocuments(self.launched),
            Act::HandingMedia => ActLevel::MediaFiles(self.media),
            Act::ImportingData => ActLevel::ImportedData(self.import_data),
            Act::EnteringFullScreen => ActLevel::FullScreen(self.full_screen),
            Act::PrintingWithLosses => ActLevel::PrintLosses(self.print_losses),
            Act::OpeningLinks => ActLevel::Links(self.links),
            Act::OpeningRemote => ActLevel::RemoteDocuments(self.remote_documents),
        }
    }

    /// The four levels of one act, and which of them stands.
    #[must_use]
    pub fn act_entries(self, act: Act) -> Vec<ActEntry> {
        let stands = self.level_of(act);
        levels_of(act)
            .into_iter()
            .map(|level| ActEntry {
                label: level.as_str(),
                chosen: level == stands,
                level,
            })
            .collect()
    }

    /// One machine act's heading and levels, for a host that offers only that act.
    #[must_use]
    pub fn act_rows(self, act: Act) -> Vec<Row> {
        let mut rows = vec![Row::Act {
            label: act.label(),
            note: act.note(),
        }];
        rows.extend(self.act_entries(act).into_iter().map(Row::ActLevel));
        rows
    }

    /// The window's levels, which is what a host sends before it opens a document.
    #[must_use]
    pub const fn window(self) -> RestrictionPolicy {
        self.window
    }

    /// What the open document departs from them in.
    #[must_use]
    pub const fn document(self) -> RestrictionOverride {
        self.document
    }

    /// Puts back the departures of a document this window is bringing to the front.
    ///
    /// **The other half of [`Self::document`], and it exists because a window may hold more than
    /// one document.** The *window's* levels are shared by every tab, and the departures are the
    /// one thing in this type that belongs to a file: `viewer_core` already keeps them beside the
    /// document they are about (ADR 1145), so a window switching tabs has to move its menu's ticks
    /// to match rather than send anything. ADR 1264.
    pub const fn depart(&mut self, departures: RestrictionOverride) {
        self.document = departures;
    }

    /// Whether the open document is being treated differently from the rest — what a window says
    /// out loud, for [`declined`]'s reason.
    #[must_use]
    pub fn departs(self) -> bool {
        self.document.departs()
    }

    /// A document opened: the departures are gone.
    ///
    /// **The same thing `viewer_core::Open` does, mirrored here**, and a host that did not do it
    /// would show a menu ticking the last document's departures while the viewer answered to
    /// none. [`crate::password::Asking::opened`] is driven from the same event and for a version
    /// of the same reason.
    pub fn opened(&mut self) {
        self.document = RestrictionOverride::NONE;
    }

    /// The menu, whole: two scopes, every operation in each, four levels each and one way back —
    /// and then [`MACHINE`]'s acts and four levels each.
    ///
    /// Built on demand rather than held, because it is a function of two values a host already
    /// has and because a window that built it at startup would have built it before anything
    /// could be restricted — `CLAUDE.md` section 2's rule that nothing page one does not need
    /// happens before page one.
    #[must_use]
    pub fn rows(self) -> Vec<Row> {
        let mut rows = Vec::new();
        for scope in Scope::ALL {
            rows.push(Row::Scope {
                label: scope.label(),
                note: scope.note(),
                scope,
            });
            for operation in RestrictionPolicy::OPERATIONS {
                rows.push(Row::Operation {
                    label: called(Name::Restriction(operation)),
                    operation,
                });
                rows.extend(self.entries(scope, operation).into_iter().map(Row::Level));
            }
        }
        rows.push(Row::Machine {
            label: MACHINE,
            note: MACHINE_NOTE,
        });
        for act in Act::ALL {
            rows.push(Row::Act {
                label: act.label(),
                note: act.note(),
            });
            rows.extend(self.act_entries(act).into_iter().map(Row::ActLevel));
        }
        rows
    }

    /// The headings a menu bar puts up, one per group [`Restrictions::rows`] opens, in its order.
    ///
    /// **Taken from the rows rather than from [`Scope::ALL`]**, because the rows have three groups
    /// and the scopes are two of them: a bar built from the scopes has no heading for [`MACHINE`],
    /// and a window nesting the rows under it drops that group's levels on the floor.
    ///
    /// **The label alone, without the group's note.** A bar lays its headings out on one line, and
    /// the document scope's note is a sentence that would push the third heading off its end. The
    /// note is in the group's row, where a window puts it inside the menu it heads (ADR 1303).
    #[must_use]
    pub fn headings(self) -> Vec<&'static str> {
        self.rows()
            .into_iter()
            .filter_map(|row| match row {
                Row::Scope { label, .. } | Row::Machine { label, .. } => Some(label),
                Row::Operation { .. } | Row::Level(_) | Row::Act { .. } | Row::ActLevel(_) => None,
            })
            .collect()
    }

    /// The levels one operation offers in one scope, and which of them stands.
    ///
    /// `CLAUDE.md`'s four everywhere, and under [`Scope::Document`] a fifth entry that is not a
    /// level — [`INHERIT`], which takes the departure away again. A window that offered no way
    /// back would have made an override a thing a reader can enter and not leave, which is the
    /// shape `CLAUDE.md`'s own sentence about turning restrictions off forbids.
    #[must_use]
    pub fn entries(self, scope: Scope, operation: Operation) -> Vec<Entry> {
        let stands = self.stands(scope, operation);
        let mut entries: Vec<Entry> = [Level::Off, Level::On, Level::Ask, Level::Warn]
            .into_iter()
            .map(named)
            .map(|level| Entry {
                label: in_words(level),
                chosen: stands == Some(level),
                chose: Chose {
                    scope,
                    operation,
                    level: Some(level),
                },
            })
            .collect();
        if scope == Scope::Document {
            entries.push(Entry {
                label: INHERIT,
                chosen: stands.is_none(),
                chose: Chose {
                    scope,
                    operation,
                    level: None,
                },
            });
        }
        entries
    }

    /// What a person's choice changes, and the command that tells the viewer.
    ///
    /// The whole of a menu's arithmetic, in one place: a level chosen for one operation leaves the
    /// other five where they were, which is why this crate holds them at all
    /// ([`viewer_core::Command::Restrict`] carries a policy and a menu entry sets an operation).
    pub fn chose(&mut self, chose: Chose) -> Command {
        match chose.scope {
            Scope::Window => {
                // A window entry has a level: `INHERIT` is `Scope::Document`'s alone, and a
                // window with nothing to inherit from would be a policy with a hole in it. A
                // `None` here leaves the levels exactly as they were rather than inventing one.
                if let Some(level) = chose.level {
                    self.window = self.window.with(chose.operation, level);
                }
                Command::Restrict(RestrictionScope::Window(self.window))
            }
            Scope::Document => {
                self.document = self.document.with(chose.operation, chose.level);
                Command::Restrict(RestrictionScope::Document(self.document))
            }
        }
    }

    /// The level that stands for one operation in one scope, which is what a tick is drawn from.
    fn stands(self, scope: Scope, operation: Operation) -> Option<RestrictionLevel> {
        match scope {
            Scope::Window => Some(self.window.level(operation)),
            Scope::Document => self.document.level(operation),
        }
    }
}

/// The same level in this crate's vocabulary as `pdf-model`'s.
///
/// `viewer_core::RestrictionLevel::level` is this read the other way round; the four levels
/// themselves live in `pdf_model::restriction::Level`, which is what [`crate::restrictions`]
/// parses a command line into.
const fn named(level: Level) -> RestrictionLevel {
    match level {
        Level::Off => RestrictionLevel::Off,
        Level::On => RestrictionLevel::On,
        Level::Ask => RestrictionLevel::Ask,
        Level::Warn => RestrictionLevel::Warn,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Chose, DO_NOT, GO_AHEAD, INHERIT, MACHINE, Restrictions, Row, Scope, asked, declined,
    };
    use pdf_model::restriction::Operation;
    use viewer_core::{Command, RestrictionLevel, RestrictionPolicy, RestrictionScope};

    /// What a person reads for the four levels, in the order every window lists them.
    const LEVELS: [&str; 4] = [
        "Allow Anyway",
        "Obey the Document",
        "Ask Me",
        "Allow with a Warning",
    ];

    /// The levels a menu offers for one operation in one scope, in the order it offers them.
    fn levels(rows: &[Row], scope: Scope, operation: Operation) -> Vec<(&'static str, bool)> {
        rows.iter()
            .filter_map(|row| match row {
                Row::Level(entry)
                    if entry.chose.scope == scope && entry.chose.operation == operation =>
                {
                    Some((entry.label, entry.chosen))
                }
                _ => None,
            })
            .collect()
    }

    /// A bar has a heading for every group the rows open, the machine's third among them.
    ///
    /// A bar built from [`Scope::ALL`] has two headings for three groups, and a window nesting the
    /// rows under it shows no menu for the third — the submission's levels. This holds the headings
    /// to the rows they head (ADR 1303).
    #[test]
    fn launch_menu_and_dispatch_reader_share_every_level() {
        use super::{Act, ActLevel, LaunchedDocuments};

        let mut restrictions = Restrictions::new(RestrictionPolicy::default());
        assert_eq!(
            restrictions.launched_documents(),
            LaunchedDocuments::default()
        );
        for level in LaunchedDocuments::ALL {
            restrictions.set(ActLevel::LaunchedDocuments(level));
            assert_eq!(restrictions.launched_documents(), level);
            let entries = restrictions.act_entries(Act::LaunchedDocuments);
            assert_eq!(entries.len(), 4);
            assert_eq!(entries.iter().filter(|entry| entry.chosen).count(), 1);
            assert!(
                entries
                    .iter()
                    .any(|entry| entry.chosen && entry.level == ActLevel::LaunchedDocuments(level))
            );
            assert_eq!(restrictions.act_rows(Act::LaunchedDocuments).len(), 5);
        }
    }

    /// The media level's menu offers its four levels, `ask` standing at first, and the level a
    /// person picks is the one the window reads; the viewer is told nothing, because handing a
    /// clip over is the host's own act (ADR 3201).
    #[test]
    fn the_media_menu_and_the_window_share_every_level() {
        use super::{Act, ActLevel, MediaFiles, told};

        let mut restrictions = Restrictions::new(RestrictionPolicy::default());
        assert_eq!(restrictions.media_files(), MediaFiles::Ask);
        for level in MediaFiles::ALL {
            restrictions.set(ActLevel::MediaFiles(level));
            assert_eq!(restrictions.media_files(), level);
            let entries = restrictions.act_entries(Act::HandingMedia);
            assert_eq!(entries.len(), 4);
            assert!(
                entries
                    .iter()
                    .all(|entry| entry.chosen == (entry.level == ActLevel::MediaFiles(level)))
            );
            assert_eq!(restrictions.act_rows(Act::HandingMedia).len(), 5);
            assert!(told(ActLevel::MediaFiles(level)).is_none());
        }
    }

    /// What the window says of a level that was picked is in the words of the dialogue, and none of the
    /// words the program itself has for an operation or a level is in it.
    #[test]
    fn no_word_of_the_command_line_is_said_of_a_level() {
        use super::{Act, act_chosen, chosen, levels_of};

        for scope in Scope::ALL {
            for operation in RestrictionPolicy::OPERATIONS {
                for level in [
                    Some(RestrictionLevel::Off),
                    Some(RestrictionLevel::On),
                    Some(RestrictionLevel::Ask),
                    Some(RestrictionLevel::Warn),
                    None,
                ] {
                    let said = chosen(Chose {
                        scope,
                        operation,
                        level,
                    });
                    let word = RestrictionPolicy::word(operation);
                    assert!(
                        !said.contains(&format!("{word} is"))
                            && !said.contains(&format!("{word}:")),
                        "{said}"
                    );
                    assert!(
                        said.starts_with(crate::settings_dialogue::called(
                            crate::kept_settings::Name::Restriction(operation)
                        )),
                        "{said}"
                    );
                }
            }
        }
        assert_eq!(
            chosen(Chose {
                scope: Scope::Document,
                operation: Operation::SwitchLockedLayer,
                level: None,
            }),
            "Showing or hiding locked layers: now \"As in Settings\" for this document"
        );
        for act in Act::ALL {
            for level in levels_of(act) {
                let said = act_chosen(level);
                assert!(!said.contains(act.label()), "{said}");
                assert!(!said.contains(&format!("\"{}\"", level.as_str())), "{said}");
            }
        }
    }

    /// `--links=` and `--remote-documents=` are acts under the machine's heading, each followed by
    /// its four levels in their `ALL` order with `ask` standing at first, so a window that has no
    /// command line can still choose `refuse`; the level picked is the one the window reads, and
    /// the viewer is told nothing, because handing a URI over and opening a file beside are the
    /// host's own acts (ADRs 1155, 1227, 6693).
    #[test]
    fn links_and_remote_documents_are_acts_with_their_four_levels() {
        use super::{Act, ActLevel, told};
        use crate::{Links, RemoteDocuments};

        let mut restrictions = Restrictions::new(RestrictionPolicy::default());
        let rows = restrictions.rows();
        for (act, levels, standing) in [
            (
                Act::OpeningLinks,
                Links::ALL.map(ActLevel::Links),
                ActLevel::Links(Links::Ask),
            ),
            (
                Act::OpeningRemote,
                RemoteDocuments::ALL.map(ActLevel::RemoteDocuments),
                ActLevel::RemoteDocuments(RemoteDocuments::Ask),
            ),
        ] {
            let Some(at) = rows
                .iter()
                .position(|row| matches!(row, Row::Act { label, .. } if *label == act.label()))
            else {
                panic!("{act:?} heads no row of the menu");
            };
            let offered: Vec<(ActLevel, bool)> = rows
                .iter()
                .skip(at + 1)
                .take(4)
                .filter_map(|row| match row {
                    Row::ActLevel(entry) => Some((entry.level, entry.chosen)),
                    _ => None,
                })
                .collect();
            assert_eq!(
                offered,
                levels
                    .iter()
                    .map(|&level| (level, level == standing))
                    .collect::<Vec<_>>(),
                "{act:?}"
            );
            assert!(levels.iter().all(|&level| told(level).is_none()));
        }
        restrictions.set(ActLevel::Links(Links::Refuse));
        restrictions.set(ActLevel::RemoteDocuments(RemoteDocuments::Open));
        assert_eq!(restrictions.links(), Links::Refuse);
        assert_eq!(restrictions.remote_documents(), RemoteDocuments::Open);
    }

    #[test]
    fn every_group_the_rows_open_has_a_heading() {
        let restrictions = Restrictions::new(RestrictionPolicy::default());
        let groups = restrictions
            .rows()
            .iter()
            .filter(|row| matches!(row, Row::Scope { .. } | Row::Machine { .. }))
            .count();
        let headings = restrictions.headings();
        assert_eq!(headings.len(), groups);
        assert_eq!(groups, Scope::ALL.len() + 1);
        assert_eq!(headings.last(), Some(&MACHINE));
    }

    /// `CLAUDE.md`'s four, everywhere, and one way back under the document alone.
    ///
    /// The count is the claim: a scope that offered three would be a level a reader cannot reach,
    /// and an `INHERIT` under the window would be a policy with a hole in it.
    #[test]
    fn four_levels_for_every_operation_and_one_way_back_for_a_document() {
        let rows = Restrictions::new(RestrictionPolicy::default()).rows();
        for operation in RestrictionPolicy::OPERATIONS {
            let window: Vec<&str> = levels(&rows, Scope::Window, operation)
                .into_iter()
                .map(|(label, _)| label)
                .collect();
            assert_eq!(window, LEVELS, "{operation:?}");
            let document: Vec<&str> = levels(&rows, Scope::Document, operation)
                .into_iter()
                .map(|(label, _)| label)
                .collect();
            assert_eq!(
                document,
                [LEVELS[0], LEVELS[1], LEVELS[2], LEVELS[3], INHERIT],
                "{operation:?}"
            );
        }
    }

    /// The tick follows the policy, in both scopes, and a document with no departure ticks
    /// [`INHERIT`] rather than the window's level.
    ///
    /// The second half is the one that matters: a menu that ticked the *effective* level under
    /// the document would tell a reader they had departed when they had not, and the entry that
    /// undoes a departure would look like the one that is already set.
    #[test]
    fn the_tick_is_on_the_level_that_stands() {
        let mut restrictions = Restrictions::new(RestrictionPolicy::uniform(RestrictionLevel::On));
        let rows = restrictions.rows();
        assert_eq!(
            levels(&rows, Scope::Window, Operation::Extract),
            [
                (LEVELS[0], false),
                (LEVELS[1], true),
                (LEVELS[2], false),
                (LEVELS[3], false)
            ]
        );
        assert_eq!(
            levels(&rows, Scope::Document, Operation::Extract),
            [
                (LEVELS[0], false),
                (LEVELS[1], false),
                (LEVELS[2], false),
                (LEVELS[3], false),
                (INHERIT, true)
            ]
        );
        drop(restrictions.chose(Chose {
            scope: Scope::Document,
            operation: Operation::Extract,
            level: Some(RestrictionLevel::Ask),
        }));
        let rows = restrictions.rows();
        assert_eq!(
            levels(&rows, Scope::Document, Operation::Extract),
            [
                (LEVELS[0], false),
                (LEVELS[1], false),
                (LEVELS[2], true),
                (LEVELS[3], false),
                (INHERIT, false)
            ]
        );
        // And the window's own tick has not moved, which is the whole point of two scopes.
        assert_eq!(
            levels(&rows, Scope::Window, Operation::Extract),
            [
                (LEVELS[0], false),
                (LEVELS[1], true),
                (LEVELS[2], false),
                (LEVELS[3], false)
            ]
        );
    }

    /// One entry sets one operation and says nothing about the other five.
    #[test]
    fn a_level_chosen_for_one_operation_leaves_the_other_five() {
        let mut restrictions = Restrictions::new(RestrictionPolicy::default());
        let command = restrictions.chose(Chose {
            scope: Scope::Window,
            operation: Operation::Annotate,
            level: Some(RestrictionLevel::Warn),
        });
        match command {
            Command::Restrict(RestrictionScope::Window(policy)) => {
                assert_eq!(policy.level(Operation::Annotate), RestrictionLevel::Warn);
                assert_eq!(policy.level(Operation::Extract), RestrictionLevel::Off);
            }
            other => panic!("a window entry sent {other:?}"),
        }
    }

    /// A departure ends with the document it was about.
    #[test]
    fn a_document_opened_departs_from_the_window_in_nothing() {
        let mut restrictions = Restrictions::new(RestrictionPolicy::default());
        drop(restrictions.chose(Chose {
            scope: Scope::Document,
            operation: Operation::Extract,
            level: Some(RestrictionLevel::Ask),
        }));
        assert!(restrictions.departs());
        restrictions.opened();
        assert!(!restrictions.departs());
        assert!(restrictions.document().level(Operation::Extract).is_none());
    }

    /// [`INHERIT`] is the document's alone: a `None` under the window changes no level.
    ///
    /// The menu never builds one — `rows` puts that entry under one scope — and this is the arm
    /// that says what happens if a host composes a [`Chose`] for itself, which the C ABI's caller
    /// effectively does.
    #[test]
    fn a_window_has_nothing_to_inherit_from() {
        let mut restrictions = Restrictions::new(RestrictionPolicy::uniform(RestrictionLevel::On));
        let command = restrictions.chose(Chose {
            scope: Scope::Window,
            operation: Operation::Extract,
            level: None,
        });
        match command {
            Command::Restrict(RestrictionScope::Window(policy)) => {
                assert_eq!(policy.level(Operation::Extract), RestrictionLevel::On);
            }
            other => panic!("a window entry sent {other:?}"),
        }
    }

    /// Every operation heads its levels under both scopes, assembling among them: each is one a
    /// window performs (assembling is `Command::Archive`'s, ADR 1954), so no heading carries a
    /// word saying otherwise.
    #[test]
    fn every_operation_heads_its_levels_in_both_scopes() {
        let rows = Restrictions::new(RestrictionPolicy::default()).rows();
        let headed: Vec<Operation> = rows
            .iter()
            .filter_map(|row| match row {
                Row::Operation { operation, .. } => Some(*operation),
                _ => None,
            })
            .collect();
        let once = RestrictionPolicy::OPERATIONS;
        assert_eq!(headed, [once, once].concat());
        assert!(headed.contains(&Operation::Assemble));
    }

    /// §12.2's `/HideMenubar` is answered in words, and the words name the clause and the rule.
    ///
    /// The sentence is the whole of a documented departure from a Table 147 entry, so what this
    /// holds is that it stays legible as one: a reader who finds the levels' menu a document asked
    /// to hide is owed the clause number, what was hidden and the reason, and a note that said only
    /// "ignored" would be this program overriding a file without saying why (ADRs 1145, 6189).
    #[test]
    fn the_menu_a_document_may_not_hide_says_which_clause_and_why() {
        let said = super::NOT_THE_DOCUMENTS_TO_HIDE;
        assert!(said.contains("12.2"), "the clause: {said}");
        assert!(said.contains("/HideMenubar"), "the entry: {said}");
        assert!(
            said.contains("the menus are hidden")
                && said.contains("What This Document May Do stays"),
            "what is obeyed and what is kept (A2234): {said}"
        );
        assert!(
            said.contains("yours to decide"),
            "`CLAUDE.md`'s rule, which is what makes it a choice rather than a refusal: {said}"
        );
    }

    /// The question names the operation and both answers, and says the level is unchanged.
    #[test]
    fn the_question_says_what_each_answer_does() {
        let question = asked(
            Operation::Extract,
            &["this document withholds copying".to_owned()],
        );
        assert_eq!(question.reasons, "this document withholds copying");
        assert!(question.choice.contains(GO_AHEAD));
        assert!(question.choice.contains(DO_NOT));
        assert!(question.choice.contains("extracting from the document"));
        assert!(question.choice.contains("leaves the level where it is"));
        assert!(declined(Operation::Extract).contains("was not done"));
    }

    /// The notes come from a worker that may have been taken over: no character of theirs starts a
    /// line or turns the text round, and none pushes the two answers off the screen.
    #[test]
    fn a_question_s_reasons_are_escaped_and_bounded() {
        let question = asked(
            Operation::Print,
            &["a\u{202e}b\nc".to_owned(), "x".repeat(100_000)],
        );
        assert!(question.reasons.starts_with(r"a\u{202e}b\nc; x"));
        assert!(question.reasons.len() <= crate::untrusted::SENTENCE_BYTES);
    }

    /// RFC 0008 section 6.3's four levels sit under the machine's acts, `off` ticked by default,
    /// and choosing one is the one act the viewer is told of (ADR 1616).
    #[test]
    fn the_scripts_level_is_an_act_the_viewer_is_told_of() {
        use super::{Act, ActLevel, told};
        use crate::policy::Scripts;
        let restrictions = Restrictions::new(RestrictionPolicy::default());
        let entries = restrictions.act_entries(Act::RunningScripts);
        let words: Vec<(&str, bool)> = entries
            .iter()
            .map(|entry| (entry.label, entry.chosen))
            .collect();
        assert_eq!(
            words,
            [
                ("off", true),
                ("ask", false),
                ("warn", false),
                ("on", false)
            ]
        );
        assert!(matches!(
            told(ActLevel::Scripts(Scripts::On)),
            Some(Command::Scripts(viewer_core::Scripting::Run(_)))
        ));
        assert!(matches!(
            told(ActLevel::Scripts(Scripts::Off)),
            Some(Command::Scripts(viewer_core::Scripting::Off))
        ));
        assert!(told(ActLevel::Submissions(crate::policy::Submissions::Send)).is_none());
        let mut chosen = restrictions;
        chosen.set(ActLevel::Scripts(Scripts::Ask));
        assert_eq!(chosen.scripts(), Scripts::Ask);
    }

    /// `ask`'s question names the script, shows its first line, and says what each answer does.
    #[test]
    fn the_scripts_question_names_the_first_script_and_both_answers() {
        let words = crate::policy::asked_to_run_scripts(
            "the calculate script of Total",
            "event.value = 1;",
        );
        assert!(words.reasons.contains("the calculate script of Total"));
        assert!(words.reasons.contains("event.value = 1;"));
        assert!(words.choice.contains(GO_AHEAD) && words.choice.contains(DO_NOT));
        assert!(words.choice.contains("--scripts ask"), "{}", words.choice);
    }
}
