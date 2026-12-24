//! Which question an answer is to (ADR 9837).
//!
//! A document's name is the host's and outlives the file under it: a link without Table 203's
//! `/NewWindow` puts another file in the same tab (ISO 32000-2 §12.6.4.3), and a tab may be closed
//! and its name given out again. An answer that says only which *document* it is about is therefore
//! an answer to whichever file is there when it arrives, and a person's yes to one file's scripts
//! would run another's. `CLAUDE.md`'s *ask* level, under *A document's restrictions are the
//! reader's to set*, is a yes to the words that were on the screen.
//!
//! So every question this crate asks carries a [`QuestionNumber`], given out once and never again by
//! one viewer, and [`crate::Command::InAnswerTo`] says which question it answers. A number whose
//! question went with its file finds nothing here and is said, not carried out.
//!
//! **A host that names no question cannot grant by leaving it out.** A bare
//! [`crate::Command::Answer`], [`crate::Command::AnswerScripts`], [`crate::Command::AnswerScript`],
//! [`crate::Command::Supply`], [`crate::Command::SupplyFor`] or a [`crate::Command::Respond`] to an
//! import answers the document's oldest question of its kind, and does so only while no file that has
//! gone from under the name left a question of that kind unanswered. After that no bare answer of
//! the kind is carried out under that name again: a host may put its questions in any order, so
//! nothing in a bare yes says which file's words were on the screen. A host that answers every
//! question before its file goes, or never shows a second file under one name, meets none of this.

use crate::command::{Command, Purpose};
use crate::event::Event;
use crate::viewer::DocumentId;

/// How the note ends that says an edit, a save or a print was not done because a restriction's
/// question already waits for the reader ([`crate::Event::Reported`]): what tells it from a note
/// about something that was done.
pub const ONE_QUESTION_AT_A_TIME: &str = "one question is asked at a time";

/// What a press is called that landed on a read-only annotation and is held behind the reader's
/// question, or passed over behind another one: nothing is pressed, so it begins no selection
/// (ADR 4177). A host that keeps account of the selection reads it in the report that passes a press
/// over, beside [`ONE_QUESTION_AT_A_TIME`].
pub const A_READ_ONLY_PRESS: &str = "a press on a read-only annotation";

/// The name of one question a viewer asked: on the event that asks it, and on
/// [`Command::InAnswerTo`].
///
/// Unlike [`DocumentId`] the viewer gives it, because what it tells apart is what the host cannot
/// see: two files that stood under one name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct QuestionNumber(u64);

impl QuestionNumber {
    /// What an event carries until the command that raised it ends and its question is numbered
    /// ([`Questions::number`]). No question has this number, so an answer to it answers nothing.
    pub(crate) const UNNUMBERED: Self = Self(0);

    /// The number a transport carried as [`Self::get`]'s value.
    #[must_use]
    pub const fn new(number: u64) -> Self {
        Self(number)
    }

    /// The number, for a transport or a trace.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// A file a document asked its host for, as [`Event::NeedsFile`] named it: which document, what for,
/// and which of its requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wanted {
    /// The document whose event asked.
    pub document: DocumentId,
    /// What the bytes are wanted for.
    pub purpose: Purpose,
    /// Which question it was.
    pub number: QuestionNumber,
}

impl Wanted {
    /// The answer to this request and to no other: its bytes, or `None` where the host declines.
    #[must_use]
    pub fn supplied(self, bytes: Option<Vec<u8>>) -> Command {
        Command::SupplyFor {
            document: self.document,
            purpose: self.purpose,
            bytes,
        }
        .in_answer_to(self.number)
    }
}

impl Command {
    /// This command as the answer to the question of that number.
    #[must_use]
    pub fn in_answer_to(self, question: QuestionNumber) -> Self {
        Self::InAnswerTo {
            question,
            answer: Box::new(self),
        }
    }

    /// The command itself, out of the [`Self::InAnswerTo`] that says which question it answers: for
    /// a reader that asks what kind of command this is.
    #[must_use]
    pub fn bare(&self) -> &Self {
        match self {
            Self::InAnswerTo { answer, .. } => answer,
            other => other,
        }
    }
}

/// What a question asks about, which decides the command that answers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum About {
    /// [`Event::Asking`] about processing a file that is not open yet (§12.11.6), which stands
    /// beside whatever is open under the name.
    Arriving,
    /// [`Event::Asking`] about an operation on the file that is open.
    Operation,
    /// [`Event::AskingToRunScripts`].
    Scripts,
    /// [`Event::ScriptAsking`].
    Script,
    /// [`Event::NeedsFile`].
    File(Purpose),
}

/// One question asked and not answered.
#[derive(Debug)]
struct Standing {
    /// Its number.
    number: QuestionNumber,
    /// The document it is about.
    document: DocumentId,
    /// What it asks.
    about: About,
    /// The file as the document named it, for an [`Event::NeedsFile`]: which import a fetched
    /// [`Command::Respond`] brings the data for, since several fetches end in any order.
    name: Option<String>,
}

/// What an answer may do beyond what its command says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Settled {
    /// Nothing: the command says all of it.
    AsItSays,
    /// A [`Command::Answer`] about an operation on the file that is open, where another file may be
    /// waiting under the same name for an answer of its own.
    OfTheOpenFile,
    /// The file it supplies or declines is for the request at this place, from zero, among those
    /// the document has open for the purpose ([`crate::awaited::Awaited::take`]).
    Request(usize),
}

/// What a viewer asked and has not been answered.
#[derive(Debug, Default)]
pub(crate) struct Questions {
    /// The last number given out.
    last: u64,
    /// The questions that wait, oldest first.
    standing: Vec<Standing>,
    /// The kinds of question that went unanswered with the file they were about, each once for each
    /// name. A bare answer of such a kind is ambiguous from then on; one that names its question
    /// needs none of it. As long as the host's own list of names, times the kinds there are.
    left: Vec<(DocumentId, About)>,
}

/// Most questions of one kind held for one document. A host answers each, were it only to decline;
/// past this the oldest is one it has left unanswered for good, and a document that asks on every
/// page turn may not grow a list with it.
pub(crate) const MAX_REQUESTS: usize = 64;

/// What is said of an answer to a question that went with its file.
pub(crate) const NOTHING_ASKED: &str = "an answer was not carried out: the question it answers was \
     about a file that is no longer open here, or was already answered";

/// What is said of an answer that names no question where a file that has gone left one.
pub(crate) const WHOSE_ANSWER: &str = "an answer was not carried out: it does not say which \
     question it answers, and a file open here before this one had asked the same";

impl Questions {
    /// Numbers the questions among `events`, in the order they were raised, and lets go of a file's
    /// questions where an event says that the file has gone.
    ///
    /// Asked once, where a command ends, rather than where each question is raised: a site that
    /// raises one cannot then forget to number it.
    pub(crate) fn number(&mut self, events: &mut [Event], arriving: impl Fn(DocumentId) -> bool) {
        for event in events {
            match event {
                Event::Asking {
                    document,
                    operation,
                    number,
                    ..
                } => {
                    let about = if *operation == pdf_model::restriction::Operation::Process
                        && arriving(*document)
                    {
                        // One file arrives under a name at a time, so an earlier question of this
                        // kind is about a file that was put down for this one.
                        self.leave(|standing| {
                            standing.document == *document && standing.about == About::Arriving
                        });
                        About::Arriving
                    } else {
                        About::Operation
                    };
                    *number = self.raise(*document, about, None);
                }
                Event::AskingToRunScripts {
                    document, number, ..
                } => *number = self.raise(*document, About::Scripts, None),
                Event::ScriptAsking {
                    document, number, ..
                } => *number = self.raise(*document, About::Script, None),
                Event::NeedsFile {
                    document,
                    purpose,
                    name,
                    number,
                    ..
                } => {
                    *number = self.raise(*document, About::File(*purpose), Some(name.clone()));
                }
                // The runner answered it as a closed dialogue does (ADR 1643).
                Event::ScriptQuestionWithdrawn { document } => self.standing.retain(|standing| {
                    standing.document != *document || standing.about != About::Script
                }),
                // Another file stands under the name, or none.
                Event::Opened { document, .. } | Event::Closed(document) => {
                    self.leave(|standing| {
                        standing.document == *document && standing.about != About::Arriving
                    });
                }
                _ => {}
            }
        }
        // A file put down unprocessed — another open under its name, or a close — says nothing of
        // its own, so its question is looked for rather than waited for.
        self.leave(|standing| standing.about == About::Arriving && !arriving(standing.document));
    }

    /// Records one question and answers its number.
    fn raise(
        &mut self,
        document: DocumentId,
        about: About,
        name: Option<String>,
    ) -> QuestionNumber {
        self.last = self.last.saturating_add(1);
        let number = QuestionNumber(self.last);
        hold(
            &mut self.standing,
            Standing {
                number,
                document,
                about,
                name,
            },
        );
        number
    }

    /// Takes the questions `gone` picks out of those that wait, and remembers the kind of each as
    /// left unanswered.
    fn leave(&mut self, gone: impl Fn(&Standing) -> bool) {
        for standing in self.standing.extract_if(.., |standing| gone(standing)) {
            let kind = (standing.document, standing.about);
            if !self.left.contains(&kind) {
                self.left.push(kind);
            }
        }
    }

    /// Which question `answer`, given to the one of that number, answers — which then no longer
    /// waits — or `None` where no such question does.
    pub(crate) fn settle(&mut self, question: QuestionNumber, answer: &Command) -> Option<Settled> {
        let at = self
            .standing
            .iter()
            .position(|standing| standing.number == question && standing.takes(answer))?;
        let place = self.place(at);
        Some(match self.standing.remove(at).about {
            About::Operation => Settled::OfTheOpenFile,
            About::File(_) => Settled::Request(place),
            About::Arriving | About::Scripts | About::Script => Settled::AsItSays,
        })
    }

    /// The document whose question has that number, where it still waits: whose file a
    /// [`Command::Supply`] in answer to it brings, whichever document is in front by then.
    pub(crate) fn document(&self, question: QuestionNumber) -> Option<DocumentId> {
        self.standing
            .iter()
            .find(|standing| standing.number == question)
            .map(|standing| standing.document)
    }

    /// How many questions of the same kind about the same document wait before the one at `at`.
    fn place(&self, at: usize) -> usize {
        self.standing.get(at).map_or(0, |one| {
            self.standing
                .iter()
                .take(at)
                .filter(|earlier| earlier.document == one.document && earlier.about == one.about)
                .count()
        })
    }

    /// What `answer`, which names no question, may do — anything it says, where no file that went
    /// before this one left a question of the kind or `answer` is no answer at all — or `None`
    /// where nothing says which file it is about.
    ///
    /// `focused` is the document a [`Command::Supply`] is for.
    pub(crate) fn settle_bare(
        &mut self,
        answer: &Command,
        focused: Option<DocumentId>,
    ) -> Option<Settled> {
        let Some((document, kinds)) = answered_by(answer, focused) else {
            return Some(Settled::AsItSays);
        };
        let ambiguous = kinds
            .into_iter()
            .flatten()
            .any(|kind| self.left.contains(&(document, kind)));
        if ambiguous {
            return None;
        }
        // Fetched data says where it came from, so it is matched with the import that named it and
        // not with the oldest.
        if let Command::Respond { source, .. } = answer {
            let named = |standing: &Standing| {
                standing.takes(answer) && standing.name.as_deref() == Some(source.as_str())
            };
            return Some(match self.standing.iter().position(named) {
                Some(at) => {
                    let place = self.place(at);
                    self.standing.remove(at);
                    Settled::Request(place)
                }
                None => Settled::AsItSays,
            });
        }
        // The oldest of its kind, which is the first the document has open.
        let settled = match kinds {
            [Some(About::File(_)), _] => Settled::Request(0),
            _ => Settled::AsItSays,
        };
        // The first kind first, which is `Viewer::answer`'s order: a file arriving is settled
        // before an operation on the one it would replace.
        for kind in kinds.into_iter().flatten() {
            if let Some(at) = self
                .standing
                .iter()
                .position(|standing| standing.document == document && standing.about == kind)
            {
                self.standing.remove(at);
                break;
            }
        }
        Some(settled)
    }
}

/// Puts `standing` last in `list`, letting go of the oldest of its kind past [`MAX_REQUESTS`].
fn hold(list: &mut Vec<Standing>, standing: Standing) {
    let of_its_kind =
        |one: &Standing| one.document == standing.document && one.about == standing.about;
    if list.iter().filter(|one| of_its_kind(one)).count() >= MAX_REQUESTS
        && let Some(oldest) = list.iter().position(of_its_kind)
    {
        list.remove(oldest);
    }
    list.push(standing);
}

/// Whether `answer` declines what it answers: nothing was released, so an answer of its kind that
/// reaches no question is no loss to say.
pub(crate) const fn declines(answer: &Command) -> bool {
    matches!(
        answer,
        Command::Answer { proceed: false, .. }
            | Command::AnswerScripts { proceed: false, .. }
            | Command::Supply { bytes: None, .. }
            | Command::SupplyFor { bytes: None, .. }
    )
}

impl Standing {
    /// Whether `answer` is this question's kind of answer, about the document it is about.
    fn takes(&self, answer: &Command) -> bool {
        answered_by(answer, None).is_some_and(|(document, kinds)| {
            document == self.document && kinds.contains(&Some(self.about))
        })
    }
}

/// The document `answer` is about, where it is an answer at all.
pub(crate) fn document_of(answer: &Command, focused: Option<DocumentId>) -> Option<DocumentId> {
    answered_by(answer, focused).map(|(document, _)| document)
}

/// Which document's questions `answer` answers, and of which kinds; `None` for a command that
/// answers none.
fn answered_by(
    answer: &Command,
    focused: Option<DocumentId>,
) -> Option<(DocumentId, [Option<About>; 2])> {
    Some(match answer {
        Command::Answer { document, .. } => {
            (*document, [Some(About::Arriving), Some(About::Operation)])
        }
        Command::AnswerScripts { document, .. } => (*document, [Some(About::Scripts), None]),
        Command::AnswerScript { document, .. } => (*document, [Some(About::Script), None]),
        Command::SupplyFor {
            document, purpose, ..
        } => (*document, [Some(About::File(*purpose)), None]),
        Command::Supply { purpose, .. } => (focused?, [Some(About::File(*purpose)), None]),
        // Form data fetched from the URL an import named answers that import (ADR 1527).
        Command::Respond {
            document,
            answers: crate::Answered::Import,
            ..
        } => (*document, [Some(About::File(Purpose::ImportData)), None]),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::{MAX_REQUESTS, QuestionNumber, Questions, Settled};
    use crate::{Command, DocumentId, Event, Purpose};
    use pdf_model::restriction::Operation;

    const TAB: DocumentId = DocumentId(1);

    /// `operation` asked about under [`TAB`], numbered with `arriving` saying whether another file
    /// waits there to be processed.
    fn asked(questions: &mut Questions, operation: Operation, arriving: bool) -> QuestionNumber {
        let mut events = [Event::Asking {
            document: TAB,
            operation,
            notes: Vec::new(),
            number: QuestionNumber::UNNUMBERED,
        }];
        questions.number(&mut events, |_| arriving);
        let [Event::Asking { number, .. }] = events else {
            unreachable!("the event is the one above");
        };
        number
    }

    fn yes() -> Command {
        Command::Answer {
            document: TAB,
            proceed: true,
        }
    }

    /// A file arriving under a name and an operation on the file open there are two questions one
    /// command answers, and the number says which (§12.11.6, ADR 9569).
    #[test]
    fn an_answer_about_the_open_file_is_not_one_about_the_file_arriving() {
        let mut questions = Questions::default();
        let open = asked(&mut questions, Operation::Modify, false);
        let arriving = asked(&mut questions, Operation::Process, true);
        assert_eq!(questions.settle(open, &yes()), Some(Settled::OfTheOpenFile));
        assert_eq!(questions.settle(arriving, &yes()), Some(Settled::AsItSays));
        assert_eq!(questions.settle(arriving, &yes()), None, "answered once");
    }

    /// A file put down for the next one takes its question with it.
    #[test]
    fn a_file_that_no_longer_arrives_is_asked_about_no_more() {
        let mut questions = Questions::default();
        let first = asked(&mut questions, Operation::Process, true);
        let second = asked(&mut questions, Operation::Process, true);
        assert_eq!(questions.settle(first, &yes()), None);
        questions.number(&mut [], |_| false);
        assert_eq!(questions.settle(second, &yes()), None);
    }

    /// An answer of another kind answers nothing, whatever its number.
    #[test]
    fn a_number_is_answered_by_its_own_kind_of_answer() {
        let mut questions = Questions::default();
        let open = asked(&mut questions, Operation::Modify, false);
        let scripts = Command::AnswerScripts {
            document: TAB,
            proceed: true,
        };
        assert_eq!(questions.settle(open, &scripts), None);
        assert_eq!(
            questions.settle(QuestionNumber::UNNUMBERED, &yes()),
            None,
            "no question has it"
        );
    }

    /// A document that asks for a file again and again of a host that answers none holds a bounded
    /// list, the newest requests in it.
    #[test]
    fn requests_nobody_answers_are_bounded() {
        let mut questions = Questions::default();
        for _ in 0..MAX_REQUESTS.saturating_mul(3) {
            let mut events = [Event::NeedsFile {
                document: TAB,
                purpose: Purpose::ImportData,
                name: "data.fdf".to_owned(),
                beside: false,
                number: QuestionNumber::UNNUMBERED,
            }];
            questions.number(&mut events, |_| false);
        }
        assert_eq!(questions.standing.len(), MAX_REQUESTS);
    }
}
