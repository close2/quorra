# Review 3254 — Pages and placement, read as changes

2026-12-23. A read-only audit of two rounds of train S before they land: round 3209 (`cf81d7da1`, ADRs 9693 to 9697, a page keeps
its own geometry) and round 3241 (`5056fd4a0`, ADRs 9853 to 9858, a PDF/A conversion is not refused for where a thing is written).
It was worked in the worktree `pdf-viewer-audit3254`. Nothing was built or run; every finding rests on the code read, and each
names the test a fix round writes first.

Findings: [findings.json](3254-pages-and-placement-read-as-changes-audit/findings.json). **0 high, 3 medium, 1 low.**

| id | severity | what | new with |
|---|---|---|---|
| 3254-C01 | medium | a page written directly in `/Kids` whose own `/Rotate`, `/Resources` or `/CropBox` states nothing is archived without the inherited one | 3209 |
| 3254-C02 | medium | a page object listed twice (a file the standard forbids and the reader shows): deleting one page takes both; replace and insert act on the first listing | older, in functions 3209 changed |
| 3254-C03 | low | the rebuild asks 64 nodes for an inherited entry where the reader walks 1024, and is silent at the bound | older, touched by 3209 |
| 3254-C04 | medium | the numbering of directly written objects is discarded where the pass itself answers or joins a finding: no `/ID`, bytes after `%%EOF`, one direct font on two pages | 3241 |

**Nothing holds train S.** C01 loses producer data, but only in a damaged file whose page states a dead entry. C04 leaves a file
refused as it was before the round. C04 is the one to fix first: old producers often write no `/ID`, and fonts directly in each
page's resources.

## The questions, answered

1. **Producer data lost or changed.** C01 and C02. No reference missed by a renumbering was found, and no inherited key written
   twice. The numbering appends, so every object the source numbers keeps its number.
2. **Pages moved, copied, deleted, brought back.** Apart from C02, the sequences walked by hand end right: an edit made twice, one
   undone, and one saved over a signed file, whose level is now asked. Cycles stand for no page, and a wrong `/Count` is not
   trusted.
3. **What the converter writes.** The repairs of one content stream each read what the one before left, and the last one written
   carries them all. An inline image's data is written back only where every image of the stream decodes to the same bytes, and data
   that would hold `EI` between white space is refused. A replaced packet names the properties it does not carry, and a string's
   lost bytes are counted, or written out where the profile states its losses.
4. **Rounds end.** At most 64, and 4 GiB read again, and one round that finds no fewer. A later round reads only an output, and
   only an output that stands is written.
5. **Conformance by the clause.** The removals for print follow ISO 19005-2 sections 6.2.8.1, 6.2.9.1 and 6.2.9.3 and are a named
   loss. The output is held to the target after the last round. It was not run through a validator here.
6. **The two rounds together.** They meet in `recovered.rs`. Round 3241 changes the visibility of one function there, so no clean
   merge that is wrong was found.
7. **A hostile file.** C03 is the one silent bound. A clean file pays nothing for the numbering: a source that conforms, or holds
   nothing written directly, returns first. One that fails and holds something is checked twice.
8. **Tests.** The tests read would fail without their fixes. What they do not reach is C04: every fixture on the update path states
   an `/ID`, ends at `%%EOF`, and shows its direct font on one page.

## Looked wrong, and holds

- A language respelled for the catalog's row alone: its streams are not passed on to the later repairs.
- A Type 3 width under a profile that does not grant the loss: nothing of it reaches a later repair.
- A repair of a row the operator departs from, carried by another repair of its stream: a test holds it.
- A stream shared by a photographed page and one that is not: it is kept, and its repairs with it.
- An image's `/OPI` under `keep-everything`, whose file names no answer for the image row: the loss is granted once for the
  profile, and a test holds it.
- The report's lists read as whole in a round: what is not listed is found by the output's check.

## Not settled

- The files' own history says how many bytes of an information string were left out and not which, except under
  `state-every-loss`. That is ADR 9857's choice and is not filed.
- Whether the shared bound of C03 should be the reader's is the fix round's to decide.

## Fix groups, in order

| group | findings | owns |
|---|---|---|
| F1 | C04 | `crates/pdf-archive-convert/src/numbered.rs`, `tests/archive/{numbered,shared_copies}.rs` |
| F2 | C01, C03 | `crates/pdf-archive-convert/src/recovered.rs`, `tests/archive/recovered.rs` |
| F3 | C02 | `crates/pdf-transform/src/update.rs`, `crates/pdf-model/src/page_tree_edit.rs`, `crates/pdf-transform/tests/update.rs` |

No two groups share a file, so they can run beside each other.

## What was read, and what was not

Read whole: ADRs 9693 to 9697 and 9853 to 9858, both records, every source and test diff of both rounds, the diffs of the shipped
profiles and of the three PDF/A documents, and whole `numbered.rs`, `settle.rs`, `content_edits.rs`, `inline_filters.rs`,
`hexadecimal.rs`, `page_tree_edit.rs` and the new tests. Read around the changes: `page.rs`, `update.rs`, `recovered.rs`,
`linearize.rs`, `merge.rs`, `write.rs`, `prepare.rs`, `lib.rs`, `fenced.rs` and `fenced/reaching.rs`, `as_drawn.rs`,
`type3_widths.rs`.

Not read: the second half of `as_drawn.rs`, `languages.rs`, `inline_smoothing.rs` and `integer_reals.rs` outside their diffs, the
teaching diffs, and the older tests the rounds did not touch. No subagent was used.
