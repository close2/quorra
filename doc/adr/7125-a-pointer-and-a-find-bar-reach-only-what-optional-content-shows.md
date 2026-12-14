# 7125 — A pointer and a find bar reach only what optional content shows

Session 2865. Status: **accepted** and **built**. Supersedes the last paragraph of ADR 5557. Context:
ISO 32000-2 §8.11.3.1, §8.11.3.2, §9.3.6; finding 2669-F01; ADRs 0118, 0225, 2856, 5557. Code:
`crates/pdf-model/src/content/report.rs` (`Placed::presence`, `Presence`),
`crates/pdf-model/src/content/text/show.rs`, `crates/pdf-model/src/content/text/readback.rs`,
`crates/viewer-core/src/select.rs` (`reachable`, `Hidden`), `crates/viewer-core/src/viewer/geometry.rs`
(`selected`), `crates/viewer-core/src/viewer/editing.rs` (`logical_selection`).

## Context

ADR 5557 settled that every code a page shows is in `Interpretation::text_layer`, a code inside a
hidden optional-content section included, because the redaction reads that layer by index. Its last
paragraph left a consequence standing: a drag over where the hidden text would sit selected it, as
it selects mode 3's invisible text, because nothing in `Placed` told the two apart. That paragraph
also said the specification says nothing about selection. It does say something, and it is a
permission. §8.11.3.1, after the rules for hidden content:

> Other features in interactive PDF processors, such as searching and editing, may be affected by the ability to selectively show or hide content. An interactive PDF processor may choose whether to use the document's current state of optional content groups (and, correspondingly, the document's visible graphics) or to supply their own states of optional content groups to control the graphics they process.

Its NOTE 2, which is informative, sorts the features: tools that track the cursor "need to honour
the current on-screen visibility", a full-text search engine "is likely to need to process all
content", and export filters "could choose" either. So the standard hands the choice to the
processor, feature by feature. It does not leave the question unread.

## Decision

1. **`Placed` says whether §8.11 hid its code.** It gets a typed field, `presence: Presence`, with the
   two values `Shown` and `HiddenByOptionalContent`. It is not a flag word. The interpreter sets it from
   `is_hidden` where it places a code and where §14.8.2.5.3's reversal appends one. A show string lies
   wholly inside or wholly outside a section, because no marked-content operator can occur inside it.
   §9.3.6's rendering mode 3 is not hidden content: it is content the page shows that makes no mark,
   and its codes are `Shown`.
2. **What a window offers a pointer is what the screen shows.** It is the current state, which the
   sentence above permits: `position_at`, `over_text` and `quads_for` skip hidden codes, and the
   selection's text leaves out the bytes they read back as (`select::Hidden`), along with the
   whitespace the readback put in front of them. So a drag across `before`, a hidden section, `after`
   copies `before after`, and a drag over the hidden section alone selects nothing. The copy in logical
   order splits each structure piece around the hidden bytes in the same way. NOTE 2's cursor sentence
   points the same way, and a highlight over blank paper copying words nobody can see would offer the
   reader text that is not on the page.
3. **The find bar is a feature of the window, not a full-text search engine.** It searches what the
   screen shows: a match cannot begin on a hidden character, and the comparison steps over hidden
   characters, so a phrase the screen shows whole is still found across a hidden section. Its
   highlight comes from `quads_for`, so it covers no hidden glyph. NOTE 2's "full text search engine"
   is an index over the whole document, which this program does not build.
4. **Extraction and redaction keep processing all content**, as ADR 5557 requires. `Interpretation::text`
   and `text_layer` are unchanged apart from the new field, and `pdf-transform`'s `redact` still removes
   the hidden section's codes. Turning a layer on through `Command::SetGroup` interprets the page
   again, and its codes come back `Shown` and selectable.
5. **A caret's lines (`lines_for`) and the accessibility tree are not changed here.** They read the
   structure's ranges, and how a screen reader should treat a section the reader has switched off is
   a separate question.

## Consequences

- Tests: `pdf-model` `text_layer::text_on_a_layer_that_is_off_is_read_back_and_placed_but_not_drawn`
  and `invisible_text_is_placed_too` (each code's presence); `viewer-core`'s `select` unit tests
  (pointer, highlight, copy, find and mode 3 over a hidden middle word); `viewer-core` `headless`
  `a_drag_selects_nothing_of_a_layer_that_is_off_and_all_of_it_once_it_is_on` (the drag either side,
  over the section alone, over mode 3, and after `SetGroup` turns the group on). `pdf-transform`
  `redact::text_on_a_layer_that_is_off_is_removed_as_drawn_text_is` stays as it was.
- Every host follows without a change of its own, because no host computes a character: each sends
  the pointer, and `viewer-core` answers the selection (`doc/teaching/how-text-is-selected-and-copied.md`
  stage 3).
- A selection whose range contains hidden bytes allocates its text instead of borrowing it. A page
  with no hidden code pays one pass over its text layer, and nothing else.
