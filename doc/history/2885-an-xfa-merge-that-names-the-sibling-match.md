# 2885 — An XFA merge that names the sibling match

Lane 3, in `pdf-viewer-lane3` (`main` at `504da077c`). A clause round on round 2882's left items.

**The reading.** XFA 3.3 page 185 ranks a field's matches: direct, then ancestor (through direct ancestors only, index
numbers kept), then sibling (through siblings of ancestors), fewer generations first within each. Example 4.54 (pages
187–188) is a sibling match: `first` and `last` beside the `address` group the `address` subform binds. Pages 206–208
draw the two from the data's side, and page 236 restates the order.

**The construction** (ADR 7285). `Merge::find` already searched the bound scopes nearest first, which is page 185's
order: the nearest is the direct or the ancestor match's, every farther one lies past a bound data group. What was
wrong was the name: `Matched::Sibling` now labels a match past the nearest bound scope. The trial instance of ADR 7261
and the node budget are unchanged; either kind of indirect match keeps a trial. Tests: Example 4.54 to its figure, an
ancestor match outranks a sibling match, a nearer sibling match outranks a farther one.

**Cost.** `xfa_merge_cost` before and after over 57 XFA documents, least of two runs: the merge alone's median 0.100 →
0.105 ms over 50 with data, the slowest `xfa_bug1722030_1` 5.8 → 5.5 ms; no Form DOM's node or bound count changed.

**ADR 7262's cases** (ADR 7286, deferred). Argued from Table 93, §7.8.3 and §14.7.5.3: what a skipped form names is
stated by its bytes and hidden by Table 93 as a whole, so ADR 7213 §3's "a guess" does not hold and both cases are
owed; ADRs 7213 and 7262 carry the amendment. The construction is narrowed so `marked` is untouched: case one needs only
`hidden_objects` (read by `viewer-core` alone), case two a record of its own. Not built: the lex walk must share the
interpreter's token loop (inline images) and a quiet decode, and its cost wants the corpus.

**Ledger.** K.2 stays `implemented`: tests and one sentence on the order (ADR 7285). 14.8.2.4 stays `implemented`: one
sentence naming the two cases (ADR 7286). `doc/todo/78` §4a moves the sibling match to built. No owner audit file was
edited. No teaching stage names `merge.rs`.

**Gates.** `final.sh` over `xfa-form` and its 32 reverse dependencies, one stamp at both ends: fmt, clippy, bins,
windows, nextest (9220 of 9220), doc (`xfa-form`), fuzz (a public enum gained a variant) and `pdf-model`'s corpus exited
0 (corpus kept from round 2882's set: the merge feeds `pdf-model`). conformance exited 100, its one failure this
paragraph's placeholder. `audit-diff` failed 0, expected 0. Rerun on this record: conformance 0.

**Left, in order.** ADR 7286's build (`pdf-model`'s lex walk, `viewer-core`'s case-two rule, corpus-priced); the
merge's data nodes created by `dataRef` and attributes as data values (page 199, 202); several records (page 182).
