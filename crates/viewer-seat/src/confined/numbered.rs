//! The numbers a window knows its workers' questions by.
//!
//! Every worker numbers the questions it asks from the first ([`QuestionNumber`]), so two documents of one
//! window, or a worker and the one that took its place, give the same numbers. A yes must reach the question
//! that was on the screen and no other (ADR 9837). Each question is therefore numbered here as it
//! arrives, by one count for the whole seat, and the worker's number is put back in the answer.
//! A save's number is the wire's to give (ADR 10618), by the same reasoning.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use viewer_core::{Command, Event, QuestionNumber};

/// How many questions are remembered, newest kept: an answer to one forgotten answers nothing.
const MOST: usize = 256;

/// One count for everything a seat's workers ask and have drawn.
#[derive(Debug, Clone, Default)]
pub(super) struct Count(Arc<AtomicU64>);

impl Count {
    /// The next number, from one.
    pub(super) fn next(&self) -> u64 {
        self.0.fetch_add(1, Ordering::Relaxed).wrapping_add(1)
    }
}

/// The questions of one worker, by their two numbers: the seat's and the worker's.
#[derive(Debug, Default)]
pub(super) struct Questions {
    count: Count,
    known: VecDeque<(QuestionNumber, QuestionNumber)>,
}

impl Questions {
    /// No question yet, to be numbered by `count`.
    pub(super) fn counted_by(count: Count) -> Self {
        Self {
            count,
            known: VecDeque::new(),
        }
    }

    /// Gives the question `event` asks, where it asks one, the seat's number.
    pub(super) fn arrived(&mut self, event: &mut Event) {
        let Some(number) = number_of(event) else {
            return;
        };
        let here = QuestionNumber::new(self.count.next());
        if self.known.len() >= MOST {
            self.known.pop_front();
        }
        self.known
            .push_back((here, std::mem::replace(number, here)));
    }

    /// `command` as the worker is to read it: an answer under the worker's own number, and under one no
    /// question has where this worker asked no such question.
    pub(super) fn as_the_worker_says(&self, command: Command) -> Command {
        match command {
            Command::InAnswerTo { question, answer } => Command::InAnswerTo {
                question: self
                    .known
                    .iter()
                    .find(|(here, _)| *here == question)
                    .map_or(QuestionNumber::new(0), |(_, worker)| *worker),
                answer,
            },
            command => command,
        }
    }

    /// The worker is gone, and its questions with it.
    pub(super) fn forget(&mut self) {
        self.known.clear();
    }
}

/// The number of the question `event` asks.
pub(super) const fn number_of(event: &mut Event) -> Option<&mut QuestionNumber> {
    match event {
        Event::NeedsFile { number, .. }
        | Event::Asking { number, .. }
        | Event::AskingToRunScripts { number, .. }
        | Event::ScriptAsking { number, .. } => Some(number),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{Count, MOST, Questions, number_of};
    use viewer_core::{Command, DocumentId, Event, Purpose, QuestionNumber};

    fn asked(number: u64) -> Event {
        Event::NeedsFile {
            document: DocumentId(1),
            purpose: Purpose::ImportData,
            name: String::new(),
            beside: false,
            number: QuestionNumber::new(number),
        }
    }

    /// The seat's number of a question the worker numbers `number`.
    fn arrives(questions: &mut Questions, number: u64) -> QuestionNumber {
        let mut event = asked(number);
        questions.arrived(&mut event);
        *number_of(&mut event).expect("it asks")
    }

    /// The number the worker reads in an answer to `question`.
    fn told(questions: &Questions, question: QuestionNumber) -> u64 {
        match questions.as_the_worker_says(Command::Undo.in_answer_to(question)) {
            Command::InAnswerTo { question, .. } => question.get(),
            other => panic!("{other:?}"),
        }
    }

    /// Two workers that give one number asked two questions, and an answer finds its own and no other.
    #[test]
    fn an_answer_reaches_the_worker_that_asked() {
        let count = Count::default();
        let mut one = Questions::counted_by(count.clone());
        let mut other = Questions::counted_by(count);
        let (first, second) = (arrives(&mut one, 1), arrives(&mut other, 1));
        assert_ne!(first, second);
        assert_eq!((told(&one, first), told(&other, second)), (1, 1));
        assert_eq!(told(&other, first), 0, "it did not ask that");
        one.forget();
        assert_eq!(told(&one, first), 0, "the worker that asked is gone");
    }

    #[test]
    fn the_oldest_is_forgotten_past_the_bound() {
        let mut questions = Questions::default();
        let first = arrives(&mut questions, 7);
        for number in 0..MOST {
            arrives(&mut questions, u64::try_from(number).expect("small"));
        }
        assert_eq!(questions.known.len(), MOST);
        assert_eq!(told(&questions, first), 0);
    }
}
