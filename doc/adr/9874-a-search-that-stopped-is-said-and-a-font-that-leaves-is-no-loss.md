# 9874 — A search that stopped is said, and a font that leaves with its page is no loss

Status: accepted, 2026-12-23. Context: review 3247's C05 and C06; ADRs 9815, 9817, 9870. Code:
`drawn_twice.rs` (`compared_on`), `fenced/reaching.rs` (`Reaching::cut`), `unshown_programs.rs` (`found`,
`all_gone`). Tests: `drawn_twice.rs`, `tests/archive/an_unshown_damaged_program.rs`.

## The question

Two sentences of the report and the file's history could be untrue.

- The search for the pages that draw through a transfer function stops at 4194304 names. It then found no
  page, and the history said that no page reaches one.
- A damaged font program no page shows was counted as the loss `unshown-damaged-program` even where its page
  was kept as a picture and the font left with it. A profile that took the picture and not that loss
  refused the document.

## Decision

- **A search that stopped says so.** Each page is named as not compared, with that reason. A caller that
  refuses what it cannot place keeps its refusal; the one other that reads an absence, whether a fault is in
  an annotation's marks alone (ADR 9871), asks whether the search was cut.
- **A program the output does not hold is no loss from it.** The loss is an entry taken out of a font
  descriptor that stays. What still reaches the program is asked of the output, with each pictured page's
  resources gone, and a font format's row whose every fault is such a program is answered by the picture.

## Cost

One more walk over the objects a file keeps, made only where a font program is damaged and a page is
pictured.
