# 3090 — A link whose page a rewrite leaves behind loses its destination

2026-12-19, `pdf-viewer-lane3`, branch `round-3090` on `main` `c7ae6b6e1` (3085's merge). ADR 8918
(8919 to 8925 unused); no question. Lane 3, todo 81.

- **Measured.** The corpus walk over the 238 inputs both readers read as conforming finds no third
  outcome in any verb, and now prints every named loss with one input beside the refusals. What
  stays, and why: `split` 129 pieces starting below `H1` (part 1 section 7.4.2); `merge` 27 refusals,
  each one `/ID` two sources state (ADR 0834); `update` Insert and Replace 28 each, every one an
  `/IDTree` collision from carrying a document into itself (read with the warnings, then removed),
  13 widget refusals, DeletePage 225 one-page refusals and 2 heading losses; 18 new titles and 18
  attached files whose language nothing determines; the removed title, 238. `pdf-archive-convert`'s
  walk: no third outcome; 48 part 2 inputs to PDF/A-2 and 163 part 1 inputs to PDF/A-4 lose the
  claim to the target's header version, and 8 per PDF/A-2 level to a symbolic TrueType `/Encoding`
  removal. The 30 inputs the readers disagree on are each answered by ADRs 4609, 4642, 4688, 4866.
- **Found by a fixture the corpus cannot be**: a tagged part 2 link whose go-to's `/SD` names page
  2's element went through `split`, `merge` of page 1 and `pages --delete 2` as `/D [null /Fit]
  /SD [null /Fit]` and kept the claim, a part it no longer met (section 8.8). Built (ADR 8918): an
  annotation whose `/Dest` or go-to `/A` names a page the output does not hold crosses without the
  entry, warned, as `split` already did for an outline item; one reading in `merge.rs` that
  `merge`, `pages` and `split` ask. `update`'s insert carries every incoming page, so it has no
  such case; its delete keeps ADR 7469's null.
- **Tests**: `a_link_whose_page_stays_behind_loses_its_destination_and_keeps_the_claim`, both parts
  through the three verbs, fails before. The corpus census after is the census before, line for line.
- **Todo 81** status and section 4 rewritten as what is: built by ADR, each operation's standing
  losses with the clause, and one remainder: whether the archive's encoding removal changes any
  Unicode value where `/ToUnicode` maps every code (8 inputs).
- **Ledger**: no row moves; §12.3.2.2 and §12.3.2.3 are `implemented`. **Teaching**: none touched.

**Gates.** `final.sh` over `pdf-transform` and its 14 reverse dependencies, on stamp
`3cfdfb03a38c4fcf` (equal at start and end): fmt=0, clippy=0, bins=0, windows=0, conf=0 (records
apart), nextest=100 and doc=101. Nextest ran 3 756 tests, 3 745 passing; the 11 failures are all
`viewer-device` renderer tests refused by the GPU lock's hang marker, written 31 minutes before
this run began by a section that was not this round's; none is in the manifest, none touches this
change, and the marker is left for a person (ADRs 2665, 2740). Doc failed on a module comment
linking a private item; the link became plain code, and fmt=0 and doc=0 were rerun over the same
crates on the final stamp `4442ee93c536c438`, which differs from the run's by that comment alone.
`cargo nextest run -p conformance --test records` was run alone after this paragraph.
