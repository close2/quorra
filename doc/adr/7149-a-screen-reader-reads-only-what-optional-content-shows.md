# 7149 — A screen reader reads only what optional content shows

Session 2868. Status: **accepted** and **built**. Completes ADR 7125's point 5. Context: ISO 32000-2
§8.11.3.1, §14.8.2.4, §14.9.1, §14.9.4; ADRs 5557, 7125, 2086. Code: `crates/viewer-core/src/select.rs`
(`lines_for`, `Hidden::shown_before`), `crates/viewer-core/src/viewer/geometry.rs` (`device_lines`),
`crates/viewer-core/src/accessibility.rs` (`spoken`, `Readback::hidden`),
`crates/viewer-core/src/viewer/accessibility.rs`.

## Context

ADR 7125 kept a pointer, a highlight, a copy and the find bar off text that §8.11 hid, and left the
screen reader's surfaces as they were: a caret's lines (`lines_for`, through `device_lines`) and an
element's name in the accessibility tree still read every code of the readback, so a reader who had
switched a layer off heard its words. The question is whether the standard decides this.

## The reading: a permission, not a requirement

- §8.11.3.1 binds drawing ("[t]he content shall not be drawn") and hands every other feature to the
  processor: "[a]n interactive PDF processor may choose whether to use the document's current state of
  optional content groups (and, correspondingly, the document's visible graphics) or to supply their own
  states". A screen reader is such a feature. NOTE 2 is informative; its cursor sentence points to the
  current state.
- §14.8.2.4's `shall` — "page content shall be considered to include all graphics objects in their
  entirety, regardless of whether they are visible" — says what tagged PDF's *content* is, so what the
  structure's ranges cover. It is met: every hidden code is read back and placed (ADR 5557), and the
  ranges still contain it. Its NOTE says a text-to-speech engine "could choose to speak invisible text":
  a choice again, not an obligation.
- §14.9.1 to §14.9.6 say how text is vocalised (language, `/Alt`, `/ActualText`, `/E`), and none of them
  says whether hidden content is. §14.9.4 asks replacement text to be "equivalent to what a person would
  see when viewing the content", which is the direction this program takes.

So no clause requires either answer, and this ADR records the choice the permission allows.

## Decision

1. **A screen reader reads the current state, as a pointer does.** `lines_for` leaves out a code whose
   `Placed::presence` is `HiddenByOptionalContent`, so neither an untagged page's `DrawnText` nor an
   element's caret lines stand on one. `device_lines` writes the space between two shown glyphs from the
   readback *less* its hidden bytes (`Hidden::text`), so `Left`, a hidden section, `Right` reads
   `Left Right` and not `LeftRight`.
2. **An element's name leaves the hidden bytes out.** `spoken` speaks each span less its hidden bytes
   and rebases §14.9's substitutions onto what is left (`Hidden::shown_before`). A `/Alt` or `/E` lying
   wholly inside a hidden section is not spoken; one enclosing a hidden section is a phrase for the
   whole sequence and is spoken once. A structure element's own `/Alt` is unchanged: it is the
   element's, not the content's.
3. **Rendering mode 3 is shown content** (ADR 7125) and is still spoken: that is §14.8.2.4's NOTE case.
4. **Turning a layer on** through `Command::SetGroup` interprets the page again, and its text is read.
5. **Extraction and redaction keep everything**, as ADRs 5557 and 7125 say.

Why the current state and not all content: a document's layers are often alternatives — one language
on, another off — and a sighted reader and a screen reader of the same window should be given the same
text. The cost: a structure element whose every content item is hidden still stands in the tree, named
by its `/T` or its `/Alt` if it has one; leaving such an element out is a separate question.

## Consequences

- Tests: `viewer-core` `select::a_screen_reader_s_lines_leave_a_hidden_section_out`; `headless`
  `a_screen_reader_reads_nothing_of_a_layer_that_is_off_and_all_of_it_once_it_is_on` (an untagged
  page's lines, a tagged `P`'s name and lines, an `/Alt` inside the section, mode 3, and `SetGroup` on).
- Every host follows without an edit (`viewer-accessibility`'s bridge, GTK, Qt, the C ABI): none computes
  text, each publishes the tree `viewer-core` answers.
- A page with a hidden code pays one pass over its text layer per element's lines; a page with none
  pays the same single pass `lines_for` already made.
