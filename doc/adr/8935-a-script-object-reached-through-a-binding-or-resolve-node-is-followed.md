# 8935 — A script object reached through a binding or `resolveNode` is followed

Session 3092. Status: **accepted**. Closes what ADR 8894 left: a script object reached through a variable or
through `resolveNode`.

## What the pages state

- XFA 3.3 page 107: "resolveNode() returns the object specified in the SOM expression."
- Pages 95 and 375: the `variables` object is transparent, so a script object is named in a SOM expression as
  a child of the subform holding it.
- Page 1065: a `FormCalc` `var` declaration "defines a FormCalc variable identified by the Variable identifier
  and assigns it the value of the SimpleExpression"; JavaScript's `var`, `let` and `const` do the same.

## Decision

`generated::scripted` reads two more forms of a call, still from the text alone (ADR 8854: nothing runs).

- **`resolveNode` with a literal.** The call, with the receiver it is made on, is read as the path its literal
  names, indexes and class references (`#variables[0]`) left out: `xfa.resolveNode("$form.A.#variables[0].Util")
  .hide(this)` reads as `$form.A.Util.hide(this)`. One name follows page 375's scope rule; more are qualified,
  as ADR 8894's are. Called on a node other than `xfa`, `$xfa`, `this` or `$`, the expression is resolved
  from that node (page 107: "Every node in any of the XFA DOMs has a resolveNode() method"), which the text
  names only by a reference of its own: the one name is then qualified, matched anywhere it is in no scope.
- **A name bound to a path.** A name, not reached through a dot, then `=` that is no comparison, then a path of
  names ending the statement: a call through the name is a call into the object the path ends at. Declared or
  only assigned, every binding of the name is followed, not only the last before the call: that errs toward
  the producer's page, as ADR 8894's choices do.

A `resolveNode` given anything but a literal decides its object only when the script runs, and is followed
nowhere; so is a name bound to anything but a path.

## Census

No document changes its outcome: `xfa_bug1717668_3`, held already, is said three more times — its
`Question_YNRadio` subforms' `initialize` scripts bind `objectToUpdate.resolveNode("fieldScript")` and call
the object's `setGuidance`, which sets a presence.
