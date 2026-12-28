//! What a person types into a password field, which the document shows only as bullets.
//!
//! ISO 32000-2 §12.7.5.3, Table 231 bit 14:
//!
//! > If set, the field is intended for entering a secure password that should not be echoed
//! > visibly to the screen. Characters typed from the keyboard shall instead be echoed in some
//! > unreadable form, such as asterisks or bullet characters.
//!
//! The clause asks for an unreadable echo and not for a field nobody can fill. Every other value
//! is read back from the core after each keystroke (ADR 0201), and a password field answers that
//! question with its echo, so for this one kind the window holds the characters itself: the
//! toolkit windows' `GtkPasswordEntry` and `QLineEdit` in `Password` mode do the same (ADR 9520).
//!
//! The caret and the selection stay offsets into the *echo*, which is what `Query::Caret`,
//! `Query::Offset` and `Query::FieldSelection` measure; one bullet stands for one character, and
//! [`plain_offset`] and [`echo_offset`] cross between the two.

use pdf_model::view::{QualifiedName, entered_at_most};
use viewer_core::{Answer, Command, Edit, Entered, Query, Secret};
use viewer_host::form::ControlKind;

use super::{Aim, Target, Typing};
use crate::app::App;

/// The characters typed into one password field while it has the keyboard.
///
/// Dropped, and so cleared, when the keyboard leaves the field.
#[derive(Debug)]
pub(crate) struct Obscured {
    /// §12.7.4.2's name of the field they were typed into.
    field: QualifiedName,
    /// The field's value as this window sent it.
    typed: Secret,
}

/// A password field's value, as far as this window can state it.
pub(super) enum Held {
    /// The characters, one for each character of the echo.
    Typed(String),
    /// The echo alone: the value is the file's, or the field took something other than what was
    /// sent. It can be replaced whole and not edited.
    Unread(String),
}

impl App {
    /// What the password field being typed into holds, and `None` where what is being typed into
    /// is no password field.
    pub(super) fn password_held(&self, typing: Typing) -> Option<Held> {
        let (field, echo) = self.echo(typing)?;
        Some(self.held_under(&field, echo))
    }

    /// The characters this window holds of the password being typed, for a test to read.
    #[cfg(test)]
    pub(crate) fn typed_password(&self, typing: Typing) -> Option<String> {
        match self.password_held(typing)? {
            Held::Typed(text) => Some(text),
            Held::Unread(_) => None,
        }
    }

    /// What stands under the `echo` the password field `field` shows.
    fn held_under(&self, field: &QualifiedName, echo: String) -> Held {
        if echo.is_empty() {
            return Held::Typed(String::new());
        }
        let typed = self
            .obscured
            .as_ref()
            .filter(|held| held.field == *field && held.typed.characters() == echo.chars().count());
        match typed {
            Some(held) => Held::Typed(held.typed.reveal().to_owned()),
            None => Held::Unread(echo),
        }
    }

    /// The password field being typed into and Table 231 bit 14's echo of its value.
    pub(super) fn echo(&self, typing: Typing) -> Option<(QualifiedName, String)> {
        let Target::Field(_) = typing.target else {
            return None;
        };
        match self.viewer.query(Query::FieldAt(self.typing_at(typing)?)) {
            Answer::Field {
                name,
                value: Some(shown),
            } if shown.obscured => Some((name.qualified, shown.text)),
            _ => None,
        }
    }

    /// Whether the field being typed into shows a password this window cannot state, whose echo
    /// is therefore selected and replaced as one.
    pub(crate) fn password_is_unread(&self) -> bool {
        self.typing
            .is_some_and(|typing| matches!(self.password_held(typing), Some(Held::Unread(_))))
    }

    /// `typing` in the password field `field`, whose value shows as `echo`: as it is where this
    /// window knows the characters under the echo, and the whole echo selected where it does not.
    pub(super) fn aimed_at_password(
        &self,
        typing: Typing,
        field: &QualifiedName,
        echo: &str,
    ) -> Typing {
        match self.held_under(field, echo.to_owned()) {
            Held::Unread(_) => Typing {
                caret: echo.len(),
                anchor: 0,
                ..typing
            },
            Held::Typed(_) => typing,
        }
    }

    /// The caret and the anchor as offsets into `current`, which a password field's stand in the
    /// `echo` of. A password this window cannot state is one selection, replaced whole.
    pub(super) fn ends_in(
        &self,
        typing: Typing,
        current: &str,
        echo: Option<&str>,
    ) -> (usize, usize) {
        match echo {
            None => (typing.caret, typing.anchor),
            Some(_) if self.password_is_unread() => (current.len(), 0),
            Some(echo) => (
                plain_offset(current, echo, typing.caret),
                plain_offset(current, echo, typing.anchor),
            ),
        }
    }

    /// One key press's edit of a password field: `edit` is the value it asks for — `None` where
    /// the press moved the caret — and where it leaves the caret and the anchor, all in the
    /// characters `current` stands for; `low` is where an insertion began. Answers whether the
    /// key was consumed.
    pub(super) fn typed_into_password(
        &mut self,
        typing: Typing,
        aim: Aim,
        (current, echo): (&str, &str),
        low: usize,
        edit: (Option<String>, usize, usize),
    ) -> bool {
        let unread = self.password_is_unread();
        let (next, moved, anchored) = edit;
        let control = self.typing_at(typing).and_then(|at| self.control_at(at));
        let max = control.and_then(|control| {
            let ControlKind::Entry { max_len, .. } = control.kind else {
                return None;
            };
            max_len
        });
        // An insertion leaves both ends where it ends; a move brings no value to hold to a length.
        let (next, moved, anchored) = match next {
            Some(next) => {
                let (next, end) = held_to(&next, (low, moved), max);
                (Some(next), end, end)
            }
            None => (None, moved, anchored),
        };
        // What stands under an unread echo is replaced whole, so an edit of it is always one.
        let Some(next) = next.filter(|next| unread || next != current) else {
            if !unread {
                self.typing = Some(Typing {
                    caret: echo_offset(current, echo, moved),
                    anchor: echo_offset(current, echo, anchored),
                    ..typing
                });
            }
            self.redraw();
            return true;
        };
        let Aim::Field(field) = aim else {
            return false;
        };
        self.dispatch(Command::Edit(Edit::SetField {
            field,
            value: Entered::Text(next.clone()),
        }));
        self.remember(typing, (!unread).then_some(current), next);
        if let Some((field, echo)) = self.echo(typing) {
            let caret = match self.held_under(&field, echo.clone()) {
                Held::Typed(plain) => echo_offset(&plain, &echo, moved),
                Held::Unread(_) => 0,
            };
            let typing = Typing {
                caret,
                anchor: caret,
                ..typing
            };
            self.typing = Some(self.aimed_at_password(typing, &field, &echo));
        }
        true
    }

    /// Remembers what was sent to a password field, where the field took it.
    ///
    /// The echo states only how many characters the field holds. As many as were sent is the value
    /// sent; fewer is a full field that left out the end of what was entered over the value
    /// `before` (§12.7.5.3's `DoNotScroll`), which [`entered_at_most`] says. Anything else — and
    /// anything cut where the value before is one this window cannot state, `None` — is a value it
    /// cannot state either, which [`Self::password_held`] then answers as [`Held::Unread`].
    pub(super) fn remember(&mut self, typing: Typing, before: Option<&str>, sent: String) {
        self.obscured = None;
        let Some((field, echo)) = self.echo(typing) else {
            return;
        };
        let taken = echo.chars().count();
        // Moved into a `Secret` first, so that each way out below clears it.
        let sent = Secret::from(sent);
        let cut = before.map(|before| Secret::from(entered_at_most(before, sent.reveal(), taken)));
        let typed = if sent.characters() == taken {
            sent
        } else if let Some(cut) = cut.filter(|cut| cut.characters() == taken) {
            cut
        } else {
            viewer_host::tell!(
                "note: {} took something other than what was typed, and shows it as bullets, so \
                 the next key replaces it whole",
                crate::said(&field.to_string())
            );
            return;
        };
        self.obscured = Some(Obscured { field, typed });
    }
}

/// `next` with the end of its inserted run cut so that it is at most `max` characters: Table 232's
/// `/MaxLen`, held where the characters are typed, because a value cut by the field would lose its
/// *last* characters and answer with an echo that does not say so.
///
/// `run` is the inserted run's bytes in `next`; the second answer is where the run then ends.
fn held_to(next: &str, run: (usize, usize), max: Option<u32>) -> (String, usize) {
    let (from, to) = run;
    let over = max
        .and_then(|max| usize::try_from(max).ok())
        .map_or(0, |max| next.chars().count().saturating_sub(max));
    let (Some(head), Some(inserted), Some(tail)) =
        (next.get(..from), next.get(from..to), next.get(to..))
    else {
        return (next.to_owned(), to);
    };
    let kept = inserted.chars().count().saturating_sub(over);
    let kept: String = inserted.chars().take(kept).collect();
    let end = from.saturating_add(kept.len());
    (format!("{head}{kept}{tail}"), end)
}

/// Where in `plain` the character boundary at byte `offset` of its echo is.
fn plain_offset(plain: &str, echo: &str, offset: usize) -> usize {
    same_character(echo, offset, plain)
}

/// Where in `echo` the character boundary at byte `offset` of the characters behind it is.
fn echo_offset(plain: &str, echo: &str, offset: usize) -> usize {
    same_character(plain, offset, echo)
}

/// The boundary of `into` with as many characters before it as `offset` has in `of`, clamped to
/// the end of `into`.
fn same_character(of: &str, offset: usize, into: &str) -> usize {
    let before = of
        .char_indices()
        .take_while(|(start, _)| *start < offset)
        .count();
    into.char_indices()
        .nth(before)
        .map_or(into.len(), |(start, _)| start)
}

#[cfg(test)]
mod tests {
    use super::{echo_offset, held_to, plain_offset};

    /// One bullet for one character, whatever either takes in UTF-8.
    #[test]
    fn an_offset_crosses_between_the_characters_and_their_echo() {
        let (plain, echo) = ("aé𝄞z", "••••");
        for (in_plain, in_echo) in [(0, 0), (1, 3), (3, 6), (7, 9), (8, 12)] {
            assert_eq!(plain_offset(plain, echo, in_echo), in_plain);
            assert_eq!(echo_offset(plain, echo, in_plain), in_echo);
        }
        assert_eq!(plain_offset(plain, echo, 99), plain.len(), "clamped");
    }

    /// Table 232's `/MaxLen` cuts what was inserted and keeps what stood on both sides of it.
    #[test]
    fn a_full_field_takes_the_start_of_what_was_inserted() {
        assert_eq!(held_to("abXYcd", (2, 4), Some(5)), ("abXcd".to_owned(), 3));
        assert_eq!(held_to("abXYcd", (2, 4), Some(4)), ("abcd".to_owned(), 2));
        assert_eq!(held_to("abXYcd", (2, 4), None), ("abXYcd".to_owned(), 4));
    }
}
