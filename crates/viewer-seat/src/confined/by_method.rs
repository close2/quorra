//! What the window knows of the things its viewer answers by a method ([`Method`]), as [`super::held`]
//! holds the answers to its questions.

use std::cell::RefCell;

use viewer_confined::{Answered, Method};

/// How many times the viewer is heard before a thing the window no longer asks is no longer asked ahead.
const ASKED_AHEAD_FOR: u64 = 2;

/// How many answers are held, newest kept: one of each kind for a document, and one for each operation.
const MOST: usize = 32;

/// One answer as the courier hands it over.
#[derive(Debug)]
pub(super) struct Made {
    /// What was asked.
    pub(super) method: Method,
    /// What the worker said, or `None` where it would not.
    pub(super) answer: Option<Answered>,
    /// The number of the last command performed before it was given.
    pub(super) through: u64,
}

/// The last answers, and what is on its way.
#[derive(Debug, Default)]
pub(super) struct ByMethod {
    known: Vec<Made>,
    coming: RefCell<Vec<Method>>,
    lately: RefCell<Vec<(Method, u64)>>,
}

impl ByMethod {
    /// Notes that the window asks `method`, having heard its viewer `heard` times. Whether the courier is
    /// to be told: no exchange under way brings it.
    pub(super) fn is_wanted(&self, method: Method, heard: u64) -> bool {
        if is_asked_ahead(method) {
            let mut lately = self.lately.borrow_mut();
            lately.retain(|(asked, _)| *asked != method);
            lately.push((method, heard));
        }
        let mut coming = self.coming.borrow_mut();
        let sends = !coming.contains(&method);
        if sends {
            coming.push(method);
        }
        sends
    }

    /// What goes down behind the next command, everything before it being of another state from then on.
    pub(super) fn behind(&mut self) -> Vec<Method> {
        let methods: Vec<Method> = self
            .lately
            .get_mut()
            .iter()
            .map(|(asked, _)| *asked)
            .collect();
        self.coming.get_mut().clone_from(&methods);
        methods
    }

    /// Takes in `answers`, the viewer being heard for the `heard`th time.
    pub(super) fn take(&mut self, answers: Vec<Made>, heard: u64) {
        for made in answers {
            self.known.retain(|known| known.method != made.method);
            self.known.push(made);
        }
        let over = self.known.len().saturating_sub(MOST);
        let dropped: Vec<Method> = self.known.drain(..over).map(|made| made.method).collect();
        self.coming
            .get_mut()
            .retain(|method| !dropped.contains(method));
        self.lately
            .get_mut()
            .retain(|(_, at)| heard.saturating_sub(*at) < ASKED_AHEAD_FOR);
    }

    /// The answer to `method` as it stands after command number `sent`.
    pub(super) fn current(&self, method: Method, sent: u64) -> Option<&Answered> {
        self.find(method)
            .filter(|made| made.through == sent)?
            .answer
            .as_ref()
    }

    /// The last answer to it, whatever has been sent since.
    pub(super) fn last(&self, method: Method) -> Option<&Answered> {
        self.find(method)?.answer.as_ref()
    }

    fn find(&self, method: Method) -> Option<&Made> {
        self.known.iter().find(|made| made.method == method)
    }
}

/// Whether a window that asks `method` asks it again after the next command: what *Undo* would do stands
/// in its menu. The others are asked once, before something is begun, and one of them reads every page's
/// list of annotations.
const fn is_asked_ahead(method: Method) -> bool {
    match method {
        Method::UndoAndRedo(_) => true,
        Method::Allowed(_) | Method::MarkedPages(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{ByMethod, Made};
    use pdf_model::restriction::Operation;
    use viewer_confined::{Answered, Method, Steps};
    use viewer_core::{Allowed, DocumentId};

    #[test]
    fn a_menu_s_undo_is_asked_ahead_and_a_question_before_an_act_is_not() {
        let undo = Method::UndoAndRedo(DocumentId(1));
        let copies = Method::Allowed(Operation::Extract);
        let mut by_method = ByMethod::default();
        assert!(by_method.is_wanted(undo, 1));
        assert!(!by_method.is_wanted(undo, 1), "it is on its way");
        assert!(by_method.is_wanted(copies, 1));
        assert_eq!(by_method.behind(), [undo]);
        assert!(!by_method.is_wanted(undo, 1), "the command brings it");
        assert!(by_method.is_wanted(copies, 1), "and not this");
        let steps = Answered::UndoAndRedo(Box::new(Steps {
            undo: None,
            redo: None,
        }));
        let made = |method, answer| Made {
            method,
            answer: Some(answer),
            through: 4,
        };
        by_method.take(
            vec![
                made(undo, steps),
                made(copies, Answered::Allowed(Allowed::Freely)),
            ],
            2,
        );
        assert!(by_method.current(undo, 4).is_some());
        assert!(by_method.current(undo, 5).is_none());
        assert!(by_method.last(undo).is_some());
        by_method.take(Vec::new(), 3);
        assert!(
            by_method.behind().is_empty(),
            "nobody has asked for a while"
        );
    }
}
