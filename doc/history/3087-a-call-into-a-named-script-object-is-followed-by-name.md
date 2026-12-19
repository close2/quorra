# 3087 — A call into a named script object is followed by name

2026-12-19, `pdf-viewer-lane7`, branch `round-3087` on `main` `4821953ac`. ADR 8894; ADRs 8895 to 8901 and Q2587
are unused.

- **Script objects** (ADR 8894, closing ADR 8854's named gap): `xfa_form::template` keeps each named, non-blank
  `script` a subform's `variables` holds as `Container::script_objects` (XFA 3.3 pages 95, 376–377).
  `generated::scripted` follows a withheld `initialize` or `docReady` script's `object.function(` call to the
  object in scope (the script's container, then up its ancestors, same language) and reads the function's text,
  found by its declaration (JavaScript's `function name(` or `name = function`; FormCalc's `func` … `endfunc`,
  pages 1060 and 1066), comments removed, and each call it makes in turn, each function once. Three choices toward
  the producer's page: a qualified call whose object is above no container matches by name anywhere; an object
  that declares no such function is read whole; a FormCalc user function's name ignores case (page 1075 says so of
  built-in functions only). Nothing runs. `doc/todo/78` section 5 says so.
- **Census** (both corpora, `Scripts::Withheld`; before: clean source at `4821953ac`): corpus 4 of 7 generated
  whole, unchanged; linked 27 → 26 of 53. `xfa_bug1722030_1` (the RESA journal) is now held: its fields'
  `initialize` scripts call `Utils.hideIfEmpty(this)`, whose `Utils` script object's `hide` sets
  `aField.presence = 'hidden'`, so without scripts its empty fields show where its producer hid them. The
  scripted row holds 17 documents (was 16) and is said 449 times (was 262).
- **Tests**: `switch::tests` gains two (a presence set through a script object's function held back by name and
  shown at `Scripts::Run`; a call into one that sets none, whose helper compares a presence, shown);
  `scripted::tests` two (Example 10.4's calls name their object, qualified or not; functions found by declaration
  in both languages); `template::tests` one (Example 10.4's object read by name, nameless and `text` variables not).
- **The switch's caller**: not taken. Showing a generated page one is more than a call: the viewer's page pipeline
  installs a `pdf_model` interpretation (text, text layer, structure) per page of the file, a generated form has
  its own page count, and ADR 4294 makes the wiring retake `xfa_filled_imm1344e`'s launch memory band (6.5 to 12.0
  MiB with the read against 1.5 to 3.0). The level is at hand: `Viewer::scripting`, `Scripting::Off` mapping to
  `Scripts::Withheld`. Breaks inside positioned or tiled containers were not taken (the brief orders them after).
- Ledger: rows I.3, K, K.1 and K.2 cite the files, all `implemented` before and after. Owner audit files: none
  edited. Stamps: none named.

**Gates.** `final.sh` (`-p` xfa-form and its 32 reverse dependencies; fuzz; pdf-model's walks; the census), one run,
both stamps equal: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (10052 of 10052; audit-diff: 0 failed, 0
expected), doc 0, conf 0 (560 of 560, `records` left out), fuzz 0, corpus 0, raster_golden 0, drawn_while_read 0,
audit_diff 0, census 0 (26 linked, 4 corpus). `records` was run alone on this paragraph afterwards.
