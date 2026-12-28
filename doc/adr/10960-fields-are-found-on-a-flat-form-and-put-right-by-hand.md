# 10960 — Fields are found on a flat form and put right by hand

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3461. Clauses: ISO 32000-2 §12.7.4, §12.7.5, §12.7.4.3. Keys in square brackets are rows of
`doc/products/selling-features-sources.md`.

## Context

**In the products.** Prepare a form: the program looks for lines, boxes and words before a colon and lays fields over them; a side pane lists them;
the person drags, renames, sets kind, order and sums [A-form, X-forms, W-form]. It goes wrong with fields where none belong, names such as Text1, and
an order for the Tab key that jumps.

**In ours.** Fields that exist are filled, calculated and checked (`crates/pdf-model/src/aform/`, `crates/pdf-model/src/variable_text.rs`). No field
can be made.

## Decision

Two things, of which the first is worth more to most people.

1. **Fill a form that has no fields.** Clicking on a line or into a box of a flat form offers a place to type that fits it. What is typed is a free
   text comment, as today (`menu.rs:241`), set to the line. Most people who meet a flat form want to fill it once, not to design it.
2. **Make it a real form**, for those who hand it out: **Find the fields** proposes, each proposal is a dashed frame to accept or remove, names are
   taken from the words beside it, and the order follows the page. A property bar has name, kind, required, and the ready-made formats for number,
   date and sum that we can already run.
3. Every step is undone singly. Nothing is a field until accepted.

**Beneath the window.** §12.7.4 and §12.7.5 through the edit log and an update; a detector over lines and boxes of the display list and the words
beside them, by rules, without a model.

**Scope.** The first part needs nothing. The second makes widgets: the section on authoring in `CLAUDE.md` would need the editor amendment, that a
person may add form fields to a page a producer made.

**Size.** First part two rounds; second five to seven.

**Left to the owner.** Whether the second part belongs to the editor (3459 has the editing itself).

**In charge.** This ADR for its first part. The second part is ADR 10834, point 4, and is counted there.

## Not chosen

- Scripts of one's own in a field's properties: writing programs into documents is what readers fear. The ready-made formats are enough.
- Finding fields by a service on the network.
