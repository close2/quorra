//! The window's half of a confined document's scripts: the runners a reader's level made, and the
//! answer to each call the worker's relays make of them (ADRs 5382, 5397).
//!
//! **The runner is the window's, and so are its budgets.** What answers a run is the runner
//! `viewer_host::scripting` made for the level — `pdf_script_worker::ScriptWorker` at `on`, `warn`
//! and an answered `ask` — which starts the script worker at the document's first trigger, kills
//! it at its deadline, starts another after a loss and stops after its last; the worker adds no
//! budget of its own, and a run the window's runner stops answers like any run it refused.
//!
//! **A script reaches what it reaches in process, and nothing else.** A run crosses as the request
//! the view state's event makes — the event, the fields and the document state, the window's view
//! — and comes back as the result whose edits the worker's view state applies. CLAUDE.md's
//! JavaScript exclusion bounds both, and neither wire carries anything else.
//!
//! **Each answer says whether the runner holds nothing** (ADR 5447), so that a relay whose
//! document's scripts have run and finished stops asking this window its polls until its next run.
//!
//! **A form's script asks its form back** (ADR 5501). The XFA form is the worker's view state's,
//! and the runner reaches it through `pdf_model::xfa::FormAnswers`; so the runner is handed an
//! [`AskedForm`], which puts each of the three questions to the worker over the link the run's call
//! came in on, inside that call. What the script reads and assigns is therefore what it reads and
//! assigns in process, and the runner's own bounds on the questions are applied here.

use std::collections::BTreeMap;
use std::sync::Arc;

use confined_transport::Host;
use pdf_model::view::{ScriptResult, ScriptRunner};
use pdf_model::xfa::{FormAnswers, FormError, Ran, Scalar, Step};
use viewer_core::{Command, Event, ScriptAsks, ScriptRunners, Scripting};

use crate::ConfinedError;
use crate::protocol::form_calls::{
    FormAnswer, FormQuestion, decode_form_answer, encode_form_question,
};
use crate::protocol::script_calls::{Answered, Call, decode_call, encode_answered};
use crate::protocol::{FRAME_FORM_ANSWER, FRAME_FORM_QUESTION};
use crate::relay::container_number;
use crate::script_level::ScriptLevel;

/// Most documents a window holds a runner for at once.
///
/// A runner is made at a document's first run and let go when the document closes (ADR 9571), and
/// one document is one runner; a worker whose
/// relays named more numbers than this is asking for processes rather than for a document's
/// scripts, and a run past it is refused by name rather than given another script worker.
pub(crate) const MAX_RUNNERS: usize = 64;

/// One document's runner on this side, and where its scripts' questions wait.
#[derive(Debug, Clone)]
struct Held {
    /// What runs the document's scripts.
    runner: Arc<dyn ScriptRunner>,
    /// Where a script's question waits on the person, where the runner keeps one.
    asks: Option<Arc<dyn ScriptAsks>>,
}

/// The runners this window made for the worker's documents, by the number the worker's relay
/// carries.
#[derive(Debug, Default)]
pub(crate) struct WindowRunners {
    /// What makes a runner, at the levels that run scripts; `None` at `off`.
    maker: Option<Arc<dyn ScriptRunners>>,
    /// Whether a run may be made now: at `ask` only once the person said yes (ADR 10554).
    level: ScriptLevel,
    /// Every runner made under [`Self::maker`], made at its relay's first run.
    held: BTreeMap<u64, Held>,
    /// How many calls the worker's relays have made of this window.
    calls: usize,
}

impl WindowRunners {
    /// Takes the level a command sends: the maker it holds becomes the one runners are made by,
    /// and every runner made under the level before is let go — the worker's viewer hands every
    /// open document a relay of a new number for the new level, as an in-process viewer hands it
    /// a new runner.
    ///
    /// Told of a command just before its answer is read, which is when its runs come.
    pub(crate) fn told(&mut self, command: &Command) {
        self.level.told(command);
        if let Command::Scripts(scripting) = command {
            self.maker = match scripting {
                Scripting::Off => None,
                Scripting::Ask(maker) | Scripting::Run(maker) => Some(Arc::clone(maker)),
            };
            self.held.clear();
        }
    }

    /// Hears what a command caused: a document that goes takes the person's yes along.
    pub(crate) fn heard(&mut self, events: &[Event]) {
        for event in events {
            self.level.heard(event);
        }
    }

    /// Whether a run may be made for `document` now.
    #[cfg(all(test, unix))]
    pub(crate) fn runs(&self, document: viewer_core::DocumentId) -> bool {
        self.level.runs(document)
    }

    /// How many calls the worker's relays have made of this window.
    pub(crate) fn calls(&self) -> usize {
        self.calls
    }

    /// Answers one call the worker made: the frame kind and the payload to write back.
    ///
    /// A call this window cannot read is answered with a refusal naming why, so that the relay
    /// waiting on it says so in the run's report rather than waiting for ever. A form's script is
    /// run against `form`, the worker's form asked across the link (ADR 5501).
    pub(crate) fn answer(&mut self, payload: &[u8], form: &mut dyn FormAnswers) -> (u8, Vec<u8>) {
        self.calls = self.calls.saturating_add(1);
        match decode_call(payload) {
            Ok((number, call)) => {
                let answered = self.answered(number, call, form);
                (
                    crate::protocol::FRAME_SCRIPT_ANSWER,
                    encode_answered(&answered, self.holds_nothing(number)),
                )
            }
            Err(unreadable) => (
                crate::protocol::FRAME_REFUSAL,
                format!("this window cannot read the script call: {unreadable}").into_bytes(),
            ),
        }
    }

    /// What the runner held for `number` answers `call` with. Only a run makes a runner: every
    /// other call on a number no run has named is answered as a runner that holds nothing.
    fn answered(&mut self, number: u64, call: Call, form: &mut dyn FormAnswers) -> Answered {
        let asks = |runners: &Self| runners.held.get(&number).and_then(|held| held.asks.clone());
        match call {
            Call::Run(request) => Answered::Ran(match self.runner_for(number) {
                Ok(held) => held.runner.run(&request.event()),
                Err(why) => refused(&why),
            }),
            Call::Waiting => Answered::Waiting(
                self.held
                    .get(&number)
                    .is_some_and(|held| held.runner.waiting()),
            ),
            Call::TakeResumed => Answered::Resumed(
                self.held
                    .get(&number)
                    .and_then(|held| held.runner.take_resumed()),
            ),
            Call::TakeQuestion => {
                Answered::Question(asks(self).and_then(|asks| asks.take_question()))
            }
            Call::Answer(answer) => {
                if let Some(asks) = asks(self) {
                    asks.answer(answer);
                }
                Answered::Taken
            }
            Call::Withdrawn => Answered::Withdrawn(asks(self).is_some_and(|asks| asks.withdrawn())),
            Call::FormRun(run) => Answered::FormRan(match self.runner_for(number) {
                Ok(held) => held.runner.run_form_script_asking(
                    form,
                    // not a repair: the worker's own container number, widened back; one past
                    // `usize` names no container, which the form says when asked.
                    usize::try_from(run.node).unwrap_or(usize::MAX),
                    run.language,
                    &run.script,
                    run.steps_left,
                ),
                Err(why) => Ran {
                    steps: 0,
                    outcome: Err(format!("not run: {why}")),
                },
            }),
            Call::FormRunsNote => Answered::FormRunsNote(
                self.held
                    .get(&number)
                    .and_then(|held| held.runner.form_runs_note()),
            ),
            Call::Release => {
                self.held.remove(&number);
                Answered::Released
            }
        }
    }

    /// Whether the runner for `number` holds nothing a poll would be answered with, as its desk
    /// says (ADR 5447). A number with no runner holds nothing, since every call on it is answered
    /// as a runner that holds nothing; a runner with no desk puts no question, so it holds nothing
    /// while no run waits.
    fn holds_nothing(&self, number: u64) -> bool {
        self.held.get(&number).is_none_or(|held| match &held.asks {
            Some(asks) => asks.holds_nothing(),
            None => !held.runner.waiting(),
        })
    }

    /// The runner for `number`, made by the level's maker at its first run. Asked at every run whether the
    /// level lets one be made: the worker's viewer asks the person too, and is not what is relied on.
    fn runner_for(&mut self, number: u64) -> Result<Held, String> {
        if let Some(why) = self.level.forbids_a_run() {
            return Err(why.to_owned());
        }
        if let Some(held) = self.held.get(&number) {
            return Ok(held.clone());
        }
        let Some(maker) = &self.maker else {
            return Err("this window's level for scripts is off".to_owned());
        };
        if self.held.len() >= MAX_RUNNERS {
            return Err(format!(
                "this window runs the scripts of at most {MAX_RUNNERS} documents at once"
            ));
        }
        let (runner, asks) = maker.runner_that_asks();
        let held = Held { runner, asks };
        self.held.insert(number, held.clone());
        Ok(held)
    }
}

/// The worker's form, asked over the link a form's run came in on (ADR 5501).
///
/// **A question that cannot be put is a link that has failed**: the first failure is kept, every
/// later question answers it at once, and [`Confined::receive`](crate::Confined) gives it as the
/// exchange's error once the run has answered, so that the window starts a worker again rather than
/// reading on from a link whose frames it no longer follows.
pub(crate) struct AskedForm<'a> {
    /// The link to the worker, which is waiting on its run's answer and answers questions meanwhile.
    host: &'a mut Host,
    /// The first question that could not be put, and why.
    lost: Option<ConfinedError>,
}

impl<'a> AskedForm<'a> {
    /// The worker's form, asked over `host`.
    pub(crate) fn over(host: &'a mut Host) -> Self {
        Self { host, lost: None }
    }

    /// Why a question could not be put, where one could not.
    pub(crate) fn lost(self) -> Option<ConfinedError> {
        self.lost
    }

    /// Puts `question` to the worker and reads its form's answer.
    fn ask(&mut self, question: &FormQuestion) -> Result<FormAnswer, String> {
        if let Some(lost) = &self.lost {
            return Err(format!("the form could not be asked: {lost}"));
        }
        let asked = self.put(question);
        asked.map_err(|error| {
            let sentence = format!("the form could not be asked: {error}");
            self.lost = Some(error);
            sentence
        })
    }

    /// One question out and its answer whole.
    fn put(&mut self, question: &FormQuestion) -> Result<FormAnswer, ConfinedError> {
        self.host
            .send(FRAME_FORM_QUESTION, &encode_form_question(question), None)?;
        let (kind, payload) = self.host.receive()?;
        if kind != FRAME_FORM_ANSWER {
            return Err(ConfinedError::UnrecognisedFrame);
        }
        Ok(decode_form_answer(question, &payload)?)
    }
}

impl FormAnswers for AskedForm<'_> {
    // The worker's form answers over the wire with the refusal it gave, the variant carried
    // (ADR 6806); the channel fails in this crate's words, which reach the runner as
    // `FormError::Unasked`.
    fn resolve(&mut self, here: usize, path: &[Step]) -> Result<Vec<usize>, FormError> {
        let question = FormQuestion::Resolve {
            here: container_number(here),
            path: path.to_vec(),
        };
        match self.ask(&question).map_err(FormError::Unasked)? {
            FormAnswer::Nodes(nodes) => nodes.map(|nodes| {
                nodes
                    .into_iter()
                    // not a repair: a number the worker's form issued, widened back; one past
                    // `usize` names no container, which the form says when asked of it.
                    .map(|node| usize::try_from(node).unwrap_or(usize::MAX))
                    .collect()
            }),
            other => Err(FormError::Unasked(other_answer(&other))),
        }
    }

    fn value(&mut self, node: usize) -> Result<Scalar, FormError> {
        match self
            .ask(&FormQuestion::Value(container_number(node)))
            .map_err(FormError::Unasked)?
        {
            FormAnswer::Value(value) => value,
            other => Err(FormError::Unasked(other_answer(&other))),
        }
    }

    fn set(&mut self, node: usize, value: Scalar) -> Result<(), FormError> {
        match self
            .ask(&FormQuestion::Set(container_number(node), value))
            .map_err(FormError::Unasked)?
        {
            FormAnswer::Set(set) => set,
            other => Err(FormError::Unasked(other_answer(&other))),
        }
    }
}

/// The sentence for an answer to another question, which `decode_form_answer` already refuses by
/// its tag.
fn other_answer(answer: &FormAnswer) -> String {
    format!("the form answered another question: {answer:?}")
}

/// A run this window did not hand a runner: the field as it was, and why.
fn refused(why: &str) -> ScriptResult {
    ScriptResult {
        rc: true,
        value: None,
        change: None,
        edits: Vec::new(),
        report: vec![format!("not run: {why}")],
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Arc;

    use pdf_model::view::{ScriptEvent, ScriptResult, ScriptRunner};
    use pdf_model::xfa::{FormAnswers, FormError, Scalar, Step};
    use viewer_core::{Command, DocumentId, ScriptRunners, Scripting};

    use super::{Answered, Call, WindowRunners};

    /// A maker whose runners run nothing and say they ran.
    #[derive(Debug)]
    pub(crate) struct Makes;

    impl ScriptRunners for Makes {
        fn runner(&self) -> Arc<dyn ScriptRunner> {
            Arc::new(Runs)
        }
    }

    /// [`Makes`]'s runner.
    #[derive(Debug)]
    struct Runs;

    impl ScriptRunner for Runs {
        fn run(&self, _: &ScriptEvent<'_>) -> ScriptResult {
            ScriptResult {
                rc: true,
                value: None,
                change: None,
                edits: Vec::new(),
                report: vec!["ran".to_owned()],
            }
        }
    }

    /// A form nobody asks.
    struct NoForm;

    impl FormAnswers for NoForm {
        fn resolve(&mut self, _: usize, _: &[Step]) -> Result<Vec<usize>, FormError> {
            Ok(Vec::new())
        }

        fn value(&mut self, _: usize) -> Result<Scalar, FormError> {
            Err(FormError::Unasked(String::new()))
        }

        fn set(&mut self, _: usize, _: Scalar) -> Result<(), FormError> {
            Ok(())
        }
    }

    /// Whether a form's script the worker sends now is handed a runner.
    fn runs(runners: &mut WindowRunners) -> bool {
        let run = crate::protocol::form_calls::FormRun {
            node: 0,
            language: pdf_model::xfa::FormLanguage::JavaScript,
            script: String::new(),
            steps_left: 1,
        };
        match runners.answered(1, Call::FormRun(Box::new(run)), &mut NoForm) {
            Answered::FormRan(ran) => match ran.outcome {
                Err(why) => !why.starts_with("not run: this window"),
                Ok(_) => true,
            },
            other => panic!("a run is answered as one: {other:?}"),
        }
    }

    /// Finding 3404-C03. At `ask` a worker's run is refused before the person has said yes and after they
    /// have said no, whatever number it names, and a runner made in between is not a way round.
    #[test]
    fn at_ask_nothing_runs_before_a_yes_or_after_a_no() {
        let answer = |proceed| Command::AnswerScripts {
            document: DocumentId(1),
            proceed,
        };
        let mut runners = WindowRunners::default();
        assert!(!runs(&mut runners), "off");
        runners.told(&Command::Scripts(Scripting::Ask(Arc::new(Makes))));
        assert!(
            !runs(&mut runners) && runners.held.is_empty(),
            "nobody said yes"
        );
        runners.told(&answer(true));
        assert!(runs(&mut runners));
        runners.told(&answer(false));
        assert!(!runs(&mut runners), "a no");
        runners.told(&Command::Scripts(Scripting::Run(Arc::new(Makes))));
        assert!(runs(&mut runners), "on");
    }
}
