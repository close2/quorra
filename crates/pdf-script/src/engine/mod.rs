//! Boa, as one realm a document's scripts share, each run held to a [`Budget`] and read back into
//! an [`Outcome`].
//!
//! # One realm per document
//!
//! A [`Realm`] is one Boa context that lives as long as its document: §12.6.4.17 has the
//! name tree's scripts executed "\[w]hen the document is opened, … defining ECMAScript functions for
//! use by other scripts in the document", so what the open defines is what a field's script calls
//! later, and the realm is where both run (ADR 1602). Each run installs a fresh `event` and clears
//! its record; every global a script leaves — a function, a variable, a prototype it changed —
//! stays, as it does in the reference's viewer. The realm also holds the document's fields as it
//! was last told of them ([`crate::Request::fields`]), so `this.getField` reads any field without
//! asking across the process boundary.
//!
//! # How the budgets are enforced
//!
//! Boa offers three limits of its own — loop iterations per call frame, recursion depth, value
//! stack — and those are set from the budget. It has no wall-clock interrupt and no memory
//! ceiling, so the rest are this module's: the script is evaluated with Boa's
//! `evaluate_async_with_budget`, which yields after a fixed number of its cost units, and the poll
//! loop below checks the clock and the step count at every yield and abandons the evaluation
//! where either is spent. The sizes an argument can ask a built-in to allocate are checked before
//! the built-in runs (`guard`), and how deep a script's text nests before the parser is handed it
//! (`crate::depth`, ADR 1626) — its own text, and any string `eval` or `Function` compiles while it
//! runs. A native that finds the run past a budget tells the poll loop (`Pace`), which ends it with its
//! slice whatever the script catches (ADR 9954). Boa's AST optimizer is off, for ADR 1626's figures. The jobs a script enqueues — a
//! promise's reactions, an `async` function's continuations — run after it returns, under the same
//! wall budget checked between jobs (`jobs`, ADR 4517). What none of these bounds — work inside one native call that
//! calls back into script, growth through an operator, and a realm's heap across its lifetime — is
//! the process's to bound, and ADRs 1590 and 1602 name each.

mod annotations;
mod bookmarks;
mod bridge;
mod choices;
mod guard;
mod jobs;
mod members;
mod pages;
mod requests;
mod util;
mod window;
pub mod xfa;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::future::Future;
use std::pin::pin;
use std::rc::Rc;
use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context as TaskContext, Poll, Waker};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use boa_engine::builtins::promise::{OperationType, Promise};
use boa_engine::context::HostHooks;
use boa_engine::context::time::{Clock, JsInstant};
use boa_engine::error::{EngineError, RuntimeLimitError};
use boa_engine::module::IdleModuleLoader;
use boa_engine::optimizer::OptimizerOptions;
use boa_engine::realm::Realm as BoaRealm;
use boa_engine::{Context, JsError, JsNativeError, JsResult, JsString, JsValue, Script, Source};
use pdf_model::form::Choice;
use pdf_model::view::{
    AnnotationChange, DocumentState, FieldState, Property, ScriptEdit, ScriptEvent, ScriptResult,
    ScriptRunner, ScriptSite, WindowView,
};

use crate::told::change_field;
use crate::{Asker, Budget, Ending, Exceeded, Nobody, Outcome, Refusal, RefusalKind, Request};

/// The engine cost units one execution slice spends before the poll loop looks at the clock.
///
/// Boa's own default for its asynchronous evaluation is 256. Each yield costs a poll, a clock read
/// and a comparison, so a slice a sixteenth the size of the step budget's resolution would be
/// overhead for nothing; 4 096 units is a few tens of microseconds of a script, which is the
/// granularity the wall-time budget is enforced at (ADR 1590).
const SLICE: u32 = 4096;

/// Most refusals one run records; a script refused more often than this is refused the same few
/// calls in a loop.
const MAX_REFUSALS: usize = 64;

/// Most lines one run's log keeps.
const MAX_LOG_LINES: usize = 64;

/// Most notes one run keeps.
const MAX_NOTES: usize = 64;

/// Most rejected promises one run follows to the end of its jobs: as many as it keeps notes, since
/// each one still unhandled then is a note. A rejection past it is counted, not followed.
const MAX_REJECTIONS: usize = MAX_NOTES;

/// Longest logged line, and longest thrown value's text, kept, in characters.
const MAX_LOG_CHARACTERS: usize = 1024;

/// Most edits one run hands back: every property a script can set, on every field of the largest
/// form the census holds — 1 418 fields (ADR 1590), and the reference's twenty or so members that
/// are written ([`Property::member`]). One thing written again and again replaces its own edit
/// ([`Record::push_edit`]). A script past it is stopped as one past any other budget is, and none
/// of its edits is made: a part of them would leave the form in a state the script never stated
/// (ADRs 9885, 9954).
///
/// Half the items the wire reads of one list, so a run inside it always crosses.
const MAX_EDITS: u32 = 1 << 15;

/// Most bytes the edits of one run hold together, counted as [`held_bytes`] counts them.
///
/// The realm's table holds a second copy of what each edit wrote and the reply a third, in a
/// worker confined to 96 MiB of address space with the engine inside it. Past this a run would end
/// by losing its worker, which names no cause; a value of eight mebibytes is already past what a
/// run can tell a worker of (ADR 9954).
const MAX_EDIT_BYTES: usize = 8 << 20;

/// The stack a realm's thread runs on.
///
/// Boa's interpreter keeps a script's own frames on its heap, and its recursion limit of 512
/// bounds them; what reaches the native stack is a native's call back into script, a sort's
/// comparator or a getter, each a few kilobytes. Sixteen mebibytes is the main thread's default
/// twice over, so a realm on its own thread meets no bound a run on the main thread would not.
const REALM_STACK: usize = 16 << 20;

/// Runs one request's script in a realm constructed for it alone.
///
/// The realm is dropped afterwards, so nothing the script defines reaches another run: this is
/// the one-shot form, for a caller with no document to keep a realm for. Never panics on any input
/// and never leaves the engine running: a run ends finished, over a budget, thrown, unparsed or
/// declined, and [`Outcome::ending`] says which.
#[must_use]
pub fn run(request: &Request, budget: &Budget) -> Outcome {
    match Realm::new(*budget) {
        Ok(mut realm) => realm.run(request),
        Err(why) => Outcome::unchanged(Ending::Declined(why)),
    }
}

/// One document's scripts' shared engine context: what the name tree defines at the open, and the
/// fields as the realm was last told of them (ADR 1602).
///
/// Not `Send`: Boa's values are reference-counted per thread. A realm lives on the thread that
/// built it, which is the confined worker's main thread or [`Engine`]'s own.
#[derive(Debug)]
pub struct Realm {
    /// The context every run evaluates in.
    context: Context,
    /// What `Date` answers, set per run.
    clock: Rc<Moment>,
    /// The offset local time is read with, set per run.
    utc_offset_seconds: Rc<Cell<i32>>,
    /// The budget every run is held to.
    budget: Budget,
    /// What the natives of the current run tell the loop that polls it.
    pace: Rc<Pace>,
    /// The jobs the context has enqueued, run after each script (ADR 4517).
    jobs: Rc<jobs::Jobs>,
}

impl Realm {
    /// A realm with the host object model installed and no field known, whose scripts' questions
    /// nobody is asked ([`Nobody`]).
    ///
    /// # Errors
    ///
    /// The sentence saying what could not be installed, where the engine refuses a property on a
    /// context just constructed — which it does not.
    pub fn new(budget: Budget) -> Result<Self, String> {
        Self::with_asker(budget, Rc::new(Nobody))
    }

    /// A realm whose scripts' questions `asker` answers (ADR 1627).
    ///
    /// # Errors
    ///
    /// As [`Self::new`].
    pub fn with_asker(budget: Budget, asker: Rc<dyn Asker>) -> Result<Self, String> {
        let clock = Rc::new(Moment::default());
        let utc_offset_seconds = Rc::new(Cell::new(0));
        let hooks = Hooks {
            utc_offset_seconds: Rc::clone(&utc_offset_seconds),
            buffer_bytes: budget.buffer_bytes,
            global_this: None,
        };
        // Boa's default module loader resolves `.` against the file system when a context is
        // built — a `realpath`, which the script worker's confinement kills for (trap 31, ADR
        // 1608). A document's scripts import nothing, so the loader is the one that refuses every
        // module and reads nothing.
        let jobs = Rc::new(jobs::Jobs::default());
        let mut context = Context::builder()
            .host_hooks(Rc::new(hooks))
            .clock(Rc::clone(&clock))
            .module_loader(Rc::new(IdleModuleLoader))
            .job_executor(Rc::clone(&jobs))
            .build()
            .map_err(|error| format!("the engine could not be constructed: {error}"))?;
        let limits = context.runtime_limits_mut();
        limits.set_loop_iteration_limit(budget.loop_iterations);
        limits.set_recursion_limit(usize::try_from(budget.recursion).unwrap_or(usize::MAX));
        limits.set_stack_size_limit(usize::try_from(budget.stack).unwrap_or(usize::MAX));
        // Boa's AST optimizer is off (ADR 1626): it was 70.8% of the largest library's
        // instructions, it is a second recursive walk over what a hostile script nests, and what it
        // buys — folding a chain of constants — is a case no form's script is.
        context.set_optimizer_options(OptimizerOptions::empty());
        let pace = Rc::new(Pace::default());
        context.insert_data(State::new(budget, asker, Rc::clone(&pace)));
        bridge::install(&mut context)
            .map_err(|error| format!("the host object model could not be installed: {error}"))?;
        Ok(Self {
            context,
            clock,
            utc_offset_seconds,
            budget,
            pace,
            jobs,
        })
    }

    /// Runs one request's script in this realm.
    ///
    /// The request's fields replace the realm's record of each by name first, and a field the
    /// request's document does not name where it names them all is forgotten; then a fresh `event`
    /// is installed and the script evaluated under the budget. Never panics on any input.
    pub fn run(&mut self, request: &Request) -> Outcome {
        self.clock.set(request.moment);
        self.utc_offset_seconds.set(request.utc_offset_seconds);
        State::begin(&self.context, request);
        let event = match bridge::begin(&mut self.context, request) {
            Ok(event) => event,
            Err(error) => {
                return Outcome::unchanged(Ending::Declined(format!(
                    "the event could not be installed: {error}"
                )));
            }
        };
        if let Some(exceeded) = too_deep(&request.script, &self.budget) {
            return Outcome::unchanged(Ending::Exceeded(exceeded));
        }
        let script = match Script::parse(
            Source::from_bytes(request.script.as_bytes()),
            None,
            &mut self.context,
        ) {
            Ok(script) => script,
            Err(error) => return Outcome::unchanged(Ending::Unparsed(error.to_string())),
        };
        self.pace.begin();
        self.jobs.clear();
        let started = Instant::now();
        let mut ending = evaluate(
            &script,
            &mut self.context,
            &self.budget,
            &self.pace,
            started,
        );
        // ECMA-262 section 8.4: what the script enqueued is performed once no execution context
        // is running, which is so once it has returned, normally or by a throw; the realm performs
        // it then (`jobs`). A script stopped by a budget leaves its jobs unrun.
        if matches!(ending, Ending::Finished | Ending::Threw(_)) {
            let (settled, notes) = jobs::settle(
                &self.jobs,
                &mut self.context,
                &self.budget,
                started,
                &self.pace,
            );
            State::with(&self.context, |record| {
                for note in &notes {
                    record.note(note);
                }
            });
            if settled != Ending::Finished {
                ending = settled;
            }
        }
        self.jobs.clear();
        let recorded = State::take(&self.context);
        let ending = match (ending, recorded.exceeded) {
            (_, Some(exceeded)) => Ending::Exceeded(exceeded),
            (ending, None) => ending,
        };
        // A script's own throw is the script's ending, and what it did before it stands: ECMA-262's
        // `ScriptEvaluation` undoes nothing an abrupt completion leaves behind, and the reference's
        // `Field.value` takes effect when it is written. A budget stop is this program's ending,
        // and a calculation it cut half way has set some fields and not others (ADR 7589).
        let kept = matches!(ending, Ending::Finished | Ending::Threw(_));
        let mut notes = recorded.notes;
        if recorded.unasked > 0 {
            notes.push(format!(
                "{} further question(s) in the same run were not put: one question is put per \
                 trigger, and each of the rest was answered as a closed dialogue answers (RFC \
                 0008 section 6.8)",
                recorded.unasked
            ));
        }
        let mut outcome = Outcome {
            ending,
            refusals: recorded.refusals,
            log: recorded.log,
            notes,
            edits: if kept {
                recorded.edits.into_values().collect()
            } else {
                Vec::new()
            },
            ..Outcome::unchanged(Ending::Finished)
        };
        if kept {
            bridge::read_event(&event, request, &mut self.context, &mut outcome);
        } else {
            State::forget_edits(&self.context);
        }
        outcome
    }
}

/// The budget a script's text exceeds before it is parsed: its brackets' nesting, or the stack its
/// parse and compilation would need ([`crate::depth`]).
fn too_deep(script: &str, budget: &Budget) -> Option<Exceeded> {
    if nesting(script) > usize::try_from(budget.nesting).unwrap_or(usize::MAX) {
        return Some(Exceeded::Nesting(budget.nesting));
    }
    let estimated = crate::depth::estimate(script);
    (estimated > budget.depth).then_some(Exceeded::Depth {
        estimated,
        ceiling: budget.depth,
    })
}

/// The deepest a script's brackets nest, counted over every byte.
///
/// Boa 0.22's parser recurses once per nested expression and states no depth limit: five hundred
/// nested parentheses overflow an 8 MiB stack, which in this process aborts it rather than one
/// realm (ADR 1602). A bracket inside a string or a comment is counted too, which errs towards not
/// running a script rather than towards overflowing; the fuzz target `script` skips the same
/// depth.
fn nesting(script: &str) -> usize {
    let (mut depth, mut deepest) = (0_usize, 0_usize);
    for byte in script.bytes() {
        match byte {
            b'(' | b'[' | b'{' => {
                depth = depth.saturating_add(1);
                deepest = deepest.max(depth);
            }
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    deepest
}

/// Evaluates the script a slice at a time, abandoning it where the clock or the steps are spent.
fn evaluate(
    script: &Script,
    context: &mut Context,
    budget: &Budget,
    pace: &Pace,
    started: Instant,
) -> Ending {
    let mut spent = 0_u64;
    let mut waker = TaskContext::from_waker(Waker::noop());
    let mut evaluation = pin!(script.evaluate_async_with_budget(context, SLICE));
    loop {
        match evaluation.as_mut().poll(&mut waker) {
            Poll::Ready(Ok(_)) => return Ending::Finished,
            Poll::Ready(Err(error)) => return ending_of(&error, budget),
            Poll::Pending => {
                if let Some(exceeded) = pace.over() {
                    return Ending::Exceeded(exceeded);
                }
                spent = spent.saturating_add(u64::from(SLICE));
                if spent > budget.steps {
                    return Ending::Exceeded(Exceeded::Steps(budget.steps));
                }
                // The time a question waited on a person is not the script's (ADR 1627).
                if started.elapsed().saturating_sub(pace.waited()) > budget.wall {
                    return Ending::Exceeded(Exceeded::Wall(budget.wall));
                }
            }
        }
    }
}

/// How a run that ended in an error ended.
///
/// A budget a guard enforced is read from the record by the caller; this reads Boa's own limits,
/// which arrive as a bare kind and are given the budget's number, and the thrown value.
fn ending_of(error: &JsError, budget: &Budget) -> Ending {
    if let Some(engine) = error.as_engine() {
        return match engine {
            EngineError::RuntimeLimit(RuntimeLimitError::LoopIteration) => {
                Ending::Exceeded(Exceeded::LoopIterations(budget.loop_iterations))
            }
            EngineError::RuntimeLimit(RuntimeLimitError::Recursion) => {
                Ending::Exceeded(Exceeded::Recursion(budget.recursion))
            }
            EngineError::RuntimeLimit(RuntimeLimitError::StackSize) => {
                Ending::Exceeded(Exceeded::Stack(budget.stack))
            }
            other => Ending::Threw(thrown(&other.to_string())),
        };
    }
    Ending::Threw(thrown(&error.to_string()))
}

/// A thrown value's text as an ending keeps it: cut to [`MAX_LOG_CHARACTERS`], as a logged line
/// is, since both are a script's own words on their way to a report (review 2483's J04, ADR 4392).
fn thrown(text: &str) -> String {
    text.chars().take(MAX_LOG_CHARACTERS).collect()
}

/// What the loop that polls a run's evaluation is told by the natives the run calls: the loop's
/// evaluation holds the context, so it cannot read the record itself.
#[derive(Debug, Default)]
struct Pace {
    /// How long the run's question waited on its answer.
    waited: Cell<Duration>,
    /// The budget a native found the run past. The run ends with its slice: the script reads
    /// nothing of it, so a `catch` cannot take it for an exception of its own.
    over: Cell<Option<Exceeded>>,
}

impl Pace {
    /// A run begins: nothing waited, no budget passed.
    fn begin(&self) {
        self.waited.set(Duration::ZERO);
        self.over.set(None);
    }

    /// How long the run's question waited.
    fn waited(&self) -> Duration {
        self.waited.get()
    }

    /// The budget the run is past, where it is past one.
    fn over(&self) -> Option<Exceeded> {
        self.over.get()
    }
}

/// What a realm keeps in its context's host data: the fields as it was last told of them, and
/// what the current run records.
#[derive(Debug)]
pub(crate) struct State {
    /// The fields, by name.
    table: RefCell<Table>,
    /// The current run's record, borrowed for the length of one statement each time a native
    /// function writes to it.
    record: RefCell<Record>,
    /// Where the realm's questions are put.
    asker: Rc<dyn Asker>,
    /// What the poll loop reads while the script runs.
    pace: Rc<Pace>,
}

/// The document as a realm knows it.
#[derive(Debug, Default)]
pub(crate) struct Table {
    /// Every field the realm was told of, by §12.7.4.2's name.
    pub(crate) fields: BTreeMap<String, FieldState>,
    /// The page the current event happens on.
    pub(crate) page: u32,
    /// How many pages the document has.
    pub(crate) pages: u32,
    /// Whether the view state holds work no save has written.
    pub(crate) dirty: bool,
    /// The document as a whole, as last told.
    pub(crate) document: DocumentState,
    /// The number the realm gives the next timer a script sets, counted for the realm's lifetime
    /// so that no two of one document's timers share one (ADR 1702).
    pub(crate) next_timer: u32,
    /// The key an interval or timeout object holds its number under: a symbol of the realm's, so
    /// that no property a script adds to the object can meet it (ADR 1702).
    pub(crate) timer_key: Option<boa_engine::JsSymbol>,
    /// Whether a script set `this.calculate` false, which the realm reads back for its lifetime
    /// as the view state holds it (ADR 1724).
    pub(crate) calculations_off: bool,
    /// The window's view as the current event was told it, and as the run's own writes left it
    /// (ADR 1736).
    pub(crate) view: WindowView,
    /// Each annotation's place in [`DocumentState::annotations`], by object number and
    /// generation, made at the first write that needs it and dropped whenever the list is told
    /// again: a search of the list per write made a loop over every annotation cost the list's
    /// length squared (ADR 9129).
    pub(crate) annotation_at: Option<HashMap<(u32, u16), usize>>,
    /// Each optional content group's place in [`DocumentState::layers`], likewise.
    pub(crate) layer_at: Option<HashMap<(u32, u16), usize>>,
}

/// The place of each item of `items` by its `id`, the first where two share one, as a search from
/// the start finds it.
pub(crate) fn index_of<T>(
    items: &[T],
    id: impl Fn(&T) -> (u32, u16),
) -> HashMap<(u32, u16), usize> {
    let mut places = HashMap::with_capacity(items.len());
    for (place, item) in items.iter().enumerate() {
        places.entry(id(item)).or_insert(place);
    }
    places
}

/// The one thing an edit changes.
#[derive(Debug, PartialEq, Eq, Hash)]
enum Changed {
    /// A field, by its name.
    Field(String),
    /// An optional content group switched on or off, by its object number and generation: the two
    /// are not one change, since switching it on switches off the others of its radio-button
    /// collection (ISO 32000-2 §8.11.4.3, Table 99's `/RBGroups`) and switching it off does not
    /// switch them on again.
    Layer(u32, u16, bool),
    /// An annotation, likewise.
    Annotation(u32, u16),
}

impl Changed {
    /// What `edit` changes, where it changes one thing and nothing else.
    fn by(edit: &ScriptEdit) -> Option<Self> {
        match edit {
            ScriptEdit::Value { field, .. }
            | ScriptEdit::Property { field, .. }
            | ScriptEdit::Choose { field, .. } => Some(Self::Field(field.clone())),
            ScriptEdit::Layer {
                number,
                generation,
                on,
            } => Some(Self::Layer(*number, *generation, *on)),
            ScriptEdit::Annotation {
                number, generation, ..
            } => Some(Self::Annotation(*number, *generation)),
            _ => None,
        }
    }
}

/// The bytes an edit holds: its own size, and the text and lists it owns.
fn held_bytes(edit: &ScriptEdit) -> usize {
    let property = |property: &Property| match property {
        Property::Caption(_, caption) => caption.len(),
        Property::TextFont(font) => font.base.len(),
        Property::Options(options) => options.iter().fold(0_usize, |held, option| {
            held.saturating_add(size_of::<Choice>())
                .saturating_add(option.label.len())
                .saturating_add(option.export.as_ref().map_or(0, String::len))
        }),
        _ => 0,
    };
    let names = |names: &[String]| {
        names.iter().fold(0_usize, |held, name| {
            held.saturating_add(size_of::<String>())
                .saturating_add(name.len())
        })
    };
    let owned = match edit {
        ScriptEdit::Value { field, value } => field.len().saturating_add(value.len()),
        ScriptEdit::Property {
            field,
            property: set,
            ..
        } => field.len().saturating_add(property(set)),
        ScriptEdit::Choose { field, indices } => {
            field.len().saturating_add(size_of_val(indices.as_slice()))
        }
        ScriptEdit::Annotation {
            change: AnnotationChange::Contents(text),
            ..
        } => text.len(),
        ScriptEdit::Reset { fields } => names(fields),
        ScriptEdit::Focus { field, .. } => field.len(),
        ScriptEdit::Timer { script, .. } => script.len(),
        ScriptEdit::Destination { name } => name.len(),
        ScriptEdit::Launch { url } => url.len(),
        ScriptEdit::Submit {
            url,
            fields,
            charset,
            ..
        } => url
            .len()
            .saturating_add(fields.as_deref().map_or(0, names))
            .saturating_add(charset.as_ref().map_or(0, String::len)),
        ScriptEdit::Annotation { .. }
        | ScriptEdit::Layer { .. }
        | ScriptEdit::Calculate
        | ScriptEdit::GoTo { .. }
        | ScriptEdit::ClearTimer { .. }
        | ScriptEdit::Beep { .. }
        | ScriptEdit::Calculation { .. }
        | ScriptEdit::View { .. }
        | ScriptEdit::Console(_)
        | ScriptEdit::Bookmark { .. } => 0,
    };
    size_of::<ScriptEdit>().saturating_add(owned)
}

/// Whether `edit`, made straight after `earlier` on one thing, leaves nothing of it: the same
/// value, selection or property of the same widgets, or the same property of an annotation written
/// again. A layer's switch is [`Record::forget_switches`]'s.
fn rewrites(edit: &ScriptEdit, earlier: &ScriptEdit) -> bool {
    match (edit, earlier) {
        (ScriptEdit::Value { .. }, ScriptEdit::Value { .. })
        | (ScriptEdit::Choose { .. }, ScriptEdit::Choose { .. }) => true,
        (
            ScriptEdit::Property {
                widget, property, ..
            },
            ScriptEdit::Property {
                widget: earlier_widget,
                property: earlier,
                ..
            },
        ) => widget == earlier_widget && property.replaces(earlier),
        (
            ScriptEdit::Annotation { change, .. },
            ScriptEdit::Annotation {
                change: earlier, ..
            },
        ) => std::mem::discriminant(change) == std::mem::discriminant(earlier),
        _ => false,
    }
}

/// One run's record.
#[derive(Debug, Default)]
pub(crate) struct Record {
    /// The budget, for the guards.
    pub(crate) budget: Budget,
    /// Where the script runs.
    pub(crate) site: Option<ScriptSite>,
    /// The event's field.
    pub(crate) field: String,
    /// Every refusal, first time each member is met.
    pub(crate) refusals: Vec<Refusal>,
    /// `console.println`'s lines, and the library's messages.
    pub(crate) log: Vec<String>,
    /// Every change the script made, by its place in their order. A place a later switch of the
    /// same layer took away stays empty.
    pub(crate) edits: BTreeMap<usize, ScriptEdit>,
    /// The place the next change takes.
    next_place: usize,
    /// What [`Self::edits`] hold, by [`held_bytes`].
    edit_bytes: usize,
    /// The place in [`Self::edits`] of each thing's last change since the last edit that is no one
    /// thing's own, so that a repeated write replaces it where it stands.
    latest: HashMap<Changed, usize>,
    /// The fields' states before the run's first edit of each, so that a run a budget stops leaves
    /// the realm's table as it found it.
    touched: BTreeMap<String, FieldState>,
    /// The groups as they were before the run's first switch of one, for the same reason.
    pub(crate) layers_before: Option<Vec<pdf_model::view::Layer>>,
    /// The annotations as they were before the run's first change of one, for the same reason.
    pub(crate) annotations_before: Option<Vec<pdf_model::view::AnnotationState>>,
    /// The budget a guard stopped the script on.
    pub(crate) exceeded: Option<Exceeded>,
    /// The notes the run owes a report.
    pub(crate) notes: Vec<String>,
    /// Whether the run has put its one question.
    pub(crate) asked_once: bool,
    /// How many questions after the first the run was not let put.
    pub(crate) unasked: u32,
    /// What a script set `this.dirty` to in this run, which it reads back until the run ends.
    pub(crate) dirty_written: Option<bool>,
    /// The promises rejected with no handler and not handled since, in the order they were
    /// rejected (ECMA-262 section 25.6.1.9, ADR 4518).
    pub(crate) rejected: Vec<boa_engine::JsObject>,
    /// How many rejections past [`MAX_REJECTIONS`] were counted and not followed.
    pub(crate) rejections_unfollowed: u32,
    /// How many guarded `join` and `toLocaleString` calls are under way, one inside another: an
    /// array's elements are joined by calling each one's own, so this is how deep a value's arrays
    /// have been followed (ADR 9218).
    pub(crate) joining: u32,
}

impl State {
    /// An empty table and record, and the realm's asker.
    fn new(budget: Budget, asker: Rc<dyn Asker>, pace: Rc<Pace>) -> Self {
        Self {
            table: RefCell::new(Table::default()),
            record: RefCell::new(Record {
                budget,
                ..Record::default()
            }),
            asker,
            pace,
        }
    }

    /// Adds to the time the current run's question waited.
    pub(crate) fn waited(context: &Context, waited: Duration) {
        if let Some(state) = context.get_data::<Self>() {
            let already = state.pace.waited.get();
            state.pace.waited.set(already.saturating_add(waited));
        }
    }

    /// The realm's asker.
    pub(crate) fn asker(context: &Context) -> Option<Rc<dyn Asker>> {
        context
            .get_data::<Self>()
            .map(|state| Rc::clone(&state.asker))
    }

    /// Takes in a request's fields and starts a fresh record for it.
    fn begin(context: &Context, request: &Request) {
        let Some(state) = context.get_data::<Self>() else {
            return;
        };
        if let Ok(mut table) = state.table.try_borrow_mut() {
            for field in &request.fields {
                table.fields.insert(field.name.clone(), field.clone());
            }
            table.page = request.page;
            table.pages = request.pages;
            table.dirty = request.dirty;
            table.view = request.view;
            if let Some(document) = &request.document {
                // A field that went with the page an import added is no field of the document
                // any more, whatever this realm was told of it (ADR 10229).
                if let Some(names) = &document.fields {
                    let names: std::collections::BTreeSet<&str> =
                        names.iter().map(String::as_str).collect();
                    table.fields.retain(|name, _| names.contains(name.as_str()));
                }
                table.document.clone_from(document);
                table.annotation_at = None;
                table.layer_at = None;
            }
        }
        if let Ok(mut record) = state.record.try_borrow_mut() {
            let budget = record.budget;
            *record = Record {
                budget,
                site: Some(request.site),
                field: request.field.clone(),
                ..Record::default()
            };
        }
    }

    /// The record, taken out of the context at the end of a run, its rollback kept.
    fn take(context: &Context) -> Record {
        let Some(state) = context.get_data::<Self>() else {
            return Record::default();
        };
        let Ok(mut record) = state.record.try_borrow_mut() else {
            return Record::default();
        };
        let budget = record.budget;
        let touched = std::mem::take(&mut record.touched);
        let layers_before = record.layers_before.take();
        let annotations_before = record.annotations_before.take();
        std::mem::replace(
            &mut *record,
            Record {
                budget,
                touched,
                layers_before,
                annotations_before,
                ..Record::default()
            },
        )
    }

    /// Puts back every field the run a budget stopped changed.
    fn forget_edits(context: &Context) {
        let Some(state) = context.get_data::<Self>() else {
            return;
        };
        let (Ok(mut record), Ok(mut table)) =
            (state.record.try_borrow_mut(), state.table.try_borrow_mut())
        else {
            return;
        };
        for (name, was) in std::mem::take(&mut record.touched) {
            table.fields.insert(name, was);
        }
        // The lists restored are the ones the run changed in place, item for item in the same
        // order, so the places `annotation_at` and `layer_at` hold stay true of them.
        if let Some(layers) = record.layers_before.take() {
            table.document.layers = layers;
        }
        if let Some(annotations) = record.annotations_before.take() {
            table.document.annotations = annotations;
        }
    }

    /// Runs `with` on the record, if the context holds one, and tells the poll loop where the
    /// record then says the run is past a budget.
    pub(crate) fn with<T>(context: &Context, with: impl FnOnce(&mut Record) -> T) -> Option<T> {
        let state = context.get_data::<Self>()?;
        let mut record = state.record.try_borrow_mut().ok()?;
        let answer = with(&mut record);
        state.pace.over.set(record.exceeded);
        Some(answer)
    }

    /// Runs `with` on the table, if the context holds one.
    pub(crate) fn table<T>(context: &Context, with: impl FnOnce(&mut Table) -> T) -> Option<T> {
        let state = context.get_data::<Self>()?;
        let mut table = state.table.try_borrow_mut().ok()?;
        Some(with(&mut table))
    }

    /// Makes `edit` in one field of the table ([`change_field`]) and records it — the state before
    /// the run's first change of it kept, so that a run a budget stops can be undone. A field the
    /// realm does not know, and a run already past a budget, are left alone.
    pub(crate) fn edit(context: &Context, name: &str, edit: ScriptEdit) {
        let Some(state) = context.get_data::<Self>() else {
            return;
        };
        let (Ok(mut record), Ok(mut table)) =
            (state.record.try_borrow_mut(), state.table.try_borrow_mut())
        else {
            return;
        };
        if record.exceeded.is_some() {
            return;
        }
        let Some(field) = table.fields.get_mut(name) else {
            return;
        };
        record
            .touched
            .entry(name.to_owned())
            .or_insert_with(|| field.clone());
        change_field(field, &edit);
        record.push_edit(edit);
        state.pace.over.set(record.exceeded);
    }

    /// Records an edit that changes no field the table holds — a reset, a recalculation.
    pub(crate) fn note(context: &Context, edit: ScriptEdit) {
        State::with(context, |record| record.push_edit(edit));
    }
}

impl Record {
    /// Records a refusal, once per member.
    pub(crate) fn refuse(&mut self, refusal: Refusal) {
        if self.refusals.len() < MAX_REFUSALS
            && !self
                .refusals
                .iter()
                .any(|held| held.member == refusal.member)
        {
            self.refusals.push(refusal);
        }
    }

    /// Follows a promise's rejection: a rejection with no handler is held, and a handler added
    /// later lets it go (ECMA-262 section 25.6.1.9's two operations).
    pub(crate) fn track_rejection(
        &mut self,
        promise: boa_engine::JsObject,
        operation: OperationType,
    ) {
        match operation {
            OperationType::Reject if self.rejected.len() < MAX_REJECTIONS => {
                self.rejected.push(promise);
            }
            OperationType::Reject => {
                self.rejections_unfollowed = self.rejections_unfollowed.saturating_add(1);
            }
            OperationType::Handle => self
                .rejected
                .retain(|held| !boa_engine::JsObject::equals(held, &promise)),
        }
    }

    /// Records a note, cut to [`MAX_LOG_CHARACTERS`].
    pub(crate) fn note(&mut self, sentence: &str) {
        if self.notes.len() < MAX_NOTES {
            self.notes
                .push(sentence.chars().take(MAX_LOG_CHARACTERS).collect());
        }
    }

    /// Forgets the lines this run logged so far: a `console.clear` clears them with the console
    /// (ADR 1762).
    pub(crate) fn clear_log(&mut self) {
        self.log.clear();
    }

    /// Records an edit, or stops the run on [`Exceeded::Edits`] where it holds [`MAX_EDITS`] and
    /// on [`Exceeded::EditBytes`] where its edits would hold more than [`MAX_EDIT_BYTES`].
    ///
    /// A write of what the last edit of the same field or annotation wrote replaces that edit, and
    /// a switch of a layer the earlier ones it undoes ([`Self::forget_switches`]): nothing between them read it but the script, whose table holds what each write left.
    /// An edit that is no one thing's own — a reset, a submission — may read every field, so no
    /// write after it replaces one before it.
    pub(crate) fn push_edit(&mut self, edit: ScriptEdit) {
        if self.exceeded.is_some() {
            return;
        }
        let bytes = held_bytes(&edit);
        let place = self.next_place;
        self.forget_switches(&edit);
        match Changed::by(&edit) {
            Some(changed) => {
                let last = self
                    .latest
                    .get(&changed)
                    .and_then(|at| self.edits.get_mut(at));
                if let Some(last) = last.filter(|last| rewrites(&edit, last)) {
                    self.edit_bytes = self
                        .edit_bytes
                        .saturating_sub(held_bytes(last))
                        .saturating_add(bytes);
                    *last = edit;
                    self.hold_the_bytes();
                    return;
                }
                self.latest.insert(changed, place);
            }
            None => self.latest.clear(),
        }
        if u32::try_from(self.edits.len()).is_ok_and(|held| held < MAX_EDITS) {
            self.edits.insert(place, edit);
            self.next_place = place.saturating_add(1);
            self.edit_bytes = self.edit_bytes.saturating_add(bytes);
            self.hold_the_bytes();
        } else {
            self.exceeded = Some(Exceeded::Edits(MAX_EDITS));
        }
    }

    /// Takes away the earlier switches of a layer that `edit`, a switch of it, leaves nothing of: a
    /// layer switched on writes every state an earlier switch of it wrote, its radio-button
    /// collection's included, and one switched off writes only its own. The new switch takes a place
    /// of its own at the end, after the switches of other layers it follows.
    fn forget_switches(&mut self, edit: &ScriptEdit) {
        let ScriptEdit::Layer {
            number,
            generation,
            on,
        } = edit
        else {
            return;
        };
        let undone: &[bool] = if *on { &[true, false] } else { &[false] };
        for was in undone {
            let earlier = self
                .latest
                .remove(&Changed::Layer(*number, *generation, *was));
            if let Some(gone) = earlier.and_then(|place| self.edits.remove(&place)) {
                self.edit_bytes = self.edit_bytes.saturating_sub(held_bytes(&gone));
            }
        }
    }

    /// Stops the run where its edits hold more than [`MAX_EDIT_BYTES`].
    fn hold_the_bytes(&mut self) {
        if self.edit_bytes > MAX_EDIT_BYTES {
            let limit = u64::try_from(MAX_EDIT_BYTES).unwrap_or(u64::MAX);
            self.exceeded = Some(Exceeded::EditBytes(limit));
        }
    }

    /// Records a logged line, cut to [`MAX_LOG_CHARACTERS`].
    pub(crate) fn log(&mut self, line: &str) {
        if self.log.len() < MAX_LOG_LINES {
            self.log
                .push(line.chars().take(MAX_LOG_CHARACTERS).collect());
        }
    }
}

/// The moment `Date` answers: the request's, the same value throughout a run, so that a script
/// cannot time the host (RFC 0008 section 4.2), and never earlier than a moment it answered before.
#[derive(Debug, Default)]
struct Moment(Cell<u64>);

impl Moment {
    /// Moves the clock to `millis`, or leaves it where a later moment already put it.
    fn set(&self, millis: u64) {
        self.0.set(self.0.get().max(millis));
    }
}

impl Clock for Moment {
    fn now(&self) -> JsInstant {
        let millis = self.0.get();
        JsInstant::new(
            millis / 1000,
            u32::try_from((millis % 1000).saturating_mul(1_000_000)).unwrap_or(0),
        )
    }

    fn system_time_millis(&self) -> i64 {
        i64::try_from(self.0.get()).unwrap_or(i64::MAX)
    }
}

/// The host hooks a realm constructs its context with: no time zone of the engine's own, and the
/// buffer ceiling.
///
/// Boa asks `max_buffer_size` before every `ArrayBuffer` allocation and throws ECMA-262's own
/// `RangeError` for one larger, which a script may catch: the allocation has not happened, so the
/// ceiling holds whether or not it does.
#[derive(Debug, Clone)]
struct Hooks {
    /// The offset local time is read with.
    utc_offset_seconds: Rc<Cell<i32>>,
    /// The largest `ArrayBuffer`.
    buffer_bytes: u64,
    /// Where a form's realm keeps the object its global code's `this` is, which the hook creates
    /// and the realm points at each run's container ([`xfa::FormRealm`]); `None` leaves `this` the
    /// global object, as a document's realm has it.
    global_this: Option<Rc<RefCell<Option<boa_engine::JsObject>>>>,
}

impl HostHooks for Hooks {
    fn local_timezone_offset_seconds(&self, _unix_time_seconds: i64) -> i32 {
        self.utc_offset_seconds.get()
    }

    fn max_buffer_size(&self, _context: &mut Context) -> u64 {
        self.buffer_bytes
    }

    /// ECMA-262 section 25.6.1.9's `HostPromiseRejectionTracker`, which the standard leaves to the
    /// host and defaults to doing nothing. Here it follows each rejection to the end of the run's
    /// jobs, so that an error nothing handled — thrown after an `await`, say — is said in the
    /// outcome rather than lost (principle 1, ADR 4518). It completes normally in every case, as
    /// the section requires: a record that cannot be borrowed is passed over.
    fn promise_rejection_tracker(
        &self,
        promise: &boa_engine::JsObject<Promise>,
        operation: OperationType,
        context: &mut Context,
    ) {
        let promise = promise.clone().upcast();
        State::with(context, |record| record.track_rejection(promise, operation));
    }

    fn create_global_this(
        &self,
        intrinsics: &boa_engine::context::intrinsics::Intrinsics,
    ) -> Option<boa_engine::JsObject> {
        let slot = self.global_this.as_ref()?;
        let this = boa_engine::JsObject::with_object_proto(intrinsics);
        *slot.borrow_mut() = Some(this.clone());
        Some(this)
    }

    /// A string compiled while a script runs — `eval`, `Function` — is held to the budgets a
    /// script's own text is held to before it is parsed, since it reaches the same parser and the
    /// same compiler (ADR 1626). Over either, the compile is refused and the run stopped on it.
    fn ensure_can_compile_strings(
        &self,
        _realm: BoaRealm,
        parameters: &[JsString],
        body: &JsString,
        _direct: bool,
        context: &mut Context,
    ) -> JsResult<()> {
        let mut text = String::new();
        for parameter in parameters {
            text.push_str(&parameter.to_std_string_lossy());
            text.push(',');
        }
        text.push_str(&body.to_std_string_lossy());
        let budget = State::with(context, |record| record.budget).unwrap_or_default();
        let Some(exceeded) = too_deep(&text, &budget) else {
            return Ok(());
        };
        let sentence = exceeded.sentence();
        State::with(context, |record| record.exceeded = Some(exceeded));
        Err(JsNativeError::range()
            .with_message(format!("a string compiled at run time: {sentence}"))
            .into())
    }
}

/// A runner a view state can be handed: one document's realm, on a thread of its own, every event
/// run through it under one budget.
///
/// The thread is started at the first event and ends when the engine is dropped; nothing is
/// constructed for a document whose view state never hands one over. It is this process's stand-in
/// for the confined worker of RFC 0008 section 6.2, which holds a [`Realm`] the same way: requests
/// in, outcomes out, one at a time. A realm whose thread has died — a panic reachable in Boa —
/// answers every later event with the sentence saying scripts stopped, and the document stays open
/// (RFC 0008 section 6.8). Keeps a log of every sentence its runs produced, because a view state
/// answering [`pdf_model::view::ViewState::displayed_value`] records nothing of its own (ADR 1591).
///
/// **Its kill is a deadline it stops waiting at, not a kill.** The realm's own budgets cannot see
/// work inside one native call that calls back into script — a sort comparator, a `forEach`
/// callback — and ADR 1590 gives that case to the worker's kill. A thread cannot be killed, so a run
/// not answered by [`Self::deadline`] is abandoned: its thread is sent nothing more and left to end,
/// and the document's scripts stop, said as the worker's death is (ADR 8122).
#[derive(Debug)]
pub struct Engine {
    /// The budget every run is held to.
    budget: Budget,
    /// How long a run is waited for before the realm is abandoned.
    deadline: Duration,
    /// Where the realm's questions are put, where the caller supplied somewhere.
    asker: Option<Arc<dyn Asker + Send + Sync>>,
    /// The realm's thread, once started.
    realm: Mutex<Thread>,
    /// Every sentence a run produced, in order, bounded.
    log: Mutex<Vec<String>>,
}

/// The state of an engine's realm thread.
#[derive(Debug, Default)]
enum Thread {
    /// Not started: no event has been handed over.
    #[default]
    Idle,
    /// Running, taking requests, each with the channel its outcome comes back on. Dropping the
    /// sender ends the thread's loop, and so the thread.
    Running {
        /// Where requests go.
        requests: mpsc::Sender<(Request, mpsc::Sender<Outcome>)>,
        /// The thread, held so that it is not detached before its sender is dropped.
        _thread: JoinHandle<()>,
    },
    /// Stopped: the sentence saying why.
    Stopped(String),
}

/// Most sentences an [`Engine`]'s log keeps.
const MAX_ENGINE_LOG: usize = 1024;

impl Engine {
    /// An engine that runs every event under `budget`, waiting for each run until
    /// [`Self::default_deadline`] of it.
    #[must_use]
    pub fn new(budget: Budget) -> Self {
        Self {
            budget,
            deadline: Self::default_deadline(budget),
            asker: None,
            realm: Mutex::new(Thread::Idle),
            log: Mutex::new(Vec::new()),
        }
    }

    /// This engine with its scripts' questions put to `asker`, which answers on the realm's thread
    /// while the script waits (ADR 1627). The in-process engine's asker answers in the call; the
    /// confined worker's question waits on a person without holding a host's thread, and that is
    /// `pdf_script_worker`'s.
    #[must_use]
    pub fn with_asker(mut self, asker: Arc<dyn Asker + Send + Sync>) -> Self {
        self.asker = Some(asker);
        self
    }

    /// The deadline [`Self::new`] gives a run under `budget`: twice its wall clock, and never less
    /// than a second.
    ///
    /// The wall is measured between the engine's slices, so a run that keeps it answers a slice
    /// after it; twice the wall is that slice's room at any budget. The second is the floor because
    /// a realm in an unoptimised build on a loaded machine is slower than the worker's measured
    /// 103 ms (ADR 1609), and this engine's deadline is there for the run that never answers, not
    /// to race one that is slow (ADR 8122).
    #[must_use]
    pub fn default_deadline(budget: Budget) -> Duration {
        budget.wall.saturating_mul(2).max(Duration::from_secs(1))
    }

    /// This engine waiting `deadline` for each run before it abandons the realm.
    #[must_use]
    pub fn with_deadline(mut self, deadline: Duration) -> Self {
        self.deadline = deadline;
        self
    }

    /// A runner for a view state, under `budget`.
    #[must_use]
    pub fn runner(budget: Budget) -> Arc<dyn ScriptRunner> {
        Arc::new(Self::new(budget))
    }

    /// Every sentence this engine's runs produced, each with its field, in order.
    #[must_use]
    pub fn log(&self) -> Vec<String> {
        self.log
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Runs one request in this engine's realm, starting the realm's thread if it has not started.
    ///
    /// A run not answered within the engine's deadline is abandoned with the realm: this one and
    /// every later one are declined with the sentence saying so.
    #[must_use]
    pub fn run_request(&self, request: &Request) -> Outcome {
        let mut thread = self.realm.lock().unwrap_or_else(PoisonError::into_inner);
        if matches!(*thread, Thread::Idle) {
            *thread = start(self.budget, self.asker.clone());
        }
        let stopped = match &*thread {
            Thread::Running { requests, .. } => {
                let (reply, outcome) = mpsc::channel();
                match requests.send((request.clone(), reply)) {
                    Ok(()) => match outcome.recv_timeout(self.deadline) {
                        Ok(outcome) => return outcome,
                        Err(mpsc::RecvTimeoutError::Timeout) => format!(
                            "a script did not finish within {} ms, which no budget inside the \
                             engine could stop",
                            self.deadline.as_millis()
                        ),
                        Err(mpsc::RecvTimeoutError::Disconnected) => {
                            "the script engine stopped while it ran a script".to_owned()
                        }
                    },
                    Err(_) => "the script engine had stopped".to_owned(),
                }
            }
            Thread::Stopped(why) => why.clone(),
            Thread::Idle => "the script engine did not start".to_owned(),
        };
        let sentence = format!("{stopped}, so scripts no longer run for this document");
        *thread = Thread::Stopped(stopped);
        Outcome::unchanged(Ending::Declined(sentence))
    }
}

/// An asker shared with the thread that built it, as a realm holds one.
#[derive(Debug)]
struct Shared(Arc<dyn Asker + Send + Sync>);

impl Asker for Shared {
    fn ask(&self, question: &crate::Question) -> crate::Answer {
        self.0.ask(question)
    }
}

/// Starts a realm's thread, and returns once its realm is built.
///
/// The build is waited for without a deadline: it runs no script of the document's, and a run's
/// deadline is a bound on the run alone (ADR 8122).
fn start(budget: Budget, asker: Option<Arc<dyn Asker + Send + Sync>>) -> Thread {
    let (requests, received) = mpsc::channel::<(Request, mpsc::Sender<Outcome>)>();
    let (built, ready) = mpsc::channel::<()>();
    let spawned = std::thread::Builder::new()
        .name("pdf-script realm".to_owned())
        .stack_size(REALM_STACK)
        .spawn(move || {
            let asker: Rc<dyn Asker> = match asker {
                Some(asker) => Rc::new(Shared(asker)),
                None => Rc::new(Nobody),
            };
            let mut realm = Realm::with_asker(budget, asker);
            // A starter that stopped waiting will find the requests' channel closed or not.
            let _ = built.send(());
            for (request, reply) in received {
                let outcome = match &mut realm {
                    Ok(realm) => realm.run(&request),
                    Err(why) => Outcome::unchanged(Ending::Declined(why.clone())),
                };
                // A requester that stopped waiting has nothing to be told.
                let _ = reply.send(outcome);
            }
        });
    match spawned {
        Ok(thread) => {
            if ready.recv().is_err() {
                return Thread::Stopped("the script engine's realm was not built".to_owned());
            }
            Thread::Running {
                requests,
                _thread: thread,
            }
        }
        Err(error) => Thread::Stopped(format!("the script engine's thread did not start: {error}")),
    }
}

impl ScriptRunner for Engine {
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        let moment = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| {
                u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
            });
        let outcome = self.run_request(&Request::of(event, moment, 0));
        let result = outcome.result();
        {
            let mut log = self.log.lock().unwrap_or_else(PoisonError::into_inner);
            let subject = if event.field.is_empty() {
                event.label
            } else {
                event.field
            };
            for sentence in &result.report {
                if log.len() < MAX_ENGINE_LOG {
                    log.push(format!("{subject}: {sentence}"));
                }
            }
        }
        result
    }
}

/// A `NotAllowedError`: RFC 0008 section 4.3's form for a refused call, an exception the script
/// can see and catch, whose message is the refusal's sentence. The refusal is recorded first.
pub(crate) fn refuse(member: String, kind: RefusalKind, context: &mut Context) -> JsError {
    let refusal = Refusal { member, kind };
    let sentence = refusal.sentence();
    State::with(context, |record| record.refuse(refusal));
    let error = JsNativeError::error()
        .with_message(sentence)
        .into_opaque(context);
    // A property the error object was just given cannot refuse to be set; were it to, the error
    // would still be an `Error` carrying the sentence, which is the part a reader needs.
    let _ = error.set(
        JsString::from("name"),
        JsValue::from(JsString::from("NotAllowedError")),
        false,
        context,
    );
    JsError::from_opaque(error.into())
}
