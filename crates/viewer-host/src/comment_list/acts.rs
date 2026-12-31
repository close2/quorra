//! What is done to the comments chosen in the list: to one by the ways its box has, to several as one
//! step to undo (ADR 11380).

use std::sync::Arc;

use pdf_model::restriction::Operation;
use pdf_model::view::CommentState;
use pdf_syntax::ObjectId;
use viewer_core::{Command, CommentDeed, Edit, MOST_COMMENTS_AT_ONCE};

use super::{CommentList, Entry};
use crate::answering::Answering;
use crate::keys::WindowAct;
use crate::noting::{Button, LOCKED};

/// A colour offered for several comments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Swatch {
    /// The highlighter's.
    Yellow,
    /// A green.
    Green,
    /// The underline's.
    Blue,
    /// The strike-out's.
    Red,
}

impl Swatch {
    /// All of them, in their order.
    pub const ALL: [Self; 4] = [Self::Yellow, Self::Green, Self::Blue, Self::Red];

    /// Its red, green and blue: the colours marks are made in ([`crate::keys::HIGHLIGHT`]), and a green
    /// beside them.
    #[must_use]
    pub const fn colour(self) -> [f32; 3] {
        match self {
            Self::Yellow => crate::keys::HIGHLIGHT,
            Self::Green => [0.55, 0.85, 0.45],
            Self::Blue => crate::keys::UNDERLINE,
            Self::Red => crate::keys::STRIKE_OUT,
        }
    }

    /// The same as a window draws it.
    #[must_use]
    pub fn shown(self) -> [u8; 3] {
        self.colour().map(crate::panel::eight_bits)
    }
}

/// A state given to several at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Agreed to.
    Accept,
    /// Turned down.
    Reject,
}

/// Why a place to be blacked out is neither answered nor settled nor given another colour.
const NOT_A_COMMENT: &str = "A black-out mark is no comment: it can only be deleted here.";

/// Something done to what is chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// An answer is written, in the comment's box.
    Reply,
    /// The tick.
    Done,
    /// The note's own words are changed, in its box.
    Change,
    /// Taken off the page.
    Delete,
    /// A decision, for several.
    Decide(State),
    /// Another colour, for several.
    Colour(Swatch),
}

impl Act {
    /// What it is called, on its button and by a screen reader.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Reply => Button::Reply.label(),
            Self::Done => Button::Done.label(),
            Self::Change => Button::Change.label(),
            Self::Delete => "Delete",
            Self::Decide(State::Accept) => "Accept",
            Self::Decide(State::Reject) => "Reject",
            Self::Colour(Swatch::Yellow) => "Yellow",
            Self::Colour(Swatch::Green) => "Green",
            Self::Colour(Swatch::Blue) => "Blue",
            Self::Colour(Swatch::Red) => "Red",
        }
    }

    /// What it will do.
    #[must_use]
    pub const fn tip(self) -> &'static str {
        match self {
            Self::Reply => Button::Reply.tip(),
            Self::Done => Button::Done.tip(),
            Self::Change => Button::Change.tip(),
            Self::Delete => {
                "Takes the comment and its answers off the page. Undo brings them back."
            }
            Self::Decide(State::Accept) => "Marks the chosen comments as accepted.",
            Self::Decide(State::Reject) => "Marks the chosen comments as rejected.",
            Self::Colour(_) => "Gives the chosen notes and marks this colour.",
        }
    }
}

/// An act as a window shows it now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShownAct {
    /// Which.
    pub act: Act,
    /// Whether it is a tick that is on; `None` for one that is no tick.
    pub on: Option<bool>,
    /// Why it can do nothing now.
    pub dimmed: Option<&'static str>,
}

/// What comes of an act.
#[derive(Debug, Default)]
pub struct Came {
    /// Messages for the viewer, in their order.
    pub send: Vec<Command>,
    /// What goes on in the box of this comment.
    pub in_the_box: Option<(ObjectId, WindowAct)>,
    /// What is done once the box of this comment, the first chosen, was given a name.
    pub for_a_name: Option<(ObjectId, Edit)>,
    /// What the window says.
    pub said: Option<String>,
}

impl Came {
    /// Nothing but a sentence.
    fn saying(why: String) -> Self {
        Self {
            said: Some(why),
            ..Self::default()
        }
    }
}

impl CommentList {
    /// The comments chosen, in the order of the rows.
    fn chosen_entries(&self) -> Vec<&Arc<Entry>> {
        (0..self.rows.len())
            .filter(|_| !self.chosen.is_empty())
            .filter_map(|at| self.entry(at))
            .filter(|entry| self.chosen.contains(&entry.annotation))
            .collect()
    }

    /// How many are chosen.
    #[must_use]
    pub fn chosen(&self) -> usize {
        self.chosen.len()
    }

    /// The acts for what is chosen, in their order: none where nothing is. `reader` is the name the
    /// person writes under.
    #[must_use]
    pub fn acts(&self, viewer: &dyn Answering, reader: &str) -> Vec<ShownAct> {
        let chosen = self.chosen_entries();
        let locked = |comment| {
            viewer
                .refuses(Operation::Annotate, comment)
                .then_some(LOCKED)
        };
        let shown = |act, dimmed| ShownAct {
            act,
            on: None,
            dimmed,
        };
        let all = locked(None);
        let done = ShownAct {
            act: Act::Done,
            on: Some(!chosen.is_empty() && chosen.iter().all(|entry| entry.is_done_by(reader))),
            dimmed: all,
        };
        let marks = chosen.iter().filter(|entry| entry.to_black_out).count();
        match chosen.as_slice() {
            [] => Vec::new(),
            [one] if one.to_black_out => vec![shown(Act::Delete, locked(Some(one.annotation)))],
            [one] => {
                let mut acts = vec![shown(Act::Reply, all), done];
                if let Some(note) = one.note {
                    acts.push(shown(Act::Change, locked(Some(note))));
                }
                acts.push(shown(Act::Delete, locked(Some(one.annotation))));
                acts
            }
            _ => [done]
                .into_iter()
                .chain(
                    [
                        Act::Decide(State::Accept),
                        Act::Decide(State::Reject),
                        Act::Delete,
                    ]
                    .into_iter()
                    .chain(Swatch::ALL.map(Act::Colour))
                    .map(|act| shown(act, all)),
                )
                .map(|shown| ShownAct {
                    dimmed: shown
                        .dimmed
                        .or((marks > 0 && shown.act != Act::Delete).then_some(NOT_A_COMMENT)),
                    ..shown
                })
                .collect(),
        }
    }

    /// `act` done to what is chosen, by a person who writes under the name `reader`.
    pub fn act(&mut self, viewer: &dyn Answering, reader: &str, act: Act) -> Came {
        let chosen = self.chosen_entries();
        let Some(first) = chosen.first().map(|entry| entry.annotation) else {
            return Came::default();
        };
        if let Some(why) = self
            .acts(viewer, reader)
            .iter()
            .find(|shown| shown.act == act)
            .map_or_else(
                // Asked for by a key, where its button is not there.
                || {
                    (act != Act::Delete && chosen.iter().any(|entry| entry.to_black_out))
                        .then_some(NOT_A_COMMENT)
                },
                |shown| shown.dimmed,
            )
        {
            return Came::saying(why.to_owned());
        }
        let with_a_box = chosen
            .iter()
            .find(|entry| entry.note.is_some())
            .map_or(first, |entry| entry.annotation);
        let in_the_box = |button| Came {
            in_the_box: Some((first, WindowAct::InTheBox(button))),
            ..Came::default()
        };
        let state = match act {
            Act::Reply => return in_the_box(Button::Reply),
            Act::Change => return in_the_box(Button::Change),
            Act::Delete => {
                let send = self.deed(CommentDeed::Delete);
                self.after_the_chosen();
                return send;
            }
            Act::Colour(swatch) => {
                let keep = chosen.iter().filter(|entry| !entry.coloured).count();
                let mut came = self.deed(CommentDeed::Colour(swatch.colour()));
                if keep > 0 && came.said.is_none() {
                    came.said = Some(format!(
                        "{keep} of them keep their colour: only notes and marks over words can be \
                         given another."
                    ));
                }
                return came;
            }
            Act::Done if chosen.iter().all(|entry| entry.is_done_by(reader)) => {
                CommentState::NothingIndicated
            }
            Act::Done => CommentState::Completed,
            Act::Decide(State::Accept) => CommentState::Accepted,
            Act::Decide(State::Reject) => CommentState::Rejected,
        };
        let deed = match self.edit(CommentDeed::State(state)) {
            Ok(deed) => deed,
            Err(why) => return Came::saying(why),
        };
        // Table 172's /T "shall specify the user", so the box of the first asks for the name.
        if reader.is_empty() {
            return Came {
                // One with a box to ask in, which a sound has not.
                for_a_name: Some((with_a_box, deed)),
                ..Came::default()
            };
        }
        Came {
            send: vec![Command::Edit(deed)],
            ..Came::default()
        }
    }

    /// `deed` done to all that are chosen.
    fn deed(&self, deed: CommentDeed) -> Came {
        match self.edit(deed) {
            Ok(edit) => Came {
                send: vec![Command::Edit(edit)],
                ..Came::default()
            },
            Err(why) => Came::saying(why),
        }
    }

    /// One deed for all that are chosen: an edit of its own for one, so that the list of what was
    /// changed names it, and one step for several. Where they are too many, what is said instead.
    fn edit(&self, deed: CommentDeed) -> Result<Edit, String> {
        let chosen: Vec<ObjectId> = self
            .chosen_entries()
            .iter()
            .map(|entry| entry.annotation)
            .collect();
        Ok(match (chosen.as_slice(), deed) {
            (&[annotation], CommentDeed::Delete) => Edit::Delete { annotation },
            (&[to], CommentDeed::State(state)) => Edit::State { to, state },
            _ if chosen.len() > MOST_COMMENTS_AT_ONCE => {
                return Err(format!(
                    "Nothing was changed: at most {MOST_COMMENTS_AT_ONCE} comments are changed at \
                     once, and {} are chosen.",
                    chosen.len()
                ));
            }
            _ => Edit::Comments {
                annotations: chosen,
                deed,
            },
        })
    }

    /// The next comment becomes the one the keyboard is on, before the chosen ones go. The page stays
    /// where it is.
    fn after_the_chosen(&mut self) {
        let next = (self.current().unwrap_or(0)..self.rows.len())
            .chain((0..self.current().unwrap_or(0)).rev())
            .filter_map(|at| self.entry(at))
            .map(|entry| entry.annotation)
            .find(|annotation| !self.chosen.contains(annotation));
        self.chosen = next.into_iter().collect();
        self.current = next;
        self.anchor = next;
    }
}
