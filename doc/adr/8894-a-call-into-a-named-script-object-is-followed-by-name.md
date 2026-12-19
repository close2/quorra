# 8894 — A call into a named script object is followed by name

Session 3087. Status: **accepted**. Closes what ADR 8854 left: a presence set only through a function of a
`variables` script object.

## What the pages state

- XFA 3.3 page 376: "XFA allows variables (defined using the variables element) to define named script
  objects. The properties and methods of such objects may be referenced using the familiar class expression,
  object.property or object.method()."
- Page 95: the `variables` object is transparent, so a script object is named as a child of the subform that
  holds it; page 375: a name that does not resolve at the script's container is looked for up its ancestors.
- Page 377: "Scripts can only reference script document variables if they have the same contentType."
- Pages 1060 and 1066: a `FormCalc` function is declared `func` name `(` parameters `)` `do` … `endfunc`;
  page 1057 makes keywords case-insensitive, and page 1075 says so of built-in functions' names only.

## Decision

`xfa_form::template` keeps each named, non-blank `script` a subform's `variables` holds, as
`Container::script_objects` (a `ScriptObject`: its name, language and text). A nameless one is reachable by
no reference and is not kept; a `variables`' other document variables are not scripts.

`generated::scripted` reads a withheld `initialize` or `docReady` script as before, and where its text,
comments removed, calls `name.function(`, it reads the object of that name in scope — on the script's
container or the nearest container above it holding one, in the script's language — the same way: the
function's text, found by its declaration (JavaScript's `function name(` or `name = function`, to the
matching brace; `FormCalc`'s `func` … `endfunc`), and every call that text makes in turn, by object, by
`this`, or by a bare name the object declares. Each function is followed once.

**Three choices, all toward the producer's page, as ADR 8854's reading is.** A qualified call
(`xfa.form.form1.foo.sum(`) whose object lies above no container is matched by name in any container; an
object that declares no function of the called name is read whole; and a `FormCalc` user function's name is
matched without regard to case, which the pages state of built-in functions alone. Nothing is run: running a script the
reader's level withholds is what the level forbids.

## Left

A script object reached through a variable (`var o = foo; o.f()`) or through `resolveNode` is not followed:
the reading follows names, not values.
