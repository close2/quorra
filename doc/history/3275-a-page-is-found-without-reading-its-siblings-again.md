# 3275 — A page is found without reading its siblings again, and a page that leaves takes its typing with it

2026-12-24, `pdf-viewer-lane7`, `round-3275` at `95fad0dc3`. Answers ADR 9944's open question and what was open and free of reviews 3224,
3225, 3229, 3231, 3235, 3237, 3238 and 3240 to 3242.

- **Finding a page** (ADR 9985). What a lookup passed is noted beside the document. `find_page_kinstructions` was 6303 .. 6432 and is
  15.93 .. 16.37, over six pairs reading 16.094 to 16.202 where they read 6367.38 to 6367.51. No other band moved. Old and new code gave the same
  answer at every index of 8194 documents, damaged trees among them.
- **Typing and the wheel** (3224-S03, ADR 9986). A field whose page leaves the window is committed, in the GTK, Qt, C and confined GTK windows.
- **A document reached by an action** (3238-S1, ADR 9987) performs its open action, moves nowhere from a place the action named, and goes on to
  no further document.
- **Arrays of numbers** (3231-S01, ADR 9988). Fourteen readers closed the gap an element that is no number left. They stop there now.
  `/Rect` in `view/script_annotations.rs` and `pdfua.rs` reads the old way still.
- **Gone when looked for.** 3237-C03, by ADR 9879. 3242-C04: every answer is checked now, or only says a sentence.
- **In round 3261's tree.** 3224-S01, S02, S05 to S08 and 3225-S01.
- **Not taken.** 3224-S04 wants a Windows desktop. 3229-S01 and S02 are test instruments. 3225-S02 and S03 lie in files 3261 has open.
  3235, 3240 and 3241 are redaction's and the converter's.
- **`22060_A1_01_Plans.pdf` is noise.** Six readings an arm overlap: 4.069 to 4.077 G on the base, 4.064 to 4.074 G here. With one
  rayon thread three readings an arm agree to 0.001 %, 3.93445 G on both. The spread is the pool's own: 0.2 % here, and 3267
  took its two readings at a load near 300.
- **Red without its fix.** Each new test failed on the base or with the fix taken out.

**Gates.** `final.sh` over the crates changed and everything that depends on them: fmt, clippy, bins, Windows lint, nextest (11 213 passed), engine, doc,
fuzz check, programs, `raster_golden` (no line moved), `drawn_while_read`, `pdf-model`'s corpus test, and the counted rows of `turn_path`
and `launch_path` (no clock) exit 0. Conformance without `records` exited 100 on `every_stamped_stage_was_read_after_its_files_last_changed`
alone. Six stages whose files only this round had changed were re-read, the page tree's corrected, and stamped. The eighteen left
rest also on files the base had changed since their stamps, and are not stamped. `records` was run alone after this paragraph: exit 0.
