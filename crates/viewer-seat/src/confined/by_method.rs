//! What the window knows of the things its viewer answers by a method ([`Method`]), as [`super::held`]
//! holds the answers to its questions.

use std::cell::RefCell;

use viewer_confined::{Answered, Method};
use viewer_core::{Command, DocumentId, Holding};

/// How many times the viewer is heard before a thing the window no longer asks is no longer asked ahead.
const ASKED_AHEAD_FOR: u64 = 2;

/// How many answers are held, newest kept: one of each kind for a document, one for each operation, and
/// one for each place, note and point a window draws something at.
const MOST: usize = 256;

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
        if is_asked_ahead(&method) {
            let mut lately = self.lately.borrow_mut();
            lately.retain(|(asked, _)| *asked != method);
            lately.push((method.clone(), heard));
        }
        let mut coming = self.coming.borrow_mut();
        let sends = !coming.contains(&method);
        if sends {
            coming.push(method);
        }
        sends
    }

    /// What goes down behind `command`, everything before it being of another state from then on. Where it
    /// brings the pointer somewhere, what is there is asked too: a press with the other button opens a menu
    /// of it at once. And where it makes a file of `document`, how the pages stand in that file.
    pub(super) fn behind(&mut self, command: &Command, document: DocumentId) -> Vec<Method> {
        let mut methods: Vec<Method> = self
            .lately
            .get_mut()
            .iter()
            .map(|(asked, _)| asked.clone())
            .collect();
        match command.bare() {
            Command::Pointer { at, .. } => methods.push(Method::Under(Holding::At(*at))),
            Command::Save | Command::SaveRevocation => {
                let standing = Method::Standing(document);
                if !methods.contains(&standing) {
                    methods.push(standing);
                }
            }
            _ => {}
        }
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

    /// Whether something is on its way that is of the state after command number `sent`.
    pub(super) fn owes(&self, sent: u64) -> bool {
        self.coming
            .borrow()
            .iter()
            .any(|method| self.find(method).is_none_or(|made| made.through != sent))
    }

    /// The answer to `method` as it stands after command number `sent`.
    pub(super) fn current(&self, method: &Method, sent: u64) -> Option<&Answered> {
        self.find(method)
            .filter(|made| made.through == sent)?
            .answer
            .as_ref()
    }

    /// The last answer to it, whatever has been sent since.
    pub(super) fn last(&self, method: &Method) -> Option<&Answered> {
        self.find(method)?.answer.as_ref()
    }

    /// The last answer to it, where that is of the state after command number `since` or a later one.
    pub(super) fn since(&self, method: &Method, since: u64) -> Option<&Answered> {
        self.find(method)
            .filter(|made| made.through >= since)?
            .answer
            .as_ref()
    }

    fn find(&self, method: &Method) -> Option<&Made> {
        self.known.iter().find(|made| made.method == *method)
    }
}

/// Whether a window that asks `method` asks it again after the next command: what *Undo* would do stands
/// in its menu, and what it draws stands at a place that moves with the view. The others are asked once,
/// before something is begun, and some of them read every page's list of annotations or every state of
/// the file.
const fn is_asked_ahead(method: &Method) -> bool {
    match method {
        Method::UndoAndRedo(_)
        | Method::Standing(_)
        | Method::About(_)
        | Method::Past(_)
        | Method::ShownAt(_)
        | Method::SignatureMarks
        | Method::Refuses(..)
        | Method::NoteSays(_) => true,
        Method::Allowed(_)
        | Method::MarkedPages(_)
        | Method::EarlierStates(_)
        | Method::PageNames(_)
        | Method::Under(_)
        | Method::MatchAs(_)
        | Method::Words(_)
        | Method::Places { .. }
        | Method::Comments(_)
        | Method::Picture(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{ByMethod, Made};
    use pdf_model::restriction::Operation;
    use viewer_confined::{Answered, Method, Steps};
    use viewer_core::{Allowed, Command, DocumentId};

    #[test]
    fn a_menu_s_undo_is_asked_ahead_and_a_question_before_an_act_is_not() {
        let undo = Method::UndoAndRedo(DocumentId(1));
        let copies = Method::Allowed(Operation::Extract);
        let mut by_method = ByMethod::default();
        assert!(by_method.is_wanted(undo.clone(), 1));
        assert!(!by_method.is_wanted(undo.clone(), 1), "it is on its way");
        assert!(by_method.is_wanted(copies.clone(), 1));
        assert_eq!(
            by_method.behind(&Command::Presented, DocumentId(1)),
            vec![undo.clone()]
        );
        assert!(
            !by_method.is_wanted(undo.clone(), 1),
            "the command brings it"
        );
        assert!(by_method.is_wanted(copies.clone(), 1), "and not this");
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
                made(undo.clone(), steps),
                made(copies, Answered::Allowed(Allowed::Freely)),
            ],
            2,
        );
        assert!(by_method.current(&undo, 4).is_some());
        assert!(by_method.current(&undo, 5).is_none());
        assert!(by_method.last(&undo).is_some());
        by_method.take(Vec::new(), 3);
        assert!(
            by_method
                .behind(&Command::Presented, DocumentId(1))
                .is_empty(),
            "nobody has asked for a while"
        );
    }
}
