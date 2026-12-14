# 2895 — A save asked before it is written, and an unnumbered heading's level

Lane 6, in `pdf-viewer-lane6` (`main` at `dd76fee3e`). An audit round: queue Q027's last two findings (review 2321),
then Q028's first (review 2325).

**W13.** The premise has partly aged: stage 6's item 1 already said `ViewState::save` walks the view state's edited
values, the log replayed into them (`writing.rs::write_edits` iterates `self.edited`). The diagram did not: its node read
"ViewState::save over the log". It now reads "over the edited map, the log replayed into it". W13 closed.
**W14.** The prose already named the signed-revision refusal (ADR 3992) and the policy's level after `preSave`. It now
names each outcome's event: proceed writes; warn writes, with `Event::Warned`; ask holds `Held::Save` with
`Event::Asking` until `Command::Answer`; refuse writes nothing, with `Event::Refused`. It also says a save not written
still fires `postSave` and not `/DS` (`editing.rs::not_written`). The diagram gains the decision node
(`restriction.rs::verdict`, ADR 2763) and the held/refused branch between `Command::Save` and the write. W14 closed.

**Y11** (ADR 7365). The clause is §14.8.4.5's Table 366 (the brief's "§14.8.4.3, Table 368" names other tables). `H`'s
level "is derived from the nesting of the logical structure within a given Document or DocumentFragment structure
element"; which nesting counts is unsaid, so the count is a recorded reading. `role::unnumbered_heading_level` counts
one level for each `Sect` between the `H` and the nearest `Document` or `DocumentFragment`, at least 1. Only `Sect`
counts, because Table 365 makes it the one grouping type "with consideration for their hierarchy". `tree::elements` asks
it from the page answer's parent chain (`enclosing`, bounded by the answer's length), so `role::map` stays per-element.
`Title` crosses without a level: Table 366 gives it none. Tests: `role::tests::an_unnumbered_heading_takes_its_level_
from_the_sections_around_it` (Part, Div and NonStruct add none; a nested fragment restarts the count) and
`tests/tree.rs::an_unnumbered_heading_crosses_at_the_level_its_sections_give_it` (`Document > Sect > H` is 1,
`… > Sect > Sect > H` is 2, `Title` none). Y11 closed.

**Teaching.** The form walk's stage 6 was re-read whole after the edit and stamped. `stamps.tsv` is unchanged, since
none of its depended-on files changed. No walk depends on `role.rs` or `tree.rs`.

**Ledger.** 14.8.4.5 stays `implemented`. The two tests are added, and the note records `H`'s level as a reading (ADR
7365). No owner audit file was edited.

**Gates.** `final.sh` over `viewer-accessibility`, `viewer-core` and the three crates above the first (`viewer-gtk`,
`viewer-qt`, `viewer-ui`), one stamp at both ends. A first run failed clippy and the Windows lint on `doc_markdown`
(an inline quotation's bare type names in two test comments, now paraphrased). The run on the final source: fmt 0,
clippy 0, bins 0, windows 0, nextest 0 (1320 of 1320), doc 0, fuzz 0, conformance 100 (only this placeholder). Rerun on
this record: conformance 0. `audit-diff`: failed 0, expected 0.

**Left, in order.** Q028: Y04, Y06, Y10, then 2326's F02 and F11. Q026's L04 after round 2890 merges.
