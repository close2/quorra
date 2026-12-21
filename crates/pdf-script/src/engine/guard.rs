//! The memory budget, checked before a built-in that an argument can make large runs.
//!
//! Boa has no memory ceiling (RFC 0008 section 5.1's table), so the budget is enforced where a
//! script chooses a size and a built-in honours it in one native call: an array's `length`, read by
//! every `Array.prototype` method that walks it — `new Array(5e6)` sets a length and allocates
//! nothing, and `fill` then allocates five million values in one call the step budget cannot see —
//! the lengths `concat`, `push` and `unshift` produce, the length `Array.from` copies, the string
//! `join` builds, and the strings `repeat`, `padStart` and `padEnd` are asked for. Each original is
//! replaced, before the script runs, by a function that checks the size and then calls it; the
//! original is held only by that function, so a script cannot reach around it.
//!
//! A size over the budget stops the script with an error Boa's own catch handling passes over —
//! an engine error, as its runtime limits are — after the record has noted which budget and what
//! was asked, so that `try { … } catch` cannot turn a refused allocation into a loop of them
//! (ADR 1590).
//!
//! The guards here hold a different budget the same way: `JSON.parse`'s text reaches the parser a
//! script's text reaches, so it is screened for the script's nesting budget first
//! ([`guard_json_parse`], ADR 4391); and three built-ins follow a *value's* nesting by recursing in
//! Rust, where Boa's recursion limit, which counts the script's own calls, does not see them —
//! `JSON.stringify`, `flat` and an array's `join`. Each is held to the same nesting budget by
//! name ([`guard_json_stringify`], [`guard_flat`], and the count `join`'s guard keeps; ADR 9218).

use boa_engine::error::{EngineError, PanicError};
use boa_engine::object::FunctionObjectBuilder;
use boa_engine::property::{PropertyDescriptor, PropertyKey};
use boa_engine::{Context, JsError, JsObject, JsResult, JsString, JsValue, NativeFunction};

use super::State;
use crate::Exceeded;

/// What a guard measures before it calls the original.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Measure {
    /// `this.length`.
    Length,
    /// `this.length` plus the length of every array-like argument.
    Concatenated,
    /// `this.length` plus the number of arguments.
    Appended,
    /// `this.length`, and the string `join` would build with its separator.
    Joined,
    /// The first argument's `length`.
    Copied,
    /// The string `repeat` is asked for: `this.length` times the count.
    Repeated,
    /// The string `padStart` or `padEnd` is asked for: the first argument.
    Padded,
}

/// Replaces every built-in this module guards with its guarded form.
///
/// # Errors
///
/// The engine's, where a prototype refuses a property — which a context just constructed does not.
pub(super) fn install(context: &mut Context) -> JsResult<()> {
    let array = context.intrinsics().constructors().array().constructor();
    let array_prototype = context.intrinsics().constructors().array().prototype();
    let string_prototype = context.intrinsics().constructors().string().prototype();
    for key in array_prototype.own_property_keys(context)? {
        let PropertyKey::String(name) = &key else {
            continue;
        };
        let measure = match name.to_std_string_lossy().as_str() {
            "constructor" => continue,
            "concat" => Measure::Concatenated,
            "push" | "unshift" => Measure::Appended,
            "join" | "toString" | "toLocaleString" => Measure::Joined,
            _ => Measure::Length,
        };
        guard(&array_prototype, key.clone(), measure, context)?;
    }
    guard(
        &array,
        PropertyKey::from(JsString::from("from")),
        Measure::Copied,
        context,
    )?;
    for (name, measure) in [
        ("repeat", Measure::Repeated),
        ("padStart", Measure::Padded),
        ("padEnd", Measure::Padded),
    ] {
        guard(
            &string_prototype,
            PropertyKey::from(JsString::from(name)),
            measure,
            context,
        )?;
    }
    guard_json_parse(context)?;
    // ECMA-262's `IsArray`, which sees an array behind a proxy as one, taken before any script
    // runs so that a script's own `Array.isArray` is never what a guard asks.
    let Some(is_array) = array.get(JsString::from("isArray"), context)?.as_callable() else {
        return Ok(());
    };
    guard_json_stringify(&is_array, context)?;
    guard_flat(&array_prototype, &is_array, context)
}

/// ECMA-262's `IsArray(value)`, asked of the built-in `Array.isArray` the realm started with.
fn is_array(value: &JsValue, is_array: &JsObject, context: &mut Context) -> JsResult<bool> {
    Ok(is_array
        .call(&JsValue::undefined(), std::slice::from_ref(value), context)?
        .to_boolean())
}

/// The nesting budget the guards hold a value to, where a run's budget is in the context.
fn nesting_ceiling(context: &Context) -> Option<u32> {
    State::with(context, |record| record.budget.nesting)
}

/// Defines `function` as `holder[name]`, as the built-in it replaces was defined.
fn replace(
    holder: &JsObject,
    name: &str,
    function: JsObject,
    context: &mut Context,
) -> JsResult<()> {
    holder.define_property_or_throw(
        PropertyKey::from(JsString::from(name)),
        PropertyDescriptor::builder()
            .value(function)
            .writable(true)
            .enumerable(false)
            .configurable(true)
            .build(),
        context,
    )?;
    Ok(())
}

/// Replaces `JSON.stringify` with one that follows how deep the value it serialises nests.
///
/// ECMA-262's `SerializeJSONProperty` (section 25.5.2.2) calls the replacer function with the
/// holder as `this` for every property, before it serialises that property's value, so the
/// replacer sees every container the serialisation enters, in the order it enters them. Boa 0.22
/// recurses in Rust for each nested object and array and counts none of it, so a value built in a
/// loop to a depth of a hundred thousand overflowed the stack: a lost worker, or an aborted process
/// for the in-process engine (review 2487's H04). The guard therefore always passes a replacer
/// function of its own, which keeps the chain of holders it is inside and stops the run by name
/// once that chain is longer than the nesting budget; the script's own replacer, where it gave
/// one, is called from it with the same `this` and arguments, so what it sees is unchanged.
///
/// A replacer that is an array is a property list (step 4.b): it decides which keys of an object
/// are serialised and in what order. A replacer function cannot reorder keys, so for that case the
/// guard's function returns, in place of each object that is not an array, a plain object holding
/// the listed keys in the list's order, each read with `Get` as step 2 of `SerializeJSONObject`
/// reads it. What a script can observe differs in two ways, each argued in ADR 9218: every listed
/// key of an object is read before the first of them is serialised, not each just before its own,
/// so a getter's side effects are ordered against its siblings' and not against their
/// descendants'; and a listed key that is an array index comes out first, in index order, as an
/// ordinary object enumerates its own keys.
fn guard_json_stringify(is_array: &JsObject, context: &mut Context) -> JsResult<()> {
    let json = context.intrinsics().objects().json();
    let Some(original) = json
        .get(JsString::from("stringify"), context)?
        .as_callable()
    else {
        return Ok(());
    };
    let guarded = FunctionObjectBuilder::new(
        context.realm(),
        NativeFunction::from_copy_closure_with_captures(
            |this, arguments, (original, is_array): &(JsObject, JsObject), context| {
                let argument = |index: usize| arguments.get(index).cloned().unwrap_or_default();
                let Some(ceiling) = nesting_ceiling(context) else {
                    return original.call(this, arguments, context);
                };
                let replacer = argument(1);
                let list = property_list(&replacer, is_array, context)?;
                let given = replacer.as_callable().filter(|_| list.is_none());
                let tracker = holder_tracker(ceiling, given, list, is_array.clone(), context);
                original.call(this, &[argument(0), tracker.into(), argument(2)], context)
            },
            (original, is_array.clone()),
        ),
    )
    .name(JsString::from("stringify"))
    .length(3)
    .build();
    replace(&json, "stringify", guarded.into(), context)
}

/// ECMA-262 section 25.5.2.1 step 4.b's property list, where `replacer` is an array: each element
/// that is a string, a number, or a `String` or `Number` object, as a string, each once.
fn property_list(
    replacer: &JsValue,
    is_array_fn: &JsObject,
    context: &mut Context,
) -> JsResult<Option<Vec<JsString>>> {
    let Some(array) = replacer.as_object() else {
        return Ok(None);
    };
    if !is_array(replacer, is_array_fn, context)? {
        return Ok(None);
    }
    let length = length_of(replacer, context)?;
    let mut list: Vec<JsString> = Vec::new();
    for index in 0..length {
        let value = array.get(index, context)?;
        let wrapped = value
            .as_object()
            .is_some_and(|object| object.is::<JsString>() || object.is::<f64>());
        if !(value.is_string() || value.is_number() || wrapped) {
            continue;
        }
        let item = value.to_string(context)?;
        if !list.contains(&item) {
            list.push(item);
        }
    }
    Ok(Some(list))
}

/// The chain of holders a serialisation is inside, from the wrapper object down to the one being
/// serialised, and the object the replacer last returned, which becomes the next holder where the
/// serialisation enters it. A pair rather than a struct of its own because the collector's derive
/// names a crate this one does not link by name, and the pair is traced as it stands.
type Holders = (Vec<JsObject>, Option<JsObject>);

/// The replacer function the guarded `JSON.stringify` passes: it tracks the chain of holders,
/// stops past `ceiling`, calls `given` and applies `list` (see [`guard_json_stringify`]).
fn holder_tracker(
    ceiling: u32,
    given: Option<JsObject>,
    list: Option<Vec<JsString>>,
    is_array_fn: JsObject,
    context: &mut Context,
) -> JsObject {
    let captures = (
        boa_engine::gc::GcRefCell::new(Holders::default()),
        given,
        list.map(|keys| keys.into_iter().map(JsValue::from).collect::<Vec<_>>()),
        is_array_fn,
    );
    FunctionObjectBuilder::new(
        context.realm(),
        NativeFunction::from_copy_closure_with_captures(
            move |this, arguments, (holders, given, list, is_array_fn), context| {
                let Some(holder) = this.as_object() else {
                    return Ok(arguments.get(1).cloned().unwrap_or_default());
                };
                let depth = {
                    let mut holders = holders.borrow_mut();
                    let (chain, returned) = &mut *holders;
                    if returned
                        .as_ref()
                        .is_some_and(|returned| JsObject::equals(returned, &holder))
                    {
                        chain.push(holder);
                    } else {
                        while chain
                            .last()
                            .is_some_and(|top| !JsObject::equals(top, &holder))
                        {
                            chain.pop();
                        }
                        if chain.is_empty() {
                            chain.push(holder);
                        }
                    }
                    chain.len()
                };
                if depth > usize::try_from(ceiling).unwrap_or(usize::MAX) {
                    return Err(stop(Exceeded::Nesting(ceiling), context));
                }
                let mut value = match given {
                    Some(given) => given.call(this, arguments, context)?,
                    None => arguments.get(1).cloned().unwrap_or_default(),
                };
                if let (Some(list), Some(object)) = (list, value.as_object())
                    && !is_array(&value, is_array_fn, context)?
                    && !object.is_callable()
                {
                    let listed = JsObject::with_object_proto(context.intrinsics());
                    for key in list {
                        let key = key.to_string(context)?;
                        let read = object.get(key.clone(), context)?;
                        listed.create_data_property_or_throw(key, read, context)?;
                    }
                    value = listed.into();
                }
                holders.borrow_mut().1 = value.as_object();
                Ok(value)
            },
            captures,
        ),
    )
    .name(JsString::from(""))
    .length(2)
    .build()
    .into()
}

/// Replaces `Array.prototype.flat` with one that does not follow an array's nesting past the
/// budget.
///
/// ECMA-262's `FlattenIntoArray` (section 23.1.3.13.1) recurses once per level of arrays inside
/// arrays, to the depth asked, and Boa 0.22 recurses in Rust without counting it, so
/// `flat(Infinity)` on an array nested a hundred thousand deep overflowed the stack (review 2487's
/// H04). A depth past the budget is asked of the original as the budget itself, which flattens
/// every level the budget reaches exactly as the deeper call would: at a level above the last,
/// either depth descends into every array element. If what comes back still holds an array, the
/// deeper call would have descended into it, past the budget, and the run stops by name; if it
/// holds none, a deeper call would have found nothing more to do, and the result is its result.
/// Reading whether each element is an array is `IsArray`, which runs no script.
fn guard_flat(
    array_prototype: &JsObject,
    is_array_fn: &JsObject,
    context: &mut Context,
) -> JsResult<()> {
    let Some(original) = array_prototype
        .get(JsString::from("flat"), context)?
        .as_callable()
    else {
        return Ok(());
    };
    let guarded = FunctionObjectBuilder::new(
        context.realm(),
        NativeFunction::from_copy_closure_with_captures(
            |this, arguments, (original, is_array_fn): &(JsObject, JsObject), context| {
                let Some(ceiling) = nesting_ceiling(context) else {
                    return original.call(this, arguments, context);
                };
                // Step 3's depth: 1 when absent, otherwise `ToIntegerOrInfinity`, read once here.
                let asked = match arguments.first() {
                    None => 1.0,
                    Some(depth) if depth.is_undefined() => 1.0,
                    Some(depth) => depth.to_number(context)?,
                };
                if asked.is_nan() || asked <= f64::from(ceiling) {
                    let mut passed = vec![JsValue::from(asked)];
                    passed.extend(arguments.iter().skip(1).cloned());
                    return original.call(this, &passed, context);
                }
                let flattened = original.call(this, &[JsValue::from(ceiling)], context)?;
                if let Some(result) = flattened.as_object() {
                    for index in 0..length_of(&flattened, context)? {
                        if is_array(&result.get(index, context)?, is_array_fn, context)? {
                            return Err(stop(Exceeded::Nesting(ceiling), context));
                        }
                    }
                }
                Ok(flattened)
            },
            (original, is_array_fn.clone()),
        ),
    )
    .name(JsString::from("flat"))
    .length(0)
    .build();
    replace(array_prototype, "flat", guarded.into(), context)
}

/// Replaces `JSON.parse` with a function that screens its text's nesting first.
///
/// Boa 0.22 parses a JSON text by wrapping it as a script and running it through the parser a
/// script's own text goes through, which recurses once per nested bracket; the realm's
/// `ensure_can_compile_strings`, which screens `eval` and `Function`, is not asked for it. What
/// stops a deep text today is the parser's own count against the recursion limit, which ends the
/// run as a `SyntaxError` — a budget reported as a malformed text, and one a `catch` takes (review
/// 2483's J05, ADR 4391). The text is screened here instead, against the nesting budget a script's
/// own text is held to, and a text past it stops the run by name, as the memory guards above stop
/// it. Only brackets outside JSON's strings count ([`json_nesting`]): a string of parentheses is
/// one value, not a nesting. The text is converted to a string once, and that string is what the
/// original parses, so a `toString` a script supplied runs once, as ECMA-262's `JSON.parse` runs
/// it.
fn guard_json_parse(context: &mut Context) -> JsResult<()> {
    let json = context.intrinsics().objects().json();
    let key = PropertyKey::from(JsString::from("parse"));
    let Some(original) = json.get(key.clone(), context)?.as_callable() else {
        return Ok(());
    };
    let guarded = FunctionObjectBuilder::new(
        context.realm(),
        NativeFunction::from_copy_closure_with_captures(
            |this, arguments, original: &JsObject, context| {
                let text = arguments
                    .first()
                    .cloned()
                    .unwrap_or_default()
                    .to_string(context)?;
                if let Some(ceiling) = State::with(context, |record| record.budget.nesting)
                    && json_nesting(&text.to_std_string_lossy())
                        > usize::try_from(ceiling).unwrap_or(usize::MAX)
                {
                    return Err(stop(Exceeded::Nesting(ceiling), context));
                }
                let mut passed = vec![JsValue::from(text)];
                passed.extend(arguments.iter().skip(1).cloned());
                original.call(this, &passed, context)
            },
            original,
        ),
    )
    .name(JsString::from("parse"))
    .length(2)
    .build();
    json.define_property_or_throw(
        key,
        PropertyDescriptor::builder()
            .value(guarded)
            .writable(true)
            .enumerable(false)
            .configurable(true)
            .build(),
        context,
    )?;
    Ok(())
}

/// The deepest a JSON text's arrays and objects nest: ECMA-404's `[` and `{` outside its strings,
/// whose only escape that can hide a quotation mark is `\"`.
///
/// A malformed text is counted as far as it goes; the parser then says what is wrong with it.
fn json_nesting(text: &str) -> usize {
    let (mut depth, mut deepest) = (0_usize, 0_usize);
    let (mut in_string, mut escaped) = (false, false);
    for byte in text.bytes() {
        if in_string {
            match byte {
                _ if escaped => escaped = false,
                b'\\' => escaped = true,
                b'"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'[' | b'{' => {
                depth = depth.saturating_add(1);
                deepest = deepest.max(depth);
            }
            b']' | b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    deepest
}

/// Replaces `holder[key]`, where it is a function, with one that measures first.
fn guard(
    holder: &JsObject,
    key: PropertyKey,
    measure: Measure,
    context: &mut Context,
) -> JsResult<()> {
    let original = holder.get(key.clone(), context)?;
    let Some(original) = original.as_callable() else {
        return Ok(());
    };
    let length = original
        .get(JsString::from("length"), context)?
        .to_u32(context)?;
    let length = usize::try_from(length).unwrap_or(usize::MAX);
    let name = match &key {
        PropertyKey::String(name) => name.clone(),
        PropertyKey::Symbol(_) | PropertyKey::Index(_) => JsString::from(""),
    };
    let counted = nests(measure, &name);
    let guarded = FunctionObjectBuilder::new(
        context.realm(),
        NativeFunction::from_copy_closure_with_captures(
            move |this, arguments, original: &JsObject, context| {
                check(measure, this, arguments, context)?;
                if !counted {
                    return original.call(this, arguments, context);
                }
                // `join` and `toLocaleString` convert each element by calling its own method,
                // which for an array element is this guard again: the count of calls under way is
                // how deep the arrays have been followed (ADR 9218).
                let entered = State::with(context, |record| {
                    record.joining = record.joining.saturating_add(1);
                    (record.joining, record.budget.nesting)
                });
                if let Some((joining, ceiling)) = entered
                    && joining > ceiling
                {
                    leave_join(context);
                    return Err(stop(Exceeded::Nesting(ceiling), context));
                }
                let result = original.call(this, arguments, context);
                if entered.is_some() {
                    leave_join(context);
                }
                result
            },
            original,
        ),
    )
    .name(name)
    .length(length)
    .build();
    holder.define_property_or_throw(
        key,
        PropertyDescriptor::builder()
            .value(guarded)
            .writable(true)
            .enumerable(false)
            .configurable(true)
            .build(),
        context,
    )?;
    Ok(())
}

/// Whether the guard of the built-in `name` counts how deep its calls nest: `join` and
/// `toLocaleString`, each of which converts an array element by calling the element's own. An
/// array's `toString` calls `join` and is counted there.
///
/// The name is made text only behind the measure, so three of the realm's forty-odd guards pay for
/// it: made for every guard, the conversion cost the script stage's first run on `opt_demo.pdf`
/// 14.6 thousand instructions, 1474.3 thousand against 1459.7 with it made here, and the
/// `launch_path` band ends at 1464 (ADR 9456). The comparison stays a Rust string's, which is
/// exact; Boa's own `JsStr == str` does not compare lengths on a two-byte string.
fn nests(measure: Measure, name: &JsString) -> bool {
    measure == Measure::Joined
        && matches!(
            name.to_std_string_lossy().as_str(),
            "join" | "toLocaleString"
        )
}

/// Ends one counted `join` or `toLocaleString` call.
fn leave_join(context: &Context) {
    State::with(context, |record| {
        record.joining = record.joining.saturating_sub(1);
    });
}

/// Checks one call against the budget, recording and stopping where it is over.
fn check(
    measure: Measure,
    this: &JsValue,
    arguments: &[JsValue],
    context: &mut Context,
) -> JsResult<()> {
    let Some((elements, units, loops)) = State::with(context, |record| {
        (
            record.budget.elements,
            record.budget.string_units,
            record.budget.loop_iterations,
        )
    }) else {
        return Ok(());
    };
    let argument = |index: usize| arguments.get(index).cloned().unwrap_or_default();
    match measure {
        Measure::Length => within_elements(length_of(this, context)?, elements, context),
        Measure::Appended => within_elements(
            length_of(this, context)?
                .saturating_add(u64::try_from(arguments.len()).unwrap_or(u64::MAX)),
            elements,
            context,
        ),
        Measure::Concatenated => {
            let mut total = length_of(this, context)?;
            for value in arguments {
                total = total.saturating_add(if value.is_object() {
                    length_of(value, context)?
                } else {
                    1
                });
            }
            within_elements(total, elements, context)
        }
        Measure::Joined => {
            let length = length_of(this, context)?;
            within_elements(length, elements, context)?;
            let separator = match argument(0) {
                value if value.is_undefined() => 1,
                value => u64::try_from(value.to_string(context)?.len()).unwrap_or(u64::MAX),
            };
            within_units(length.saturating_mul(separator), units, context)
        }
        Measure::Copied => {
            let source = argument(0);
            if source.is_object() {
                within_elements(length_of(&source, context)?, elements, context)
            } else {
                Ok(())
            }
        }
        Measure::Repeated => {
            if this.is_null_or_undefined() {
                return Ok(());
            }
            let length = u64::try_from(this.to_string(context)?.len()).unwrap_or(u64::MAX);
            let count = argument(0).to_length(context)?;
            within_units(length.saturating_mul(count), units, context)?;
            // Boa charges each repetition to the loop-iteration limit, and reserves room for every
            // repetition before it charges the first: `'x'.repeat(16777216)` asked for 384 MiB of
            // that room and was then stopped at its 100 001st (ADR 1609). A count past the limit
            // is stopped here instead, before the reservation, with the limit Boa would have named.
            if length > 0 && count > loops {
                return Err(stop(Exceeded::LoopIterations(loops), context));
            }
            Ok(())
        }
        Measure::Padded => within_units(argument(0).to_length(context)?, units, context),
    }
}

/// ECMA-262's `LengthOfArrayLike` of `value`, or zero where it is not an object: the original then
/// says what is wrong with it.
fn length_of(value: &JsValue, context: &mut Context) -> JsResult<u64> {
    if value.is_null_or_undefined() {
        return Ok(0);
    }
    let object = value.to_object(context)?;
    object
        .get(JsString::from("length"), context)?
        .to_length(context)
}

/// Stops the script where `asked` elements are over `ceiling`.
fn within_elements(asked: u64, ceiling: u64, context: &mut Context) -> JsResult<()> {
    if asked > ceiling {
        return Err(stop(Exceeded::Elements { asked, ceiling }, context));
    }
    Ok(())
}

/// Stops the script where a native of the bridge would build a string of `asked` code units, over
/// the run's string budget.
///
/// For a native whose output can be longer than its arguments — `util.printd`'s picture writes a
/// month's name for `mmmm` — checked before it builds anything, as the guards above check a
/// built-in (ADR 1615).
pub(super) fn string_units(asked: u64, context: &mut Context) -> JsResult<()> {
    let Some(ceiling) = State::with(context, |record| record.budget.string_units) else {
        return Ok(());
    };
    within_units(asked, ceiling, context)
}

/// Stops the script where `asked` code units are over `ceiling`.
fn within_units(asked: u64, ceiling: u64, context: &mut Context) -> JsResult<()> {
    if asked > ceiling {
        return Err(stop(Exceeded::StringUnits { asked, ceiling }, context));
    }
    Ok(())
}

/// Records `exceeded` and answers the error that ends the run.
fn stop(exceeded: Exceeded, context: &Context) -> JsError {
    let sentence = exceeded.sentence();
    State::with(context, |record| {
        record.exceeded.get_or_insert(exceeded);
    });
    // Boa's engine errors are the ones its catch handling passes over, and of the two kinds a
    // host can construct, a panic error is the one that carries a sentence.
    EngineError::Panic(PanicError::new(sentence)).into()
}
