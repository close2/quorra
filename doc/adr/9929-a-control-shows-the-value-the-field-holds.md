# 9929 — A control shows the value the field holds, whole

Status: accepted. Session 3259. Findings 3224-S01, S02 and S05. Clauses: ISO 32000-2 §12.7.5.3, §12.7.5.4.

## Context

Table 232 makes `/MaxLen` "[t]he maximum length of the field's text, in characters", and the native windows gave the
number to their text controls. A file may state a `/V` longer than its own `/MaxLen`, and a Table 199 `/F` script may
display more characters than the field holds. The toolkits cut what the window wrote, so the control showed less than
the page under it. Each refresh then compared the control with the field, found a difference and wrote the text again.

§12.7.5.4's drop-down has the same fault in another shape. A `/V` that is none of the options left the box empty, and
nothing told the person that the field holds a value.

The standard says nothing about a file that contradicts itself in either way.

## Decision

1. **`/MaxLen` binds what a person puts in, and not what the window writes.** A longer value stands whole. A person
   may shorten it and cannot add to it. A character the control refused is not sent as an edit, since the model would
   then hold the whole value to the limit and the rest would be lost to a key that did nothing.
2. An edit that is made is held to the limit by the model, as ADR 2840 has it.
3. **A drop-down that holds none of its options says the value**: GTK in the row it shows for that state (ADR 9749),
   Qt and Windows in the box's placeholder text. It cannot be chosen.

## Consequences

These are choices, made alike in the three windows. The Windows half changes the drop-down only: its text limits were
already counted against the text the control holds.
