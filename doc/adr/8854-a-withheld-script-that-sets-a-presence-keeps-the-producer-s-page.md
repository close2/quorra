# 8854 — A withheld script that sets a presence keeps the producer's page

Session 3082. Status: **accepted**. Builds the owner's `doc/questions/A2569` (Q2569's option 1, "The producer's page,
saying why"), ADR 8750's follow-on, as the acting round. Refines ADR 4294's switch and `doc/todo/78` section 5.

## What the pages state

- XFA 3.3 page 408: a container's presence "may be altered on-the-fly by scripting".
- Page 390: a subform's `initialize` "fires after data binding is complete"; page 388: `docReady` "fires before the
  document is rendered but after data binding". Both fire before page one is first shown.
- ISO 32000-2 §K.1 lets a processor that does not show a generated page show the page its producer wrote for
  processors that decline.

## What the census found

`xfa_filled_imm1344e`, generated whole since ADR 8750, is at level `off` its header and its own red "JavaScript has been
disabled" text alone. Its template states `this.presence = "hidden";` in an `initialize` event; its parts are shown by
the scripts, which do not run at the reader's default level.

## Decision

`switch::shown` takes whether the reader's level runs the form's scripts (`Scripts::Withheld` or `Scripts::Run`).
Where they are withheld and the Form DOM holds a container whose `initialize` or `docReady` script sets a presence, the
generated page is held back and the producer's page shown; each such script is named by its container and its event in
`Held::scripted`, and `Scripted::reason` is the sentence the window says. Where they run, they run before the layout
starts (`doc/todo/78` section 5) and hold nothing back.

**What "sets a presence" means is a reading of the text, and that is a choice.** Running a script the level withholds to
see what it would do is what the level forbids, so `generated::scripted` reads each script's text, its comments removed
(FormCalc's `;` and `//`, page 1055; JavaScript's `//` and `/* */`), for an assignment to a property named `presence`:
the word, not part of a longer name, then `=` that is not `==` (FormCalc's `AssignmentExpression`, page 1060). It errs
toward the producer's page: an assignment in a branch that would not run still holds the page back.

## Left

A script that reaches a presence only by calling a function of a `variables` script object is not seen: this reader's
template does not read script objects, so neither the runner nor this reading reaches them. Reading them is the slice
that closes it. The switch has no caller yet (ADR 4294); the round that wires it passes the viewer's level.
