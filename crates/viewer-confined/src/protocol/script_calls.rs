//! A call on the window's script runner for one of the worker's documents, and the window's answer
//! (ADRs 5382, 5397).
//!
//! The worker's viewer holds, for each document that runs scripts, a runner that relays: a
//! [`FRAME_SCRIPT`](super::FRAME_SCRIPT) names that runner by its number, then which of
//! `pdf_model::view::ScriptRunner`'s and `viewer_core::ScriptAsks`' calls it is, then the call's
//! arguments. **A run's event crosses as `pdf_script`'s `Request` and its result as `pdf_script`'s
//! outcome** — the bytes the script worker itself is sent and answers with — so a script's event and
//! its result have one encoding wherever they cross, and nothing reaches the window's runner that
//! would not have reached the script worker from an in-process window.
//!
//! **Every answer ends with whether the runner holds nothing** (ADR 5447): no script waiting on a
//! person, no question, no finished run untaken, no withdrawal unsaid. Only a run changes that, so
//! a relay told it answers its document's polls itself until its next run.

use pdf_model::view::{Resumed, ScriptResult};
use pdf_model::xfa::Ran;
use pdf_script::wire::WireError;
use pdf_script::{Outcome, Request};

use super::form_calls::{FormRun, read_form_run, read_ran, write_form_run, write_ran};
use super::script_dialogues::{
    read_script_answer, read_script_question, write_script_answer, write_script_question,
};
use super::{ProtocolError, Reader, Writer};

/// Which call a frame makes, as its tag byte, and which an answer answers.
mod tag {
    /// `ScriptRunner::run`.
    pub(super) const RUN: u8 = 0;
    /// `ScriptRunner::waiting`.
    pub(super) const WAITING: u8 = 1;
    /// `ScriptRunner::take_resumed`.
    pub(super) const TAKE_RESUMED: u8 = 2;
    /// `ScriptAsks::take_question`.
    pub(super) const TAKE_QUESTION: u8 = 3;
    /// `ScriptAsks::answer`.
    pub(super) const ANSWER: u8 = 4;
    /// `ScriptAsks::withdrawn`.
    pub(super) const WITHDRAWN: u8 = 5;
    /// `ScriptRunner::run_form_script_asking`.
    pub(super) const FORM_RUN: u8 = 6;
    /// `ScriptRunner::form_runs_note`.
    pub(super) const FORM_RUNS_NOTE: u8 = 7;
    /// The document closed.
    pub(super) const RELEASE: u8 = 8;
}

/// One call on the window's runner for one document.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Call {
    /// Run one event's script: the request `pdf_script::Request::of` builds from it, boxed because
    /// it is the one call that carries more than a tag.
    Run(Box<Request>),
    /// Whether the run last answered left its script waiting on a person.
    Waiting,
    /// The next run that waited on a person and has since finished.
    TakeResumed,
    /// The question a script is waiting on, handed over once.
    TakeQuestion,
    /// The person's answer to the question last taken.
    Answer(viewer_core::ScriptAnswer),
    /// Whether the question last taken has been withdrawn since this was last asked.
    Withdrawn,
    /// Run one script of the document's XFA form, whose questions about the form the window asks
    /// back while it runs (ADR 5501).
    FormRun(Box<FormRun>),
    /// What the runner says once about an activation in which a form's script ran.
    FormRunsNote,
    /// The document has closed, and nothing will be asked of its runner again (ADR 9571).
    Release,
}

impl Call {
    /// The tag this call crosses with, which its answer crosses with too.
    fn tag(&self) -> u8 {
        match self {
            Self::Run(_) => tag::RUN,
            Self::Waiting => tag::WAITING,
            Self::TakeResumed => tag::TAKE_RESUMED,
            Self::TakeQuestion => tag::TAKE_QUESTION,
            Self::Answer(_) => tag::ANSWER,
            Self::Withdrawn => tag::WITHDRAWN,
            Self::FormRun(_) => tag::FORM_RUN,
            Self::FormRunsNote => tag::FORM_RUNS_NOTE,
            Self::Release => tag::RELEASE,
        }
    }
}

/// What the window's runner answered one call with.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Answered {
    /// What a run did.
    Ran(ScriptResult),
    /// Whether the run last answered is waiting on a person.
    Waiting(bool),
    /// A finished run that waited, or none.
    Resumed(Option<Resumed>),
    /// The question a script waits on, or none.
    Question(Option<viewer_core::ScriptQuestion>),
    /// The answer was taken.
    Taken,
    /// Whether the question last taken was withdrawn.
    Withdrawn(bool),
    /// What a form's script did.
    FormRan(Ran),
    /// The runner's note about a form's scripts having run, or none.
    FormRunsNote(Option<String>),
    /// The runner is let go, or there was none.
    Released,
}

impl Answered {
    /// The tag of the call this answers.
    fn tag(&self) -> u8 {
        match self {
            Self::Ran(_) => tag::RUN,
            Self::Waiting(_) => tag::WAITING,
            Self::Resumed(_) => tag::TAKE_RESUMED,
            Self::Question(_) => tag::TAKE_QUESTION,
            Self::Taken => tag::ANSWER,
            Self::Withdrawn(_) => tag::WITHDRAWN,
            Self::FormRan(_) => tag::FORM_RUN,
            Self::FormRunsNote(_) => tag::FORM_RUNS_NOTE,
            Self::Released => tag::RELEASE,
        }
    }
}

/// A call, addressed to the runner the worker numbered `runner`.
pub(crate) fn encode_call(runner: u64, call: &Call) -> Vec<u8> {
    let mut writer = Writer::new();
    writer.u64(runner).u8(call.tag());
    match call {
        Call::Run(request) => {
            writer.bytes(&pdf_script::wire::encode_request(request));
        }
        Call::Answer(answer) => write_script_answer(&mut writer, answer),
        Call::FormRun(run) => write_form_run(&mut writer, run),
        Call::Waiting
        | Call::TakeResumed
        | Call::TakeQuestion
        | Call::Withdrawn
        | Call::FormRunsNote
        | Call::Release => {}
    }
    writer.finish()
}

/// Reads a call and the number of the runner it is addressed to.
///
/// **The worker is the untrusted side of this read**: a request's lengths are read against the
/// bytes that remain, by `pdf_script`'s own decoder, before anything is allocated from them.
pub(crate) fn decode_call(bytes: &[u8]) -> Result<(u64, Call), ProtocolError> {
    let mut reader = Reader::new(bytes);
    let runner = reader.u64("a script runner's number")?;
    let call = match reader.u8("a script call")? {
        tag::RUN => Call::Run(Box::new(
            pdf_script::wire::decode_request(reader.bytes("a script's request")?)
                .map_err(|wire| script("a script's request", &wire))?,
        )),
        tag::WAITING => Call::Waiting,
        tag::TAKE_RESUMED => Call::TakeResumed,
        tag::TAKE_QUESTION => Call::TakeQuestion,
        tag::ANSWER => Call::Answer(read_script_answer(&mut reader)?),
        tag::WITHDRAWN => Call::Withdrawn,
        tag::FORM_RUN => Call::FormRun(Box::new(read_form_run(&mut reader)?)),
        tag::FORM_RUNS_NOTE => Call::FormRunsNote,
        tag::RELEASE => Call::Release,
        value => {
            return Err(ProtocolError::Unrecognised {
                what: "a script call",
                value: u32::from(value),
            });
        }
    };
    reader.end("a script call")?;
    Ok((runner, call))
}

/// An answer, tagged with the call it answers, and whether the runner that answered it holds
/// nothing now (ADR 5447).
pub(crate) fn encode_answered(answered: &Answered, holds_nothing: bool) -> Vec<u8> {
    let mut writer = Writer::new();
    writer.u8(answered.tag());
    match answered {
        Answered::Ran(result) => {
            writer.bytes(&pdf_script::wire::encode_outcome(&Outcome::finished_as(
                result,
            )));
        }
        Answered::Waiting(waiting) => {
            writer.bool(*waiting);
        }
        Answered::Resumed(resumed) => {
            writer.option_bytes(
                resumed
                    .as_ref()
                    .map(pdf_script::wire::encode_resumed)
                    .as_deref(),
            );
        }
        Answered::Question(question) => {
            writer.bool(question.is_some());
            if let Some(question) = question {
                write_script_question(&mut writer, question);
            }
        }
        Answered::Taken | Answered::Released => {}
        Answered::Withdrawn(withdrawn) => {
            writer.bool(*withdrawn);
        }
        Answered::FormRan(ran) => write_ran(&mut writer, ran),
        Answered::FormRunsNote(note) => {
            writer.option_str(note.as_deref());
        }
    }
    writer.bool(holds_nothing);
    writer.finish()
}

/// Reads the window's answer to `call`, refusing one that answers another call, and whether the
/// runner that answered holds nothing now (ADR 5447).
pub(crate) fn decode_answered(
    call: &Call,
    bytes: &[u8],
) -> Result<(Answered, bool), ProtocolError> {
    let mut reader = Reader::new(bytes);
    let tag = reader.u8("a script call's answer")?;
    if tag != call.tag() {
        return Err(ProtocolError::Unrecognised {
            what: "the call a script answer answers",
            value: u32::from(tag),
        });
    }
    let answered = match call {
        Call::Run(_) => Answered::Ran(
            pdf_script::wire::decode_outcome(reader.bytes("a script's outcome")?)
                .map_err(|wire| script("a script's outcome", &wire))?
                .result(),
        ),
        Call::Waiting => Answered::Waiting(reader.bool("whether a script waits")?),
        Call::TakeResumed => Answered::Resumed(
            reader
                .option_bytes("a finished run that waited")?
                .map(|bytes| {
                    pdf_script::wire::decode_resumed(&bytes)
                        .map_err(|wire| script("a finished run that waited", &wire))
                })
                .transpose()?,
        ),
        Call::TakeQuestion => Answered::Question(if reader.bool("whether a script asks")? {
            Some(read_script_question(&mut reader)?)
        } else {
            None
        }),
        Call::Answer(_) => Answered::Taken,
        Call::Withdrawn => Answered::Withdrawn(reader.bool("whether a question was withdrawn")?),
        Call::FormRun(_) => Answered::FormRan(read_ran(&mut reader)?),
        Call::FormRunsNote => {
            Answered::FormRunsNote(reader.option_string("a note about a form's scripts")?)
        }
        Call::Release => Answered::Released,
    };
    let holds_nothing = reader.bool("whether the window's runner holds nothing")?;
    reader.end("a script call's answer")?;
    Ok((answered, holds_nothing))
}

/// `pdf_script`'s refusal of its own bytes, as this wire's.
fn script(what: &'static str, wire: &WireError) -> ProtocolError {
    ProtocolError::Script {
        what,
        why: wire.to_string(),
    }
}
