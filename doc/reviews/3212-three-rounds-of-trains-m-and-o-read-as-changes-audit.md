# Review 3212 — three rounds of trains M and O read as changes

2026-12-22. A read-only audit of three commits as they stand merged on `land-O`: `433f67e52` (round 3188, train M),
`99126524b` (round 3192, train O) and `4270a794a` (round 3179, train O). It was worked in the worktree
`pdf-viewer-audit3212`. Nothing was built or run. Each finding is evidence from reading the code, and each names the
failing test a fix round writes first.

Findings: [`3212-three-rounds-of-trains-m-and-o-read-as-changes-audit/findings.json`](3212-three-rounds-of-trains-m-and-o-read-as-changes-audit/findings.json),
`3212-R01` to `R07`: **7 findings: 0 high, 3 medium, 4 low.** Train M has four (R01 to R04), train O three (R05 to R07).

## The question

Each round was gated on its own branch. What no gate had read is each fix as a change: what it broke, which sibling it
left, what is said when a new bound cuts, whether the record is true of the merged code, and what a person's work meets.

## Does a train wait?

- **Train M need not wait.** R01, R02 and R03 leave part of what round 3188 set out to mend as it was before. R04 is a
  step back, in one narrow shape: small raised text in a right-to-left line. ADR 9603 says a path typed "is committed
  there", which the merged code does not do (R02).
- **Train O has one step back**: R05. The sentences a window gave a reader at four bounds are gone, and nothing took their place. The
  files that reach those bounds are rare and the fix is one function, so it can follow the train or go in front of it.

## Where the findings gather

- **A rule written for every host and kept by one** (R02, R03). The typed path and the sitting are kept per tab, and the
  three native windows neither commit the first before the tab changes nor renew the second when a file is replaced in
  place. `quorra` does the first.
- **A rule read from one direction** (R01, R04). The hard margins are the paper's and not the turned page's; "goes back"
  means a new line only where the text reads left to right.
- **A bound said to the validator and not to the person** (R05, R06). A cut is on the document's channel, and only the
  validator reads that channel. Two of the font reader's new bounds do not reach it at all.
- **A count nobody adds to** (R07). One of round 3179's cost tests asks for a counter that no code has.

## What was read and holds

- **The merges.** In 3188's files the later commits left both sides whole: the allowance's renewal and the unsaved
  marks' sentence in `Viewer::handle`, the halftones' failed places, and the page tree's counters beside its cuts. The
  validator's list of cuts holds every bound class the crates declare, and no other, in order.
- **The byte allowance** of a command (ADR 9604's subject) is renewed once a command and on no other route.
- **An object's syntax** is lexed to its end with a window that grows, and an unterminated string ends where the file
  does. Where an over-long header would pass the first window, no real file does.
- **The proofs of a restated `cmap`** ask codes in rising order, which the forward search needs. A subtable whose stated
  length leaves the table is declined before the splice, so one bad subtable does not cost the others their repair.
- **The Type 1 reader without recursion** ends a failed nest at the outermost array's own `dup`, as the recursion did.
  Its walks are linear also for nested brackets, since a list of numbers stops at the first token that is none.
- **The CFF judge's budget**: nothing is recorded past it, every caller that takes "no departure" for "conforms" now
  asks whether the budget was met, and INDEXes that do not overlap can never pass the writers' bound.

## Not filed

- `3172-V20` is open: two rows read the structure tree's walk and not whether it was cut. Round 3192 added a third such
  reader, `bound_names_are_valid_utf8` in `table/file_structure.rs`. The round that takes V20 takes it too.
- `trailer_spans` looks through every object and every section for each classic section. With at most 1 024 sections that
  is a slow file and not a stopped one.

## Not read

- 3188's tests in `twin_forms_tests.rs`, `window/headless.rs`, `chrome_tests.rs` and `file_select_reads.rs`, and the last
  part of `allowance/tests.rs`.
- 3179's fuzz seed script and `fuzz/seeds.sh`.
- The order of GTK's idle callbacks (R02) and the printed sheet (R01) are read from source and were not run.

## Fix groups, in order

1. **G4-viewer-cuts** (R05): `viewer-core/src/{notes,open}.rs`.
2. **G2-host-tabs** (R02, R03): `viewer-host/src/{form,native_window}.rs`, `viewer-gtk/src/host/{forms,tabs}.rs`,
   `viewer-qt/src/host/{forms,tabs}.rs`, `viewer-ffi/src/window.rs`.
3. **G1-gtk-print** (R01): `viewer-gtk/src/host/printing.rs`.
4. **G3-readback** (R04): `pdf-model/src/content/text.rs`, `pdf-model/src/content/text/readback.rs`.
5. **G5-font-bounds** (R06, R07): `pdf-font/src/{sfnt,loading,program,as_read,repair,cost,hostile_cost_tests}.rs`,
   `pdf-archive/src/repairs.rs`.

The groups share no file, so they can run side by side.
