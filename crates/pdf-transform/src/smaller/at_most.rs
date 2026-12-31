//! `optimize --at-most 10MB` — a file no larger than was asked, with the least loss that reaches it
//! (ADR 11056 point 5, ADR 11143).
//!
//! What a rewrite saves is not known before it is made, so it is made, in memory: first without
//! loss; then with fewer digits in the numbers of its paths ([`super::shorten`]), which nobody sees;
//! then with that and each of [`STEPS`] in turn; and the first that fits is written. What bounds it:
//! two rewrites and one for each step, the pages read once for their paths and once for where the
//! pictures stand, and no more kept of a rewrite than what was asked for, since past that it does not
//! fit.
//!
//! **Only digits and pictures are lost here.** Heavy pages are drawn where the caller asked for that
//! by its own word, and then in every rewrite; this never chooses it.

use std::io::Write;
use std::sync::{Arc, Mutex, PoisonError};

use pdf_syntax::Document;

use super::dots::{PicturePlan, STEPS};
use super::{Losses, PictureLoss, size};
use crate::json::Value;
use crate::optimize::{self, SmallerPlan};
use crate::{Budget, Origin, Protect, Refusal, Report, Sinks};

/// One rewrite that was made to see whether it fits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tried {
    /// Whether the numbers of paths lost digits (`--paths shorten`).
    pub paths: bool,
    /// What the pictures lost, as `--images` takes it; `None` where they lost nothing.
    pub setting: Option<String>,
    /// How many bytes it came to.
    pub bytes: u64,
}

impl Tried {
    /// What a person reads of it.
    #[must_use]
    pub fn sentence(&self) -> String {
        let bytes = size(usize::try_from(self.bytes).unwrap_or(usize::MAX));
        match (self.paths, &self.setting) {
            (false, None) => format!("nothing lost: {bytes}"),
            (true, None) => format!("--paths shorten: {bytes}"),
            (false, Some(setting)) => format!("--images {setting}: {bytes}"),
            (true, Some(setting)) => format!("--paths shorten --images {setting}: {bytes}"),
        }
    }

    /// The same for the JSON report.
    pub(crate) fn to_json(&self) -> Value {
        Value::Object(vec![
            ("paths".to_owned(), Value::Bool(self.paths)),
            (
                "images".to_owned(),
                Value::optional(self.setting.as_deref()),
            ),
            ("bytes".to_owned(), Value::bytes(self.bytes)),
        ])
    }
}

/// What is said where no rewrite fits: how near one comes, and what is left to do.
pub(crate) fn none_fits(most: u64, tried: &[Tried]) -> String {
    let bytes = |bytes: u64| size(usize::try_from(bytes).unwrap_or(usize::MAX));
    let nearest = tried
        .iter()
        .min_by_key(|one| one.bytes)
        .map_or_else(String::new, |nearest| {
            format!("; the nearest is with {}", nearest.sentence())
        });
    format!(
        "none of the {} ways tried makes the file at most {}{nearest}. Nothing was written. Split it \
         into parts, or see with --what what takes the room",
        tried.len(),
        bytes(most)
    )
}

/// Rewrites a document with what a person allows to be lost.
///
/// # Errors
///
/// [`optimize::run`]'s, and [`Refusal::NoneFits`] where a size was asked for and no rewrite is as
/// small.
pub(crate) fn run<'a>(
    plan: &SmallerPlan,
    documents: &'a [Document],
    sinks: &dyn Sinks,
    protect: Option<&Protect>,
    budget: &'a Budget,
    report: &mut Report,
) -> Result<(), Refusal> {
    let stated = match plan.pictures {
        PictureLoss::Nothing => None,
        PictureLoss::Stated(stated) => Some(stated),
        PictureLoss::ToFit(most) => {
            return fit(plan, most, documents, sinks, protect, budget, report);
        }
    };
    let losses = Losses::new(plan.draw_heavy, stated, plan.shorten_paths, budget);
    optimize::run(
        &plan.rewrite,
        Some(&losses),
        documents,
        sinks,
        protect,
        report,
    )
}

/// One way to rewrite, the least loss first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Without loss.
    Nothing,
    /// With shorter numbers in the paths.
    Paths,
    /// With this lost of the pictures besides.
    Pictures(PicturePlan),
}

/// The rewrite with the least loss that is at most `most` bytes.
fn fit<'a>(
    plan: &SmallerPlan,
    most: u64,
    documents: &'a [Document],
    sinks: &dyn Sinks,
    protect: Option<&Protect>,
    budget: &'a Budget,
    report: &mut Report,
) -> Result<(), Refusal> {
    let mut losses = Losses::new(plan.draw_heavy, None, plan.shorten_paths, budget);
    let mut tried: Vec<Tried> = Vec::new();
    let steps = [Step::Nothing, Step::Paths]
        .into_iter()
        .chain(STEPS.map(Step::Pictures));
    // Whether shorter numbers save anything, once that was tried.
    let mut paths = plan.shorten_paths;
    for step in steps {
        let pictures = match step {
            Step::Nothing => None,
            // Asked for by its own word, it was in the first try.
            Step::Paths if plan.shorten_paths => continue,
            Step::Paths => {
                paths = true;
                None
            }
            Step::Pictures(step) => {
                if let Some(document) = documents.first()
                    && losses.album(document, plan.rewrite.streams).is_empty()
                {
                    break;
                }
                Some(step)
            }
        };
        losses.paths = paths;
        losses.pictures = pictures;
        let held = Held::up_to(most);
        let mut attempt = report.clone();
        optimize::run(
            &plan.rewrite,
            Some(&losses),
            documents,
            &held,
            protect,
            &mut attempt,
        )?;
        let (name, bytes, written) = held.into_parts();
        if step == Step::Paths && losses.saves_no_digits() {
            // The same file again: no way of its own, and no loss to say of a later one.
            paths = false;
            continue;
        }
        tried.push(Tried {
            paths,
            setting: pictures.map(|step| step.setting()),
            bytes: written,
        });
        if written > most {
            continue;
        }
        for output in &mut attempt.outputs {
            if let Origin::Optimized { tried: of, .. } = &mut output.origin {
                of.clone_from(&tried);
            }
        }
        let refused = |error| Refusal::Sink {
            name: name.clone(),
            error,
        };
        let mut writer = sinks.open(&name).map_err(refused)?;
        writer
            .write_all(&bytes)
            .and_then(|()| writer.flush())
            .map_err(refused)?;
        *report = attempt;
        return Ok(());
    }
    Err(Refusal::NoneFits { most, tried })
}

/// A sink that keeps what one rewrite writes in memory while it may still fit, and counts it all.
struct Held {
    /// The most that is kept.
    most: u64,
    /// What came.
    state: Arc<Mutex<State>>,
}

/// What a [`Held`] was given.
#[derive(Default)]
struct State {
    /// The output's name.
    name: String,
    /// Its bytes, none once there are more than are kept.
    bytes: Vec<u8>,
    /// How many there were.
    written: u64,
}

impl Held {
    /// Nothing yet.
    fn up_to(most: u64) -> Self {
        Self {
            most,
            state: Arc::default(),
        }
    }

    /// The name, the bytes and how many were written.
    fn into_parts(self) -> (String, Vec<u8>, u64) {
        let state = std::mem::take(&mut *self.state.lock().unwrap_or_else(PoisonError::into_inner));
        (state.name, state.bytes, state.written)
    }
}

impl Sinks for Held {
    fn open(&self, name: &str) -> std::io::Result<Box<dyn Write + Send + '_>> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        *state = State {
            name: name.to_owned(),
            ..State::default()
        };
        Ok(Box::new(Inlet {
            most: self.most,
            state: Arc::clone(&self.state),
        }))
    }
}

/// The writer a [`Held`] gives.
struct Inlet {
    /// The most that is kept.
    most: u64,
    /// Where it goes.
    state: Arc<Mutex<State>>,
}

impl Write for Inlet {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let more = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        state.written = state.written.saturating_add(more);
        if state.written > self.most {
            state.bytes = Vec::new();
        } else {
            state.bytes.extend_from_slice(bytes);
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
