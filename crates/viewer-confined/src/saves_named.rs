//! The numbers a window knows its worker's saves by (ADR 10618).
//!
//! A worker numbers the saves it makes from the first, as every process does ([`SaveNumber`]), so the
//! worker that replaces a dead one gives the same numbers again, and a worker that was taken over gives
//! what it likes. The window's word that a save is on disk takes the unsaved mark off, so it must name
//! one save and no other. Each save is therefore numbered here as it arrives, by this process's own
//! count, and the worker's number is put back in the word that goes down to it.

use std::collections::VecDeque;

use viewer_core::{Command, Event, SaveNumber};

/// How many saves are remembered, newest kept: as many as the worker's viewer has waiting for a word
/// about them. A word for one forgotten names no save, and the mark stays on.
const MOST: usize = 16;

/// What each save this worker handed over is called on the two sides, oldest first.
#[derive(Debug, Default)]
pub(crate) struct SavesNamed(VecDeque<(SaveNumber, SaveNumber)>);

impl SavesNamed {
    /// Gives each save among `events` a number of this process's own.
    pub(crate) fn arrived(&mut self, events: &mut [Event]) {
        for event in events {
            let (Event::Saved { save, .. }
            | Event::Appended { save, .. }
            | Event::FreshCopy { save, .. }) = event
            else {
                continue;
            };
            let here = SaveNumber::fresh();
            if self.0.len() >= MOST {
                self.0.pop_front();
            }
            self.0.push_back((here, std::mem::replace(save, here)));
        }
    }

    /// The word for a save as the worker is to read it, by the worker's number, and by none where this
    /// worker handed over no such save. `None` for every other command, which is sent as it is.
    pub(crate) fn as_the_worker_says(&self, command: &Command) -> Option<Command> {
        match command {
            Command::Written { document, save } => Some(Command::Written {
                document: *document,
                save: self.of_the_worker(*save),
            }),
            Command::InAnswerTo { question, answer } => {
                self.as_the_worker_says(answer)
                    .map(|answer| Command::InAnswerTo {
                        question: *question,
                        answer: Box::new(answer),
                    })
            }
            _ => None,
        }
    }

    /// The worker's number of the save this side calls `here`. No save has the number 0.
    fn of_the_worker(&self, here: SaveNumber) -> SaveNumber {
        self.0
            .iter()
            .find(|(known, _)| *known == here)
            .map_or(SaveNumber::new(0), |(_, worker)| *worker)
    }
}

#[cfg(test)]
mod tests {
    use viewer_core::{Command, DocumentId, Event, QuestionNumber, SaveNumber};

    use super::{MOST, SavesNamed};

    const DOCUMENT: DocumentId = DocumentId(1);

    /// A save the worker numbers `number`, as the window is given it.
    fn arrives(named: &mut SavesNamed, number: u64) -> SaveNumber {
        let mut events = [Event::Saved {
            document: DOCUMENT,
            save: SaveNumber::new(number),
            bytes: Vec::new(),
        }];
        named.arrived(&mut events);
        events[0].save().expect("it is a save still")
    }

    /// The number the worker reads in the word for `save`.
    fn told(named: &SavesNamed, save: SaveNumber) -> u64 {
        let word = Command::Written {
            document: DOCUMENT,
            save,
        };
        match named.as_the_worker_says(&word) {
            Some(Command::Written { save, .. }) => save.get(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_worker_s_number_is_its_own_and_the_window_s_is_never_given_twice() {
        let (mut dead, mut next) = (SavesNamed::default(), SavesNamed::default());
        let first = arrives(&mut dead, 1);
        let second = arrives(&mut next, 1);
        // A worker that gives one number twice has made two saves of this side's.
        let again = arrives(&mut next, 1);
        assert!(first != second && second != again && first != again);
        assert_eq!(told(&dead, first), 1);
        assert_eq!(told(&next, second), 1);
        assert_eq!(told(&next, first), 0, "a dead worker's save is none of its");
        assert_eq!(told(&next, SaveNumber::new(u64::MAX)), 0);
    }

    /// The word for a save given in answer to a question is the same word inside the answer, and an answer
    /// with no save in it is sent as it is.
    #[test]
    fn a_save_named_in_an_answer_is_named_as_the_worker_does() {
        let mut named = SavesNamed::default();
        let save = arrives(&mut named, 7);
        let question = QuestionNumber::new(3);
        let answers = |answer| Command::InAnswerTo {
            question,
            answer: Box::new(answer),
        };
        let word = answers(Command::Written {
            document: DOCUMENT,
            save,
        });
        let Some(Command::InAnswerTo {
            question: asked,
            answer,
        }) = named.as_the_worker_says(&word)
        else {
            panic!("an answer that names a save is said again");
        };
        assert_eq!(asked, question);
        assert!(matches!(*answer, Command::Written { save, .. } if save.get() == 7));
        assert!(named.as_the_worker_says(&answers(Command::Save)).is_none());
    }

    #[test]
    fn the_oldest_is_forgotten_past_the_bound() {
        let mut named = SavesNamed::default();
        let saves: Vec<SaveNumber> = (1..=20).map(|number| arrives(&mut named, number)).collect();
        assert_eq!(named.0.len(), MOST);
        assert_eq!(told(&named, saves[0]), 0);
        assert_eq!(told(&named, saves[19]), 20);
    }
}
