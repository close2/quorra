# 3391 — Only what truly goes with an annotation is permitted

2026-12-27, `pdf-viewer-audit3391`, `round-3391` at `7ccdf6daf`. Findings 3390-C01 to C07. ADRs 10498 and 10499; 10470, 10471 and 10472
corrected in place.

A changed document no longer passes in these ways:

- **C01.** An object that a signed `/P` or `/Pg` names, and an update defines, is judged and not taken for one that left with a store. A
  page whose `/Type` is an object of its own is a page.
- **C02.** A lock on a field says that the field changed where the entry it takes from the field above is an object of its own and that
  object was written again: a value, a default appearance, options, any of the eight. So does one on a field written in its parent's array.
- **C03.** What an update wrote so that this program cannot read it is a change nobody ranks. It is not taken for null, nor, which was found
  here and stood before 3383, for the signed object that is read in its place: a page object replaced by a damaged one passed at every
  level.

Said besides: a value that none of a field's buttons has a state for (C04). The sentence about a field drawn again promises only what the
update made differ (C05). ADR 10471 names the decision of 9957 it replaces (C06), and the guard on generations has its test (C07).

The 30 certified files with a later update keep their verdicts, and so do the locks and the other signatures in them.

Files: `crates/pdf-signature/src/revision.rs`, `revision/{reach,form,filling}.rs` and five files of `revision/tests/`;
`crates/pdf-syntax/src/document/repair.rs` (`Document::found_at`); `crates/viewer-core/src/notes.rs`.

**Gates.** No gate ran (0 of 0): the build round runs them. Tests by name, through the shared slot: the library tests of `pdf-syntax`,
`pdf-signature` and `viewer-core`, and `viewer-core --test report_beside_the_document`. Of these one failed, `an_open_reads_only_the_records_page_one_needs`, which
needs the standard and does not find it in the slot. Clippy is clean on the three crates.
