# 2993 — FormCalc's grammar, escapes, loops, host errors and blanks, and Code 39's length

2026-12-16, `pdf-viewer-lane5`, branch `round-2993` on `main` `968f97b51`. ADRs 8149 to 8154 (8155, 8156 unused); no
question. Lane 5, the second audit lane: the decision half of Q096 and Q097's two leftovers. Each finding was re-read on
`main` and all eight held; Q096's comment half (F08, 2481-A08, A09) is left for a Sonnet round.

- **2480-F05**: production 96's `ArgumentList` is production 102's, at least one expression, and page 1073 says the list
  "cannot be empty": `foreach x in ()` no longer parses (`parse.rs`).
- **F06** (ADR 8149): `\U` and eight hexadecimal digits is one character by page 1054's longest match; past U+10FFFF is
  `LexError::NoCharacter`; `\u`, the prose's spelling, stays four digits.
- **F07** (ADR 8150): pages 1071–1073 agree: a list that ends in `break` or `continue` is worth 0, so the loop is.
- **F09** (ADR 8153): `Host` returns `HostError` (`Unsupported`, `Exceeded`, `Refused`), each its own `Stop`
  (`Unsupported`, `HostLimit`, `Refused`); the worker classifies `FormError`, so the 10 000-question bound and the
  activation's text are no longer told as "not evaluated by this program". The fuzz target and the census follow.
- **F10** (ADR 8151): `HasValue`'s white space is production 3's four; the sets are named once in `value.rs`.
- **F11** (ADR 8152): `logmars` is held to MIL-STD-1189A paragraph 5.2.7's 32 encoded characters; `code3Of9`, defined
  by a text not held, to the crate's own 1 955, derived from page 440's narrowest symbol across 200 inches.
- **2484-P03** (ADR 8154): a refusal, not a repair: `SoundFormat::refusal` refuses a frame whose whole-byte unit passes
  a run as `SoundError::FrameUnit` in `/C` and `/B`, so every format admitted cuts into runs.
- **2482-I09**: the quarter-ink pixel of `group_constructions` is held to `(149, 139, 135)`, derived by hand from the
  cube's weights and the fixture's corners in the test's comment.
- **Ledger**: rows 11.3.4, 11.6.6, 11.7.2, 13.3, K, K.1 and K.2 were `implemented` and stay so. No owner audit file
  was edited. No teaching stage names the files.
- **Left of Q096**: the comment half. **Of Q097**: nothing.

**Gates.** `final.sh` (`-p` over the touched crates and every reverse dependency of `xfa-barcode`, `pdf-formcalc`,
`pdf-script-worker` and `pdf-media-worker`, with `render-cpu`; 37 crates), stamps equal: fmt 0, clippy 0, bins 0, Windows
lint 0, nextest 0 (10 183 of 10 183, 90 skipped; audit-diff failed 0, expected 0), rustdoc 0, fuzz 0 (a public type
changed); conformance 100, its one failure this paragraph's placeholder (`every_record_since_the_rule_states_its_gates`).
Conformance alone, rerun on this record: 0 (559 of 559).
