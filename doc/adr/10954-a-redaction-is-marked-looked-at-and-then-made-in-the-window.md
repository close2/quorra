# 10954 — A redaction is marked, looked at and then made, in the window

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3461. The look before and after is ADR 11741. Clauses: ISO 32000-2 §12.5.6.23. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** Two steps everywhere: mark by dragging over text, a picture or a rectangle, on many pages if wanted; then Apply, a warning, and a
new file. Until the save it can be undone, after it nothing can [A-redact, F-manual p. 371, N-redact, W-redact]. It goes wrong when the marks are
never applied and the text lives on under a box, when the original is overwritten [T-redact], and when a blur can be guessed.

**In ours.** The hard half. `crates/pdf-transform/src/redact.rs:368` removes the content, writes a new file, reads it back, and refuses by name what
it cannot prove (`crates/pdf-transform/src/redact.rs:128`). It is reached by a command line; the menu has nothing (`crates/viewer-host/src/menu.rs`).
It says too that the width of a removed word stays.

## Decision

Yes, and early: the machinery is better than what is sold and nobody can find it.

1. **Edit > Redact…** turns the pointer into a marker. Marked places show a red frame with the text still readable, and black while the pointer is on
   them: one sees what will go before it goes.
2. A bar stays as long as marks exist: **3 places marked. Nothing is removed yet.** with Remove and save as…, and Discard the marks. Closing with
   marks asks.
3. Removing never writes over the original. The new name is proposed.
4. Then the **report**, in words: what was removed, where; what could not be removed and why; what stays by choice, the width of the gap among it; and
   where else the words still stand, with ADR 10956 one press away.
5. A page refused is shown, and the new file is not written until the person says that it may be without that page.

**By system.** The save dialogue is each system's own.

**Beneath the window.** Marks are redaction annotations and live in the edit log; one new edit in `crates/viewer-core/src/command.rs:1329`. The
removal runs in the confined worker of `quorra-transform`.

**Scope.** None of `CLAUDE.md` needs to change for removal (`doc/questions/A64-is-applying-a-redaction-owed-or-excluded.md`). A fill colour and words
over the gap are composed marks. `doc/scope-ratifications.md` lets in a plain fill of one colour, drawn after the content is gone; words stay on the far side.

**Size.** Three rounds.

**Answered** (`doc/questions/A2948`). Yes: one colour, no words, after the content is gone.

## Not chosen

- Blurring or pixels in place of removal [X-redact]: it looks like redaction and is not.
- Turning the page into a picture where the cut is hard, as Foxit does: offered only as a named choice of the person, never silently.
- Applying inside the open file: an update appends, and the words would still be in it.
