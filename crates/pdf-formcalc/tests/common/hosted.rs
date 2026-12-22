//! The host of a `FormCalc` script over `pdf-model`'s form: the adapter ADR 2482 puts in the
//! program that runs scripts, not in either crate, because `pdf-model` does not depend on this
//! one and this one depends on nothing. The test of a hybrid form and the census example both
//! include this file, so that what the census counts is what the test proves.

use pdf_formcalc::parse::Separator;
use pdf_formcalc::{Budget, Host, HostError, Occurrence, Segment, Stop, Value, run, run_counted};
use pdf_model::xfa::{
    Calculation, Form, FormError, FormLanguage, Occurrence as Wanted, Ran, Runner, Scalar, Step,
};

/// A form and the container whose script runs.
struct Hosted<'f, 'a> {
    form: &'f mut Form<'a>,
    here: usize,
}

impl Host for Hosted<'_, '_> {
    type Node = usize;

    fn resolve(&self, path: &[Segment]) -> Result<Vec<usize>, HostError> {
        let mut steps = Vec::with_capacity(path.len());
        for segment in path {
            match segment.separator {
                Separator::First | Separator::Dot => {}
                Separator::DotDot => {
                    return Err(HostError::Unsupported(
                        "the descendant separator `..` (page 104)".to_owned(),
                    ));
                }
                Separator::DotHash => {
                    return Err(HostError::Unsupported(
                        "the class separator `.#` (page 96)".to_owned(),
                    ));
                }
            }
            steps.push(Step {
                name: segment.name.clone(),
                occurrence: match segment.occurrence {
                    Occurrence::Same => Wanted::Same,
                    Occurrence::Every => Wanted::Every,
                    Occurrence::At(n) => Wanted::At(n),
                    Occurrence::Relative(n) => Wanted::Relative(n),
                },
            });
        }
        // A form's typed refusal ends here, where the language takes it (ADR 6565), as the kind
        // of host error it is (ADR 8153).
        self.form
            .resolve(self.here, &steps)
            .map_err(|error| host_error(&error))
    }

    fn value(&self, node: &usize) -> Value {
        match self.form.value(*node) {
            Scalar::Null => Value::Null,
            Scalar::Number(n) => Value::Number(n),
            Scalar::Text(text) => Value::String(text),
        }
    }

    fn assign(&mut self, node: &usize, value: Value) -> Result<(), HostError> {
        self.form
            .set(*node, scalar(value))
            .map_err(|error| host_error(&error))
    }
}

/// A form's refusal as the kind of host error it is, as the script worker's host classifies it:
/// a DOM or a property the form does not follow is unsupported, the activation's text a ceiling,
/// and the rest the form's refusal.
fn host_error(error: &FormError) -> HostError {
    let sentence = error.to_string();
    match error {
        FormError::QualifiedReference { .. } | FormError::Parent => {
            HostError::Unsupported(sentence)
        }
        FormError::OutOfText | FormError::OutOfNames => HostError::Exceeded(sentence),
        FormError::EventObject
        | FormError::EventValue { .. }
        | FormError::Event(_)
        | FormError::NoSuchContainer
        | FormError::RelativeIndex
        | FormError::HoldsNoValue { .. }
        | FormError::Unasked(_) => HostError::Refused(sentence),
    }
}

fn scalar(value: Value) -> Scalar {
    match value {
        Value::Null => Scalar::Null,
        Value::Number(n) => Scalar::Number(n),
        Value::String(text) => Scalar::Text(text),
    }
}

/// Runs one `FormCalc` calculation against the form and, where its container takes a value, makes
/// the script's value the container's (XFA 3.3 page 379).
///
/// # Errors
///
/// The script's [`Stop`].
pub(crate) fn calculate(form: &mut Form<'_>, calculation: &Calculation) -> Result<Value, Stop> {
    let mut host = Hosted {
        form,
        here: calculation.node,
    };
    let value = run(&calculation.script, &mut host, Budget::CALCULATION)?;
    if calculation.sets_value {
        host.form
            .set(calculation.node, scalar(value.clone()))
            .map_err(|error| Stop::Exception(error.to_string()))?;
    }
    Ok(value)
}

/// Runs a form's scripts for an activation (ADR 2506): each under the budget of one calculation,
/// or what the activation has left of its steps if that is less.
pub(crate) struct FormCalcRunner;

impl Runner for FormCalcRunner {
    fn run(
        &mut self,
        form: &mut Form<'_>,
        node: usize,
        language: FormLanguage,
        script: &str,
        steps_left: u64,
    ) -> Ran {
        if language != FormLanguage::FormCalc {
            return Ran {
                steps: 0,
                outcome: Err(format!(
                    "its script is {}, which this runner does not run",
                    language.name()
                )),
            };
        }
        let mut host = Hosted { form, here: node };
        let budget = Budget {
            steps: Budget::CALCULATION.steps.min(steps_left),
            ..Budget::CALCULATION
        };
        let (outcome, steps) = run_counted(script, &mut host, budget);
        Ran {
            steps,
            outcome: outcome
                .map(|value| match value {
                    Value::Null => Scalar::Null,
                    Value::Number(n) => Scalar::Number(n),
                    Value::String(text) => Scalar::Text(text),
                })
                .map_err(|stop| stop.to_string()),
        }
    }
}
