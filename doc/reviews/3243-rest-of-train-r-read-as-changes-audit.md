# Review 3243 — the rest of train R, read as changes

2026-12-23. A read-only audit of the two rounds of train R that review 3242 left: `4640f5f01` (round 3205, the press's
route prints within a budget and tells the truth about its job) and `acb3793f5` (round 3231, two readers of one entry
agree, and a reference is followed). It was worked in the worktree `pdf-viewer-audit3243` at `acb3793f5`. Nothing was
built or run. Each finding is evidence from reading the code, and each names the failing test a fix round writes first.

Findings: [`3243-rest-of-train-r-read-as-changes-audit/findings.json`](3243-rest-of-train-r-read-as-changes-audit/findings.json),
`3243-C01` to `C08`: **8 findings: 0 high, 4 medium, 4 low.**

**Nothing here holds the train.** C01, C04, C05, C06, C07 and C08 are new in it. C02 and C03 were there before and are
made wider.

Round 3240 was not in the train when this reading ended, so it is not judged here.

## The question

Is typed text lost unsaid? Does a print job come out as the person chose, and is what is said of it true? Can a small
file ask for a cost no budget names? Where two readers of one entry were made to agree, does a third now disagree?

## The findings

| id | severity | round | what |
|---|---|---|---|
| C01 | medium | 3231 | An FDF value for a field above others replaces what a person typed in a field below it, and nothing says so. |
| C02 | medium | 3231 | A copied /V is charged for its outer elements only. A file of two megabytes can ask for a hundred gigabytes. /AP and /A had the hole already. |
| C03 | medium | before, wider by 3231 | The fields of an FDF template are matched to widgets with no price, on three routes. |
| C04 | medium | 3205 | Qt's reversed job with odd or even pages prints the other half. |
| C05 | low | 3231 | A reply to a file attachment without text no longer opens its window at a click. |
| C06 | low | 3205 | Before a job to a printer that always scales, the question says that nothing is scaled and no paper is asked for. |
| C07 | low | 3205 | A reversed two-sided job is stacked 2, 1, 4, 3. |
| C08 | low | 3228 with 3231 | A derived page of an archive leaves out a button the window now shows by its /V. |

## Where two rounds touch one function

- **3231 with 3224, on a field's value.** The form's description, the page, a save and a submission ask one function for
  the state of a button, `Field::shown_state`. 3224's controls take their value from that description, so no second
  answer is left there.
- **3231 with 3228, on a button without /AS.** The converter's `selects_no_appearance` leaves buttons out, as ADR 9798
  says. The reader that composes a derived page was not looked at by either round (C08).

## What holds

- **3231, navigation nodes.** Each node is read once and a link that closes a ring is cut, in each direction by itself.
- **3231, the page count.** A sound file pays one comparison for each node on the way to page one. Only a count its own
  children contradict costs a walk, and the larger number stands. A save starts from the same number.
- **3231, fonts.** An array of a `bfrange` is read to its bracket and one never closed is said. A missing `/WMode` takes
  the CMap's own, and two that differ are still refused.
- **3231, a document security store.** The walk goes a fixed number of levels, so a file cannot make it recurse. An
  object the signed revision used for something else, or one that reads as null, stays a change.
- **3231, the first button of a set.** Which button holds a state first is found once for a set, not once for each.
- **3231, text under a mark.** The words are found with the quadrilaterals the mark is drawn with.
- **3205.** The pages waiting for the spool are bounded, a job stopped or lost is not said to be sent, and a cancel goes
  to the job the printer named.

## Not filed again

3205-S01 to S06 in the queue cover the size of a spool, the one minute for a whole upload, the missing user name, the
answer of CUPS that Qt drops, the choices the route does not carry, and a question with no window test. 3231-S01 covers
other arrays of numbers that still close up over an element that is no number.

## What was read, and what was not

Read: the source of both rounds' diffs, the functions around them, the ADRs 9677 to 9684 and 9797 to 9804, and the
print route's own files whole.

**Not read whole.** The tests of 3205 past the paper and submission tests; of 3231's integration tests, the names and a
few bodies; both rounds' ledger rows. **Not asked**: whether the merges pass their gates. The check that types the two
rounds together had written nothing when this ended. **Not tested**: what CUPS and Qt do with a page set and a reversed
spool (C04, C07), and whether a limit on the process stops C02 or C03 first.

## Fix groups

In order. They share no file and can run beside each other.

1. **G1, FDF import** (C01, C02, C03): `pdf-model`'s `forms_data.rs`, `view/fields.rs`, `view/pages.rs`, tests in
   `tests/forms_data.rs` and `tests/hostile_forms.rs`.
2. **G2, printing order** (C04, C07): `viewer-host`'s `printing.rs`, `viewer-qt`'s `cpp/window.cpp`, `src/host/printing.rs`.
3. **G3, press paper** (C06): `viewer-host`'s `print_route.rs`, `print_route/paper.rs`.
4. **G4, popups** (C05): `pdf-model`'s `popup.rs`, `viewer-core`'s `tests/headless.rs`.
5. **G5, derived page** (C08): `pdf-archive-convert`'s `derived.rs`. It needs a public function of `pdf-model` for the
   state a button shows, in `appearance.rs`.
