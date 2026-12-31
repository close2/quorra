# 11527 — A line is said again in one way

Status: accepted, 2026-12-31. Joins ADR 11464 (the comparison) and ADR 11487 point 4 (the issuer's answer).
Code: `Messages::say_better`, `Messages::raise_anew`, `signed_changes::line`.

## Context

Two rounds beside each other let the line on the signatures be said a second time: one when the comparison with what was signed had ended, one when an issuer had answered. Each had its own words for the line
and its own rule for a hidden one. Put together, an issuer's answer would have taken the sentence about the changed amount away again, for the second round knew nothing of the comparison.

## Decision

1. **The line is made in one place**, `signed_changes::line`: with what the comparison found, where there is one. Whoever says the line again asks there, so no later word says less than an earlier one.
2. **It takes the place of the one that stands**, in one function, and a screen reader is told where the words became others.
3. **One the person hid comes back where it answers what they did**: they asked an issuer, or had the lists of trust read. After a comparison, which they did not ask for, it comes back only where it is a warning
   and the hidden one was none. What it would say is kept with the hidden one (ADR 11528).

## Not chosen

*Two subjects, one for each source*: two lines about the same signature, of which one is always behind *1 more*.
