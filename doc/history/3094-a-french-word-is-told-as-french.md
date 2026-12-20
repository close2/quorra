# 3094 — A French word inside an English paragraph is told as French

2026-12-20, `pdf-viewer-lane6`, branch `round-3094` stacked on `round-3089` (`d78c01e8b`, on `main` `c7ae6b6e1`).
ADR 8950 (8951 to 8957 unused); no question. Lane 6, audit queue Q058 from the front: 2325-Y09, then Y05.

- **2325-Y09** (ADR 8950): held. `spoken` kept each run's language from `pdf_model::accessibility::speech`, with
  the element's language as the default, instead of joining the text alone. `AccessibilityNode::name_languages`
  and `TextLine::languages` carry `(offset, tag)` runs from 0, the outline titles' shape, empty where everything is
  in the node's language, with `""` for §14.9.2.2's unknown language; a caret line's runs come from
  `language_at`, the innermost sequence stating a `/Lang` around each code, and an untagged page's lines from the
  catalog's `/Lang`. Each hop carries them: the confined protocol (a host refuses offsets that do not rise from 0
  or fall inside a character), the C ABI's new `quorra_structure_language_run` and
  `quorra_structure_line_language_run` (additive; `QUORRA_ABI_VERSION` unchanged; the .NET interop declares both),
  and the AccessKit publisher, which cuts a line's runs where the language changes and sets each run's language.
  AT-SPI publishes that as the `language` text attribute. A label has one language, so the name's runs reach hosts
  through the ABI and the protocol, and the person through the page's text interface.
  Tests: viewer-core `a_french_word_inside_an_english_paragraph_is_carried_to_its_node` (before, no `fr-FR`
  anywhere on the node); viewer-confined `every_panel_answer_round_trips` now carries both fields, and
  `a_language_run_a_host_could_not_slice_by_is_refused`; viewer-accessibility
  `a_change_of_language_inside_a_line_is_a_run_in_that_language`; viewer-ffi's C program refuses a run past the
  last node, and the header, interop, query-list and entry-point counts (470 to 472) agree.
- **2325-Y05**: not started. The fan-out cut is dropped in pdf-model's `identified_children`, so the fix owes
  pdf-model's corpus gates on top of viewer-core, the protocol, the ABI and the status group. That is a round of
  its own once this one lands.
- **Ledger**: §14.9.2 to §14.9.2.4 stay `implemented`. Owner audit files: none.
- **Teaching**: re-read whole: the text walk's Stage 3 (one sentence added on the line and name languages, and
  ADR 8950), its Stage 5, the page walk's Stage 7 and the form walk's Stage 1 (unchanged); all four stamped.

**Gates.** `final.sh` ran once on the final source and covered viewer-core and its nine reverse dependencies, plus
fuzz and the Windows lint. Both stamps were equal. fmt 0, clippy 0, bins 0, Windows lint 0, nextest 100, doc 0, fuzz
0, conf 0, audit_diff 0. nextest: 2 594 of 2 605 passed. The 11 failures are all viewer-device `renderer::gesture`,
`renderer::sharp` and `renderer::thread` tests, and every one tripped `gpu_lock`'s hang marker. A frame section on the
shared card hung with an amdgpu GPU fault, and no hardware section runs until a person reads `journalctl -k` and
removes `/run/lock/gpu.lock.pdf-viewer-hung` (ADRs 2665, 2740). They and round 3089's two are owed on hardware;
no file this round changes is a device path. `records` alone was run on this record: exit 0.
