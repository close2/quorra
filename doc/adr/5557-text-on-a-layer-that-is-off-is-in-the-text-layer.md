# 5557 — Text on a layer that is off is in the text layer

Session 2669. Status: **accepted** and **built**; its last paragraph is **superseded by ADR 7125** (a correction of what two documents said; the code
was already so). Context: ISO 32000-2 §8.11.3.1, §8.11.3.2; review 2321 finding W02; A834's third
answer; ADRs 0118, 2841. Code: `crates/pdf-model/src/content/text/show.rs`
(`place_in_text_layer`), `crates/pdf-model/src/content/report.rs` (`Interpretation::text_layer`'s
doc), `doc/teaching/how-text-is-selected-and-copied.md` step 4. Tests: `pdf-model`
`text_layer::text_on_a_layer_that_is_off_is_read_back_and_placed_but_not_drawn`; `pdf-transform`
`redact::text_on_a_layer_that_is_off_is_removed_as_drawn_text_is`.

## Context

The text walk said, and `Interpretation::text_layer`'s doc comment said, that text on an
optional-content layer that is off is not in the text layer. Review 2321's W02 read the code and
found the opposite: `is_hidden` gates painting and the font reports, and `read_code` and
`place_in_text_layer` ask nothing about it, so every code a hidden section shows is read back and
placed. No test held either reading. The finding asked a failing test to decide which side is wrong.

## Decision

**The code is right and the two sentences were wrong.** §8.11.3.1 hides a section's marks and
nothing else:

> Graphics state operations, such as setting the colour, transformation matrix, and clipping, shall still be applied. In addition, graphics state side effects that arise from drawing operators shall be applied; in particular, the current text position shall be updated even for text wrapped in optional content.

So the interpreter still knows, for a hidden code, everything it knows for a drawn one, and the text
layer keeps one entry per code shown. The reason that is a requirement and not a convenience is the
redaction: `pdf-transform`'s `redact` reads `text_layer` by index and holds its own walk of the
content to the same count of codes (trap 13's calibration), and a layer is a *reader's* setting, so
text on a layer that is off is in the file and is exactly what A834 says a redaction must destroy
rather than leave. A layer that dropped hidden codes would break the count on every page with a
hidden text section, and a count that agreed by accident would leave the hidden text in place.

The specification says nothing about selecting text, so what a window offers a pointer is a choice,
not a reading: today a drag over where hidden text would sit selects it, as it does mode 3's
invisible OCR text. Telling a hidden code from a drawn one at selection time would need the layer to
carry that fact per entry; it is recorded as finding 2669-F01 (low) in the audit queue rather than
built here, because it is a window behaviour with its own tests and this round's finding is about
which of the two documents was true.

## Consequences

- The walk's step 4 and the doc comment state what the code does and why.
- Two tests pin it: the interpreter places and reads back hidden text while drawing none of it, and
  a redaction region over a hidden section removes its six codes while the text on either side,
  before and after the section, survives (the walk's count held across it).
