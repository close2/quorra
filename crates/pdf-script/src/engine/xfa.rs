//! An XFA form's JavaScript: one script of a container's, run against the containers a host
//! answers for (XFA 3.3 pages 106–107 and 412–415; ADR 2545).
//!
//! **The form never enters the realm.** What a script names is a question to a [`FormHost`] — the
//! containers a path names, a container's value, an assignment — as it is for `FormCalc` (ADR
//! 2524), so the realm holds a number for each container it was told of and nothing else of the
//! form.
//!
//! **The object model is the subset a calculation or a value event reaches**, and every other
//! member is refused by name rather than read as `undefined` (trap 5):
//!
//! - `this` is the script's container (page 415), and a *naked reference* (page 413) — a name the
//!   script does not declare — is a member `this` offers (`rawValue`, `isNull`, `resolveNode`,
//!   `resolveNodes`), read and assigned as `this.<name>` is, or else the container SOM's search
//!   finds from it (page 114); the member comes first, as SOM looks at the current container
//!   before any other node (ADR 8006). A name the
//!   engine itself defines (`Math`, `Number`, `parseInt` …) is the engine's, which is this module's
//!   choice where the page states no precedence; a name of the script's own is its own unless a
//!   container answers it, and then assigning to it is refused, since a container is set through
//!   its `rawValue` and never by its name (page 106).
//! - A container's `rawValue` (page 106) is read and assigned; `isNull` is read; a name that is a
//!   child of it is that child (page 90's basic references); `resolveNode` and `resolveNodes`
//!   (page 107) take a SOM expression in a string. Anything else on a container — `value`, which is
//!   a node and not its value (page 107's note), `formattedValue`, `presence` — is refused by name.
//! - `xfa` and its synonym `$xfa` (page 414) offer `resolveNode`, `resolveNodes` and `event`, and
//!   refuse every other member — the DOMs, `xfa.host` — by name. A qualified reference other
//!   than `$` (`$form`, `$data`) is the host's to refuse, which says so in its own sentence.
//! - `$event` and `xfa.event` (pages 398–404) are the event the script runs under: each property
//!   is a question to the host, as a path `$event.<property>` is for `FormCalc`, so the host
//!   decides what the event set, what a script may write (page 399) and what it refuses; `target`
//!   is the container the activity happened on (ADR 2646).
//!
//! **The value of a calculation** (page 379 evaluates the script as a function and assigns its
//! return value) is the script's completion value, which for a script
//! that ends in an expression is that expression's, as `FormCalc`'s is (page 1050); a script whose
//! top level returns is evaluated as a function body and its return value taken. `undefined` and
//! `null` are the null value, a boolean is 1 or 0, and an object is refused.
//!
//! **The budget is the document realm's** ([`Budget`]): the engine's cost units sliced against the
//! steps and the wall clock, its loop, recursion and stack limits, and the guards on what an
//! argument can make large (ADR 1590), so a runaway script is stopped in the worker; past what a
//! script was handed the run reports itself over, which ends the activation it belongs to (page
//! 380). Global variables persist from one run to the next, which page 414 asks for.
//! A script's promise reactions and `async` continuations run after it returns and before its
//! value is read, under the same wall budget, as the document realm's do (ADR 4517).

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::future::Future;
use std::pin::pin;
use std::rc::Rc;
use std::task::{Context as TaskContext, Poll, Waker};
use std::time::{Duration, Instant};

use boa_engine::module::IdleModuleLoader;
use boa_engine::object::builtins::JsProxy;
use boa_engine::optimizer::OptimizerOptions;
use boa_engine::property::{Attribute, PropertyKey};
use boa_engine::{
    Context, JsError, JsNativeError, JsObject, JsResult, JsString, JsValue, NativeFunction, Script,
    Source, js_string,
};
use pdf_model::xfa::{Occurrence, Scalar, Step};

use super::{Hooks, SLICE, State, ending_of, jobs, too_deep};
use crate::{Budget, Ending, Nobody};

/// The most steps a SOM expression in a string may have, as a `FormCalc` path may (ADR 2524).
pub const MAX_PATH_STEPS: usize = Step::MAX_STEPS;
/// The most bytes one name of such an expression may have.
pub const MAX_NAME_BYTES: usize = Step::MAX_NAME_BYTES;
/// The most containers one run may hold an object for, its own included: each is a proxy and its
/// target in the engine's heap, about a kilobyte in all, and the worker's address space is held to
/// tens of megabytes (ADR 1608). A list does not count until an item of it is taken.
pub const MAX_NODES_HELD: usize = 4096;
/// The most container numbers the lists of one run may hold between them.
pub const MAX_LISTED: usize = 1 << 20;

/// The global name the scope of naked references is held under. It is the engine's own name, so
/// it is never asked about.
const SCOPE: &str = "__xfa_naked_references__";

/// The containers of a form, as a host answers for them.
pub trait FormHost {
    /// The containers `path` names: from `from`, a container this host named, where it is given,
    /// and else from the script's own container by page 114's search.
    ///
    /// # Errors
    ///
    /// The sentence naming the part of SOM the host does not follow.
    fn resolve(&self, from: Option<u32>, path: &[Step]) -> Result<Vec<u32>, String>;

    /// The value the container holds.
    ///
    /// # Errors
    ///
    /// The sentence saying why the host will not tell it.
    fn value(&self, node: u32) -> Result<Scalar, String>;

    /// Sets the container's value.
    ///
    /// # Errors
    ///
    /// The sentence saying why the container takes no value.
    fn assign(&self, node: u32, value: Scalar) -> Result<(), String>;
}

/// What one run of a form's script came to.
#[derive(Debug, Clone, PartialEq)]
pub struct FormRan {
    /// The engine's cost units the run spent, or one past what it was handed where a budget ended
    /// it.
    pub steps: u64,
    /// The script's value, or the sentence saying why it has none.
    pub outcome: Result<Scalar, String>,
}

/// A realm for a form's JavaScript, kept for the form's life so that its globals persist (page
/// 414). Not `Send`, for [`super::Realm`]'s reason.
#[derive(Debug)]
pub struct FormRealm {
    /// The context every run evaluates in.
    context: Context,
    /// The object the global code's `this` is; its prototype is each run's container.
    this: JsObject,
    /// The budget every run is held to.
    budget: Budget,
    /// How long a run waited on a person, which is always nothing here: a form's script asks no
    /// question.
    waited: Rc<Cell<Duration>>,
    /// The jobs the context has enqueued, run after each script (ADR 4517).
    jobs: Rc<jobs::Jobs>,
}

/// What a run keeps in its context's host data: the host, and what it was told.
struct Run {
    host: Rc<dyn FormHost>,
    /// What each naked reference named, asked once a run.
    names: RefCell<BTreeMap<String, Option<u32>>>,
    /// The container the run's script is the script of, whose members a naked name reaches
    /// (page 413).
    here: u32,
    /// The object the global code's `this` is, whose prototype is the container `here`: a method
    /// reached as `this.resolveNode(...)` is called with it as its `this` (page 415).
    global_this: JsObject,
    /// The object handed out for each container.
    nodes: RefCell<BTreeMap<u32, JsObject>>,
    /// The container each container object and its proxy's target are, by the object's identity.
    ///
    /// Held here rather than on the object, so that nothing a script can enumerate, redefine or
    /// pass as another object's `this` carries a container's number (ADR 8007).
    numbers: RefCell<HashMap<JsObject, u32>>,
    /// The containers each list holds.
    lists: RefCell<Vec<Vec<u32>>>,
    /// The index in `lists` of each list object handed out, by the object's identity.
    listed_as: RefCell<HashMap<JsObject, usize>>,
    /// How many container numbers the lists hold between them.
    listed: Cell<usize>,
    /// The first sentence the object model refused with, which the run's outcome carries even
    /// where the script caught it: what the script computed rests on a reading it was refused.
    refused: RefCell<Option<String>>,
}

impl FormRealm {
    /// A realm with the form's object model installed.
    ///
    /// # Errors
    ///
    /// The sentence saying what could not be installed, where the engine refuses a property on a
    /// context just constructed — which it does not.
    pub fn new(budget: Budget) -> Result<Self, String> {
        let slot = Rc::new(RefCell::new(None));
        let hooks = Hooks {
            utc_offset_seconds: Rc::new(Cell::new(0)),
            buffer_bytes: budget.buffer_bytes,
            global_this: Some(Rc::clone(&slot)),
        };
        // Trap 118: the loader that reads no file system, as the document's realm has.
        let jobs = Rc::new(jobs::Jobs::default());
        let mut context = Context::builder()
            .host_hooks(Rc::new(hooks))
            .module_loader(Rc::new(IdleModuleLoader))
            .job_executor(Rc::clone(&jobs))
            .build()
            .map_err(|error| format!("the engine could not be constructed: {error}"))?;
        let limits = context.runtime_limits_mut();
        limits.set_loop_iteration_limit(budget.loop_iterations);
        limits.set_recursion_limit(usize::try_from(budget.recursion).unwrap_or(usize::MAX));
        limits.set_stack_size_limit(usize::try_from(budget.stack).unwrap_or(usize::MAX));
        context.set_optimizer_options(OptimizerOptions::empty());
        let waited = Rc::new(Cell::new(Duration::ZERO));
        context.insert_data(State::new(budget, Rc::new(Nobody), Rc::clone(&waited)));
        let installed = install(&mut context);
        installed
            .map_err(|error| format!("the form's object model could not be installed: {error}"))?;
        let this = slot
            .borrow_mut()
            .take()
            .ok_or_else(|| "the engine made no object for the global code's this".to_owned())?;
        let builtins: BTreeSet<String> = context
            .global_object()
            .own_property_keys(&mut context)
            .map_err(|error| format!("the engine's own names could not be listed: {error}"))?
            .into_iter()
            .filter_map(|key| match key {
                PropertyKey::String(name) => Some(name.to_std_string_escaped()),
                PropertyKey::Index(index) => Some(index.get().to_string()),
                PropertyKey::Symbol(_) => None,
            })
            .collect();
        context.insert_data(Builtins(builtins));
        Ok(Self {
            context,
            this,
            budget,
            waited,
            jobs,
        })
    }

    /// Runs `script` as the script of the container `here`, asking `host` what it names, within
    /// `steps_left` of the engine's cost units and the realm's budget.
    pub fn run(
        &mut self,
        script: &str,
        here: u32,
        host: Rc<dyn FormHost>,
        steps_left: u64,
    ) -> FormRan {
        let over = steps_left.saturating_add(1);
        let refused = |steps: u64, sentence: String| FormRan {
            steps,
            outcome: Err(sentence),
        };
        if let Some(exceeded) = too_deep(script, &self.budget) {
            return refused(0, format!("the script is not run: {}", exceeded.sentence()));
        }
        self.context.insert_data(Run {
            host,
            here,
            global_this: self.this.clone(),
            names: RefCell::new(BTreeMap::new()),
            nodes: RefCell::new(BTreeMap::new()),
            numbers: RefCell::new(HashMap::new()),
            lists: RefCell::new(Vec::new()),
            listed_as: RefCell::new(HashMap::new()),
            listed: Cell::new(0),
            refused: RefCell::new(None),
        });
        self.jobs.clear();
        let ran = self.evaluate(script, here, steps_left);
        self.jobs.clear();
        let recorded = State::take(&self.context);
        let first_refusal = self
            .context
            .get_data::<Run>()
            .and_then(|run| run.refused.borrow_mut().take());
        // Nothing of this run's is kept for the next but the globals the script made.
        let _ = self.context.remove_data::<Run>();
        let _ = self.this.set_prototype(None);
        match (ran, recorded.exceeded, first_refusal) {
            (_, Some(exceeded), _) => refused(
                over,
                format!("the script was stopped: {}", exceeded.sentence()),
            ),
            (Err((steps, sentence)), None, _) | (Ok((steps, _)), None, Some(sentence)) => {
                refused(steps, sentence)
            }
            (Ok((steps, value)), None, None) => FormRan {
                steps,
                outcome: value,
            },
        }
    }

    /// Parses and evaluates the run, sliced against the steps and the wall clock.
    fn evaluate(&mut self, script: &str, here: u32, steps_left: u64) -> Evaluated {
        let over = steps_left.saturating_add(1);
        let container =
            node_object(here, &mut self.context).map_err(|error| (0, sentence(&error)))?;
        let _ = self.this.set_prototype(Some(container));
        let parsed = parse(
            &format!("with ({SCOPE}) {{\n{script}\n}}"),
            &mut self.context,
        )
        .or_else(|first| {
            // Page 379's function: a script whose top level returns is a function's body.
            parse(
                &format!("with ({SCOPE}) {{ (function () {{\n{script}\n}}).call(this) }}"),
                &mut self.context,
            )
            // The script as written is what its author reads; the function body is this
            // engine's second reading, so the first refusal is the one reported.
            .map_err(|_| first)
        })
        .map_err(|error| (0, format!("the script does not parse: {error}")))?;
        let budget = Budget {
            steps: self.budget.steps.min(steps_left),
            ..self.budget
        };
        self.waited.set(Duration::ZERO);
        let started = Instant::now();
        // Every poll is charged a whole slice, the last as well as those before it: the engine
        // says only that a slice ran out, never how much of the last one a script used, so the
        // count is rounded up to the slice rather than down to nothing. A run that finished is
        // charged no more than it was handed, since finishing is the proof it stayed inside it
        // (ADR 8008).
        let mut spent = 0_u64;
        let mut waker = TaskContext::from_waker(Waker::noop());
        let completion = {
            let mut evaluation = pin!(parsed.evaluate_async_with_budget(&mut self.context, SLICE));
            loop {
                let polled = evaluation.as_mut().poll(&mut waker);
                spent = spent.saturating_add(u64::from(SLICE));
                match polled {
                    Poll::Ready(Ok(value)) => break Ok(value),
                    Poll::Ready(Err(error)) => match ending_of(&error, &budget) {
                        Ending::Exceeded(exceeded) => {
                            return Err((
                                over,
                                format!("the script was stopped: {}", exceeded.sentence()),
                            ));
                        }
                        _ => {
                            break Err((
                                spent.min(budget.steps),
                                format!("the script threw: {}", sentence(&error)),
                            ));
                        }
                    },
                    Poll::Pending => {
                        if spent > budget.steps {
                            return Err((
                                over,
                                format!(
                                    "the script was stopped: {}",
                                    crate::Exceeded::Steps(budget.steps).sentence()
                                ),
                            ));
                        }
                        if started.elapsed() > budget.wall {
                            return Err((
                                over,
                                format!(
                                    "the script was stopped: {}",
                                    crate::Exceeded::Wall(budget.wall).sentence()
                                ),
                            ));
                        }
                    }
                }
            }
        };
        // ECMA-262 section 8.4: what the script enqueued is performed once no execution context
        // is running, which is so once it has returned, normally or by a throw; the realm performs
        // it then, under the same wall budget (ADR 4517).
        let (settled, notes) = jobs::settle(
            &self.jobs,
            &mut self.context,
            &budget,
            started,
            &self.waited,
        );
        match settled {
            Ending::Finished => {}
            Ending::Exceeded(exceeded) => {
                return Err((
                    over,
                    format!("the script was stopped: {}", exceeded.sentence()),
                ));
            }
            other => {
                let why = other.sentence().unwrap_or_default();
                return Err((
                    spent.min(budget.steps),
                    format!("a job the script enqueued ended it: {why}"),
                ));
            }
        }
        // A job left unrun is work the script's value may rest on, reported as a refusal is
        // (`Run::refused`): the run has no other place for a sentence beside its value.
        if let (Some(note), Some(run)) = (notes.into_iter().next(), self.context.get_data::<Run>())
        {
            run.refused.borrow_mut().get_or_insert(note);
        }
        let spent = spent.min(budget.steps);
        let completion = completion?;
        Ok((spent, scalar(&completion, &mut self.context)))
    }
}

/// How an evaluation ended: the steps it spent and the script's value, or the steps to report and
/// the sentence saying why it stopped.
type Evaluated = Result<(u64, Result<Scalar, String>), (u64, String)>;

/// The names the engine defines before any script runs, which are never a container's, kept
/// where a trap can read them.
struct Builtins(BTreeSet<String>);

/// A script's text, parsed.
fn parse(source: &str, context: &mut Context) -> JsResult<Script> {
    Script::parse(Source::from_bytes(source.as_bytes()), None, context)
}

/// What an error says, in a sentence.
fn sentence(error: &JsError) -> String {
    error
        .as_opaque()
        .map_or_else(|| error.to_string(), |value| value.display().to_string())
}

/// A script's value as the form holds one.
fn scalar(value: &JsValue, context: &mut Context) -> Result<Scalar, String> {
    if value.is_undefined() || value.is_null() {
        return Ok(Scalar::Null);
    }
    if let Some(flag) = value.as_boolean() {
        return Ok(Scalar::Number(if flag { 1.0 } else { 0.0 }));
    }
    if let Some(number) = value.as_number() {
        return Ok(Scalar::Number(number));
    }
    if value.is_string() || value.is_bigint() {
        return value
            .to_string(context)
            .map(|text| Scalar::Text(text.to_std_string_escaped()))
            .map_err(|error| sentence(&error));
    }
    Err(
        "the value is an object, which no container holds; a container's value is its rawValue \
         (XFA 3.3 page 106)"
            .to_owned(),
    )
}

/// A container's value as the script sees it.
fn js_value(value: Scalar) -> JsValue {
    match value {
        Scalar::Null => JsValue::null(),
        Scalar::Number(number) => JsValue::from(number),
        Scalar::Text(text) => JsValue::from(JsString::from(text.as_str())),
    }
}

/// The run's data, which a trap is only called inside.
fn run_of(context: &Context) -> JsResult<&Run> {
    context.get_data::<Run>().ok_or_else(|| {
        JsNativeError::typ()
            .with_message("no form script is running")
            .into()
    })
}

/// Refuses with `sentence`, which the run's outcome then carries.
fn refuse(sentence: String, context: &Context) -> JsError {
    if let Some(run) = context.get_data::<Run>() {
        run.refused
            .borrow_mut()
            .get_or_insert_with(|| sentence.clone());
    }
    JsNativeError::typ().with_message(sentence).into()
}

/// A property key as a name, or `None` for a symbol.
fn key_name(key: &JsValue) -> Option<String> {
    key.as_string().map(|name| name.to_std_string_escaped())
}

/// Installs the scope of naked references and `xfa`.
fn install(context: &mut Context) -> JsResult<()> {
    super::guard::install(context)?;
    let scope = JsProxy::builder(JsObject::with_null_proto())
        .has(scope_has)
        .get(scope_get)
        .set(scope_set)
        .build(context)?;
    context.register_global_property(js_string!(SCOPE), scope, Attribute::empty())?;
    let xfa = JsProxy::builder(JsObject::with_null_proto())
        .get(xfa_get)
        .set(xfa_set)
        .build(context)?;
    context.register_global_property(js_string!("xfa"), xfa.clone(), Attribute::READONLY)?;
    context.register_global_property(js_string!("$xfa"), xfa, Attribute::READONLY)?;
    let event = JsProxy::builder(JsObject::with_null_proto())
        .get(event_get)
        .set(event_set)
        .build(context)?;
    context.register_global_property(js_string!("$event"), event, Attribute::READONLY)?;
    Ok(())
}

/// The node the property `name` of `$event` is, as the host answers the path `$event.<name>`.
fn event_property(name: &str, context: &mut Context) -> JsResult<u32> {
    if name.len() > MAX_NAME_BYTES {
        return Err(refuse(
            format!("$event: a property name past {MAX_NAME_BYTES} bytes"),
            context,
        ));
    }
    let path = [
        Step {
            name: "$event".to_owned(),
            occurrence: Occurrence::Same,
        },
        Step {
            name: name.to_owned(),
            occurrence: Occurrence::Same,
        },
    ];
    let host = Rc::clone(&run_of(context)?.host);
    let found = host
        .resolve(None, &path)
        .map_err(|why| refuse(why, context))?;
    match found.first() {
        Some(node) => Ok(*node),
        None => Err(refuse(format!("$event.{name}: names nothing"), context)),
    }
}

/// `get` of `$event` (XFA 3.3 pages 398–404): `target` as the container it is, any other property
/// as the value the host holds for it.
fn event_get(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let Some(name) = args.get(1).and_then(key_name) else {
        return Ok(JsValue::undefined());
    };
    let node = event_property(&name, context)?;
    if name == "target" {
        return Ok(node_object(node, context)?.into());
    }
    let host = Rc::clone(&run_of(context)?.host);
    let value = host
        .value(node)
        .map_err(|why| refuse(format!("$event.{name}: {why}"), context))?;
    Ok(js_value(value))
}

/// `set` of `$event`: the host stores what page 399 lets a script write and refuses the rest;
/// `target` is the container, which is never replaced.
fn event_set(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let name = args.get(1).and_then(key_name).unwrap_or_default();
    if name == "target" {
        return Err(refuse(
            "$event.target: read-only, since a script may write only change, selStart, selEnd and \
             cancelAction (XFA 3.3 page 399)"
                .to_owned(),
            context,
        ));
    }
    let node = event_property(&name, context)?;
    let value = args.get(2).cloned().unwrap_or_default();
    let value =
        scalar(&value, context).map_err(|why| refuse(format!("$event.{name}: {why}"), context))?;
    let host = Rc::clone(&run_of(context)?.host);
    host.assign(node, value)
        .map_err(|why| refuse(why, context))?;
    Ok(true.into())
}

/// The container a naked reference names, asked once a run, or `None`.
fn naked(name: &str, context: &Context) -> JsResult<Option<u32>> {
    if context
        .get_data::<Builtins>()
        .is_some_and(|builtins| builtins.0.contains(name))
    {
        return Ok(None);
    }
    let run = run_of(context)?;
    if let Some(known) = run.names.borrow().get(name) {
        return Ok(*known);
    }
    if name.len() > MAX_NAME_BYTES {
        return Ok(None);
    }
    let path = [Step {
        name: name.to_owned(),
        occurrence: Occurrence::Same,
    }];
    let found = run
        .host
        .resolve(None, &path)
        .map_err(|why| refuse(format!("{name}: {why}"), context))?;
    let first = found.first().copied();
    run.names.borrow_mut().insert(name.to_owned(), first);
    Ok(first)
}

/// Whether `name` is a member the realm offers on a container ([`OFFERED`]).
///
/// XFA 3.3 page 413: a property of `this` may be referred to by its name alone, and is then
/// resolved by SOM's rules, which look at the current container before any other node. So a naked
/// member is the current container's, ahead of a container elsewhere called by the same name —
/// the precedence `this.<name>` has in [`node_get`], where a member is read before a child
/// (ADR 8006).
fn is_member(name: &str) -> bool {
    matches!(name, "rawValue" | "isNull" | "resolveNode" | "resolveNodes")
}

/// `has` of the scope: whether a name is a member of the current container or a container.
fn scope_has(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let Some(name) = args.get(1).and_then(key_name) else {
        return Ok(false.into());
    };
    if is_member(&name) {
        return Ok(true.into());
    }
    Ok(naked(&name, context)?.is_some().into())
}

/// `get` of the scope: the current container's member, or the container a name is.
fn scope_get(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let Some(name) = args.get(1).and_then(key_name) else {
        return Ok(JsValue::undefined());
    };
    if is_member(&name) {
        let here = node_object(run_of(context)?.here, context)?;
        return here.get(js_string!(name.as_str()), context);
    }
    match naked(&name, context)? {
        Some(node) => Ok(node_object(node, context)?.into()),
        None => Ok(JsValue::undefined()),
    }
}

/// `set` of the scope: a naked `rawValue` is the current container's, which [`node_set`] takes;
/// a container is never assigned by its name.
fn scope_set(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let name = args.get(1).and_then(key_name).unwrap_or_default();
    if is_member(&name) {
        let here = node_object(run_of(context)?.here, context)?;
        let value = args.get(2).cloned().unwrap_or_default();
        here.set(js_string!(name.as_str()), value, true, context)?;
        return Ok(true.into());
    }
    Err(refuse(
        format!(
            "{name} names a container of the form, which a script sets through its rawValue \
             (XFA 3.3 page 106) and not by assigning to its name"
        ),
        context,
    ))
}

/// The object a container is, one per container a run.
fn node_object(node: u32, context: &mut Context) -> JsResult<JsObject> {
    let run = run_of(context)?;
    if let Some(held) = run.nodes.borrow().get(&node) {
        return Ok(held.clone());
    }
    if run.nodes.borrow().len() >= MAX_NODES_HELD {
        return Err(refuse(
            format!("a run that names more than {MAX_NODES_HELD} containers"),
            context,
        ));
    }
    let target = JsObject::with_null_proto();
    let proxy: JsObject = JsProxy::builder(target.clone())
        .get(node_get)
        .set(node_set)
        .build(context)?
        .into();
    let run = run_of(context)?;
    run.nodes.borrow_mut().insert(node, proxy.clone());
    let mut numbers = run.numbers.borrow_mut();
    numbers.insert(target, node);
    numbers.insert(proxy.clone(), node);
    Ok(proxy)
}

/// The container `object` is, where it is a container object or its proxy's target.
fn container_of(object: &JsValue, context: &Context) -> JsResult<Option<u32>> {
    let run = run_of(context)?;
    Ok(object
        .as_object()
        .and_then(|object| run.numbers.borrow().get(&object).copied()))
}

/// The container a trap's target is.
fn number_of(target: &JsValue, context: &mut Context) -> JsResult<u32> {
    container_of(target, context)?.ok_or_else(|| {
        JsNativeError::typ()
            .with_message("not a container of the form")
            .into()
    })
}

/// The container `this` is, for a method of one.
///
/// A method reached by a naked name (`resolveNode(...)`) is called with the `with` statement's
/// object as its `this` (ECMA-262's `WithBaseObject`), which is the scope of naked references:
/// page 413 makes that call `this.resolveNode(...)`, so the scope stands for the current container.
/// And `this.resolveNode(...)` itself finds the method on the global `this`'s prototype and is
/// called with the global `this`, which page 415 makes the current container too (ADR 9217).
fn this_container(this: &JsValue, context: &mut Context) -> JsResult<u32> {
    if let Some(node) = container_of(this, context)? {
        return Ok(node);
    }
    if let Some(object) = this.as_object()
        && (is_global(&object, SCOPE, context)
            || JsObject::equals(&object, &run_of(context)?.global_this))
    {
        return Ok(run_of(context)?.here);
    }
    Err(refuse(
        "a container's method called on something that is not one".to_owned(),
        context,
    ))
}

/// A number read back as a container's.
#[expect(
    clippy::float_cmp,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the number is checked to be a whole number within u32's range before the cast, so the \
              exact comparison is the test and the cast loses nothing"
)]
fn number_of_value(value: Option<&JsValue>) -> Option<u32> {
    let number = value?.as_number()?;
    let whole = number.trunc() == number && (0.0..=f64::from(u32::MAX)).contains(&number);
    whole.then_some(number as u32)
}

/// What a container offers besides its children.
const OFFERED: &str = "rawValue, isNull, resolveNode and resolveNodes";

/// `get` of a container.
fn node_get(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    // A trap is called on its handler, and the target is its first argument.
    let target = &args.first().cloned().unwrap_or_default();
    // A symbol names nothing a container offers.
    let Some(name) = args.get(1).and_then(key_name) else {
        return Ok(JsValue::undefined());
    };
    let node = number_of(target, context)?;
    let host = Rc::clone(&run_of(context)?.host);
    match name.as_str() {
        "rawValue" => host
            .value(node)
            .map(js_value)
            .map_err(|why| refuse(format!("rawValue: {why}"), context)),
        "isNull" => host
            .value(node)
            .map(|value| JsValue::from(value == Scalar::Null))
            .map_err(|why| refuse(format!("isNull: {why}"), context)),
        "resolveNode" => Ok(method(context, "resolveNode", resolve_node).into()),
        "resolveNodes" => Ok(method(context, "resolveNodes", resolve_nodes).into()),
        _ => {
            let child = child(&host, node, &name, context)?;
            match child {
                Some(child) => Ok(node_object(child, context)?.into()),
                None => Err(refuse(
                    format!(
                        "{name}: neither a child of the container nor a property this reader's \
                         object model offers a form's JavaScript ({OFFERED})"
                    ),
                    context,
                )),
            }
        }
    }
}

/// The child of `node` called `name`, the first of several (page 115).
fn child(
    host: &Rc<dyn FormHost>,
    node: u32,
    name: &str,
    context: &Context,
) -> JsResult<Option<u32>> {
    if name.len() > MAX_NAME_BYTES {
        return Ok(None);
    }
    let path = [Step {
        name: name.to_owned(),
        occurrence: Occurrence::Same,
    }];
    host.resolve(Some(node), &path)
        .map(|found| found.first().copied())
        .map_err(|why| refuse(format!("{name}: {why}"), context))
}

/// `set` of a container: only its `rawValue`.
fn node_set(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    // A trap is called on its handler, and the target is its first argument.
    let target = &args.first().cloned().unwrap_or_default();
    let name = args.get(1).and_then(key_name).unwrap_or_default();
    if name != "rawValue" {
        return Err(refuse(
            format!(
                "{name}: a property a form's JavaScript may not set here; rawValue is the one it may"
            ),
            context,
        ));
    }
    let node = number_of(target, context)?;
    let value = args.get(2).cloned().unwrap_or_default();
    let value =
        scalar(&value, context).map_err(|why| refuse(format!("rawValue: {why}"), context))?;
    let host = Rc::clone(&run_of(context)?.host);
    host.assign(node, value)
        .map_err(|why| refuse(format!("rawValue: {why}"), context))?;
    Ok(true.into())
}

/// A native method under `name`.
fn method(
    context: &mut Context,
    name: &str,
    body: fn(&JsValue, &[JsValue], &mut Context) -> JsResult<JsValue>,
) -> JsObject {
    super::bridge::function(context, name, NativeFunction::from_fn_ptr(body))
}

/// `get` of `xfa`.
fn xfa_get(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let Some(name) = args.get(1).and_then(key_name) else {
        return Ok(JsValue::undefined());
    };
    match name.as_str() {
        "resolveNode" => Ok(method(context, "resolveNode", resolve_node).into()),
        "resolveNodes" => Ok(method(context, "resolveNodes", resolve_nodes).into()),
        "event" => context.global_object().get(js_string!("$event"), context),
        _ => Err(refuse(
            format!(
                "xfa.{name}: not in the object model this reader offers a form's JavaScript, \
                 which is resolveNode, resolveNodes, event and the form's own containers"
            ),
            context,
        )),
    }
}

/// `set` of `xfa`.
fn xfa_set(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let name = args.get(1).and_then(key_name).unwrap_or_default();
    Err(refuse(
        format!("xfa.{name}: the xfa object is not a script's to set"),
        context,
    ))
}

/// What a `resolveNode` or `resolveNodes` call names: by page 114's search from the script's own
/// container, for `xfa`'s and for that container's own; from any other container, within it.
///
/// XFA 3.3 page 107 gives every node's method the basic object references of page 90 — a path
/// down from that node — and for the relative references of page 108 says to "use the methods of
/// the $xfa object or the current container (which is accessible as the this object)". So
/// `this.resolveNode("Tax")`, and the naked `resolveNode("Tax")` page 413 makes the same call, run
/// the search `xfa.resolveNode("Tax")` runs, and a container a script was handed reads its own
/// children (ADR 9217).
fn resolved(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<Vec<u32>> {
    let from = match this.as_object() {
        Some(object) if this_is_xfa(&object, context) => None,
        _ => {
            let container = this_container(this, context)?;
            (container != run_of(context)?.here).then_some(container)
        }
    };
    let text = args
        .first()
        .and_then(JsValue::as_string)
        .map(|text| text.to_std_string_escaped())
        .ok_or_else(|| {
            refuse(
                "resolveNode takes a SOM expression in a string (XFA 3.3 page 107)".to_owned(),
                context,
            )
        })?;
    let path = som(&text).map_err(|why| refuse(format!("{text}: {why}"), context))?;
    let host = Rc::clone(&run_of(context)?.host);
    host.resolve(from, &path)
        .map_err(|why| refuse(format!("{text}: {why}"), context))
}

/// Whether `object` is `xfa`.
fn this_is_xfa(object: &JsObject, context: &mut Context) -> bool {
    is_global(object, "xfa", context)
}

/// Whether `object` is the global property `name`.
fn is_global(object: &JsObject, name: &str, context: &mut Context) -> bool {
    context
        .global_object()
        .get(js_string!(name), context)
        .ok()
        .and_then(|value| value.as_object())
        .is_some_and(|global| JsObject::equals(&global, object))
}

/// `resolveNode`: the one container a SOM expression names, or null (page 107).
fn resolve_node(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let found = resolved(this, args, context)?;
    match found.as_slice() {
        [] => Ok(JsValue::null()),
        [one] => Ok(node_object(*one, context)?.into()),
        many => Err(refuse(
            format!(
                "the expression names {} containers; resolveNodes is the method for a list (XFA \
                 3.3 page 107)",
                many.len()
            ),
            context,
        )),
    }
}

/// `resolveNodes`: the containers a SOM expression names, in document order, as a list with a
/// `length` and an `item` (page 107).
fn resolve_nodes(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let found = resolved(this, args, context)?;
    let run = run_of(context)?;
    let listed = run.listed.get().saturating_add(found.len());
    if listed > MAX_LISTED {
        return Err(refuse(
            format!("lists of more than {MAX_LISTED} containers in one run"),
            context,
        ));
    }
    run.listed.set(listed);
    let length = found.len();
    let Ok(length) = u32::try_from(length) else {
        return Err(refuse(
            "a list past what a number names".to_owned(),
            context,
        ));
    };
    let index = {
        let mut lists = run.lists.borrow_mut();
        lists.push(found);
        lists.len().saturating_sub(1)
    };
    let list = JsObject::with_object_proto(context.intrinsics());
    run.listed_as.borrow_mut().insert(list.clone(), index);
    list.set(js_string!("length"), JsValue::from(length), false, context)?;
    let item = method(context, "item", list_item);
    list.set(js_string!("item"), item, false, context)?;
    Ok(list.into())
}

/// A list's `item(i)`: its `i`th container, or null past its end.
fn list_item(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let listed = {
        let run = run_of(context)?;
        this.as_object()
            .and_then(|object| run.listed_as.borrow().get(&object).copied())
    };
    let Some(index) = listed else {
        return Err(refuse(
            "a list's item called on something that is not a list".to_owned(),
            context,
        ));
    };
    let at = args
        .first()
        .cloned()
        .unwrap_or_default()
        .to_number(context)?;
    let node = {
        let run = run_of(context)?;
        let lists = run.lists.borrow();
        let list = lists.get(index);
        number_of_value(Some(&JsValue::from(at)))
            .and_then(|at| usize::try_from(at).ok())
            .and_then(|at| list.and_then(|list| list.get(at).copied()))
    };
    match node {
        Some(node) => Ok(node_object(node, context)?.into()),
        None => Ok(JsValue::null()),
    }
}

/// A SOM expression in a string, as the steps a host resolves ([`Step::path`], which an event's
/// `ref` is read by as well).
///
/// # Errors
///
/// [`Step::path`]'s refusal, as the sentence a script is thrown: the part of SOM this reader does
/// not take in a string.
pub fn som(text: &str) -> Result<Vec<Step>, String> {
    Step::path(text).map_err(|error| error.to_string())
}
