//! §7.6.4.1's prompt, as far as it is not a toolkit's.
//!
//! # What the clause says, which is less than three hosts were quoting
//!
//! ISO 32000-2 §7.6.4.1, on a document that did not authenticate with the default user password:
//!
//! > If this authentication attempt fails, the interactive PDF processor should prompt for a
//! > password. Correctly supplying either password ( owner or user password) should enable the
//! > user to gain access to the document.
//!
//! **`should`, and `interactive`.** §7.6.4.1 recommends a prompt for a password, addressed to an
//! interactive processor; it does not require one (ADR 0545). The clause states no number of
//! attempts, states nothing about what a prompt looks like, and — see [`ATTEMPTS`] — leaves both
//! here as documented choices.
//!
//! The standard also says what a processor with nobody to ask is, and it is not a processor that
//! gives up. §7.6.4.1's NOTE 2:
//!
//! > This enables limited access to a document when a user is not be able to respond to a prompt
//! > for a password. For example, there can be non-interactive PDF readers that do not have a
//! > person running them such as printing off-line or on a server.
//!
//! A window on a screen is an *interactive* processor whatever it was launched from, so "there is
//! no terminal" is not the non-interactive case the NOTE describes — it is a processor that has a
//! person and looked for them in the wrong place. `viewer-ui` read `stdin` and called
//! `std::process::exit(1)` when there was none, so a desktop launcher could not open an encrypted
//! document at all; that is what [`crate::password`] and the card in `viewer_ui::chrome` replace.
//!
//! # Why the policy is here and the prompt is not
//!
//! [`crate::keys`]'s argument verbatim: **what a window is obeying is shared, and what a widget
//! looks like is a toolkit's.** Three hosts each held their own `PASSWORD_ATTEMPTS`, their own
//! `attempts` counter, their own `saturating_add` and their own comparison, and the third copy is
//! where two hosts stop agreeing — `viewer-ui`'s counted to the same three and then *exited*,
//! while the two native hosts said a sentence and left the window up. [`Asking`] is the one
//! counter now, [`Ask`] is the closed set of things it can say, and what a host supplies is the
//! `gtk4::PasswordEntry`, the `QLineEdit` with `QLineEdit::Password`, or the card this program
//! draws for itself.
//!
//! # What a host still owns
//!
//! Everything with a pixel in it, and one thing without: **when to stop**. [`Ask::Exhausted`] says
//! the attempts are used up and says [`EXHAUSTED`] to be shown; it does not say to close the
//! window, and no host may make it mean that. A reader who mistyped three times still has an open
//! program, a title bar and a way to try another file — which is the whole difference between this
//! and what `viewer-ui` did.

use viewer_core::{DocumentId, Secret};

/// How many times §7.6.4.1's password is asked for before a host stops asking.
///
/// **A documented choice, and the clause states no number at all** — it says an interactive
/// processor *should* prompt and stops there. Three is what a login prompt asks, and the argument
/// for a limit rather than an unbounded loop is that a prompt a person cannot leave is a prompt
/// that has taken the window: [`Ask::Exhausted`] gives it back.
///
/// It was three in all three hosts before this module existed, so nothing about what a person sees
/// changed when the constant moved — which is the point of moving it rather than choosing again.
pub const ATTEMPTS: u32 = 3;

/// What a host says when [`ATTEMPTS`] are used up.
///
/// One sentence for three hosts, so that the thing a person reads does not depend on which build
/// they picked up. It says what happened and not what to do next, because what to do next is the
/// window's — and every one of these windows is still open when it is shown.
pub const EXHAUSTED: &str = "too many password attempts";

/// What a host says when a person dismisses the prompt without typing anything.
///
/// A separate sentence from [`EXHAUSTED`] because they are different facts about the reader:
/// one tried and failed, the other declined. Trap 5 in a window — a document that is not on the
/// screen has to say why it is not.
pub const CANCELLED: &str = "the document is encrypted and no password was given";

/// What a window of a confined worker says of a password asked for while its prompt is up: the
/// prompt stays about the file it names, and the other is not opened.
pub const ALREADY_ASKED: &str =
    "another password was asked for while the prompt was up, and that file was not opened";

/// What a host puts above its entry box, in the two parts every one of them draws separately.
///
/// **One format string for three hosts** (ADR 0545), so a person cannot tell which build they
/// picked up by reading the question. The clause is stated here and not in the question, which a
/// window shows (ADR 11304).
///
/// Two strings rather than one because the hosts draw them differently and none of them may make
/// that up: a `gtk4::Label` apiece, one `QLabel` with both, and two lines of the card in two
/// colours. The password is ISO 32000-2 §7.6.4.1's.
#[must_use]
pub fn prompt(name: &str, attempt: u32, of: u32) -> Wording {
    Wording {
        question: format!(
            "{} is locked and needs a password to be opened.",
            pdf_model::quoting::quoted(name)
        ),
        counted: format!("Attempt {attempt} of {of}."),
    }
}

/// The words of one prompt, from [`prompt`].
///
/// Named for the words rather than for the event, because [`Ask::Prompt`] is the event and the
/// two are not the same thing: one says *ask now, for attempt two of three*, and this is what to
/// put on the screen when it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wording {
    /// What is being asked, and why.
    pub question: String,
    /// Which attempt this is, of how many.
    pub counted: String,
}

/// What [`Asking::required`] tells a host to do about [`viewer_core::Event::PasswordRequired`].
///
/// A closed set, and **not** `#[non_exhaustive]`, for `doc/ui-boundary.md`'s reason: a host that
/// grew a catch-all arm here is a host where the next case goes to be ignored. Each of the three
/// windowed hosts matches this exhaustively, and [`Ask::ALL`] is what their tests walk — the shape
/// ADR 0526 established for [`crate::keys::Key`], applied to the other thing all three hosts do
/// with a clause that says only *should*.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// Put the prompt in front of the person, for the attempt this is.
    ///
    /// The numbers are carried so that a host can say *2 of 3* if its toolkit has room for it, and
    /// so that the count is the shared one rather than a host's own arithmetic.
    Prompt {
        /// Which attempt this is, counting from one.
        attempt: u32,
        /// How many there are, which is [`ATTEMPTS`].
        of: u32,
    },
    /// Stop asking, say [`EXHAUSTED`], and **leave the window open**.
    Exhausted,
}

impl Ask {
    /// Every case a host is held to answering.
    ///
    /// Checked against the enumeration by `every_case_is_in_the_list_a_host_is_held_to`, which is
    /// the one thing a hand-written array of variants can get wrong.
    pub const ALL: &'static [Self] = &[
        Self::Prompt {
            attempt: 1,
            of: ATTEMPTS,
        },
        Self::Exhausted,
    ];
}

/// §7.6.4.1's attempts, counted once for every host that has a window.
///
/// Held by a host beside the document it is trying to open. [`Self::required`] is driven from
/// [`viewer_core::Event::PasswordRequired`] and [`Self::opened`] from
/// [`viewer_core::Event::Opened`], and those two calls are the whole of the protocol.
#[derive(Debug, Default)]
pub struct Asking {
    /// How many prompts have been put in front of the person for the document being opened.
    attempts: u32,
}

impl Asking {
    /// A document nobody has been asked about yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// [`viewer_core::Event::PasswordRequired`] arrived: ask, or stop.
    ///
    /// Counts the attempt *before* answering, so the first prompt is attempt one and the
    /// [`ATTEMPTS`]-th failure is the last thing a person sees rather than the last thing they are
    /// asked. Saturating, because a host that somehow drove this past four billion documents
    /// should stop asking rather than start again.
    pub fn required(&mut self) -> Ask {
        self.attempts = self.attempts.saturating_add(1);
        if self.attempts > ATTEMPTS {
            Ask::Exhausted
        } else {
            Ask::Prompt {
                attempt: self.attempts,
                of: ATTEMPTS,
            }
        }
    }

    /// The document opened, so the next one starts from nothing.
    ///
    /// **`viewer-gtk` and `viewer-qt` never did this** and it did not show, because each opens one
    /// document and never another. `viewer-ui` did, and it is the correct behaviour for all three:
    /// §7.6.4.1's count is about *a* document, and Annex O's `ef` already gives this program a
    /// second one to open without restarting.
    pub fn opened(&mut self) {
        self.attempts = 0;
    }

    /// How many prompts this document has had, which is what a status line can say.
    #[must_use]
    pub fn attempts(&self) -> u32 {
        self.attempts
    }
}

/// What a person did with the prompt, turned into what a host sends next.
///
/// A host calls this with what its own widget produced — `gtk4::PasswordEntry::text`, a
/// `QLineEdit`'s, or the card's buffer — and gets back either a password to open with or the
/// sentence to say. **An empty password is a cancellation** and is deliberately not sent: the
/// empty string is §7.6.4.1's *default user password*, which the reader has already tried by the
/// time this event exists, so sending it would spend an attempt on the answer that already failed.
#[must_use]
pub fn supplied(typed: Secret) -> Supplied {
    if typed.is_empty() {
        Supplied::Cancelled
    } else {
        Supplied::Open(typed)
    }
}

/// The two things a host does with what was typed.
///
/// Closed, exhaustively matched in three hosts, and in [`Ask::ALL`]'s spirit: the enumeration is
/// what makes "all three hosts stay level" a compile error rather than a habit.
#[derive(Debug)]
pub enum Supplied {
    /// Open the document again with this, which is [`viewer_core::Command::Open`].
    Open(Secret),
    /// The person declined. Say [`CANCELLED`] and leave the window open.
    Cancelled,
}

/// The password each open document was opened with, kept by the window for the one operation
/// that opens the file again: a conversion to ISO 19005 (ADR 1967).
///
/// **The one copy of a [`Secret`] this program keeps, and why it is kept.** `viewer-core` keeps
/// no password: [`viewer_core::Command::Open`] carries one and drops it with the command. A
/// conversion is `pdf_transform`'s, run by the host on the bytes the document was opened from,
/// and it opens them again — so a document that needed §7.6.4.1's password needs it a second
/// time, and asking the person again for a password they gave this window a minute ago is a
/// prompt with no new information in it. So the window keeps what it sent, for as long as that
/// document is open in it, and nothing else reads it:
///
/// - **kept as a [`Secret`]**, so it prints as its length and its buffer is cleared when it goes;
/// - **per document** ([`DocumentId`]), so a password given for one tab never opens another;
/// - **forgotten when its document closes** ([`Self::forget`]), and with the window;
/// - **lent as a copy** ([`Self::lend`]) to the conversion's thread, whose `Source` drops it when
///   the conversion ends.
///
/// What this costs is written down rather than hidden: a password that opened a document is in
/// this process's memory while the document is open, where before it was there only while the
/// open was being tried. The decrypted document and its file encryption key are in the same
/// memory for the same time, and either reads the file without the password; what the password
/// adds is itself, which a person may have used elsewhere.
#[derive(Debug, Default)]
pub struct Kept {
    /// Each document's password, by the name the window opened it under.
    by_document: std::collections::BTreeMap<DocumentId, Secret>,
}

impl Kept {
    /// A window that has kept nothing.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Keeps a copy of the password `document` is being opened with, replacing an earlier one —
    /// a second attempt's password is the one that opens it, where any does.
    pub fn keep(&mut self, document: DocumentId, password: &Secret) {
        self.by_document.insert(document, copy(password));
    }

    /// A copy of the password `document` was opened with, for a conversion to open the file
    /// with; `None` where it opened without one.
    #[must_use]
    pub fn lend(&self, document: DocumentId) -> Option<Secret> {
        self.by_document.get(&document).map(copy)
    }

    /// Whether `document` opened with a password.
    #[must_use]
    pub fn holds(&self, document: DocumentId) -> bool {
        self.by_document.contains_key(&document)
    }

    /// The document has closed: its password goes, and its buffer is cleared.
    pub fn forget(&mut self, document: DocumentId) {
        self.by_document.remove(&document);
    }
}

/// A second [`Secret`] with the same characters, in a buffer of its own reserved as
/// [`Secret::new`] reserves one, so that copying it does not leave a reallocation behind.
pub(crate) fn copy(password: &Secret) -> Secret {
    let mut copied = Secret::new();
    copied.push_str(password.reveal());
    copied
}

#[cfg(test)]
mod tests {
    use super::{ATTEMPTS, Ask, Asking, Kept, Supplied, supplied};
    use viewer_core::{DocumentId, Secret};

    /// A kept password is lent per document, replaced by a later attempt, and gone once its
    /// document closes.
    #[test]
    fn a_kept_password_is_lent_for_its_own_document_until_it_closes() {
        let mut kept = Kept::new();
        assert!(kept.lend(DocumentId(1)).is_none(), "nothing was kept");
        kept.keep(DocumentId(1), &Secret::from("first".to_owned()));
        kept.keep(DocumentId(1), &Secret::from("second".to_owned()));
        let lent = kept.lend(DocumentId(1)).expect("kept");
        assert_eq!(lent.reveal(), "second");
        assert!(kept.lend(DocumentId(2)).is_none(), "never another tab's");
        assert!(!format!("{kept:?}").contains("second"), "it does not print");
        kept.forget(DocumentId(1));
        assert!(kept.lend(DocumentId(1)).is_none());
    }

    /// [`Ask::ALL`] is the list three hosts are held to, so it has to be the whole enumeration.
    ///
    /// The match is what makes this a check rather than a second hand-written list: a variant
    /// added above and forgotten here fails to compile.
    #[test]
    fn every_case_is_in_the_list_a_host_is_held_to() {
        let mut prompts = 0;
        let mut exhausted = 0;
        for case in Ask::ALL {
            // Exhaustive on purpose.
            match case {
                Ask::Prompt { .. } => prompts += 1,
                Ask::Exhausted => exhausted += 1,
            }
        }
        assert_eq!((prompts, exhausted), (1, 1), "the list is the enumeration");
    }

    /// The sequence every host now shares: three prompts, then a sentence and an open window.
    #[test]
    fn three_prompts_and_then_it_stops_asking() {
        let mut asking = Asking::new();
        for attempt in 1..=ATTEMPTS {
            assert_eq!(
                asking.required(),
                Ask::Prompt {
                    attempt,
                    of: ATTEMPTS
                }
            );
        }
        assert_eq!(asking.required(), Ask::Exhausted);
        // And it stays stopped, rather than coming round again on the next event.
        assert_eq!(asking.required(), Ask::Exhausted);
        assert_eq!(asking.attempts(), ATTEMPTS + 2);
    }

    /// A second document starts from nothing, which is what Annex O's `ef` makes reachable.
    #[test]
    fn opening_a_document_forgets_what_the_last_one_cost() {
        let mut asking = Asking::new();
        assert!(matches!(asking.required(), Ask::Prompt { attempt: 1, .. }));
        assert!(matches!(asking.required(), Ask::Prompt { attempt: 2, .. }));
        asking.opened();
        assert!(matches!(asking.required(), Ask::Prompt { attempt: 1, .. }));
    }

    /// One question for three hosts, and it says what the person has to do about the file.
    #[test]
    fn the_prompt_is_one_sentence_that_names_the_file_and_asks_for_the_password() {
        let words = super::prompt("locked.pdf", 2, ATTEMPTS);
        assert!(words.question.contains("locked.pdf"));
        assert!(words.question.contains("needs a password"));
        assert_eq!(words.counted, format!("Attempt 2 of {ATTEMPTS}."));
    }

    /// §7.6.4.1's default user password has already been tried, so an empty entry is a decline.
    #[test]
    fn an_empty_entry_is_a_cancellation_and_not_the_default_user_password() {
        assert!(matches!(supplied(Secret::new()), Supplied::Cancelled));
        let mut typed = Secret::new();
        typed.push_str("open sesame");
        match supplied(typed) {
            Supplied::Open(secret) => assert_eq!(secret.reveal(), "open sesame"),
            Supplied::Cancelled => panic!("a password that was typed was read as a decline"),
        }
    }
}
