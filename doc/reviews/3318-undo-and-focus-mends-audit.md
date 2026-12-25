# Review 3318 — Undo, keys and focus: the mends, read as changes

2026-12-25. A read-only audit of round 3310's mends (`9dbda18ba`) on round 3301's draft (`f052a86ec`), base `6d02dfe7d`, in the
worktree `pdf-viewer-audit3318`, and of the draft joined with round 3297's work. Nothing was built or run: the findings rest on the
code read, and each names the test a fix round writes first.

Findings: [findings.json](3318-undo-and-focus-mends-audit/findings.json). **1 high, 2 medium, 4 low.**

| id | severity | what | from | group |
|---|---|---|---|---|
| 3318-C01 | high | A mouse click on a check box or radio button in the GTK, confined GTK and Qt windows runs its action twice | draft | G1 |
| 3318-C02 | medium | In quorra at `ask`, a clicked box is turned by the yes and its action never runs | older | G1 |
| 3318-C03 | low | A click on the page, and an assistive technology's, is two steps to undo, and its `/D` runs before the answer | draft | G1 |
| 3318-C04 | medium | An undo made again after a worker's death takes back what the person typed | older | G2 |
| 3318-C05 | low | A question about a media file is taken for one about the box | draft | G2 |
| 3318-C06 | low | Runs held by a replaced script runner stay, and the next answer takes their act and value | older | G3 |
| 3318-C07 | low | A field with U+2028 or U+2029 may still end one character over `/MaxLen` | draft | G3 |

**The patch should not be gated as it stands.** C01 is new with the draft: the base ran the action once. The other six need not hold
it, though C02 is what makes ADR 10147's sentence about a yes true for quorra's mouse.

## The one that matters most

**3318-C01.** The GTK and Qt windows place a real check box over the widget. ADR 1752 has them tell the core the press and the release
such a control takes, so that Table 197's events run; the release raises `/U`, for which `/A` stands. The draft then made the control's
callback activate the widget as well, for the sake of the space bar, and `Edit::Turn` keeps that. With the mouse both happen. A form is
submitted twice, and a script that turns a field's visibility round leaves it as it was. At `ask`, the first run comes before the question.
ADR 10109 says nothing is activated twice, and review 3308 agreed; that is so in quorra, which places no controls. The tests turn the
control with no pointer. What was not settled by reading: where the release's action makes the page's controls again, the toggle may be
lost instead.

## Review 3308's findings

- C01, C02, C03, C06, C07, C08, C09, C10 and C12: mended for every way in that was read.
- C04 and C05 (a button and its action as one): mended for the keys and the C interface, and not for the mouse (3318-C01, C02, C03).
- C11: mended but for the two Unicode separators (3318-C07).

## Acts that are numbered

Typing, tabbing, clicking, activating, undoing, redoing, closing and saving were walked with answers late, twice, out of order, after an
undo, after a close and after a worker's death. `step_between` moves the later keys as it should, and `acts` stays in step with the log.
An answer for no known run is dropped. A dead worker's runs end as errors, so their numbers are used up. Nothing was found that loses a
value in process. Three remarks, none filed:

- ADR 10146's table gives an undo's repeated question to "that entry". The code lays it beside the last entry at the cursor. The two
  differ only if another field is committed before a different answer is given.
- `editing.rs:484` marks a turn refused because another question waits, and no release clears the mark. One later `/U` on a radio button
  that stays on can be swallowed.
- `operate` logs an entry even where no widget took the value, as `commit` did before.

## The draft's doubts

1. *The page click as two commands.* A person is wronged, mildly in the undo (C03) and more so in quorra at `ask` (C02).
2. *An answer as a step of its own.* Stands; a stated choice.
3. *A confined window keeps a turned box as its value only.* Stands, since the window says that what a button changed is not made again.
   C04 and C05 are the two places where the count goes wrong.
4. *`may_turn` leaves `Edit::Turn` out.* Slower and not wrong. Stands.
5. *A yes to a box in a document not in front turns nothing.* Stands, and it is said.
6. *256 places asked.* Stands.

## The join with round 3297

`edits-joined-with-3297.rs` is the draft's file with exactly the hunks of `f0187d97f`, and a branch for added pages in `step_between`.
By reading it is right. `keep_beside` asks about added pages with the act now running and not the late run's; only an import adds pages
and no script's answer does, so the two cannot differ. ADR 10146 is owed one sentence on that exception.

## What was read

Whole: viewer-core `open/edits.rs`; the patch's source changes in viewer-core, viewer-host, viewer-gtk, viewer-qt, viewer-ffi,
viewer-confined, viewer-ui and pdf-model; ADRs 10106 to 10111, 10146 and 10147; the draft's notes; the joined file against the draft.
In part: `viewer/{editing,pointer,scripts,media,printing,outcomes,navigation}.rs`, `kept_edits.rs`, `form.rs`, quorra's window and
dispatch, the GTK and Qt pointer paths, `script-worker`'s client, the Windows window's pointer path.

Not read: the ledger and teaching changes; most of the changed tests; ADR 10148 past its decision; the XFA paths beyond the focus and
pointer events; round 3297's files beyond its changes; what Qt and Windows do with a release while a question is up.

## Fix groups

No two share a source file.

- **G1, a button clicked** (C01, C02, C03): `viewer-gtk` `controls.rs`, `access.rs`, `host/{input,forms}.rs`,
  `confined/{filling,speaking}.rs`; `viewer-qt` `cpp/window.cpp`, `src/access.rs`, `src/host/forms.rs`; quorra's `window.rs` and
  `aiming.rs`; viewer-core `viewer/pointer.rs`; ADR 10147.
- **G2, the kept edits** (C04, C05): viewer-host `kept_edits.rs`, viewer-core `open/edits.rs`; ADR 9821.
- **G3, pdf-model** (C06, C07): `view/scripts/events.rs`, `view/scripts.rs`; ADR 10148.
