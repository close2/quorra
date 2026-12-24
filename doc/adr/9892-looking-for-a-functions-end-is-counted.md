# 9892 — Looking for a function's end is counted

Status: accepted, 2026-12-23; the built part is `crates/pdf-model/src/xfa/generated/scripted.rs` (`Reading::spent`, `body`).
Context: principle 3; the module's bound on the script text read before a page is drawn.

## The question

Whether a script may set a `presence` is read from its text, through the functions it calls, under a bound of
bytes. What was charged was a function's body. Finding the body is a walk from the declaration to the brace
that closes it, and a declaration may stand far before its brace: a script object of `function f1 function f2
…` before one pair of braces charges two bytes for each and walks the whole object for each. The time is the
square of the object's size.

## Decision

The charge is from the declaration to the body's end, which is what was looked at. Once a function is found
past what may be read, no other is looked for: each is answered as unread, which is what the bound already
answers for a text past it.

Script objects are kept by name and language together, so that finding one goes through no list.

## Consequences

An unread script leaves the producer's own page in place, as before. No form whose scripts are within the
bound is read differently.
