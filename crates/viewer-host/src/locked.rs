//! *Save a Copy with a Password…* and *Save a Copy without a Password…* (ADR 11375).
//!
//! `pdf_transform::protect` writes the copy and opens it again, with its password and without one, in
//! `quorra-transform-worker` and never in the window's own process. This module holds what a window
//! asks first: the two lines a password is typed in, the sentence that follows every key, and behind
//! *More* a second password with what the first one does not allow. The run is
//! [`crate::clean::Cleaner`]'s, as the clean copy's is.
//!
//! A password typed here is in no line that is kept, printed or sent anywhere but to the worker: the
//! types that hold it print nothing of it, and wipe it as they go.

use std::sync::Arc;

use pdf_transform::protect::{DIFFERENT, SAME, Withheld, beware, why_not};
use viewer_core::{Allowed, Secret};

use crate::list_dialogue::{Judged, ListAnswer, ListAsked, ListRow, Role};

/// The command that puts a password on a copy, as the one table names it.
pub const COMMAND: &str = "Save a Copy with a Password…";

/// The command that leaves it out.
pub const COMMAND_WITHOUT: &str = "Save a Copy without a Password…";

/// Why the second one can do nothing.
pub const NO_PASSWORD: &str = "This document opened without a password.";

/// What a lost password means, before one is chosen.
pub const NOBODY: &str = "Nobody can open this copy without it. We cannot either.";

/// What the button says: the place is asked for next.
pub const GO: &str = "Choose Where…";

/// What is said where the lines are empty.
const TWICE: &str = "Type the password twice.";

/// What is held back by nobody.
const NEEDS_A_SECOND: &str =
    "What is not allowed needs a second password: whoever has it is not held back.";

/// What is said in the dialogue before anything is chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Told {
    /// The document is signed, and the copy is not.
    pub signed: bool,
    /// The document opened with a password.
    pub password: bool,
    /// The document asks that nobody changes it, and the reader's level is to be told or asked.
    pub unwished: bool,
}

/// What is said of a document that asks not to be changed.
pub(crate) const UNWISHED: &str =
    "Whoever made this document asks that nobody changes it. It is for you to decide.";

impl Told {
    /// What is said of a document that `allowed` makes of a change, or the reasons why nothing is
    /// done.
    ///
    /// # Errors
    ///
    /// The document's restrictions, where the reader's level is to obey them.
    pub fn of(signed: bool, password: bool, allowed: Allowed) -> Result<Self, Vec<String>> {
        let unwished = match allowed {
            Allowed::Refused(why) => return Err(why),
            Allowed::Freely => false,
            Allowed::Warned | Allowed::Asked => true,
        };
        Ok(Self {
            signed,
            password,
            unwished,
        })
    }

    pub(crate) fn sentences(self, first: &str, about_the_password: &str) -> Vec<String> {
        let mut about = vec![first.to_owned()];
        if self.password {
            about.push(about_the_password.to_owned());
        }
        if self.unwished {
            about.push(UNWISHED.to_owned());
        }
        if self.signed {
            about.push(crate::clean::NO_SIGNATURES.to_owned());
        }
        about
    }

    /// The dialogue of a copy with a password.
    #[must_use]
    pub fn asked(self) -> ListAsked {
        let row = |title: &str, sentence: &str, role, further| ListRow {
            title: title.to_owned(),
            sentence: sentence.to_owned(),
            role,
            further,
        };
        let mut rows = vec![
            row("Password", "", Role::Password, false),
            row("The same again", "", Role::Password, false),
            row("Show what I type", "", Role::Shows, false),
            row("More", "", Role::More, false),
            row("Second password", OBEDIENCE, Role::Password, true),
            row("The second one again", "", Role::Password, true),
        ];
        rows.extend(Withheld::ALL.map(|held| row(not_allowed(held), "", Role::Tick(false), true)));
        ListAsked {
            title: "Save a Copy with a Password".to_owned(),
            about: self.sentences(
                NOBODY,
                "The copy opens with the password you choose here, and not with the one it has now.",
            ),
            rows,
            go: GO.to_owned(),
            other: None,
            people: None,
            pages: None,
        }
    }

    /// The dialogue of a copy without one.
    #[must_use]
    pub fn asked_without(self) -> ListAsked {
        ListAsked {
            title: "Save a Copy without a Password".to_owned(),
            about: self.sentences(
                "Anybody can open this copy, and nothing in it is held back.",
                "This document keeps its password.",
            ),
            rows: Vec::new(),
            go: GO.to_owned(),
            other: None,
            people: None,
            pages: None,
        }
    }
}

/// What the ticks are worth.
const OBEDIENCE: &str = "It opens the copy too, and allows everything. What is ticked below holds back whoever \
                         has the first one. Every program decides for itself whether it keeps to that, and \
                         in many the reader can switch it off.";

/// The tick that holds `held` back.
pub(crate) const fn not_allowed(held: Withheld) -> &'static str {
    match held {
        Withheld::Print => "Printing is not allowed",
        Withheld::Copy => "Copying text and pictures is not allowed",
        Withheld::Change => "Changing the pages is not allowed",
        Withheld::Fill => "Notes and filling in are not allowed",
    }
}

/// What a copy is locked with.
#[derive(Clone)]
pub struct NewLock(Arc<Lock>);

/// The passwords, in one place however often a [`NewLock`] is handed on.
struct Lock {
    first: Secret,
    second: Option<Secret>,
    withheld: Vec<Withheld>,
}

impl NewLock {
    /// The first password, which opens the copy.
    pub(crate) fn first(&self) -> Secret {
        crate::password::copy(&self.0.first)
    }

    /// The second one, which opens it with nothing held back.
    pub(crate) fn second(&self) -> Option<Secret> {
        self.0.second.as_ref().map(crate::password::copy)
    }

    /// What the first one does not allow.
    pub(crate) fn withheld(&self) -> &[Withheld] {
        &self.0.withheld
    }
}

impl PartialEq for NewLock {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for NewLock {}

impl std::fmt::Debug for NewLock {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("NewLock")
    }
}

/// The ticks that are set, as what they hold back.
fn withheld(answer: &ListAnswer) -> Vec<Withheld> {
    Withheld::ALL
        .into_iter()
        .zip(&answer.ticked)
        .filter_map(|(held, ticked)| ticked.then_some(held))
        .collect()
}

/// What is said of the lines as they stand, and whether a copy can be made of them.
#[must_use]
pub fn judged(answer: &ListAnswer) -> Judged {
    let [first, again, second, second_again] = [0, 1, 2, 3].map(|line| answer.typed.line(line));
    let not_yet = |says: &str| Judged {
        says: says.to_owned(),
        good: false,
    };
    if first.is_empty() {
        return not_yet(if again.is_empty() { TWICE } else { DIFFERENT });
    }
    if let Some(why) = why_not(first) {
        return not_yet(why);
    }
    let mut says = pdf_transform::guessing::sentence(first);
    if let Some(more) = beware(first) {
        says.push(' ');
        says.push_str(more);
    }
    if again != first {
        // One that is being typed differs until its last letter, and is no mistake yet.
        if !first.starts_with(again) {
            return not_yet(DIFFERENT);
        }
        says.push_str(" Type it a second time.");
        return not_yet(&says);
    }
    if second.is_empty() && second_again.is_empty() {
        if !withheld(answer).is_empty() {
            return not_yet(NEEDS_A_SECOND);
        }
    } else {
        if second == first {
            return not_yet(SAME);
        }
        if let Some(why) = why_not(second) {
            return not_yet(&format!("The second password: {why}"));
        }
        if second_again != second {
            return not_yet(&format!("The second password: {DIFFERENT}"));
        }
    }
    Judged { says, good: true }
}

/// What the copy is locked with, for an answer [`judged`] calls good.
#[must_use]
pub fn chosen(answer: &ListAnswer) -> Option<NewLock> {
    if !judged(answer).good {
        return None;
    }
    let line = |index| answer.typed.0.get(index).map(crate::password::copy);
    Some(NewLock(Arc::new(Lock {
        first: line(0)?,
        second: line(2).filter(|second| !second.reveal().is_empty()),
        withheld: withheld(answer),
    })))
}

#[cfg(test)]
mod tests;
