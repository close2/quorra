# 10955 — Words and patterns are found and marked for redaction

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3461. Clauses: ISO 32000-2 §12.5.6.23. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** Find text to redact: a word, a list of words, or a pattern such as telephone numbers or cards; a list of finds with boxes to
tick; mark the ticked ones [A-redact, T-redact, S-find]. The dearer editions propose names by an assistant, with a yearly allowance [N-price,
F-smart]. It goes wrong when a find is missed: a word divided at a line's end, a name in a picture, and the person trusts the list.

**In ours.** Finding ignores capitals and joins divided words (`crates/viewer-core/src/select.rs:545`). Nothing marks what is found.

## Decision

Yes, with ADR 10954.

1. In the marking bar, **Find and mark…**: words, one to a line, or a kind (e-mail address, telephone number, card number, date, IBAN).
2. The list shows each with the words around it, all ticked, and a tick on the page's line for all of that page.
3. Below the list stands **what was not looked at**: pages that are only pictures, text without characters, attached files. This line is what the
   products leave out.
4. After the removal the report searches the new file for the same words again and says what it found.

**Beneath the window.** Patterns are ours, fixed and explained; card numbers are checked by their last digit so that fewer false ones are listed. The
search runs a page at a time as today.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** Two rounds.

**Left to the owner.** Which countries' patterns come first.

## Not chosen

- Names found by an assistant: a list that looks complete and is not is the danger here, and the text would leave the machine.
- Regular expressions in the first version. The find bar gets them first (ADR 10982).
