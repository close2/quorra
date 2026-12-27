# Review 3390 — What goes with an annotation, read by somebody who did not write it

2026-12-27. A read-only audit of one commit, `6bedc44e0` (the rest of round 3383, ADRs 10468 to 10472), which answers 3382-C03 to C06 and
C08 to C10, and 3387-C02, C04 and C06; and of the `title.patch` that is to follow it. Worked in `pdf-viewer-audit3390`. Nothing was built
and no test was run: every finding rests on the code read, and each but C06, a record, names the test a fix round writes first. No test
named here has been seen red.

Findings: [findings.json](3390-what-goes-with-an-annotation-audit/findings.json). **0 high, 2 medium, 5 low.**

| id | severity | what | at the base | group |
|---|---|---|---|---|
| 3390-C01 | medium | An object that a signed `/P` or `/Pg` names, and an update now defines, passes at every level as one nothing leads to | refused | G1 |
| 3390-C02 | medium | A locked field's inherited value, an object of its own, changes at level 2 and the lock says nothing | refused; the lock silent | G2 |
| 3390-C03 | low | An action or a value written again so damaged that it reads as null passes as one that says nothing | refused | G1 |
| 3390-C04 | low | A button's value that no button has a state for is not said | the same | G3 |
| 3390-C05 | low | The new sentence about a field drawn again promises a word that two cases do not get | new | G4 |
| 3390-C06 | low | ADR 10471 overturns ADR 9957's second decision and does not name it | new | G1 |
| 3390-C07 | low | No test holds the guard for a part or a value at another generation | new | G1 |

**The patch should not be gated as it stands: C01 and C02 go first.** Both let through what the base refused, and both are small: a second
question in two places, and an object counted for the fields that inherit it. The others can follow. If the patch has to land now, nothing
in it is wrong for a file that a usual program wrote; what it lacks is a refusal of two files written for the purpose.

## The questions of the brief

**1. What an annotation names.** A part is let go or written again only where every entry that names it in the signed revision is that entry
of an annotation. These were followed and are refused: one also named from a page's resources, from the structure tree (`/AF`, `/Obj`), a
name tree, an outline item, `/OpenAction`, a page's `/AA`, the trailer, or by another entry of another annotation; one reached through a
chain of actions of which a link is named elsewhere; one that the update itself names from a new place (`take_back`); a merged field's
`/AA`. A file that two annotations share is a modification of both, at level 3, which is true. What fails is C03, and C07 lacks its test.

**2. A store left behind.** Refused as they should be: a store that the catalog still names, a member that a page draws, an unknown entry of
the store, a catalog that names no store any more. C01 is what passes. A store that is emptied (`/DSS null`), or replaced by one that holds
less, belongs to Q2855 and is not filed.

**3. Choices and buttons.** `/I` alone is a filling in only where it agrees with the value before and after; null is refused, and so is a
typed text that is an item's name. Radio buttons in unison are read right. C04 is the case left out.

**4. Cost.** The walks are linear in what the document names: children are kept by their parent, each field is asked once, the names of a
long chain are kept by the object they stand in. Copies share their data. Ancestry stops at 64. No product was found. The comment on
`WAYS_THROUGH` (`reach.rs:30`) counts the ways before `As` was added; no honest file was found that meets the bound.

**5. What is said.** That an action came, or that a button shows another answer, is said after a signature of either sort, and once for each
comparison. It names no signature, so a file signed twice has the sentence twice, word for word; that is a doubt, not a finding. C05 is.

**6. `anticipation.rs` and the title.** The new question only tells whether a report waits. Nothing on the way to page one moved. Until
`title.patch` lands, no host asks it.

**7. The words of the standard.** The quotations of Tables 234 and 257 and of §12.7.5.2.3 and §12.7.5.2.4 are verbatim. The changed ledger
notes say what the code does, C04's limit included.

## The draft's own doubts

1. *A signature taken out behind 2 KiB goes unseen.* Conceded in ADR 10466 and weighed in review 3387; not of this patch.
2. *A store replaced by one with less is not said.* True. Q2855 has it.
3. *A script written into an action at level 3 is permitted and only said.* Right: Table 257 permits "annotation creation, deletion, and
   modification" and sets no condition on what the annotation does. C03 is the case where it is not said.
4. *Hosts whose report comes later.* For the hosts' suites to show; it cannot be read here.
5. *Up to 48 KiB read on the asking thread.* Review 3387 went through it; nothing here changes it.
6. *`/Lock` and `/SV` written again are refused.* Right: they say what the signer asked for, and no operation of Table 257 is that.

3383-N01 (a choice's `/I` or `/TI` as an object of its own) stands as it was recorded.

## Still refused, and not new

`/V` and `/DV` that name one object; an appearance stream written in place for a child that takes its value from an object above; an array
under `/EF` or `/AF`, or an `/RF`, that is an object of its own; `/TI` alone. All are strict, none accuses a file of more than a change.

## Fix groups

- **G1, the comparison** (C01, C03, C06, C07): `revision.rs`, `revision/reach.rs`, `revision/part.rs`, two test files, ADRs 10470 and 10471.
- **G2, the lock** (C02): `revision/form.rs`, `tests/what_a_change_was.rs`.
- **G3, the buttons** (C04): `revision/filling.rs`, `tests/what_an_added_object_needs.rs`, ADR 10472.
- **G4, the words** (C05): `crates/viewer-core/src/notes.rs`.

No two share a file.

## What was read

Whole: the commit's changes to `revision.rs`, `claim.rs`, `part.rs`, `reach.rs`, `anticipation.rs` and `notes.rs`; the files `part.rs`,
`reach.rs`, `claim.rs` and `filling.rs`; `what_goes_with_an_annotation.rs`; `title.patch`; ADRs 10468 to 10472; reviews 3382, 3383, 3387.
In part: `revision.rs`, `form.rs`, `defaults.rs`, `reading.rs`, `notes.rs`, ADRs 9957 and 10440, and the object loader of `pdf-syntax`.

Not read: `signing.rs`, `dates.rs`, `declared.rs`, `packet.rs`, `view.rs`, `allowance.rs`, `steps.rs`; the parts of `revision.rs` that the
commit leaves alone before its line 1120, 3275 to 3485 and 3560 to 4060; the hosts beyond the title; the ledger beyond the changed notes.
No file held by another account or named as held was opened. No cost was measured.
