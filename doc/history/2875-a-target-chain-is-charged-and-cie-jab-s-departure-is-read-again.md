# 2875 — a target chain is charged, and CIEJab's departure is read again

2026-12-14, `pdf-viewer-lane7`, `round-2875` (`main` at d2b542c7b), a clause round: round 2870's Left
and §7.4.9's departed row. ADRs 7205 and 7206.

- **The strings left uncharged** (ADR 7205, after ADR 7166). Read against the code, they were three
  cases. A `GoToE`'s `/T` chain holds every `/R /C` step's `/N`, or `/P` and `/A`, in the path it
  keeps, and was already bounded at `MAX_TARGET_DEPTH` (32 steps, a longer chain refused);
  `target_chain_bytes` now charges the chain as far as the reader follows it. A `GoToR`'s `/SD`
  identifier, which ADR 7166 did not list, is copied into the action and is charged too. A
  destination named by string or name is held by no action: a `GoTo` looks it up, a `GoToR` or
  `GoToE` keeps the file's shared `Object`. Its one copy, the `Name` the catalog `/Dests` lookup
  built, is gone: `pdf_syntax::Dictionary::get_bytes` borrows the key. So it is charged nothing,
  by ADR 7166's own rule for `Named`.
- **Tests**: `syntax_suite` `hostile_walks::a_target_chain_*` (four actions of a four-step chain of
  mebibyte names), `a_shared_structure_identifier_*` (fifteen, each also charged its `/F`) and
  `a_destination_named_by_every_action_*` (all 255 performed, no cut). With the two charges
  reverted, both children aborted at their 64 MiB ceiling.
- **§7.4.9 stays `departed`, for the reason ADR 5765 gave** (ADR 7206). §7.4.9 in `doc/md/`, T.801
  M.9.2.4 and Table M.25, ADRs 2793 and 2863, and the twelve ADRs the departures list names (3709,
  4144, 5741, 5765, 5982, 6311, 6581, 6661, 6669, 7053, 7069, 7165) were read; a Sonnet reader took
  the twelve and `doc/questions/`. Drawing 19 still owes CIECAM97s's inverse model, which no held text
  defines, and viewing conditions the `EP` field does not state. A828 restates A348's decline. The
  note's opening now states that reason, naming ADRs 2793, 5765 and 7206, and has lost its re-pricing
  and re-reading sentences.
- **Left**: none from this round.
- Ledger: §7.4.9 `departed` → `departed` (note). §12.6.2, §12.6.4.3, §12.6.4.4 and §12.3.2.4 stay
  `implemented`, and each gains this round's tests. Teaching walk `how-a-page-lands-on-the-screen.md`
  Stage 1 was re-read whole for `object.rs` and stamped. Nothing in it changed, because it names no
  dictionary lookup.

**Gates.** The round's gate script on the final source (stamps equal, cf3b5010b0f1fba3): fmt 0, clippy 0,
bins 0, windows 0, nextest 0 (11314 passed, 93 skipped; audit-diff: failed 0, expected 0), doc 0,
model_corpus 0, raster_golden 0, drawn_while_read 0, fuzz 0; conformance 100 on this record's
placeholder alone (539 of 540 passed), then 0 rerun alone on this record (540 passed); its `records` tests 0 again after the figures were written in.
