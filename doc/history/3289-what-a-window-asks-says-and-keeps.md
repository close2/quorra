# 3289 — What a window asks, says and keeps

2026-12-24, `pdf-viewer-lane7`, `round-3289` at `3f7972f73`. Entries of reviews 2307, 2325, 2375, 2731, 3174 and 3200, each checked against
today's code first.

- **2375-F01, mended** (ADR 10050). `quorra` alone named the field being typed in by a point. It keeps the widget now.
- **2375-F02, mended** (ADR 10051), in the core and so in every window. An undo keeps what a reset, an import or a script had set. Undoing an
  edit takes back also what the document did after it, which is a choice.
- **2375-F03, mended** (ADR 10052). A full field leaves out what was entered, not its last character.
- **2375-F04, mended** (ADR 10053), decided once for every window and the C interface.
- **3174-H13, mended** (ADR 10054). A close over changes in no file asks once, and go ahead always closes. The confined windows still say
  it afterwards (ADR 9568).
- **2325-Y01, Y03, Y07, mended** (ADR 10055). `republishes` named `Command::Focused` already, by ADR 7405; the focus it published was
  still the window's.
- **2325-Y02, the C interface's part.** `quorra_structure_unreached` was what was missing. The Windows application reads none of it yet and does
  not say so; both are left.
- **3200-P03, mended** (ADR 10056). Its test was run on the old code and was refused as the review says.
- **2731-W05b, gone.** ADR 4075 decides a form that leaves nothing once, and ADR 6709 holds a redaction to a million nested streams.
  `hostile_form_chain.rs` holds the entry's own file, forty levels ending in a path never painted, to ten seconds and 64 MiB, so no test was added.
- **2307-S01, where it stands.** `quorra`, `quorra-gtk`, `quorra-qt` and a C host parse the document in their own process, with no system-call
  filter; `quorra-confined` and `quorra-gtk`'s confined window parse it in a worker under seccomp and Landlock. The owner answered in
  `doc/questions/A1128` that the worker becomes the default once it is measured, with an in-process choice said in the title. ADR 4256 measured it
  and found the turn back and the open too slow, later rounds cut both, and the default has not been switched.
- **The tests.** That of 3200-P03 failed before its fix. The others were written beside theirs and were not run on the old code; what each would
  have met there was read, not seen.
- **The teaching walks.** Stages 1 and 4 of the form walk were read and stamped. Its stages 2 and 3 are corrected where this round made them
  false and are not stamped: files other rounds changed made them stale first, as with every other stage the gate names.
- **Not measured.** What a publication per scrolled frame costs on a heavy page. ADR 0228's figure is a page turn's.


**Gates.** `final.sh` once over `pdf-model` and everything that depends on it: fmt, clippy, bins, Windows lint, nextest (10 948 passed), engine,
doc, the .NET host, fuzz check, gates and release builds, `raster_golden`, `drawn_while_read`, `pdf-model`'s corpus test, and the counted rows of
`turn_path` and `launch_path` (no clock) exit 0. Conformance without `records` exited 100 on
`every_stamped_stage_was_read_after_its_files_last_changed` alone, for the reason above. `records` was run alone after this paragraph: exit 0.
