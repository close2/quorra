# 11464 — The line above the page says what was changed

Status: accepted, 2026-12-31. Builds the sentences of ADR 11440 into the line of ADR 11337. Clauses: ISO 32000-2 §12.8.1, §12.8.2.2. Code: `crates/viewer-host/src/message_line/signed.rs`, `crates/viewer-host/src/message_line/about.rs`.

## The question

The check of a signature knows that a file goes on behind it. The comparison knows what that did. Two lines would say half each, and the first is out of date once the second is there.

## Decision

1. **One line, which gets better.** While pages are still looked at, it says what is known so far with *at least*. At the end the number stands alone. A part that could not be compared is named as one that cannot be told.
2. **That nothing was changed is said only of a comparison that ended**, and never while one runs (ADR 11105, point 4).
3. **Whoever signed stays in it.** Where nobody a person trusts stands for the name, the sentence on the change is followed by *Who signed cannot be confirmed.*
4. **A signature that does not hold keeps the line of the check.** *Do not rely on this* is the worse news, and nobody can say where such a file was changed.
5. **A line a person closed stays closed** when it only gets more exact, and comes back where it now warns and did not before.

## Not chosen

*A second line*: the page would move twice, and of two lines about one signature a person reads the first.
