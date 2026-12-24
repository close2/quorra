# 9953 — What the realm was not told is owed to the next run

Status: accepted. Sessions 3268 and 3271. Audit 3266 findings C02 and C04, audit 3270 findings C07 and C08. Completes
ADR 9886.

## Context

The view state tells a document's realm of a field once, when it changes, and of the annotations, layers and pages
when any of them does. The runner stands between, and two things went missing there.

- A run can be refused before the worker reads it: 256 already wait behind a question, its script or its message is
  too long, the worker declines it. The fields it carried were counted as told.
- ADR 9886 writes what an answered script changed over the fields the triggers behind it carry. It did so in its own
  words, and three changes came out other than the realm makes them: a choice left the old value, a list of options
  left the old selection, and an annotation or a layer was not carried.

## Decision

1. **The runner keeps the fields and the document's state as last told, and what each run is owed of them.** A run
   that did not reach the realm owes what it carried to the next one, which carries every field. Where triggers already
   wait behind it, the next one is the first of those: it was queued with what changed after the refused run, and would
   otherwise calculate with the value that run was to replace. So does a new worker owe both, and it owes them again
   after it has run the document's library: what a library writes when it runs is older than what the person typed since.
2. **A script's change has one meaning.** `pdf_script::told` makes a change in a field or in the document's state. The
   realm calls it when the script writes, and the runner when it writes the change over what waits.
3. **A calculation's answer is carried too.** The host sets it on the field once it takes the run, which is after the
   calculations queued behind have read it.
4. **A document state that no message can hold is told of by name, and later runs go without it** until the host tells
   of it again. One field's text that none can hold stops every script until it is shorter: a calculation that read
   the old text would write a wrong value with nothing said.

## Not chosen

A reply from the runner to the view state that a field was not told. The view state would have to undo its own record in
the middle of an event, and the runner has all it needs.

## Consequences

The host's side holds one copy of the document's state beside the fields it held already. A run after a refusal carries
the whole form once.
