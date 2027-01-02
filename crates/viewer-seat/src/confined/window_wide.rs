//! Whom a command is for, where every document has a viewer of its own.
//!
//! A viewer that holds every document of a window is told a thing about the window once, and holds it for
//! the documents opened later. Here each has a worker of its own, so what is said of the window is said to
//! every worker, and is said again to each one started afterwards ([`ToldOfTheWindow`]).

use viewer_core::{Command, DocumentId, RecipientSecret, RestrictionScope, Secret};

/// Whom a command is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum For {
    /// The window and the person at it, so every document there is and will be.
    TheWindow,
    /// This document.
    Document(DocumentId),
    /// The document in front.
    TheFront,
}

/// Whom `command` is for. A command added to the vocabulary is placed here before this compiles.
///
/// [`Command::Tick`] is every document's, whose scripts have timers in front and behind.
/// [`Command::InAnswerTo`] is the front's here: the seat knows who asked, and looks there first.
pub(super) const fn whom(command: &Command) -> For {
    match command {
        Command::Present(_)
        | Command::Tick { .. }
        | Command::Resize { .. }
        | Command::Restrict(RestrictionScope::Window(_))
        | Command::Trust(_)
        | Command::Recipient(_)
        | Command::References(_)
        | Command::Audience(_)
        | Command::Clock(_)
        | Command::Author(_)
        | Command::TypingLanguage(_)
        | Command::Separations(_)
        | Command::Guidelines(_)
        | Command::NullFontSubstitute(_)
        | Command::PlaysHere(_)
        | Command::ShowsVideoHere(_)
        | Command::OpensMediaWindows(_)
        | Command::Oversize(_)
        | Command::Beside(_)
        | Command::OpensElsewhere(_)
        | Command::Scripts(_)
        | Command::SequenceBudget(_)
        | Command::MemoBudget(_)
        | Command::Keys(_)
        | Command::LayoutWhereUnstated(_)
        | Command::Delegate(_) => For::TheWindow,
        Command::Open { id, .. }
        | Command::ReachedBy { id, .. }
        | Command::Close(id)
        | Command::Focus(id)
        | Command::OpenSignedRevision { id, .. }
        | Command::OpenEarlierState { id, .. } => For::Document(*id),
        Command::PlayingIn { document, .. }
        | Command::InHand { document, .. }
        | Command::Answer { document, .. }
        | Command::AnswerScripts { document, .. }
        | Command::AnswerScript { document, .. }
        | Command::SaveFreshCopy { document, .. }
        | Command::Written { document, .. }
        | Command::OnDisk { document }
        | Command::Reopened { document, .. }
        | Command::SupplyFor { document, .. }
        | Command::Respond { document, .. }
        | Command::Unanswered { document }
        | Command::PolicyCopy { document, .. }
        | Command::RevocationMaterial { document, .. }
        | Command::Declined { document, .. } => For::Document(*document),
        Command::GoTo(_)
        | Command::Zoom { .. }
        | Command::Scroll { .. }
        | Command::View(_)
        | Command::History(_)
        | Command::Restrict(RestrictionScope::Document(_))
        | Command::Copy
        | Command::Print(_)
        | Command::Archive(_)
        | Command::InAnswerTo { .. }
        | Command::Layout(_)
        | Command::RotateView(_)
        | Command::Edit(_)
        | Command::Undo
        | Command::Redo
        | Command::BackTo(_)
        | Command::TakeOut(_)
        | Command::ShowChange(_)
        | Command::ShowComment { .. }
        | Command::DrawPale(_)
        | Command::Extract { .. }
        | Command::AsSigned(_)
        | Command::Save
        | Command::SaveRevocation
        | Command::Report
        | Command::Select(_)
        | Command::Find(_)
        | Command::Focused(_)
        | Command::CommitField { .. }
        | Command::CancelField { .. }
        | Command::OpeningList { .. }
        | Command::OpenedList { .. }
        | Command::Presented
        | Command::Activate(_)
        | Command::SetGroup { .. }
        | Command::Pointer { .. }
        | Command::Supply { .. }
        | Command::RenderReady { .. } => For::TheFront,
    }
}

/// A second [`Secret`] with the same characters, in a buffer of its own that is cleared as the first is.
pub(super) fn secret_again(secret: &Secret) -> Secret {
    let mut again = Secret::new();
    again.push_str(secret.reveal());
    again
}

/// `command` once more, where it says something of the window that stands until it is said otherwise.
/// Time that passes stands for nothing, and an offer of a name ([`Command::Beside`]) is for the next answer alone.
pub(super) fn again(command: &Command) -> Option<Command> {
    Some(match command {
        Command::Present(mode) => Command::Present(*mode),
        Command::Resize {
            width,
            height,
            scale,
        } => Command::Resize {
            width: *width,
            height: *height,
            scale: *scale,
        },
        Command::Restrict(scope @ RestrictionScope::Window(_)) => Command::Restrict(*scope),
        Command::Trust(policy) => Command::Trust(policy.clone()),
        Command::Recipient(key) => Command::Recipient(key.as_ref().map(|key| {
            RecipientSecret::new(key.certificate().to_vec(), key.reveal_key().to_vec())
        })),
        Command::References(files) => Command::References(files.clone()),
        Command::Audience(audience) => Command::Audience(audience.clone()),
        Command::Clock(at) => Command::Clock(*at),
        Command::Author(name) => Command::Author(name.clone()),
        Command::TypingLanguage(language) => Command::TypingLanguage(language.clone()),
        Command::Separations(simulate) => Command::Separations(*simulate),
        Command::Guidelines(shown) => Command::Guidelines(*shown),
        Command::NullFontSubstitute(substitute) => Command::NullFontSubstitute(*substitute),
        Command::PlaysHere(plays) => Command::PlaysHere(*plays),
        Command::ShowsVideoHere(shows) => Command::ShowsVideoHere(*shows),
        Command::OpensMediaWindows(screens) => Command::OpensMediaWindows(*screens),
        Command::Oversize(oversize) => Command::Oversize(*oversize),
        Command::Scripts(scripting) => Command::Scripts(scripting.clone()),
        Command::SequenceBudget(budget) => Command::SequenceBudget(*budget),
        Command::MemoBudget(bytes) => Command::MemoBudget(*bytes),
        Command::Keys(keys) => Command::Keys(*keys),
        Command::LayoutWhereUnstated(layout) => Command::LayoutWhereUnstated(*layout),
        Command::Delegate(appearances) => Command::Delegate(*appearances),
        _ => return None,
    })
}

/// The last word on each thing the window said of itself, in the order they were first said.
#[derive(Debug, Default)]
pub(super) struct ToldOfTheWindow(Vec<Command>);

impl ToldOfTheWindow {
    /// Notes `command`, where it is such a word.
    pub(super) fn note(&mut self, command: &Command) {
        let Some(command) = again(command) else {
            return;
        };
        let kind = std::mem::discriminant(&command);
        match self
            .0
            .iter_mut()
            .find(|told| std::mem::discriminant(*told) == kind)
        {
            Some(told) => *told = command,
            None => self.0.push(command),
        }
    }

    /// All of it, for a worker that was told none.
    pub(super) fn again(&self) -> Vec<Command> {
        self.0.iter().filter_map(again).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::ToldOfTheWindow;
    use viewer_core::Command;

    /// A worker started later is told the last word on each thing, and of time that has passed nothing.
    #[test]
    fn the_last_word_on_each_thing_is_said_again() {
        let mut told = ToldOfTheWindow::default();
        let size = |width| Command::Resize {
            width,
            height: 10,
            scale: 1.0,
        };
        for command in [
            size(1),
            Command::Guidelines(true),
            Command::Tick { millis: 5 },
            Command::Undo,
            size(2),
        ] {
            told.note(&command);
        }
        let again = told.again();
        assert!(
            matches!(
                again.as_slice(),
                [Command::Resize { width: 2, .. }, Command::Guidelines(true)]
            ),
            "{again:?}"
        );
    }
}
