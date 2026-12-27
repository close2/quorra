# 10656 — A print's question says a changed value first, and every window has the list

Status: accepted. Session 3425. Findings 3423-C03, C07 and C08. Builds on ADRs 4337, 4797 and 10555.

Code: `crates/viewer-host/src/printing/losses.rs` (`by_kind`), `restriction.rs` (`Question::with_each`), `print_route/panel.rs`,
`crates/viewer-ui/src/chrome/print.rs`, `crates/viewer-qt/src/host/printing.rs`.

## Context

What a print would leave out is counted by kind, eight kinds at most. The kinds stood in the order they were met, so nine harmless
annotations in front could push out the one line that matters: a field that prints 1 where its value is 1000. Who has the paper cannot see
that. A missing stamp at least leaves a gap. And the list of every mark was shown by the two GTK windows only; the others said counts.

## Decision

- **A field that would print another value comes first, then one that would print none**, the first four of each by name with what is printed
  and what the value is, the rest counted. They take no place from the eight other kinds.
- **What a job for no paper comes to stands before the losses**, since the losses may be many.
- **Every window has the whole list, and the question says so in its second line.** The GTK windows and `quorra-qt` scroll it. The cards of
  `quorra` and `quorra-confined` show it from the line the person has scrolled to, by the arrows and Page Down, with how many lines stand
  above and below. What a yes does and the keys stay on the card whatever the list is.
- **A C caller asks for the list** (`QUORRA_PRINT_HELD_EACH`, and `quorra_window_print_losses` for a window) and shows it as it can.

Four is a choice: a form has few totals, and a fifth line helps nobody who has read four.

## What it costs

- The card can be answered without scrolling. It says that there is more; nothing makes a person read it.
- A line longer than 600 bytes is shown in pieces, so the counts are of pieces and not of marks.
- A field's name of hundreds of letters can push its values out of its own line in the question. The list has the line whole.
