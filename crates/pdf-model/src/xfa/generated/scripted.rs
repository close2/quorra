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
//!
//! **Each text is read once** (ADR 9620): a container's script however many instances the Form DOM
//! holds of it, a script object's comments and declarations however many functions are called in
//! it, a function however many scripts reach it. The calls make a graph, and what sets a presence
//! is carried back along it to the scripts. The reading is held to `MAX_READ` bytes; a script whose
//! calls lead past it is one whose effect is not known, so it holds the generated page back as one
//! that sets a presence does, and is said to for that reason.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;

use xfa_form::merge::FormDom;
use xfa_form::template::{Language, Performs, Script, Template};

/// A container whose `initialize` or `docReady` script sets a presence, which the reader's level
/// did not let run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scripted {
    /// The container, by its template name, or by its class where it has none.
    pub container: String,
    /// The event the script belongs to: `initialize` or `docReady`.
    pub activity: &'static str,
    /// Whether the script is known to set a presence; `false` where its calls led past
    /// what is read of a form's scripts before one was found.
    pub known: bool,
}

impl Scripted {
    /// The sentence the window says of it.
    #[must_use]
    pub fn reason(&self) -> String {
        if !self.known {
            return format!(
                "{}'s {} script calls more than this program reads of a form's scripts \
                 ({MAX_READ} bytes) to learn whether one sets a presence (XFA 3.3 page 408), and \
                 the reader's level does not run them, so the page its producer wrote is shown",
                self.container, self.activity
            );
        }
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

/// The most script text read, in bytes, a call followed to a script object counted as one: four
/// times the most a packet holds, so that a form whose every text is read once is inside it and
/// one whose functions nest their bodies in each other is not read without end.
const MAX_READ: usize = 1 << 27;

/// Every container in `form` whose `initialize` or `docReady` script sets a presence, each
/// container and event once, in the Form DOM's order.
#[must_use]
pub fn presence_scripts(template: &Template, form: &FormDom) -> Vec<Scripted> {
    let mut seen = HashSet::new();
    let mut found: Vec<(usize, &'static str)> = Vec::new();
    let mut reading = Reading::new(template, MAX_READ);
    for node in (0..form.len()).filter_map(|at| form.node(at)) {
        if !seen.insert(node.template) {
            continue;
        }
        let Some(container) = template.get(node.template) else {
            continue;
        };
        for event in &container.events {
            let activity = BEFORE_SHOWN
                .iter()
                .find(|&&activity| activity == event.activity);
            if let (Some(&activity), Performs::Script(script)) = (activity, &event.performs) {
                found.push((node.template, activity));
                reading.texts.push(Text::Script(node.template, script));
            }
        }
    }
    let mut scripted: Vec<Scripted> = Vec::new();
    let mut said: HashMap<(usize, &'static str), usize> = HashMap::new();
    for ((at, activity), effect) in found.into_iter().zip(reading.effects()) {
        let known = match effect {
            Effect::None => continue,
            Effect::SetsPresence => true,
            Effect::Unread => false,
        };
        if let Some(earlier) = said
            .get(&(at, activity))
            .and_then(|&at| scripted.get_mut(at))
        {
            earlier.known |= known;
            continue;
        }
        let Some(container) = template.get(at) else {
            continue;
        };
        said.insert((at, activity), scripted.len());
        scripted.push(Scripted {
            // not a repair: a container the template names nothing is said by its class.
            container: container
                .name
                .clone()
                .unwrap_or_else(|| format!("unnamed {}", container.class.name())),
            activity,
            known,
        });
    }
    scripted
}

/// What a script would do to a presence, as far as its text and the texts it calls say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Effect {
    /// Nothing.
    None,
    /// It, or a function it reaches, assigns to one.
    SetsPresence,
    /// No text read assigns to one, and one it reaches was not read.
    Unread,
}

/// A script object: the container holding it and its place among that container's.
type ObjectAt = (usize, usize);

/// A text to read.
#[derive(Clone, Copy)]
enum Text<'t> {
    /// A script of the container at the index.
    Script(usize, &'t Script),
    /// The function of a script object that is declared at a place in its uncommented text, or the
    /// whole object where it declares none of the name called.
    Function(ObjectAt, Option<usize>),
}

/// A script object's text, its comments removed, and what it declares.
struct ObjectText {
    code: String,
    /// Where each function's declaration stands in `code`, by [`declared_name`].
    functions: HashMap<String, usize>,
}

/// The texts reached from the scripts asked about, each read once, and the calls between them.
struct Reading<'t> {
    template: &'t Template,
    /// Every script object, by its name and its language, in the containers' order.
    named: HashMap<(&'t str, &'t Language), Vec<ObjectAt>>,
    objects: HashMap<ObjectAt, Rc<ObjectText>>,
    /// The texts, the scripts asked about first, each function following once a call reaches it.
    texts: Vec<Text<'t>>,
    /// The place in `texts` of each function reached.
    functions: HashMap<(ObjectAt, Option<usize>), usize>,
    /// The bytes that may still be read.
    left: usize,
    /// Whether a function was found past what may be read: the next is not looked for, since
    /// finding where one ends is itself a look at the text (ADR 9892).
    spent: bool,
}

impl<'t> Reading<'t> {
    fn new(template: &'t Template, left: usize) -> Self {
        let mut named: HashMap<(&str, &Language), Vec<ObjectAt>> = HashMap::new();
        for at in 0..template.container_count() {
            let objects = template.get(at).map(|container| &container.script_objects);
            for (place, object) in objects.into_iter().flatten().enumerate() {
                let key = (object.name.as_str(), &object.script.language);
                named.entry(key).or_default().push((at, place));
            }
        }
        Self {
            template,
            named,
            objects: HashMap::new(),
            texts: Vec::new(),
            functions: HashMap::new(),
            left,
            spent: false,
        }
    }

    /// Reads the texts and all they reach, and says what each does, in `texts`' order.
    fn effects(mut self) -> Vec<Effect> {
        // Whether each text sets a presence itself, and the texts that call each.
        let mut effects = Vec::new();
        let mut callers: Vec<Vec<usize>> = Vec::new();
        let mut at = 0;
        while let Some(&text) = self.texts.get(at) {
            match self.read(text) {
                None => effects.push(Effect::Unread),
                Some(Called::SetsPresence) => effects.push(Effect::SetsPresence),
                Some(Called::Texts(called)) => {
                    effects.push(Effect::None);
                    callers.resize_with(self.texts.len(), Vec::new);
                    for called in called {
                        if let Some(callers) = callers.get_mut(called) {
                            callers.push(at);
                        }
                    }
                }
            }
            at = at.saturating_add(1);
        }
        // A presence set outranks a text not read, so it is carried back first.
        for effect in [Effect::SetsPresence, Effect::Unread] {
            let mut reached: Vec<usize> = (0..effects.len())
                .filter(|&at| effects.get(at) == Some(&effect))
                .collect();
            while let Some(at) = reached.pop() {
                for &caller in callers.get(at).into_iter().flatten() {
                    if let Some(kept) = effects.get_mut(caller)
                        && *kept == Effect::None
                    {
                        *kept = effect;
                        reached.push(caller);
                    }
                }
            }
        }
        effects
    }

    /// Takes `bytes` of what may still be read, or `None` where fewer are left.
    fn charge(&mut self, bytes: usize) -> Option<()> {
        self.left = self.left.checked_sub(bytes)?;
        Some(())
    }

    /// What `text` does itself, and the texts it calls; `None` where it is past the bound.
    fn read(&mut self, text: Text<'t>) -> Option<Called> {
        match text {
            Text::Script(holder, script) => {
                self.charge(script.text.len())?;
                let code = uncommented(&script.text, &script.language);
                self.calls_of(&code, holder, &script.language, None)
            }
            Text::Function(object_at, declared) => {
                if self.spent {
                    return None;
                }
                let object = self.object(object_at)?;
                let (holder, place) = object_at;
                let language = &self
                    .template
                    .get(holder)?
                    .script_objects
                    .get(place)?
                    .script
                    .language;
                // not a repair: an object that declares no function of the name is read whole,
                //   which errs toward the producer's page (the module says so).
                let whole = 0..object.code.len();
                let within = declared
                    .and_then(|at| body(&object.code, at, language))
                    .unwrap_or(whole);
                // What was looked at to find the body begins where the function is declared, which
                // may be far in front of its brace.
                let from = declared.map_or(within.start, |at| at.min(within.start));
                self.spent = self.charge(within.end.saturating_sub(from)).is_none();
                let text = object.code.get(within).filter(|_| !self.spent)?;
                self.calls_of(text, holder, language, Some(object_at))
            }
        }
    }

    /// The script object at `at`, its text read the first time it is asked for.
    fn object(&mut self, at: ObjectAt) -> Option<Rc<ObjectText>> {
        if let Some(read) = self.objects.get(&at) {
            return Some(Rc::clone(read));
        }
        let script = &self.template.get(at.0)?.script_objects.get(at.1)?.script;
        self.charge(script.text.len())?;
        let code = uncommented(&script.text, &script.language);
        let functions = declarations(&code, &script.language);
        let read = Rc::new(ObjectText { code, functions });
        self.objects.insert(at, Rc::clone(&read));
        Some(read)
    }

    /// Whether `code`, uncommented text in `language` read in the scope of the container at
    /// `holder`, assigns to a presence, and the functions it calls. `own` is the script object
    /// `code` belongs to, where it belongs to one: its functions may be called by their bare
    /// names, or through `this`.
    fn calls_of(
        &mut self,
        code: &str,
        holder: usize,
        language: &Language,
        own: Option<ObjectAt>,
    ) -> Option<Called> {
        let code = nodes_resolved(code);
        if assigns_presence(&code) {
            return Some(Called::SetsPresence);
        }
        let mut bound: HashMap<&str, HashSet<(&str, bool)>> = HashMap::new();
        for binding in bindings(&code) {
            bound
                .entry(binding.name)
                .or_default()
                .insert((binding.object, binding.qualified));
        }
        let mut asked = HashSet::new();
        let mut called = HashSet::new();
        for call in calls(&code) {
            if !asked.insert((call.object, call.qualified, call.function)) {
                continue;
            }
            let own_function = matches!(call.object, None | Some("this"));
            let itself = call
                .object
                .map(|object| HashSet::from([(object, call.qualified)]));
            let named = call.object.and_then(|object| bound.get(object));
            let named = named.or(itself.as_ref()).filter(|_| !own_function);
            let mut targets: Vec<ObjectAt> = own.filter(|_| own_function).into_iter().collect();
            for &(object, qualified) in named.into_iter().flatten() {
                self.charge(1)?;
                targets.extend(self.in_scope(holder, object, language, qualified));
            }
            for at in targets {
                let name = declared_name(call.function, language);
                let declared = self.object(at)?.functions.get(name.as_ref()).copied();
                // A call through `this` or by a bare name is a function of the object only
                // where the object declares one of that name.
                if declared.is_some() || !own_function {
                    called.insert(self.function(at, declared));
                }
            }
        }
        Some(Called::Texts(called))
    }

    /// The place in `texts` of the function of the object at `at`, put there the first time.
    fn function(&mut self, at: ObjectAt, declared: Option<usize>) -> usize {
        let next = self.texts.len();
        let place = *self.functions.entry((at, declared)).or_insert(next);
        if place == next {
            self.texts.push(Text::Function(at, declared));
        }
        place
    }

    /// The script object named `name` in `language` that a script of the container at `from`
    /// reaches: the first container, from `from` up its ancestors, that holds one (pages 95, 375
    /// and 377). A `qualified` name found above no container is looked for in every container.
    fn in_scope(
        &self,
        from: usize,
        name: &str,
        language: &Language,
        qualified: bool,
    ) -> Option<ObjectAt> {
        let named = self.named.get(&(name, language))?;
        let mut at = Some(from);
        // A parent chain is never longer than the containers the template holds.
        for _ in 0..=self.template.container_count() {
            let Some(here) = at else {
                break;
            };
            let first = named.partition_point(|&(holder, _)| holder < here);
            if let Some(&found) = named.get(first).filter(|&&(holder, _)| holder == here) {
                return Some(found);
            }
            at = self
                .template
                .get(here)
                .and_then(|container| container.parent);
        }
        named.first().copied().filter(|_| qualified)
    }
}

/// What a text read does itself.
enum Called {
    /// It assigns to a presence, so what it calls is not asked.
    SetsPresence,
    /// It assigns to none, and calls the texts at these places.
    Texts(HashSet<usize>),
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
/// reference: one name by the scope rule of [`Reading::in_scope`], more qualified. Called on a node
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

/// The name a function `name` is declared and called by in `language`. `FormCalc`'s keywords are
/// case-insensitive (page 1057), and page 1075 says function names are of the built-in functions
/// only; a user function's name is matched the same way, which finds more and so errs toward the
/// producer's page.
fn declared_name<'name>(name: &'name str, language: &Language) -> Cow<'name, str> {
    match language {
        Language::FormCalc => Cow::Owned(name.to_ascii_lowercase()),
        Language::JavaScript | Language::Other(_) => Cow::Borrowed(name),
    }
}

/// Every function `code`, uncommented text in `language`, declares, by [`declared_name`], and
/// where its first declaration goes on after its first word: JavaScript's `function name(…) { … }`
/// or `name = function`, or `FormCalc`'s `func name(…) do … endfunc` (pages 1060 and 1066).
fn declarations(code: &str, language: &Language) -> HashMap<String, usize> {
    let mut found = HashMap::new();
    let mut declare = |name: &str, at: usize| {
        let name = declared_name(name, language).into_owned();
        found.entry(name).or_insert(at);
    };
    for (at, word) in words(code) {
        let after = skip_space(code.as_bytes(), at.saturating_add(word.len()));
        match language {
            Language::JavaScript => {
                if word == "function"
                    && let Some(name) = next_word(code, after)
                {
                    declare(name, after);
                }
                if matches!(code.as_bytes().get(after).copied(), Some(b'=' | b':'))
                    && next_word(code, skip_space(code.as_bytes(), after.saturating_add(1)))
                        == Some("function")
                {
                    declare(word, after);
                }
            }
            Language::FormCalc => {
                if word.eq_ignore_ascii_case("func")
                    && let Some(name) = next_word(code, after)
                {
                    declare(name, after);
                }
            }
            Language::Other(_) => {}
        }
    }
    found
}

/// The body of the function [`declarations`] found at `declared` in `code`: JavaScript's to its
/// matching brace, `FormCalc`'s to its `endfunc`. A body whose end is not found runs to the text's
/// end, and a JavaScript declaration with no brace after it has none.
fn body(code: &str, declared: usize, language: &Language) -> Option<Range<usize>> {
    let of = |from: usize, to: usize| declared.saturating_add(from)..declared.saturating_add(to);
    let rest = code.get(declared..)?;
    match language {
        Language::JavaScript => {
            let open = rest.find('{')?;
            let mut depth = 0_usize;
            for (offset, byte) in rest.bytes().enumerate().skip(open) {
                match byte {
                    b'{' => depth = depth.saturating_add(1),
                    b'}' => {
                        depth = depth.saturating_sub(1);
                        if depth == 0 {
                            return Some(of(open, offset.saturating_add(1)));
                        }
                    }
                    _ => {}
                }
            }
            Some(of(open, rest.len()))
        }
        Language::FormCalc => {
            let end = words(rest)
                .find(|(_, word)| word.eq_ignore_ascii_case("endfunc"))
                .map_or(rest.len(), |(at, _)| at);
            Some(of(0, end))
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
    #[cfg(test)]
    tests::STRIPPED.with(|stripped| stripped.set(stripped.get().saturating_add(1)));
    match language {
        Language::Other(_) => text.to_owned(),
        Language::FormCalc => text.lines().map(cut).collect::<Vec<_>>().join("\n"),
        Language::JavaScript => {
            let mut kept = String::with_capacity(text.len());
            let mut rest = text;
            // The two openings are looked for together, so that text holding many of one and
            // none of the other is not searched to its end for the other at each.
            while let Some((at, block)) = comment(rest) {
                // not a repair: `at` is where the comment was found, inside `rest`.
                kept.push_str(rest.get(..at).unwrap_or_default());
                let tail = rest.get(at.saturating_add(2)..);
                rest = if block {
                    kept.push(' ');
                    tail.and_then(|tail| tail.split_once("*/"))
                        .map(|(_, after)| after)
                } else {
                    tail.and_then(|tail| tail.find('\n').and_then(|end| tail.get(end..)))
                }
                // not a repair: a comment with no end holds the rest of the text, so nothing
                //   after it is read as code.
                .unwrap_or_default();
            }
            kept.push_str(rest);
            kept
        }
    }
}

/// Where the first of JavaScript's comments in `text` opens, and whether it is a block's.
fn comment(text: &str) -> Option<(usize, bool)> {
    text.match_indices('/').find_map(|(at, _)| {
        match text.as_bytes().get(at.saturating_add(1)).copied() {
            Some(b'/') => Some((at, false)),
            Some(b'*') => Some((at, true)),
            _ => None,
        }
    })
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
    use std::cell::Cell;
    use std::fmt::Write as _;

    use crate::xfa::merged_with_template;

    use super::{
        Effect, Language, Reading, Script, Text, bindings, body, calls, declarations,
        declared_name, nodes_resolved, presence_scripts,
    };

    thread_local! {
        /// How many texts [`super::uncommented`] has read on this thread.
        pub(super) static STRIPPED: Cell<usize> = const { Cell::new(0) };
    }

    /// The body `code` declares for `name`.
    fn function_in<'code>(code: &'code str, name: &str, language: &Language) -> Option<&'code str> {
        let declared = declarations(code, language);
        let at = *declared.get(declared_name(name, language).as_ref())?;
        body(code, at, language).and_then(|within| code.get(within))
    }

    /// Whether `script`'s text, its comments removed, assigns to a property named `presence`.
    fn sets_presence(script: &Script) -> bool {
        super::assigns_presence(&super::uncommented(&script.text, &script.language))
    }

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

    /// What the scripts in `subform`, the content of a form's root subform, would do, by
    /// container, with whether each is known, and how many texts were stripped of their comments.
    fn read(subform: &str) -> (Vec<(String, bool)>, usize) {
        let document = crate::xfa::generated::tests::form("", subform);
        let (template, form, _) = merged_with_template(&document)
            .expect("a form")
            .expect("merged");
        STRIPPED.set(0);
        let scripted = presence_scripts(&template, &form);
        let found = scripted
            .into_iter()
            .map(|scripted| (scripted.container, scripted.known))
            .collect();
        (found, STRIPPED.get())
    }

    /// An `initialize` script, JavaScript.
    fn initialize(text: &str) -> String {
        format!(
            "<event activity=\"initialize\"><script contentType=\"application/x-javascript\">\
             {text}</script></event>"
        )
    }

    /// Each text is read once (ADR 9620): a hundred instances of one container, whose script
    /// calls the fifty functions of one object, read one script and one object. The last function
    /// calls the first's object by a cycle and sets the presence, which is carried back to the
    /// script through both.
    #[test]
    fn each_script_text_is_read_once() {
        let mut object = String::new();
        let mut called = String::new();
        for at in 0..50 {
            write!(object, "function f{at}(n) {{ f{}(n); }} ", at + 1).expect("a string");
            write!(called, "util.f{at}(this); ").expect("a string");
        }
        let form = |last: &str| {
            format!(
                "<variables><script name=\"util\" contentType=\"application/x-javascript\">\
                 {object} function f50(n) {{ {last} }}</script></variables>\
                 <subform name=\"row\"><occur min=\"100\" max=\"100\"/>{}</subform>",
                initialize(&called)
            )
        };
        assert_eq!(read(&form("f0(n);")), (Vec::new(), 2));
        assert_eq!(
            read(&form("f0(n); this.f1(n); g(); ")),
            (Vec::new(), 2),
            "a bare name the object does not declare is not followed"
        );
        let sets = form("n.presence = \"hidden\";");
        assert_eq!(read(&sets), (vec![("row".to_owned(), true)], 2));
    }

    /// A script whose calls lead past the bound is one whose effect is not known; one that sets a
    /// presence itself is known to, whatever else it calls.
    #[test]
    fn a_reading_past_its_bound_is_not_an_answer_of_none() {
        let document = crate::xfa::generated::tests::form(
            "",
            "<variables><script name=\"util\" contentType=\"application/x-javascript\">\
             function show(n) { n.x = 1; }</script></variables>",
        );
        let (template, _, _) = merged_with_template(&document)
            .expect("a form")
            .expect("merged");
        let holder = (0..template.container_count())
            .find(|&at| {
                template
                    .get(at)
                    .is_some_and(|container| !container.script_objects.is_empty())
            })
            .expect("the subform holding the object");
        let calls = javascript("util.show(this);");
        let sets = javascript("this.presence = 1;");
        let effects = |left| {
            let mut reading = Reading::new(&template, left);
            reading.texts.push(Text::Script(holder, &calls));
            reading.texts.push(Text::Script(holder, &sets));
            let mut effects = reading.effects();
            effects.truncate(2);
            effects
        };
        assert_eq!(effects(1 << 10), [Effect::None, Effect::SetsPresence]);
        assert_eq!(effects(35), [Effect::Unread, Effect::SetsPresence]);
    }

    /// A function past what may be read ends the looking for functions, since each look is over the
    /// text to where the function ends: twenty thousand declarations before one brace, all called,
    /// are looked for within the bound (ADR 9892).
    #[test]
    fn functions_declared_far_before_their_brace_are_held_to_the_bound() {
        let names = |write: &dyn Fn(usize) -> String| (0..20_000).map(write).collect::<String>();
        let document = crate::xfa::generated::tests::form(
            "",
            &format!(
                "<variables><script name=\"util\" contentType=\"application/x-javascript\">\
                 {} {{ }}</script></variables>",
                names(&|at| format!("function f{at} "))
            ),
        );
        let (template, _, _) = merged_with_template(&document)
            .expect("a form")
            .expect("merged");
        let calls = javascript(&names(&|at| format!("util.f{at}();")));
        let mut reading = Reading::new(&template, 1 << 22);
        let holder = reading
            .named
            .values()
            .flatten()
            .next()
            .map(|&(holder, _)| holder)
            .expect("the subform holding the object");
        reading.texts.push(Text::Script(holder, &calls));
        assert_eq!(reading.effects().first(), Some(&Effect::Unread));
    }

    /// Comment openings of one kind only are found in one pass over the text: each line of the
    /// text is a comment, and what is kept is the line ends.
    #[test]
    fn many_line_comments_leave_their_line_ends() {
        assert!(sets_presence(&javascript(
            &("//x\n".repeat(1 << 16) + "/ 2; a.presence = 1")
        )));
        assert!(!sets_presence(&javascript(
            &("/*x*/".repeat(1 << 16) + "/* a.presence = 1")
        )));
    }
}
