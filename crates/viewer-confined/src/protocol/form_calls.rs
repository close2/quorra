//! A form's script run by the window's runner while its form stays in the worker: the run itself,
//! and the three questions the run asks of the form (ADRs 2545, 5501).
//!
//! An XFA form's script reaches its form through `pdf_model::xfa::FormAnswers` — which containers
//! a path names, what a container holds, an assignment — and nothing else. The form is the worker's
//! view state's, built from the document's bytes, and the runner is the window's, which starts the
//! script worker; so the run crosses as a [`FormRun`] call on the window's runner, and while it runs
//! each of its questions crosses back to the worker as a
//! [`FRAME_FORM_QUESTION`](super::FRAME_FORM_QUESTION), answered from the form as
//! [`FRAME_FORM_ANSWER`](super::FRAME_FORM_ANSWER). **The questions are the form's own three, as
//! `Form` answers them in process**, so the runner's bounds — its count of questions, the size of
//! a value it tells, its deadline — are the in-process runner's and are applied on the window's side.

use pdf_model::xfa::{FormError, FormLanguage, Occurrence, Ran, Scalar, Step};

use super::wire::Element;
use super::{ProtocolError, Reader, Writer};

mod refusal;

/// Which of the form's questions a frame asks, as its tag byte, and which an answer answers.
mod tag {
    /// `FormAnswers::resolve`.
    pub(super) const RESOLVE: u8 = 0;
    /// `FormAnswers::value`.
    pub(super) const VALUE: u8 = 1;
    /// `FormAnswers::set`.
    pub(super) const SET: u8 = 2;
}

/// One script of the form to run: the arguments of `ScriptRunner::run_form_script_asking` but the
/// form, which stays where it is and is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FormRun {
    /// The container the script belongs to.
    pub(crate) node: u64,
    /// The language it is written in.
    pub(crate) language: FormLanguage,
    /// The steps the activation has left to hand it.
    pub(crate) steps_left: u64,
    /// The script's text.
    pub(crate) script: String,
}

/// One question a form's script asks of its form.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum FormQuestion {
    /// The containers `path` names from the container `here`.
    Resolve {
        /// The container the path starts from.
        here: u64,
        /// The path.
        path: Vec<Step>,
    },
    /// The value a container holds.
    Value(u64),
    /// An assignment to a container.
    Set(u64, Scalar),
}

impl FormQuestion {
    /// The tag this question crosses with, which its answer crosses with too.
    fn tag(&self) -> u8 {
        match self {
            Self::Resolve { .. } => tag::RESOLVE,
            Self::Value(_) => tag::VALUE,
            Self::Set(..) => tag::SET,
        }
    }
}

/// The form's answer to one question.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum FormAnswer {
    /// The containers a path names, or the form's refusal.
    Nodes(Result<Vec<u64>, FormError>),
    /// The value a container holds, or the form's refusal.
    Value(Result<Scalar, FormError>),
    /// Whether an assignment was made.
    Set(Result<(), FormError>),
}

impl FormAnswer {
    /// The tag of the question this answers.
    fn tag(&self) -> u8 {
        match self {
            Self::Nodes(_) => tag::RESOLVE,
            Self::Value(_) => tag::VALUE,
            Self::Set(_) => tag::SET,
        }
    }
}

/// A run's arguments.
pub(super) fn write_form_run(writer: &mut Writer, run: &FormRun) {
    writer
        .u64(run.node)
        .u8(language_byte(run.language))
        .u64(run.steps_left)
        .str(&run.script);
}

/// Reads what [`write_form_run`] wrote.
pub(super) fn read_form_run(reader: &mut Reader<'_>) -> Result<FormRun, ProtocolError> {
    Ok(FormRun {
        node: reader.u64("a form script's container")?,
        language: match reader.u8("a form script's language")? {
            0 => FormLanguage::FormCalc,
            1 => FormLanguage::JavaScript,
            value => {
                return Err(ProtocolError::Unrecognised {
                    what: "a form script's language",
                    value: u32::from(value),
                });
            }
        },
        steps_left: reader.u64("the steps a form script has left")?,
        script: reader.string("a form script")?,
    })
}

/// What a run did: its steps and the value it computed or why it computed none.
pub(super) fn write_ran(writer: &mut Writer, ran: &Ran) {
    writer.u64(ran.steps);
    write_result(writer, ran.outcome.as_ref(), write_scalar);
}

/// Reads what [`write_ran`] wrote.
pub(super) fn read_ran(reader: &mut Reader<'_>) -> Result<Ran, ProtocolError> {
    Ok(Ran {
        steps: reader.u64("the steps a form script took")?,
        outcome: read_result(reader, read_scalar)?,
    })
}

/// A question, as the window asks it of the worker.
pub(crate) fn encode_form_question(question: &FormQuestion) -> Vec<u8> {
    let mut writer = Writer::new();
    writer.u8(question.tag());
    match question {
        FormQuestion::Resolve { here, path } => {
            writer.u64(*here).usize(path.len());
            for step in path {
                writer.str(&step.name);
                match step.occurrence {
                    Occurrence::Same => writer.u8(0),
                    Occurrence::Every => writer.u8(1),
                    Occurrence::At(index) => writer.u8(2).i64(index),
                    Occurrence::Relative(by) => writer.u8(3).i64(by),
                };
            }
        }
        FormQuestion::Value(node) => {
            writer.u64(*node);
        }
        FormQuestion::Set(node, value) => {
            writer.u64(*node);
            write_scalar(&mut writer, value);
        }
    }
    writer.finish()
}

/// Reads a question the window asked, a path held to the bounds `Step::path` holds a written one
/// to.
pub(crate) fn decode_form_question(bytes: &[u8]) -> Result<FormQuestion, ProtocolError> {
    let mut reader = Reader::new(bytes);
    let question = match reader.u8("a question about the form")? {
        tag::RESOLVE => {
            let here = reader.u64("the container a path starts from")?;
            let steps = reader.usize("a path's steps")?;
            if steps > Step::MAX_STEPS {
                return Err(ProtocolError::Unrecognised {
                    what: "a path's count of steps",
                    value: u32::try_from(steps).unwrap_or(u32::MAX),
                });
            }
            let path =
                reader.collected("a path's steps", steps, Element::of::<Step>(), |reader| {
                    let name = reader.string("a step's name")?;
                    let occurrence = match reader.u8("a step's occurrence")? {
                        0 => Occurrence::Same,
                        1 => Occurrence::Every,
                        2 => Occurrence::At(reader.i64("a step's index")?),
                        3 => Occurrence::Relative(reader.i64("a step's offset")?),
                        value => {
                            return Err(ProtocolError::Unrecognised {
                                what: "a step's occurrence",
                                value: u32::from(value),
                            });
                        }
                    };
                    Ok(Step { name, occurrence })
                })?;
            FormQuestion::Resolve { here, path }
        }
        tag::VALUE => FormQuestion::Value(reader.u64("a container")?),
        tag::SET => FormQuestion::Set(reader.u64("a container")?, read_scalar(&mut reader)?),
        value => {
            return Err(ProtocolError::Unrecognised {
                what: "a question about the form",
                value: u32::from(value),
            });
        }
    };
    reader.end("a question about the form")?;
    Ok(question)
}

/// An answer, as the worker gives it from its form.
pub(crate) fn encode_form_answer(answer: &FormAnswer) -> Vec<u8> {
    let mut writer = Writer::new();
    writer.u8(answer.tag());
    match answer {
        FormAnswer::Nodes(nodes) => write_refused(&mut writer, nodes.as_ref(), |writer, nodes| {
            writer.usize(nodes.len());
            for node in nodes {
                writer.u64(*node);
            }
        }),
        FormAnswer::Value(value) => write_refused(&mut writer, value.as_ref(), write_scalar),
        FormAnswer::Set(set) => write_refused(&mut writer, set.as_ref(), |_, ()| {}),
    }
    writer.finish()
}

/// Reads the worker's answer to `question`, refusing one that answers another.
///
/// **The worker is the untrusted side of this read**: a list's count is read against the bytes
/// that remain before anything is allocated from it.
pub(crate) fn decode_form_answer(
    question: &FormQuestion,
    bytes: &[u8],
) -> Result<FormAnswer, ProtocolError> {
    let mut reader = Reader::new(bytes);
    let tag = reader.u8("an answer about the form")?;
    if tag != question.tag() {
        return Err(ProtocolError::Unrecognised {
            what: "the question a form's answer answers",
            value: u32::from(tag),
        });
    }
    let answer = match question {
        FormQuestion::Resolve { .. } => FormAnswer::Nodes(read_refused(&mut reader, |reader| {
            let what = "the containers a path names";
            // Eight bytes a number: a count past what remains is a frame that lies about itself.
            reader.table(what, Element::of::<u64>().at_least(8), |reader| {
                reader.u64("a container a path names")
            })
        })?),
        FormQuestion::Value(_) => FormAnswer::Value(read_refused(&mut reader, read_scalar)?),
        FormQuestion::Set(..) => FormAnswer::Set(read_refused(&mut reader, |_| Ok(()))?),
    };
    reader.end("an answer about the form")?;
    Ok(answer)
}

/// A form's language as one byte.
fn language_byte(language: FormLanguage) -> u8 {
    match language {
        FormLanguage::FormCalc => 0,
        FormLanguage::JavaScript => 1,
    }
}

/// A value a script reads or assigns.
fn write_scalar(writer: &mut Writer, value: &Scalar) {
    match value {
        Scalar::Null => {
            writer.u8(0);
        }
        Scalar::Number(number) => {
            writer.u8(1).f64(*number);
        }
        Scalar::Text(text) => {
            writer.u8(2).str(text);
        }
    }
}

/// Reads what [`write_scalar`] wrote.
fn read_scalar(reader: &mut Reader<'_>) -> Result<Scalar, ProtocolError> {
    Ok(match reader.u8("a form's value")? {
        0 => Scalar::Null,
        1 => Scalar::Number(reader.f64("a form's number")?),
        2 => Scalar::Text(reader.string("a form's text")?),
        value => {
            return Err(ProtocolError::Unrecognised {
                what: "a form's value",
                value: u32::from(value),
            });
        }
    })
}

/// A result whose success `write_ok` writes and whose failure is a sentence.
fn write_result<T: ?Sized>(
    writer: &mut Writer,
    result: Result<&T, &String>,
    write_ok: impl FnOnce(&mut Writer, &T),
) {
    match result {
        Ok(value) => {
            writer.bool(true);
            write_ok(writer, value);
        }
        Err(sentence) => {
            writer.bool(false).str(sentence);
        }
    }
}

/// Reads what [`write_result`] wrote.
fn read_result<T>(
    reader: &mut Reader<'_>,
    read_ok: impl FnOnce(&mut Reader<'_>) -> Result<T, ProtocolError>,
) -> Result<Result<T, String>, ProtocolError> {
    if reader.bool("whether the form answered")? {
        Ok(Ok(read_ok(reader)?))
    } else {
        Ok(Err(reader.string("why the form did not answer")?))
    }
}

/// A result whose success `write_ok` writes and whose failure is the form's refusal, as the
/// variant it is (ADR 6806).
fn write_refused<T: ?Sized>(
    writer: &mut Writer,
    result: Result<&T, &FormError>,
    write_ok: impl FnOnce(&mut Writer, &T),
) {
    match result {
        Ok(value) => {
            writer.bool(true);
            write_ok(writer, value);
        }
        Err(refusal) => {
            writer.bool(false);
            refusal::write_form_error(writer, refusal);
        }
    }
}

/// Reads what [`write_refused`] wrote.
fn read_refused<T>(
    reader: &mut Reader<'_>,
    read_ok: impl FnOnce(&mut Reader<'_>) -> Result<T, ProtocolError>,
) -> Result<Result<T, FormError>, ProtocolError> {
    if reader.bool("whether the form answered")? {
        Ok(Ok(read_ok(reader)?))
    } else {
        Ok(Err(refusal::read_form_error(reader)?))
    }
}
