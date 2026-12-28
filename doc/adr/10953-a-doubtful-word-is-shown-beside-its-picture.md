# 10953 — A doubtful word is shown beside its picture

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3461. Clauses: ISO 32000-2 §9.3.6. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** After recognition Acrobat walks through the suspects: a box on the page, the picture of the word, a field with what was read,
Accept goes on [A-suspects]. Foxit does likewise [F-manual p. 131]. It goes wrong by length: a poor scan has hundreds, and nobody finishes.

**In special tools.** ABBYY has a help page on verifying a text; it did not answer, so how that works was not found.

**In ours.** Nothing; it follows ADR 10952.

## Decision

Yes, small, and later than recognition.

1. After reading, one line: how many words are doubtful, with **Look at them** and nothing more.
2. The panel lists each as the cut-out picture above the word read. Type over it, Enter goes on; **Not a word** drops it.
3. The same word read the same way elsewhere is offered to be corrected together, which shortens the list most.
4. Undo takes back each.
5. Without this step the text is still useful: search also finds a word through its usual confusions, and says so.

**Beneath the window.** The engine's own certainty per word crosses from the worker. The corrected text replaces the invisible one of ADR 10952 before
it is saved; after a save, a further update.

**Scope.** As ADR 10952.

**Size.** Two rounds.

## Not chosen

- Correcting by a language model: it writes what is probable, and a wrong name that looks right is worse than a visible error.
- Showing every word for checking.
