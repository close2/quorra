# 3283 — The redrawn fonts judged again: what round 3279 fixed, swept and gated

2026-12-24, `pdf-viewer-lane4`, `round-3283` off land-U `360a5bf10`. This record also stands for round 3279, which built its fixes with
targeted tests only. ADRs 10001 to 10005 are 3279's, 10026 is this round's. Findings 3277-C01 to C06 and C08.

- **What 3279 fixed.** A derived `/ToUnicode` holds what the file states and never what this reader assumed (C02, ADR 10001). Content a
  bound left unread leaves no font wholly known, in the redrawing and in the older embedding (C01, C06, ADR 10002). A glyph the window
  could not draw is a named loss (C03, ADR 10003). A redrawn font holds the characters of a field value the conversion lays out (C04,
  ADR 10004). The redrawing says every way it ended (C05, ADR 10005). Filed by it and open: 3279-L01 and L03, medium, L02, low.
- **A font with a code nobody named is declined by its own name (ADR 10026).** At a level that asks a character of every code, such a font
  was redrawn, the output failed, and the report named a row and no font. It is now left out before anything is written, with the reason,
  and the document's other fonts go on. A `/ToUnicode` entry the producer filled with U+0000, U+FEFF or U+FFFE is no character.
- **Against round 3258's outputs.** 4485 documents, eight profiles, five targets, 179400 conversions. 84 are lost over 20 documents, 76
  at 2u and 8 at 2a, and none at 2b, 4 or 4f. 12 are gained, all `isartor-6-9-t01-fail-a.pdf`, a form whose field shows characters its
  pages do not (C04). No picture is added or saved. Without 3279 the same tree writes all 84, so 3261 and 3267 lost none.
- **Every lost document was opened.** Each shows codes nobody stated: subsets numbered from 0x21, Wingdings and other symbol faces,
  glyph names in no list (`integraldisplay`, `circle6`), a code outside `/ToUnicode`, and `443752.pdf`, whose producer wrote `.notdef` for
  21 and 25 of its codes. None is a fault.
- **Round 3258's corrected figures.** Over its base 557 conversions are gained and not 629, over 115 documents and not 131: 230 at
  2u, 148 at 4, 136 at 2b, 40 at 2a, 3 at 4f. None is lost. The 153 with fewer pictures hold, but 106 are at `at-least-a-scan` and 47 at
  `state-every-loss`, where its record names the first alone.
- **Doubt 1, one unnamed code costs the font at Level U.** At 2u, 131 documents have a font left out for it under some profile. Under
  `at-least-a-scan` 182 of the 433 refused at 2u are stopped by the rows about characters alone, 24 at 2a; no picture is offered there.
  The answers open to a profile, U+FFFD at a loss of its own first, are item 7 of `doc/todo/72` section 4, for the next converter round.
- **Doubt 3, one array past its limit.** Of 4485 documents 4458 open, and none has content left unread or a walk stopped short.
- **Doubt 4, form appearances constructed twice.** Over the fourteen largest forms at 2b under three profiles, instructions move by
  0.3 % at most; the dearest, `issue6127.pdf`, goes from 27.73 G to 27.76 G. Nothing to mend.
- **veraPDF.** The 273 outputs with a redrawn font at 2u, 2a and 4f and the 8 gained at 2b and 4, each at its own level: all pass.
- **Red first.** The placeholder test fails without the fix, U+0000 read back as the character; the guess test's `not_redrawn` was empty.
- **Teaching.** Read whole and stamped: all of `how-a-document-becomes-pdfa.md`, stages 1 to 4 and the walk of
  `how-a-glyph-reaches-the-screen.md`, stages 2 and 3 of `how-a-page-lands-on-the-screen.md`, stage 5 and the walk of
  `how-a-form-field-is-filled.md`, stage 1 and the walk of `how-text-is-selected-and-copied.md`.
- **Left.** Stages stale for other rounds' files, for the train's clerk: `form` 2 and 3, `page` 7, `signature` 3 to 5 and its walk, `text` 2, 3
  and 5. `doc/pdfa-remedies.md` lists `to-unicode-present` as owing no remedy, which item 7 contradicts. `redrawn.rs` meets round 3274
  in `Trials::stands`: both changes stay.

**Gates.** fmt, clippy, bins and the Windows lint exit 0; nextest 0 over 33 crates (11708 passed). rustdoc exited 101, a constant
3279 made public linking a private item (`variable_text.rs`); after that comment changed, rustdoc of the four crates, clippy of `pdf-model` and fmt exit 0. Conformance exits 100, one test red: the
teaching stages named above as the clerk's. The walks `archive_corpus`, `pdf-model`'s corpus, `drawn_while_read` and `raster_golden`, and the
counted rows of `turn_path` and `launch_path`, exit 0; no clock was taken and no band, floor or baseline moved.
