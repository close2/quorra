# 2866 — one budget across a filter chain's stages, and the field names an action chain reads

2026-12-13, `pdf-viewer-lane7`, `round-2866` (`main` at 64f75d73f), a parsers round on two hostile-input
findings from the audit queue: 2387-Y03 and 2497-D07. ADRs 7133 and 7134.

- **2387-Y03** (ADR 7134, after ADR 3949). Three chain loops gave every stage the whole
  `document.limits()`: `pdf-archive`'s `ascii_stage_cut_short`, `pdf-archive-convert`'s
  `each_stage_in_front_of_the_codec` and `pdf-transform`'s `lossless_chain`. Each now holds one
  `pdf_syntax::filter::ChainBudget`, the reader's own construction, and runs every stage through
  `decode_stage`. One test per site: a chain whose stages each fit the bound and whose sum does
  not. The converter's walk returns `TooLarge` naming the chain's bound, and the row and the
  optimiser answer not judged and not decoded. Each has a control, and each failed with the budget
  rebuilt per stage.
- **What Y03 found besides.** `ASCIIHexDecode` checks no length bound, so `decode_stage` charges
  that stage's output without refusing it. The `pdf-archive` test therefore plants its overrun in
  front of the ASCII stage. Closing it is a check in `pdf-syntax`, beside the stage (ADR 7134).
- **2497-D07** (ADR 7133). ADR 6118 had already bounded the walk's array *entries*. What was left
  was the bytes: one shared `/Fields` entry holding a mebibyte string, named by 255 `ResetForm`
  actions, decoded 255 MiB of names. The walk now holds a second allowance,
  `model/action-name-bytes`, of ADR 4455's `DISPLAYED_TEXT_BYTES` (2^24; the walk is one host-side
  read). It charges the direct strings of `/T` and `/Fields` before each action is read. An action
  past it is not performed, and the cut is recorded. The bound is listed in `pdf-archive`'s
  `CUTS`. Test: `syntax_suite` `hostile_walks::a_shared_field_name_named_by_every_action_of_a_chain_is_read_under_one_allowance`
  reads 16 actions and names the cut. With the charge zeroed, the child aborted at its 64 MiB
  ceiling.
- **Left**, in order: the one string each of `URI`, `Thread`, `Named` and a file specification reads
  is still uncharged (ADR 7133); `ASCIIHexDecode` under a chain budget (ADR 7134).
- Ledger: §7.3.8.2 and §12.6.2 stay `implemented`, and each gains this round's tests. Teaching walk
  `how-a-document-becomes-pdfa.md` Stage 3 re-read whole and stamped. Nothing in it changed, because
  it does not describe a chain's decode.
- Queue: `2387-Y03 FIXED r2866 (ADR 7134; tests file_structure, streams, optimize_images
  ::a_chain_whose_stages_together_pass_the_bound_*)`; `2497-D07 FIXED r2866 (ADR 7133, after ADR 6118;
  test hostile_walks::a_shared_field_name_named_by_every_action_of_a_chain_is_read_under_one_allowance)`.

**Gates.** The round's gate script on the final source (stamps equal): fmt 0, clippy 0, bins 0,
windows 0, nextest 0 (9031 passed, 85 skipped; audit-diff: failed 0, expected 0), doc 0, conformance
100 on this record's placeholder, then 0 rerun alone on this record (after a second edit that took a path outside the tree out of it), model_corpus 0, raster_golden 0,
drawn_while_read 0.
