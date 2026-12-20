//! The scripts that would change what a generated page shows had they run: each container in the
//! Form DOM whose `initialize` or `docReady` script sets a `presence` (A2569, ADR 8854).
//!
//! Page one is generated at the reader's level, and at the default, `off`, no script runs
//! (`doc/todo/78` section 5), so every `presence` stays the template's. XFA 3.3 page 408 says the
//! property "may be altered on-the-fly by scripting", and the two events this module reads fire
//! before the page is first shown: page 390's `initialize` "fires after data binding is complete",
//! and page 388's `docReady` "fires before the document is rendered but after data binding". A form
//! that hides or shows its parts from either draws, without scripts, a page its producer did not
//! mean anyone to read; the window then shows the producer's page and says which script held the
//! generated one back ([`super::switch::shown`]).
//!
//! **What "sets a presence" is here is a reading of the script's text, not a run of it.** Running
//! a script the reader's level withholds, to see what it would do, is the thing the level forbids.
//! A script sets a presence where its text, comments aside, assigns to a property named `presence`:
//! the word, not part of a longer name, then `=` that is not `==` (JavaScript's and `FormCalc`'s
//! assignment, the `FormCalc` grammar on page 1060 and ECMA-262's). That reading errs toward the
//! producer's page: an assignment in a branch that would not run still holds the page back.
//!
//! **A call into a named script object is followed by name** (ADR 8894). Page 376 lets a
//! subform's `variables` "define named script objects", whose methods a script calls as
//! `object.method()`; a script that sets no presence itself may call one that does. Where a
//! script's text calls `name.function(`, the script object of that name in scope — on the
//! script's container or the nearest container above it that holds one (the `variables` object is
//! transparent, page 95, and a name is looked for up the ancestors, page 375), in the script's own
//! language (page 377) — is read the same way: the function's text, found by its declaration
//! (JavaScript's `function name(`, `FormCalc`'s `func name(` … `endfunc`, page 1066), comments
//! removed, and every call that text makes in turn, each function once. A fully qualified call
//! whose object is in no container above is matched by name anywhere in the template, and an
//! object whose text declares no function of that name is read whole: both err toward the
//! producer's page, as the reading above does. Nothing is run.
//!
//! **An object reached through a name bound to it, or by `resolveNode`, is followed the same way**
//! (ADR 8935), where the text decides which object it is. `resolveNode` given a literal SOM
//! expression returns the object the expression names (page 107), so the call is read as though the
//! literal's path were written in its place (`nodes_resolved`); a name a statement binds to a
//! path of names (`var u = Utils`, page 1065's `var` in `FormCalc`) stands for the object the
//! path ends at (`bindings`). A `resolveNode` given anything but a literal names its object only
//! when the script runs, which is what the level forbids, so it is followed nowhere.

use xfa_form::merge::FormDom;
use xfa_form::template::{Language, Performs, Script, ScriptObject, Template};

/// A container whose `initialize` or `docReady` script sets a presence, which the reader's level
/// did not let run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scripted {
    /// The container, by its template name, or by its class where it has none.
    pub container: String,
    /// The event the script belongs to: `initialize` or `docReady`.
    pub activity: &'static str,
}

impl Scripted {
    /// The sentence the window says of it.
    #[must_use]
    pub fn reason(&self) -> String {
        format!(
            "{}'s {} script sets a presence (XFA 3.3 page 408), and the reader's level does not \
             run the form's scripts, so the page the form generates without them is not the page \
             its producer meant to be read; the page its producer wrote is shown",
            self.container, self.activity
        )
    }
}

/// The two events that fire before page one is shown, pages 390 and 388.
const BEFORE_SHOWN: [&str; 2] = ["initialize", "docReady"];

/// Every container in `form` whose `initialize` or `docReady` script sets a presence, each
/// container and event once, in the Form DOM's order.
#[must_use]
pub fn presence_scripts(template: &Template, form: &FormDom) -> Vec<Scripted> {
    let mut found: Vec<(usize, &'static str)> = Vec::new();
    for at in 0..form.len() {
        let Some(node) = form.node(at) else {
            continue;
        };
        let Some(container) = template.get(node.template) else {
            continue;
        };
        for event in &container.events {
            let Some(&activity) = BEFORE_SHOWN
                .iter()
                .find(|&&activity| activity == event.activity)
            else {
                continue;
            };
            let Performs::Script(script) = &event.performs else {
                continue;
            };
            if reaches_presence(template, node.template, script)
                && !found.contains(&(node.template, activity))
            {
                found.push((node.template, activity));
            }
        }
    }
    found
        .into_iter()
        .filter_map(|(at, activity)| {
            let container = template.get(at)?;
            Some(Scripted {
                // not a repair: a container the template names nothing is said by its class.
                container: container
                    .name
                    .clone()
                    .unwrap_or_else(|| format!("unnamed {}", container.class.name())),
                activity,
            })
        })
        .collect()
}

/// Whether `script`'s text, its comments removed, assigns to a property named `presence`.
#[cfg(test)]
fn sets_presence(script: &Script) -> bool {
    assigns_presence(&uncommented(&script.text, &script.language))
}

/// Whether `script`, a script of the container at `holder`, assigns to a presence, itself or
/// through a function of a named script object it calls, followed by name as the module says.
fn reaches_presence(template: &Template, holder: usize, script: &Script) -> bool {
    let code = uncommented(&script.text, &script.language);
    let mut followed = Vec::new();
    reaches(
        template,
        holder,
        &script.language,
        &code,
        None,
        &mut followed,
    )
}

/// A function of a script object, by the container holding the object, the object's place among
/// its script objects, and the function's name: each is followed once.
type Followed = (usize, usize, String);

/// Whether `code`, uncommented text in `language` read in the scope of the container at
/// `holder`, assigns to a presence or calls a function that does. `own` is the script object
/// `code` belongs to, by its holder and place, where it belongs to one: its functions may be called
/// by their bare names, or through `this`.
fn reaches(
    template: &Template,
    holder: usize,
    language: &Language,
    code: &str,
    own: Option<(usize, usize)>,
    followed: &mut Vec<Followed>,
) -> bool {
    let code = nodes_resolved(code);
    if assigns_presence(&code) {
        return true;
    }
    let bound = bindings(&code);
    for call in calls(&code) {
        let targets: Vec<(usize, usize)> = match call.object {
            None | Some("this") => own.into_iter().collect(),
            Some(name) => {
                let through: Vec<(&str, bool)> = bound
                    .iter()
                    .filter(|binding| binding.name == name)
                    .map(|binding| (binding.object, binding.qualified))
                    .collect();
                let named = if through.is_empty() {
                    vec![(name, call.qualified)]
                } else {
                    through
                };
                named
                    .into_iter()
                    .filter_map(|(object, qualified)| {
                        object_in_scope(template, holder, object, language, qualified)
                    })
                    .collect()
            }
        };
        for (at, place) in targets {
            if follows(template, (at, place), language, &call, followed) {
                return true;
            }
        }
    }
    false
}

/// Whether the call `call`, into the script object at `place` among the script objects of the
/// container at `at`, reaches a presence: the function's text read as [`reaches`] reads a
/// script's, each function once.
fn follows(
    template: &Template,
    (at, place): (usize, usize),
    language: &Language,
    call: &Call<'_>,
    followed: &mut Vec<Followed>,
) -> bool {
    let Some(object) = template
        .get(at)
        .and_then(|container| container.script_objects.get(place))
    else {
        return false;
    };
    if matches!(call.object, None | Some("this")) && !declares(object, call.function) {
        // A call through `this` or by a bare name is a function of the object only where the
        // object declares one of that name.
        return false;
    }
    let key = (at, place, call.function.to_owned());
    if followed.contains(&key) {
        return false;
    }
    followed.push(key);
    let object_code = uncommented(&object.script.text, &object.script.language);
    // not a repair: an object that declares no function of the name is read whole, which
    //   errs toward the producer's page (the module says so).
    let body = function_in(&object_code, call.function, language)
        .unwrap_or(object_code.as_str())
        .to_owned();
    reaches(template, at, language, &body, Some((at, place)), followed)
}

/// A call a script's text makes: `object.function(`, or a bare `function(`.
struct Call<'code> {
    /// The name before the dot, where there is one.
    object: Option<&'code str>,
    /// Whether the object's name is itself reached through a dot (`xfa.form.form1.foo.sum(`).
    qualified: bool,
    /// The function's name.
    function: &'code str,
}

/// Every call `code` makes, in order.
fn calls(code: &str) -> Vec<Call<'_>> {
    let bytes = code.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    let mut previous: Option<(&str, bool)> = None;
    while let Some(&byte) = bytes.get(at) {
        if !identifier(byte) || byte.is_ascii_digit() {
            if !byte.is_ascii_whitespace() && byte != b'.' {
                previous = None;
            }
            at = at.saturating_add(1);
            continue;
        }
        let start = at;
        while bytes.get(at).copied().is_some_and(identifier) {
            at = at.saturating_add(1);
        }
        // not a repair: `start..at` spans identifier bytes, which are ASCII, inside `code`.
        let name = code.get(start..at).unwrap_or_default();
        let after = skip_space(bytes, at);
        let dotted_before = previous_byte(bytes, start) == Some(b'.');
        match bytes.get(after).copied() {
            Some(b'(') => {
                let object = previous.filter(|_| dotted_before);
                found.push(Call {
                    object: object.map(|(object, _)| object),
                    qualified: object.is_some_and(|(_, qualified)| qualified),
                    function: name,
                });
                previous = None;
            }
            Some(b'.') => previous = Some((name, dotted_before)),
            _ => previous = None,
        }
        at = after;
    }
    found
}

/// `code` with each `resolveNode` call whose argument is a string literal written as the
/// object the literal names, the receiver it is called on taken with it: `xfa.resolveNode("Utils")`
/// becomes `Utils`, and `xfa.resolveNode("$form.form1.#variables[0].Utils")` becomes
/// `$form.form1.Utils`. A SOM expression passed to `resolveNode` is evaluated to the object it
/// names (XFA 3.3 page 107), a script object is named as a child of its subform because the
/// `variables` object is transparent (pages 95 and 375), and indexes and class references
/// (`#variables[0]`) name no other object on the way. The written path is read as any other
/// reference: one name by the scope rule of [`object_in_scope`], more qualified. Called on a node
/// other than `xfa`, `$xfa`, `this` or `$`, the expression is resolved from that node (page 107
/// gives every node of every XFA DOM a `resolveNode()` method), which the text names only by a
/// reference of its own, so one name is written qualified, `$.name`. An argument that
/// is not a literal decides its object only when the script runs, so it is left as written and
/// followed nowhere.
fn nodes_resolved(code: &str) -> String {
    let bytes = code.as_bytes();
    let mut written = String::with_capacity(code.len());
    let mut copied = 0;
    for (start, word) in words(code) {
        if word != "resolveNode" || start < copied {
            continue;
        }
        let Some((path, end)) = literal_argument(code, start.saturating_add(word.len())) else {
            continue;
        };
        // The receiver: the dotted names the call is made on, back to where they begin.
        let mut from = start;
        if previous_byte(bytes, start) == Some(b'.') {
            while from > copied
                && from
                    .checked_sub(1)
                    .and_then(|at| bytes.get(at))
                    .is_some_and(|&byte| identifier(byte) || byte == b'.')
            {
                from = from.saturating_sub(1);
            }
        }
        // not a repair: `from..start` and `copied..from` lie inside `code`, at byte boundaries of
        //   ASCII names.
        let receiver = code
            .get(from..start)
            .unwrap_or_default()
            .trim_end_matches('.');
        written.push_str(code.get(copied..from).unwrap_or_default());
        if !matches!(receiver, "" | "xfa" | "$xfa" | "this" | "$") && !path.contains('.') {
            // Resolved from another node, which the text names only by a reference of its own:
            // the one name is qualified, and so matched anywhere it is in no scope.
            written.push_str("$.");
        }
        written.push_str(&path);
        copied = end;
    }
    // not a repair: `copied` is the end of a call found inside `code`, or zero.
    written.push_str(code.get(copied..).unwrap_or_default());
    written
}

/// The object path the string literal that is the only argument of a call whose name ends at
/// `at` names, and where the call ends: each name of the SOM expression in order, indexes and
/// class references left out, where its last name is a name.
fn literal_argument(code: &str, at: usize) -> Option<(String, usize)> {
    let bytes = code.as_bytes();
    let open = skip_space(bytes, at);
    if bytes.get(open) != Some(&b'(') {
        return None;
    }
    let quote_at = skip_space(bytes, open.saturating_add(1));
    let quote = bytes
        .get(quote_at)
        .copied()
        .filter(|&q| q == b'"' || q == b'\'')?;
    let body = quote_at.saturating_add(1);
    let length = code.get(body..)?.bytes().position(|byte| byte == quote)?;
    let literal = code.get(body..body.saturating_add(length))?;
    let close = skip_space(bytes, body.saturating_add(length).saturating_add(1));
    if bytes.get(close) != Some(&b')') {
        return None;
    }
    // not a repair: `split` always yields a first piece, the name before any index.
    let names: Vec<&str> = literal
        .split('.')
        .map(|name| name.split('[').next().unwrap_or_default().trim())
        .filter(|name| !name.is_empty() && !name.starts_with('#'))
        .collect();
    let last = names.last()?;
    if !last.bytes().all(identifier) || last.bytes().next().is_some_and(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((names.join("."), close.saturating_add(1)))
}

/// A name a script's text binds to a path of names, as `var u = Utils` or `u = form1.Utils`
/// does: a call made through the name is a call into the object the path ends at.
struct Binding<'code> {
    /// The name bound.
    name: &'code str,
    /// The path's last name.
    object: &'code str,
    /// Whether the path has more than one name.
    qualified: bool,
}

/// Every binding `code` makes: a name, not reached through a dot, then `=` that is no
/// comparison, then a path of names and nothing more before the statement ends (`;`, `,`, a
/// line's end or the text's). JavaScript's `var`, `let` and `const` and `FormCalc`'s `var` (page
/// 1065) declare such a name; an assignment without them binds it the same way. Every binding
/// of a name is kept, not only the last before a call, which errs toward the producer's page as
/// the module's other readings do.
fn bindings(code: &str) -> Vec<Binding<'_>> {
    let bytes = code.as_bytes();
    let mut found = Vec::new();
    for (start, name) in words(code) {
        if previous_byte(bytes, start) == Some(b'.') {
            continue;
        }
        let equals = skip_space(bytes, start.saturating_add(name.len()));
        let next = bytes.get(equals.saturating_add(1)).copied();
        if bytes.get(equals) != Some(&b'=') || matches!(next, Some(b'=' | b'>')) {
            continue;
        }
        let path_at = skip_space(bytes, equals.saturating_add(1));
        // not a repair: a path that runs to the text's end ends there.
        let length = code
            .get(path_at..)
            .unwrap_or_default()
            .bytes()
            .position(|byte| !(identifier(byte) || byte == b'.'))
            .unwrap_or(code.len().saturating_sub(path_at));
        let Some(path) = code.get(path_at..path_at.saturating_add(length)) else {
            continue;
        };
        let mut after = path_at.saturating_add(length);
        while bytes
            .get(after)
            .is_some_and(|&byte| byte == b' ' || byte == b'\t')
        {
            after = after.saturating_add(1);
        }
        let ends = bytes
            .get(after)
            .is_none_or(|&byte| matches!(byte, b';' | b',' | b'\n' | b'\r'));
        let names: Vec<&str> = path.split('.').collect();
        let of_names = !names.is_empty()
            && names.iter().all(|name| {
                name.bytes()
                    .next()
                    .is_some_and(|byte| !byte.is_ascii_digit())
            });
        if let (true, true, Some(&object)) = (ends, of_names, names.last()) {
            found.push(Binding {
                name,
                object,
                qualified: names.len() > 1,
            });
        }
    }
    found
}

/// The first position at or after `at` that is not white space.
fn skip_space(bytes: &[u8], mut at: usize) -> usize {
    while bytes
        .get(at)
        .copied()
        .is_some_and(|byte| byte.is_ascii_whitespace())
    {
        at = at.saturating_add(1);
    }
    at
}

/// The byte before `at` that is not white space, where there is one.
fn previous_byte(bytes: &[u8], at: usize) -> Option<u8> {
    bytes
        .get(..at)?
        .iter()
        .rev()
        .copied()
        .find(|byte| !byte.is_ascii_whitespace())
}

/// The script object named `name` in `language` that a script of the container at `from` reaches:
/// the first container, from `from` up its ancestors, that holds one (pages 95, 375 and 377). A
/// `qualified` name found above no container is looked for in every container.
fn object_in_scope(
    template: &Template,
    from: usize,
    name: &str,
    language: &Language,
    qualified: bool,
) -> Option<(usize, usize)> {
    let held = |at: usize| {
        let container = template.get(at)?;
        let place = container
            .script_objects
            .iter()
            .position(|object| object.name == name && object.script.language == *language)?;
        Some((at, place))
    };
    let mut at = Some(from);
    // A parent chain is never longer than the containers the template holds.
    for _ in 0..=template.container_count() {
        let here = at?;
        if let Some(found) = held(here) {
            return Some(found);
        }
        at = template.get(here).and_then(|container| container.parent);
    }
    if qualified {
        return (0..template.container_count()).find_map(held);
    }
    None
}

/// Whether `object` declares a function named `name`.
fn declares(object: &ScriptObject, name: &str) -> bool {
    let code = uncommented(&object.script.text, &object.script.language);
    function_in(&code, name, &object.script.language).is_some()
}

/// The body of the function `name` that `code`, uncommented text in `language`, declares:
/// JavaScript's `function name(…) { … }` or `name = function`, to its matching brace, or
/// `FormCalc`'s `func name(…) do … endfunc` (pages 1060 and 1066), whose keywords are
/// case-insensitive (page 1057). Page 1075 says function names are case-insensitive of the
/// built-in functions only; a user function's name is matched the same way, which finds more and
/// so errs toward the producer's page. A body whose end is not found runs to the text's end.
fn function_in<'code>(code: &'code str, name: &str, language: &Language) -> Option<&'code str> {
    match language {
        Language::JavaScript => {
            let start = words(code).find_map(|(at, word)| {
                let after = skip_space(code.as_bytes(), at.saturating_add(word.len()));
                let declares = (word == "function"
                    && next_word(code, after).is_some_and(|next| next == name))
                    || (word == name
                        && matches!(code.as_bytes().get(after).copied(), Some(b'=' | b':'))
                        && next_word(code, skip_space(code.as_bytes(), after.saturating_add(1)))
                            .is_some_and(|next| next == "function"));
                declares.then_some(after)
            })?;
            let rest = code.get(start..)?;
            let open = rest.find('{')?;
            let mut depth = 0_usize;
            for (offset, byte) in rest.bytes().enumerate().skip(open) {
                match byte {
                    b'{' => depth = depth.saturating_add(1),
                    b'}' => {
                        depth = depth.saturating_sub(1);
                        if depth == 0 {
                            return rest.get(open..=offset);
                        }
                    }
                    _ => {}
                }
            }
            rest.get(open..)
        }
        Language::FormCalc => {
            let mut iter = words(code);
            let start = loop {
                let (at, word) = iter.next()?;
                if word.eq_ignore_ascii_case("func") {
                    let after = skip_space(code.as_bytes(), at.saturating_add(word.len()));
                    if next_word(code, after).is_some_and(|next| next.eq_ignore_ascii_case(name)) {
                        break after;
                    }
                }
            };
            let rest = code.get(start..)?;
            let end = words(rest)
                .find(|(_, word)| word.eq_ignore_ascii_case("endfunc"))
                .map_or(rest.len(), |(at, _)| at);
            rest.get(..end)
        }
        Language::Other(_) => None,
    }
}

/// Every word of `code` (a run of name bytes not begun by a digit), with where it starts.
fn words(code: &str) -> impl Iterator<Item = (usize, &str)> {
    let bytes = code.as_bytes();
    let mut at = 0;
    std::iter::from_fn(move || {
        while let Some(&byte) = bytes.get(at) {
            if identifier(byte) {
                let start = at;
                while bytes.get(at).copied().is_some_and(identifier) {
                    at = at.saturating_add(1);
                }
                if !byte.is_ascii_digit() {
                    // not a repair: `start..at` spans ASCII name bytes inside `code`.
                    return Some((start, code.get(start..at).unwrap_or_default()));
                }
            } else {
                at = at.saturating_add(1);
            }
        }
        None
    })
}

/// The word that starts at `at` in `code`, where one does.
fn next_word(code: &str, at: usize) -> Option<&str> {
    let rest = code.get(at..)?;
    // not a repair: a word that runs to the text's end ends there.
    let end = rest
        .bytes()
        .position(|byte| !identifier(byte))
        .unwrap_or(rest.len());
    rest.get(..end).filter(|word| !word.is_empty())
}

/// Whether `code`, uncommented, assigns to a property named `presence`.
fn assigns_presence(code: &str) -> bool {
    let bytes = code.as_bytes();
    let word = b"presence";
    let mut from = 0;
    while let Some(found) = code.get(from..).and_then(|rest| rest.find("presence")) {
        let start = from.saturating_add(found);
        let end = start.saturating_add(word.len());
        from = end;
        let before = start.checked_sub(1).and_then(|at| bytes.get(at)).copied();
        if before.is_some_and(identifier) || bytes.get(end).copied().is_some_and(identifier) {
            continue;
        }
        // not a repair: `end` is where a word found in the text ends, so the slice is never empty
        //   for want of bytes; at the text's end it is empty, and no `=` follows.
        let mut rest = bytes.get(end..).unwrap_or_default().iter().copied();
        let next = rest.find(|byte| !byte.is_ascii_whitespace());
        if next == Some(b'=') && rest.next() != Some(b'=') {
            return true;
        }
    }
    false
}

/// Whether `byte` may continue a name in either language: a letter, a digit, `_` or `$`.
fn identifier(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
}

/// `text` without its comments: `//` to the line's end in both languages, `FormCalc`'s `;` to the
/// line's end (page 1055) and JavaScript's `/* … */`. A language this reader does not name is read
/// as written.
fn uncommented(text: &str, language: &Language) -> String {
    match language {
        Language::Other(_) => text.to_owned(),
        Language::FormCalc => text.lines().map(cut).collect::<Vec<_>>().join("\n"),
        Language::JavaScript => {
            let mut kept = String::with_capacity(text.len());
            let mut rest = text;
            loop {
                let line = rest.find("//");
                let block = rest.find("/*");
                match (line, block) {
                    (Some(at), block) if block.is_none_or(|block| at < block) => {
                        // not a repair: `at` is where `find` found the comment, inside `rest`; a
                        //   line comment with no line terminator after it runs to the text's end.
                        kept.push_str(rest.get(..at).unwrap_or_default());
                        rest = rest
                            .get(at..)
                            .and_then(|tail| tail.find('\n').and_then(|end| tail.get(end..)))
                            .unwrap_or_default();
                    }
                    (_, Some(at)) => {
                        // not a repair: `at` is inside `rest` as above; a block comment never
                        //   closed holds the rest of the text, so nothing after it is read as code.
                        kept.push_str(rest.get(..at).unwrap_or_default());
                        kept.push(' ');
                        rest = rest
                            .get(at.saturating_add(2)..)
                            .and_then(|tail| {
                                tail.find("*/")
                                    .and_then(|end| tail.get(end.saturating_add(2)..))
                            })
                            // not a repair: an unclosed block comment holds the rest.
                            .unwrap_or_default();
                    }
                    (_, None) => {
                        kept.push_str(rest);
                        break;
                    }
                }
            }
            kept
        }
    }
}

/// A `FormCalc` line up to its comment: the first `;`, or the first `//`.
fn cut(line: &str) -> &str {
    let semicolon = line.find(';');
    let slashes = line.find("//");
    let end = match (semicolon, slashes) {
        (Some(a), Some(b)) => a.min(b),
        (Some(at), None) | (None, Some(at)) => at,
        (None, None) => line.len(),
    };
    // not a repair: `end` is a position `find` gave in `line`, or its length.
    line.get(..end).unwrap_or(line)
}

#[cfg(test)]
mod tests {
    use super::{Language, Script, bindings, calls, function_in, nodes_resolved, sets_presence};

    fn javascript(text: &str) -> Script {
        Script {
            language: Language::JavaScript,
            text: text.to_owned(),
        }
    }

    fn formcalc(text: &str) -> Script {
        Script {
            language: Language::FormCalc,
            text: text.to_owned(),
        }
    }

    /// Page 408's property set by assignment, in each language, and what is not an assignment.
    #[test]
    fn an_assignment_to_presence_is_read_and_a_comparison_is_not() {
        assert!(sets_presence(&javascript("this.presence = \"hidden\";")));
        assert!(sets_presence(&javascript("Part2.presence=\"visible\"")));
        assert!(sets_presence(&formcalc("$.presence = \"invisible\"")));
        assert!(!sets_presence(&javascript(
            "if (this.presence == \"hidden\") {}"
        )));
        assert!(!sets_presence(&javascript("var presenceOld = 1;")));
        assert!(!sets_presence(&javascript("util.setProvince(this);")));
    }

    /// A commented-out assignment runs nowhere, in either language's comments.
    #[test]
    fn a_commented_assignment_is_not_read() {
        assert!(!sets_presence(&javascript(
            "// this.presence = \"hidden\";"
        )));
        assert!(!sets_presence(&javascript(
            "/* this.presence =\n\"hidden\" */ x = 1;"
        )));
        assert!(sets_presence(&javascript(
            "/* note */ this.presence = \"hidden\";"
        )));
        assert!(!sets_presence(&formcalc("; $.presence = \"hidden\"")));
        assert!(!sets_presence(&formcalc(
            "x = 1 // $.presence = \"hidden\""
        )));
    }

    /// Example 10.4's calls (XFA 3.3 page 377), with and without naked references: the object
    /// is the name before the function's, and a name reached through a dot is qualified.
    #[test]
    fn example_10_4_s_calls_name_their_object() {
        let found = calls("foo.sum(foo.a, foo.b); xfa.form.form1.foo.sum(1, 2); sum(3)");
        let read: Vec<(Option<&str>, bool, &str)> = found
            .iter()
            .map(|call| (call.object, call.qualified, call.function))
            .collect();
        assert_eq!(
            read,
            [
                (Some("foo"), false, "sum"),
                (Some("foo"), true, "sum"),
                (None, false, "sum")
            ]
        );
    }

    /// Page 107's `resolveNode`, given a literal, is read as the object path it names, its
    /// receiver taken with it and `#variables[0]` left out (pages 95 and 375); one given anything
    /// else, or a literal ending in no name, is left as written.
    #[test]
    fn a_literal_resolve_node_is_read_as_its_path() {
        assert_eq!(
            nodes_resolved("xfa.resolveNode(\"util\").show(this);"),
            "util.show(this);"
        );
        assert_eq!(
            nodes_resolved("var o = $xfa.resolveNode( '$form.A.#variables[0].util' );"),
            "var o = $form.A.util;"
        );
        assert_eq!(
            nodes_resolved("var f = field.resolveNode (\"fieldScript\");"),
            "var f = $.fieldScript;"
        );
        assert_eq!(
            nodes_resolved("xfa.resolveNode(name).x"),
            "xfa.resolveNode(name).x"
        );
        assert_eq!(
            nodes_resolved("xfa.resolveNodes(\"a.b[*]\")"),
            "xfa.resolveNodes(\"a.b[*]\")"
        );
        assert_eq!(nodes_resolved("xfa.resolveNode(\"a.#variables\")"), "a");
    }

    /// A name bound to a path of names, declared or assigned, in either language; a comparison,
    /// a property set through a dot and a path followed by more are no binding.
    #[test]
    fn a_name_bound_to_a_path_is_a_binding() {
        let code = "var u = util; let v = form1.util\nw = x.y + 1; if (u == util) {} \
                    this.z = util; var s = \"util\";";
        let read: Vec<(&str, &str, bool)> = bindings(code)
            .iter()
            .map(|binding| (binding.name, binding.object, binding.qualified))
            .collect();
        assert_eq!(read, [("u", "util", false), ("v", "util", true)]);
        let formcalc: Vec<&str> = bindings("var Helper = Utils\n")
            .iter()
            .map(|binding| binding.object)
            .collect();
        assert_eq!(formcalc, ["Utils"]);
    }

    /// A function's body by its declaration: JavaScript's to the matching brace, either form, and
    /// `FormCalc`'s `func` … `endfunc` with its keywords and name in any case (pages 1057, 1066 and
    /// 1075).
    #[test]
    fn a_function_is_found_by_its_declaration() {
        let javascript = "var f = 1; function show(n) { if (n) { n.presence = \"visible\"; } } \
                          function other() { }";
        assert_eq!(
            function_in(javascript, "show", &Language::JavaScript),
            Some("{ if (n) { n.presence = \"visible\"; } }")
        );
        assert_eq!(
            function_in(
                "hide = function (n) { n.x = 1; }",
                "hide",
                &Language::JavaScript
            ),
            Some("{ n.x = 1; }")
        );
        assert_eq!(
            function_in(javascript, "absent", &Language::JavaScript),
            None
        );
        let formcalc =
            "FUNC Show(n) DO n.presence = \"visible\" ENDFUNC\nfunc other() do 1 endfunc";
        assert_eq!(
            function_in(formcalc, "show", &Language::FormCalc),
            Some("Show(n) DO n.presence = \"visible\" ")
        );
    }
}
